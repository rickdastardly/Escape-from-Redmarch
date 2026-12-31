//! The parts of a task that happen on the spot: something to leave there or put right with your
//! own hands, and ground to hold while they come for you.
//!
//! Whatever has to be left or worked on is a box or a set that turns up when you get near and
//! stays till you've moved on, at the same place each time. Its key has to be held down until
//! it's done; let go, or walk off, and you start again.

use crate::{
    Interact, Interactable, Notify, UiMode, WorldRng,
    ai::{Role, ScavAssets, spawn_for},
    factions::Side,
    items::Inventory,
    physics::{ColKind, Collider, Colliders, Shape},
    player::Player,
    settings::{Action, Binds},
    sky::DayClock,
    story::{Objective, Status, Story, carried, take},
    terrain::Terrain,
    world::WorldAssets,
};
use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::collections::HashMap;

/// Which task, and which of its goals.
type Goal = (usize, usize);

/// How near you have to be for the thing to turn up, and how far before it's cleared away.
const NEAR: f32 = 75.0;
const FAR: f32 = 170.0;
/// Seconds outside before you've given the ground up.
const GRACE: f32 = 6.0;

/// You've put your hand on something a task wants you to see to.
#[derive(Message, Clone, Copy)]
pub struct Begin(pub Entity);

/// The box or the set, and which goal it's for.
#[derive(Component)]
struct Mark(Goal);

struct Prop {
    entity: Entity,
    at: Vec3,
}

struct Doing {
    goal: Goal,
    what: Entity,
    at: Vec3,
    t: f32,
    total: f32,
    words: String,
}

struct Holding {
    goal: Goal,
    /// Seconds held, and seconds since you stepped out.
    t: f32,
    out: f32,
    /// How many lots of them have come.
    waves: u32,
}

#[derive(Resource, Default)]
pub struct Errands {
    props: HashMap<Goal, Prop>,
    doing: Option<Doing>,
    holding: Option<Holding>,
    next: f32,
}

impl Errands {
    /// For the bar: what you're busy with, seconds left, and how far through.
    pub fn busy(&self) -> Option<(String, f32)> {
        self.doing.as_ref().map(|d| (format!("{}   {:.1}s", d.words, (d.total - d.t).max(0.0)), d.t / d.total))
    }

    /// Exactly where the thing for this goal is, once it's there.
    pub fn at(&self, goal: Goal) -> Option<Vec2> {
        self.props.get(&goal).map(|p| p.at.xz())
    }
}

pub struct ErrandsPlugin;

impl Plugin for ErrandsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Errands>().add_message::<Begin>().add_systems(Update, (stand, work, hold).chain().run_if(resource_exists::<WorldAssets>.and_then(resource_exists::<ScavAssets>)).run_if(crate::raid::offline));
    }
}

/// Every goal of an open task that's still to do.
fn open<'a>(story: &'a Story, inv: &'a Inventory, day: u32) -> impl Iterator<Item = (Goal, &'a Objective)> {
    (0..story.defs.len()).filter(|i| story.status[*i] == Status::Active).flat_map(move |i| {
        let met = move |k: usize| story.met(i, k, inv, day);
        story.defs[i].objectives.iter().enumerate().filter(move |(k, _)| !met(*k)).map(move |(k, o)| ((i, k), o))
    })
}

/// Metres between one thing to do and the next.
const APART: f32 = 3.0;

