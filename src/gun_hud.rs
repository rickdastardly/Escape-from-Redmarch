//! Bottom right: the gun in your hands, and what you know of what's in it, which is nothing until
//! you look. Check the magazine and for a few seconds there's the count, the magazine drawn as full
//! as it is, and your spares; then it's gone, and it's up to you to remember. A line at the bottom
//! says what your hands are busy with, or how to clear a jam. (The best at it keep count: they see
//! the number all the time.)

use crate::{
    UiMode, fonts,
    gun_anim::{Doing, doing},
    hud::shadow,
    items::{Inventory, Item},
    player::Player,
    settings::{Action, Binds, key_name},
    weapons::{HandKind, Hands},
};
use bevy::prelude::*;

const PALE: Color = Color::srgb(0.94, 0.93, 0.89);
const DIM: Color = Color::srgba(0.86, 0.85, 0.79, 0.66);
const BRASS: Color = Color::srgb(0.88, 0.74, 0.42);
const AMBER: Color = Color::srgb(0.96, 0.68, 0.26);
const RED: Color = Color::srgb(0.94, 0.32, 0.24);
/// How many spares there's room to show.
const SPARES: usize = 6;
const MAG_HIGH: f32 = 46.0;
const SPARE_HIGH: f32 = 24.0;

#[derive(Component)]
struct Panel;

/// The parts that come and go.
#[derive(Component, Clone, Copy, PartialEq)]
enum Row {
    Rounds,
    Mag,
    Spares,
    Spare(usize),
    Bar,
}

/// The words and numbers.
#[derive(Component, Clone, Copy, PartialEq)]
enum Say {
    Name,
    Calibre,
    Mode,
    Zero,
    Count,
    Cap,
    Loose,
    Note,
}

/// One of the three marks for the fire mode.
#[derive(Component)]
struct Pip(u8);

/// A magazine's picture: the faint whole of it, or the part that's full.
#[derive(Component)]
struct MagPicture;
/// The part that's full (None is the gun's own).
#[derive(Component)]
struct Full(Option<usize>);

/// How far along a reload is.
#[derive(Component)]
struct Along;

pub struct GunHudPlugin;

impl Plugin for GunHudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, show.after(crate::weapons::aim_and_fire));
    }
}

/// A magazine that fills from the bottom: its picture faint, and the same again in a window as high
/// as it's full.
fn mag(p: &mut ChildSpawnerCommands, which: Option<usize>, high: f32) {
    let wide = high * 0.5;
    p.spawn((Row::Spare(which.unwrap_or(99)), Node { width: px(wide), height: px(high), ..default() }, Pickable::IGNORE)).with_children(|m| {
        let whole = || Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), width: px(wide), height: px(high), ..default() };
        m.spawn((MagPicture, ImageNode { color: Color::srgba(1.0, 1.0, 1.0, 0.26), ..default() }, whole(), Pickable::IGNORE));
        m.spawn((Full(which), Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), width: px(wide), height: percent(100), overflow: Overflow::clip(), ..default() }, Pickable::IGNORE))
            .with_child((MagPicture, ImageNode::default(), whole(), Pickable::IGNORE));
    });
}

fn setup(mut commands: Commands) {
    let say = |what: Say, face: TextFont, c: Color| (what, Text::new(""), face, TextColor(c), shadow(), Pickable::IGNORE);
    commands
        .spawn((
            Panel,
            crate::quiet::Comes::Gun,
            Node {
                position_type: PositionType::Absolute,
                right: px(18),
                bottom: px(18),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: px(5),
                padding: UiRect::new(px(70), px(14), px(9), px(10)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(Color::srgba(0.02, 0.025, 0.02, 0.0), 0), ColorStop::percent(Color::srgba(0.02, 0.025, 0.02, 0.42), 45), ColorStop::percent(Color::srgba(0.02, 0.025, 0.02, 0.62), 100)])),
            Pickable::IGNORE,
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((Node { align_items: AlignItems::Baseline, column_gap: px(9), ..default() }, Pickable::IGNORE)).with_children(|r| {
                r.spawn(say(Say::Calibre, fonts::bold(12.0), DIM));
                r.spawn(say(Say::Name, fonts::with(&fonts::TITLE_MEDIUM, 19.0), PALE));
            });
            p.spawn((Row::Rounds, Node { align_items: AlignItems::Center, column_gap: px(13), ..default() }, Pickable::IGNORE)).with_children(|r| {
                // Fire mode over sight setting.
                r.spawn((Node { flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, row_gap: px(3), ..default() }, Pickable::IGNORE)).with_children(|c| {
                    c.spawn((Node { align_items: AlignItems::Center, column_gap: px(7), ..default() }, Pickable::IGNORE)).with_children(|m| {
                        m.spawn(say(Say::Mode, fonts::bold(12.5), PALE));
                        m.spawn((Node { column_gap: px(3), ..default() }, Pickable::IGNORE)).with_children(|d| {
                            for i in 0..3 {
                                d.spawn((Pip(i), Node { width: px(4), height: px(11), border_radius: BorderRadius::new(px(2), px(2), px(1), px(1)), ..default() }, BackgroundColor(Color::NONE), Pickable::IGNORE));
                            }
                        });
                    });
                    c.spawn(say(Say::Zero, fonts::bold(12.0), DIM));
                });
                r.spawn((Row::Mag, Node::default(), Pickable::IGNORE)).with_children(|m| mag(m, None, MAG_HIGH));
                r.spawn((Node { align_items: AlignItems::Baseline, ..default() }, Pickable::IGNORE)).with_children(|n| {
                    n.spawn(say(Say::Count, fonts::title(50.0), PALE));
                    n.spawn(say(Say::Cap, fonts::with(&fonts::TITLE_MEDIUM, 21.0), DIM));
                });
            });
            p.spawn((Row::Bar, Node { width: px(178), height: px(3), border_radius: BorderRadius::all(px(2)), overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)), Pickable::IGNORE))
                .with_child((Along, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(BRASS), Pickable::IGNORE));
            p.spawn((Row::Spares, Node { align_items: AlignItems::Center, column_gap: px(5), ..default() }, Pickable::IGNORE)).with_children(|r| {
                r.spawn((say(Say::Loose, fonts::bold(12.5), DIM), Node { margin: UiRect::right(px(5)), ..default() }));
                for i in 0..SPARES {
                    mag(r, Some(i), SPARE_HIGH);
                }
            });
            p.spawn((say(Say::Note, fonts::with(&fonts::BODY, 13.5), PALE), TextLayout::justify(Justify::Right)));
        });
}

