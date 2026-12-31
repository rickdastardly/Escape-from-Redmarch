//! People at the markets with nothing to sell: they wander along the row, stop to look a stall over,
//! have a word and move on, and get down when there's shooting. They step round each other, and out
//! of your way. (Who's behind the counters is market.rs.)

use crate::{
    WorldRng,
    ground,
    market::{markets, stall_at},
    physics::Colliders,
    player::Player,
    sky::DayClock,
    terrain::Terrain,
    weapons::Gunshot,
};
use bevy::prelude::*;
use rand::{Rng, rngs::StdRng};
use std::f32::consts::{PI, TAU};

/// How many there are by day and by night.
const BY_DAY: usize = 8;
const BY_NIGHT: usize = 3;
/// They're there when you're nearer than this, and gone when you're further than that.
const NEAR: f32 = 130.0;
const FAR: f32 = 165.0;
/// Nobody comes or goes with you closer than this.
const UNSEEN: f32 = 60.0;
/// How far off shooting has to be to get them down, and how long they stay there.
const SCARE: f32 = 45.0;
const DOWN: f32 = 7.0;
/// What the walk was recorded at, m/s.
const WALK: f32 = 1.4;
/// Elbow room.
const ROOM: f32 = 1.25;

const FACES: [(&str, bool); 10] = [
    ("folk_elder", false),
    ("folk_matron", true),
    ("folk_denim", false),
    ("folk_townswoman", true),
    ("folk_rigger", false),
    ("folk_jacket", false),
    ("folk_drover", false),
    ("folk_fitter", false),
    ("folk_skipper", false),
    ("folk_porter", false),
];

#[derive(Component)]
struct Shopper {
    market: usize,
    n: usize,
    /// Where they are and where they're headed, in the market's own frame.
    at: Vec2,
    path: Vec<Vec2>,
    /// The spot they're at or making for: a stall, and which place along its counter.
    spot: (usize, usize),
    yaw: f32,
    speed: f32,
    /// How fast this one walks.
    pace: f32,
    /// Seconds left standing here, and of keeping their head down.
    wait: f32,
    scared: f32,
    /// Which way they're looking from the counter, and when they'll look elsewhere.
    glance: (f32, f32),
    /// Their moves, once the model's in: what has the clips, and which is playing.
    rig: Option<(Entity, usize)>,
}

#[derive(Resource)]
struct Moves {
    graph: Handle<AnimationGraph>,
    nodes: Vec<AnimationNodeIndex>,
}

const WALKING: usize = 0;
const STANDING: usize = 1;
const STANDING_F: usize = 2;
const CROUCHED: usize = 3;

pub struct ShoppersPlugin;

impl Plugin for ShoppersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (come_and_go, browse, act).chain().run_if(crate::in_play));
    }
}

/// Along the counter from the middle, clear of the stool, the slate and whoever's dealing.
const PLACES: [f32; 3] = [-1.4, -0.55, 1.65];

/// Up at a counter, in the market's frame.
fn place((stall, k): (usize, usize)) -> Vec2 {
    stall_at(stall) + Vec2::new(PLACES[k], -0.42)
}

/// The way along the front of the stalls at `u`, `off` metres out: they stand on a slight curve.
fn lane(u: f32, off: f32) -> Vec2 {
    let s = stall_at(2);
    Vec2::new(u, s.y - (u / 7.4).abs() * 0.45 - off)
}

/// Back from the counter, along, and up to the next.
fn way(from: Vec2, to: (usize, usize), off: f32) -> Vec<Vec2> {
    let end = place(to);
    // (Next to each other: there's no need to step right out and back.)
    if from.distance(end) < 1.6 {
        return vec![end];
    }
    let dir = (end.x - from.x).signum();
    let mut out = vec![lane(from.x + dir * 0.9, off)];
    let mut u = from.x + dir * 4.0;
    while (end.x - u) * dir > 1.4 {
        out.push(lane(u, off));
        u += dir * 3.0;
    }
    out.push(lane(end.x - dir * 0.7, off));
    out.push(end);
    out
}

