//! In-game HUD in a deliberately sparse military-sim style: no crosshair on guns, approximate
//! magazine readout, small survival bars and a death screen.

use crate::{
    Notify, UiMode,
    building::{BuildState, PIECES},
    items::Inventory,
    player::{Focus, Vitals},
    sky::DayClock,
    weapons::Hands,
};
use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct Notifications(pub Vec<(String, f32)>);

#[derive(Resource)]
pub struct HelpTimer(pub f32);

#[derive(Component)]
struct HurtOverlay;
#[derive(Component)]
struct Dot;
#[derive(Component)]
struct PromptBox;

/// The words of the prompt under the crosshair: the key (true), and what it does.
#[derive(Component)]
struct Prompt(bool);
/// One survival stat row: 0 health, 1 energy, 2 hydration, 3 stamina.
#[derive(Component)]
struct Bar(u8);
/// The pale strip behind a bar that drains slowly, so a sudden loss is easy to see.
#[derive(Component)]
struct BarTrail(u8, f32);
#[derive(Component)]
struct BarValue(u8);
#[derive(Component)]
struct BarIcon(u8);
#[derive(Component)]
struct BarState(u8);
#[derive(Component)]
struct LoadText;
#[derive(Component)]
struct LoadIcon;
#[derive(Component)]
struct BuildPanel;
#[derive(Component)]
struct BuildCard(usize);
#[derive(Component)]
enum BuildLine {
    /// The piece of yours you're looking at, and what mending or rebuilding it takes.
    Over,
    Keys,
    Cost,
    About,
    Status,
}
#[derive(Component)]
struct WeaponText;
#[derive(Component)]
struct ClockText;
#[derive(Component)]
struct NotifyText;
#[derive(Component)]
struct DeathScreen;
/// A line on it, faded in one after another.
#[derive(Component)]
struct DeathText(u8);
#[derive(Component)]
struct Help;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((crate::minimap::MinimapPlugin, crate::body_hud::BodyHudPlugin))
            .init_resource::<Notifications>()
            .insert_resource(HelpTimer(16.0))
            .add_systems(Startup, setup_hud.in_set(crate::StartupSet::Late))
            .add_systems(Update, (collect_notifications, hurt, crosshair_and_prompt, bars, load_text, weapon_text, clock_text, notify_text, build_panel, death_screen, help));
    }
}

/// The game's text face (Barlow Medium, see fonts.rs).
pub fn font(size: f32) -> TextFont {
    crate::fonts::with(&crate::fonts::BODY, size)
}

const DIM: Color = Color::srgba(0.82, 0.80, 0.72, 0.85);
const GOLD: Color = Color::srgb(0.93, 0.76, 0.36);

/// Bar colours, dark end to bright end: health, energy, hydration, stamina.
const VITAL_COLOURS: [(Color, Color); 4] = [
    (Color::srgb(0.62, 0.12, 0.10), Color::srgb(0.93, 0.30, 0.24)),
    (Color::srgb(0.66, 0.42, 0.10), Color::srgb(0.98, 0.74, 0.30)),
    (Color::srgb(0.12, 0.38, 0.66), Color::srgb(0.38, 0.72, 0.98)),
    (Color::srgb(0.36, 0.56, 0.22), Color::srgb(0.70, 0.90, 0.44)),
];

