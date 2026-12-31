//! How you're doing, drawn: a figure whose parts colour with their wounds (on the HUD, and larger
//! on the inventory screen where clicking a part treats it), a row of what ails you, your stance
//! and pace, and the ring while you work on a wound.

use crate::{
    UiMode,
    health::{Bleed, Body, Medic, Part},
    hud::{font, shadow},
    player::{Player, Vitals},
    weapons::Hands,
};
use bevy::prelude::*;

macro_rules! png {
    ($p:literal) => {
        include_bytes!(concat!("../assets/icons/", $p, ".png")) as &[u8]
    };
}

/// The figure's pieces, in `Part::ALL` order; each fills the same canvas so they stack.
const PIECES: [&[u8]; 7] = [png!("body/head"), png!("body/chest"), png!("body/belly"), png!("body/leftarm"), png!("body/rightarm"), png!("body/leftleg"), png!("body/rightleg")];
/// Where on that canvas (0 to 1) each part's marks go. The figure faces you, so its left is on
/// your right.
pub const CENTRES: [(f32, f32); 7] = [(0.5, 0.1), (0.5, 0.27), (0.5, 0.44), (0.82, 0.4), (0.18, 0.4), (0.62, 0.74), (0.38, 0.74)];

#[derive(Resource)]
pub struct BodyArt {
    pieces: Vec<Handle<Image>>,
    bleed: Handle<Image>,
    bleed_heavy: Handle<Image>,
    bone: Handle<Image>,
    pain: Handle<Image>,
    pill: Handle<Image>,
    pulse: Handle<Image>,
    blood: Handle<Image>,
    stances: [Handle<Image>; 3],
}

impl BodyArt {
    /// The picture for an ailment, by its number in `ailment_list`.
    pub fn icon(&self, i: u8) -> Handle<Image> {
        [&self.bleed, &self.bleed_heavy, &self.bone, &self.pain, &self.pill, &self.pulse, &self.blood][i as usize].clone()
    }
}

/// One piece of a figure, tinted by the state of that part.
#[derive(Component)]
struct Piece(Part);
/// A mark on the figure: bleeding or a broken bone.
#[derive(Component)]
struct Mark(Part, bool);
#[derive(Component)]
struct Ailments;
#[derive(Component)]
struct StanceIcon;
#[derive(Component)]
struct Pip(u8);
#[derive(Component)]
struct WorkBox;
#[derive(Component)]
struct WorkText;
#[derive(Component)]
struct WorkBar;
/// Darkness closing in as blood runs out.
#[derive(Component)]
struct Faint;

pub struct BodyHudPlugin;

impl Plugin for BodyHudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (load, setup).chain().in_set(crate::StartupSet::Player)).add_systems(Update, (figures, ailments, stance, working, faint, choosing));
    }
}

fn load(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut img = |b: &[u8]| {
        Image::from_buffer(b, bevy::image::ImageType::Extension("png"), bevy::image::CompressedImageFormats::NONE, true, bevy::image::ImageSampler::linear(), bevy::asset::RenderAssetUsages::RENDER_WORLD).map(|i| images.add(i)).unwrap_or_default()
    };
    commands.insert_resource(BodyArt {
        pieces: PIECES.iter().map(|b| img(b)).collect(),
        bleed: img(png!("hud/bleed")),
        bleed_heavy: img(png!("hud/bleed_heavy")),
        bone: img(png!("hud/bone")),
        pain: img(png!("hud/pain")),
        pill: img(png!("hud/pill")),
        pulse: img(png!("hud/pulse")),
        blood: img(png!("hud/blood")),
        stances: [img(png!("hud/stand")), img(png!("hud/crouch")), img(png!("hud/prone"))],
    });
}

