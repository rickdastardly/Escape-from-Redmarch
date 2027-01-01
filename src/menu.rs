//! Front end: intro card, main menu over the live world, loading screen, pause menu, and the
//! settings window (graphics, mouse and audio, key bindings).
//!
//! While any of these is up the game is in `UiMode::Menu` and virtual time is paused, so the
//! world waits. The UI is rebuilt whenever the screen or a setting changes; it's small enough
//! that this is simpler than patching nodes.

#![allow(deprecated)]

use crate::{
    UiMode, fonts,
    hud::font,
    player::Player,
    settings::{Action, Binds, DisplayMode, KEYS, PRESETS, RESOLUTIONS, Settings},
};
use bevy::{prelude::*, text::LetterSpacing};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Intro,
    Main,
    /// Out of a raid: what you've got, and the way in (raid.rs).
    Online,
    Settings,
    Loading,
    Paused,
    /// Playing: no menu.
    None,
}

#[derive(Resource)]
pub struct Menu {
    pub screen: Screen,
    /// Where Back from settings goes.
    back_to: Screen,
    t: f32,
    tab: u8,
    rebinding: Option<Action>,
    pub(crate) dirty: bool,
    /// The world you share couldn't be got from the server.
    unreached: bool,
    load_save: bool,
    /// Everything's loaded, and you've been put where you're going: what's left is for that
    /// place to go up round you.
    arriving: bool,
    pub(crate) started: bool,
    hidden: Vec<Entity>,
    /// What's open beside the main menu.
    side: Side,
    /// Where a raid begins for you, and which way you face.
    drop: Option<(Vec3, f32)>,
    /// Where the game you're going back to is, till you're there.
    back_at: Option<Vec2>,
}

/// The panel at the right of the main menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Side {
    /// Your last game, or what's new if there isn't one.
    #[default]
    Home,
    News,
    Credits,
    /// New Game with a save already there: are you sure?
    Overwrite,
}

/// The build people are playing, and the short list of what changed in it.
pub const BUILD: &str = "35";
const NEWS: [(&str, &str); 9] = [
    ("75 guns", "57 of them new, with places for parts all over, and 99 new parts that change how they look and handle."),
    ("Your game, on any computer", "Playing on your own is saved on the server now. Log in anywhere and carry on."),
    ("Weather", "Drizzle, downpours, thunder and mist. Rain covers your noise and shortens their sight."),
    ("People who move like people", "They go to ground, reload lying down, fire blind over cover and climb walls."),
    ("75 more things to find", "And something to do with all of them."),
    ("A new front door", "You, as you are in your save, on the main menu and while it loads."),
    ("Traders who look the part", "With their own things on, new pictures and a new screen to deal with them on."),
    ("You speak, and you breathe", "Quietly, or not so quietly. So will anyone close enough to hear it."),
    ("Streets nobody sweeps", "Leaves, glass, brick and newspapers in every town and city."),
];

/// The front-end systems; the cinematic camera runs after them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MenuSet;

impl Menu {
    /// A menu that's already in play (for tests).
    #[cfg(test)]
    pub(crate) fn playing() -> Self {
        Self { screen: Screen::None, back_to: Screen::Main, t: 0.0, tab: 0, rebinding: None, dirty: false, unreached: false, load_save: false, arriving: false, started: true, hidden: Vec::new(), side: Side::Home, drop: None, back_at: None }
    }
    /// Whether the game being started comes from the save file.
    pub(crate) fn loads_save(&self) -> bool {
        self.load_save
    }
    /// Whether a game's been started, or a new one's on its way up.
    pub(crate) fn under_way(&self) -> bool {
        self.started || self.arriving || self.screen == Screen::Loading && !self.load_save
    }
    /// Draw it again: something it shows has changed.
    pub(crate) fn touch(&mut self) {
        self.dirty = true;
    }
    /// Off to somewhere else in the world, as if you'd only just started.
    pub(crate) fn drop_in(&mut self, at: Vec3, yaw: f32) {
        (self.drop, self.load_save, self.started, self.arriving) = (Some((at, yaw)), false, false, false);
        self.go(Screen::Loading);
    }
    /// Out of play and back to a screen from before it.
    pub(crate) fn back_out(&mut self, s: Screen) {
        (self.started, self.arriving, self.drop) = (false, false, None);
        self.go(s);
    }
    pub(crate) fn go(&mut self, s: Screen) {
        self.screen = s;
        self.t = 0.0;
        self.dirty = true;
        self.rebinding = None;
    }
}

#[derive(Component)]
struct MenuRoot;

/// On a top-level piece of interface that stays up while a full-screen one hides the HUD.
#[derive(Component)]
pub struct KeepShown;

/// Part of the death screen: shown when the rest of the HUD goes.
#[derive(Component)]
pub struct ShownDead;
#[derive(Component)]
struct LoadBar;
#[derive(Component)]
struct LoadTip;
/// What's being got ready, and the clock: how long it's taken, then how long till you're there.
#[derive(Component, Clone, Copy, PartialEq)]
enum LoadSays {
    What,
    Clock,
}

#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) enum Btn {
    Continue,
    NewGame,
    Settings,
    Quit,
    Resume,
    SaveGame,
    /// Raids: the screen for them, in, what you keep, and out again.
    Online,
    Stash,
    Offline,
    Hide(crate::raid::hideout_page::Press),
    /// Between raids: how it went, how you are, insurance.
    Between(crate::raid::after_page::Tap),
    Raid(crate::raid::Pick),
    Back,
    Tab(u8),
    Side(Side),
    /// The same, off the bar along the bottom: pressing it again leaves it up.
    Show(Side),
    /// New game, whatever is in the save file.
    StartAfresh,
    Cycle(Row, i32),
    Rebind(Action),
    Defaults,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Row {
    Preset,
    Display,
    Resolution,
    Vsync,
    KeepUp,
    Shadows,
    Post,
    Textures,
    Sky,
    Occlusion,
    Reflections,
    Fog,
    Rtx,
    Fov,
    Brightness,
    Sensitivity,
    Volume,
    /// One of `Settings::mix`.
    Mix(u8),
    OwnVoice,
    CtrlCrouch,
    ToggleAim,
    ToggleCrouch,
    Scavs,
    MapSize,
    MapShape,
    MapTurns,
    MapScavs,
    HitMarks,
    QuietHud,
}

const GRAPHICS_ROWS: [Row; 15] = [
    Row::Preset,
    Row::Display,
    Row::Resolution,
    Row::Vsync,
    Row::KeepUp,
    Row::Textures,
    Row::Shadows,
    Row::Post,
    Row::Occlusion,
    Row::Reflections,
    Row::Fog,
    Row::Sky,
    Row::Rtx,
    Row::Fov,
    Row::Brightness,
];
/// Frame rates to choose from; 0 leaves everything as it's set.
const KEEP: [u16; 7] = [0, 60, 100, 120, 144, 200, 240];
const INPUT_ROWS: [Row; 4] = [Row::Sensitivity, Row::ToggleAim, Row::ToggleCrouch, Row::CtrlCrouch];
const GAME_ROWS: [Row; 7] = [Row::Scavs, Row::QuietHud, Row::HitMarks, Row::MapSize, Row::MapShape, Row::MapTurns, Row::MapScavs];
const SOUND_ROWS: [Row; 6] = [Row::Volume, Row::Mix(0), Row::Mix(1), Row::Mix(2), Row::Mix(3), Row::OwnVoice];

/// On the loading screen, where you're about to be: which territory, its name, and a line on it.
#[derive(Component)]
struct Bound(u8);

fn bound_for(menu: Res<Menu>, player: Query<&Transform, With<crate::player::Player>>, mut lines: Query<(&Bound, &mut Text)>) {
    if lines.is_empty() {
        return;
    }
    let r = &*crate::region::REGION;
    let n = r.land_at(menu.back_at.filter(|_| menu.load_save && !menu.arriving && !menu.started).or(player.single().ok().map(|t| t.translation.xz())).unwrap_or(Vec2::ZERO));
    for (b, mut text) in &mut lines {
        let words = match b.0 {
            0 => format!("TERRITORY {} OF {}   /   REDMARCH", n + 1, r.lands.len()),
            1 => r.lands[n].name.to_uppercase(),
            _ => r.lands[n].about.to_string(),
        };
        if text.0 != words {
            text.0 = words;
        }
    }
}

/// And for somebody on the way into a raid.
const RAID_TIPS: [&str; 10] = [
    "Not every way out is open to everybody. Yours are the ones across the map from where you came in.",
    "Be out before the clock is. When it closes, whoever's still in it loses what they have.",
    "What's in your prison pocket is still yours if you're killed.",
    "Everybody else in there is after the same shelves. Listen before you open a door.",
    "Leave what you can't stand to lose in your stash.",
    "Green smoke means somebody's come for you. No smoke, no way out.",
    "A driver leaves a minute after the first of you has paid, whoever's still running for it.",
    "Some ways out need the power put on first. The switch is never next to them.",
    "Going in as a scav costs you nothing, and the others won't shoot until you do.",
    "Wood, stone and ore count too. Take a hatchet or a pickaxe in, and carry out what you cut.",
];

