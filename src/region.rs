//! The lie of the land: everything in Hollow Pines beyond the middle 400 metres, worked out from
//! `assets/map/hollow_pines.ron`. Towns become streets, junctions and plots, villages a lane of
//! cottages, farms and the rest their buildings, and every one of them a way to the nearest road.
//!
//! It's only a plan: where things stand, which way they face and what they are, always the same
//! for the same file. terrain.rs shapes the ground to it, land.rs and town.rs put it up round you as
//! you walk, and carto.rs draws it on the map.

use crate::{street::Kind, terrain::HALF, village};
use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng};
use serde::Deserialize;
use std::{f32::consts::PI, sync::LazyLock};

const DATA: &str = include_str!("../assets/map/hollow_pines.ron");

/// Hollow Pines.
pub static REGION: LazyLock<Region> = LazyLock::new(|| Region::lay(ron::from_str(DATA).expect("assets/map/hollow_pines.ron")));

/// How far out the middle, which is laid out by hand, reaches.
pub const MIDDLE: f32 = 200.0;

// --- the file -----------------------------------------------------------------------------------

#[derive(Deserialize)]
struct File {
    lakes: Vec<LakeSpec>,
    towns: Vec<TownSpec>,
    villages: Vec<VillageSpec>,
    roads: Vec<RoadSpec>,
    spots: Vec<SpotSpec>,
}

#[derive(Deserialize)]
struct LakeSpec {
    name: String,
    at: Vec2,
    r: f32,
}

#[derive(Deserialize)]
struct TownSpec {
    name: String,
    at: Vec2,
    heading: f32,
    streets: usize,
    blocks: usize,
    floors: u8,
    seed: u64,
}

#[derive(Deserialize)]
struct VillageSpec {
    name: String,
    at: Vec2,
    heading: f32,
    length: f32,
    seed: u64,
}

#[derive(Deserialize)]
struct RoadSpec {
    name: String,
    points: Vec<Stop>,
}

#[derive(Deserialize)]
enum Stop {
    At(f32, f32),
    Gate(String, Side),
}

/// A side of a town, as its own streets run: west is where they start.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
enum Side {
    West,
    East,
    North,
    South,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpotKind {
    Farm,
    Station,
    Sawmill,
    Depot,
    Church,
    Camp,
}

#[derive(Deserialize)]
struct SpotSpec {
    kind: SpotKind,
    name: String,
    at: Vec2,
    seed: u64,
}

// --- what comes of it ---------------------------------------------------------------------------

/// A place with its own right (u) and away (v), turned `turn` radians from east towards south.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub at: Vec2,
    pub turn: f32,
}

impl Frame {
    pub fn out(self, l: Vec2) -> Vec2 {
        self.at + Vec2::from_angle(self.turn).rotate(l)
    }

    pub fn within(self, p: Vec2) -> Vec2 {
        Vec2::from_angle(-self.turn).rotate(p - self.at)
    }

    /// The yaw that turns a model's x to u and its z to v.
    pub fn yaw(self) -> f32 {
        -self.turn
    }
}

