//! People moving in. Ask anyone you've won over to come and live at your base, and they get to
//! work round it: a fence with gates in it, plots to grow food in, houses with beds, lights, and in
//! time stone where there was timber, your own walls included. While there's a spare bed and food in
//! the ground, others hear about it and turn up.
//!
//! `next` decides what to do next from what's already standing, so nothing has to be remembered but
//! where the fence goes: knock something down and they'll put it up again.

use crate::{
    Notify, UiMode, WorldRng,
    ai::{Role, Scav, ScavAssets, spawn_for},
    audio::{Sfx, SfxKind},
    building::{BaseGrid, BuildAssets, CELL, Make, Piece, Plan, ROOF_TOP, Slot, Structure, WALL_H, destroy, edge_pose, fence_foot, spawn_made},
    campworks::{Act, Post},
    factions::{Side, Ties},
    items::{Item, ItemId, LootBox},
    physics::{ColKind, Collider, Colliders, Shape},
    player::Player,
    region::REGION,
    sky::DayClock,
    terrain::Terrain,
    world::WorldAssets,
};
use bevy::prelude::*;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};

/// Where a friend is posted who lives with you.
pub const HERE: &str = "your base";

/// What there is to remember about it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Camp {
    /// The cells inside the fence, from and up to: x, z, x, z.
    pub ring: Option<[i32; 4]>,
    /// The near corner of each house, and which way its door faces.
    pub houses: Vec<(i32, i32, u8)>,
    /// Where the plots are.
    pub plots: Vec<Vec2>,
    /// People who've turned up of their own accord, by their place in `NAMES`.
    pub others: Vec<u8>,
    /// Work done and not yet used, in seconds of one person's time.
    pub work: f32,
    /// No waiting between jobs, for looking at what they make.
    #[serde(skip)]
    pub rush: bool,
    /// The last day somebody could have turned up, and food was brought in.
    pub day: u32,
}

/// Who might turn up, and which body they have.
const NAMES: [(&str, &str); 12] = [
    ("Ida Crane", "folk_townswoman"), ("Bram Oxley", "folk_denim"), ("Nora Pell", "folk_jacket"), ("Col Winter", "folk_porter"),
    ("Greta Hale", "folk_matron"), ("Joss Merrin", "folk_fitter"), ("Ada Thorpe", "folk_nurse"), ("Wilf Garrick", "folk_elder"),
    ("Lena Stroud", "folk_runner"), ("Perrin Dow", "folk_rigger"), ("Tess Marlow", "folk_drover"), ("Alby Knox", "folk_wood"),
];

/// The most who'll live with you, the ones you asked and the ones who came.
pub const MOST: usize = 14;
/// How far from your own walls the fence goes, in cells, and the least it encloses.
const ROOM: i32 = 6;
const LEAST: i32 = 16;
/// They get on with it while you're this close; further off the work's saved up, up to a limit.
const CLOSE: f32 = 170.0;
const SAVED: f32 = 600.0;

/// Friends of yours who live here, by their place in `folk::PEOPLE`.
pub fn friends(t: &Ties) -> impl Iterator<Item = usize> + '_ {
    crate::folk::PEOPLE.iter().enumerate().filter(|(_, p)| t.folk.get(p.id).is_some_and(|b| b.post.as_deref() == Some(HERE))).map(|(i, _)| i)
}

pub fn living_here(t: &Ties) -> usize {
    friends(t).count() + t.camp.others.len()
}

/// Whether there's enough of a base to ask anybody to.
pub fn ready(t: &Ties) -> bool {
    t.base.is_some_and(|b| b.1 >= 8)
}

#[derive(Clone, Copy, Debug)]
enum Job {
    Put(Plan, Make),
    /// Rebuild it in the next make.
    Better(Entity, Make),
    Mend(Entity),
}

impl Job {
    /// Seconds of one person's time.
    fn takes(&self) -> f32 {
        match self {
            Job::Put(p, _) => match p.piece {
                Piece::Foundation => 6.0,
                Piece::FarmPlot | Piece::Gate => 8.0,
                Piece::Fence => 4.5,
                _ => 3.5,
            },
            Job::Better(..) => 9.0,
            Job::Mend(_) => 4.0,
        }
    }
}

/// The middle of a cell.
fn mid(i: i32, j: i32) -> Vec2 {
    Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * CELL
}

/// Where the fence goes: round what you've built, with room to spare.
fn lay_out(cells: &[(i32, i32)]) -> Option<[i32; 4]> {
    let (lo, hi) = cells.iter().fold(((i32::MAX, i32::MAX), (i32::MIN, i32::MIN)), |(lo, hi), c| ((lo.0.min(c.0), lo.1.min(c.1)), (hi.0.max(c.0 + 1), hi.1.max(c.1 + 1))));
    if cells.is_empty() {
        return None;
    }
    let side = |lo: i32, hi: i32| {
        let more = ((LEAST - (hi - lo)).max(ROOM * 2) + 1) / 2;
        (lo - more, hi + more)
    };
    let ((x0, x1), (z0, z1)) = (side(lo.0, hi.0), side(lo.1, hi.1));
    Some([x0, z0, x1, z1])
}