/// Put out what's wanted near you, and clear away what isn't.
#[allow(clippy::too_many_arguments)]
fn stand(
    mut commands: Commands,
    time: Res<Time>,
    mut errands: ResMut<Errands>,
    (story, inv, clock): (Res<Story>, Res<Inventory>, Res<DayClock>),
    (terrain, assets): (Res<Terrain>, Res<WorldAssets>),
    mut colliders: ResMut<Colliders>,
    place: crate::menu::Place,
    players: Query<&Transform, With<Player>>,
) {
    let Ok(me) = players.single().map(|t| t.translation.xz()) else { return };
    errands.next -= time.delta_secs();
    if errands.next > 0.0 {
        return;
    }
    errands.next = 0.5;
    let wanted: Vec<(Goal, Vec3, String, bool)> = open(&story, &inv, clock.day)
        .filter_map(|(g, o)| match o {
            Objective::Leave { at, item, count, .. } => Some((g, at.round()?, format!("Leave {} here", item.counted(*count)), false)),
            Objective::Work { at, what, .. } => Some((g, at.round()?, what.clone(), true)),
            _ => None,
        })
        .collect();
    errands.props.retain(|g, p| {
        let still = wanted.iter().any(|w| w.0 == *g);
        let d = p.at.xz().distance(me);
        let keep = d < FAR && (still || d < 45.0);
        if !keep {
            colliders.remove_entity(p.entity);
            commands.entity(p.entity).try_despawn();
        } else if !still {
            commands.entity(p.entity).remove::<Interactable>();
        }
        keep
    });
    for (g, round, label, set) in wanted {
        if errands.props.contains_key(&g) || round.xy().distance(me) > NEAR || !place.ready(me) {
            continue;
        }
        let id = &story.defs[g.0].id;
        let mut rng = StdRng::seed_from_u64(id.bytes().fold(g.1 as u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64)));
        // (Clear of the others: with two in one place you could only ever get at the nearer.)
        let near = |at: &Vec3| errands.props.values().any(|p| p.at.xz().distance(at.xz()) < APART);
        let spot = |rng: &mut StdRng| crate::homes::room(round.xy(), (round.z * 0.6).clamp(1.0, 13.0), Vec2::INFINITY, &terrain, &colliders, rng);
        let Some(at) = (0..12).filter_map(|_| spot(&mut rng)).find(|at| !near(at)).or_else(|| spot(&mut rng)) else { continue };
        let yaw = rng.random_range(0.0..std::f32::consts::TAU);
        let rot = Quat::from_rotation_y(yaw);
        let entity = commands
            .spawn((Name::new("Errand"), Mark(g), Transform::from_translation(at).with_rotation(rot), Visibility::default(), Interactable { kind: Interact::Errand, label, radius: 1.0 }))
            .with_children(|c| {
                if set {
                    c.spawn((Mesh3d(assets.wood_crate.clone()), MeshMaterial3d(assets.wood_crate_mat.clone()), Transform::default()));
                    c.spawn((Mesh3d(assets.radio.clone()), MeshMaterial3d(assets.radio_mat.clone()), Transform::from_xyz(0.0, assets.wood_crate_top, 0.0)));
                } else {
                    c.spawn((Mesh3d(assets.mil_crate.clone()), MeshMaterial3d(assets.mil_crate_mat.clone()), Transform::from_scale(Vec3::new(1.5, 1.75, 1.4))));
                }
            })
            .id();
        let half = if set { Vec3::new(0.4, 0.35, 0.3) } else { Vec3::new(0.55, 0.22, 0.3) };
        colliders.add(Collider { entity, pos: at + Vec3::Y * half.y, shape: Shape::Box { half, yaw }, kind: ColKind::Prop, solid: true });
        errands.props.insert(g, Prop { entity, at });
    }
}

#[allow(clippy::too_many_arguments)]
fn work(
    time: Res<Time>,
    mut errands: ResMut<Errands>,
    mut story: ResMut<Story>,
    mut inv: ResMut<Inventory>,
    (binds, keys, mode): (Res<Binds>, Res<ButtonInput<KeyCode>>, Res<UiMode>),
    mut begin: MessageReader<Begin>,
    marks: Query<(&Mark, &GlobalTransform)>,
    mut reach: ResMut<crate::reach::Reach>,
    players: Query<&Transform, With<Player>>,
    mut notify: MessageWriter<Notify>,
) {
    let Ok(me) = players.single().map(|t| t.translation) else { return };
    for b in begin.read() {
        let Ok((Mark(g), at)) = marks.get(b.0) else { continue };
        let (words, total) = match story.defs.get(g.0).and_then(|d| d.objectives.get(g.1)) {
            Some(Objective::Leave { item, count, secs, .. }) => {
                if carried(&inv, *item) < *count {
                    notify.write(Notify(format!("You need {} with you", item.counted(*count))));
                    continue;
                }
                (format!("Leaving {}", item.counted(*count)), *secs)
            }
            Some(Objective::Work { secs, .. }) => ("Working".to_string(), *secs),
            _ => continue,
        };
        if errands.doing.as_ref().is_some_and(|d| d.what == b.0) {
            continue;
        }
        errands.doing = Some(Doing { goal: *g, what: b.0, at: at.translation(), t: 0.0, total: total.max(0.5), words });
    }
    let Some(d) = &mut errands.doing else { return };
    if *mode != UiMode::Play || !binds.pressed(&keys, Action::Interact) || d.at.distance(me) > 3.0 || marks.get(d.what).is_err() {
        errands.doing = None;
        return;
    }
    d.t += time.delta_secs();
    if d.t < d.total {
        // Hands on it all the while.
        if !reach.on() {
            reach.start(crate::reach::How::Press, Some((d.what, Interact::Errand)), d.at + Vec3::Y * 0.6);
        }
        return;
    }
    let goal = d.goal;
    errands.doing = None;
    if let Some(Objective::Leave { item, count, .. }) = story.defs[goal.0].objectives.get(goal.1).cloned() {
        // (What was in a bag that's left stays in your hands, or goes on the ground: nobody's
        // asked for a bag yet.)
        take(&mut inv, item, count, &mut Vec::new());
    }
    story.advance(goal, u32::MAX, &mut notify);
}