/// How far `l` is outside a box with these half sizes.
fn outside(l: Vec2, half: Vec2) -> f32 {
    (l.abs() - half).max(Vec2::ZERO).length()
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Ground made level for something to stand on.
#[derive(Clone, Copy, Debug)]
pub struct Shelf {
    pub frame: Frame,
    pub half: Vec2,
    /// Metres over which it eases back into the hillside.
    pub fade: f32,
}

impl Shelf {
    pub fn weight(&self, p: Vec2) -> f32 {
        1.0 - ease(outside(self.frame.within(p), self.half) / self.fade)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Lake {
    pub name: &'static str,
    pub at: Vec2,
    pub r: f32,
    /// What makes its shore wander: nothing for the one by the shelter, which is as it always was.
    twist: Option<f32>,
}

impl Lake {
    /// How far its shore is that way, more or less, as a share of `r`.
    pub fn reach(&self, angle: f32) -> f32 {
        self.twist.map_or(1.0, |t| {
            let wave = |n: f32, k: f32| (angle * n + t * k).sin();
            0.84 * (1.0 + 0.16 * wave(2.0, 1.0) + 0.10 * wave(3.0, 2.3) + 0.055 * wave(5.0, 3.1) + 0.03 * wave(9.0, 4.7))
        })
    }

    /// How far out `p` is: 1 is about where the shore is.
    pub fn out(&self, p: Vec2) -> f32 {
        let d = p - self.at;
        d.length() / (self.r * self.reach(d.to_angle()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    Track,
    /// Stony, through a village.
    Lane,
    Tarmac,
}

impl Way {
    pub fn half(self) -> f32 {
        match self {
            Way::Track => 1.5,
            Way::Lane => 2.1,
            Way::Tarmac => 3.2,
        }
    }
}

pub struct Road {
    pub name: &'static str,
    pub way: Way,
    pub points: Vec<Vec2>,
}

/// What stands at a site. Each is put up in its own frame: x to the right, z away from its front.
#[derive(Clone, Debug, PartialEq)]
pub enum Build {
    /// From the building kit. `garden` puts a low wall round a bit of ground in front.
    House { w: f32, floors: u8, brick: bool, kind: Kind, garden: bool },
    /// A gap in the row where something came down.
    Lot { w: f32 },
    /// A stretch of street: its road and pavements, and everything on them.
    Street { len: f32, busy: bool },
    /// Where two meet. Which ways it's open: back along x, on along x, back along z, on along z.
    Junction { open: [bool; 4] },
    /// A brick wall along the ends of the back yards.
    Wall { len: f32, h: f32 },
    Green { w: f32, d: f32 },
    CarPark { w: f32, d: f32 },
    Shed { w: f32, d: f32, h: f32 },
    Church,
    Graves { w: f32, d: f32 },
    Forecourt,
    Logs { n: u8 },
    /// What's lying about a farm, a sawmill or a depot.
    Yard { kind: SpotKind, w: f32, d: f32 },
    Tent,
    Fire,
    Crates { n: u8 },
}

/// Something to put up.
#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub build: Build,
    /// The middle of its front.
    pub at: Vec2,
    pub yaw: f32,
    pub seed: u64,
}

impl Site {
    /// Its floor, from its front: half its width, and how deep. Nothing grows or stands in it.
    pub fn floor(&self) -> Option<(f32, f32, f32)> {
        use crate::street::{DEPTH, ROAD_HALF, WALK};
        let street = ROAD_HALF + WALK;
        match self.build {
            Build::House { w, .. } => Some((w * 0.5, 0.0, DEPTH + 1.0)),
            Build::Street { len, .. } => Some((len * 0.5, -street, street)),
            Build::Junction { .. } => Some((street, -street, street)),
            Build::Shed { w, d, .. } => Some((w * 0.5, 0.0, d)),
            Build::CarPark { w, d } => Some((w * 0.5, -d * 0.5, d * 0.5)),
            Build::Church => Some((4.6, -5.0, 19.0)),
            Build::Forecourt => Some((13.0, -8.0, 8.0)),
            Build::Logs { .. } => Some((3.2, -1.6, 1.6)),
            Build::Tent => Some((1.6, -2.3, 2.3)),
            Build::Fire => Some((1.2, -1.2, 1.2)),
            Build::Lot { .. } | Build::Wall { .. } | Build::Green { .. } | Build::Graves { .. } | Build::Yard { .. } | Build::Crates { .. } => None,
        }
    }

    /// A building, for the map and for finding a way: its middle, its half width and half depth.
    pub fn plan(&self) -> Option<(Vec2, Vec2)> {
        if !matches!(self.build, Build::House { .. } | Build::Shed { .. } | Build::Church) {
            return None;
        }
        let depth = if let Build::House { .. } = self.build { crate::street::DEPTH } else { self.floor()?.2 };
        let (half, near, _) = self.floor()?;
        Some((self.spot(Vec2::new(0.0, (near + depth) * 0.5)), Vec2::new(half, (depth - near) * 0.5)))
    }

    /// The middle of whatever it is, and how far it reaches from there.
    pub fn round(&self) -> (Vec2, f32) {
        let of = |w: f32, z0: f32, z1: f32| (self.spot(Vec2::new(0.0, (z0 + z1) * 0.5)), Vec2::new(w, (z1 - z0) * 0.5).length());
        match self.build {
            Build::Lot { w } => of(w * 0.5, 0.0, 10.0),
            Build::Wall { len, .. } => of(len * 0.5, 0.0, 0.5),
            Build::Green { w, d } | Build::Graves { w, d } | Build::Yard { w, d, .. } => of(w * 0.5, -d * 0.5, d * 0.5),
            Build::Crates { .. } => of(2.0, -1.0, 1.0),
            _ => self.floor().map_or((self.at, 1.0), |(w, a, b)| of(w, a, b)),
        }
    }

    /// Its own (x, z) in the world.
    pub fn spot(&self, l: Vec2) -> Vec2 {
        let (s, c) = self.yaw.sin_cos();
        self.at + Vec2::new(c, -s) * l.x + Vec2::new(s, c) * l.y
    }

    pub fn local(&self, p: Vec2) -> Vec2 {
        let (s, c) = self.yaw.sin_cos();
        let d = p - self.at;
        Vec2::new(d.x * c - d.y * s, d.x * s + d.y * c)
    }

    /// Is `p` on its floor, or within `room` of it?
    pub fn covers(&self, p: Vec2, room: f32) -> bool {
        self.floor().is_some_and(|(w, a, b)| {
            let l = self.local(p);
            l.x.abs() < w + room && l.y > a - room && l.y < b + room
        })
    }

    #[cfg(test)]
    fn corners(&self) -> Option<[Vec2; 4]> {
        let (w, a, b) = self.floor()?;
        Some([Vec2::new(-w, a), Vec2::new(w, a), Vec2::new(w, b), Vec2::new(-w, b)].map(|l| self.spot(l)))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlaceKind {
    City,
    Town,
    Village,
    Spot(SpotKind),
}

/// Somewhere with a name.
#[derive(Clone, Debug)]
pub struct Place {
    pub name: &'static str,
    pub kind: PlaceKind,
    pub frame: Frame,
    /// Half its size, in its own frame.
    pub half: Vec2,
}

impl Place {
    pub fn holds(&self, p: Vec2, room: f32) -> bool {
        outside(self.frame.within(p), self.half) <= room
    }
}

/// Where scavs hang about, and how many.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home {
    pub at: Vec2,
    pub many: (u8, u8),
    /// The Garrison's own: better armed.
    pub hard: bool,
}

/// What there is in one square of the map, so nothing has to look through all of it.
#[derive(Default)]
struct Cell {
    /// Road, and which stretch of it.
    ways: Vec<(u16, u16)>,
    sites: Vec<u16>,
    shelves: Vec<u16>,
    lakes: Vec<u16>,
}

const CELL: f32 = 32.0;
const CELLS: usize = (HALF * 2.0 / CELL) as usize;
/// How far off a road is still known about in a square.
const ROAD_REACH: f32 = 56.0;

pub struct Region {
    pub lakes: Vec<Lake>,
    pub places: Vec<Place>,
    pub shelves: Vec<Shelf>,
    pub roads: Vec<Road>,
    pub sites: Vec<Site>,
    pub homes: Vec<Home>,
    cells: Vec<Cell>,
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn cell_of(p: Vec2) -> Option<usize> {
    let g = ((p + HALF) / CELL).floor();
    let n = CELLS as f32;
    (g.x >= 0.0 && g.y >= 0.0 && g.x < n && g.y < n).then(|| g.y as usize * CELLS + g.x as usize)
}

/// A smooth line through all of these, a point every few metres.
fn curve(p: &[Vec2]) -> Vec<Vec2> {
    let mut out = vec![p[0]];
    for i in 0..p.len() - 1 {
        let (a, b) = (p[i], p[i + 1]);
        let len = a.distance(b);
        // Which way it's going at each end, as long as this stretch is.
        let dir = |i: usize| {
            let (before, after) = (p[i.saturating_sub(1)], p[(i + 1).min(p.len() - 1)]);
            (after - before).normalize_or_zero()
        };
        let (da, db) = (dir(i) * len, dir(i + 1) * len);
        let n = (len / 7.0).ceil().max(1.0) as usize;
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let (t2, t3) = (t * t, t * t * t);
            out.push(a * (2.0 * t3 - 3.0 * t2 + 1.0) + da * (t3 - 2.0 * t2 + t) + b * (-2.0 * t3 + 3.0 * t2) + db * (t3 - t2));
        }
    }
    out
}

/// How far `q` is from a stretch.
pub fn off(a: Vec2, b: Vec2, q: Vec2) -> f32 {
    nearest(a, b, q).distance(q)
}

/// The nearest point to `q` on a stretch.
fn nearest(a: Vec2, b: Vec2, q: Vec2) -> Vec2 {
    let d = b - a;
    a + d * ((q - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0)
}

// How towns are laid out, in metres.
/// Between the middles of two streets: a street, a row, two back yards and another row.
const PITCH: f32 = 40.0;
const BLOCK: f32 = 84.0;
/// Half a street, pavements included.
const STREET: f32 = crate::street::ROAD_HALF + crate::street::WALK;

struct Town {
    name: &'static str,
    frame: Frame,
    streets: usize,
    blocks: usize,
}

impl Town {
    /// Half its length along the streets, out to the far kerbs.
    fn half_u(&self) -> f32 {
        (self.blocks as f32 * BLOCK + (self.blocks + 1) as f32 * STREET * 2.0) * 0.5
    }
    fn street(&self, i: usize) -> f32 {
        (i as f32 - (self.streets - 1) as f32 * 0.5) * PITCH
    }
    fn cross(&self, j: usize) -> f32 {
        -self.half_u() + STREET + j as f32 * (BLOCK + STREET * 2.0)
    }
    /// The street and the cross street the roads come in by.
    fn main(&self) -> (usize, usize) {
        (self.streets / 2, self.blocks.div_ceil(2))
    }
    /// Where a road meets it, and which way it leaves.
    fn gate(&self, side: Side) -> (Vec2, Vec2) {
        let (i, j) = self.main();
        let (l, d) = match side {
            Side::West => (Vec2::new(-self.half_u(), self.street(i)), -Vec2::X),
            Side::East => (Vec2::new(self.half_u(), self.street(i)), Vec2::X),
            Side::North => (Vec2::new(self.cross(j), self.street(0) - STREET), -Vec2::Y),
            Side::South => (Vec2::new(self.cross(j), self.street(self.streets - 1) + STREET), Vec2::Y),
        };
        (self.frame.out(l), self.frame.out(l + d) - self.frame.out(l))
    }
}

impl Region {
    fn lay(f: File) -> Self {
        let mut r = Region { lakes: vec![], places: vec![], shelves: vec![], roads: vec![], sites: vec![], homes: vec![], cells: vec![] };
        r.lakes = f.lakes.iter().enumerate().map(|(i, l)| Lake { name: leak(&l.name), at: l.at, r: l.r, twist: (i > 0).then(|| l.at.x * 0.013 + l.at.y * 0.007) }).collect();
        let towns: Vec<Town> = f.towns.iter().map(|t| Town { name: leak(&t.name), frame: Frame { at: t.at, turn: t.heading }, streets: t.streets, blocks: t.blocks }).collect();
        // Which gates have a road at them.
        let gates: Vec<(&str, Side)> = f.roads.iter().flat_map(|r| &r.points).filter_map(|s| if let Stop::Gate(n, s) = s { Some((n.as_str(), *s)) } else { None }).collect();
        for (t, s) in towns.iter().zip(&f.towns) {
            r.town(t, s, &gates);
        }
        for road in &f.roads {
            let mut line = Vec::new();
            for (i, s) in road.points.iter().enumerate() {
                match s {
                    Stop::At(x, z) => line.push(Vec2::new(*x, *z)),
                    Stop::Gate(name, side) => {
                        let t = towns.iter().find(|t| t.name == name).unwrap_or_else(|| panic!("{}: there's no town called {name}", road.name));
                        let (at, dir) = t.gate(*side);
                        // Straight out for a bit before it bends.
                        let ahead = at + dir * 34.0;
                        line.extend(if i == 0 { [at, ahead] } else { [ahead, at] });
                    }
                }
            }
            r.roads.push(Road { name: leak(&road.name), way: Way::Tarmac, points: curve(&line) });
        }
        for v in &f.villages {
            r.village(v);
        }
        for s in &f.spots {
            r.spot(s);
        }
        r.index();
        r
    }

    fn town(&mut self, t: &Town, spec: &TownSpec, gates: &[(&str, Side)]) {
        let mut rng = StdRng::seed_from_u64(spec.seed);
        let (f, city) = (t.frame, t.streets * t.blocks > 20);
        let half = Vec2::new(t.half_u(), t.street(t.streets - 1) + STREET + crate::street::DEPTH + 2.0);
        self.shelves.push(Shelf { frame: f, half: half + 6.0, fade: 70.0 });
        self.places.push(Place { name: t.name, kind: if city { PlaceKind::City } else { PlaceKind::Town }, frame: f, half });
        let mut n = 0u64;
        let mut put = |sites: &mut Vec<Site>, build: Build, l: Vec2, turn: f32| {
            n += 1;
            sites.push(Site { build, at: f.out(l), yaw: f.yaw() + turn, seed: spec.seed << 32 | n });
        };
        let gate = |s: Side| gates.contains(&(t.name, s));
        let (main_i, main_j) = t.main();
        let sites = &mut self.sites;
        // Streets, and the ones across them.
        for i in 0..t.streets {
            for j in 0..t.blocks {
                put(sites, Build::Street { len: BLOCK, busy: true }, Vec2::new(t.cross(j) + STREET + BLOCK * 0.5, t.street(i)), 0.0);
            }
            for j in 0..=t.blocks {
                let at = Vec2::new(t.cross(j), t.street(i));
                let open = [
                    j > 0 || i == main_i && gate(Side::West),
                    j < t.blocks || i == main_i && gate(Side::East),
                    i > 0 || j == main_j && gate(Side::North),
                    i + 1 < t.streets || j == main_j && gate(Side::South),
                ];
                put(sites, Build::Junction { open }, at, 0.0);
                if i + 1 < t.streets {
                    put(sites, Build::Street { len: PITCH - STREET * 2.0, busy: false }, at + Vec2::Y * PITCH * 0.5, PI * 0.5);
                }
            }
        }
        // A few blocks are left open: a church green, a park, a car park.
        let mut open: Vec<(usize, usize, usize)> = Vec::new();
        for kind in 0..if city { 5 } else { 1 } {
            for _ in 0..40 {
                let (i, j) = (rng.random_range(0..t.streets - 1), rng.random_range(0..t.blocks));
                if open.iter().all(|o| o.0.abs_diff(i) + o.1.abs_diff(j) > 1) {
                    open.push((i, j, kind % 3));
                    break;
                }
            }
        }
        for &(i, j, kind) in &open {
            let mid = Vec2::new(t.cross(j) + STREET + BLOCK * 0.5, t.street(i) + PITCH * 0.5);
            let (w, d) = (BLOCK, PITCH - STREET * 2.0);
            match kind {
                0 => {
                    // The church lies along the green, its tower towards the middle of town.
                    put(sites, Build::Church, mid + Vec2::new(-14.0, 0.0), PI * 0.5);
                    put(sites, Build::Graves { w: 26.0, d: d - 6.0 }, mid + Vec2::new(24.0, 0.0), 0.0);
                    put(sites, Build::Green { w, d }, mid, 0.0);
                }
                1 => put(sites, Build::Green { w, d }, mid, 0.0),
                _ => put(sites, Build::CarPark { w: w - 2.0, d: d - 1.0 }, mid, 0.0),
            }
        }
        // The rows, facing each other across every street.
        for i in 0..t.streets {
            for side in [-1.0f32, 1.0] {
                for j in 0..t.blocks {
                    // The gap this row backs on to.
                    let gap = if side > 0.0 { Some(i) } else { i.checked_sub(1) };
                    if gap.is_some_and(|g| open.iter().any(|o| (o.0, o.1) == (g, j))) {
                        continue;
                    }
                    let (a, b) = (t.cross(j) + STREET, t.cross(j) + STREET + BLOCK);
                    let v = t.street(i) + side * STREET;
                    let turn = if side > 0.0 { 0.0 } else { PI };
                    let mut u = a;
                    while b - u > 7.0 {
                        let left = b - u;
                        // 0 in the middle of town, 1 at its edge.
                        let out = (Vec2::new(u, v) / half).length().min(1.3);
                        let roll: f32 = rng.random();
                        let kind = if out < 0.45 {
                            match roll {
                                r if r < 0.30 => Kind::Shop,
                                r if r < 0.44 => Kind::Cafe,
                                r if r < 0.53 => Kind::Pharmacy,
                                r if r < 0.96 => Kind::Flats,
                                _ => Kind::Garage,
                            }
                        } else if out < 0.8 {
                            match roll {
                                r if r < 0.17 => Kind::Shop,
                                r if r < 0.25 => Kind::Cafe,
                                r if r < 0.30 => Kind::Pharmacy,
                                r if r < 0.62 => Kind::Flats,
                                r if r < 0.72 => Kind::Garage,
                                _ => Kind::House,
                            }
                        } else {
                            match roll {
                                r if r < 0.10 => Kind::Shop,
                                r if r < 0.24 => Kind::Flats,
                                r if r < 0.36 => Kind::Garage,
                                _ => Kind::House,
                            }
                        };
                        let (lo, hi) = match kind {
                            Kind::Flats => (12.0, 15.0),
                            Kind::Garage => (9.0, 10.5),
                            Kind::House => (7.5, 9.5),
                            _ => (9.0, 13.0),
                        };
                        let mut w = rng.random_range(lo..hi);
                        if left < w + 7.5 {
                            // The last one takes what's left, if that's a size it can be.
                            w = if left <= 15.0 { left } else { left * 0.5 };
                        }
                        let tall = 2.0 + (spec.floors as f32 - 2.0) * (1.15 - out).clamp(0.0, 1.0) + rng.random_range(-0.9..0.9);
                        let floors = match kind {
                            Kind::Garage => 1,
                            Kind::House => if rng.random_bool(0.8) { 2 } else { 1 },
                            Kind::Flats => (tall + 0.4).round().clamp(2.0, spec.floors as f32) as u8,
                            _ => (tall - 0.3).round().clamp(1.0, spec.floors as f32) as u8,
                        };
                        // (Local x runs the other way on the near side of the street.)
                        let at = Vec2::new(u + w * 0.5, v);
                        if rng.random_bool(0.06) && w > 8.0 {
                            put(sites, Build::Lot { w }, at, turn);
                        } else {
                            put(sites, Build::House { w, floors, brick: rng.random_bool(0.6), kind, garden: false }, at, turn);
                        }
                        u += w;
                        // An alley now and then, and houses stand apart.
                        if b - u > 12.0 && (kind == Kind::House || rng.random_bool(0.16)) {
                            u += rng.random_range(2.2..3.4);
                        }
                    }
                }
            }
        }
        // Walls across the ends of the back yards.
        for i in 0..t.streets - 1 {
            for j in 0..t.blocks {
                if open.iter().any(|o| (o.0, o.1) == (i, j)) {
                    continue;
                }
                let deep = PITCH - 2.0 * (STREET + crate::street::DEPTH + 1.0);
                for u in [t.cross(j) + STREET + 0.4, t.cross(j) + STREET + BLOCK - 0.4] {
                    put(sites, Build::Wall { len: deep * 0.55, h: 2.0 }, Vec2::new(u, t.street(i) + PITCH * 0.5 + deep * 0.2), PI * 0.5);
                }
            }
        }
        // Whoever holds it: at the crossings, and thicker in the city.
        for i in 0..t.streets {
            for j in 0..=t.blocks {
                if (i + j) % 2 == 0 && (city || (i + j) % 4 == 0 || i == main_i && j == main_j) {
                    let l = Vec2::new(t.cross(j), t.street(i));
                    self.homes.push(Home { at: f.out(l), many: if city { (2, 4) } else { (2, 3) }, hard: city && (l / half).length() < 0.35 });
                }
            }
        }
    }

    fn village(&mut self, s: &VillageSpec) {
        let to = self.nearest_way(s.at);
        let track: &'static [Vec2] = Box::leak(Box::new([to]));
        let v = village::generate(&village::Spec { name: leak(&s.name), seed: s.seed, centre: s.at, heading: s.heading, length: s.length, bend: 0.3 + (s.seed % 5) as f32 * 0.06, track });
        let frame = Frame { at: v.centre, turn: 0.0 };
        self.shelves.push(Shelf { frame, half: Vec2::splat(v.r), fade: 34.0 });
        self.places.push(Place { name: v.name, kind: PlaceKind::Village, frame, half: Vec2::splat(v.r * 0.8) });
        for (i, c) in v.cottages.iter().enumerate() {
            let (at, yaw) = v.site(c);
            let kind = match c.kind {
                village::Use::Shop => Kind::Shop,
                village::Use::Garage => Kind::Garage,
                village::Use::Cottage => Kind::House,
            };
            self.sites.push(Site { build: Build::House { w: c.w, floors: c.floors, brick: c.brick, kind, garden: kind == Kind::House }, at, yaw, seed: s.seed << 32 | i as u64 + 1 });
        }
        let end = v.track[0];
        self.roads.push(Road { name: v.name, way: Way::Lane, points: curve(&v.lane) });
        self.way_out(v.name, end, (end - v.centre).normalize_or(Vec2::X), 1.0);
        self.homes.push(Home { at: v.scav_spot(), many: (2, 3), hard: false });
    }

    /// The nearest point on any road.
    fn nearest_way(&self, p: Vec2) -> Vec2 {
        let near = |r: &Road| r.points.windows(2).map(|s| nearest(s[0], s[1], p)).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).unwrap();
        self.roads.iter().map(near).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).unwrap_or(p)
    }

    /// A track from `from`, leaving along `dir`, to the nearest road it can get to without crossing
    /// water or somebody's yard.
    fn way_out(&mut self, name: &'static str, from: Vec2, dir: Vec2, lead: f32) {
        let start = from + dir * 16.0 * lead;
        let mut ends: Vec<Vec2> = self.roads.iter().filter(|r| r.name != name).flat_map(|r| r.points.iter().copied()).collect();
        // The old tracks out of the middle count as well.
        ends.extend(crate::street::TRACK);
        ends.extend(village::VILLAGES.iter().flat_map(|v| v.track.clone()));
        ends.sort_by(|a, b| a.distance(start).total_cmp(&b.distance(start)));
        let clear = |to: Vec2| {
            if (to - start).dot(dir) < 0.0 {
                return false;
            }
            let n = (start.distance(to) / 6.0).ceil() as usize;
            (0..=n).all(|i| {
                let p = start.lerp(to, i as f32 / n.max(1) as f32);
                self.lakes.iter().all(|l| l.at.distance(p) > l.r * 1.7)
                    && self.shelves.iter().all(|s| s.weight(from) > 0.99 || outside(s.frame.within(p), s.half) > 3.0 || p.distance(to) < 8.0)
                    && !crate::street::in_street(p.x, p.y, 4.0)
            })
        };
        let to = ends.iter().copied().take(4000).find(|e| clear(*e)).unwrap_or(ends[0]);
        // It wanders a little on the way.
        let mid = start.lerp(to, 0.5) + (to - start).perp() * 0.07 * if (from.x as i32) % 2 == 0 { 1.0 } else { -1.0 };
        let line = if start.distance(to) > 40.0 { vec![from, start, mid, to] } else { vec![from, start, to] };
        self.roads.push(Road { name, way: Way::Track, points: curve(&line) });
    }

    fn spot(&mut self, s: &SpotSpec) {
        let mut rng = StdRng::seed_from_u64(s.seed);
        // Its front towards the nearest road, give or take.
        let to = self.nearest_way(s.at) - s.at;
        let f = Frame { at: s.at, turn: to.x.atan2(-to.y) + rng.random_range(-0.25..0.25) };
        let mut n = 0;
        let mut put = |sites: &mut Vec<Site>, build: Build, u: f32, v: f32, turn: f32| {
            n += 1;
            sites.push(Site { build, at: f.out(Vec2::new(u, v)), yaw: f.yaw() + turn, seed: s.seed << 32 | n });
        };
        let house = |w: f32, floors: u8, kind: Kind| Build::House { w, floors, brick: s.seed % 2 == 0, kind, garden: false };
        let sites = &mut self.sites;
        let flip = if s.seed % 2 == 0 { 1.0 } else { -1.0 };
        let half = match s.kind {
            SpotKind::Farm => {
                put(sites, house(9.0, 2, Kind::House), -15.0 * flip, 2.0, 0.0);
                put(sites, Build::Shed { w: 12.0, d: 19.0, h: 4.6 }, 9.0 * flip, 1.0, 0.0);
                put(sites, Build::Shed { w: 9.0, d: 13.0, h: 3.8 }, -14.0 * flip, 17.0, 0.12);
                put(sites, Build::Logs { n: 3 }, 20.0 * flip, 8.0, 1.5);
                put(sites, Build::Yard { kind: s.kind, w: 40.0, d: 18.0 }, 0.0, -8.0, 0.0);
                Vec2::new(26.0, 28.0)
            }
            SpotKind::Station => {
                put(sites, house(10.0, 1, Kind::Garage), 5.5, 9.5, 0.0);
                put(sites, house(9.0, 1, Kind::Shop), -4.5, 9.5, 0.0);
                put(sites, Build::Forecourt, 0.0, 0.0, 0.0);
                put(sites, Build::Yard { kind: s.kind, w: 24.0, d: 14.0 }, 0.0, 0.0, 0.0);
                Vec2::new(17.0, 20.0)
            }
            SpotKind::Sawmill => {
                put(sites, Build::Shed { w: 14.0, d: 26.0, h: 5.2 }, -12.0 * flip, -6.0, 0.0);
                put(sites, Build::Shed { w: 9.0, d: 11.0, h: 3.6 }, 15.0 * flip, 12.0, 0.0);
                for k in 0..5 {
                    put(sites, Build::Logs { n: 4 + (k % 3) as u8 }, (6.0 + (k % 2) as f32 * 9.0) * flip, -14.0 + (k / 2) as f32 * 6.5, rng.random_range(-0.1..0.1));
                }
                put(sites, Build::Yard { kind: s.kind, w: 34.0, d: 26.0 }, 6.0 * flip, -4.0, 0.0);
                Vec2::new(27.0, 27.0)
            }
            SpotKind::Depot => {
                put(sites, Build::Shed { w: 13.0, d: 22.0, h: 5.2 }, -17.0, 0.0, 0.0);
                put(sites, Build::Shed { w: 13.0, d: 22.0, h: 5.2 }, 17.0, 0.0, 0.0);
                put(sites, Build::Shed { w: 9.0, d: 9.0, h: 3.4 }, 0.0, 16.0, 0.0);
                put(sites, Build::Tent, -4.0, -8.0, 0.4);
                put(sites, Build::Tent, 1.5, -9.0, -0.3);
                put(sites, Build::Fire, 0.0, -3.0, 0.0);
                put(sites, Build::Crates { n: 3 }, 6.0, 4.0, 0.3);
                put(sites, Build::Crates { n: 2 }, -6.5, 10.0, 1.2);
                // A wall all round, open at the front.
                for (u, v, len, turn) in [(0.0, 32.0, 64.0, 0.0), (-32.0, 5.0, 54.0, PI * 0.5), (32.0, 5.0, 54.0, PI * 0.5), (-19.0, -22.0, 26.0, 0.0), (19.0, -22.0, 26.0, 0.0)] {
                    put(sites, Build::Wall { len, h: 2.4 }, u, v, turn);
                }
                put(sites, Build::Yard { kind: s.kind, w: 40.0, d: 30.0 }, 0.0, -8.0, 0.0);
                Vec2::new(33.0, 33.0)
            }
            SpotKind::Church => {
                put(sites, Build::Church, 0.0, 0.0, 0.0);
                put(sites, Build::Graves { w: 12.0, d: 24.0 }, 13.0, 8.0, 0.0);
                put(sites, Build::Graves { w: 10.0, d: 20.0 }, -12.5, 9.0, 0.0);
                for (u, v, len, turn) in [(0.0, 23.5, 42.0, 0.0), (-21.0, 7.0, 32.0, PI * 0.5), (21.0, 7.0, 32.0, PI * 0.5), (-12.5, -9.0, 17.0, 0.0), (12.5, -9.0, 17.0, 0.0)] {
                    put(sites, Build::Wall { len, h: 1.1 }, u, v, turn);
                }
                Vec2::new(22.0, 24.0)
            }
            SpotKind::Camp => {
                put(sites, Build::Fire, 0.0, 0.0, 0.0);
                put(sites, Build::Tent, -4.6, 2.2, -1.1);
                if s.seed % 3 != 0 {
                    put(sites, Build::Tent, 4.2, 3.4, 1.2);
                }
                put(sites, Build::Crates { n: 2 }, 3.4, -2.6, 0.4);
                Vec2::new(9.0, 9.0)
            }
        };
        self.shelves.push(Shelf { frame: f, half, fade: if s.kind == SpotKind::Camp { 16.0 } else { 34.0 } });
        let name = leak(&s.name);
        self.places.push(Place { name, kind: PlaceKind::Spot(s.kind), frame: f, half });
        if s.kind != SpotKind::Camp {
            let away = f.out(-Vec2::Y) - f.at;
            self.way_out(name, f.out(Vec2::new(0.0, -half.y * 0.72)), away, 1.0);
        }
        let home = |u: f32, v: f32, many, hard| Home { at: f.out(Vec2::new(u, v)), many, hard };
        match s.kind {
            SpotKind::Depot => self.homes.extend([home(0.0, -5.0, (3, 4), true), home(0.0, 11.0, (2, 3), true)]),
            SpotKind::Camp => self.homes.push(home(0.0, 0.0, (2, 4), false)),
            SpotKind::Church => self.homes.extend((s.seed % 2 == 1).then(|| home(0.0, -7.0, (1, 2), false))),
            _ => self.homes.push(home(0.0, -8.0, (1, 3), false)),
        }
    }

    /// Note what's in each square.
    fn index(&mut self) {
        self.cells = (0..CELLS * CELLS).map(|_| Cell::default()).collect();
        let span = |lo: Vec2, hi: Vec2| {
            let g = |v: f32| ((v + HALF) / CELL).floor().clamp(0.0, CELLS as f32 - 1.0) as usize;
            (g(lo.y)..=g(hi.y)).flat_map(move |j| (g(lo.x)..=g(hi.x)).map(move |i| j * CELLS + i)).collect::<Vec<_>>()
        };
        for (i, r) in self.roads.iter().enumerate() {
            for (k, s) in r.points.windows(2).enumerate() {
                for c in span(s[0].min(s[1]) - ROAD_REACH, s[0].max(s[1]) + ROAD_REACH) {
                    self.cells[c].ways.push((i as u16, k as u16));
                }
            }
        }
        for (i, s) in self.sites.iter().enumerate() {
            let (at, r) = s.round();
            for c in span(at - r - 4.0, at + r + 4.0) {
                self.cells[c].sites.push(i as u16);
            }
        }
        for (i, s) in self.shelves.iter().enumerate() {
            let r = s.half.length() + s.fade;
            for c in span(s.frame.at - r, s.frame.at + r) {
                self.cells[c].shelves.push(i as u16);
            }
        }
        for (i, l) in self.lakes.iter().enumerate() {
            for c in span(l.at - l.r * 1.9, l.at + l.r * 1.9) {
                self.cells[c].lakes.push(i as u16);
            }
        }
    }

    // --- asking about a spot --------------------------------------------------------------------

    /// The stretches of road round here: which road, and which stretch.
    pub fn ways_near(&self, p: Vec2) -> &[(u16, u16)] {
        cell_of(p).map_or(&[], |c| &self.cells[c].ways)
    }

    pub fn shelves_near(&self, p: Vec2) -> &[u16] {
        cell_of(p).map_or(&[], |c| &self.cells[c].shelves)
    }

    pub fn lakes_near(&self, p: Vec2) -> &[u16] {
        cell_of(p).map_or(&[], |c| &self.cells[c].lakes)
    }

    pub fn sites_near(&self, p: Vec2) -> impl Iterator<Item = &Site> {
        cell_of(p).map_or(&[][..], |c| &self.cells[c].sites).iter().map(|i| &self.sites[*i as usize])
    }

    /// Metres past the edge of the nearest road (negative on it), if there's one near.
    pub fn road_dist(&self, p: Vec2) -> f32 {
        self.ways_near(p)
            .iter()
            .map(|&(r, k)| {
                let road = &self.roads[r as usize];
                let (a, b) = (road.points[k as usize], road.points[k as usize + 1]);
                nearest(a, b, p).distance(p) - road.way.half()
            })
            .fold(f32::MAX, f32::min)
    }

    /// Nothing built there and no road over it, with `room` to spare.
    pub fn free(&self, p: Vec2, room: f32) -> bool {
        self.road_dist(p) > room && !self.sites_near(p).any(|s| s.covers(p, room))
    }

    /// 1 on ground made level for a place, easing to 0 round it.
    pub fn levelled(&self, p: Vec2) -> f32 {
        self.shelves_near(p).iter().map(|&i| self.shelves[i as usize].weight(p)).fold(0.0, f32::max)
    }

    /// 1 on the level part itself, gone a few metres outside it.
    pub fn on_a_shelf(&self, p: Vec2) -> f32 {
        self.shelves_near(p).iter().map(|&i| &self.shelves[i as usize]).map(|s| 1.0 - (outside(s.frame.within(p), s.half) / 8.0).min(1.0)).fold(0.0, f32::max)
    }

    /// The place `p` is in, if any.
    pub fn place(&self, p: Vec2) -> Option<&Place> {
        self.places.iter().find(|q| q.holds(p, if q.kind == PlaceKind::Village { 8.0 } else { 14.0 }))
    }

    /// The road under your feet, and how far you are from its middle.
    pub fn road(&self, p: Vec2) -> Option<(&Road, f32)> {
        self.ways_near(p)
            .iter()
            .map(|&(r, k)| {
                let road = &self.roads[r as usize];
                (road, nearest(road.points[k as usize], road.points[k as usize + 1], p).distance(p))
            })
            .filter(|(r, d)| *d < r.way.half() + 0.5)
            .min_by(|a, b| (a.1 - a.0.way.half()).total_cmp(&(b.1 - b.0.way.half())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where to stand for a look at each place from its front, for HOLDOUT_LOOK.
    #[test]
    #[ignore]
    fn viewpoints() {
        for r in REGION.roads.iter().filter(|r| r.name == "Eastgate Fuel") {
            println!("ROAD {:?} {:?}", r.way, r.points);
        }
        for p in &REGION.places {
            let (back, side) = (p.half.y + 14.0, p.half.x * 0.35);
            let (cam, to) = (p.frame.out(Vec2::new(side, -back)), p.frame.out(Vec2::new(0.0, -2.0)));
            let d = to - cam;
            println!("VIEW {}|{:.1},{:.1},{:.2}", p.name, cam.x, cam.y, (-d.x).atan2(-d.y));
        }
    }

    fn overlap(a: &[Vec2; 4], b: &[Vec2; 4]) -> bool {
        [a, b].iter().all(|poly| {
            (0..4).all(|i| {
                let axis = (poly[(i + 1) % 4] - poly[i]).perp().normalize();
                let span = |p: &[Vec2; 4]| p.iter().map(|q| q.dot(axis)).fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
                let ((a0, a1), (b0, b1)) = (span(a), span(b));
                a1 > b0 + 0.05 && b1 > a0 + 0.05
            })
        })
    }

    #[test]
    fn region_nothing_stands_on_anything_else() {
        let r = &*REGION;
        let all: Vec<_> = r.sites.iter().filter_map(|s| s.corners().map(|c| (s, c))).collect();
        let mut wrong = Vec::new();
        for (i, (a, ca)) in all.iter().enumerate() {
            for (b, cb) in &all[i + 1..] {
                if a.at.distance(b.at) < 110.0 && overlap(ca, cb) {
                    wrong.push(format!("{:?} at {} and {:?} at {}", a.build, a.at, b.build, b.at));
                }
            }
        }
        assert!(wrong.is_empty(), "{} overlaps:\n{}", wrong.len(), wrong[..wrong.len().min(12)].join("\n"));
    }

    #[test]
    fn region_roads_keep_out_of_houses_and_water() {
        let r = &*REGION;
        let mut wrong = Vec::new();
        for road in &r.roads {
            for p in &road.points {
                if let Some(l) = r.lakes.iter().find(|l| l.at.distance(*p) < l.r * 1.3) {
                    wrong.push(format!("{} ({:?}) runs into {} at {p}", road.name, road.way, l.name));
                }
                for s in r.sites_near(*p) {
                    if s.plan().is_some() && s.covers(*p, road.way.half() + 0.2) {
                        wrong.push(format!("{} ({:?}) runs through {:?} at {p}", road.name, road.way, s.build));
                    }
                }
                if crate::village::in_village(p.x, p.y, -4.0) || crate::street::in_street(p.x, p.y, -4.5) {
                    wrong.push(format!("{} ({:?}) runs through the middle at {p}", road.name, road.way));
                }
            }
        }
        assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong[..wrong.len().min(20)].join("\n"));
    }

    #[test]
    fn region_places_keep_apart() {
        let r = &*REGION;
        let mut wrong = Vec::new();
        for (i, a) in r.places.iter().enumerate() {
            let reach = a.half.length();
            if a.frame.at.abs().max_element() + reach > HALF - 60.0 {
                wrong.push(format!("{} runs off the map", a.name));
            }
            if a.frame.at.abs().max_element() - reach < MIDDLE - 10.0 {
                wrong.push(format!("{} is in the middle", a.name));
            }
            for l in &r.lakes {
                if a.holds(l.at, l.r * 1.45) {
                    wrong.push(format!("{} is in {}", a.name, l.name));
                }
            }
            for b in &r.places[i + 1..] {
                let d = a.frame.at.distance(b.frame.at);
                if d < reach + b.half.length() + 10.0 && (a.holds(b.frame.at, b.half.max_element() + 8.0) || b.holds(a.frame.at, a.half.max_element() + 8.0)) {
                    wrong.push(format!("{} and {} run together", a.name, b.name));
                }
            }
            // Something runs to it.
            if !matches!(a.kind, PlaceKind::Spot(SpotKind::Camp)) && !r.roads.iter().any(|w| w.points.iter().any(|p| a.holds(*p, 6.0))) {
                wrong.push(format!("nothing runs to {}", a.name));
            }
        }
        assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn region_is_a_big_place() {
        let r = &*REGION;
        let houses = r.sites.iter().filter(|s| s.plan().is_some()).count();
        println!("{houses} buildings, {} sites, {} roads, {} homes, {} places", r.sites.len(), r.roads.len(), r.homes.len(), r.places.len());
        assert!(houses > 900 && r.places.len() > 60);
        assert!(r.sites.len() < u16::MAX as usize);
        // The same every time.
        assert_eq!(Region::lay(ron::from_str(DATA).unwrap()).sites, r.sites);
    }

    /// `cargo test region_picture -- --ignored`: the plan as a picture, in /tmp/region.ppm.
    #[test]
    #[ignore]
    fn region_picture() {
        let r = &*REGION;
        const N: usize = 2048;
        let mut px = vec![[70u8, 84, 60]; N * N];
        for j in 0..N {
            for i in 0..N {
                let p = Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * (HALF * 2.0 / N as f32) - HALF;
                let c = &mut px[j * N + i];
                if r.levelled(p) > 0.5 {
                    *c = [96, 104, 80];
                }
                if r.lakes_near(p).iter().any(|l| r.lakes[*l as usize].at.distance(p) < r.lakes[*l as usize].r) {
                    *c = [70, 110, 150];
                }
                for &(w, k) in r.ways_near(p) {
                    let road = &r.roads[w as usize];
                    if nearest(road.points[k as usize], road.points[k as usize + 1], p).distance(p) < road.way.half().max(1.6) {
                        *c = if road.way == Way::Tarmac { [235, 225, 200] } else { [190, 150, 100] };
                    }
                }
                for s in r.sites_near(p).filter(|s| s.covers(p, 0.0)) {
                    *c = if s.plan().is_some() { [40, 30, 25] } else { [200, 195, 185] };
                }
                if p.abs().max_element() < MIDDLE {
                    c[0] = c[0].saturating_add(25);
                    if crate::street::in_street(p.x, p.y, 0.0) || crate::village::in_village(p.x, p.y, 0.0) {
                        *c = [120, 60, 50];
                    }
                }
            }
        }
        for h in &r.homes {
            let q = (h.at + HALF) / (HALF * 2.0 / N as f32);
            for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                px[(q.y as usize + b) * N + q.x as usize + a] = [230, 40, 30];
            }
        }
        let mut out = format!("P6 {N} {N} 255\n").into_bytes();
        out.extend(px.iter().flatten());
        std::fs::write("/tmp/region.ppm", out).unwrap();
    }
}