/// The edges a fence round `ring` stands on, starting in the middle of each side and working out,
/// so that there's something to see from the first day.
fn around([x0, z0, x1, z1]: [i32; 4]) -> Vec<(i32, i32, u8)> {
    let mut all: Vec<(i32, (i32, i32, u8))> = Vec::new();
    let from_middle = |k: i32, a: i32, b: i32| (2 * k + 1 - a - b).abs();
    for i in x0..x1 {
        let n = from_middle(i, x0, x1);
        all.extend([(n, (i, z0, 0)), (n, (i, z1, 0))]);
    }
    for j in z0..z1 {
        let n = from_middle(j, z0, z1);
        all.extend([(n, (x0, j, 1)), (n, (x1, j, 1))]);
    }
    all.sort_by_key(|e| e.0);
    all.into_iter().map(|e| e.1).collect()
}

/// The middle of an edge, on the flat.
fn at_edge(i: i32, j: i32, d: u8) -> Vec2 {
    edge_pose(i, j, d).0.xz()
}

/// Which edges have gates: wherever a road crosses, or else the middle of the side nearest one.
fn gates(ring: [i32; 4], road: impl Fn(Vec2) -> f32) -> Vec<(i32, i32, u8)> {
    let all = around(ring);
    let mut out: Vec<_> = all.iter().copied().filter(|e| road(at_edge(e.0, e.1, e.2)) < 2.2).collect();
    if out.is_empty() {
        // The first four are the middles of the sides (or beside them).
        out.extend(all.iter().take(4).copied().min_by(|a, b| road(at_edge(a.0, a.1, a.2)).total_cmp(&road(at_edge(b.0, b.1, b.2)))));
    }
    out
}

/// Nothing standing within `r` of `p`: no tree, rock, wall or water.
fn clear(p: Vec2, r: f32, terrain: &Terrain, colliders: &Colliders) -> bool {
    let h = terrain.height(p.x, p.y);
    h > terrain.water_at(p.x, p.y) + 0.3
        && REGION.road_dist(p) > r + 1.5
        && !colliders.near(p, r + 3.0).iter().any(|c| {
            let far = match c.shape {
                Shape::Cyl { r, .. } => r,
                Shape::Box { half, .. } => half.xz().length(),
            };
            c.solid && c.pos.xz().distance(p) < r + far
        })
}

/// The most level open ground there is within 160 m of `p`.
pub fn level(p: Vec2, terrain: &Terrain, colliders: &Colliders) -> Vec2 {
    let at = (-20..=20).flat_map(|i| (-20..=20).map(move |j| p + Vec2::new(i as f32, j as f32) * 8.0));
    let score = |q: Vec2| fall(q, 16.0, terrain) + fall(q, 8.0, terrain) + if clear(q, 14.0, terrain, colliders) { 0.0 } else { 8.0 };
    at.map(|q| (score(q), q)).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(p, |b| b.1)
}

/// How much the ground falls across a square of `r` either way.
fn fall(p: Vec2, r: f32, terrain: &Terrain) -> f32 {
    let h = [(-r, -r), (r, -r), (-r, r), (r, r), (0.0, 0.0)].map(|(x, z)| terrain.height(p.x + x, p.y + z));
    h.iter().copied().fold(f32::MIN, f32::max) - h.iter().copied().fold(f32::MAX, f32::min)
}

/// Every piece of a house two cells by two, in the order it goes up. `door` is which way it faces:
/// 0 to -z, 1 to +x, 2 to +z, 3 to -x.
pub fn house((i0, j0, door): (i32, i32, u8), terrain: &Terrain) -> Vec<Plan> {
    let corners = || (0..=2).flat_map(|i| (0..=2).map(move |j| terrain.height((i0 + i) as f32 * CELL, (j0 + j) as f32 * CELL)));
    let (top, low) = (corners().fold(f32::MIN, f32::max) + 0.25, corners().fold(f32::MAX, f32::min));
    let mut out = Vec::new();
    let cells = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| (i0 + i, j0 + j));
    let up = |i, j, y: f32| Vec3::new(mid(i, j).x, y, mid(i, j).y);
    for (i, j) in cells {
        out.push(Plan { piece: Piece::Foundation, pos: up(i, j, top), yaw: 0.0, depth: top - low + 0.6, slot: Slot::Cell(i, j) });
    }
    // Two edges to a side; the door's in the first of its side.
    let sides = [[(0, 0, 0u8), (1, 0, 0)], [(2, 0, 1), (2, 1, 1)], [(1, 2, 0), (0, 2, 0)], [(0, 1, 1), (0, 0, 1)]];
    let out_yaw = [PI, 0.0, 0.0, PI];
    for (s, side) in sides.into_iter().enumerate() {
        for (k, (i, j, d)) in side.into_iter().enumerate() {
            let (i, j) = (i0 + i, j0 + j);
            let (p, yaw) = edge_pose(i, j, d);
            let (pos, yaw) = (p.with_y(top), yaw + out_yaw[s]);
            let piece = match (s as u8 == door, k) {
                (true, 0) => Piece::Doorway,
                (_, 1) => Piece::Window,
                _ => Piece::Wall,
            };
            out.push(Plan { piece, pos, yaw, depth: 0.0, slot: Slot::Edge(i, j, d) });
            if piece == Piece::Doorway {
                out.push(Plan { piece: Piece::Door, pos, yaw, depth: 0.0, slot: Slot::Door(i, j, d) });
            }
        }
    }
    for (i, j) in cells {
        out.push(Plan { piece: Piece::Floor, pos: up(i, j, top + WALL_H), yaw: 0.0, depth: 0.2, slot: Slot::Roof(i, j) });
    }
    // The ridge runs in from over the door.
    for (n, (i, j)) in cells.into_iter().enumerate() {
        let yaw = if door % 2 == 0 { [-FRAC_PI_2, FRAC_PI_2][n % 2] } else { [PI, 0.0][n / 2] };
        out.push(Plan { piece: Piece::Pitch, pos: up(i, j, top + ROOF_TOP), yaw, depth: 0.0, slot: Slot::Pitch(i, j) });
    }
    // Two beds against the wall across from the door, a box between them and a light by the door.
    let c = Vec3::new((i0 + 1) as f32 * CELL, top, (j0 + 1) as f32 * CELL);
    let turn = Quat::from_rotation_y([0.0, -FRAC_PI_2, PI, FRAC_PI_2][door as usize]);
    for (piece, x, z, yaw) in [(Piece::Bed, -2.2, 1.7, PI), (Piece::Bed, 2.2, 1.7, PI), (Piece::Storage, 0.0, 2.4, PI), (Piece::Lantern, 2.4, -2.3, 0.0)] {
        out.push(Plan { piece, pos: c + turn * Vec3::new(x, 0.0, z), yaw: yaw + [0.0, -FRAC_PI_2, PI, FRAC_PI_2][door as usize], depth: 0.0, slot: Slot::Free });
    }
    out
}