/// A figure `h` px tall. The pieces recolour themselves as `body` changes.
pub fn figure(p: &mut ChildSpawnerCommands, art: &BodyArt, body: &Body, h: f32) {
    let w = h * 0.5;
    p.spawn((Node { width: px(w), height: px(h), flex_shrink: 0.0, ..default() }, Pickable::IGNORE)).with_children(|f| {
        for part in Part::ALL {
            f.spawn((Piece(part), ImageNode::new(art.pieces[part.idx()].clone()).with_color(part_colour(body.frac(part))), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, Pickable::IGNORE));
        }
        let s = (h * 0.12).max(13.0);
        // (The big one on the health page has it all in the boxes round it.)
        for part in Part::ALL.into_iter().filter(|_| h < 400.0) {
            let (x, y) = CENTRES[part.idx()];
            for bone in [false, true] {
                let dx = if bone { s * 0.45 } else { -s * 0.45 };
                f.spawn((
                    Mark(part, bone),
                    ImageNode::new(if bone { art.bone.clone() } else { art.bleed.clone() }),
                    Node { position_type: PositionType::Absolute, left: px(x * w - s * 0.5 + dx), top: px(y * h - s * 0.5), width: px(s), height: px(s), ..default() },
                    Visibility::Hidden,
                    Pickable::IGNORE,
                ));
            }
        }
    });
}

/// Sound flesh to ruin: bone grey, amber, red, nearly black.
pub fn part_colour(frac: f32) -> Color {
    let stops = [(0.0, [0.16, 0.10, 0.10]), (0.02, [0.62, 0.10, 0.07]), (0.35, [0.86, 0.32, 0.16]), (0.65, [0.82, 0.66, 0.34]), (0.92, [0.62, 0.64, 0.56]), (1.0, [0.60, 0.63, 0.57])];
    for w in stops.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        if frac <= b {
            let k = ((frac - a) / (b - a)).clamp(0.0, 1.0);
            return Color::srgb(ca[0] + (cb[0] - ca[0]) * k, ca[1] + (cb[1] - ca[1]) * k, ca[2] + (cb[2] - ca[2]) * k);
        }
    }
    Color::srgb(0.60, 0.63, 0.57)
}

fn figures(time: Res<Time>, body: Res<Body>, art: Res<BodyArt>, mut pieces: Query<(&Piece, &mut ImageNode), Without<Mark>>, mut marks: Query<(&Mark, &mut ImageNode, &mut Visibility), Without<Piece>>) {
    let beat = 0.5 + 0.5 * (time.elapsed_secs() * 5.0).sin();
    for (p, mut img) in &mut pieces {
        let w = body.part(p.0);
        let c = part_colour(body.frac(p.0));
        let k = match w.bleed {
            Bleed::None => 0.0,
            Bleed::Light => 0.25 * beat,
            Bleed::Heavy => 0.7 * beat,
        };
        img.color = c.mix(&Color::srgb(0.95, 0.12, 0.08), k);
    }
    for (m, mut img, mut vis) in &mut marks {
        let w = body.part(m.0);
        let on = if m.1 { w.broken } else { w.bleed != Bleed::None };
        *vis = if on { Visibility::Inherited } else { Visibility::Hidden };
        if !m.1 {
            let want = if w.bleed == Bleed::Heavy { &art.bleed_heavy } else { &art.bleed };
            if img.image != *want {
                img.image = want.clone();
            }
        }
        img.color = Color::WHITE;
    }
}

fn setup(mut commands: Commands, art: Res<BodyArt>) {
    // What's wrong with you, above the survival panel.
    commands.spawn((Ailments, Node { position_type: PositionType::Absolute, left: px(18), bottom: px(196), column_gap: px(6), ..default() }, Pickable::IGNORE));
    // The treatment under way: a bar with what you're doing, low in the middle.
    commands
        .spawn((WorkBox, Node { position_type: PositionType::Absolute, bottom: percent(24), width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(7), ..default() }, Visibility::Hidden, Pickable::IGNORE))
        .with_children(|c| {
            c.spawn((WorkText, Text::new(""), font(15.0), TextColor(Color::srgb(0.93, 0.92, 0.88)), shadow()));
            c.spawn((Node { width: px(260), height: px(6), border_radius: BorderRadius::all(px(3)), overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55))))
                .with_child((WorkBar, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(Color::srgb(0.90, 0.78, 0.42))));
        });
    // What could be seen to, while you hold the key down.
    commands.spawn((Choices, Node { position_type: PositionType::Absolute, right: px(20), bottom: px(124), width: px(330), flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }, Visibility::Hidden, Pickable::IGNORE, GlobalZIndex(4)));
    // Blood loss: the edges of your sight go dark, then the rest.
    commands.spawn((
        Faint,
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        BackgroundGradient::from(RadialGradient { position: UiPosition::CENTER, shape: RadialGradientShape::FarthestCorner, stops: vec![ColorStop::percent(Color::NONE, 0), ColorStop::percent(Color::NONE, 100)], ..default() }),
        Pickable::IGNORE,
        GlobalZIndex(3),
    ));
    let _ = &art;
}