fn setup_hud(mut commands: Commands, mut images: ResMut<Assets<Image>>, art: Res<crate::body_hud::BodyArt>) {
    commands.spawn((
        crate::menu::ShownDead,
        HurtOverlay,
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        BackgroundColor(Color::NONE),
        Pickable::IGNORE,
        GlobalZIndex(4),
    ));
    // Centre: dot and interaction prompt.
    commands
        .spawn((Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }, Pickable::IGNORE))
        .with_children(|p| {
            p.spawn((Dot, Node { width: px(3), height: px(3), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.7))));
            let row = Node { position_type: PositionType::Absolute, top: percent(56), align_items: AlignItems::Center, column_gap: px(9), padding: UiRect::new(px(6), px(12), px(4), px(4)), border_radius: BorderRadius::all(px(4)), ..default() };
            p.spawn((PromptBox, row, BackgroundColor(Color::srgba(0.03, 0.035, 0.035, 0.55)), Visibility::Hidden)).with_children(|r| {
                r.spawn((Node { min_width: px(24), height: px(22), padding: UiRect::horizontal(px(6)), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgba(0.93, 0.92, 0.88, 0.92))))
                    .with_child((Prompt(true), Text::new(""), font(14.0), TextColor(Color::srgb(0.08, 0.09, 0.09))));
                r.spawn((Prompt(false), Text::new(""), font(15.0), TextColor(Color::srgb(0.93, 0.92, 0.88)), shadow()));
            });
        });
    // Bottom left: survival panel. Icons, a bar with a slow "damage trail", the number, and a
    // word when something is running low.
    let hud_png = |bytes: &[u8], images: &mut Assets<Image>| {
        Image::from_buffer(bytes, bevy::image::ImageType::Extension("png"), bevy::image::CompressedImageFormats::NONE, true, bevy::image::ImageSampler::linear(), bevy::asset::RenderAssetUsages::RENDER_WORLD).ok().map(|i| images.add(i))
    };
    let icons = [
        hud_png(include_bytes!("../assets/icons/hud/health.png"), &mut images),
        hud_png(include_bytes!("../assets/icons/hud/energy.png"), &mut images),
        hud_png(include_bytes!("../assets/icons/hud/hydration.png"), &mut images),
        hud_png(include_bytes!("../assets/icons/hud/stamina.png"), &mut images),
    ];
    let weight_icon = hud_png(include_bytes!("../assets/icons/hud/weight.png"), &mut images);
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(18),
                bottom: px(18),
                align_items: AlignItems::Center,
                column_gap: px(13),
                padding: UiRect::new(px(12), px(16), px(11), px(11)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(Color::srgba(0.02, 0.025, 0.02, 0.62), 0), ColorStop::percent(Color::srgba(0.02, 0.025, 0.02, 0.38), 100)])),
            Pickable::IGNORE,
        ))
        .with_children(|panel| {
            crate::body_hud::figure(panel, &art, &crate::health::Body::default(), 138.0);
            panel.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(7), ..default() }, Pickable::IGNORE)).with_children(|p| {
            for i in 0..4u8 {
                let (lo, hi) = VITAL_COLOURS[i as usize];
                let h = if i == 0 { 12.0 } else { 9.0 };
                p.spawn(Node { align_items: AlignItems::Center, column_gap: px(9), ..default() }).with_children(|r| {
                    let mut icon = r.spawn((BarIcon(i), Node { width: px(20), height: px(20), ..default() }));
                    if let Some(img) = &icons[i as usize] {
                        icon.insert((ImageNode::new(img.clone()).with_color(hi), ));
                    }
                    r.spawn((
                        Node { width: px(196), height: px(h), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), overflow: Overflow::clip(), ..default() },
                        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
                        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.10)),
                    ))
                    .with_children(|b| {
                        b.spawn((BarTrail(i, 100.0), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, BackgroundColor(Color::srgba(1.0, 0.95, 0.85, 0.35))));
                        b.spawn((
                            Bar(i),
                            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), border_radius: BorderRadius::all(px(2)), ..default() },
                            BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(lo, 0), ColorStop::percent(hi, 100)])),
                        ))
                        .with_child((Node { position_type: PositionType::Absolute, width: percent(100), height: percent(38), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16))));
                    });
                    r.spawn((BarValue(i), Text::new("100"), font(if i == 0 { 15.0 } else { 13.0 }), TextColor(Color::srgb(0.93, 0.92, 0.88)), shadow(), Node { width: px(30), ..default() }, TextLayout::justify(Justify::Right)));
                    r.spawn((BarState(i), Text::new(""), font(11.0), TextColor(Color::srgb(0.95, 0.4, 0.32)), shadow()));
                });
            }
            // Arm strength: a thin strip tucked under the stamina bar.
            p.spawn((Node { width: px(196), height: px(4), margin: UiRect::new(px(29), px(0), px(-4), px(0)), border_radius: BorderRadius::all(px(2)), overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5))))
                .with_child((Bar(4), Node { width: percent(100), height: percent(100), ..default() }, BackgroundColor(Color::srgb(0.62, 0.74, 0.80))));
            // Load: weight carried against the comfortable limit.
            p.spawn(Node { align_items: AlignItems::Center, column_gap: px(9), margin: UiRect::top(px(2)), ..default() }).with_children(|r| {
                let mut icon = r.spawn((LoadIcon, Node { width: px(18), height: px(18), margin: UiRect::horizontal(px(1)), ..default() }));
                if let Some(img) = &weight_icon {
                    icon.insert(ImageNode::new(img.clone()).with_color(DIM));
                }
                r.spawn((LoadText, Text::new(""), font(12.0), TextColor(DIM), shadow()));
                crate::body_hud::stance_row(r, &art);
            });
            });
        });
    // Bottom right: weapon readout.
    commands.spawn((WeaponText, Text::new(""), font(14.0), TextColor(DIM), shadow(), TextLayout::justify(Justify::Right), Node { position_type: PositionType::Absolute, right: px(24), bottom: px(20), ..default() }));
    commands.spawn((ClockText, Text::new(""), font(12.0), TextColor(DIM), shadow(), Node { position_type: PositionType::Absolute, left: px(22), top: px(16), ..default() }));
    // Below the mini map (it used to sit underneath it, hiding messages like "Need 30 wood").
    commands.spawn((NotifyText, crate::menu::KeepShown, GlobalZIndex(60), Text::new(""), font(14.0), TextColor(Color::srgb(0.92, 0.90, 0.84)), shadow(), TextLayout::justify(Justify::Right), Node { position_type: PositionType::Absolute, right: px(22), top: px(246), max_width: px(420), ..default() }));
    // Build mode: a strip of pieces, what the chosen one costs against what you have, and why
    // it can or can't go down where you're looking.
    commands
        .spawn((
            BuildPanel,
            Node { position_type: PositionType::Absolute, bottom: px(22), width: percent(100), justify_content: JustifyContent::Center, ..default() },
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            root.spawn((
                Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(8), padding: UiRect::axes(px(14), px(10)), border_radius: BorderRadius::all(px(8)), ..default() },
                BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.6)),
            ))
            .with_children(|p| {
                p.spawn((BuildLine::Over, Text::new(""), font(14.0), TextColor(DIM), shadow()));
                p.spawn(Node { column_gap: px(14), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    r.spawn((Text::new("BUILD MODE"), font(13.0), TextColor(GOLD), shadow()));
                    r.spawn((BuildLine::Keys, Text::new(""), font(12.0), TextColor(DIM)));
                });
                // The house on the first row, what goes in and round it on the second, and what
                // keeps watch on the third.
                for (row, pieces) in PIECES.chunks(8).enumerate() {
                    p.spawn(Node { column_gap: px(5), ..default() }).with_children(|r| {
                        for (k, piece) in pieces.iter().enumerate() {
                            r.spawn((
                                BuildCard(row * 8 + k),
                                Node { width: px(94), height: px(30), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(5)), ..default() },
                                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05)),
                                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.1)),
                            ))
                            .with_children(|c| {
                                c.spawn((Text::new(piece.name()), font(12.0), TextColor(DIM), TextLayout::justify(Justify::Center)));
                            });
                        }
                    });
                }
                p.spawn((BuildLine::Cost, Text::new(""), font(14.0), TextColor(DIM), shadow()));
                p.spawn((BuildLine::About, Text::new(""), font(13.0), TextColor(DIM), shadow()));
                p.spawn((BuildLine::Status, Text::new(""), font(13.0), TextColor(DIM), shadow()));
            });
        });
    commands
        .spawn((DeathScreen, crate::menu::ShownDead, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: px(14), ..default() }, BackgroundColor(Color::NONE), Visibility::Hidden, GlobalZIndex(8)))
        .with_children(|p| {
            p.spawn((DeathText(0), Text::new("KILLED IN ACTION"), crate::fonts::title(46.0), bevy::text::LetterSpacing::Px(6.0), TextColor(Color::NONE)));
            p.spawn((DeathText(1), Text::new(""), font(18.0), TextColor(Color::NONE)));
            p.spawn(Node { column_gap: px(54), margin: UiRect::vertical(px(18)), ..default() }).with_children(|r| {
                for i in 0..3u8 {
                    r.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(3), min_width: px(120), ..default() }).with_children(|c| {
                        c.spawn((DeathText(2 + i), Text::new(""), crate::fonts::title(28.0), TextColor(Color::NONE)));
                        c.spawn((DeathText(5 + i), Text::new(["Lasted", "Put down", "Where"][i as usize]), font(13.0), TextColor(Color::NONE)));
                    });
                }
            });
            p.spawn((DeathText(8), Text::new("Your gear is still on your body. Go back and get it."), font(15.0), TextColor(Color::NONE)));
            p.spawn((DeathText(9), Text::new("Space to get up at the shelter"), font(15.0), TextColor(Color::NONE)));
        });
}