/// What's standing, or being seen to, for deciding what isn't.
struct Standing<'a> {
    all: Vec<(Entity, &'a Structure)>,
    slots: &'a HashMap<Slot, Entity>,
    busy: &'a [Job],
}

impl Standing<'_> {
    fn has(&self, p: &Plan) -> bool {
        match p.slot {
            Slot::Free => self.all.iter().any(|(_, s)| s.piece == p.piece && s.plan.pos.distance(p.pos) < 0.8) || self.going_up().any(|b| b.piece == p.piece && b.pos.distance(p.pos) < 0.8),
            _ => self.slots.contains_key(&p.slot) || self.going_up().any(|b| b.slot == p.slot),
        }
    }

    fn going_up(&self) -> impl Iterator<Item = &Plan> {
        self.busy.iter().filter_map(|j| if let Job::Put(p, _) = j { Some(p) } else { None })
    }

    /// Whether somebody's at one that's there already.
    fn seen_to(&self, e: Entity) -> bool {
        self.busy.iter().any(|j| matches!(j, Job::Better(b, _) | Job::Mend(b) if *b == e))
    }
}

/// Finds places for the houses and the plots there ought to be by now.
fn choose_ground(camp: &mut Camp, people: usize, terrain: &Terrain, colliders: &Colliders, middle: Vec2) {
    let Some([x0, z0, x1, z1]) = camp.ring else { return };
    // Room is kept round each: a house takes four cells by four.
    let taken = |camp: &Camp, p: Vec2, r: f32| {
        camp.houses.iter().any(|h| (Vec2::new(h.0 as f32 + 1.0, h.1 as f32 + 1.0) * CELL - p).abs().max_element() < r + 4.2) || camp.plots.iter().any(|q| (*q - p).abs().max_element() < r + 1.9)
    };
    if camp.houses.len() < people.div_ceil(2).min(6) {
        let mut best: Option<(f32, (i32, i32))> = None;
        for i in x0 + 1..x1 - 2 {
            for j in z0 + 1..z1 - 2 {
                let p = Vec2::new(i as f32 + 1.0, j as f32 + 1.0) * CELL;
                let drop = fall(p, 3.0, terrain);
                if drop < 3.0 && !taken(camp, p, 3.4) && clear(p, 5.0, terrain, colliders) {
                    // Towards the edges, on the level, leaving the middle to you.
                    let score = drop * 4.0 - p.distance(middle) * 0.12;
                    if best.is_none_or(|b| score < b.0) {
                        best = Some((score, (i, j)));
                    }
                }
            }
        }
        if let Some((_, (i, j))) = best {
            let to = middle - Vec2::new(i as f32 + 1.0, j as f32 + 1.0) * CELL;
            let door = if to.x.abs() > to.y.abs() { if to.x > 0.0 { 1 } else { 3 } } else if to.y > 0.0 { 2 } else { 0 };
            camp.houses.push((i, j, door));
        }
    }
    if camp.plots.len() < people.min(8) {
        let mut best: Option<(f32, Vec2)> = None;
        let mut z = z0 as f32 * CELL + 2.4;
        while z < z1 as f32 * CELL - 2.0 {
            let mut x = x0 as f32 * CELL + 2.6;
            while x < x1 as f32 * CELL - 2.2 {
                let p = Vec2::new(x, z);
                if fall(p, 1.2, terrain) < 1.0 && !taken(camp, p, 2.0) && clear(p, 1.6, terrain, colliders) {
                    // Together, in rows.
                    let near = camp.plots.iter().map(|q| q.distance(p)).fold(f32::MAX, f32::min);
                    let score = fall(p, 1.2, terrain) * 6.0 + if camp.plots.is_empty() { -p.distance(middle) * 0.3 + camp.houses.iter().map(|h| 12.0 / (mid(h.0, h.1).distance(p) + 1.0)).sum::<f32>() } else { near };
                    if best.is_none_or(|b| score < b.0) {
                        best = Some((score, p));
                    }
                }
                x += 3.4;
            }
            z += 2.4;
        }
        camp.plots.extend(best.map(|b| b.1));
    }
}

