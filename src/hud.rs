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
/// The key beside it, for whoever has everything on screen.
#[derive(Component)]
struct PromptKey;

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
        app.add_plugins((crate::minimap::MinimapPlugin, crate::body_hud::BodyHudPlugin, crate::quiet::QuietPlugin))
            .init_resource::<Notifications>()
            .insert_resource(HelpTimer(16.0))
            .add_systems(Startup, setup_hud.in_set(crate::StartupSet::Late))
            .add_systems(Update, (collect_notifications, hurt, crosshair_and_prompt, bars, load_text, clock_text, notify_text, build_panel, death_screen, help));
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
            // (One row of a plain list, a little to the right of where you're looking: pale, with dark words.)
            let row = Node { position_type: PositionType::Absolute, left: percent(52.5), top: percent(52), min_width: px(150), align_items: AlignItems::Center, column_gap: px(9), padding: UiRect::axes(px(10), px(4)), border: UiRect::all(px(1)), ..default() };
            p.spawn((PromptBox, row, BackgroundColor(Color::srgba(0.77, 0.77, 0.72, 0.92)), BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.55)), Visibility::Hidden)).with_children(|r| {
                r.spawn((PromptKey, Node { min_width: px(24), height: px(22), padding: UiRect::horizontal(px(6)), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgba(0.05, 0.055, 0.055, 0.92))))
                    .with_child((Prompt(true), Text::new(""), font(14.0), TextColor(Color::srgb(0.93, 0.92, 0.88))));
                r.spawn((Prompt(false), Text::new(""), font(15.0), TextColor(Color::srgb(0.06, 0.065, 0.065))));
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
            crate::quiet::Comes::Vitals,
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
    commands.spawn((ClockText, crate::quiet::Comes::Clock, Text::new(""), font(12.0), TextColor(DIM), shadow(), Node { position_type: PositionType::Absolute, left: px(22), top: px(16), ..default() }));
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
                Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(8), padding: UiRect::axes(px(12), px(10)), border_radius: BorderRadius::all(px(8)), max_width: px(804), ..default() },
                BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.6)),
            ))
            .with_children(|p| {
                p.spawn((BuildLine::Over, Text::new(""), font(14.0), TextColor(DIM), shadow()));
                p.spawn(Node { column_gap: px(14), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    r.spawn((Text::new("BUILD MODE"), font(13.0), TextColor(GOLD), shadow()));
                    r.spawn((BuildLine::Keys, Text::new(""), font(12.0), TextColor(DIM)));
                });
                // The house on the first row, then living in it, storage, and what's outside.
                for (row, pieces) in PIECES.chunks(crate::building::ROW).enumerate() {
                    p.spawn(Node { column_gap: px(5), ..default() }).with_children(|r| {
                        for (k, piece) in pieces.iter().enumerate() {
                            r.spawn((
                                BuildCard(row * crate::building::ROW + k),
                                Node { width: px(82), height: px(30), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(5)), ..default() },
                                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05)),
                                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.1)),
                            ))
                            .with_children(|c| {
                                c.spawn((Text::new(piece.name()), font(11.5), TextColor(DIM), TextLayout::justify(Justify::Center)));
                            });
                        }
                    });
                }
                p.spawn((BuildLine::Cost, Text::new(""), font(14.0), TextColor(DIM), TextLayout::justify(Justify::Center), shadow()));
                p.spawn((BuildLine::About, Text::new(""), font(13.0), TextColor(DIM), TextLayout::justify(Justify::Center), shadow()));
                p.spawn((BuildLine::Status, Text::new(""), font(13.0), TextColor(DIM), TextLayout::justify(Justify::Center), shadow()));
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
            p.spawn((DeathText(8), Text::new(""), font(15.0), TextColor(Color::NONE)));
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
    (settings, mut cap): (Res<crate::settings::Settings>, Query<&mut Node, With<PromptKey>>),
    mut prompt: Query<(&Prompt, &mut Text)>,
) {
    let show_dot = *mode == UiMode::Play && (build.active || !hands.kind.is_gun()) && hands.ads < 0.3;
    for mut v in &mut dot {
        *v = if show_dot { Visibility::Inherited } else { Visibility::Hidden };
    }
    let key = binds.name(crate::settings::Action::Interact);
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
    let shown = if settings.quiet_hud { Display::None } else { Display::Flex };
    for mut n in &mut cap {
        if n.display != shown {
            n.display = shown;
        }
    }
    if let Some(words) = words {
        for (p, mut t) in &mut prompt {
            let new = if p.0 { key.as_str() } else { words };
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
fn clock_text(clock: Res<DayClock>, mut q: Query<&mut Text, With<ClockText>>) {
    let (h, m) = clock.hhmm();
    for mut t in &mut q {
        t.0 = format!("DAY {}  |  {:02}:{:02}", clock.day, h, m);
    }
}

fn notify_text(n: Res<Notifications>, medic: Res<crate::health::Medic>, mode: Res<UiMode>, settings: Res<crate::settings::Settings>, mut place: Query<&mut Node, With<NotifyText>>, mut task: Query<&mut Node, (With<crate::story::Tracker>, Without<NotifyText>)>, mut q: Query<(&mut Text, &mut TextColor), With<NotifyText>>) {
    // Low on the right in play, over the gun's name (out of the way while you choose a wound to treat); just above
    // the bottom line over a full screen.
    let low = matches!(*mode, UiMode::Inventory | UiMode::Journal | UiMode::Bench | UiMode::Trade);
    for mut p in &mut place {
        let (top, bottom, right) = if low { (auto(), px(44), px(34)) } else if medic.choosing().is_none() { (auto(), px(118), px(22)) } else { (px(crate::minimap::below(&settings)), auto(), px(22)) };
        if (p.top, p.bottom) != (top, bottom) {
            (p.top, p.bottom, p.right) = (top, bottom, right);
        }
    }
    // The task you're on goes under the mini map, or where it would be.
    let top = px(crate::minimap::below(&settings) + 6.0);
    for mut t in &mut task {
        if t.top != top {
            t.top = top;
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
    (binds, kept): (Res<crate::settings::Binds>, Res<crate::save::Kept>),
    mut panel: Query<&mut Visibility, With<BuildPanel>>,
    mut cards: Query<(&BuildCard, &mut BackgroundColor, &mut BorderColor, &Children)>,
    mut texts: Query<&mut TextColor, Without<BuildLine>>,
    mut lines: Query<(&BuildLine, &mut Text, &mut TextColor)>,
) {
    // (Moving your hideout round has a bar of its own.)
    let show = st.active && *mode == UiMode::Play && !kept.online;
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
    let key = |a: crate::settings::Action| binds.name(a);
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
                crate::items::ItemId::Fiber => format!("pick plants [{}] for fibre", key(crate::settings::Action::Interact)),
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
            BuildLine::Keys => (format!("Wheel  choose     {}  turn     LMB  place     {}  take down     {}  mend / upgrade     {}  exit", key(A::BuildRotate), key(A::Demolish), key(A::Upgrade), key(A::BuildMode)), DIM),
            BuildLine::Cost => (format!("{}     {}", piece.name().to_uppercase(), have(piece.cost())), if short.is_empty() { Color::srgb(0.93, 0.92, 0.88) } else { short_col }),
            BuildLine::About => (piece.about().to_string(), DIM),
            BuildLine::Status => (msg.clone(), col),
            BuildLine::Over => match st.over {
                None => (String::new(), DIM),
                Some(o) => {
                    let what = if o.piece.makes().len() > 1 { format!("Your {} {}", o.piece.made(o.make), o.piece.name().to_lowercase()) } else { format!("Your {}", o.piece.name().to_lowercase()) };
                    let state = if o.left < 0.995 { format!("{what}, {:.0}% sound", (o.left * 100.0).max(1.0)) } else { what };
                    let down = match o.brings {
                        0 => format!("{}  take it down, everything back", key(A::Demolish)),
                        n => format!("{}  take it down and the {n} on it, everything back", key(A::Demolish)),
                    };
                    match o.work() {
                        None => (format!("{state}     {down}"), Color::srgb(0.93, 0.92, 0.88)),
                        Some((next, cost)) => {
                            let verb = next.map_or("mend it".to_string(), |m| format!("upgrade it to {}{}{}", o.piece.made(m), if o.piece.makes().len() > 1 && o.piece != crate::building::Piece::Storage { format!(" ({:.0}x as hard to break)", (o.piece.hp(m) / m.gives()) / (o.piece.hp(o.make) / o.make.gives())) } else { String::new() }, crate::homestead::room(o.piece, m).map_or(String::new(), |(_, w, h)| format!(", {w}x{h}"))));
                            (format!("{state}     {}  {verb}: {}\n{down}", key(A::Upgrade), have(&cost)), if inv.has_all(&cost) { ok_col } else { short_col })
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
    (friends, kept): (Res<crate::coop::Friends>, Res<crate::save::Kept>),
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
            8 if kept.online => "What you had is lying there, for whoever gets to it.".into(),
            8 => "Your gear is still on your body. Go back and get it.".into(),
            9 if kept.online => "Space to go back".into(),
            9 => match friends.can_help(o.over) {
                Some((who, left)) => format!("{who} can still get you up, for another {}:{:02}. Space to get up at the shelter instead", left as u32 / 60, left as u32 % 60),
                None => "Space to get up at the shelter".into(),
            },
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
    let k = |a: A| binds.name(a);
    let two = |a: A, b: A| format!("{} / {}", binds.name(a), binds.name(b));
    let s = |t: &str| t.to_string();
    [
        ("MOVING", vec![
            (format!("{}{}{}{}", k(A::Forward), k(A::Left), k(A::Back), k(A::Right)), "Walk"),
            (k(A::Sprint), "Sprint"),
            (s("Wheel"), "How fast you walk"),
            (k(A::Quiet), "Silent or loud walk"),
            (k(A::Crouch), "Crouch"),
            (format!("{} + wheel", k(A::Crouch)), "How low (hold)"),
            (k(A::Prone), "Lie down"),
            (two(A::LeanLeft, A::LeanRight), "Lean"),
            (two(A::EaseLeft, A::EaseRight), "Lean bit by bit, and stay"),
            (k(A::Jump), "Jump or climb"),
            (s("Middle mouse"), "Look around (hold)"),
        ]),
        ("FIGHTING", vec![
            (s("Left mouse"), "Fire or swing"),
            (s("Right mouse"), "Aim"),
            (k(A::Breath), "Hold your breath, aiming"),
            (k(A::Reload), "Change magazine"),
            (k(A::CheckMag), "Check magazine, clear a jam"),
            (k(A::BlindFire), "Fire blind (hold)"),
            (k(A::CheckChamber), "Check the chamber"),
            (k(A::Inspect), "Look over your gun"),
            (k(A::FireMode), "Single or automatic"),
            (two(A::ZeroUp, A::ZeroDown), "Set sights for distance"),
            (k(A::Light), "Light or laser"),
            (k(A::LampMode), "Light, laser or both"),
            (k(A::CheckMode), "Check the fire mode"),
            (format!("Hold {}, wheel", k(A::Reload)), "Choose a magazine"),
            (format!("{} + wheel", k(A::Breath)), "Sight power, aiming"),
            (k(A::Goggles), "Night goggles, up or down"),
            (k(A::Glasses), "Look through field glasses (hold)"),
        ]),
        ("GEAR AND WOUNDS", vec![
            (k(A::Inventory), "Inventory, magazines, health"),
            (two(A::Rifle, A::Secondary), "Rifles"),
            (k(A::Pistol), "Pistol"),
            (format!("{} to {}", k(A::Quick1), k(A::Quick5)), "Whatever you put there"),
            (s("Point, 4 to 8"), "Put it there, in your bags"),
            (s("Hold 4 to 8"), "Choose what to treat with it"),
            (two(A::Hatchet, A::Pickaxe), "Hatchet, pickaxe"),
            (k(A::Holster), "Empty hands"),
            (k(A::DropPack), "Drop your backpack (twice)"),
            (k(A::ModRifle), "Work on the gun in hand"),
        ]),
        ("THE WORLD", vec![
            (k(A::Interact), "Pick up, open, talk, drive"),
            (k(A::Glance), "How you are, slots, task, time"),
            (k(A::Jump), "Handbrake, at the wheel"),
            (k(A::Light), "Headlamps, at the wheel"),
            (k(A::BuildMode), "Build"),
            (k(A::Map), "Map"),
            (k(A::Tasks), "Tasks and skills"),
            (two(A::QuickSave, A::QuickLoad), "Save, load"),
            (s("Esc"), "Pause and settings"),
        ]),
    ]
}

/// Whose work is in the game (the full list, with links, is in CREDITS.md).
const CREDITS: &str = "Models from Sketchfab (CC-BY-4.0, full list in CREDITS.md): AKMN and AKMN ZENITCO by suspensy, AK-74M by FJH, AKS-74U by SpatialNeglect, L1A1 by Aperture Aerospace, MR-133 by VITALIY MARUSEV, VSS by Artem Goyko, PM by FractalStructure; packs and rigs by TwilightFox, InReality Solutions, Neslihan Cakmak, Sousinho, yronthal, Exactly, 00amza, britdawgmasterfunk and Pieter Ferreira; helmets by Connor S. Nielsen, zzzzzzetan and shamanoff; vehicles by Rashad Ibrahimli, ROH3D and Renafox; hands by bobeer; power poles by sergeilihandristov; skips by Colin.Greenall; safe by pixelgrapher; keys by tonken and meerschaumdigital. People: Microsoft Rocketbox (MIT). Skill icons: Lorc, Delapouite and others, game-icons.net (CC-BY-3.0). Gun sounds: Free Firearm Sound Library by Ben Jaszczak (CC0). Voices: after the CSTR VCTK Corpus (CC-BY-4.0) and voice donations (CC0), said by Chatterbox (MIT). Type: Barlow (SIL Open Font Licence).";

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
    settings: Res<crate::settings::Settings>,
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
    let quiet = settings.quiet_hud;
    match want {
        1 => {
            commands.spawn((Help, Node { position_type: PositionType::Absolute, left: px(22), top: px(44), column_gap: px(9), align_items: AlignItems::Center, ..default() })).with_children(|p| {
                keycap(p, &binds.name(crate::settings::Action::Help), 0.0);
                p.spawn((Text::new("shows the controls"), font(14.0), TextColor(ink), shadow()));
                if quiet {
                    keycap(p, &binds.name(crate::settings::Action::Glance), 0.0);
                    p.spawn((Text::new("shows how you are, your slots and the task"), font(14.0), TextColor(ink), shadow()));
                }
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
