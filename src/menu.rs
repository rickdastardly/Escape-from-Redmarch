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
    settings::{Action, Binds, DisplayMode, KEYS, RESOLUTIONS, Settings, key_name},
};
use bevy::{app::AppExit, prelude::*, text::LetterSpacing};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Intro,
    Main,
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
    dirty: bool,
    load_save: bool,
    pub(crate) started: bool,
    hidden: Vec<Entity>,
}

/// The front-end systems; the cinematic camera runs after them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MenuSet;

impl Menu {
    /// A menu that's already in play (for tests).
    #[cfg(test)]
    pub(crate) fn playing() -> Self {
        Self { screen: Screen::None, back_to: Screen::Main, t: 0.0, tab: 0, rebinding: None, dirty: false, load_save: false, started: true, hidden: Vec::new() }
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
#[derive(Component)]
struct LoadBar;
#[derive(Component)]
struct LoadTip;

#[derive(Component, Clone, Copy, PartialEq)]
enum Btn {
    Continue,
    NewGame,
    Settings,
    Quit,
    Resume,
    SaveGame,
    Back,
    Tab(u8),
    Cycle(Row, i32),
    Rebind(Action),
    Defaults,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Row {
    Display,
    Resolution,
    Vsync,
    Shadows,
    Post,
    Rtx,
    Fov,
    Brightness,
    Sensitivity,
    Volume,
    CtrlCrouch,
}

const GRAPHICS_ROWS: [Row; 8] = [Row::Display, Row::Resolution, Row::Vsync, Row::Shadows, Row::Post, Row::Rtx, Row::Fov, Row::Brightness];
const INPUT_ROWS: [Row; 3] = [Row::Sensitivity, Row::Volume, Row::CtrlCrouch];

pub(crate) const TIPS: [&str; 20] = [
    "Scavs hold Market Row, south of the shelter. Follow the dirt track.",
    "Crouch behind cover: scavs aim at what they can see.",
    "Build before your first night. Raids come after dark.",
    "Your gear stays on your body when you die. Go back for it.",
    "Press K with a rifle out to swap its parts at the bench.",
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
    "Pick fibre plants with E. Crafting needs more of it than you think.",
    "Redmarch has eight territories. The Respite lies beyond the last.",
    "Friendly survivors won't shoot first. Scavs will.",
    "Search every container. Some hide things in the second look.",
];

const SAVE_FILE: &str = "saves/holdout.ron";
const INK: Color = Color::srgb(0.86, 0.84, 0.76);
const DIM: Color = Color::srgba(0.86, 0.84, 0.76, 0.55);
const ACCENT: Color = Color::srgb(0.78, 0.62, 0.3);

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        let showcase = std::env::var("HOLDOUT_SHOWCASE").is_ok();
        let skip = showcase || std::env::var("HOLDOUT_SKIP_MENU").is_ok();
        app.insert_resource(Menu {
            screen: if skip { Screen::None } else { Screen::Intro },
            back_to: Screen::Main,
            t: 0.0,
            tab: 0,
            rebinding: None,
            dirty: true,
            load_save: false,
            started: skip,
            hidden: Vec::new(),
        })
        .add_systems(Startup, move |mut mode: ResMut<UiMode>| {
            if !skip {
                *mode = UiMode::Menu;
            }
        })
        .add_systems(Update, (pause_key.before(crate::guns::mod_panel), rebind_key, buttons, tick, rebuild, hover, hide_hud).chain().in_set(MenuSet));
    }
}

/// Esc in play opens the pause menu; Esc in a menu goes back.
fn pause_key(keys: Res<ButtonInput<KeyCode>>, mut menu: ResMut<Menu>, mut mode: ResMut<UiMode>, panel: Res<crate::guns::ModPanel>) {
    if !keys.just_pressed(KeyCode::Escape) || menu.rebinding.is_some() {
        return;
    }
    match menu.screen {
        Screen::None if *mode == UiMode::Play && !panel.open => {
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
    if let Some(k) = keys.get_just_pressed().find(|k| KEYS.iter().any(|(c, _)| c == *k)) {
        binds.set(a, *k);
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
    mut exit: MessageWriter<AppExit>,
    mut save: MessageWriter<crate::save::SaveRequest>,
    rtx: Res<crate::rtx::RtxState>,
) {
    for (i, b) in &q {
        if *i != Interaction::Pressed {
            continue;
        }
        match *b {
            Btn::Continue => {
                menu.load_save = true;
                menu.go(Screen::Loading);
            }
            Btn::NewGame => {
                menu.load_save = false;
                menu.go(Screen::Loading);
            }
            Btn::Settings => {
                menu.back_to = menu.screen;
                menu.go(Screen::Settings);
            }
            Btn::Quit => {
                exit.write(AppExit::Success);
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
                settings.save(&binds);
                menu.dirty = true;
            }
        }
    }
}

fn cycle(s: &mut Settings, row: Row, d: i32, rtx_ok: bool) {
    let wrap = |v: i32, n: i32| v.rem_euclid(n);
    match row {
        Row::Display => {
            let modes = [DisplayMode::Windowed, DisplayMode::Borderless, DisplayMode::Fullscreen];
            let i = modes.iter().position(|m| *m == s.display).unwrap_or(0) as i32;
            s.display = modes[wrap(i + d, 3) as usize];
        }
        Row::Resolution => s.resolution = wrap(s.resolution as i32 + d, RESOLUTIONS.len() as i32) as usize,
        Row::Vsync => s.vsync = !s.vsync,
        Row::Shadows => s.shadows = wrap(s.shadows as i32 + d, 3) as u8,
        Row::Post => s.post_high = !s.post_high,
        Row::Rtx => s.rtx = rtx_ok && !s.rtx,
        Row::Fov => s.fov = (s.fov + d as f32 * 2.0).clamp(60.0, 100.0),
        Row::Brightness => s.brightness = ((s.brightness + d as f32 * 0.25) * 4.0).round().clamp(-6.0, 6.0) / 4.0,
        Row::Sensitivity => s.sensitivity = ((s.sensitivity + d as f32 * 0.1) * 10.0).round().clamp(2.0, 40.0) / 10.0,
        Row::Volume => s.volume = ((s.volume + d as f32 * 0.1) * 10.0).round().clamp(0.0, 10.0) / 10.0,
        Row::CtrlCrouch => s.ctrl_crouch = !s.ctrl_crouch,
    }
}

fn row_text(s: &Settings, row: Row, rtx_ok: bool) -> (&'static str, String) {
    let on = |b: bool| if b { "On".to_string() } else { "Off".to_string() };
    match row {
        Row::Display => ("Display mode", format!("{:?}", s.display).replace("Borderless", "Borderless window")),
        Row::Resolution => {
            let (w, h) = RESOLUTIONS[s.resolution.min(RESOLUTIONS.len() - 1)];
            ("Resolution (windowed)", format!("{w} x {h}"))
        }
        Row::Vsync => ("VSync", on(s.vsync)),
        Row::Shadows => ("Shadow quality", ["Low", "Medium", "High"][s.shadows.min(2) as usize].to_string()),
        Row::Post => ("Anti-aliasing", if s.post_high { "TAA (smooth)".into() } else { "FXAA (sharper)".into() }),
        Row::Rtx => ("Ray tracing (RTX preview, grainy)", if rtx_ok { on(s.rtx) } else { "Not available".into() }),
        Row::Fov => ("Field of view", format!("{:.0}", s.fov)),
        Row::Brightness => ("Brightness", format!("{:+.2}", s.brightness)),
        Row::Sensitivity => ("Mouse sensitivity", format!("{:.1}", s.sensitivity)),
        Row::Volume => ("Master volume", format!("{:.0}%", s.volume * 100.0)),
        Row::CtrlCrouch => ("Left Ctrl also crouches", on(s.ctrl_crouch)),
    }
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
    mut tip: Query<&mut Text, With<LoadTip>>,
    mut player: Query<(&mut Player, &mut Transform), Without<crate::player::PlayerCamera>>,
    mut cam: Query<&mut Transform, With<crate::player::PlayerCamera>>,
    cine: Res<crate::cinema::Cine>,
    scavs: Option<Res<crate::ai::ScavAssets>>,
    server: Res<AssetServer>,
    mut save: MessageWriter<crate::save::SaveRequest>,
    mut notify: MessageWriter<crate::Notify>,
) {
    let dt = real.delta_secs().min(0.1);
    menu.t += dt;
    let in_menu = menu.screen != Screen::None;
    if in_menu && !virt.is_paused() {
        virt.pause();
    } else if !in_menu && virt.is_paused() {
        virt.unpause();
    }
    if menu.screen != Screen::Loading {
        return;
    }
    let assets = scavs.map(|s| s.load_progress(&server)).unwrap_or(1.0);
    let time = (menu.t / LOAD_MIN).min(1.0);
    let k = assets.min(time);
    for mut n in &mut bar {
        n.width = percent(k * 100.0);
    }
    let first = if menu.load_save { 7 } else { 1 };
    for mut t in &mut tip {
        let s = TIPS[((menu.t / 4.5) as usize + first) % TIPS.len()];
        if t.0 != s {
            t.0 = s.to_string();
        }
    }
    if k >= 1.0 || menu.t > 25.0 {
        // Back to the shelter before a save moves the player anywhere else.
        if let (Ok((mut p, mut tr)), Ok(mut ct)) = (player.single_mut(), cam.single_mut()) {
            crate::cinema::go_home(&cine, &mut p, &mut tr, &mut ct);
        }
        if menu.load_save {
            save.write(crate::save::SaveRequest::Load);
        } else {
            notify.write(crate::Notify("Scavs hold Market Row, south of here. Follow the dirt track.".into()));
        }
        menu.started = true;
        menu.go(Screen::None);
        *mode = UiMode::Play;
    }
}

/// Shortest time on the loading screen, so there's time to read a tip.
const LOAD_MIN: f32 = 5.0;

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

/// A main-menu button: condensed capitals.
fn big_button(p: &mut ChildSpawnerCommands, label: &str, b: Btn) {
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

fn hover(mut q: Query<(&Interaction, &mut BackgroundColor, &mut BorderColor), With<Btn>>) {
    for (i, mut bg, mut border) in &mut q {
        let (b, e) = match i {
            Interaction::Pressed => (Color::srgba(0.78, 0.62, 0.3, 0.35), ACCENT),
            Interaction::Hovered => (Color::srgba(1.0, 1.0, 1.0, 0.08), ACCENT),
            Interaction::None => (Color::NONE, Color::NONE),
        };
        bg.0 = b;
        *border = BorderColor::all(e);
    }
}

/// Hide the in-game HUD behind full menus (but not the pause menu's dimmed game view).
fn hide_hud(mut menu: ResMut<Menu>, mut nodes: Query<(Entity, &mut Node), (Without<ChildOf>, Without<MenuRoot>, Without<crate::cinema::CineUi>)>) {
    let hide = matches!(menu.screen, Screen::Intro | Screen::Main | Screen::Loading) || (menu.screen == Screen::Settings && !menu.started);
    if hide {
        for (e, mut n) in &mut nodes {
            if n.display != Display::None {
                n.display = Display::None;
                menu.hidden.push(e);
            }
        }
    } else if !menu.hidden.is_empty() {
        for e in std::mem::take(&mut menu.hidden) {
            if let Ok((_, mut n)) = nodes.get_mut(e) {
                n.display = Display::Flex;
            }
        }
    }
}

fn rebuild(mut commands: Commands, mut menu: ResMut<Menu>, roots: Query<Entity, With<MenuRoot>>, settings: Res<Settings>, binds: Res<Binds>, rtx: Res<crate::rtx::RtxState>) {
    if !menu.dirty {
        return;
    }
    menu.dirty = false;
    for e in &roots {
        commands.entity(e).despawn();
    }
    let full = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
    match menu.screen {
        Screen::None => {}
        // The intro is drawn by cinema.rs.
        Screen::Intro => {}
        Screen::Main => {
            let has_save = std::path::Path::new(SAVE_FILE).exists();
            commands.spawn((MenuRoot, GlobalZIndex(50), Node { ..full.clone() })).with_children(|root| {
                root.spawn((
                    Node { width: px(700), height: percent(100), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, padding: UiRect::left(px(96)), row_gap: px(6), ..default() },
                    BackgroundGradient::from(LinearGradient::to_right(vec![
                        ColorStop::percent(Color::srgba(0.01, 0.012, 0.01, 0.94), 0.0),
                        ColorStop::percent(Color::srgba(0.01, 0.012, 0.01, 0.8), 45.0),
                        ColorStop::percent(Color::srgba(0.01, 0.012, 0.01, 0.0), 100.0),
                    ])),
                ))
                .with_children(|p| {
                    p.spawn((Text::new("ESCAPE FROM"), fonts::with(&fonts::TITLE_MEDIUM, 26.0), LetterSpacing::Px(12.0), TextColor(ACCENT)));
                    p.spawn((Text::new("REDMARCH"), fonts::title(104.0), LetterSpacing::Px(6.0), TextColor(INK), Node { margin: UiRect::top(px(-14)), ..default() }));
                    p.spawn((Text::new("2063. Thirty years after the war."), fonts::regular(17.0), TextColor(DIM), Node { margin: UiRect::new(px(4), px(0), px(-6), px(48)), ..default() }));
                    if has_save {
                        big_button(p, "CONTINUE", Btn::Continue);
                    }
                    big_button(p, "NEW GAME", Btn::NewGame);
                    big_button(p, "SETTINGS", Btn::Settings);
                    big_button(p, "QUIT", Btn::Quit);
                    p.spawn((
                        Text::new("Demo build 14.  Voices: Kokoro TTS (Apache 2.0).\nGuns, people and textures: see the credits (F1 in game)."),
                        fonts::regular(12.0),
                        TextColor(DIM),
                        Node { margin: UiRect::top(px(70)), ..default() },
                    ));
                });
            });
        }
        Screen::Paused => {
            commands
                .spawn((MenuRoot, GlobalZIndex(50), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)), Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: px(6), ..full }))
                .with_children(|p| {
                    p.spawn((Text::new("PAUSED"), fonts::title(52.0), LetterSpacing::Px(6.0), TextColor(INK), Node { margin: UiRect::bottom(px(24)), ..default() }));
                    button(p, "Resume", Btn::Resume, 260.0, 20.0);
                    button(p, "Save game", Btn::SaveGame, 260.0, 20.0);
                    button(p, "Settings", Btn::Settings, 260.0, 20.0);
                    button(p, "Quit to desktop", Btn::Quit, 260.0, 20.0);
                });
        }
        Screen::Loading => {
            commands
                .spawn((
                    MenuRoot,
                    GlobalZIndex(50),
                    BackgroundGradient::from(LinearGradient::to_top(vec![
                        ColorStop::percent(Color::srgba(0.0, 0.0, 0.0, 0.92), 0.0),
                        ColorStop::percent(Color::srgba(0.0, 0.0, 0.0, 0.62), 32.0),
                        ColorStop::percent(Color::srgba(0.0, 0.0, 0.0, 0.0), 68.0),
                    ])),
                    Node { flex_direction: FlexDirection::Column, justify_content: JustifyContent::End, padding: UiRect::new(px(96), px(96), px(0), px(70)), row_gap: px(8), ..full },
                ))
                .with_children(|p| {
                    p.spawn((Text::new("TERRITORY 1 OF 8   /   REDMARCH"), fonts::with(&fonts::TITLE_MEDIUM, 17.0), LetterSpacing::Px(4.0), TextColor(ACCENT)));
                    p.spawn((Text::new("HOLLOW PINES"), fonts::title(88.0), LetterSpacing::Px(5.0), TextColor(INK), Node { margin: UiRect::top(px(-8)), ..default() }));
                    p.spawn((Text::new("Pine forest round the old shelters. Scavs hold Market Row to the south."), fonts::regular(18.0), TextColor(DIM), Node { margin: UiRect::new(px(3), px(0), px(-6), px(34)), ..default() }));
                    p.spawn(Node { column_gap: px(14), align_items: AlignItems::Baseline, max_width: px(900), ..default() }).with_children(|r| {
                        r.spawn((Text::new("TIP"), fonts::bold(14.0), LetterSpacing::Px(3.0), TextColor(ACCENT)));
                        r.spawn((LoadTip, Text::new(TIPS[if menu.load_save { 7 } else { 1 }]), fonts::regular(19.0), TextColor(INK.with_alpha(0.9))));
                    });
                    p.spawn((Node { width: px(560), height: px(2), margin: UiRect::top(px(14)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)))).with_children(|b| {
                        b.spawn((LoadBar, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(ACCENT)));
                    });
                    p.spawn((Text::new(if menu.load_save { "Loading your last game..." } else { "Leaving the shelter..." }), fonts::regular(13.0), TextColor(DIM)));
                });
        }
        Screen::Settings => {
            let rtx_ok = rtx.supported && cfg!(feature = "rtx");
            let rebinding = menu.rebinding;
            let tab = menu.tab;
            let bg = if menu.started { Color::srgba(0.0, 0.0, 0.0, 0.6) } else { Color::srgba(0.02, 0.025, 0.02, 0.85) };
            commands.spawn((MenuRoot, GlobalZIndex(50), BackgroundColor(bg), Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..full })).with_children(|root| {
                root.spawn((
                    Node { width: px(900), max_height: percent(92), flex_direction: FlexDirection::Column, padding: UiRect::all(px(28)), row_gap: px(4), ..default() },
                    BackgroundColor(Color::srgba(0.05, 0.055, 0.05, 0.96)),
                ))
                .with_children(|p| {
                    p.spawn((Text::new("SETTINGS"), fonts::title(40.0), LetterSpacing::Px(4.0), TextColor(INK), Node { margin: UiRect::bottom(px(10)), ..default() }));
                    p.spawn(Node { column_gap: px(8), margin: UiRect::bottom(px(14)), ..default() }).with_children(|t| {
                        for (i, name) in ["Graphics", "Controls"].iter().enumerate() {
                            let label = if tab == i as u8 { format!("[ {name} ]") } else { name.to_string() };
                            button(t, &label, Btn::Tab(i as u8), 180.0, 17.0);
                        }
                    });
                    let rows: &[Row] = if tab == 0 { &GRAPHICS_ROWS } else { &INPUT_ROWS };
                    for row in rows {
                        let (label, value) = row_text(&settings, *row, rtx_ok);
                        p.spawn(Node { align_items: AlignItems::Center, column_gap: px(6), ..default() }).with_children(|r| {
                            r.spawn((Text::new(label), font(15.0), TextColor(INK), Node { width: px(300), ..default() }));
                            button(r, "<", Btn::Cycle(*row, -1), 40.0, 15.0);
                            r.spawn((Text::new(value), font(15.0), TextColor(ACCENT), TextLayout::justify(Justify::Center), Node { width: px(200), justify_content: JustifyContent::Center, ..default() }));
                            button(r, ">", Btn::Cycle(*row, 1), 40.0, 15.0);
                        });
                    }
                    if tab == 1 {
                        p.spawn((Text::new("KEY BINDINGS  (click one, then press the new key; Esc cancels)"), font(13.0), TextColor(DIM), Node { margin: UiRect::vertical(px(12)), ..default() }));
                        p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(20), row_gap: px(0), ..default() }).with_children(|g| {
                            for a in Action::ALL {
                                g.spawn(Node { width: px(410), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                                    r.spawn((Text::new(a.label()), font(14.0), TextColor(INK), Node { width: px(200), ..default() }));
                                    let k = if rebinding == Some(a) { "press a key...".to_string() } else { key_name(binds.key(a)).to_string() };
                                    button(r, &k, Btn::Rebind(a), 190.0, 14.0);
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