/// What wants doing next.
fn next(camp: &Camp, there: &Standing, terrain: &Terrain, colliders: &Colliders, road: impl Fn(Vec2) -> f32 + Copy) -> Option<Job> {
    // What's been knocked about comes first.
    if let Some((e, _)) = there.all.iter().filter(|(e, s)| s.hp < s.piece.hp(s.make) * 0.97 && !there.seen_to(*e)).min_by(|a, b| (a.1.hp / a.1.piece.hp(a.1.make)).total_cmp(&(b.1.hp / b.1.piece.hp(b.1.make)))) {
        return Some(Job::Mend(*e));
    }
    let ring = camp.ring?;
    let ways = gates(ring, road);
    let c = Vec2::new((ring[0] + ring[2]) as f32, (ring[1] + ring[3]) as f32) * 0.5 * CELL;
    let fence = |e: (i32, i32, u8)| {
        let (p, yaw) = edge_pose(e.0, e.1, e.2);
        let (y, slope) = fence_foot(terrain, e.0, e.1, e.2);
        // Its good side outwards.
        let out = (p.xz() - c).dot((Quat::from_rotation_y(yaw) * Vec3::Z).xz());
        let piece = if ways.contains(&e) { Piece::Gate } else { Piece::Fence };
        let wet = y < terrain.water_at(p.x, p.z) + 0.1;
        let turn = Quat::from_rotation_y(-yaw);
        // Up to a tree is fine; through a house isn't.
        let shut = colliders.near(p.xz(), CELL).iter().any(|k: &Collider| {
            let d = turn * (k.pos - p.with_y(k.pos.y));
            let reach = if let Shape::Box { half, .. } = k.shape { half.xz().max_element().min(2.0) } else { return false };
            k.solid && !matches!(k.kind, ColKind::Tree | ColKind::Rock | ColKind::Ore) && d.z.abs() < 0.2 + reach && d.x.abs() < CELL * 0.4
        });
        (!wet && slope < 2.2 && !there.slots.contains_key(&Slot::Edge(e.0, e.1, e.2)))
            .then_some(Plan { piece, pos: p.with_y(y), yaw: yaw + if out < 0.0 { PI } else { 0.0 }, depth: 0.0, slot: Slot::Fence(e.0, e.1, e.2) })
            .filter(|plan| there.has(plan) || !shut)
    };
    let edges = around(ring);
    let half = edges.len() / 2;
    let put = |p: Plan| (!there.has(&p)).then_some(Job::Put(p, Make::Wood));
    let ground = |p: Vec2| Vec3::new(p.x, terrain.height(p.x, p.y), p.y);
    // The gates and what's either side of them, then a plot, then the first house, then the rest.
    let first = ways.iter().copied().chain(edges.iter().copied().take(half)).filter_map(fence).find_map(put);
    let plots = || camp.plots.iter().map(|p| Plan { piece: Piece::FarmPlot, pos: ground(*p), yaw: 0.0, depth: 0.0, slot: Slot::Free });
    let lights = ways.iter().take(2).flat_map(|e| {
        let (p, yaw) = edge_pose(e.0, e.1, e.2);
        let inward = (c - p.xz()).normalize_or(Vec2::Y);
        let along = (Quat::from_rotation_y(yaw) * Vec3::X).xz();
        [-1.0f32, 1.0].map(|s| p.xz() + inward * 1.3 + along * s * 2.1)
    });
    first
        .or_else(|| plots().take(1).find_map(put))
        .or_else(|| camp.houses.iter().take(1).flat_map(|h| house(*h, terrain)).find_map(put))
        .or_else(|| edges.iter().copied().skip(half).filter_map(fence).find_map(put))
        .or_else(|| lights.map(|p| Plan { piece: Piece::Lantern, pos: ground(p), yaw: 0.0, depth: 0.0, slot: Slot::Free }).find_map(put))
        .or_else(|| plots().find_map(put))
        .or_else(|| camp.houses.iter().flat_map(|h| house(*h, terrain)).find_map(put))
        // Then better: your own walls to stone, the fence, and steel for the gates and doors.
        .or_else(|| {
            let rank = |s: &Structure| match (s.piece, s.make) {
                (Piece::Gate | Piece::Door, Make::Wood | Make::Bound) => Some(0),
                (Piece::Wall | Piece::Doorway | Piece::Window | Piece::Loophole, Make::Wood | Make::Bound) => Some(1),
                (Piece::Fence, Make::Wood) => Some(2),
                (Piece::Wall | Piece::Doorway | Piece::Window | Piece::Loophole, Make::Stone) => Some(3),
                _ => None,
            };
            there.all.iter().filter(|(e, _)| !there.seen_to(*e)).filter_map(|(e, s)| Some((rank(s)?, *e, s.piece.upgrade(s.make)?.0))).min_by_key(|r| (r.0, r.1)).map(|(_, e, m)| Job::Better(e, m))
        })
}

/// Says where your base is, for who else wants to know.
fn whereabouts(info: Res<crate::building::BaseInfo>, mut ties: ResMut<Ties>) {
    let now = info.center.map(|c| (c, info.pieces));
    if ties.base != now {
        ties.base = now;
    }
}