pub(crate) const TIPS: [&str; 56] = [
    "Z twice slips your pack off your shoulders. You're quicker without it, and it waits where you left it.",
    "The old pickups on the roads still run. A jerrycan is a third of a tank, and an engine is heard a long way off.",
    "Put what's too heavy to carry in the back of a pickup. It stays there, wherever you leave it.",
    "A pickup slides on wet grass and sticks in mud. Keep to the road when you're in a hurry.",
    "Load your magazines before you go out: right-click one, or drop rounds on it.",
    "With no loaded magazine left, R presses loose rounds into the one in your gun. It's slow. Click to stop.",
    "A part-used magazine goes back in your rig with what's left in it. Top it up when it's quiet.",
    "A magazine in your pack takes longer to get at than one in your rig or pockets.",
    "Hold crouch and roll the wheel to get exactly as low as the wall in front of you.",
    "You get better at what you do. Run and you'll run further; press rounds and you'll press them faster.",
    "The tenth rank of a skill does something new. The journal says what.",
    "Traders bring out better things for someone with a name. Levels are how you get one.",
    "A sharp shot nearby cracks. One behind a hill or two walls thuds. Listen before you look.",
    "Orange smoke means a supply drop. Everything in it is new, and you won't be the only one running for it.",
    "A sleeping bag takes you to the morning. You mend in your sleep, but it costs you food and water.",
    "Point at medicine, food or drink in your bags and press a number from 4 to 8. That key uses it from then on.",
    "Hold the number your medicine's on and turn the wheel to choose which wound to treat.",
    "A steel helmet turns pistol rounds and buckshot. Don't ask it to stop a rifle.",
    "Look at what a scav is wearing before you shoot. Plates cover the chest, not the legs.",
    "Scavs hold Market Row, south of the shelter. Follow the dirt track.",
    "Crouch behind cover: scavs aim at what they can see.",
    "Build before your first night. Raids come after dark.",
    "Your gear stays on your body when you die. Go back for it.",
    "Press K with a gun out to work on it. Fold the stock for corners, fit a sight for the street.",
    "Rounds snapping past shake your aim. Get low or get behind something and it passes sooner.",
    "Eating and drinking take both your hands for a moment. Do it somewhere quiet.",
    "Aim over a sill, a wall or sandbags and the gun rests on it. It barely moves when you fire.",
    "Lean with Q and E. A scav can only shoot what's sticking out.",
    "Hold the middle mouse button to look over your shoulder without turning round, or turning your gun.",
    "Heavy bleeding kills in a minute or two. Keep a tourniquet where you can reach it.",
    "A broken leg won't carry you far. Splint it, or take painkillers and run.",
    "Bullets drop. At 200 metres, aim a little high, or set the sights with Page Up.",
    "A worn gun jams. Alt and T clears it; a workbench makes it good again.",
    "Thin wood stops nobody's bullets, yours or theirs. Brick does.",
    "A suppressor hides your flash and halves how far you're heard.",
    "Hold Alt while aiming to hold your breath. Your arms tire, so don't wait too long.",
    "The mouse wheel sets your walking pace. Slow is quiet.",
    "Weapon lights help you see. They help scavs see you, too.",
    "Shots carry. Every scav nearby will come looking.",
    "Press J for your task log, and M for the map of Redmarch.",
    "Mara keeps a camp north-east of the shelter, on the way to the lake. She trades work for gear.",
    "Corwin keeps a fire in the clearing south-east of the shelter. He knows the old roads.",
    "Pharmacies and garages are worth the risk: medicine and tools.",
    "Drink at the lake when you're dry. Eat before your energy runs out.",
    "Heavy packs slow you down. Leave what you don't need in your stash.",
    "Hold right mouse to aim down the sights. Single shots land better at range.",
    "Chop trees with the hatchet and break rocks with the pickaxe. Every base starts there.",
    "Scavs have to reload too. Count their shots.",
    "F5 saves your game and F9 loads it.",
    "Pick fibre plants with F. Crafting needs more of it than you think.",
    "Redmarch has twelve territories. The Respite lies beyond the last.",
    "Friendly survivors won't shoot first. Scavs will.",
    "Search every container. Some hide things in the second look.",
    "A key opens a lock quietly. A hatchet opens it too, and tells the whole street.",
    "Iron safes laugh at a hatchet. Bring the key, or a pickaxe and a plan.",
    "Keys turn up in tills, desks and dead men's pockets. They never wear out.",
];

pub(crate) const INK: Color = Color::srgb(0.86, 0.84, 0.76);
pub(crate) const DIM: Color = Color::srgba(0.86, 0.84, 0.76, 0.55);
pub(crate) const ACCENT: Color = Color::srgb(0.78, 0.62, 0.3);

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        let showcase = std::env::var("HOLDOUT_SHOWCASE").is_ok();
        let skip = showcase || std::env::var("HOLDOUT_SKIP_MENU").is_ok() || crate::monkey::serving();
        app.insert_resource(Menu {
            screen: if skip { Screen::None } else { Screen::Intro },
            back_to: Screen::Main,
            t: 0.0,
            tab: 0,
            rebinding: None,
            dirty: true,
            unreached: false,
            load_save: false,
            arriving: false,
            started: skip,
            hidden: Vec::new(),
            side: Side::Home,
            drop: None,
            back_at: None,
        })
        .add_systems(Startup, move |mut mode: ResMut<UiMode>| {
            if !skip {
                *mode = UiMode::Menu;
            }
        })
        .add_systems(Update, (pause_key, rebind_key, buttons, tick, moved, rebuild, bound_for, hover, turn, hide_hud, landing).chain().in_set(MenuSet));
    }
}

/// Esc in play opens the pause menu; Esc in a menu goes back.
///
/// The Esc that closes something else (your bags, a crate, the map, a trader) has been used up on
/// that, so what you were in the frame before counts, not only what you're in now.
fn pause_key(keys: Res<ButtonInput<KeyCode>>, mut menu: ResMut<Menu>, mut mode: ResMut<UiMode>, mut was: Local<Option<UiMode>>) {
    let before = was.replace(*mode).unwrap_or(*mode);
    if !keys.just_pressed(KeyCode::Escape) || menu.rebinding.is_some() {
        return;
    }
    match menu.screen {
        Screen::None if *mode == UiMode::Play && before == UiMode::Play => {
            menu.go(Screen::Paused);
            *mode = UiMode::Menu;
        }
        Screen::Paused => {
            menu.go(Screen::None);
            *mode = UiMode::Play;
        }
        Screen::Settings => {
            let b = menu.back_to;
            menu.go(b);
        }
        Screen::Intro => menu.go(Screen::Main),
        _ => {}
    }
}

/// Waiting for a key to bind.
fn rebind_key(keys: Res<ButtonInput<KeyCode>>, mut menu: ResMut<Menu>, mut binds: ResMut<Binds>, settings: Res<Settings>) {
    let Some(a) = menu.rebinding else { return };
    if keys.just_pressed(KeyCode::Escape) {
        menu.rebinding = None;
        menu.dirty = true;
        return;
    }
    if keys.just_pressed(KeyCode::Delete) || keys.just_pressed(KeyCode::Backspace) {
        binds.set(a, crate::settings::NONE, crate::settings::Also::Nothing);
        settings.save(&binds);
        menu.rebinding = None;
        menu.dirty = true;
        return;
    }
    use crate::settings::Also;
    // (Alt, Shift and Ctrl wait to see if there's a key coming with them, and are the key themselves if they're let go.)
    let alone = keys.get_just_released().find(|k| Also::is(**k)).map(|k| (*k, Also::Nothing));
    let key = keys.get_just_pressed().find(|k| !Also::is(**k)).map(|k| (*k, Also::now(&keys)));
    if let Some((k, w)) = key.or(alone).filter(|(k, _)| KEYS.iter().any(|(c, _)| c == k)) {
        binds.set(a, k, w);
        settings.save(&binds);
        menu.rebinding = None;
        menu.dirty = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn buttons(
    q: Query<(&Interaction, &Btn), Changed<Interaction>>,
    mut menu: ResMut<Menu>,
    mut mode: ResMut<UiMode>,
    mut settings: ResMut<Settings>,
    mut binds: ResMut<Binds>,
    (mut save, mut kept): (MessageWriter<crate::save::SaveRequest>, ResMut<crate::save::Kept>),
    mut sfx: MessageWriter<crate::audio::Sfx>,
    mut said: MessageWriter<crate::voice::Say>,
    rtx: Res<crate::rtx::RtxState>,
    (mut commands, mut raids, line, mut looting, mut inv, mut scrolls): (Commands, ResMut<crate::raid::Raids>, Option<Res<crate::line::Line>>, ResMut<crate::Looting>, ResMut<crate::items::Inventory>, ResMut<crate::inventory_ui::Scrolls>),
    you: Query<&Transform, With<Player>>,
) {
    for (i, b) in &q {
        if *i != Interaction::Pressed {
            continue;
        }
        match *b {
            Btn::Continue => {
                menu.unreached = false;
                menu.load_save = true;
                menu.go(Screen::Loading);
            }
            Btn::NewGame if kept.peek().is_some() => {
                menu.side = Side::Overwrite;
                menu.dirty = true;
            }
            Btn::NewGame | Btn::StartAfresh => {
                menu.load_save = false;
                menu.go(Screen::Loading);
            }
            Btn::Side(s) => {
                menu.side = if menu.side == s { Side::Home } else { s };
                menu.dirty = true;
            }
            Btn::Show(s) => {
                menu.side = s;
                menu.dirty = true;
            }
            Btn::Settings => {
                menu.back_to = menu.screen;
                menu.go(Screen::Settings);
            }
            Btn::Quit => {
                kept.go(&mut save);
                menu.dirty = true;
            }
            Btn::Online => {
                if raids.there() {
                    crate::raid::dial(&mut commands, &mut raids, &mut kept, &inv);
                    menu.go(Screen::Online);
                }
            }
            Btn::Raid(p) => {
                crate::raid::chose(p, line.as_deref(), &mut raids);
                menu.dirty = true;
            }
            Btn::Stash => {
                if crate::raid::look_in_stash(&mut commands, &raids, &mut looting, you.single().map_or(Vec3::ZERO, |t| t.translation)) {
                    menu.go(Screen::None);
                    *mode = UiMode::Inventory;
                }
            }
            Btn::Hide(p) => {
                crate::raid::hideout_page::pressed(p, line.as_deref(), &mut raids, &inv, &mut scrolls);
                menu.dirty = true;
            }
            Btn::Between(t) => {
                crate::raid::after_page::pressed(t, line.as_deref(), &mut raids);
                menu.dirty = true;
            }
            Btn::Offline => {
                crate::raid::hang_up(&mut commands, &mut raids, &mut kept, &mut inv);
                menu.go(Screen::Main);
            }
            Btn::Resume => {
                menu.go(Screen::None);
                *mode = UiMode::Play;
            }
            Btn::SaveGame => {
                save.write(crate::save::SaveRequest::Save { auto: false });
                menu.go(Screen::None);
                *mode = UiMode::Play;
            }
            Btn::Back => {
                settings.save(&binds);
                let b = menu.back_to;
                menu.go(b);
            }
            Btn::Tab(t) => {
                menu.tab = t;
                menu.dirty = true;
            }
            Btn::Rebind(a) => {
                menu.rebinding = Some(a);
                menu.dirty = true;
            }
            Btn::Defaults => {
                *binds = Binds::defaults();
                let keep = (settings.display, settings.resolution);
                *settings = Settings::default();
                (settings.display, settings.resolution) = keep;
                settings.save(&binds);
                menu.dirty = true;
            }
            Btn::Cycle(row, d) => {
                cycle(&mut settings, row, d, rtx.supported && cfg!(feature = "rtx"));
                // So you hear what you've done.
                match row {
                    Row::OwnVoice if settings.own_voice > 0 => _ = said.write(crate::voice::Say::line(crate::yourself::id(settings.own_voice, "reload", 2), "")),
                    Row::Mix(3) => _ = said.write(crate::voice::Say::line("mara_hello_1", "Mara")),
                    Row::Mix(i) => _ = sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Sample(i), at: None }),
                    _ => {}
                }
                settings.save(&binds);
                menu.dirty = true;
            }
        }
    }
}