/// Your stance and how fast you'll walk, for the bottom row of the survival panel.
pub fn stance_row(p: &mut ChildSpawnerCommands, art: &BodyArt) {
    p.spawn((StanceIcon, ImageNode::new(art.stances[0].clone()).with_color(Color::srgba(0.86, 0.85, 0.78, 0.9)), Node { width: px(22), height: px(22), margin: UiRect::left(px(10)), ..default() }, Pickable::IGNORE));
    p.spawn((Node { column_gap: px(3), align_items: AlignItems::End, ..default() }, Pickable::IGNORE)).with_children(|r| {
        for i in 0..6u8 {
            r.spawn((Pip(i), Node { width: px(4), height: px(5.0 + i as f32 * 1.6), border_radius: BorderRadius::all(px(1)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.2))));
        }
    });
    p.spawn((PaceText, Text::new(""), font(11.0), TextColor(Color::WHITE), Node { width: px(44), ..default() }, Pickable::IGNORE));
}

/// How loud your steps are, in a word.
#[derive(Component)]
struct PaceText;

const LOUD: Color = Color::srgba(0.90, 0.88, 0.80, 0.85);
const HUSHED: Color = Color::srgb(0.58, 0.80, 0.92);

fn pace_word(p: &Player) -> (&'static str, Color) {
    match p.pace {
        _ if p.sprinting => ("RUNNING", Color::srgb(0.95, 0.75, 0.35)),
        x if x < 0.1 => ("SILENT", HUSHED),
        x if x < 0.5 => ("QUIET", HUSHED),
        x if x < 0.9 => ("STEADY", LOUD),
        _ => ("LOUD", LOUD),
    }
}

fn stance(q: Query<&Player>, art: Res<BodyArt>, mut icon: Query<&mut ImageNode, With<StanceIcon>>, mut pips: Query<(&Pip, &mut BackgroundColor)>, mut words: Query<(&mut Text, &mut TextColor), With<PaceText>>) {
    let Ok(p) = q.single() else { return };
    let (word, tint) = pace_word(p);
    for (mut t, mut c) in &mut words {
        if t.0 != word {
            t.0 = word.into();
        }
        c.0 = tint;
    }
    let want = &art.stances[if p.prone > 0.5 { 2 } else if p.crouch > 0.5 { 1 } else { 0 }];
    for mut i in &mut icon {
        if i.image != *want {
            i.image = want.clone();
        }
    }
    let lit = (p.pace * 5.0).round() as u8;
    for (pip, mut bg) in &mut pips {
        bg.0 = if p.sprinting || pip.0 <= lit { tint } else { Color::srgba(1.0, 1.0, 1.0, 0.16) };
    }
}

/// The list of what's wrong, worst first: picture, tint and a word or two.
pub fn ailment_list(body: &Body, hydration: f32, energy: f32) -> Vec<(u8, Color, String)> {
    let red = Color::srgb(0.95, 0.30, 0.22);
    let amber = Color::srgb(0.95, 0.70, 0.30);
    let blue = Color::srgb(0.55, 0.78, 0.95);
    let mut v = Vec::new();
    match body.bleeding() {
        Bleed::Heavy => v.push((1, red, "Heavy bleeding".into())),
        Bleed::Light => v.push((0, amber, "Bleeding".into())),
        Bleed::None => {}
    }
    if body.blood < 80.0 {
        v.push((6, if body.blood < 50.0 { red } else { amber }, format!("Blood {:.0}%", body.blood)));
    }
    if body.parts.iter().any(|w| w.broken) {
        v.push((2, amber, "Fracture".into()));
    }
    if body.pain > 30.0 && !body.numb() {
        v.push((3, if body.pain > 65.0 { red } else { amber }, "Pain".into()));
    }
    if body.rush > 0.0 {
        v.push((5, blue, format!("Adrenaline {:.0}s", body.rush)));
    } else if body.crash > 0.0 {
        v.push((5, amber, "Drained".into()));
    }
    for (p, good, left) in body.doses() {
        v.push((5, if good { blue } else { amber }, if good { format!("{} {left:.0}s", p.on.0) } else { p.off.0.to_string() }));
    }
    if body.relief > 0.0 {
        v.push((4, blue, format!("Painkillers {}:{:02}", body.relief as u32 / 60, body.relief as u32 % 60)));
    }
    let _ = (hydration, energy);
    v
}