/// Somebody at something: what, where they stand to do it and which way they face.
struct Shift {
    who: Entity,
    job: Job,
    /// The middle of what they're putting up.
    at: Vec3,
    stand: Vec2,
    /// Seconds of work still in it.
    left: f32,
    /// How long they've been getting there, and how long is long enough.
    walked: f32,
    patience: f32,
    taps: u32,
}

/// What has to be up before a piece can go on it.
fn storey(p: Piece) -> u8 {
    match p {
        Piece::Foundation => 0,
        Piece::Wall | Piece::Doorway | Piece::Window | Piece::Loophole => 1,
        Piece::Floor | Piece::Door => 2,
        _ => 3,
    }
}

/// Somewhere to stand by a piece, on the ground and not in anything, nearest to `from`.
fn beside(at: Vec3, reach: f32, from: Vec2, terrain: &Terrain, colliders: &Colliders) -> Vec2 {
    let room = |p: Vec2| {
        !colliders.near(p, 3.0).iter().any(|c| {
            let d = Quat::from_rotation_y(if let Shape::Box { yaw, .. } = c.shape { -yaw } else { 0.0 }) * (c.pos - Vec3::new(p.x, c.pos.y, p.y));
            c.solid
                && match c.shape {
                    Shape::Cyl { r, .. } => d.xz().length() < r + 0.35,
                    Shape::Box { half, .. } => d.x.abs() < half.x + 0.35 && d.z.abs() < half.z + 0.35,
                }
        })
    };
    let round = (0..12).map(|i| at.xz() + Vec2::from_angle(i as f32 * PI / 6.0) * reach);
    let ok = |p: &Vec2| room(*p) && (terrain.height(p.x, p.y) - terrain.height(at.x, at.z)).abs() < 1.6 && terrain.height(p.x, p.y) > terrain.water_at(p.x, p.y);
    round.filter(ok).min_by(|a, b| a.distance(from).total_cmp(&b.distance(from))).unwrap_or(at.xz() + (from - at.xz()).normalize_or(Vec2::Y) * reach)
}