fn cycle(s: &mut Settings, row: Row, d: i32, rtx_ok: bool) {
    let wrap = |v: i32, n: i32| v.rem_euclid(n);
    match row {
        Row::Preset => {
            let n = PRESETS.len() as i32;
            let i = s.preset().map_or(if d > 0 { 0 } else { n - 1 }, |i| (i as i32 + d).clamp(0, n - 1));
            s.use_preset(i as usize);
        }
        Row::Display => {
            let modes = [DisplayMode::Windowed, DisplayMode::Borderless, DisplayMode::Fullscreen];
            let i = modes.iter().position(|m| *m == s.display).unwrap_or(0) as i32;
            s.display = modes[wrap(i + d, 3) as usize];
        }
        Row::Resolution => s.resolution = wrap(s.resolution as i32 + d, RESOLUTIONS.len() as i32) as usize,
        Row::Vsync => s.vsync = !s.vsync,
        Row::KeepUp => {
            let i = KEEP.iter().position(|k| *k == s.keep_fps).unwrap_or(5) as i32;
            s.keep_fps = KEEP[wrap(i + d, KEEP.len() as i32) as usize];
        }
        Row::Shadows => s.shadows = wrap(s.shadows as i32 + d, 4) as u8,
        Row::Post => s.post_high = !s.post_high,
        Row::Textures => s.textures = wrap(s.textures as i32 + d, 3) as u8,
        Row::Sky => {
            let now = if s.weather { 0 } else { 1 + s.overcast as i32 };
            let next = wrap(now + d, 3);
            (s.weather, s.overcast) = (next == 0, next == 2);
        }
        Row::Occlusion => s.ambient_occlusion = !s.ambient_occlusion,
        Row::Reflections => s.reflections = !s.reflections,
        Row::Fog => s.volumetric_fog = !s.volumetric_fog,
        Row::Rtx => s.rtx = rtx_ok && !s.rtx,
        Row::Fov => s.fov = (s.fov + d as f32 * 2.0).clamp(60.0, 100.0),
        Row::Brightness => s.brightness = ((s.brightness + d as f32 * 0.25) * 4.0).round().clamp(-6.0, 6.0) / 4.0,
        Row::Sensitivity => s.sensitivity = ((s.sensitivity + d as f32 * 0.1) * 10.0).round().clamp(2.0, 40.0) / 10.0,
        Row::Volume => s.volume = ((s.volume + d as f32 * 0.1) * 10.0).round().clamp(0.0, 10.0) / 10.0,
        Row::Mix(i) => s.mix[i as usize] = ((s.mix[i as usize] + d as f32 * 0.1) * 10.0).round().clamp(0.0, 20.0) / 10.0,
        Row::OwnVoice => s.own_voice = (s.own_voice as i32 + d).rem_euclid(3) as u8,
        Row::CtrlCrouch => s.ctrl_crouch = !s.ctrl_crouch,
        Row::ToggleAim => s.toggle_aim = !s.toggle_aim,
        Row::ToggleCrouch => s.toggle_crouch = !s.toggle_crouch,
        Row::Scavs => s.scavs = (s.scavs as i32 + d).clamp(0, 2) as u8,
        Row::MapSize => s.map_size = wrap(s.map_size as i32 + d, 4) as u8,
        Row::MapShape => s.map_round = !s.map_round,
        Row::MapTurns => s.map_turns = !s.map_turns,
        Row::MapScavs => s.map_scavs = wrap(s.map_scavs as i32 + d, 3) as u8,
        Row::HitMarks => s.hit_marks = !s.hit_marks,
        Row::QuietHud => s.quiet_hud = !s.quiet_hud,
    }
}

fn row_text(s: &Settings, row: Row, rtx_ok: bool) -> (&'static str, String) {
    let on = |b: bool| if b { "On".to_string() } else { "Off".to_string() };
    match row {
        Row::Preset => ("Quality preset", s.preset().map_or("Custom", |i| PRESETS[i]).to_string()),
        Row::Display => ("Display mode", format!("{:?}", s.display).replace("Borderless", "Borderless window")),
        Row::Resolution => {
            let (w, h) = RESOLUTIONS[s.resolution.min(RESOLUTIONS.len() - 1)];
            ("Resolution (windowed)", format!("{w} x {h}"))
        }
        Row::Vsync => ("VSync", on(s.vsync)),
        Row::KeepUp => ("Keep the frame rate above", if s.keep_fps == 0 { "Off".into() } else { s.keep_fps.to_string() }),
        Row::Shadows => ("Shadow quality", ["Low", "Medium", "High", "High, half a kilometre"][s.shadows.min(3) as usize].to_string()),
        Row::Post => ("Anti-aliasing", if s.post_high { "TAA (smooth)".into() } else { "FXAA (sharper)".into() }),
        Row::Textures => ("Town textures (next start)", ["1K", "2K", "4K"][s.textures.min(2) as usize].to_string()),
        Row::Sky => ("Sky", if s.weather { "Changes".into() } else if s.overcast { "Overcast".into() } else { "Clear".into() }),
        Row::Occlusion => ("Ambient occlusion", on(s.ambient_occlusion)),
        Row::Reflections => ("Reflections", on(s.reflections)),
        Row::Fog => ("Volumetric fog", on(s.volumetric_fog)),
        Row::Rtx => ("Ray tracing (RTX preview, grainy)", if rtx_ok { on(s.rtx) } else { "Not available".into() }),
        Row::Fov => ("Field of view", format!("{:.0}", s.fov)),
        Row::Brightness => ("Brightness", format!("{:+.2}", s.brightness)),
        Row::Sensitivity => ("Mouse sensitivity", format!("{:.1}", s.sensitivity)),
        Row::Volume => ("Master volume", format!("{:.0}%", s.volume * 100.0)),
        Row::Mix(i) => (["Gunfire", "Hands, feet and gear", "The world", "Voices"][i as usize], format!("{:.0}%", s.mix[i as usize] * 100.0)),
        Row::OwnVoice => ("Your own voice", ["Silent", "Deep", "Light"][s.own_voice.min(2) as usize].into()),
        Row::CtrlCrouch => ("Left Ctrl also crouches", on(s.ctrl_crouch)),
        Row::ToggleAim => ("Aim", if s.toggle_aim { "Press once".into() } else { "Hold".into() }),
        Row::ToggleCrouch => ("Crouch", if s.toggle_crouch { "Press once".into() } else { "Hold".into() }),
        Row::Scavs => ("Scavs", ["Easier", "Normal", "Harder"][s.scavs.min(2) as usize].to_string()),
        Row::MapSize => ("Mini map", ["Off", "Small", "Medium", "Large"][s.map_size.min(3) as usize].to_string()),
        Row::MapShape => ("Mini map shape", if s.map_round { "Round".into() } else { "Square".into() }),
        Row::MapTurns => ("Mini map turns with you", on(s.map_turns)),
        Row::MapScavs => ("Scavs on the mini map", ["None", "Seen or heard", "Everyone near"][s.map_scavs.min(2) as usize].to_string()),
        Row::QuietHud => ("Health, slots and task on screen", if s.quiet_hud { "When needed".into() } else { "Always".into() }),
        Row::HitMarks => ("Show where hits come from", on(s.hit_marks)),
    }
}

/// What a setting does, in a few words.
fn row_hint(row: Row) -> &'static str {
    match row {
        Row::Preset => "Sets everything below that costs frame rate",
        Row::Display => "Borderless is quickest to switch out of",
        Row::Resolution => "Only when the game is in a window",
        Row::Vsync => "Stops tearing; off gives lower mouse lag",
        Row::KeepUp => "Eases off fog, shadows and sharpness by itself when it has to",
        Row::Shadows => "A big cost on older cards. The last one reaches right across a town",
        Row::Post => "TAA is smooth, FXAA is cheaper",
        Row::Textures => "4K wants 6 GB of video memory",
        Row::Sky => "Whether every day is clear, every day is overcast, or it changes: sun, cloud, mist, rain and storms",
        Row::Occlusion => "Soft shade in corners and under things",
        Row::Reflections => "Puddles and wet roads mirror the street",
        Row::Fog => "Light shafts and ground mist",
        Row::Rtx => "Needs an RTX card; no denoiser yet",
        Row::Fov => "How wide you see, in degrees",
        Row::Brightness => "In stops, up or down",
        Row::Sensitivity => "Slows down by itself through a scope",
        Row::Volume => "",
        Row::Mix(0) => "Yours and theirs, near and far",
        Row::Mix(1) => "Footsteps, reloads, cloth and buckles",
        Row::Mix(2) => "Rain, wind, fires, engines and what bullets hit",
        Row::Mix(_) => "Everyone you meet, friendly or not",
        Row::OwnVoice => "What you mutter when you're hit, hurt or out of rounds. Nobody hears it but you",
        Row::CtrlCrouch => "As well as the crouch key",
        Row::ToggleAim => "Right mouse button",
        Row::ToggleCrouch => "Turn the wheel to choose how low",
        Row::Scavs => "How well they see, shoot and work together",
        Row::MapSize => "Its zoom has a key of its own, under CONTROLS",
        Row::MapShape => "The round one has a compass on its rim",
        Row::MapTurns => "Off, north is always at the top",
        Row::MapScavs => "Seen or heard: they fade once you lose track of them",
        Row::QuietHud => "One key shows them all for a few seconds: see CONTROLS",
        Row::HitMarks => "Red marks round the middle of the screen",
    }
}

/// How far along a sliding setting is, 0 to 1.
fn row_level(s: &Settings, row: Row) -> Option<f32> {
    Some(match row {
        Row::Fov => (s.fov - 60.0) / 40.0,
        Row::Brightness => (s.brightness + 1.5) / 3.0,
        Row::Sensitivity => (s.sensitivity - 0.2) / 3.8,
        Row::Volume => s.volume,
        Row::Mix(i) => s.mix[i as usize] / 2.0,
        _ => return None,
    })
}