fn ailments(mut commands: Commands, body: Res<Body>, vitals: Res<Vitals>, mode: Res<UiMode>, art: Res<BodyArt>, row: Query<Entity, With<Ailments>>, mut last: Local<Vec<String>>) {
    let Ok(row) = row.single() else { return };
    let list = if matches!(*mode, UiMode::Play | UiMode::Inventory) { ailment_list(&body, vitals.hydration, vitals.energy) } else { Vec::new() };
    let key: Vec<String> = list.iter().map(|(i, _, t)| format!("{i}{t}")).collect();
    if *last == key {
        return;
    }
    *last = key;
    commands.entity(row).despawn_related::<Children>();
    commands.entity(row).with_children(|r| {
        for (icon, col, text) in list {
            chip(r, &art, icon, col, &text);
        }
    });
}

/// A small dark tag with a picture and a word.
pub fn chip(r: &mut ChildSpawnerCommands, art: &BodyArt, icon: u8, col: Color, text: &str) {
    let img = art.icon(icon);
    r.spawn((
        Node { align_items: AlignItems::Center, column_gap: px(5), padding: UiRect::axes(px(7), px(4)), border_radius: BorderRadius::all(px(5)), ..default() },
        BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.62)),
        Pickable::IGNORE,
    ))
    .with_children(|c| {
        c.spawn((ImageNode::new(img).with_color(col), Node { width: px(16), height: px(16), ..default() }, Pickable::IGNORE));
        c.spawn((Text::new(text), font(12.0), TextColor(col), Pickable::IGNORE));
    });
}

fn working(medic: Res<Medic>, hands: Res<Hands>, errands: Res<crate::errands::Errands>, mode: Res<UiMode>, mut boxes: Query<&mut Visibility, With<WorkBox>>, mut text: Query<&mut Text, With<WorkText>>, mut bar: Query<&mut Node, With<WorkBar>>) {
    let job = medic.job.map(|j| (format!("{}   {:.1}s", j.text(), (j.total - j.t).max(0.0)), j.t / j.total));
    // Clearing a jam gets the same bar; reloads and checks are plain to see in your hands.
    let job = job.or_else(|| hands.clear.map(|t| ("Clearing the jam".to_string(), 1.0 - t / hands.reload_total.max(0.01))));
    let job = job.or_else(|| errands.busy());
    let show = job.is_some() && *mode == UiMode::Play;
    for mut v in &mut boxes {
        *v = if show { Visibility::Inherited } else { Visibility::Hidden };
    }
    let Some((s, k)) = job else { return };
    for mut t in &mut text {
        if t.0 != s {
            t.0 = s.clone();
        }
    }
    for mut n in &mut bar {
        n.width = percent(k.clamp(0.0, 1.0) * 100.0);
    }
}

#[derive(Component)]
struct Choices;