/// Somewhere else to look, that nobody's at or going to.
fn next(from: (usize, usize), taken: &[(usize, usize)], rng: &mut StdRng) -> Option<(usize, usize)> {
    (0..12).map(|_| (rng.random_range(0..5), rng.random_range(0..PLACES.len()))).find(|s| s.0 != from.0 && !taken.contains(s))
}

fn come_and_go(
    mut commands: Commands,
    server: Res<AssetServer>,
    (time, clock): (Res<Time>, Res<DayClock>),
    mut wait: Local<f32>,
    me: Query<&Transform, With<Player>>,
    out: Query<(Entity, &Shopper)>,
    mut rng: ResMut<WorldRng>,
    // The last market you were near, and whether it's been filled since.
    mut full: Local<Option<usize>>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.7;
    let Ok(me) = me.single().map(|t| t.translation.xz()) else { return };
    let rng = &mut rng.0;
    let many = if (0.27..0.88).contains(&clock.t) { BY_DAY } else { BY_NIGHT };
    for (e, s) in &out {
        let off = markets()[s.market].frame.at.distance(me);
        if off > FAR || s.n >= many && off > UNSEEN {
            commands.entity(e).despawn();
        }
    }
    let Some((m, p)) = markets().iter().enumerate().find(|(_, p)| p.frame.at.distance(me) < NEAR) else {
        *full = None;
        return;
    };
    // They're there before you can see them, or as soon as you are, if that's how you got here.
    if *full == Some(m) && p.frame.at.distance(me) < UNSEEN {
        return;
    }
    *full = Some(m);
    let mut taken: Vec<_> = out.iter().filter(|(_, s)| s.market == m).map(|(_, s)| s.spot).collect();
    for n in (0..many).filter(|n| !out.iter().any(|(_, s)| s.market == m && s.n == *n)) {
        let Some(spot) = next((9, 0), &taken, rng) else { continue };
        taken.push(spot);
        let mut s = Shopper {
            market: m,
            n,
            at: place(spot),
            path: Vec::new(),
            spot,
            yaw: 0.0,
            speed: 0.0,
            pace: rng.random_range(0.95..1.35),
            wait: rng.random_range(0.0..14.0),
            scared: 0.0,
            glance: (0.0, 0.0),
            rig: None,
        };
        // Half of them are on their way somewhere already.
        if n % 2 == 0
            && let Some(to) = next(spot, &taken, rng)
        {
            s.path = way(s.at, to, rng.random_range(1.75..2.35));
            let k = rng.random_range(0..s.path.len().max(2) - 1);
            s.at = s.path[k];
            s.path.drain(..=k);
            let d = s.path[0] - s.at;
            (s.yaw, s.speed) = (d.x.atan2(d.y), s.pace);
            (s.spot, s.wait) = (to, 0.0);
            taken.push(to);
        }
        let (face, _) = FACES[(n * 3 + m * 7) % FACES.len()];
        let at = p.frame.out(s.at);
        commands
            .spawn((Name::new("shopper"), s, crate::story::Idler, crate::attire::Attire::new(crate::attire::passing(n * 5 + m * 3), face), Transform::from_xyz(at.x, -900.0, at.y), Visibility::Hidden))
            .with_child((WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(format!("characters/{face}.glb")))), Transform::default()));
    }
}