/// The work itself. Everybody takes a job of their own, goes over to it and gets on with it, so
/// twice the people is twice as quick. Whatever gets done while you're away, or by those who aren't
/// about, is saved up and goes up as you get back.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn work(
    mut commands: Commands,
    (time, clock, mode): (Res<Time>, Res<DayClock>, Res<UiMode>),
    (a, world, terrain): (Res<BuildAssets>, Res<WorldAssets>, Res<Terrain>),
    (mut colliders, mut grid, mut ties): (ResMut<Colliders>, ResMut<BaseGrid>, ResMut<Ties>),
    mut structures: Query<(Entity, &mut Structure)>,
    me: Query<&Transform, With<Player>>,
    mut hands: Query<(Entity, &mut Scav, &Transform, Has<Settler>)>,
    (mut sfx, mut notify): (MessageWriter<Sfx>, MessageWriter<Notify>),
    mut wait: Local<f32>,
    mut told: Local<bool>,
    mut shifts: Local<Vec<Shift>>,
) {
    // (Not those who are out scavenging.)
    let people = living_here(&ties) - friends(&ties).filter(|i| ties.folk[crate::folk::PEOPLE[*i].id].out.is_some()).count();
    if people == 0 || matches!(*mode, UiMode::Menu | UiMode::Dead) || crate::trailer::active() {
        shifts.clear();
        return;
    }
    let dt = time.delta_secs();
    let (Some((base, _)), Ok(me)) = (ties.base, me.single()) else { return };
    let near = me.translation.distance(base) <= CLOSE;
    // Anybody with something worse on their hands drops it, and somebody else can have it.
    let fit = |s: &Scav| !s.dead && !matches!(s.mode, crate::ai::Mode::Engage | crate::ai::Mode::Search) && s.awareness < 0.5 && s.afar.is_none();
    let theirs = |s: &Scav, lives: bool| lives || (s.follows && s.side == Side::Yours && me.translation.distance(base) < 45.0);
    shifts.retain(|w| near && hands.get(w.who).is_ok_and(|(_, s, _, lives)| fit(s) && theirs(s, lives)));
    // (A night's sleep is a night's sleep for them too, but they start early.)
    let out = shifts.iter().filter(|w| hands.get(w.who).is_ok_and(|h| h.3)).count() as f32;
    ties.camp.work = (ties.camp.work + dt * (clock.speed.clamp(1.0, 40.0) * people as f32 - out).max(0.0)).min(SAVED);
    if !near {
        return;
    }

    // ---- Those who are at it ----
    let mut done: Vec<Job> = Vec::new();
    let mut i = 0;
    while i < shifts.len() {
        let low = |w: &Shift| if let Job::Put(p, _) = w.job { storey(p.piece) } else { 9 };
        // Nothing goes up on a floor that isn't there yet.
        let early = shifts.iter().enumerate().any(|(j, o)| j != i && low(o) < low(&shifts[i]) && o.at.xz().distance(shifts[i].at.xz()) < CELL * 3.0);
        let w = &mut shifts[i];
        let Ok((_, mut s, t, _)) = hands.get_mut(w.who) else { continue };
        let off = t.translation.xz().distance(w.stand);
        let post = Post { at: w.stand, yaw: (t.translation.x - w.at.x).atan2(t.translation.z - w.at.z), act: Act::Build };
        let there = s.posted && off < 0.8 || w.walked > w.patience;
        if !there {
            w.walked += dt;
            if s.post.is_none_or(|p| p.act != Act::Build || p.at != w.stand) {
                let goal = Vec3::new(w.stand.x, t.translation.y, w.stand.y);
                (s.home, s.goal, s.mode, s.post, s.posted, s.stuck) = (goal, goal, crate::ai::Mode::Patrol, Some(post), false, 0.0);
            }
        } else {
            w.left -= dt * clock.speed.clamp(1.0, 40.0);
            if s.posted {
                (s.post, s.idle_t) = (Some(post), 1.0);
            }
        }
        if s.taps != w.taps {
            w.taps = s.taps;
            sfx.write(Sfx { kind: SfxKind::Tap, at: Some(s.hand) });
        }
        // Nobody gets walled in by a fence going up where they're standing.
        let in_the_way = matches!(w.job, Job::Put(..)) && me.translation.xz().distance(w.at.xz()) < 2.0 && !ties.camp.rush;
        if w.left <= 0.0 && !early && !in_the_way {
            s.idle_t = 0.3;
            done.push(shifts.swap_remove(i).job);
        } else {
            i += 1;
        }
    }

    // ---- Those who aren't, and what's been saved up ----
    *wait -= dt;
    if *wait <= 0.0 || ties.camp.rush {
        *wait = 0.35;
        if ties.camp.ring.is_none() {
            let cells: Vec<_> = structures.iter().filter(|(_, s)| s.player_built).filter_map(|(_, s)| if let Slot::Cell(i, j) = s.slot { Some((i, j)) } else { None }).collect();
            ties.camp.ring = lay_out(&cells).or_else(|| lay_out(&[((base.x / CELL).floor() as i32, (base.z / CELL).floor() as i32)]));
        }
        choose_ground(&mut ties.camp, people, &terrain, &colliders, base.xz());
        let mut idle: Vec<(Entity, Vec3, u32)> = hands.iter().filter(|(e, s, _, lives)| fit(s) && theirs(s, *lives) && !shifts.iter().any(|w| w.who == *e)).map(|(e, s, t, _)| (e, t.translation, s.taps)).collect();
        // (A couple at a time: there's thinking in it.)
        for _ in 0..3 {
            if idle.is_empty() && ties.camp.work < 3.0 {
                break;
            }
            let busy: Vec<Job> = shifts.iter().map(|w| w.job).chain(done.iter().copied()).collect();
            let there = Standing { all: structures.iter().filter(|(_, s)| s.player_built).collect(), slots: &grid.slots, busy: &busy };
            let Some(job) = next(&ties.camp, &there, &terrain, &colliders, |p| REGION.road_dist(p)) else {
                if shifts.is_empty() && done.is_empty() {
                    if !std::mem::replace(&mut *told, true) {
                        notify.write(Notify("There's nothing left to do on your base. They've put the kettle on.".into()));
                    }
                    ties.camp.work = 0.0;
                }
                break;
            };
            *told = false;
            // What's been saved up goes first, a piece at a time.
            if ties.camp.work >= job.takes() && !matches!(job, Job::Put(p, _) if me.translation.xz().distance(p.pos.xz()) < 2.0 && !ties.camp.rush) {
                ties.camp.work -= job.takes();
                if ties.camp.rush {
                    info!("{} pieces up", there.all.len());
                }
                done.push(job);
                break;
            }
            let at = match job {
                Job::Put(p, _) => p.pos,
                Job::Better(e, _) | Job::Mend(e) => structures.get(e).map_or(base, |s| s.1.plan.pos),
            };
            // Whoever's nearest.
            let Some(n) = (0..idle.len()).min_by(|a, b| idle[*a].1.distance(at).total_cmp(&idle[*b].1.distance(at))) else { break };
            let (who, from, taps) = idle.swap_remove(n);
            let reach = match job {
                Job::Put(p, _) if matches!(p.piece, Piece::Foundation | Piece::Floor | Piece::Pitch) => CELL * 0.5 + 0.55,
                Job::Put(p, _) if p.piece == Piece::FarmPlot => 1.9,
                _ => 0.95,
            };
            let stand = beside(at, reach, from.xz(), &terrain, &colliders);
            shifts.push(Shift { who, job, at, stand, left: job.takes(), walked: 0.0, patience: 3.0 + from.xz().distance(stand) / 2.2, taps });
        }
    }

    for job in done {
        let at = match job {
            Job::Put(plan, make) => {
                let e = spawn_made(&mut commands, &a, &world, &mut colliders, &mut grid, plan, make, true, None);
                commands.entity(e).insert(crate::building::JustPut::new(0.16));
                plan.pos
            }
            Job::Mend(e) => {
                let Ok((_, mut s)) = structures.get_mut(e) else { continue };
                s.hp = s.piece.hp(s.make);
                s.plan.pos
            }
            Job::Better(e, make) => {
                let Ok((_, s)) = structures.get(e) else { continue };
                let plan = s.plan;
                destroy(&mut commands, &mut colliders, &mut grid, e, s);
                spawn_made(&mut commands, &a, &world, &mut colliders, &mut grid, plan, make, true, None);
                plan.pos
            }
        };
        sfx.write(Sfx { kind: SfxKind::Build, at: Some(at) });
    }
}