fn collect_notifications(mut msgs: MessageReader<Notify>, mut n: ResMut<Notifications>, time: Res<Time>) {
    for m in msgs.read() {
        n.0.push((m.0.clone(), 4.0));
    }
    for e in &mut n.0 {
        e.1 -= time.delta_secs();
    }
    n.0.retain(|e| e.1 > 0.0);
    if n.0.len() > 6 {
        let k = n.0.len() - 6;
        n.0.drain(0..k);
    }
}

fn hurt(v: Res<Vitals>, mut q: Query<&mut BackgroundColor, With<HurtOverlay>>) {
    let flash = ((v.hurt - 3.4).max(0.0) / 0.6) * 0.35;
    let low = ((35.0 - v.health) / 35.0).clamp(0.0, 1.0) * 0.18;
    for mut b in &mut q {
        b.0 = Color::srgba(0.45, 0.0, 0.0, flash + low);
    }
}

fn crosshair_and_prompt(
    mode: Res<UiMode>,
    hands: Res<Hands>,
    focus: Res<Focus>,
    build: Res<BuildState>,
    binds: Res<crate::settings::Binds>,
    inv: Res<Inventory>,
    mut dot: Query<&mut Visibility, (With<Dot>, Without<PromptBox>)>,
    mut row: Query<&mut Visibility, With<PromptBox>>,
    mut prompt: Query<(&Prompt, &mut Text)>,
) {
    let show_dot = *mode == UiMode::Play && (build.active || !hands.kind.is_gun()) && hands.ads < 0.3;
    for mut v in &mut dot {
        *v = if show_dot { Visibility::Inherited } else { Visibility::Hidden };
    }
    let key = crate::settings::key_name(binds.key(crate::settings::Action::Interact));
    let words = if *mode != UiMode::Play {
        None
    } else if let Some((_, _, label)) = &focus.target {
        Some(label.as_str())
    } else if focus.water {
        Some(if inv.count(crate::items::ItemId::EmptyBottle) > 0 { "Fill a bottle" } else { "Drink" })
    } else {
        None
    };
    for mut v in &mut row {
        v.set_if_neq(if words.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    }
    if let Some(words) = words {
        for (p, mut t) in &mut prompt {
            let new = if p.0 { key } else { words };
            if t.0 != new {
                t.0 = new.to_string();
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn bars(
    time: Res<Time>,
    v: Res<Vitals>,
    mut fills: Query<(&Bar, &mut Node), Without<BarTrail>>,
    mut trails: Query<(&mut BarTrail, &mut Node), Without<Bar>>,
    mut values: Query<(&BarValue, &mut Text, &mut TextColor), (Without<BarState>, Without<LoadText>)>,
    mut states: Query<(&BarState, &mut Text), (Without<BarValue>, Without<LoadText>)>,
    mut icons: Query<(&BarIcon, &mut ImageNode)>,
) {
    let vals = [v.health, v.energy, v.hydration, v.stamina, v.arms].map(|x| x.clamp(0.0, 100.0));
    let dt = time.delta_secs();
    // Low stats pulse, faster when critical.
    let pulse = |x: f32| if x < 12.0 { 0.5 + 0.5 * (time.elapsed_secs() * 7.0).sin() } else if x < 25.0 { 0.5 + 0.5 * (time.elapsed_secs() * 3.5).sin() } else { 0.0 };
    for (b, mut n) in &mut fills {
        n.width = percent(vals[b.0 as usize]);
    }
    for (mut t, mut n) in &mut trails {
        let x = vals[t.0 as usize];
        // Holds for a beat after a loss, then drains; gains snap.
        t.1 = if x >= t.1 { x } else { (t.1 - dt * 22.0).max(x) };
        n.width = percent(t.1);
    }
    for (b, mut t, mut c) in &mut values {
        let x = vals[b.0 as usize];
        t.0 = format!("{x:.0}");
        let p = pulse(x);
        c.0 = Color::srgb(0.93, 0.92, 0.88).mix(&Color::srgb(1.0, 0.35, 0.28), if x < 25.0 { 0.6 + 0.4 * p } else { 0.0 });
    }
    for (b, mut t) in &mut states {
        let x = vals[b.0 as usize];
        t.0 = match (b.0, x) {
            (0, x) if x < 25.0 => "CRITICAL",
            (1, x) if x < 15.0 => "STARVING",
            (1, x) if x < 30.0 => "HUNGRY",
            (2, x) if x < 15.0 => "DEHYDRATED",
            (2, x) if x < 30.0 => "THIRSTY",
            (3, x) if x < 10.0 => "EXHAUSTED",
            _ => "",
        }
        .into();
    }
    for (b, mut img) in &mut icons {
        let x = vals[b.0 as usize];
        let hi = VITAL_COLOURS[b.0 as usize].1;
        img.color = if x < 25.0 { hi.mix(&Color::WHITE, pulse(x) * 0.6) } else { hi };
    }
}

fn load_text(inv: Res<Inventory>, mut text: Query<(&mut Text, &mut TextColor), With<LoadText>>, mut icon: Query<&mut ImageNode, With<LoadIcon>>) {
    let load = inv.load();
    let (tier, col) = crate::inventory_ui::load_label(&load);
    let col = if tier.is_empty() { DIM } else { col };
    for (mut t, mut c) in &mut text {
        t.0 = if tier.is_empty() { format!("{:.1} / {:.0} kg", load.kg, load.comfy) } else { format!("{:.1} / {:.0} kg   {tier}", load.kg, load.comfy) };
        c.0 = col;
    }
    for mut i in &mut icon {
        i.color = col;
    }
}

/// The gun in your hands: its name and setting always, how full the magazine is only for a while
/// after you've loaded or checked it.
fn weapon_text(hands: Res<Hands>, inv: Res<Inventory>, binds: Res<crate::settings::Binds>, player: Query<&crate::player::Player>, mut q: Query<&mut Text, With<WeaponText>>) {
    use crate::settings::{Action, key_name};
    let s = match inv.hand_item() {
        Some(item) => {
            let d = item.id.def();
            if let Some(cap) = crate::guns::capacity(item) {
                let f = item.loaded as f32 / cap as f32;
                // Like checking a mag by feel: you get an estimate, not a number.
                let est = if item.loaded == 0 { "Empty" } else if f > 0.9 { "Full" } else if f > 0.6 { "Nearly full" } else if f > 0.4 { "About half" } else if f > 0.15 { "Less than half" } else { "Almost empty" };
                let mode = if crate::weapons::can_auto(item.id) && hands.auto { "AUTO" } else if item.id == crate::items::ItemId::Mr133 { "PUMP" } else { "SINGLE" };
                let round = item.round().map_or("", |r| r.def().short);
                let you = player.single().ok();
                let exact = you.is_some_and(|p| p.knack.top.count);
                let state = if hands.jam {
                    format!("JAMMED   {} to clear", key_name(binds.key(Action::CheckMag)))
                } else if hands.reload.is_some() {
                    "Reloading".to_string()
                } else if hands.thumb.is_some() {
                    format!("Pressing rounds in: {} of {cap}", item.loaded)
                } else if hands.check.is_some() {
                    "Checking...".to_string()
                } else if you.is_some_and(|p| p.rest > 0.3) {
                    "Gun rested, steady".to_string()
                } else if hands.known > 0.0 {
                    if exact { format!("Magazine: {} of {cap}", item.loaded.min(cap)) } else { format!("Magazine: {}", est.to_lowercase()) }
                } else {
                    format!("{} to check magazine", key_name(binds.key(Action::CheckMag)))
                };
                let loose: u32 = item.id.rounds().iter().map(|r| inv.count(*r)).sum();
                let spare = if crate::mags::factory(item.id).is_none() {
                    format!("{loose} spare")
                } else {
                    // The magazines you could put in, then what's still in boxes.
                    let m = crate::mags::spares(&inv, item);
                    let ready = m.iter().filter(|(n, _)| *n > 0).count();
                    let mags = match (ready, m.len()) {
                        (0, 0) => "No spare magazines".to_string(),
                        (0, _) => "Spare magazines empty".to_string(),
                        _ if exact => format!("Spares: {}", m.iter().filter(|(n, _)| *n > 0).take(5).map(|(n, _)| n.to_string()).collect::<Vec<_>>().join(", ")),
                        (1, _) => "1 loaded magazine".to_string(),
                        (n, _) => format!("{n} loaded magazines"),
                    };
                    if loose > 0 { format!("{mags}   {loose} loose") } else { mags }
                };
                format!("{}\n{mode}   {:.0} m   {round}\n{state}\n{spare}", d.name.to_uppercase(), hands.zeroed())
            } else {
                d.name.to_uppercase()
            }
        }
        None => "HANDS".into(),
    };
    for mut t in &mut q {
        if t.0 != s {
            t.0 = s.clone();
        }
    }
}

fn clock_text(clock: Res<DayClock>, mut q: Query<&mut Text, With<ClockText>>) {
    let (h, m) = clock.hhmm();
    for mut t in &mut q {
        t.0 = format!("DAY {}  |  {:02}:{:02}", clock.day, h, m);
    }
}

fn notify_text(n: Res<Notifications>, mode: Res<UiMode>, settings: Res<crate::settings::Settings>, mut place: Query<&mut Node, With<NotifyText>>, mut q: Query<(&mut Text, &mut TextColor), With<NotifyText>>) {
    // Under the mini map in play; just above the bottom line over a full screen.
    let low = matches!(*mode, UiMode::Inventory | UiMode::Bench | UiMode::Trade);
    for mut p in &mut place {
        let (top, bottom, right) = if low { (auto(), px(44), px(34)) } else { (px(crate::minimap::below(&settings)), auto(), px(22)) };
        if p.top != top {
            (p.top, p.bottom, p.right) = (top, bottom, right);
        }
    }
    for (mut t, _c) in &mut q {
        t.0 = n.0.iter().map(|e| e.0.as_str()).collect::<Vec<_>>().join("\n");
    }
}

#[allow(clippy::type_complexity)]
fn build_panel(
    st: Res<BuildState>,
    inv: Res<Inventory>,
    mode: Res<UiMode>,
    binds: Res<crate::settings::Binds>,
    mut panel: Query<&mut Visibility, With<BuildPanel>>,
    mut cards: Query<(&BuildCard, &mut BackgroundColor, &mut BorderColor, &Children)>,
    mut texts: Query<&mut TextColor, Without<BuildLine>>,
    mut lines: Query<(&BuildLine, &mut Text, &mut TextColor)>,
) {
    let show = st.active && *mode == UiMode::Play;
    for mut v in &mut panel {
        *v = if show { Visibility::Inherited } else { Visibility::Hidden };
    }
    if !show {
        return;
    }
    let ok_col = Color::srgb(0.55, 0.88, 0.55);
    let bad_col = Color::srgb(0.98, 0.42, 0.34);
    let short_col = Color::srgb(0.98, 0.72, 0.32);
    for (c, mut bg, mut border, children) in &mut cards {
        let sel = c.0 == st.sel;
        let afford = inv.has_all(PIECES[c.0].cost());
        bg.0 = if sel { Color::srgba(0.93, 0.76, 0.36, 0.18) } else { Color::srgba(1.0, 1.0, 1.0, 0.05) };
        *border = BorderColor::all(if sel { GOLD } else { Color::srgba(1.0, 1.0, 1.0, 0.1) });
        for ch in children.iter() {
            if let Ok(mut t) = texts.get_mut(ch) {
                // Faint when you haven't the materials.
                t.0 = match (sel, afford) {
                    (true, _) => Color::WHITE,
                    (false, true) => Color::srgb(0.88, 0.86, 0.8),
                    (false, false) => Color::srgba(0.82, 0.80, 0.72, 0.4),
                };
            }
        }
    }
    let piece = PIECES[st.sel];
    let short: Vec<_> = piece.cost().iter().filter(|(id, n)| inv.count(*id) < *n as u32).collect();
    let key = |a: crate::settings::Action| crate::settings::key_name(binds.key(a));
    use crate::settings::Action as A;
    let have = |cost: &[(crate::items::ItemId, u16)]| cost.iter().map(|(id, n)| format!("{} {} / {}", id.def().name.to_uppercase(), inv.count(*id), n)).collect::<Vec<_>>().join("     ");
    let (msg, col) = if let Some((f, _)) = &st.fail {
        (f.clone(), bad_col)
    } else if st.reason == Some(crate::building::BUILT) && st.over.is_some() {
        // The line at the top says what you can do with it.
        (String::new(), DIM)
    } else if let Some(r) = st.reason {
        (r.to_string(), bad_col)
    } else if !short.is_empty() {
        let mut tips = Vec::new();
        for (id, _) in &short {
            tips.push(match id {
                crate::items::ItemId::Wood => format!("chop trees with your hatchet [{}] for wood", key(crate::settings::Action::Hatchet)),
                crate::items::ItemId::Stone => format!("break rocks with your pickaxe [{}] for stone", key(crate::settings::Action::Pickaxe)),
                crate::items::ItemId::MetalParts => "search crates and the street for metal parts".to_string(),
                crate::items::ItemId::Cloth => "search the street for cloth".to_string(),
                crate::items::ItemId::Fiber => "pick plants [E] for fibre".to_string(),
                crate::items::ItemId::CircuitBoard => "search garages and desks for circuit boards".to_string(),
                _ => format!("find more {}", id.def().name.to_lowercase()),
            });
        }
        (format!("Not enough materials: {}", tips.join(", ")), short_col)
    } else if st.plan.is_some() {
        ("Click to place".to_string(), ok_col)
    } else {
        ("Look at the ground within reach".to_string(), DIM)
    };
    for (line, mut t, mut c) in &mut lines {
        let (text, colour) = match line {
            BuildLine::Keys => (format!("Wheel  choose     {}  turn     LMB  place     {}  demolish     {}  mend / rebuild     {}  exit", key(A::BuildRotate), key(A::Demolish), key(A::Upgrade), key(A::BuildMode)), DIM),
            BuildLine::Cost => (format!("{}     {}", piece.name().to_uppercase(), have(piece.cost())), if short.is_empty() { Color::srgb(0.93, 0.92, 0.88) } else { short_col }),
            BuildLine::About => (piece.about().to_string(), DIM),
            BuildLine::Status => (msg.clone(), col),
            BuildLine::Over => match st.over {
                None => (String::new(), DIM),
                Some(o) => {
                    let what = if o.piece.makes().len() > 1 { format!("Your {} {}", o.make.name(), o.piece.name().to_lowercase()) } else { format!("Your {}", o.piece.name().to_lowercase()) };
                    let state = if o.left < 0.995 { format!("{what}, {:.0}% sound", (o.left * 100.0).max(1.0)) } else { what };
                    match o.work() {
                        None => (state, Color::srgb(0.93, 0.92, 0.88)),
                        Some((next, cost)) => {
                            let verb = next.map_or("mend it".to_string(), |m| format!("rebuild it in {}", m.name()));
                            (format!("{state}     {}  {verb}     {}", key(A::Upgrade), have(&cost)), if inv.has_all(&cost) { ok_col } else { short_col })
                        }
                    }
                }
            },
        };
        if t.0 != text {
            t.0 = text;
        }
        c.0 = colour;
    }
}

/// Fades in over the fall: what killed you, then how you did.
fn death_screen(
    mode: Res<UiMode>,
    o: Res<crate::player::Outing>,
    body: Res<crate::health::Body>,
    you: Query<&Transform, With<crate::player::Player>>,
    mut q: Query<(&mut Visibility, &mut BackgroundColor), With<DeathScreen>>,
    mut texts: Query<(&DeathText, &mut Text, &mut TextColor)>,
) {
    let dead = *mode == UiMode::Dead;
    for (mut v, mut bg) in &mut q {
        v.set_if_neq(if dead { Visibility::Inherited } else { Visibility::Hidden });
        if dead {
            bg.0 = Color::srgba(0.012, 0.006, 0.006, 0.86 * ((o.over - 0.5) / 1.6).clamp(0.0, 1.0));
        }
    }
    if !dead {
        return;
    }
    let at = you.single().map_or(Vec2::ZERO, |t| Vec2::new(t.translation.x, t.translation.z));
    for (d, mut t, mut c) in &mut texts {
        let (col, start) = match d.0 {
            0 => (Color::srgb(0.78, 0.24, 0.19), 0.9),
            1 => (Color::srgb(0.86, 0.84, 0.8), 1.4),
            2..=4 => (Color::srgb(0.86, 0.84, 0.8), 2.0),
            9 => (Color::srgb(0.86, 0.84, 0.8), 2.6),
            _ => (DIM, 2.0),
        };
        c.0 = col.with_alpha(((o.over - start) / 0.6).clamp(0.0, 1.0));
        let line = match d.0 {
            1 => o.cause(&body),
            2 => match o.secs as u32 {
                s if s < 60 => format!("{s} s"),
                s if s < 3600 => format!("{} min", s / 60),
                s => format!("{} h {} min", s / 3600, s / 60 % 60),
            },
            3 => o.downed.to_string(),
            4 => crate::menu::place_name(at),
            _ => continue,
        };
        if t.0 != line {
            t.0 = line;
        }
    }
}

/// The controls, in the groups you'd look for them in.
fn controls(binds: &crate::settings::Binds) -> [(&'static str, Vec<(String, &'static str)>); 4] {
    use crate::settings::Action as A;
    let k = |a: A| crate::settings::key_name(binds.key(a)).to_string();
    let two = |a: A, b: A| format!("{} / {}", crate::settings::key_name(binds.key(a)), crate::settings::key_name(binds.key(b)));
    let s = |t: &str| t.to_string();
    [
        ("MOVING", vec![
            (format!("{}{}{}{}", k(A::Forward), k(A::Left), k(A::Back), k(A::Right)), "Walk"),
            (k(A::Sprint), "Sprint"),
            (s("Wheel"), "Walking pace"),
            (k(A::Crouch), "Crouch"),
            (format!("{} + wheel", k(A::Crouch)), "How low (hold)"),
            (k(A::Prone), "Lie down"),
            (two(A::LeanLeft, A::LeanRight), "Lean"),
            (k(A::Jump), "Jump or climb"),
            (k(A::FreeLook), "Look around (hold)"),
        ]),
        ("FIGHTING", vec![
            (s("Left mouse"), "Fire or swing"),
            (s("Right mouse"), "Aim"),
            (k(A::Sprint), "Hold your breath, aiming"),
            (k(A::Reload), "Change magazine"),
            (k(A::CheckMag), "Check magazine, clear a jam"),
            (k(A::Inspect), "Look over your gun"),
            (k(A::FireMode), "Single or automatic"),
            (two(A::ZeroUp, A::ZeroDown), "Set sights for distance"),
            (two(A::Grenade, A::Smoke), "Frag or smoke (hold, let go)"),
            (k(A::Light), "Light or laser"),
        ]),
        ("GEAR AND WOUNDS", vec![
            (k(A::Inventory), "Inventory, magazines, health"),
            (k(A::Treat), "Treat your worst wound"),
            (two(A::Quick1, A::Quick4), "Quick slots: medicine, food, drink"),
            (two(A::Rifle, A::Secondary), "Rifles"),
            (k(A::Pistol), "Pistol"),
            (two(A::Hatchet, A::Pickaxe), "Hatchet, pickaxe"),
            (k(A::Holster), "Empty hands"),
            (k(A::ModRifle), "Work on the gun in hand"),
        ]),
        ("THE WORLD", vec![
            (k(A::Interact), "Pick up, open, talk"),
            (k(A::BuildMode), "Build"),
            (k(A::Map), "Map"),
            (k(A::Tasks), "Tasks and skills"),
            (two(A::QuickSave, A::QuickLoad), "Save, load"),
            (s("Esc"), "Pause and settings"),
        ]),
    ]
}

/// Whose work is in the game (the full list, with links, is in CREDITS.md).
const CREDITS: &str = "Models from Sketchfab (CC-BY-4.0, full list in CREDITS.md): AKMN and AKMN ZENITCO by suspensy, AK-74M by FJH, AKS-74U by SpatialNeglect, L1A1 by Aperture Aerospace, MR-133 by VITALIY MARUSEV, VSS by Artem Goyko, PM by FractalStructure; packs and rigs by TwilightFox, InReality Solutions, Neslihan Cakmak, Sousinho, yronthal, Exactly, 00amza, Karnaval and Pieter Ferreira; helmets by Connor S. Nielsen, zzzzzzetan and shamanoff; vehicles by Rashad Ibrahimli, ROH3D and Renafox; hands by bobeer; power poles by sergeilihandristov; skips by Colin.Greenall; safe by pixelgrapher; keys by tonken and meerschaumdigital. People: Microsoft Rocketbox (MIT). Skill icons: Lorc, Delapouite and others, game-icons.net (CC-BY-3.0). Gun sounds: Free Firearm Sound Library by Ben Jaszczak (CC0). Voices: Kokoro TTS (Apache 2.0). Type: Barlow (SIL Open Font Licence).";

/// A keycap: used here and in the hint.
fn keycap(p: &mut ChildSpawnerCommands, key: &str, width: f32) {
    p.spawn((Node { min_width: px(width), justify_content: JustifyContent::Center, padding: UiRect::axes(px(8), px(2)), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.09))))
        .with_child((Text::new(key), crate::fonts::bold(12.0), TextColor(GOLD)));
}

/// F1 opens the controls over the game. For the first few seconds a hint says so.
fn help(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<crate::settings::Binds>,
    mode: Res<UiMode>,
    time: Res<Time>,
    mut hint: ResMut<HelpTimer>,
    q: Query<Entity, With<Help>>,
    (mut open, mut shown): (Local<bool>, Local<u8>),
) {
    if *mode != UiMode::Play {
        *open = false;
    } else {
        if binds.just_pressed(&keys, crate::settings::Action::Help) {
            *open = !*open;
            hint.0 = 0.0;
        }
        hint.0 -= time.delta_secs();
    }
    let want = if *mode != UiMode::Play { 0 } else if *open { 2 } else { (hint.0 > 0.0) as u8 };
    if want == *shown {
        return;
    }
    *shown = want;
    for e in &q {
        commands.entity(e).despawn();
    }
    let ink = Color::srgb(0.88, 0.86, 0.80);
    match want {
        1 => {
            commands.spawn((Help, Node { position_type: PositionType::Absolute, left: px(22), top: px(44), column_gap: px(9), align_items: AlignItems::Center, ..default() })).with_children(|p| {
                keycap(p, crate::settings::key_name(binds.key(crate::settings::Action::Help)), 0.0);
                p.spawn((Text::new("shows the controls"), font(14.0), TextColor(ink), shadow()));
            });
        }
        2 => {
            commands
                .spawn((Help, GlobalZIndex(7), Pickable::IGNORE, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }))
                .with_children(|root| {
                    root.spawn((
                        Node { width: px(1240), flex_direction: FlexDirection::Column, row_gap: px(20), padding: UiRect::axes(px(34), px(26)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), ..default() },
                        BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.88)),
                        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.08)),
                    ))
                    .with_children(|c| {
                        c.spawn((Text::new("CONTROLS"), crate::fonts::title(34.0), bevy::text::LetterSpacing::Px(4.0), TextColor(ink)));
                        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, column_gap: px(26), ..default() }).with_children(|cols| {
                            for (title, lines) in controls(&binds) {
                                cols.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(7), ..default() }).with_children(|col| {
                                    col.spawn((Text::new(title), crate::fonts::with(&crate::fonts::TITLE_MEDIUM, 16.0), bevy::text::LetterSpacing::Px(3.0), TextColor(GOLD), Node { margin: UiRect::bottom(px(4)), ..default() }));
                                    for (key, what) in lines {
                                        col.spawn(Node { column_gap: px(10), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                                            keycap(r, &key, 72.0);
                                            r.spawn((Text::new(what), font(14.0), TextColor(ink)));
                                        });
                                    }
                                });
                            }
                        });
                        c.spawn((Text::new(CREDITS), font(11.5), TextColor(DIM.with_alpha(0.55))));
                    });
                });
        }
        _ => {}
    }
}

/// A tight 1 px drop shadow so text stays readable on bright sky without looking doubled.
pub fn shadow() -> TextShadow {
    TextShadow { offset: Vec2::new(1.0, 1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.6) }
}