fn browse(
    time: Res<Time>,
    (terrain, colliders): (Res<Terrain>, Res<Colliders>),
    me: Query<&Transform, (With<Player>, Without<Shopper>)>,
    mut shots: MessageReader<Gunshot>,
    mut all: Query<(&mut Shopper, &mut Transform)>,
    mut rng: ResMut<WorldRng>,
) {
    let (dt, rng) = (time.delta_secs().min(0.05), &mut rng.0);
    let bangs: Vec<Vec2> = shots.read().filter(|s| s.loud > 0.0).map(|s| s.pos.xz()).collect();
    let me = me.single().ok().map(|t| t.translation.xz());
    let others: Vec<(usize, usize, Vec2, (usize, usize))> = all.iter().map(|(s, _)| (s.market, s.n, s.at, s.spot)).collect();
    for (mut s, mut t) in &mut all {
        let f = markets()[s.market].frame;
        let world = f.out(s.at);
        if bangs.iter().any(|b| b.distance(world) < SCARE) {
            s.scared = DOWN + rng.random_range(0.0..3.0);
        }
        s.scared = (s.scared - dt).max(0.0);
        let near: Vec<Vec2> = others.iter().filter(|o| o.0 == s.market && o.1 != s.n).map(|o| o.2).collect();
        let you = me.map(|m| f.within(m));
        // Where they'd like to be going.
        let mut want = Vec2::ZERO;
        if s.scared <= 0.0 {
            if let Some(to) = s.path.first().copied() {
                let last = s.path.len() == 1;
                let d = to - s.at;
                if d.length() < if last { 0.07 } else { 0.55 } {
                    s.path.remove(0);
                    if last {
                        s.wait = rng.random_range(5.0..19.0);
                    }
                } else {
                    let slow = if last { (d.length() / 0.7).clamp(0.3, 1.0) } else { 1.0 };
                    want = d.normalize() * slow * s.pace;
                }
            } else {
                s.wait -= dt;
                if s.wait <= 0.0 {
                    let taken: Vec<_> = others.iter().filter(|o| o.0 == s.market).map(|o| o.3).collect();
                    match next(s.spot, &taken, rng) {
                        Some(to) => (s.path, s.spot) = (way(s.at, to, rng.random_range(1.75..2.35)), to),
                        None => s.wait = 4.0,
                    }
                }
            }
        }
        // Round anybody in the way, always by the same side, so two people meeting don't dance.
        if want != Vec2::ZERO {
            let ahead = want.normalize();
            for o in near.iter().chain(&you) {
                let d = *o - s.at;
                let far = d.length();
                if far < ROOM && far > 0.01 && d.dot(ahead) > 0.0 {
                    let k = 1.0 - far / ROOM;
                    want = (want + ahead.perp() * s.pace * k * 1.6 - ahead * s.pace * k * 0.5).clamp_length_max(s.pace);
                }
            }
        }
        // They make room for you, whatever they're doing.
        let mut give = Vec2::ZERO;
        if let Some(d) = you.map(|y| s.at - y).filter(|d| d.length() < 0.62) {
            give = d.normalize_or(Vec2::NEG_Y) * (0.62 - d.length()) * 6.0;
        }
        let heading = Vec2::new(s.yaw.sin(), s.yaw.cos());
        let go = want.length() * heading.dot(want.normalize_or_zero()).max(0.0);
        s.speed += (go - s.speed).clamp(-3.2 * dt, 1.9 * dt);
        let step = heading * s.speed + give;
        s.at += step * dt;
        // (Never into the counter.)
        s.at.y = s.at.y.min(lane(s.at.x, 0.3).y);
        // Facing the way they walk; at a counter, the counter, with a look along it now and then.
        let face = if want.length() > 0.05 {
            want.x.atan2(want.y)
        } else if s.path.is_empty() {
            s.glance.1 -= dt;
            if s.glance.1 <= 0.0 {
                s.glance = (rng.random_range(-0.5..0.5), rng.random_range(2.0..5.5));
            }
            s.glance.0
        } else {
            s.yaw
        };
        let turn = (face - s.yaw + PI).rem_euclid(TAU) - PI;
        // Quicker for a big turn, and it eases off at the end.
        s.yaw += (turn * 4.5).clamp(-3.4, 3.4) * dt;
        let world = f.out(s.at);
        let y = if t.translation.y < -800.0 { terrain.height(world.x, world.y) + 0.1 } else { t.translation.y };
        let floor = ground::under(Vec3::new(world.x, y, world.y), &terrain, &colliders).map_or(y, |g| g.height);
        t.translation = Vec3::new(world.x, y + (floor - y) * (10.0 * dt).min(1.0), world.y);
        t.rotation = Quat::from_rotation_y(f.yaw() + s.yaw);
    }
}