/// Pause the world in menus, and run the loading bar. (The cameras behind the front end are in
/// cinema.rs.)
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn tick(
    real: Res<Time<Real>>,
    mut virt: ResMut<Time<Virtual>>,
    mut menu: ResMut<Menu>,
    mut mode: ResMut<UiMode>,
    mut bar: Query<&mut Node, With<LoadBar>>,
    (mut tip, mut says): (Query<&mut Text, With<LoadTip>>, Query<(&LoadSays, &mut Text), Without<LoadTip>>),
    mut player: Query<(&mut Player, &mut Transform), Without<crate::player::PlayerCamera>>,
    mut cam: Query<&mut Transform, With<crate::player::PlayerCamera>>,
    cine: Res<crate::cinema::Cine>,
    scavs: Option<Res<crate::ai::ScavAssets>>,
    (surfaces, shaders): (Res<crate::surface::Surfaces>, Res<crate::surface::ShadersLeft>),
    server: Res<AssetServer>,
    place: Place,
    (mut save, kept): (MessageWriter<crate::save::SaveRequest>, Res<crate::save::Kept>),
    mut notify: MessageWriter<crate::Notify>,
) {
    let dt = real.delta_secs().min(0.1);
    menu.t += dt;
    // (Nobody stops the world that others are in.)
    let in_menu = menu.screen != Screen::None && !((kept.shared() && kept.begun || kept.online) && menu.started && matches!(menu.screen, Screen::Paused | Screen::Settings));
    if in_menu && !virt.is_paused() {
        virt.pause();
    } else if !in_menu && virt.is_paused() {
        virt.unpause();
    }
    if menu.screen != Screen::Loading {
        return;
    }
    let (doing, clock) = loading_says(&menu, assets_in(&scavs, &surfaces, &server), shaders.count() > 0, kept.waiting());
    for (what, mut t) in &mut says {
        let want = if *what == LoadSays::What { doing } else { &clock };
        if t.0 != want {
            t.0 = want.to_string();
        }
    }
    if menu.arriving {
        *mode = UiMode::Menu;
        for mut n in &mut bar {
            n.width = percent(100.0 - 15.0 / (1.0 + menu.t * 0.6));
        }
        // (A moment for the save to be read and the camera to follow.)
        let there = player.single().is_ok_and(|(_, tr)| place.ready(tr.translation.xz()));
        if menu.t > READY && there || menu.t > ARRIVE_MAX {
            if !there {
                let missing = player.single().map(|(_, tr)| place.missing(tr.translation.xz())).unwrap_or_default();
                warn!("Gave up waiting for the world to go up round the player: {missing:?}");
            }
            menu.arriving = false;
            menu.go(Screen::None);
            *mode = UiMode::Play;
        }
        return;
    }
    let assets = assets_in(&scavs, &surfaces, &server);
    let time = (menu.t / LOAD_MIN).min(1.0);
    let mut k = assets.min(time);
    // The first time on a PC, the graphics driver has to compile the shaders: hold the bar near
    // the end until it has, or the street would show up half drawn.
    if shaders.count() > 0 && menu.t < SHADERS_MAX {
        k = k.min(0.95);
    }
    // A shared world has to be fetched first. If it never comes there's nothing to play.
    if menu.load_save && kept.waiting() {
        if menu.t > FETCH_MAX {
            menu.unreached = true;
            menu.back_out(Screen::Main);
            return;
        }
        k = k.min(0.97);
    }
    for mut n in &mut bar {
        n.width = percent(k * 85.0);
    }
    let first = if menu.load_save { 7 } else { 1 };
    for mut t in &mut tip {
        let s = if menu.drop.is_some() { RAID_TIPS[(menu.t / 4.5) as usize % RAID_TIPS.len()] } else { TIPS[((menu.t / 4.5) as usize + first) % TIPS.len()] };
        if t.0 != s {
            t.0 = s.to_string();
        }
    }
    if k >= 1.0 || menu.t > SHADERS_MAX && !(menu.load_save && kept.waiting()) {
        // Back to the shelter before a save moves the player anywhere else.
        if let (Ok((mut p, mut tr)), Ok(mut ct)) = (player.single_mut(), cam.single_mut()) {
            crate::cinema::go_home(&cine, &mut p, &mut tr, &mut ct);
            if let Some((at, yaw)) = menu.drop {
                (tr.translation, p.yaw, p.pitch, p.vel) = (at, yaw, 0.0, Vec3::ZERO);
            }
        }
        if menu.drop.take().is_some() {
            notify.write(crate::Notify("You're in. Take what you can carry, and get to one of your ways out before the time's up.".into()));
        } else if menu.load_save {
            save.write(crate::save::SaveRequest::Load);
        } else {
            notify.write(crate::Notify("Take what's on the shelves. Scavs hold Market Row, south down the dirt track.".into()));
        }
        menu.started = true;
        (menu.arriving, menu.t) = (true, 0.0);
    }
}

/// How much of what's drawn with is in, 0 to 1.
fn assets_in(scavs: &Option<Res<crate::ai::ScavAssets>>, surfaces: &crate::surface::Surfaces, server: &AssetServer) -> f32 {
    scavs.as_ref().map_or(1.0, |s| s.load_progress(server)).min(surfaces.load_progress(server))
}

/// Seconds counted down once everything's there.
const READY: f32 = 3.0;

fn loading_says(menu: &Menu, assets: f32, shaders: bool, waiting: bool) -> (&'static str, String) {
    if menu.arriving {
        let left = (READY - menu.t).max(0.0);
        return if left > 0.0 { ("GET READY", format!("00:0{left:.1}")) } else { ("ANY MOMENT", "00:00.0".into()) };
    }
    let what = if menu.load_save && waiting { "FETCHING YOUR WORLD" } else if assets < 1.0 { "LOADING OBJECTS" } else if shaders { "PREPARING GRAPHICS" } else { "LOADING LOCATION" };
    (what, format!("{:02}:{:04.1}", (menu.t / 60.0) as u32, menu.t % 60.0))
}

/// The words that type themselves out low on the left as you come round: where, when, and who.
#[derive(Component)]
struct Landing {
    t: f32,
    says: String,
}

fn landing(mut commands: Commands, time: Res<Time<Real>>, menu: Res<Menu>, mode: Res<UiMode>, clock: Res<crate::sky::DayClock>, level: Res<crate::level::Level>, you: Query<&Transform, With<Player>>, mut lines: Query<(Entity, &mut Landing, &mut Text, &mut TextColor)>, mut was: Local<Option<Screen>>) {
    let before = was.replace(menu.screen);
    if before == Some(Screen::Loading) && menu.screen == Screen::None && menu.started {
        let at = you.single().map_or(Vec2::ZERO, |t| t.translation.xz());
        let mins = (clock.t.rem_euclid(1.0) * 1440.0) as u32;
        let n = level.level();
        let says = format!("{}\nDay {}, {:02}:{:02}\n{}, level {n}", place_name(at).to_uppercase(), clock.day, mins / 60, mins % 60, crate::level::title(n).1);
        commands.spawn((Landing { t: -0.8, says }, Text::new(""), fonts::with(&fonts::TITLE_MEDIUM, 25.0), LetterSpacing::Px(2.0), TextColor(INK), crate::hud::shadow(), Node { position_type: PositionType::Absolute, left: px(64), bottom: px(250), ..default() }, Pickable::IGNORE));
    }
    for (e, mut l, mut t, mut c) in &mut lines {
        l.t += time.delta_secs().min(0.1);
        let (shown, all) = (typed(&l.says, l.t), l.says.chars().count() as f32 / TYPING);
        if t.0 != shown {
            t.0 = shown.into();
        }
        c.0.set_alpha(((all + 4.5 - l.t) / 1.2).clamp(0.0, 1.0));
        if l.t > all + 4.6 || *mode == UiMode::Dead {
            commands.entity(e).despawn();
        }
    }
}

/// Letters a second.
const TYPING: f32 = 26.0;

fn typed(s: &str, t: f32) -> &str {
    let n = (t.max(0.0) * TYPING) as usize;
    s.char_indices().nth(n).map_or(s, |(i, _)| &s[..i])
}

/// Whether the world round a spot has gone up yet.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Place<'w> {
    land: Option<Res<'w, crate::land::Land>>,
    ground: Option<Res<'w, crate::terrain::Ground>>,
    town: Res<'w, crate::town::Town>,
}

impl Place<'_> {
    /// Which of the woods, the ground and the buildings aren't there yet.
    pub fn missing(&self, p: Vec2) -> Vec<String> {
        let ground = self.ground.as_ref().is_none_or(|g| g.ready(p));
        let woods = self.land.as_ref().filter(|l| !l.ready(p)).map(|l| format!("woods: {}", l.missing(p)));
        woods.into_iter().chain((!ground).then(|| "ground".into())).chain((!self.town.ready(p)).then(|| "buildings".into())).collect()
    }

    pub fn ready(&self, p: Vec2) -> bool {
        self.land.as_ref().is_none_or(|l| l.ready(p)) && self.ground.as_ref().is_none_or(|g| g.ready(p)) && self.town.ready(p)
    }

    /// Whether there's ground for somebody to stand on there. (Less than you'd want for yourself:
    /// buildings on the far side of them from you mightn't be fitted out until you walk over.)
    pub fn stands(&self, p: Vec2) -> bool {
        self.land.as_ref().is_none_or(|l| l.firm(p)) && self.town.ready_within(p, 12.0)
    }

    /// The same, for everything that can be seen from there and not only what's near.
    pub fn ready_far(&self, p: Vec2) -> bool {
        self.ready(p) && self.land.as_ref().is_none_or(|l| l.resting) && self.ground.as_ref().is_none_or(|g| g.resting) && self.town.resting
    }
}

/// Put somewhere far off all at once (a game loaded with F9, waking up back at the shelter): the
/// loading screen stays up until it's there.
fn moved(mut menu: ResMut<Menu>, mut mode: ResMut<UiMode>, place: Place, players: Query<&Transform, With<Player>>, mut was: Local<Option<Vec2>>) {
    let Ok(p) = players.single().map(|t| t.translation.xz()) else { return };
    let far = was.replace(p).is_some_and(|w| w.distance(p) > 40.0);
    if far && menu.screen == Screen::None && menu.started && !crate::trailer::active() && !place.ready(p) {
        menu.go(Screen::Loading);
        menu.arriving = true;
        *mode = UiMode::Menu;
    }
}

