//! What you've been sent into a raid to do, where you do it: things to look at, things to leave and
//! things to fetch (jobs.rs). They're on the list with the ways out and marked on your map, and there's
//! something there to see when you get to it. The server says when any of it's been done.

use super::{Ask, Raids, ask, jobs::Goal};
use crate::{
    UiMode, fonts,
    items::{Grid, Inventory, Item, ItemId},
    line::Line,
    menu::{ACCENT, DIM, INK},
    player::Player,
    settings::{Action, Binds},
    terrain::Terrain,
};
use bevy::{prelude::*, text::LetterSpacing};

/// How near you've to be to get on with it. (The server's a little easier about it.)
const REACH: f32 = 2.6;
const MOST: usize = 7;
pub const TINT: Color = Color::srgb(0.98, 0.84, 0.42);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (list, stand_up, get_on, bar).chain().run_if(super::online));
}

impl Raids {
    /// What there is still to do in this city, where it is, and what it's called.
    pub fn errands(&self) -> Vec<(Goal, Vec2)> {
        let sights = &self.ground().sights;
        let mut all: Vec<(Goal, Vec2)> = Vec::new();
        for o in self.jobs.on.iter().filter(|o| !o.over && self.is == super::rules::As::Yourself) {
            for (g, _) in o.job.goals.iter().zip(&o.got).filter(|(g, n)| **n < g.of()) {
                let Some((_, s)) = g.spot().filter(|(m, _)| *m == self.map) else { continue };
                if let Some(s) = sights.get(s as usize).filter(|_| !self.did.contains(g) && all.iter().all(|a| a.0 != *g)) {
                    // (Two things at one place are side by side.)
                    let by = all.iter().filter(|a| a.0.spot() == g.spot()).count();
                    all.push((*g, s.at + Vec2::X * by as f32));
                }
            }
        }
        all
    }
}

#[derive(Component)]
struct List;
/// One of its lines: what there is to do, and how far off.
#[derive(Component)]
struct Row(usize, bool);

/// Under the ways out, for as long as they're up.
fn list(mut commands: Commands, raids: Res<Raids>, mode: Res<UiMode>, you: Query<&Transform, With<Player>>, mut root: Query<&mut Visibility, With<List>>, mut rows: Query<(&Row, &mut Text)>, time: Res<Time<Real>>, mut due: Local<f32>) {
    let Ok(mut v) = root.single_mut() else {
        commands
            .spawn((List, Visibility::Hidden, Node { position_type: PositionType::Absolute, right: px(24), top: px(120), width: px(430), flex_direction: FlexDirection::Column, padding: UiRect::all(px(14)), row_gap: px(5), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.72)), Pickable::IGNORE))
            .with_children(|p| {
                p.spawn((Text::new("WHAT YOU CAME FOR"), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(3.0), TextColor(ACCENT)));
                for n in 0..MOST {
                    p.spawn(Node { column_gap: px(10), justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                        r.spawn((Row(n, false), Text::default(), fonts::regular(14.0), TextColor(INK), Node { flex_shrink: 1.0, ..default() }));
                        r.spawn((Row(n, true), Text::default(), fonts::regular(13.0), TextColor(DIM), Node { flex_shrink: 0.0, ..default() }));
                    });
                }
            });
        return;
    };
    let up = raids.inside && raids.arrived && !raids.dead && *mode == UiMode::Play && raids.listing > 0.0;
    *due -= time.delta_secs();
    if up && *due > 0.0 {
        return;
    }
    *due = 0.25;
    let at = you.single().map_or(Vec2::ZERO, |t| t.translation.xz());
    let mut all = if up { raids.errands() } else { Vec::new() };
    all.sort_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)));
    v.set_if_neq(if all.is_empty() { Visibility::Hidden } else { Visibility::Inherited });
    // (What city it's in goes without saying.)
    let place = format!(", in {}", raids.ground().name);
    for (r, mut text) in &mut rows {
        let words = all.get(r.0).map_or(String::new(), |(g, to)| if r.1 { format!("{:.0} m", (to.distance(at) / 10.0).round() * 10.0) } else { g.says().replace(&place, "") });
        if text.0 != words {
            text.0 = words;
        }
    }
}

/// Something put there to be found, or a place to leave something.
#[derive(Component)]
struct There(Goal);