/// One set of hands to a hammer: whoever of you is nearest the base has them.
fn yours_to_build(ties: Res<Ties>, friends: Res<crate::coop::Friends>, me: Query<&Transform, With<Player>>) -> bool {
    let (Some((base, _)), Ok(me)) = (ties.base, me.single()) else { return true };
    friends.falls_to_you(base, me.translation)
}

/// Once a day: food out of the plots into a box, seed back in, and perhaps somebody new.
#[allow(clippy::too_many_arguments)]
fn morning(clock: Res<DayClock>, mode: Res<UiMode>, mut ties: ResMut<Ties>, mut structures: Query<(&mut Structure, Option<&mut LootBox>)>, mut rng: ResMut<WorldRng>, mut notify: MessageWriter<Notify>) {
    let people = living_here(&ties);
    if people == 0 || *mode != UiMode::Play || ties.camp.day >= clock.day {
        return;
    }
    if ties.camp.day == 0 {
        ties.camp.day = clock.day;
        return;
    }
    ties.camp.day = clock.day;
    let mut food: Vec<Item> = Vec::new();
    let mut beds = 0;
    for (mut s, _) in &mut structures {
        if !s.player_built {
            continue;
        }
        beds += matches!(s.piece, Piece::Bed | Piece::SleepingBag) as usize;
        if s.piece == Piece::FarmPlot {
            if s.fill >= 1.0 {
                food.extend(if s.on { vec![Item::new(ItemId::Potatoes, 6)] } else { vec![Item::new(ItemId::Cabbage, 2), Item::new(ItemId::Beetroot, 3)] });
            }
            if s.fill <= 0.0 || s.fill >= 1.0 {
                (s.fill, s.on) = (0.001, rng.0.random());
            }
        }
    }
    // And whatever the ones who are good at finding things have found.
    for i in friends(&ties) {
        if let crate::folk::Knack::Brings(id, n) = crate::folk::PEOPLE[i].knack {
            food.push(Item::new(id, n as u16));
        }
    }
    let mut put = 0;
    for (_, b) in structures.iter_mut().filter(|(s, _)| s.player_built && s.piece == Piece::Storage) {
        let Some(mut b) = b else { continue };
        food.retain_mut(|i| match b.grid.insert(i.clone()) {
            None => {
                put += 1;
                false
            }
            Some(rest) => {
                *i = rest;
                true
            }
        });
    }
    if put > 0 {
        notify.write(Notify("The others have put what they've grown and found in your storage boxes".into()));
    }
    let camp = &mut ties.camp;
    if people < MOST && beds > people && !camp.plots.is_empty() && rng.0.random_bool(0.6) {
        let free: Vec<u8> = (0..NAMES.len() as u8).filter(|n| !camp.others.contains(n)).collect();
        if !free.is_empty() {
            let n = free[rng.0.random_range(0..free.len())];
            camp.others.push(n);
            ties.rev += 1;
            notify.write(Notify(format!("{} heard there was a bed here, and has moved in. That's {} of you now.", NAMES[n as usize].0, people + 2)));
        }
    }
}

/// Somebody who lives at your base, whether you asked them or they turned up.
#[derive(Component)]
pub struct Settler;

/// One of those who turned up, by their place in `NAMES`.
#[derive(Component)]
struct Other(u8);

/// Puts the ones who came of their own accord out where they ought to be. (folk.rs sees to your
/// friends.)
#[allow(clippy::too_many_arguments)]
fn about(
    mut commands: Commands,
    time: Res<Time>,
    mode: Res<UiMode>,
    (assets, terrain, colliders, server): (Res<ScavAssets>, Res<Terrain>, Res<Colliders>, Res<AssetServer>),
    mut ties: ResMut<Ties>,
    me: Query<&Transform, (With<Player>, Without<Scav>)>,
    out: Query<(Entity, &Other, &Scav, &Transform)>,
    friends: Query<(Entity, &crate::folk::Folk, Has<Settler>)>,
    mut rng: ResMut<WorldRng>,
    mut notify: MessageWriter<Notify>,
    mut wait: Local<f32>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 || crate::trailer::active() || *mode == UiMode::Menu {
        return;
    }
    *wait = 0.6;
    for (e, f, settled) in &friends {
        let here = ties.folk.get(crate::folk::PEOPLE[f.0].id).is_some_and(|b| b.post.as_deref() == Some(HERE));
        if here != settled {
            if here {
                commands.entity(e).insert(Settler);
            } else {
                commands.entity(e).remove::<Settler>();
            }
        }
    }
    let (Some((base, _)), Ok(me)) = (ties.base, me.single()) else { return };
    let off = me.translation.distance(base);
    for (e, o, s, t) in &out {
        if s.dead {
            if ties.camp.others.contains(&o.0) {
                ties.camp.others.retain(|n| *n != o.0);
                ties.rev += 1;
                notify.write(Notify(format!("{} is dead. They came here because it was safe.", NAMES[o.0 as usize].0)));
            }
        } else if off > 210.0 || !ties.camp.others.contains(&o.0) || t.translation.distance(base) > 160.0 {
            commands.entity(e).despawn();
        }
    }
    if off > 140.0 {
        return;
    }
    let Some(n) = ties.camp.others.iter().copied().find(|n| !out.iter().any(|o| o.1.0 == *n)) else { return };
    let Some(at) = crate::homes::room(base.xz(), 14.0, Vec2::splat(1e6), &terrain, &colliders, &mut rng.0) else { return };
    let (name, face) = NAMES[n as usize];
    let gun = [ItemId::Mr133, ItemId::Rifle, ItemId::Pistol, ItemId::Aks74u][n as usize % 4];
    let e = spawn_for(&mut commands, &assets, &terrain, at, at, false, Role::Scav, Side::Yours, Some(server.load(GltfAssetLabel::Scene(0).from_asset(format!("characters/{face}.glb")))), Some(gun), &mut rng.0);
    commands.entity(e).insert((Other(n), Settler, Name::new(name)));
}