/// Shortest time on the loading screen, so there's time to read a tip.
const LOAD_MIN: f32 = 5.0;
/// Longest wait for a shared world to come down from the server.
const FETCH_MAX: f32 = 25.0;
/// Longest wait for the place you're going to.
const ARRIVE_MAX: f32 = 25.0;
/// Longest time on it, whatever is still loading.
const SHADERS_MAX: f32 = 60.0;

fn button(p: &mut ChildSpawnerCommands, label: &str, b: Btn, w: f32, size: f32) {
    p.spawn((
        Interaction::default(),
        bevy::ui::FocusPolicy::Block,
        b,
        Node { width: px(w), padding: UiRect::axes(px(14), px(7)), border: UiRect::left(px(2)), ..default() },
        BorderColor::all(Color::NONE),
        BackgroundColor(Color::NONE),
    ))
    .with_children(|t| {
        t.spawn((Text::new(label), font(size), TextColor(INK)));
    });
}

/// How high the bar along the bottom is.
pub(crate) const BAR: f32 = 46.0;

/// The dark the front screens stand in: the world's still there behind, only just.
pub(crate) fn gloom() -> BackgroundGradient {
    BackgroundGradient::from(RadialGradient {
        position: UiPosition::CENTER,
        shape: RadialGradientShape::FarthestCorner,
        stops: vec![ColorStop::percent(Color::srgba(0.018, 0.020, 0.021, 0.74), 0.0), ColorStop::percent(Color::srgba(0.010, 0.011, 0.012, 0.97), 100.0)],
        ..default()
    })
}

/// What the front screens go dark to.
pub(crate) const DARK: Color = Color::srgb(0.012, 0.013, 0.014);

/// You, full height at the left, out of the dark.
pub(crate) fn stand(root: &mut ChildSpawnerCommands, portrait: Option<&crate::figure::Portrait>) {
    root.spawn((
        Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: px(900), height: percent(100), ..default() },
        Pickable::IGNORE,
        BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(DARK, 0.0), ColorStop::percent(DARK, 60.0), ColorStop::percent(DARK.with_alpha(0.0), 100.0)])),
    ));
    root.spawn(Node { position_type: PositionType::Absolute, left: px(60), bottom: px(BAR + 14.0), width: px(500), height: px(800), ..default() }).with_children(|f| crate::figure::show(f, portrait, Some(DARK)));
}

/// The words of a button that turn dark as its bar lights up.
#[derive(Component)]
struct Turns;

/// One of the choices down the middle of the front screen.
pub(crate) fn main_button(p: &mut ChildSpawnerCommands, label: &str, b: Btn) {
    p.spawn((
        Interaction::default(),
        bevy::ui::FocusPolicy::Block,
        b,
        Turns,
        Node { width: px(420), height: px(50), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        BorderColor::all(Color::NONE),
        BackgroundColor(Color::NONE),
    ))
    .with_child((Text::new(label), fonts::with(&fonts::TITLE_MEDIUM, 34.0), LetterSpacing::Px(4.0), TextColor(INK)));
}

/// A main-menu button: condensed capitals.
pub(crate) fn big_button(p: &mut ChildSpawnerCommands, label: &str, b: Btn) {
    p.spawn((
        Interaction::default(),
        bevy::ui::FocusPolicy::Block,
        b,
        Node { width: px(320), padding: UiRect::new(px(16), px(14), px(5), px(5)), border: UiRect::left(px(3)), ..default() },
        BorderColor::all(Color::NONE),
        BackgroundColor(Color::NONE),
    ))
    .with_children(|t| {
        t.spawn((Text::new(label), fonts::with(&fonts::TITLE_MEDIUM, 30.0), LetterSpacing::Px(3.0), TextColor(INK)));
    });
}

/// The bar under a choice lights up pale and its words go dark.
fn turn(q: Query<(&Interaction, &Children), (With<Turns>, Changed<Interaction>)>, mut words: Query<&mut TextColor>) {
    for (i, kids) in &q {
        for k in kids {
            if let Ok(mut c) = words.get_mut(*k) {
                c.0 = if *i == Interaction::None { INK } else { Color::srgb(0.06, 0.06, 0.055) };
            }
        }
    }
}

/// What's behind a button and round it while nobody's pointing at it, if it isn't nothing.
#[derive(Component)]
#[require(BackgroundColor, BorderColor)]
pub(crate) struct Rests(pub Color, pub Color);

impl Rests {
    /// One of a list, and whether it's the one that's picked.
    pub(crate) fn one(picked: bool) -> Self {
        if picked { Self(Color::srgba(1.0, 1.0, 1.0, 0.035), ACCENT) } else { Self(Color::srgba(1.0, 1.0, 1.0, 0.004), Color::NONE) }
    }
}

#[allow(clippy::type_complexity)]
fn hover(mut q: Query<(&Interaction, &mut BackgroundColor, &mut BorderColor, Has<Turns>, Option<&Rests>), With<Btn>>) {
    for (i, mut bg, mut border, turns, rests) in &mut q {
        let (b, e) = match i {
            Interaction::Pressed if turns => (INK, Color::NONE),
            Interaction::Hovered if turns => (INK.with_alpha(0.88), Color::NONE),
            Interaction::Pressed => (Color::srgba(0.78, 0.62, 0.3, 0.35), ACCENT),
            Interaction::Hovered => (Color::srgba(1.0, 1.0, 1.0, 0.08), ACCENT),
            Interaction::None => rests.map_or((Color::NONE, Color::NONE), |r| (r.0, r.1)),
        };
        bg.set_if_neq(BackgroundColor(b));
        border.set_if_neq(BorderColor::all(e));
    }
}

/// Hide the in-game HUD behind full menus, the inventory, the journal and the modding screen.
#[allow(clippy::type_complexity)]
fn hide_hud(mut menu: ResMut<Menu>, mode: Res<UiMode>, mut nodes: Query<(Entity, &mut Node, Has<KeepShown>, Has<ShownDead>), (Without<ChildOf>, Without<MenuRoot>, Without<crate::cinema::CineUi>)>) {
    let over = matches!(*mode, UiMode::Talk | UiMode::Inventory | UiMode::Bench | UiMode::Trade | UiMode::Journal | UiMode::Asleep | UiMode::Workout | UiMode::Dead);
    let front = matches!(menu.screen, Screen::Intro | Screen::Main | Screen::Online | Screen::Loading | Screen::Paused | Screen::Settings);
    if front || over {
        for (e, mut n, keep, end) in &mut nodes {
            if n.display != Display::None && (front || !(keep || end && *mode == UiMode::Dead)) {
                n.display = Display::None;
                menu.hidden.push(e);
            } else if end && *mode == UiMode::Dead && n.display == Display::None {
                // Killed with the inventory open, which had hidden this too.
                n.display = Display::Flex;
            }
        }
    } else if !menu.hidden.is_empty() {
        for e in std::mem::take(&mut menu.hidden) {
            if let Ok((_, mut n, ..)) = nodes.get_mut(e) {
                n.display = Display::Flex;
            }
        }
    }
}

/// Where on the map this is, in words.
pub(crate) fn place_name(at: Vec2) -> String {
    crate::minimap::place_name(at).into()
}

/// Out of a raid: whatever's up, and the bar along the bottom.
fn online(root: &mut ChildSpawnerCommands, raids: &crate::raid::Raids, inv: &crate::items::Inventory, scrolls: &crate::inventory_ui::Scrolls, art: &AssetServer, portrait: Option<&crate::figure::Portrait>, (sheets, materials): (&crate::minimap::Sheets, &mut Assets<crate::minimap::MapMaterial>)) {
    let up = raids.link == crate::raid::Link::Up && !raids.name.is_empty();
    if !up || raids.at_front() {
        return online_front(root, raids, inv, portrait, up);
    }
    if !raids.waiting && !matches!(raids.page, Some(crate::raid::after_page::Page::Went(_))) {
        root.spawn(Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, ..default() }).with_children(|col| {
            col.spawn(Node { width: percent(100), flex_grow: 1.0, flex_basis: px(0), min_height: px(0), ..default() }).with_children(|root| online_page(root, raids, inv, scrolls, art, portrait, (sheets, materials)));
            crate::raid::bar::draw(col, raids);
        });
    } else {
        online_page(root, raids, inv, scrolls, art, portrait, (sheets, materials));
    }
}

fn online_page(root: &mut ChildSpawnerCommands, raids: &crate::raid::Raids, inv: &crate::items::Inventory, scrolls: &crate::inventory_ui::Scrolls, art: &AssetServer, portrait: Option<&crate::figure::Portrait>, (sheets, materials): (&crate::minimap::Sheets, &mut Assets<crate::minimap::MapMaterial>)) {
    if let Some(on) = raids.page {
        crate::raid::after_page::page(root, raids, inv, portrait, art, on, scrolls.0[5]);
    } else if raids.stand.up {
        crate::raid::flea_page::page(root, raids, inv, scrolls);
    } else if let Some(o) = raids.pals.as_ref().filter(|_| !raids.waiting) {
        // (Over choosing where to go, and back to that when it's shut.)
        crate::raid::mates_page::page(root, raids, o, scrolls.0[5]);
    } else if let Some(pick) = raids.choosing {
        crate::raid::choose_page(root, raids, pick, inv, art, portrait, sheets, materials);
    } else if let Some(who) = raids.at {
        crate::raid::stall_page::page(root, raids, inv, who, scrolls, art);
    } else if let Some(on) = &raids.board {
        crate::raid::guild_page::page(root, raids, inv, on, scrolls.0[5], art);
    } else if let Some(on) = raids.doing_up {
        crate::raid::decor_page::page(root, raids, inv, on, scrolls.0[5]);
    } else if let Some(on) = raids.looking {
        crate::raid::hideout_page::page(root, raids, inv, on, scrolls.0[5]);
    }
}