/// Ground to hold: the clock runs while you're on it, and they keep coming.
#[allow(clippy::too_many_arguments)]
fn hold(
    mut commands: Commands,
    time: Res<Time>,
    mut errands: ResMut<Errands>,
    mut story: ResMut<Story>,
    (inv, clock, mode): (Res<Inventory>, Res<DayClock>, Res<UiMode>),
    (assets, terrain, colliders): (Res<ScavAssets>, Res<Terrain>, Res<Colliders>),
    mut rng: ResMut<WorldRng>,
    players: Query<&Transform, With<Player>>,
    mut notify: MessageWriter<Notify>,
) {
    let Ok(me) = players.single().map(|t| t.translation.xz()) else { return };
    if *mode == UiMode::Dead {
        errands.holding = None;
    }
    if matches!(*mode, UiMode::Menu | UiMode::Dead | UiMode::Asleep | UiMode::Workout) {
        return;
    }
    let dt = time.delta_secs();
    let on = |story: &Story, g: Goal, room: f32| matches!(&story.defs[g.0].objectives[g.1], Objective::Hold { at, .. } if at.holds(me, room));
    if errands.holding.is_none() {
        // One at a time.
        let here = open(&story, &inv, clock.day).find(|(g, o)| matches!(o, Objective::Hold { .. }) && on(&story, *g, 0.0) && story.earlier_done(*g, &inv, clock.day)).map(|(g, _)| g);
        if let Some(goal) = here {
            errands.holding = Some(Holding { goal, t: 0.0, out: 0.0, waves: 0 });
            notify.write(Notify("Hold this ground. They'll have seen you come in.".into()));
        }
    }
    let Some(h) = &mut errands.holding else { return };
    let g = h.goal;
    let Some(&Objective::Hold { secs, waves, garrison, by, ref at, .. }) = story.defs[g.0].objectives.get(g.1) else { return };
    let round = at.round().unwrap_or(me.extend(10.0));
    if story.status[g.0] != Status::Active || story.progress[g.0][g.1] >= secs {
        errands.holding = None;
        return;
    }
    if !on(&story, g, 8.0) {
        let first = h.out == 0.0;
        h.out += dt;
        if first {
            notify.write(Notify("You're leaving the ground you're meant to hold".into()));
        }
        if h.out > GRACE {
            errands.holding = None;
            story.set_back(g);
            notify.write(Notify("You gave the ground up. It'll have to be held from the start.".into()));
        }
        return;
    }
    h.out = 0.0;
    // A lot of them soon after you get there, the rest spread over the time.
    let due = (0..waves).filter(|w| h.t > 5.0 + *w as f32 * (secs as f32 / waves.max(1) as f32)).count() as u32;
    if due > h.waves {
        h.waves = due;
        let rng = &mut rng.0;
        let a = rng.random_range(0.0..std::f32::consts::TAU);
        let n = rng.random_range(2..=3);
        let to = Vec3::new(round.x, terrain.height(round.x, round.y), round.y);
        for k in 0..n {
            let from = round.xy() + Vec2::from_angle(a + k as f32 * 0.12) * (round.z.min(60.0) + 75.0);
            if let Some(at) = crate::homes::room(from, 8.0, me, &terrain, &colliders, rng) {
                let e = spawn_for(&mut commands, &assets, &terrain, at, to, true, if garrison { Role::Garrison } else { Role::Scav }, by.unwrap_or(if garrison { Side::Garrison } else { Side::Loose }), None, None, rng);
                commands.entity(e).insert(crate::homes::Walker);
            }
        }
        notify.write(Notify(format!("Shapes moving in from the {}", crate::power::bearing(Vec3::new(a.cos(), 0.0, a.sin())))));
    }
    let was = h.t as u32;
    h.t += dt;
    let add = h.t as u32 - was;
    if add > 0 {
        story.advance(g, add, &mut notify);
    }
}