/// What's lying at each place, and a chalked box where something's to be left.
fn stand_up(mut commands: Commands, raids: Res<Raids>, terrain: Option<Res<Terrain>>, (mut meshes, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>), there: Query<(Entity, &There)>, mut wood: Local<Option<(Handle<Mesh>, Handle<Mesh>, Handle<StandardMaterial>, Handle<StandardMaterial>)>>) {
    let Some(terrain) = terrain else { return };
    let all = if raids.inside && raids.arrived { raids.errands() } else { Vec::new() };
    for (e, t) in &there {
        // (What's been left stays left. What's been taken's gone.)
        let stays = raids.inside && matches!(t.0, Goal::Leave(..)) && raids.did.contains(&t.0);
        if !stays && all.iter().all(|a| a.0 != t.0) {
            commands.entity(e).despawn();
        }
    }
    for (n, (g, at)) in all.iter().enumerate().filter(|(_, a)| there.iter().all(|t| t.1.0 != a.0)) {
        let on = Vec3::new(at.x, terrain.height(at.x, at.y), at.y);
        let (plank, slat, brown, paint) = wood.get_or_insert_with(|| {
            let brown = mats.add(StandardMaterial { base_color: Color::srgb(0.24, 0.17, 0.10), perceptual_roughness: 0.9, ..default() });
            let paint = mats.add(StandardMaterial { base_color: Color::srgb(0.80, 0.62, 0.16), perceptual_roughness: 0.8, ..default() });
            (meshes.add(Cuboid::new(0.74, 0.035, 0.52)), meshes.add(Cuboid::new(0.09, 0.09, 0.52)), brown, paint)
        });
        let lies = match g {
            Goal::Fetch(_, _, t) => Some(t.looks()),
            Goal::Leave(..) => None,
            _ => continue,
        };
        // A pallet's end, with a painted edge, so it's found and not tripped over.
        commands.spawn((There(*g), Name::new("Errand"), Transform::from_translation(on).with_rotation(Quat::from_rotation_y(n as f32 * 1.3 + at.x)), Visibility::default())).with_children(|p| {
            for x in [-0.3, 0.3] {
                p.spawn((Mesh3d(slat.clone()), MeshMaterial3d(brown.clone()), Transform::from_xyz(x, 0.045, 0.0)));
            }
            p.spawn((Mesh3d(plank.clone()), MeshMaterial3d(if lies.is_some() { brown.clone() } else { paint.clone() }), Transform::from_xyz(0.0, 0.107, 0.0)));
        });
        if let Some(id) = lies {
            put(&mut commands, *g, on + Vec3::Y * 0.125, id);
        }
    }
}

/// One of those lying there, and nobody can pick it up in the ordinary way.
fn put(commands: &mut Commands, g: Goal, at: Vec3, id: ItemId) {
    let mut grid = Grid::new(8, 4);
    let _ = grid.insert(Item::new(id, 1));
    commands.spawn((There(g), super::RaidBag(u32::MAX), crate::drops::lying(crate::drops::LOOSE, at, grid))).remove::<crate::Interactable>();
}

/// By one of them: say what there is to do, and get on with it when asked.
fn get_on(line: Option<Res<Line>>, (keys, binds, mode): (Res<ButtonInput<KeyCode>>, Res<Binds>, Res<UiMode>), mut raids: ResMut<Raids>, inv: Res<Inventory>, you: Query<&Transform, With<Player>>) {
    let at = you.single().map_or(Vec2::MAX, |t| t.translation.xz());
    let on = raids.inside && raids.arrived && !raids.dead && *mode == UiMode::Play && raids.busy.is_none();
    let here = if on { raids.errands().into_iter().find(|(g, to)| matches!(g, Goal::Leave(..) | Goal::Fetch(..)) && to.distance(at) < REACH) } else { None };
    let key = binds.name(Action::Interact);
    let (say, can) = match here.map(|h| h.0) {
        Some(Goal::Fetch(_, _, t)) => (Some(format!("{key}: take {}", t.name())), true),
        Some(Goal::Leave(_, _, id)) if inv.count(id) > 0 => (Some(format!("{key}: leave {} here", super::jobs::one(id))), true),
        Some(Goal::Leave(_, _, id)) => (Some(format!("You've no {} on you to leave here", id.def().name.to_lowercase())), false),
        _ => (None, false),
    };
    if raids.nudge != say {
        raids.nudge = say;
    }
    if let (true, Some((g, _)), Some(line)) = (can && binds.just_pressed(&keys, Action::Interact), here, line) {
        ask(&line, &Ask::Errand(g));
    }
}

#[derive(Component)]
struct Bar;
#[derive(Component)]
struct Full;

/// How far on you are with it.
fn bar(mut commands: Commands, time: Res<Time<Real>>, mut raids: ResMut<Raids>, mut root: Query<&mut Visibility, With<Bar>>, mut full: Query<&mut Node, With<Full>>) {
    let (Ok(mut v), Ok(mut n)) = (root.single_mut(), full.single_mut()) else {
        commands.spawn((Bar, Visibility::Hidden, Node { position_type: PositionType::Absolute, bottom: percent(24), width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(6), ..default() }, Pickable::IGNORE)).with_children(|p| {
            p.spawn((Text::new("STAY WHERE YOU ARE"), fonts::bold(13.0), LetterSpacing::Px(2.0), TextColor(INK)));
            p.spawn((Node { width: px(260), height: px(5), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)))).with_child((Full, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(ACCENT)));
        });
        return;
    };
    let dt = time.delta_secs();
    if let Some((left, _)) = &mut raids.busy {
        *left = (*left - dt).max(0.0);
    }
    v.set_if_neq(if raids.inside && !raids.dead && raids.busy.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some((left, all)) = raids.busy {
        n.width = percent(100.0 * (1.0 - left / all.max(0.1)));
    }
}

/// What to mark on your map, in a raid or looking at going on one.
pub fn marks(raids: &Raids) -> Vec<(Vec2, &'static str, Color)> {
    let map = if raids.inside { raids.map } else if let Some((m, super::rules::As::Yourself)) = raids.choosing { m } else { return Vec::new() };
    let sights = &super::ground::GROUNDS[map as usize].sights;
    let mut all: Vec<(Vec2, &'static str, Color)> = Vec::new();
    for o in raids.jobs.on.iter().filter(|o| !o.over) {
        for (g, _) in o.job.goals.iter().zip(&o.got).filter(|(g, n)| **n < g.of() && !(raids.inside && raids.did.contains(g))) {
            if let Some(s) = g.spot().filter(|(m, _)| *m == map).and_then(|(_, s)| sights.get(s as usize)).filter(|s| all.iter().all(|a| a.0 != s.at)) {
                all.push((s.at, s.name.as_str(), TINT));
            }
        }
    }
    all
}