/// The way in: you as you'd go, the choices down the middle, and what's happened at the side.
fn online_front(root: &mut ChildSpawnerCommands, raids: &crate::raid::Raids, inv: &crate::items::Inventory, portrait: Option<&crate::figure::Portrait>, up: bool) {
    use crate::raid::{Link, after, hideout_page::Press};
    let (level, ..) = after::level(raids.xp);
    let mid = |s: String, size: f32, c: Color| (Text::new(s), fonts::regular(size), TextColor(c), TextLayout::justify(Justify::Center), Node { max_width: px(470), ..default() });
    root.spawn((gloom(), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() })).with_children(|root| {
        if up {
            stand(root, portrait);
            let gun = [crate::items::Slot::Primary, crate::items::Slot::Secondary, crate::items::Slot::Sidearm].into_iter().find_map(|s| inv.slot(s)).map_or("No gun", |i| i.id.def().name);
            if !raids.mates.squad.is_empty() {
                root.spawn(Node { position_type: PositionType::Absolute, left: px(40), top: px(30), column_gap: px(6), ..default() }).with_children(|r| {
                    for (n, m) in raids.mates.squad.iter().enumerate() {
                        crate::raid::mates_page::chip(r, m, n == 0);
                    }
                });
            }
            root.spawn(Node { position_type: PositionType::Absolute, left: px(60), width: px(500), bottom: px(BAR + 18.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(1), ..default() }).with_children(|c| {
                c.spawn((Text::new(raids.name.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 26.0), LetterSpacing::Px(3.0), TextColor(INK), crate::hud::shadow()));
                let how = if raids.tally[0] == 0 { "No raids yet".into() } else { format!("Raids {}   Got out {}   Kills {}", raids.tally[0], raids.tally[1], raids.tally[2]) };
                c.spawn((mid(format!("Level {level}   {how}"), 14.0, DIM), crate::hud::shadow()));
                c.spawn((mid(format!("{gun}, {:.1} kg in all", inv.load().kg), 14.0, DIM), crate::hud::shadow()));
            });
        }
        root.spawn(Node { position_type: PositionType::Absolute, width: percent(100), top: px(0), bottom: px(BAR), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, align_items: AlignItems::Center, row_gap: px(5), ..default() }).with_children(|p| {
            p.spawn((Text::new("ESCAPE FROM"), fonts::with(&fonts::TITLE_MEDIUM, 27.0), LetterSpacing::Px(15.0), TextColor(INK.with_alpha(0.75))));
            p.spawn((Text::new("REDMARCH"), fonts::title(104.0), LetterSpacing::Px(8.0), TextColor(INK), Node { margin: UiRect::vertical(px(-14)), ..default() }));
            p.spawn((Text::new("ONLINE"), fonts::with(&fonts::TITLE_MEDIUM, 22.0), LetterSpacing::Px(12.0), TextColor(ACCENT), Node { margin: UiRect::bottom(px(26)), ..default() }));
            if up {
                main_button(p, "GO ON A RAID", Btn::Raid(crate::raid::Pick::Open));
                main_button(p, "CHARACTER", Btn::Stash);
                main_button(p, "HIDEOUT", Btn::Hide(Press::Open));
                main_button(p, "TRADERS", Btn::Hide(Press::Trade));
            } else {
                let how = if let Link::Down(why) = &raids.link { why.clone() } else { "Getting through to the server...".into() };
                p.spawn(mid(how, 16.0, INK.with_alpha(0.85)));
            }
            if let Some(s) = &raids.said {
                p.spawn(mid(s.clone(), 15.0, ACCENT));
            }
            main_button(p, "SETTINGS", Btn::Settings);
            // (What a raid does to the world here isn't put back until the game's started again.)
            if raids.been {
                main_button(p, "EXIT", Btn::Quit);
                p.spawn(mid("To play on your own, start the game again.".into(), 14.0, DIM));
            } else {
                main_button(p, "BACK", Btn::Offline);
            }
        });
        if !up {
            return;
        }
        let card = || {
            (
                Node { flex_direction: FlexDirection::Column, padding: UiRect::all(px(20)), row_gap: px(6), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), ..default() },
                BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.80)),
                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.09)),
            )
        };
        root.spawn(Node { position_type: PositionType::Absolute, right: px(56), bottom: px(BAR + 34.0), width: px(430), flex_direction: FlexDirection::Column, row_gap: px(14), ..default() }).with_children(|c| {
            if let Some(last) = &raids.last {
                let (what, how) = crate::raid::how_it_went(last);
                c.spawn(card()).with_children(|c| {
                    c.spawn((Text::new(what), fonts::title(30.0), LetterSpacing::Px(3.0), TextColor(if last.end == crate::raid::End::Out { ACCENT } else { INK })));
                    c.spawn((Text::new(how), fonts::regular(15.0), TextColor(INK.with_alpha(0.85))));
                });
            }
            c.spawn(card()).with_children(|c| crate::raid::bar::board(c, raids));
        });
        root.spawn(Node { position_type: PositionType::Absolute, left: px(0), right: px(0), bottom: px(0), ..default() }).with_children(|root| crate::raid::bar::draw(root, raids));
    });
}

/// Your last game: where you were, and how things were going.
fn last_game(root: &mut ChildSpawnerCommands, card: impl Bundle, l: &crate::save::Summary) {
    root.spawn(card).with_children(|c| {
        c.spawn(Node { column_gap: px(22), ..default() }).with_children(|r| {
            r.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, row_gap: px(9), ..default() }).with_children(|c| {
                c.spawn((Text::new(place_name(l.at).to_uppercase()), fonts::title(30.0), LetterSpacing::Px(2.0), TextColor(INK)));
                c.spawn((Text::new(format!("Day {}, {:02}:{:02}", l.day, l.time.0, l.time.1)), fonts::regular(15.0), TextColor(DIM), Node { margin: UiRect::new(px(0), px(0), px(-9), px(4)), ..default() }));
                for (name, v, col) in [("Health", l.health, crate::body_hud::part_colour(l.health)), ("Energy", l.energy, Color::srgb(0.86, 0.68, 0.32)), ("Hydration", l.hydration, Color::srgb(0.46, 0.68, 0.84))] {
                    c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }).with_children(|b| {
                        b.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|t| {
                            t.spawn((Text::new(name), fonts::regular(13.0), TextColor(DIM)));
                            t.spawn((Text::new(format!("{:.0}%", v * 100.0)), fonts::regular(13.0), TextColor(INK)));
                        });
                        b.spawn((Node { height: px(3), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.10)))).with_child((Node { width: percent(v * 100.0), height: percent(100), ..default() }, BackgroundColor(col)));
                    });
                }
                c.spawn((Node { height: px(1), margin: UiRect::vertical(px(3)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.09))));
                let load = l.inventory.load();
                let gun = [crate::items::Slot::Primary, crate::items::Slot::Secondary, crate::items::Slot::Sidearm].into_iter().find_map(|s| l.inventory.slot(s)).map_or("None", |i| i.id.def().name);
                for (k, v) in [("Gun", gun.to_string()), ("Carrying", format!("{:.1} kg", load.kg)), ("Built", format!("{} pieces", l.built)), ("Tasks done", l.tasks_done.to_string())] {
                    c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|t| {
                        t.spawn((Text::new(k), fonts::regular(14.0), TextColor(DIM)));
                        t.spawn((Text::new(v), fonts::regular(14.0), TextColor(INK)));
                    });
                }
            });
        });
    });
}

/// The people whose work this is made with (the full list, with links, is CREDITS.md).
const CREDITS: [(&str, &str); 7] = [
    ("GUNS (SKETCHFAB, CC-BY 4.0)", "suspensy, FJH, SpatialNeglect, VITALIY MARUSEV, Artem Goyko, FractalStructure, MrM0lten, michaelkarel, 94Zazen, skaveria, kutejnikov, egorbelous, jeandiz, johanpindeville, hungdo, warkarma, white-horse, ImaGeniusMan, Siedh, skaf13, lightningocelot, rwroclav, dmovwge, BryanSanchinolo, Sky_Hunter, frankestudios71, rivetech, vipinsanil4, Frostoise, r4m, Pepego, NayoSkumfuk, ELIZION, WillyG99"),
    ("GEAR, HANDS, VEHICLES AND STREET (SKETCHFAB, CC-BY 4.0)", "TwilightFox, InReality Solutions, Neslihan Cakmak, Sousinho, yronthal, Exactly, 00amza, britdawgmasterfunk, Pieter Ferreira, bobeer, Rashad Ibrahimli, ROH3D, Renafox, sergeilihandristov, Colin.Greenall"),
    ("PEOPLE", "Microsoft Rocketbox (MIT)"),
    ("TEXTURES AND SKY", "Poly Haven and ambientCG (CC0)"),
    ("SOUND (CC0)", "Free Firearm Sound Library by Ben Jaszczak, Kenney, Warfork, rubberduck, garsipal, Freesound"),
    ("SKILL ICONS", "Lorc, Delapouite and others, game-icons.net (CC-BY 3.0)"),
    ("VOICES, TYPE, ENGINE", "VCTK Corpus (CC-BY-4.0), Chatterbox (MIT), Barlow (SIL OFL), Bevy (MIT)"),
];