/// The list while the healing key's held: what's hurt, how badly, and what you'd use.
fn choosing(mut commands: Commands, medic: Res<Medic>, body: Res<Body>, inv: Res<crate::items::Inventory>, art: Res<BodyArt>, mut panel: Query<(Entity, &mut Visibility), With<Choices>>, mut last: Local<Option<(usize, Vec<(crate::items::ItemId, Option<Part>)>)>>) {
    let Ok((e, mut vis)) = panel.single_mut() else { return };
    let now = medic.choosing().map(|p| (p.line, crate::health::choices_with(p.with, &body, &inv))).filter(|n| !n.1.is_empty());
    if *last == now {
        return;
    }
    vis.set_if_neq(if now.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    commands.entity(e).despawn_related::<Children>();
    if let Some((line, all)) = &now {
        let gold = Color::srgb(0.90, 0.78, 0.42);
        commands.entity(e).with_children(|c| {
            for (i, (id, part)) in all.iter().enumerate() {
                let on = i == *line;
                c.spawn((
                    Node { height: px(54), align_items: AlignItems::Center, column_gap: px(11), padding: UiRect::axes(px(9), px(4)), border: UiRect::left(px(3)), ..default() },
                    BackgroundColor(Color::srgba(0.02, 0.025, 0.02, if on { 0.90 } else { 0.62 })),
                    BorderColor::all(if on { gold } else { Color::NONE }),
                    Pickable::IGNORE,
                ))
                .with_children(|r| {
                    let d = id.def();
                    let k = (46.0 / d.w as f32).min(42.0 / d.h as f32);
                    r.spawn((Node { width: px(48), height: px(44), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(id.tile_color()), Pickable::IGNORE)).with_children(|f| {
                        if let Some(img) = crate::icons::icon(*id) {
                            f.spawn((ImageNode::new(img), Node { width: px(d.w as f32 * k), height: px(d.h as f32 * k), ..default() }, Pickable::IGNORE));
                        }
                    });
                    r.spawn((Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, row_gap: px(3), ..default() }, Pickable::IGNORE)).with_children(|t| {
                        let bright = Color::srgba(0.93, 0.92, 0.88, if on { 1.0 } else { 0.7 });
                        t.spawn((Node { justify_content: JustifyContent::SpaceBetween, ..default() }, Pickable::IGNORE)).with_children(|t| {
                            t.spawn((Text::new(part.map_or(d.name, |p| p.label())), font(14.0), TextColor(bright), Pickable::IGNORE));
                            let n = part.map_or_else(|| if *id == crate::items::ItemId::SalineDrip { format!("blood {:.0}%", body.blood) } else { String::new() }, |p| format!("{:.0}/{:.0}", body.part(p).hp, body.best(p)));
                            t.spawn((Text::new(n), font(13.0), TextColor(bright), Pickable::IGNORE));
                        });
                        if let Some(p) = part {
                            let f = body.frac(*p);
                            t.spawn((Node { height: px(3), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.10)), Pickable::IGNORE)).with_child((Node { width: percent(f * 100.0), height: percent(100), ..default() }, BackgroundColor(part_colour(f)), Pickable::IGNORE));
                        }
                        let secs = crate::health::use_time(*id).unwrap_or(0.0) * body.clumsy();
                        t.spawn((Text::new(format!("{}  {secs:.0} s", part.map_or("", |_| d.name))), font(11.0), TextColor(gold.with_alpha(if on { 1.0 } else { 0.55 })), Pickable::IGNORE));
                    });
                    // What's wrong with it.
                    if let Some(w) = part.map(|p| body.part(p)) {
                        let red = Color::srgb(0.95, 0.30, 0.22);
                        for (is, img) in [(w.bleed == Bleed::Heavy, &art.bleed_heavy), (w.bleed == Bleed::Light, &art.bleed), (w.broken, &art.bone)] {
                            if is {
                                r.spawn((ImageNode::new(img.clone()).with_color(red), Node { width: px(20), height: px(20), flex_shrink: 0.0, ..default() }, Pickable::IGNORE));
                            }
                        }
                    }
                });
            }
            c.spawn((Text::new("Wheel to choose, let go to start"), font(12.0), TextColor(Color::srgba(0.93, 0.92, 0.88, 0.6)), Pickable::IGNORE, Node { margin: UiRect::top(px(4)), align_self: AlignSelf::End, ..default() }));
        });
    }
    *last = now;
}

fn faint(body: Res<Body>, mode: Res<UiMode>, mut q: Query<&mut BackgroundGradient, With<Faint>>) {
    let k = if matches!(*mode, UiMode::Menu | UiMode::Dead) { 0.0 } else { ((62.0 - body.blood) / 62.0).clamp(0.0, 1.0) };
    for mut g in &mut q {
        *g = BackgroundGradient::from(RadialGradient {
            position: UiPosition::CENTER,
            shape: RadialGradientShape::FarthestCorner,
            stops: vec![ColorStop::percent(Color::srgba(0.01, 0.0, 0.0, 0.45 * k * k), 0), ColorStop::percent(Color::srgba(0.01, 0.0, 0.0, 0.8 * k), 55), ColorStop::percent(Color::srgba(0.01, 0.0, 0.0, 0.97 * k), 100)],
            ..default()
        });
    }
}