/// They've a place to look after, so they don't go off after trouble (ai.rs).
fn rooted(ties: Res<Ties>, mut all: Query<(&mut Scav, Has<Settler>)>) {
    let base = ties.base.map(|b| b.0);
    for (mut s, lives) in &mut all {
        let keeps = base.filter(|_| lives);
        if s.keeps != keeps {
            s.keeps = keeps;
        }
    }
}

pub struct SettlePlugin;

impl Plugin for SettlePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (whereabouts, work.run_if(yours_to_build), morning.run_if(crate::coop::yours), about, rooted).chain().run_if(resource_exists::<ScavAssets>).run_if(crate::raid::offline));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fence_goes_all_the_way_round_with_room_inside() {
        let ring = lay_out(&[(0, 0), (1, 0), (1, 1)]).unwrap();
        assert!(ring[2] - ring[0] >= LEAST && ring[3] - ring[1] >= LEAST);
        assert!(ring[0] <= -ROOM && ring[2] >= 2 + ROOM);
        let all = around(ring);
        assert_eq!(all.len() as i32, 2 * (ring[2] - ring[0] + ring[3] - ring[1]));
        // Each post has two lengths of fence meeting at it: no gaps and no loose ends.
        let mut ends: HashMap<(i32, i32), u32> = HashMap::new();
        for (i, j, d) in all {
            *ends.entry((i, j)).or_default() += 1;
            *ends.entry(if d == 0 { (i + 1, j) } else { (i, j + 1) }).or_default() += 1;
        }
        assert!(ends.values().all(|n| *n == 2));
        assert_eq!(gates(ring, |_| 80.0).len(), 1);
        // A road straight through gets a gate at both ends.
        assert!(gates(ring, |p| (p.x - 1.5).abs()).len() >= 2);
    }

    /// Left to it on open ground, they fence it, plant it, house everybody and then stop.
    #[test]
    fn they_build_a_village_and_know_when_they_are_done() {
        let terrain = Terrain::flat();
        let mut colliders = Colliders::default();
        let mut camp = Camp { ring: lay_out(&[(0, 0), (1, 0), (0, 1), (1, 1)]), ..default() };
        let mut slots: HashMap<Slot, Entity> = HashMap::new();
        let mut built: Vec<Structure> = Vec::new();
        for _ in 0..12 {
            choose_ground(&mut camp, 4, &terrain, &colliders, Vec2::splat(3.0));
        }
        assert_eq!((camp.houses.len(), camp.plots.len()), (2, 4));
        let mut jobs = 0;
        loop {
            let there = Standing { all: built.iter().enumerate().map(|(i, s)| (Entity::from_raw_u32(i as u32 + 1).unwrap(), s)).collect(), slots: &slots, busy: &[] };
            let Some(job) = next(&camp, &there, &terrain, &colliders, |_| 80.0) else { break };
            jobs += 1;
            assert!(jobs < 900, "they never finish: {job:?}");
            match job {
                Job::Put(plan, make) => {
                    let e = Entity::from_raw_u32(built.len() as u32 + 1).unwrap();
                    if plan.slot != Slot::Free {
                        assert!(slots.insert(plan.slot, e).is_none(), "two things in {:?}", plan.slot);
                    }
                    for (c, half) in crate::carpentry::boxes(plan.piece, plan.depth) {
                        colliders.add(Collider { entity: e, pos: plan.pos + Quat::from_rotation_y(plan.yaw) * c, shape: Shape::Box { half, yaw: plan.yaw }, kind: ColKind::Structure, solid: true });
                    }
                    built.push(Structure { piece: plan.piece, make, hp: plan.piece.hp(make), fill: 0.0, on: false, slot: plan.slot, player_built: true, plan });
                }
                Job::Better(e, make) => {
                    let s = &mut built[e.index_u32() as usize - 1];
                    (s.make, s.hp) = (make, s.piece.hp(make));
                }
                Job::Mend(e) => {
                    let s = &mut built[e.index_u32() as usize - 1];
                    s.hp = s.piece.hp(s.make);
                }
            }
        }
        let count = |p: Piece| built.iter().filter(|s| s.piece == p).count();
        assert_eq!((count(Piece::Bed), count(Piece::FarmPlot), count(Piece::Gate)), (4, 4, 1));
        assert_eq!(count(Piece::Fence) + 1, around(camp.ring.unwrap()).len());
        assert!(built.iter().filter(|s| s.piece == Piece::Gate).all(|s| s.make == Make::Steel));
        assert!(built.iter().filter(|s| s.piece == Piece::Fence).all(|s| s.make >= Make::Stone));
    }
}