fn rebuild(mut commands: Commands, mut menu: ResMut<Menu>, roots: Query<Entity, With<MenuRoot>>, settings: Res<Settings>, binds: Res<Binds>, rtx: Res<crate::rtx::RtxState>, sorry: Option<Res<crate::safety::Apology>>, kept: Res<crate::save::Kept>, (raids, inv, scrolls, art, solo): (Res<crate::raid::Raids>, Res<crate::items::Inventory>, Res<crate::inventory_ui::Scrolls>, Res<AssetServer>, Option<Res<crate::save::solo::Solo>>), (sheets, mut materials, portrait, mut dressed): (Res<crate::minimap::Sheets>, ResMut<Assets<crate::minimap::MapMaterial>>, Option<Res<crate::figure::Portrait>>, ResMut<crate::figure::Dressed>)) {
    if !menu.dirty {
        return;
    }
    menu.dirty = false;
    // You stand on the front screens as you stand in the save you'd go back to.
    // Online there's only the one of you, and that's who you are now.
    let out = menu.screen == Screen::Online;
    dressed.up = matches!(menu.screen, Screen::Main | Screen::Loading) || out && raids.stands();
    if out || menu.screen == Screen::Main || !dressed.up || !menu.load_save && !menu.started {
        dressed.inv = None;
    }
    for e in &roots {
        commands.entity(e).despawn();
    }
    let full = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
    match menu.screen {
        Screen::None => {}
        // The intro is drawn by cinema.rs.
        Screen::Intro => {}
        Screen::Main => {
            // (With friends there's one world, and it isn't kept here.)
            use crate::save::solo::Standing;
            let last = if kept.shared() { None } else { kept.peek() };
            dressed.inv = last.as_ref().map(|l| l.inventory.clone());
            menu.back_at = last.as_ref().map(|l| l.at);
            // Your game's on the server and nowhere else, so without it there's nothing to play.
            let without = match solo.as_ref().map(|s| s.standing()) {
                _ if kept.shared() || crate::save::here() => None,
                Some(Standing::There) => None,
                None => Some(["LOG IN TO PLAY", "Your game is kept on the server. Close this, open the launcher, log in, and press Play there."]),
                Some(Standing::Asking) => Some(["ONE MOMENT", "Getting your game from the server..."]),
                Some(Standing::Away) => Some(["CAN'T REACH THE SERVER", "Your game is kept there, so there's nothing to play until it answers. Check your connection. It's still trying."]),
                Some(Standing::Off(why)) => Some(["CAN'T PLAY JUST NOW", why.as_str()]),
            };
            let side = menu.side;
            commands.spawn((MenuRoot, GlobalZIndex(50), gloom(), Node { ..full.clone() })).with_children(|root| {
                stand(root, portrait.as_deref());
                if let Some(l) = last.as_ref().filter(|_| without.is_none()) {
                    // Who that is.
                    root.spawn(Node { position_type: PositionType::Absolute, left: px(60), width: px(500), bottom: px(74), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|c| {
                        c.spawn((Text::new(crate::level::title(l.level).1.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 24.0), LetterSpacing::Px(3.0), TextColor(INK), crate::hud::shadow()));
                        c.spawn((Text::new(format!("Level {}", l.level)), fonts::regular(14.0), TextColor(DIM), crate::hud::shadow()));
                    });
                }
                root.spawn(Node { position_type: PositionType::Absolute, width: percent(100), top: px(0), bottom: px(BAR), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, align_items: AlignItems::Center, row_gap: px(5), ..default() })
                .with_children(|p| {
                    let small = |t: String, c: Color| (Text::new(t), fonts::regular(14.0), TextColor(c), TextLayout::justify(Justify::Center), Node { max_width: px(470), margin: UiRect::bottom(px(8)), ..default() });
                    p.spawn((Text::new("ESCAPE FROM"), fonts::with(&fonts::TITLE_MEDIUM, 27.0), LetterSpacing::Px(15.0), TextColor(INK.with_alpha(0.75))));
                    p.spawn((Text::new("REDMARCH"), fonts::title(104.0), LetterSpacing::Px(8.0), TextColor(INK), Node { margin: UiRect::new(px(0), px(0), px(-14), px(30)), ..default() }));
                    if let Some([head, say]) = without {
                        p.spawn((Text::new(head), fonts::with(&fonts::TITLE_MEDIUM, 30.0), LetterSpacing::Px(3.0), TextColor(ACCENT)));
                        p.spawn(small(say.into(), INK.with_alpha(0.85)));
                    }
                    if let Some(l) = last.as_ref().filter(|_| without.is_none()) {
                        main_button(p, "RESUME", Btn::Continue);
                        p.spawn(small(format!("Day {}, {:02}:{:02}   {}", l.day, l.time.0, l.time.1, place_name(l.at)), DIM));
                    }
                    if kept.shared() {
                        main_button(p, "PLAY TOGETHER", Btn::Continue);
                        p.spawn(small(if menu.unreached { "Can't reach the server, and that's where your world is kept. Check your connection and try again" } else { "Your world with friends, as you all left it" }.into(), DIM));
                    } else if without.is_none() {
                        main_button(p, "NEW GAME", Btn::NewGame);
                    }
                    if raids.there() && !kept.shared() {
                        main_button(p, "ONLINE", Btn::Online);
                        p.spawn(small(if crate::raid::OPEN { "Into a city with other people. Keep what you get out with" } else { "Only you can see this, as the owner. It isn't open yet" }.into(), DIM));
                    }
                    if !crate::raid::OPEN && !raids.there() && !kept.shared() {
                        // (Not a button: there's nothing to press until it's ready.)
                        p.spawn((Text::new("ONLINE"), fonts::with(&fonts::TITLE_MEDIUM, 34.0), LetterSpacing::Px(4.0), TextColor(DIM.with_alpha(0.28))));
                        p.spawn(small("Being built. Not open yet".into(), DIM));
                    }
                    main_button(p, "SETTINGS", Btn::Settings);
                    main_button(p, "EXIT", Btn::Quit);
                    if let Some(sorry) = &sorry {
                        p.spawn((small(sorry.0.clone(), INK.with_alpha(0.85)),));
                    }
                });
                // Along the bottom, everything there is to look at.
                root.spawn((
                    Node { position_type: PositionType::Absolute, left: px(0), right: px(0), bottom: px(0), height: px(BAR), align_items: AlignItems::Stretch, padding: UiRect::horizontal(px(20)), border: UiRect::top(px(1)), ..default() },
                    BackgroundColor(Color::srgba(0.018, 0.020, 0.021, 0.96)),
                    BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.10)),
                ))
                .with_children(|b| {
                    let mut tabs = vec![("MAIN MENU", Side::Home), ("CREDITS", Side::Credits)];
                    // (With no game to show, what's new is up already.)
                    if last.is_some() {
                        tabs.insert(1, ("WHAT'S NEW", Side::News));
                    }
                    for (name, s) in tabs {
                        let on = side == s || s == Side::Home && side == Side::Overwrite;
                        b.spawn((
                            Interaction::default(),
                            bevy::ui::FocusPolicy::Block,
                            Btn::Show(s),
                            Node { padding: UiRect::horizontal(px(24)), align_items: AlignItems::Center, border: UiRect::left(px(2)), ..default() },
                            BorderColor::all(Color::NONE),
                            BackgroundColor(Color::NONE),
                        ))
                        .with_child((Text::new(name), fonts::with(&fonts::TITLE_MEDIUM, 17.0), LetterSpacing::Px(2.0), TextColor(if on { INK } else { DIM })));
                    }
                    b.spawn(Node { flex_grow: 1.0, ..default() });
                    b.spawn(Node { align_items: AlignItems::Center, ..default() }).with_child((Text::new(format!("Demo build {BUILD}")), fonts::regular(12.0), TextColor(DIM)));
                });
                let card = |w: f32| {
                    (
                        Node { position_type: PositionType::Absolute, right: px(56), bottom: px(BAR + 34.0), width: px(w), flex_direction: FlexDirection::Column, padding: UiRect::all(px(22)), row_gap: px(10), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), ..default() },
                        BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.80)),
                        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.09)),
                    )
                };
                match (side, &last) {
                    (Side::Overwrite, Some(l)) => {
                        root.spawn(card(430.0)).with_children(|c| {
                            c.spawn((Text::new("START AGAIN?"), fonts::title(30.0), LetterSpacing::Px(3.0), TextColor(INK)));
                            c.spawn((Text::new(format!("There's one save slot. Your game on day {} is lost as soon as this one saves.", l.day)), fonts::regular(16.0), TextColor(INK.with_alpha(0.85))));
                            c.spawn(Node { column_gap: px(10), margin: UiRect::top(px(8)), ..default() }).with_children(|r| {
                                button(r, "Start a new game", Btn::StartAfresh, 210.0, 17.0);
                                button(r, "Keep my game", Btn::Side(Side::Home), 170.0, 17.0);
                            });
                        });
                    }
                    (Side::Credits, _) => {
                        root.spawn(card(430.0)).with_children(|c| {
                            c.spawn((Text::new("CREDITS"), fonts::title(30.0), LetterSpacing::Px(3.0), TextColor(INK)));
                            for (what, who) in CREDITS {
                                c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(1), ..default() }).with_children(|r| {
                                    r.spawn((Text::new(what), fonts::bold(12.0), LetterSpacing::Px(1.5), TextColor(ACCENT)));
                                    r.spawn((Text::new(who), fonts::regular(14.0), TextColor(INK.with_alpha(0.85))));
                                });
                            }
                        });
                    }
                    (Side::Home, Some(l)) => last_game(root, card(330.0), l),
                    _ => {
                        root.spawn(card(440.0)).with_children(|c| {
                            c.spawn((Text::new("WHAT'S NEW"), fonts::title(30.0), LetterSpacing::Px(3.0), TextColor(INK)));
                            for (what, how) in NEWS {
                                c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(1), ..default() }).with_children(|r| {
                                    r.spawn((Text::new(what), fonts::bold(15.0), TextColor(ACCENT)));
                                    r.spawn((Text::new(how), fonts::regular(14.0), TextColor(INK.with_alpha(0.85))));
                                });
                            }
                        });
                    }
                }
            });
        }
        Screen::Online => {
            commands.spawn((MenuRoot, GlobalZIndex(50), full.clone())).with_children(|root| online(root, &raids, &inv, &scrolls, &art, portrait.as_deref(), (&sheets, &mut materials)));
        }
        Screen::Paused => {
            let keys: Vec<(String, &str)> = Action::ALL.iter().filter(|a| binds.has(**a)).map(|a| (binds.name(*a), a.label())).collect();
            commands
                .spawn((
                    MenuRoot,
                    GlobalZIndex(50),
                    BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(Color::srgba(0.01, 0.012, 0.01, 0.93), 0.0), ColorStop::percent(Color::srgba(0.01, 0.012, 0.01, 0.62), 55.0), ColorStop::percent(Color::srgba(0.01, 0.012, 0.01, 0.50), 100.0)])),
                    Node { align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, padding: UiRect::horizontal(px(96)), ..full },
                ))
                .with_children(|root| {
                    root.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }).with_children(|p| {
                        p.spawn((Text::new(if kept.shared() || kept.online { "MENU" } else { "PAUSED" }), fonts::title(72.0), LetterSpacing::Px(6.0), TextColor(INK), Node { margin: UiRect::bottom(px(18)), ..default() }));
                        big_button(p, "RESUME", Btn::Resume);
                        if !kept.online {
                            big_button(p, "SAVE GAME", Btn::SaveGame);
                        }
                        big_button(p, "SETTINGS", Btn::Settings);
                        big_button(p, if kept.online { "QUIT" } else if kept.stuck { "QUIT WITHOUT SAVING" } else if kept.leaving.is_some() { "SAVING..." } else { "SAVE AND QUIT" }, Btn::Quit);
                        if kept.stuck {
                            p.spawn((Text::new("Your last save hasn't reached the server. It's still trying, and the game will close by itself once it's there."), fonts::regular(16.0), TextColor(ACCENT), Node { max_width: px(400), margin: UiRect::left(px(20)), ..default() }));
                        }
                        if kept.online {
                            p.spawn((Text::new("The raid goes on without you. You lose what's on you a minute after you've gone."), fonts::regular(14.0), TextColor(ACCENT.with_alpha(0.85)), Node { max_width: px(330), margin: UiRect::left(px(20)), ..default() }));
                        }
                    });
                    // Every key, so nobody has to go looking.
                    root.spawn((Node { width: px(560), flex_wrap: FlexWrap::Wrap, column_gap: px(24), row_gap: px(6), padding: UiRect::all(px(22)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.72)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.08)))).with_children(|g| {
                        for (k, what) in keys {
                            g.spawn(Node { width: px(244), column_gap: px(10), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                                r.spawn((Node { width: px(74), justify_content: JustifyContent::Center, padding: UiRect::vertical(px(2)), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.08)))).with_child((Text::new(k), fonts::bold(12.0), TextColor(ACCENT)));
                                r.spawn((Text::new(what), fonts::regular(13.0), TextColor(INK.with_alpha(0.85))));
                            });
                        }
                    });
                });
        }
        Screen::Loading => {
            commands.spawn((MenuRoot, GlobalZIndex(50), gloom(), full)).with_children(|root| {
                stand(root, portrait.as_deref());
                // (Into a raid it isn't where the shelter is.)
                let raid = menu.drop.is_some();
                let g = raids.ground();
                let lines = if raid { ["ONLINE RAID".to_string(), g.name.to_uppercase(), format!("{} minutes. {}", g.mins, g.about)] } else { default() };
                let looks = [
                    (fonts::with(&fonts::TITLE_MEDIUM, 17.0), LetterSpacing::Px(4.0), TextColor(DIM), TextLayout::justify(Justify::Center), Node { margin: UiRect::top(px(16)), ..default() }),
                    (fonts::title(84.0), LetterSpacing::Px(5.0), TextColor(INK), TextLayout::justify(Justify::Center), Node { margin: UiRect::top(px(-6)), ..default() }),
                    (fonts::regular(17.0), LetterSpacing::Px(0.0), TextColor(DIM), TextLayout::justify(Justify::Center), Node { max_width: px(560), margin: UiRect::bottom(px(46)), ..default() }),
                ];
                root.spawn(Node { position_type: PositionType::Absolute, left: percent(34), right: px(0), top: px(0), bottom: px(120), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|p| {
                    p.spawn((Text::new("DEPLOYING ON LOCATION"), fonts::with(&fonts::TITLE_MEDIUM, 24.0), LetterSpacing::Px(5.0), TextColor(ACCENT)));
                    for (n, (line, look)) in lines.into_iter().zip(looks).enumerate() {
                        let mut e = p.spawn((Text::new(line), look));
                        if !raid {
                            e.insert(Bound(n as u8));
                        }
                    }
                    p.spawn((LoadSays::What, Text::new(""), fonts::with(&fonts::TITLE_MEDIUM, 22.0), LetterSpacing::Px(4.0), TextColor(INK.with_alpha(0.85))));
                    p.spawn((LoadSays::Clock, Text::new("00:00.0"), fonts::title(56.0), LetterSpacing::Px(3.0), TextColor(INK)));
                });
                root.spawn(Node { position_type: PositionType::Absolute, left: px(60), right: px(60), bottom: px(38), flex_direction: FlexDirection::Column, row_gap: px(12), ..default() }).with_children(|p| {
                    p.spawn(Node { column_gap: px(14), align_items: AlignItems::Baseline, ..default() }).with_children(|r| {
                        r.spawn((Text::new("TIP"), fonts::bold(14.0), LetterSpacing::Px(3.0), TextColor(ACCENT)));
                        r.spawn((LoadTip, Text::new(if raid { RAID_TIPS[0] } else { TIPS[if menu.load_save { 7 } else { 1 }] }), fonts::regular(17.0), TextColor(INK.with_alpha(0.9))));
                    });
                    p.spawn((Node { width: percent(100), height: px(3), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)))).with_children(|b| {
                        b.spawn((LoadBar, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(INK)));
                    });
                });
            });
        }
        Screen::Settings => {
            let rtx_ok = rtx.supported && cfg!(feature = "rtx");
            let rebinding = menu.rebinding;
            let tab = menu.tab;
            let bg = if menu.started { Color::srgba(0.0, 0.0, 0.0, 0.6) } else { Color::srgba(0.02, 0.025, 0.02, 0.85) };
            commands.spawn((MenuRoot, GlobalZIndex(50), BackgroundColor(bg), Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..full })).with_children(|root| {
                root.spawn((
                    Node { width: px(960), max_height: percent(94), flex_direction: FlexDirection::Column, padding: UiRect::axes(px(30), px(22)), row_gap: px(2), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), ..default() },
                    BackgroundColor(Color::srgba(0.04, 0.045, 0.04, 0.96)),
                    BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.08)),
                ))
                .with_children(|p| {
                    p.spawn(Node { align_items: AlignItems::Center, column_gap: px(10), margin: UiRect::bottom(px(12)), ..default() }).with_children(|t| {
                        t.spawn((Text::new("SETTINGS"), fonts::title(38.0), LetterSpacing::Px(4.0), TextColor(INK), Node { margin: UiRect::right(px(26)), ..default() }));
                        for (i, name) in ["GRAPHICS", "CONTROLS", "SOUND", "GAME"].iter().enumerate() {
                            let on = tab == i as u8;
                            t.spawn((
                                Interaction::default(),
                                bevy::ui::FocusPolicy::Block,
                                Btn::Tab(i as u8),
                                Node { padding: UiRect::axes(px(16), px(8)), border: UiRect::left(px(2)), ..default() },
                                BorderColor::all(Color::NONE),
                                BackgroundColor(Color::NONE),
                            ))
                            .with_child((Text::new(*name), fonts::with(&fonts::TITLE_MEDIUM, 20.0), LetterSpacing::Px(2.0), TextColor(if on { ACCENT } else { DIM })));
                        }
                    });
                    let rows: &[Row] = [&GRAPHICS_ROWS[..], &INPUT_ROWS, &SOUND_ROWS, &GAME_ROWS][tab.min(3) as usize];
                    for (i, row) in rows.iter().enumerate() {
                        let (label, value) = row_text(&settings, *row, rtx_ok);
                        p.spawn((Node { align_items: AlignItems::Center, column_gap: px(4), height: px(39), padding: UiRect::horizontal(px(12)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if i % 2 == 0 { 0.022 } else { 0.0 })))).with_children(|r| {
                            r.spawn(Node { width: px(560), column_gap: px(14), align_items: AlignItems::Baseline, ..default() }).with_children(|t| {
                                t.spawn((Text::new(label), font(16.0), TextColor(INK), Node { width: px(236), flex_shrink: 0.0, ..default() }));
                                t.spawn((Text::new(row_hint(*row)), font(12.0), TextColor(DIM.with_alpha(0.4))));
                            });
                            button(r, "<", Btn::Cycle(*row, -1), 38.0, 16.0);
                            r.spawn(Node { width: px(210), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(4), ..default() }).with_children(|v| {
                                v.spawn((Text::new(value), font(15.0), TextColor(ACCENT)));
                                if let Some(k) = row_level(&settings, *row) {
                                    v.spawn((Node { width: px(160), height: px(3), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)))).with_child((Node { width: percent(k.clamp(0.0, 1.0) * 100.0), height: percent(100), ..default() }, BackgroundColor(ACCENT)));
                                }
                            });
                            button(r, ">", Btn::Cycle(*row, 1), 38.0, 16.0);
                        });
                    }
                    if tab == 1 {
                        p.spawn((Text::new("KEY BINDINGS  (click one, then press the new key. Delete leaves it off, Esc cancels)"), font(13.0), TextColor(DIM), Node { margin: UiRect::vertical(px(12)), ..default() }));
                        p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(14), row_gap: px(1), ..default() }).with_children(|g| {
                            for a in Action::ALL {
                                g.spawn((Node { width: px(288), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, padding: UiRect::left(px(10)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.02)))).with_children(|r| {
                                    r.spawn((Text::new(a.label()), font(14.0), TextColor(INK)));
                                    let k = if rebinding == Some(a) { "press a key".to_string() } else { binds.name(a) };
                                    button(r, &k, Btn::Rebind(a), 112.0, 14.0);
                                });
                            }
                        });
                    }
                    p.spawn(Node { column_gap: px(10), margin: UiRect::top(px(18)), ..default() }).with_children(|b| {
                        button(b, "Back", Btn::Back, 160.0, 17.0);
                        button(b, "Reset to defaults", Btn::Defaults, 240.0, 17.0);
                    });
                });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_landing_words_type_out() {
        assert_eq!(["", "MA", "MARKET ROW"].to_vec(), [-1.0, 2.5 / TYPING, 99.0].map(|t| typed("MARKET ROW", t)).to_vec());
        let mut m = Menu::playing();
        (m.arriving, m.t) = (true, 1.0);
        assert_eq!(loading_says(&m, 1.0, false, false), ("GET READY", "00:02.0".to_string()));
        (m.arriving, m.t) = (false, 72.35);
        assert_eq!(loading_says(&m, 0.4, true, false), ("LOADING OBJECTS", "01:12.3".to_string()));
    }

    /// One Esc shuts the crate, and it takes another to open the menu, whichever system goes first.
    #[test]
    fn esc_does_one_thing_at_a_time() {
        fn shut(keys: Res<ButtonInput<KeyCode>>, mut mode: ResMut<UiMode>) {
            if *mode == UiMode::Inventory && keys.just_pressed(KeyCode::Escape) {
                *mode = UiMode::Play;
            }
        }
        for first in [true, false] {
            let mut app = App::new();
            app.insert_resource(Menu::playing()).insert_resource(UiMode::Inventory).init_resource::<ButtonInput<KeyCode>>();
            if first {
                app.add_systems(Update, (shut, pause_key).chain());
            } else {
                app.add_systems(Update, (pause_key, shut).chain());
            }
            let press = |app: &mut App, down: bool| {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.clear();
                if down { keys.press(KeyCode::Escape) } else { keys.release(KeyCode::Escape) }
                app.update();
                *app.world().resource::<UiMode>()
            };
            press(&mut app, false);
            assert_eq!(press(&mut app, true), UiMode::Play);
            assert_eq!(press(&mut app, false), UiMode::Play);
            assert_eq!(press(&mut app, true), UiMode::Menu);
        }
    }
}
