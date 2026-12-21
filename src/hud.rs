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
struct Prompt;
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
struct BuildCost;
#[derive(Component)]
struct BuildStatus;
#[derive(Component)]
struct BuildKeys;
#[derive(Component)]
struct WeaponText;
#[derive(Component)]
struct ClockText;
#[derive(Component)]
struct NotifyText;
#[derive(Component)]
struct DeathScreen;
#[derive(Component)]
struct Help;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::minimap::MinimapPlugin)
            .init_resource::<Notifications>()
            .insert_resource(HelpTimer(30.0))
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

fn setup_hud(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.spawn((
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
            p.spawn((Prompt, Text::new(""), font(15.0), TextColor(DIM), shadow(), Node { position_type: PositionType::Absolute, top: percent(56), ..default() }));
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
                flex_direction: FlexDirection::Column,
                row_gap: px(7),
                padding: UiRect::new(px(12), px(16), px(11), px(11)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(Color::srgba(0.02, 0.025, 0.02, 0.62), 0), ColorStop::percent(Color::srgba(0.02, 0.025, 0.02, 0.38), 100)])),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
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
            // Load: weight carried against the comfortable limit.
            p.spawn(Node { align_items: AlignItems::Center, column_gap: px(9), margin: UiRect::top(px(2)), ..default() }).with_children(|r| {
                let mut icon = r.spawn((LoadIcon, Node { width: px(18), height: px(18), margin: UiRect::horizontal(px(1)), ..default() }));
                if let Some(img) = &weight_icon {
                    icon.insert(ImageNode::new(img.clone()).with_color(DIM));
                }
                r.spawn((LoadText, Text::new(""), font(12.0), TextColor(DIM), shadow()));
            });
        });
    // Bottom right: weapon readout.
    commands.spawn((WeaponText, Text::new(""), font(14.0), TextColor(DIM), shadow(), TextLayout::justify(Justify::Right), Node { position_type: PositionType::Absolute, right: px(24), bottom: px(20), ..default() }));
    commands.spawn((ClockText, Text::new(""), font(12.0), TextColor(DIM), shadow(), Node { position_type: PositionType::Absolute, left: px(22), top: px(16), ..default() }));
    // Below the mini map (it used to sit underneath it, hiding messages like "Need 30 wood").
    commands.spawn((NotifyText, Text::new(""), font(14.0), TextColor(Color::srgb(0.92, 0.90, 0.84)), shadow(), TextLayout::justify(Justify::Right), Node { position_type: PositionType::Absolute, right: px(22), top: px(246), max_width: px(420), ..default() }));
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
                p.spawn(Node { column_gap: px(14), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    r.spawn((Text::new("BUILD MODE"), font(13.0), TextColor(GOLD), shadow()));
                    r.spawn((BuildKeys, Text::new(""), font(12.0), TextColor(DIM)));
                });
                p.spawn(Node { column_gap: px(5), ..default() }).with_children(|r| {
                    for (i, piece) in PIECES.iter().enumerate() {
                        r.spawn((
                            BuildCard(i),
                            Node { width: px(92), height: px(40), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(5)), ..default() },
                            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05)),
                            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.1)),
                        ))
                        .with_children(|c| {
                            c.spawn((Text::new(piece.name()), font(12.0), TextColor(DIM), TextLayout::justify(Justify::Center)));
                            let cost: Vec<String> = piece.cost().iter().map(|(id, n)| format!("{n} {}", id.def().short.to_lowercase())).collect();
                            c.spawn((Text::new(cost.join(" ")), font(9.5), TextColor(Color::srgba(0.82, 0.80, 0.72, 0.55))));
                        });
                    }
                });
                p.spawn((BuildCost, Text::new(""), font(14.0), TextColor(DIM), shadow()));
                p.spawn((BuildStatus, Text::new(""), font(13.0), TextColor(DIM), shadow()));
            });
        });
    commands
        .spawn((DeathScreen, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: px(14), ..default() }, BackgroundColor(Color::srgba(0.02, 0.0, 0.0, 0.82)), Visibility::Hidden, GlobalZIndex(8)))
        .with_children(|p| {
            p.spawn((Text::new("KILLED IN ACTION"), font(34.0), TextColor(Color::srgb(0.75, 0.2, 0.17))));
            p.spawn((Text::new("Your gear is on your body. Go back and get it.\nPress Space to respawn"), font(15.0), TextColor(DIM), TextLayout::justify(Justify::Center)));
        });
    commands.spawn((
        Help,
        Text::new(
            "WASD move  |  Shift sprint  |  C crouch  |  Space jump\n\
             Mouse aim  |  RMB aim down sights  |  LMB fire / swing\n\
             R reload  |  B fire mode  |  1 primary  2 sidearm  3 hatchet  4 pickaxe  5 secondary  H holster  |  K modify rifle\n\
             E interact / talk  |  Tab inventory and crafting  |  G build mode  |  J task log  |  M map of Redmarch\n\
             F5 save  |  F9 load  |  F7 anti-aliasing  |  F8 ray tracing (RTX preview, grainy)\n\
             F1 this help  |  F12 screenshot  |  Esc pause, settings and key bindings\n\
             Models from Sketchfab (CC-BY-4.0, full list in CREDITS.md): AKMN and AKMN ZENITCO by suspensy, AK-74M by FJH,\n\
             AKS-74U by SpatialNeglect, MR-133 by VITALIY MARUSEV, VSS by Artem Goyko, PM by FractalStructure; packs and rigs by\n\
             TwilightFox, InReality Solutions, Neslihan Cakmak, Sousinho, yronthal, Exactly, 00amza, Karnaval and Pieter Ferreira\n\
             People: Microsoft Rocketbox (MIT)  |  Voices: Kokoro TTS (Apache 2.0)  |  Type: Barlow (SIL Open Font Licence)",
        ),
        font(13.0),
        TextColor(DIM),
        shadow(),
        Node { position_type: PositionType::Absolute, left: px(22), top: px(40), ..default() },
    ));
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
    mut dot: Query<&mut Visibility, (With<Dot>, Without<Prompt>)>,
    mut prompt: Query<&mut Text, With<Prompt>>,
) {
    let show_dot = *mode == UiMode::Play && (build.active || !hands.kind.is_gun()) && hands.ads < 0.3;
    for mut v in &mut dot {
        *v = if show_dot { Visibility::Inherited } else { Visibility::Hidden };
    }
    for mut t in &mut prompt {
        t.0 = if *mode != UiMode::Play {
            String::new()
        } else if let Some((_, _, label)) = &focus.target {
            format!("[E]  {label}")
        } else if focus.water {
            "[E]  Drink".into()
        } else {
            String::new()
        };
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
    let vals = [v.health, v.energy, v.hydration, v.stamina].map(|x| x.clamp(0.0, 100.0));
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

fn weapon_text(hands: Res<Hands>, inv: Res<Inventory>, mut q: Query<&mut Text, With<WeaponText>>) {
    let s = match inv.hand_item() {
        Some(item) => {
            let d = item.id.def();
            if let Some((cap, ammo)) = item.id.magazine() {
                let f = item.loaded as f32 / cap as f32;
                // Like checking a mag by feel: you get an estimate, not a number.
                let est = if item.loaded == 0 { "Empty" } else if f > 0.9 { "Full" } else if f > 0.6 { "Nearly full" } else if f > 0.4 { "About half" } else if f > 0.15 { "Less than half" } else { "Almost empty" };
                let mode = if crate::weapons::can_auto(item.id) && hands.auto { "AUTO" } else if item.id == crate::items::ItemId::Mr133 { "PUMP" } else { "SINGLE" };
                let state = if hands.reload.is_some() { "Reloading".to_string() } else { format!("Mag: {est}") };
                format!("{}  |  {}\n{}\n{} spare  {}", d.name.to_uppercase(), mode, state, inv.count(ammo), ammo.def().short)
            } else {
                d.name.to_uppercase()
            }
        }
        None => "HANDS".into(),
    };
    for mut t in &mut q {
        t.0 = s.clone();
    }
}

fn clock_text(clock: Res<DayClock>, mut q: Query<&mut Text, With<ClockText>>) {
    let (h, m) = clock.hhmm();
    for mut t in &mut q {
        t.0 = format!("DAY {}  |  {:02}:{:02}", clock.day, h, m);
    }
}

fn notify_text(n: Res<Notifications>, mut q: Query<(&mut Text, &mut TextColor), With<NotifyText>>) {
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
    mut texts: Query<&mut TextColor, (Without<BuildCost>, Without<BuildStatus>)>,
    mut cost: Query<(&mut Text, &mut TextColor), (With<BuildCost>, Without<BuildStatus>)>,
    mut status: Query<(&mut Text, &mut TextColor), (With<BuildStatus>, Without<BuildCost>)>,
    mut keys_text: Query<&mut Text, (With<BuildKeys>, Without<BuildCost>, Without<BuildStatus>)>,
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
        for (k, ch) in children.iter().enumerate() {
            if let Ok(mut t) = texts.get_mut(ch) {
                t.0 = match (k, sel, afford) {
                    (0, true, _) => Color::WHITE,
                    (0, false, true) => DIM,
                    (0, false, false) => Color::srgba(0.82, 0.80, 0.72, 0.45),
                    (_, _, true) => Color::srgba(0.82, 0.80, 0.72, 0.6),
                    _ => Color::srgba(0.98, 0.5, 0.4, 0.6),
                };
            }
        }
    }
    let piece = PIECES[st.sel];
    let short: Vec<_> = piece.cost().iter().filter(|(id, n)| inv.count(*id) < *n as u32).collect();
    for (mut t, mut c) in &mut cost {
        let parts: Vec<String> = piece.cost().iter().map(|(id, n)| format!("{} {} / {}", id.def().name.to_uppercase(), inv.count(*id), n)).collect();
        t.0 = format!("{}     {}", piece.name().to_uppercase(), parts.join("     "));
        c.0 = if short.is_empty() { Color::srgb(0.93, 0.92, 0.88) } else { short_col };
    }
    let key = |a: crate::settings::Action| crate::settings::key_name(binds.key(a));
    use crate::settings::Action as A;
    for mut t in &mut keys_text {
        t.0 = format!("Wheel  choose     {}  rotate     LMB  place     {}  demolish     {}  exit", key(A::BuildRotate), key(A::Demolish), key(A::BuildMode));
    }
    let (msg, col) = if let Some((f, _)) = &st.fail {
        (f.clone(), bad_col)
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
                _ => format!("find more {}", id.def().name.to_lowercase()),
            });
        }
        (format!("Not enough materials: {}", tips.join(", ")), short_col)
    } else if st.plan.is_some() {
        ("Click to place".to_string(), ok_col)
    } else {
        ("Look at the ground within reach".to_string(), DIM)
    };
    for (mut t, mut c) in &mut status {
        t.0 = msg.clone();
        c.0 = col;
    }
}

fn death_screen(mode: Res<UiMode>, mut q: Query<&mut Visibility, With<DeathScreen>>) {
    for mut v in &mut q {
        *v = if *mode == UiMode::Dead { Visibility::Inherited } else { Visibility::Hidden };
    }
}

fn help(keys: Res<ButtonInput<KeyCode>>, binds: Res<crate::settings::Binds>, mode: Res<UiMode>, time: Res<Time>, mut timer: ResMut<HelpTimer>, mut q: Query<&mut Visibility, With<Help>>) {
    if binds.just_pressed(&keys, crate::settings::Action::Help) {
        timer.0 = if timer.0 > 0.0 { 0.0 } else { f32::MAX };
    }
    timer.0 -= time.delta_secs();
    // Only over the game itself: it showed through the inventory panels.
    let show = timer.0 > 0.0 && *mode == UiMode::Play;
    for mut v in &mut q {
        *v = if show { Visibility::Inherited } else { Visibility::Hidden };
    }
}

/// A tight 1 px drop shadow so text stays readable on bright sky without looking doubled.
fn shadow() -> TextShadow {
    TextShadow { offset: Vec2::new(1.0, 1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.6) }
}