fn act(
    mut commands: Commands,
    server: Res<AssetServer>,
    moves: Option<Res<Moves>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut all: Query<(Entity, &mut Shopper, &mut Visibility)>,
    kids: Query<&Children>,
    mut players: Query<(&mut AnimationPlayer, Option<&mut AnimationTransitions>)>,
) {
    let Some(moves) = moves else {
        if !all.is_empty() {
            let clips = [("soldier_05", 5), ("soldier_05", 3), ("mara", 1), ("soldier_05", 2)].map(|(f, n)| server.load(GltfAssetLabel::Animation(n).from_asset(format!("characters/{f}.glb"))));
            let (graph, nodes) = AnimationGraph::from_clips(clips);
            commands.insert_resource(Moves { graph: graphs.add(graph), nodes });
        }
        return;
    };
    for (e, mut s, mut vis) in &mut all {
        let Some((who, now)) = s.rig else {
            if let Some(k) = kids.iter_descendants(e).find(|k| players.contains(*k)) {
                commands.entity(k).insert((AnimationGraphHandle(moves.graph.clone()), AnimationTransitions::new()));
                s.rig = Some((k, usize::MAX));
            }
            continue;
        };
        let Ok((mut p, Some(mut tr))) = players.get_mut(who) else { continue };
        let female = FACES[(s.n * 3 + s.market * 7) % FACES.len()].1;
        let clip = if s.scared > 0.0 && s.speed < 0.3 {
            CROUCHED
        } else if s.speed > if now == WALKING { 0.12 } else { 0.25 } {
            WALKING
        } else if female {
            STANDING_F
        } else {
            STANDING
        };
        if clip != now {
            // (Nobody breathes in time with anybody else.)
            let from = if clip == WALKING { 0.0 } else { (s.n as f32 * 1.7 + s.market as f32) % 5.0 };
            let blend = if now == usize::MAX { 0.0 } else { 0.32 };
            tr.play(&mut p, moves.nodes[clip], std::time::Duration::from_secs_f32(blend)).repeat().seek_to(from);
            s.rig = Some((who, clip));
        } else {
            // Not seen until they're moving: the model stands with its arms out before that.
            vis.set_if_neq(Visibility::Inherited);
        }
        if clip == WALKING
            && let Some(a) = p.animation_mut(moves.nodes[clip])
        {
            a.set_speed((s.speed / WALK).clamp(0.45, 1.3));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn the_way_between_two_stalls_keeps_off_the_furniture() {
        // Tables, the cart and the poles (market.rs, `way`), and the slates beside the stalls.
        let mid = stall_at(2);
        let mut things: Vec<(Vec2, f32)> = [(-7.4, -4.4, 1.05), (3.9, -4.1, 1.05), (11.2, -4.6, 1.05), (-13.4, -5.0, 1.0)].map(|(x, z, r)| (mid + Vec2::new(x, z), r)).to_vec();
        things.extend((0..6).map(|i| i as f32 - 2.5).map(|i| (mid + Vec2::new(i * 7.4, -5.6 - i.abs() * 0.32), 0.3)));
        for from in 0..5 {
            for to in (0..5).filter(|t| *t != from) {
                for (a, b) in [(0, 2), (2, 0), (1, 1)] {
                    for off in [1.75, 2.35] {
                        let mut at = place((from, a));
                        let end = place((to, b));
                        for p in way(at, (to, b), off) {
                            for k in 0..=20 {
                                let q = at.lerp(p, k as f32 / 20.0);
                                for (c, r) in &things {
                                    assert!(q.distance(*c) > r + 0.2, "{from} to {to}: {q} is in the thing at {c}");
                                }
                            }
                            at = p;
                        }
                        assert_eq!(at, end);
                    }
                }
            }
        }
    }

    #[test]
    fn nobody_goes_where_somebody_is() {
        let mut rng = StdRng::seed_from_u64(2);
        let taken = [(1, 0), (1, 1), (1, 2), (3, 0)];
        for _ in 0..200 {
            let s = next((0, 0), &taken, &mut rng).unwrap();
            assert!(s.0 != 0 && !taken.contains(&s));
        }
    }
}