/// Guns whose bolt or slide stays back on an empty magazine: you can see they're done.
fn stays_open(k: HandKind) -> bool {
    k.is_handgun() || k.like() == HandKind::Slr
}

/// What the line at the bottom says, if anything.
fn note(h: &Hands, it: &Item, cap: u16, steady: bool, key: impl Fn(Action) -> &'static str) -> Option<(String, Color)> {
    let round = it.round().map_or("round", |r| r.def().short);
    let shells = h.kind.loose();
    let busy = match doing(h).0 {
        Doing::Swap { fast: true, .. } => "Quick reload",
        Doing::Swap { .. } | Doing::Shells(_) | Doing::Seat => "Reloading",
        Doing::Out => return Some((format!("Pressing rounds in: {} of {cap}", it.loaded), PALE)),
        Doing::Look if h.known <= 0.0 => "Checking",
        Doing::Chamber if h.seen <= 0.0 => "Checking the chamber",
        Doing::Rack | Doing::Cycle | Doing::Strip | Doing::Wrench => "Clearing it",
        _ => "",
    };
    if !busy.is_empty() {
        return Some((busy.into(), DIM));
    }
    if h.jam {
        return Some((format!("{}   {} to clear it", h.fault.name(), key(Action::CheckMag)), RED));
    }
    if h.seen > 0.0 {
        return Some(if it.loaded > 0 { (format!("{round} in the chamber"), BRASS) } else { ("Chamber empty".into(), RED) });
    }
    if it.loaded == 0 && (it.known == Some(0) || stays_open(h.kind)) {
        return Some((format!("Empty   {} to reload", key(Action::Reload)), RED));
    }
    if h.known > 0.0 && !shells && it.sure() {
        let f = it.loaded as f32 / cap as f32;
        let words = if f >= 1.0 { "Magazine full" } else if f > 0.75 { "Nearly full" } else if f > 0.55 { "Over half left" } else if f > 0.4 { "About half left" } else if f > 0.15 { "Less than half left" } else { "Almost empty" };
        return Some((words.into(), BRASS));
    }
    if h.barrels.of(it.uid) > 0.72 {
        return Some(("Barrel very hot".into(), AMBER));
    }
    steady.then(|| ("Gun rested, steady".into(), DIM))
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn show(
    (mode, hands, inv, binds): (Res<UiMode>, Res<Hands>, Res<Inventory>, Res<Binds>),
    (build, mut quiet): (Res<crate::building::BuildState>, ResMut<crate::quiet::Quiet>),
    players: Query<&Player>,
    mut panel: Query<&mut Visibility, With<Panel>>,
    mut rows: Query<(&Row, &mut Node), (Without<Full>, Without<Along>)>,
    mut says: Query<(&Say, &mut Text, &mut TextColor)>,
    mut pips: Query<(&Pip, &mut BackgroundColor)>,
    mut pictures: Query<&mut ImageNode, With<MagPicture>>,
    mut fulls: Query<(&Full, &mut Node), (Without<Row>, Without<Along>)>,
    mut along: Query<&mut Node, (With<Along>, Without<Row>, Without<Full>)>,
) {
    crate::items::COUNTS.store(players.single().is_ok_and(|p| p.knack.top.count), std::sync::atomic::Ordering::Relaxed);
    let held = inv.hand_item();
    let on = *mode == UiMode::Play && !build.active && !hands.scoped() && held.is_some();
    for mut v in &mut panel {
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    let (true, Some(it)) = (on, held) else {
        quiet.gun_talks = false;
        return;
    };
    let you = players.single().ok();
    let cap = crate::guns::capacity(it);
    let count_all = you.is_some_and(|p| p.knack.top.count);
    // What's in it shows while you're looking, or just have.
    let look = !hands.jam && (hands.known > 0.0 && it.sure() || count_all);
    let fitted = crate::mags::fitted(it);
    let spares = if cap.is_some() && fitted.is_some() { crate::mags::spares(&inv, it) } else { Vec::new() };
    let loose: u32 = if cap.is_some() { it.id.rounds().iter().map(|r| inv.count(*r)).sum() } else { 0 };
    let (busy, u) = doing(&hands);
    let left = it.loaded as f32 / cap.unwrap_or(1).max(1) as f32;
    let auto = crate::weapons::can_auto(it.id) && hands.auto;
    let line = cap.and_then(|c| note(&hands, it, c, you.is_some_and(|p| p.rest > 0.3), |a| key_name(binds.key(a))));

    // (A steady rest and a hot barrel aren't worth bringing it up for.)
    quiet.gun_talks = hands.jam || hands.known > 0.0 || hands.seen > 0.0 || line.as_ref().is_some_and(|l| l.1 == RED) || !matches!(busy, Doing::Nothing);

    let shown = |r: Row| match r {
        Row::Rounds => cap.is_some(),
        Row::Mag => fitted.is_some() && look,
        Row::Spares => cap.is_some() && (hands.known > 0.0 || count_all) && (loose > 0 || !spares.is_empty()),
        Row::Spare(99) => true,
        Row::Spare(i) => i < spares.len(),
        Row::Bar => matches!(busy, Doing::Swap { .. } | Doing::Shells(_) | Doing::Seat | Doing::Rack | Doing::Cycle | Doing::Strip | Doing::Wrench),
    };
    for (r, mut node) in &mut rows {
        let d = if shown(*r) { Display::Flex } else { Display::None };
        if node.display != d {
            node.display = d;
        }
    }
    for mut a in &mut along {
        let w = percent(u * 100.0);
        if a.width != w {
            a.width = w;
        }
    }
    for (s, mut t, mut c) in &mut says {
        let (want, tint) = match s {
            Say::Name => (if cap.is_some() { it.id.def().short.to_string() } else { it.id.def().name.to_string() }.to_uppercase(), PALE),
            Say::Calibre => (cap.and_then(|_| it.round()).map_or(String::new(), |r| r.def().short.into()), DIM),
            Say::Mode => (if hands.kind.pump() { "PUMP" } else if hands.kind.bolt() { "BOLT" } else if hands.kind.breaks() { "BREAK" } else if auto { "AUTO" } else { "SINGLE" }.into(), PALE),
            Say::Zero => (format!("{:.0} m", hands.zeroed()), DIM),
            Say::Count if hands.jam => ("JAM".into(), RED),
            Say::Count if !look => (String::new(), PALE),
            Say::Count => (it.loaded.to_string(), if it.loaded == 0 { RED } else if left <= 0.25 { AMBER } else { PALE }),
            Say::Cap => (if !look { String::new() } else { format!("/{}", cap.unwrap_or(0)) }, DIM),
            Say::Loose => (if loose > 0 { format!("{loose} loose") } else { String::new() }, DIM),
            Say::Note => line.clone().unwrap_or_default(),
        };
        if t.0 != want {
            t.0 = want;
        }
        if c.0 != tint {
            c.0 = tint;
        }
    }
    for (p, mut b) in &mut pips {
        let lit = p.0 == 0 || auto;
        b.set_if_neq(BackgroundColor(if lit { BRASS } else { Color::srgba(1.0, 1.0, 1.0, 0.16) }));
    }
    let fill = |i: Option<usize>| match i {
        None => left.min(1.0),
        Some(i) => spares.get(i).map_or(0.0, |s| s.1),
    };
    for mut img in &mut pictures {
        let Some(pic) = fitted.and_then(crate::icons::icon) else { continue };
        if img.image != pic {
            img.image = pic;
        }
    }
    for (f, mut node) in &mut fulls {
        let h = percent(fill(f.0) * 100.0);
        if node.height != h {
            node.height = h;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_what_matters_most() {
        let key = |a: Action| if a == Action::Reload { "R" } else { "T" };
        let mut h = Hands { kind: HandKind::Rifle, ..default() };
        let mut ak = Item::loaded(crate::items::ItemId::Rifle, 20);
        assert_eq!(note(&h, &ak, 30, false, key), None);
        h.seen = 1.0;
        assert_eq!(note(&h, &ak, 30, false, key).unwrap().0, "7.62 in the chamber");
        h.jam = true;
        assert_eq!(note(&h, &ak, 30, false, key).unwrap().0, "Dud round   T to clear it");
        (h.jam, h.seen, ak.loaded) = (false, 0.0, 0);
        // Nothing tells you an AK's empty until it clicks.
        assert_eq!(note(&h, &ak, 30, false, key), None);
        ak.known = Some(0);
        assert_eq!(note(&h, &ak, 30, false, key).unwrap().0, "Empty   R to reload");
        (h.reload, h.reload_total) = (Some(1.0), 2.0);
        assert_eq!(note(&h, &ak, 30, false, key).unwrap().0, "Reloading");
    }
}
