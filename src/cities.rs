//! The eight big cities' streets. Pinewick is a grid (region.rs); each of the others is laid out by
//! a plan of its own, so that no two are alike to walk through or to look at from a hill:
//!
//! * a cathedral city inside its old wall, three rings of streets round a close;
//! * a harbour town in crescents above its quays;
//! * a steel town: terraces on one side of the railway, furnaces and cooling towers on the other;
//! * tower blocks standing in parkland;
//! * a keep on a rock, with a town round the foot of it;
//! * the old capital, all avenues and squares and public buildings;
//! * a city that burned, strung along a valley.
//!
//! A plan is only corners and the streets between them ([`Draft::street`]). Paving, rows of houses
//! and the odd square come of that by themselves, and nothing's put where something else is.

use crate::{
    region::{Base, Build, Frame, Home, Office, Shelf, Side, Site, Tall},
    street::{Kind, ROAD_HALF, WALK},
};
use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng};
use serde::Deserialize;
use std::f32::consts::{PI, TAU};

/// Half a street, pavements included.
const STREET: f32 = ROAD_HALF + WALK;

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plan {
    Walled,
    Harbour,
    Steel,
    Heights,
    Citadel,
    Capital,
    Burnt,
}

#[derive(Deserialize)]
pub struct CitySpec {
    pub name: String,
    pub at: Vec2,
    pub heading: f32,
    pub plan: Plan,
    pub seed: u64,
}

pub struct City {
    pub frame: Frame,
    pub half: Vec2,
    pub shelves: Vec<Shelf>,
    pub sites: Vec<Site>,
    /// Roads of its own that aren't streets.
    pub roads: Vec<Vec<Vec2>>,
    /// Where a road can meet it, and which way it leaves.
    pub gates: Vec<(Side, Vec2, Vec2)>,
    pub homes: Vec<Home>,
    pub groves: Vec<(Frame, Vec2, f32)>,
}

/// What a street's rows are made of: the chance of each, the storeys, how much is brick, and how
/// much has gone.
#[derive(Clone, Copy)]
struct Row {
    shop: f32,
    cafe: f32,
    pharmacy: f32,
    flats: f32,
    garage: f32,
    floors: (u8, u8),
    brick: f64,
    burnt: f64,
    lot: f64,
    /// How often there's an alley.
    gap: f64,
}

const PLAIN: Row = Row { shop: 0.22, cafe: 0.10, pharmacy: 0.05, flats: 0.28, garage: 0.06, floors: (2, 4), brick: 0.6, burnt: 0.0, lot: 0.05, gap: 0.16 };

struct Corner {
    at: Vec2,
    /// Which way each street leaves.
    spokes: Vec<f32>,
    r: f32,
}

struct Lane {
    a: usize,
    b: usize,
    busy: bool,
    row: Option<Row>,
    /// Rows on the left and the right of it, going from `a` to `b`.
    sides: [bool; 2],
}

/// A city being drawn, in its own frame: u to the right, v down the page.
struct Draft {
    rng: StdRng,
    seed: u64,
    n: u64,
    corners: Vec<Corner>,
    lanes: Vec<Lane>,
    sites: Vec<Site>,
    taken: Vec<([Vec2; 4], Vec2, f32)>,
    rounds: Vec<(Vec2, f32)>,
    gates: Vec<(Side, Vec2, Vec2)>,
    homes: Vec<Home>,
    groves: Vec<(Frame, Vec2, f32)>,
    hills: Vec<(Vec2, Vec2, f32, f32)>,
    roads: Vec<Vec<Vec2>>,
}

/// Whether two four-cornered shapes run into each other.
pub fn overlap(a: &[Vec2; 4], b: &[Vec2; 4]) -> bool {
    [a, b].iter().all(|poly| {
        (0..4).all(|i| {
            let axis = (poly[(i + 1) % 4] - poly[i]).perp().normalize_or(Vec2::X);
            let span = |p: &[Vec2; 4]| p.iter().map(|q| q.dot(axis)).fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
            let ((a0, a1), (b0, b1)) = (span(a), span(b));
            a1 > b0 + 0.05 && b1 > a0 + 0.05
        })
    })
}

fn from_edge(p: Vec2, q: &[Vec2; 4]) -> f32 {
    let inside = (0..4).map(|i| (q[(i + 1) % 4] - q[i]).perp_dot(p - q[i])).fold((true, true), |(l, r), c| (l && c >= 0.0, r && c <= 0.0));
    if inside.0 || inside.1 { 0.0 } else { (0..4).map(|i| crate::region::off(q[i], q[(i + 1) % 4], p)).fold(f32::MAX, f32::min) }
}

/// The yaw that turns a model's own z to point along `n`.
fn facing(n: Vec2) -> f32 {
    n.x.atan2(n.y)
}

impl Draft {
    fn corner(&mut self, u: f32, v: f32) -> usize {
        self.corners.push(Corner { at: Vec2::new(u, v), spokes: Vec::new(), r: 0.0 });
        self.corners.len() - 1
    }

    fn street(&mut self, a: usize, b: usize, busy: bool, row: Option<Row>) {
        self.lanes.push(Lane { a, b, busy, row, sides: [true, true] });
    }

    /// With a row on one side only: the right going from `a` to `b` if `right`.
    fn one_side(&mut self, a: usize, b: usize, busy: bool, row: Row, right: bool) {
        self.lanes.push(Lane { a, b, busy, row: Some(row), sides: [!right, right] });
    }

    /// A road out of town from a corner, if there's one wanted on that side.
    fn gate(&mut self, wanted: &[Side], side: Side, corner: usize, dir: Vec2) {
        if wanted.contains(&side) {
            self.corners[corner].spokes.push(dir.to_angle());
            self.gates.push((side, Vec2::splat(corner as f32), dir));
        }
    }

    fn id(&mut self) -> u64 {
        self.n += 1;
        self.seed << 32 | self.n
    }

    /// Put it there whatever's there already. `yaw` turns its front, as in [`Site`].
    fn put(&mut self, build: Build, at: Vec2, yaw: f32) {
        let seed = self.id();
        let s = Site { build, at, yaw, seed };
        if let Build::Circus { r, .. } = s.build {
            self.rounds.push((at, r));
        } else if let Some(c) = s.corners() {
            let mid = (c[0] + c[2]) * 0.5;
            self.taken.push((c, mid, mid.distance(c[0])));
        }
        self.sites.push(s);
    }

    /// Whether there's room for it, with `room` metres to spare.
    fn fits(&self, build: &Build, at: Vec2, yaw: f32, room: f32) -> bool {
        let s = Site { build: build.clone(), at, yaw, seed: 0 };
        let Some((w, z0, z1)) = s.floor() else { return true };
        let (w, z0, z1) = (w + room, z0 - room.min(0.3), z1 + room);
        let c = [Vec2::new(-w, z0), Vec2::new(w, z0), Vec2::new(w, z1), Vec2::new(-w, z1)].map(|l| s.spot(l));
        let mid = (c[0] + c[2]) * 0.5;
        let r = mid.distance(c[0]);
        self.taken.iter().all(|(o, m, or)| m.distance(mid) > r + or || !overlap(&c, o)) && self.rounds.iter().all(|(m, or)| m.distance(mid) > r + or || from_edge(*m, &c) > *or)
    }

    fn try_put(&mut self, build: Build, at: Vec2, yaw: f32, room: f32) -> bool {
        let ok = self.fits(&build, at, yaw, room);
        if ok {
            self.put(build, at, yaw);
        }
        ok
    }

    /// Turn the corners and streets into paving and roadway.
    fn pave(&mut self) {
        for i in 0..self.lanes.len() {
            let (a, b) = (self.lanes[i].a, self.lanes[i].b);
            let way = (self.corners[b].at - self.corners[a].at).to_angle();
            self.corners[a].spokes.push(way);
            self.corners[b].spokes.push(way + PI);
        }
        for i in 0..self.corners.len() {
            let c = &mut self.corners[i];
            for s in &mut c.spokes {
                *s = s.rem_euclid(TAU);
            }
            c.spokes.sort_by(f32::total_cmp);
            // Far enough out that no street runs into the next one.
            let n = c.spokes.len();
            let tight = (0..n).map(|k| (c.spokes[(k + 1) % n] - c.spokes[k]).rem_euclid(TAU)).filter(|d| *d > 0.01).fold(PI, f32::min);
            c.r = (STREET / (tight * 0.5).tan()).max(STREET + 0.4) + 0.2;
            let (at, spokes, r) = (c.at, c.spokes.clone(), c.r);
            if n == 1 {
                // Where it just stops: open back the way it came, and paved across the rest.
                c.r = STREET;
                self.put(Build::Junction { open: [true, false, false, false] }, at, -(spokes[0] + PI));
            } else if n > 1 {
                self.put(Build::Circus { spokes, r }, at, 0.0);
            }
        }
        for g in &mut self.gates {
            let c = &self.corners[g.1.x as usize];
            g.1 = c.at + g.2 * c.r;
        }
        for i in 0..self.lanes.len() {
            let l = &self.lanes[i];
            let (a, b, busy) = (&self.corners[l.a], &self.corners[l.b], l.busy);
            let d = (b.at - a.at).normalize();
            let (from, to) = (a.at + d * a.r, b.at - d * b.r);
            let len = from.distance(to);
            if len > 1.0 {
                self.put(Build::Street { len, busy }, (from + to) * 0.5, -d.to_angle());
            }
        }
    }

    /// Rows of houses down both sides of every street that has them. `middle` and `far`: the heart
    /// of the city, and how far it is from there to its edge.
    fn rows(&mut self, middle: Vec2, far: f32) {
        for i in 0..self.lanes.len() {
            let l = &self.lanes[i];
            let (Some(row), sides) = (l.row, l.sides) else { continue };
            let (a, b) = (&self.corners[l.a], &self.corners[l.b]);
            let d = (b.at - a.at).normalize();
            let (from, len) = (a.at + d * a.r, a.at.distance(b.at) - a.r - b.r);
            for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                if sides[k] {
                    self.row(from + d.perp() * side * STREET, d, d.perp() * side, len, row, middle, far);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn row(&mut self, from: Vec2, d: Vec2, back: Vec2, len: f32, row: Row, middle: Vec2, far: f32) {
        let yaw = facing(back);
        let mut u = 0.0;
        while len - u > 7.2 {
            let out = ((from + d * u).distance(middle) / far).min(1.2);
            let busy = 1.25 - out;
            let roll: f32 = self.rng.random();
            let mut edge = 0.0;
            let mut under = |p: f32| {
                edge += p;
                roll < edge
            };
            let kind = if under(row.shop * busy) {
                Kind::Shop
            } else if under(row.cafe * busy) {
                Kind::Cafe
            } else if under(row.pharmacy * busy) {
                Kind::Pharmacy
            } else if under(row.garage) {
                Kind::Garage
            } else if under(row.flats) {
                Kind::Flats
            } else {
                Kind::House
            };
            let (lo, hi) = match kind {
                Kind::Flats => (12.0, 15.0),
                Kind::Garage => (9.0, 10.5),
                Kind::House => (7.2, 9.5),
                _ => (9.0, 13.0),
            };
            let left = len - u;
            let mut w: f32 = self.rng.random_range(lo..hi);
            if left < w + 7.2 {
                w = if left <= 14.5 { left } else { left * 0.5 };
            }
            let (least, most) = (row.floors.0 as f32, row.floors.1 as f32);
            let tall = least + (most - least) * (1.1 - out).clamp(0.0, 1.0) + self.rng.random_range(-0.8..0.8);
            let floors = match kind {
                Kind::Garage => 1,
                Kind::House => tall.round().clamp(1.0, 3.0) as u8,
                _ => tall.round().clamp(least, most) as u8,
            };
            let brick = self.rng.random_bool(row.brick);
            let at = from + d * (u + w * 0.5);
            let build = if self.rng.random_bool(row.burnt) {
                Build::Shell { w, floors: floors.min(3) }
            } else if w > 8.0 && self.rng.random_bool(row.lot) {
                Build::Lot { w }
            } else {
                Build::House { w, floors, brick, kind, garden: false }
            };
            // (An empty plot has no floor of its own to be in the way: ask as if it were a house.)
            let asks = Build::House { w, floors, brick, kind, garden: false };
            if self.fits(&asks, at, yaw, 0.05) {
                let lot = matches!(build, Build::Lot { .. });
                self.put(build, at, yaw);
                if lot {
                    let s = Site { build: asks, at, yaw, seed: 0 };
                    let c = s.corners().unwrap();
                    let mid = (c[0] + c[2]) * 0.5;
                    self.taken.push((c, mid, mid.distance(c[0])));
                }
                u += w;
                if self.rng.random_bool(row.gap) {
                    u += self.rng.random_range(2.0..3.4);
                }
            } else {
                u += 1.6;
            }
        }
    }

    fn grove(&mut self, at: Vec2, half: Vec2, thick: f32) {
        self.groves.push((Frame { at, turn: 0.0 }, half, thick));
    }

    fn home(&mut self, at: Vec2, many: (u8, u8), hard: bool) {
        self.homes.push(Home { at, many, hard });
    }

    /// People at every `each`th corner.
    fn people(&mut self, each: usize, many: (u8, u8), hard: impl Fn(Vec2) -> bool) {
        for i in (0..self.corners.len()).step_by(each) {
            let at = self.corners[i].at;
            self.home(at, many, hard(at));
        }
    }

    /// Set it down on the map.
    fn done(self, spec: &CitySpec, base: Base, fade: f32) -> City {
        let f = Frame { at: spec.at, turn: spec.heading };
        let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
        for p in self.taken.iter().flat_map(|t| t.0).chain(self.rounds.iter().flat_map(|r| [r.0 - r.1, r.0 + r.1])) {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        let (mid, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
        let whole = Frame { at: f.out(mid), turn: f.turn };
        let turned = |v: Vec2| Vec2::from_angle(f.turn).rotate(v);
        let mut shelves = vec![Shelf { frame: whole, half: half + 16.0, fade, lift: 0.0, base, bay: (base == Base::Shore).then(|| (f.out(BAY), 295.0)) }];
        shelves.extend(self.hills.iter().map(|(at, half, fade, lift)| Shelf { frame: Frame { at: f.out(*at), turn: f.turn }, half: *half, fade: *fade, lift: *lift, base: Base::Before, bay: None }));
        City {
            frame: whole,
            half,
            shelves,
            sites: self.sites.into_iter().map(|s| Site { at: f.out(s.at), yaw: s.yaw + f.yaw(), ..s }).collect(),
            roads: self.roads.into_iter().map(|r| r.into_iter().map(|p| f.out(p)).collect()).collect(),
            gates: self.gates.into_iter().map(|(s, at, d)| (s, f.out(at), turned(d))).collect(),
            homes: self.homes.into_iter().map(|h| Home { at: f.out(h.at), ..h }).collect(),
            groves: self.groves.into_iter().map(|(g, half, t)| (Frame { at: f.out(g.at), turn: g.turn + f.turn }, half, t)).collect(),
        }
    }
}

pub fn lay(spec: &CitySpec, wanted: &[Side]) -> City {
    let d = Draft { rng: StdRng::seed_from_u64(spec.seed), seed: spec.seed, n: 0, corners: vec![], lanes: vec![], sites: vec![], taken: vec![], rounds: vec![], gates: vec![], homes: vec![], groves: vec![], hills: vec![], roads: vec![] };
    match spec.plan {
        Plan::Walled => walled(d, wanted).done(spec, Base::Own, 70.0),
        Plan::Harbour => harbour(d, wanted).done(spec, Base::Shore, 60.0),
        Plan::Steel => steel(d, wanted).done(spec, Base::Own, 80.0),
        Plan::Heights => heights(d, wanted).done(spec, Base::Own, 90.0),
        Plan::Citadel => citadel(d, wanted).done(spec, Base::Own, 80.0),
        Plan::Capital => capital(d, wanted).done(spec, Base::Own, 90.0),
        Plan::Burnt => burnt(d, wanted).done(spec, Base::Own, 70.0),
    }
}

const OUT: [(Side, Vec2); 4] = [(Side::East, Vec2::X), (Side::South, Vec2::Y), (Side::West, Vec2::NEG_X), (Side::North, Vec2::NEG_Y)];

/// Three rings of streets round a cathedral, inside an eight-sided wall.
fn walled(mut d: Draft, wanted: &[Side]) -> Draft {
    let row = Row { shop: 0.26, cafe: 0.13, pharmacy: 0.05, flats: 0.16, garage: 0.02, floors: (2, 4), brick: 0.35, lot: 0.03, gap: 0.10, ..PLAIN };
    let rings: Vec<Vec<usize>> = [76.0f32, 120.0, 164.0].iter().map(|r| (0..8).map(|k| Vec2::from_angle(k as f32 * PI * 0.25) * *r).map(|p| d.corner(p.x, p.y)).collect()).collect();
    for (n, ring) in rings.iter().enumerate() {
        for k in 0..8 {
            d.street(ring[k], ring[(k + 1) % 8], n != 1, Some(row));
            // Not every lane runs right through: you have to know your way.
            if n < 2 && (n + k) % 4 != 3 {
                d.street(ring[k], rings[n + 1][k], n == 0 && k % 2 == 0, Some(row));
            }
        }
    }
    for (k, (side, dir)) in OUT.into_iter().enumerate() {
        d.gate(wanted, side, rings[2][k * 2], dir);
    }
    d.pave();
    // The close: the cathedral, its graves and its limes.
    d.put(Build::Cathedral, Vec2::new(-18.0, 0.0), PI * 0.5);
    d.put(Build::Graves { w: 26.0, d: 16.0 }, Vec2::new(8.0, 26.0), 0.0);
    d.put(Build::Graves { w: 26.0, d: 14.0 }, Vec2::new(8.0, -26.0), 0.0);
    d.grove(Vec2::new(0.0, 40.0), Vec2::new(26.0, 8.0), 0.16);
    d.grove(Vec2::new(0.0, -40.0), Vec2::new(26.0, 8.0), 0.16);
    // The wall, a tower at each turn, and a gate wherever a road comes in.
    let (r, far) = (196.0f32, 196.0 / (PI / 8.0).cos());
    for k in 0..8 {
        let a = k as f32 * PI * 0.25;
        let (n, along) = (Vec2::from_angle(a), Vec2::from_angle(a).perp());
        let side = r * (PI / 8.0).tan() * 2.0 - 7.0;
        let gate = k % 2 == 0 && wanted.contains(&OUT[k / 2].0);
        if gate {
            d.put(Build::Gatehouse, n * r, facing(-n));
            let len = side * 0.5 - 8.6;
            for s in [-1.0, 1.0] {
                d.put(Build::Rampart { len, h: 6.5 }, n * r + along * s * (8.6 + len * 0.5), facing(-n));
            }
        } else {
            d.put(Build::Rampart { len: side, h: 6.5 }, n * r, facing(-n));
        }
        d.put(Build::Tall(Tall::RoundTower), Vec2::from_angle(a + PI / 8.0) * far, a);
    }
    // The market is held in the south-west of the inner ring.
    d.put(Build::Market { w: 30.0, d: 14.0 }, Vec2::from_angle(PI * 0.75) * 48.0, -PI * 0.75);
    d.rows(Vec2::ZERO, 190.0);
    // Roads run on out of the gates.
    for g in &mut d.gates {
        let from = g.1;
        g.1 = g.2 * (r + 9.0);
        d.roads.push(vec![from, (from + g.1) * 0.5, g.1]);
    }
    d.people(2, (2, 4), |p| p.length() < 90.0);
    d.home(Vec2::new(0.0, 30.0), (2, 3), true);
    d
}

/// The middle of the bay a harbour's built round.
const BAY: Vec2 = Vec2::new(0.0, 380.0);

/// Crescents looking down on the quays: the water's at the bottom of the page.
fn harbour(mut d: Draft, wanted: &[Side]) -> Draft {
    let row = Row { shop: 0.20, cafe: 0.16, pharmacy: 0.04, flats: 0.22, garage: 0.05, floors: (2, 4), brick: 0.25, lot: 0.04, gap: 0.2, ..PLAIN };
    // Arcs about a point out in the bay.
    let bay = BAY;
    let on = |rho: f32, a: f32| bay + Vec2::new(a.sin(), -a.cos()) * rho;
    let step = 0.185f32;
    let arcs: Vec<Vec<usize>> = [330.0f32, 374.0, 418.0, 462.0].iter().map(|r| (-3..=3).map(|k| on(*r, k as f32 * step)).map(|p| d.corner(p.x, p.y)).collect()).collect();
    for (n, arc) in arcs.iter().enumerate() {
        for k in 0..6 {
            if n == 0 {
                // The front: houses on the land side, and the sea on the other.
                d.one_side(arc[k], arc[k + 1], true, Row { cafe: 0.3, ..row }, false);
            } else {
                d.street(arc[k], arc[k + 1], n == 2, Some(row));
            }
        }
        if n < 3 {
            for k in (n % 2..7).step_by(if n == 1 { 1 } else { 2 }) {
                d.street(arc[k], arcs[n + 1][k], false, Some(row));
            }
        }
    }
    d.gate(wanted, Side::West, arcs[2][0], Vec2::from_angle(PI - 0.45));
    d.gate(wanted, Side::East, arcs[2][6], Vec2::from_angle(0.45));
    d.gate(wanted, Side::North, arcs[3][3], Vec2::NEG_Y);
    d.pave();
    // The quays, straight lengths along the crescent, and all that stands on them.
    for k in -3..=2 {
        let (a, b) = (on(306.0, k as f32 * step), on(306.0, (k + 1) as f32 * step));
        let mid = (a + b) * 0.5;
        let sea = (bay - mid).normalize();
        let yaw = facing(-sea);
        d.put(Build::Quay { len: a.distance(b) - 1.6 }, mid + sea * 4.0, yaw);
        let along = (b - a).normalize();
        match k {
            -3 | 1 => {
                d.try_put(Build::Crane, mid - sea * 4.8 - along * 10.0, yaw, 0.0);
                d.try_put(Build::Containers { n: 4 }, mid - sea * 4.4 + along * 8.0, yaw, 0.0);
            }
            -1 => {
                d.try_put(Build::Containers { n: 3 }, mid - sea * 4.4, yaw, 0.0);
            }
            _ => d.put(Build::Crates { n: 3 }, mid - sea * 4.0, yaw),
        }
    }
    let end = on(300.0, 3.35 * step);
    d.put(Build::Tall(Tall::Lighthouse), end, 0.0);
    let west = on(318.0, -3.75 * step);
    d.try_put(Build::Works { w: 30.0, d: 34.0, h: 6.5 }, west, facing(Vec2::new(-0.85, -0.5).normalize()), 0.5);
    // The seamen's church looks over it all, and the market's a street back from the front.
    d.try_put(Build::Church, on(490.0, 1.5 * step), facing(on(490.0, 1.5 * step) - bay), 0.5);
    d.grove(on(500.0, 0.8 * step), Vec2::new(24.0, 12.0), 0.2);
    d.try_put(Build::Hall { w: 26.0, d: 16.0, floors: 3, of: Office::Civic }, on(484.0, -1.5 * step), facing(on(484.0, -1.5 * step) - bay), 0.5);
    d.rows(on(330.0, 0.0), 260.0);
    d.people(2, (2, 4), |_| false);
    d
}

/// Terraces, a railway, and the works.
fn steel(mut d: Draft, wanted: &[Side]) -> Draft {
    let row = Row { shop: 0.05, cafe: 0.03, pharmacy: 0.02, flats: 0.05, garage: 0.03, floors: (2, 2), brick: 0.95, lot: 0.05, gap: 0.05, ..PLAIN };
    let high = Row { shop: 0.38, cafe: 0.14, pharmacy: 0.08, flats: 0.2, floors: (2, 3), ..row };
    // Terraces run up from the line, a back yard apart.
    let (mut top, mut low) = (vec![], vec![]);
    for k in 0..11 {
        let u = -210.0 + k as f32 * 42.0;
        low.push(d.corner(u, -40.0));
        top.push(d.corner(u, -158.0));
    }
    for k in 0..11 {
        d.street(low[k], top[k], k % 3 == 1, Some(row));
        if k < 10 {
            d.street(low[k], low[k + 1], true, Some(high));
            d.street(top[k], top[k + 1], false, None);
        }
    }
    // Over the level crossings to the works' own road.
    let far: Vec<usize> = [-210.0f32, -70.0, 70.0, 210.0].iter().map(|u| d.corner(*u, 44.0)).collect();
    d.street(low[0], far[0], true, None);
    d.street(low[10], far[3], true, None);
    for k in 0..3 {
        d.street(far[k], far[k + 1], true, None);
    }
    d.gate(wanted, Side::West, far[0], Vec2::NEG_X);
    d.gate(wanted, Side::East, far[3], Vec2::X);
    d.gate(wanted, Side::North, top[5], Vec2::NEG_Y);
    d.gate(wanted, Side::South, far[1], Vec2::Y);
    d.pave();
    // The line, with goods wagons that never left, and the station.
    for (v, cars) in [(-6.0f32, &[(-120.0f32, true), (-98.0, true), (-76.0, true)][..]), (8.0, &[(60.0, false), (82.0, false), (128.0, true)])] {
        d.put(Build::Rails { len: 398.0 }, Vec2::new(0.0, v), 0.0);
        for (u, goods) in cars {
            d.put(Build::Carriage { goods: *goods }, Vec2::new(*u, v), 0.0);
        }
    }
    d.put(Build::Platform { len: 90.0 }, Vec2::new(20.0, -11.0), 0.0);
    d.try_put(Build::Hall { w: 30.0, d: 11.0, floors: 1, of: Office::Station }, Vec2::new(20.0, -26.5), 0.0, 0.0);
    for (u, w) in [(-140.0f32, 58.0f32), (0.0, 64.0), (140.0, 58.0)] {
        let w = if wanted.contains(&Side::South) && u < 0.0 { 46.0 } else { w };
        d.put(Build::Works { w, d: 62.0, h: 9.0 }, Vec2::new(u - if u < 0.0 { 10.0 } else { 0.0 }, 58.0), 0.0);
    }
    for (u, h) in [(-160.0f32, 58.0f32), (-128.0, 66.0), (12.0, 74.0), (150.0, 58.0)] {
        d.put(Build::Tall(Tall::Chimney { h }), Vec2::new(u, 132.0), 0.0);
    }
    for u in [-30.0f32, 62.0] {
        d.put(Build::Tall(Tall::Cooling { h: 72.0 }), Vec2::new(u, 186.0), 0.0);
    }
    d.put(Build::Tall(Tall::GasHolder { r: 17.0 }), Vec2::new(150.0, 168.0), 0.0);
    d.put(Build::Tall(Tall::GasHolder { r: 13.0 }), Vec2::new(192.0, 160.0), 0.0);
    d.put(Build::Tall(Tall::WaterTower), Vec2::new(-190.0, 150.0), 0.0);
    for k in 0..5 {
        d.try_put(Build::Containers { n: 2 + k % 3 }, Vec2::new(-150.0 + k as f32 * 17.0, 152.0), 0.0, 0.3);
    }
    d.try_put(Build::Church, Vec2::new(-150.0, -176.0), PI, 0.5);
    d.try_put(Build::Hall { w: 34.0, d: 14.0, floors: 2, of: Office::School }, Vec2::new(60.0, -170.0), PI, 0.5);
    d.rows(Vec2::new(0.0, -40.0), 260.0);
    d.people(2, (2, 4), |_| false);
    d.home(Vec2::new(0.0, 100.0), (3, 4), true);
    d.home(Vec2::new(-20.0, 145.0), (2, 4), false);
    d
}

/// Slabs and towers in a park, round a square with a monument.
fn heights(mut d: Draft, wanted: &[Side]) -> Draft {
    let grid: Vec<Vec<usize>> = (0..3).map(|j| (0..4).map(|i| d.corner(-195.0 + i as f32 * 130.0, -124.0 + j as f32 * 124.0)).collect()).collect();
    for j in 0..3 {
        for i in 0..4 {
            if i < 3 {
                d.street(grid[j][i], grid[j][i + 1], true, None);
            }
            if j < 2 {
                d.street(grid[j][i], grid[j + 1][i], j == 0, None);
            }
        }
    }
    d.gate(wanted, Side::West, grid[1][0], Vec2::NEG_X);
    d.gate(wanted, Side::East, grid[1][3], Vec2::X);
    d.gate(wanted, Side::North, grid[0][1], Vec2::NEG_Y);
    d.gate(wanted, Side::South, grid[2][2], Vec2::Y);
    d.pave();
    let slab = |floors: u8| Build::Block { w: 46.0, d: 12.0, floors };
    let tower = |floors: u8| Build::Block { w: 19.0, d: 17.0, floors };
    let block = |i: usize, j: usize| Vec2::new(-130.0 + i as f32 * 130.0, -62.0 + j as f32 * 124.0);
    // Each square between the roads has something else in it.
    let mid = block(0, 0);
    d.put(slab(9), mid + Vec2::new(-20.0, -42.0), 0.0);
    d.put(slab(9), mid + Vec2::new(18.0, -4.0), 0.0);
    d.put(slab(7), mid + Vec2::new(-20.0, 32.0), 0.0);
    let mid = block(1, 0);
    d.put(Build::Monument { kind: 0 }, mid, 0.0);
    d.put(Build::Hall { w: 44.0, d: 18.0, floors: 3, of: Office::Civic }, mid + Vec2::new(0.0, -28.0), PI);
    d.put(Build::Market { w: 40.0, d: 14.0 }, mid + Vec2::new(0.0, 34.0), 0.0);
    let mid = block(2, 0);
    for (u, v, f) in [(-30.0f32, -34.0f32, 14u8), (24.0, -22.0, 12), (-8.0, 18.0, 16)] {
        d.put(tower(f), mid + Vec2::new(u, v), 0.0);
    }
    let mid = block(0, 1);
    for (u, v, f) in [(-30.0f32, -36.0f32, 13u8), (28.0, -12.0, 15), (-26.0, 18.0, 11)] {
        d.put(tower(f), mid + Vec2::new(u, v), 0.0);
    }
    let mid = block(1, 1);
    d.put(Build::Hall { w: 48.0, d: 17.0, floors: 2, of: Office::School }, mid + Vec2::new(0.0, -40.0), 0.0);
    d.put(Build::Green { w: 56.0, d: 34.0 }, mid + Vec2::new(0.0, 18.0), 0.0);
    d.put(Build::Stand { len: 34.0, rows: 5 }, mid + Vec2::new(0.0, 38.0), 0.0);
    let mid = block(2, 1);
    d.put(slab(8), mid + Vec2::new(-18.0, -40.0), 0.0);
    d.put(Build::Hall { w: 40.0, d: 18.0, floors: 3, of: Office::Hospital }, mid + Vec2::new(18.0, 0.0), 0.0);
    // Blocks along the far sides of the outer roads, garages, and the boiler house.
    for (u, f) in [(-130.0f32, 9u8), (0.0, 12), (130.0, 9)] {
        d.put(slab(f), Vec2::new(u, 124.0 + 22.0), 0.0);
        d.put(slab(f - 2), Vec2::new(u, -124.0 - 22.0), PI);
    }
    for k in 0..6 {
        let u = -36.0 + k as f32 * 9.2;
        d.try_put(Build::House { w: 9.0, floors: 1, brick: false, kind: Kind::Garage, garden: false }, Vec2::new(u, -110.0), 0.0, 0.0);
        d.try_put(Build::House { w: 9.0, floors: 1, brick: false, kind: if k % 3 == 0 { Kind::Cafe } else { Kind::Shop }, garden: false }, Vec2::new(u - 130.0, 110.0), PI, 0.0);
    }
    d.put(Build::Tall(Tall::Chimney { h: 44.0 }), Vec2::new(236.0, 60.0), 0.0);
    d.put(Build::Works { w: 26.0, d: 30.0, h: 7.0 }, Vec2::new(222.0, 80.0), 0.0);
    d.put(Build::Tall(Tall::WaterTower), Vec2::new(-232.0, 70.0), 0.0);
    for (i, j) in [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)] {
        d.grove(block(i, j), Vec2::new(54.0, 50.0), 0.14);
    }
    for i in 0..3 {
        for j in 0..2 {
            let at = block(i, j) + Vec2::new(if (i + j) % 2 == 0 { 44.0 } else { -44.0 }, 40.0);
            d.home(at, (2, 4), i == 1 && j == 0);
        }
    }
    d.people(3, (2, 3), |_| false);
    d
}

/// A keep on a rock, and the town that grew round it.
fn citadel(mut d: Draft, wanted: &[Side]) -> Draft {
    let row = Row { shop: 0.18, cafe: 0.12, pharmacy: 0.04, flats: 0.10, garage: 0.03, floors: (1, 3), brick: 0.75, lot: 0.05, gap: 0.22, ..PLAIN };
    let n = 10;
    let way = |k: usize| k as f32 / n as f32 * TAU;
    // (Not quite a circle: it leans out to the south, where the ground was easier.)
    let r = |k: usize, by: f32| Vec2::from_angle(way(k)) * (by + 14.0 * way(k).sin());
    let near: Vec<usize> = (0..n).map(|k| r(k, 178.0)).map(|p| d.corner(p.x, p.y)).collect();
    let far: Vec<usize> = (0..n).map(|k| r(k, 224.0)).map(|p| d.corner(p.x, p.y)).collect();
    for k in 0..n {
        let next = (k + 1) % n;
        d.street(near[k], near[next], true, Some(row));
        if k % 5 != 4 {
            d.street(far[k], far[next], false, Some(row));
        }
        d.street(near[k], far[k], false, None);
    }
    d.gate(wanted, Side::East, far[0], Vec2::X);
    d.gate(wanted, Side::West, far[5], Vec2::NEG_X);
    d.gate(wanted, Side::South, far[3], Vec2::from_angle(way(3)));
    d.gate(wanted, Side::North, far[7], Vec2::from_angle(way(7)));
    // The way up starts on the inside of the ring and winds round the rock.
    d.corners[near[9]].spokes.push(way(9) + PI);
    d.pave();
    let up = 26.0;
    d.hills.push((Vec2::ZERO, Vec2::splat(40.0), 74.0, up));
    let foot = d.corners[near[9]].at - Vec2::from_angle(way(9)) * d.corners[near[9]].r;
    let mut road = vec![foot];
    for k in 0..=10 {
        let t = k as f32 / 10.0;
        road.push(Vec2::from_angle(way(9) - 0.18 - t * 4.1) * (118.0 - 58.0 * t));
    }
    let a = way(9) - 0.18 - 4.1;
    road.push(Vec2::from_angle(a.rem_euclid(TAU)) * 46.0);
    d.roads.push(road);
    d.put(Build::Keep, Vec2::new(0.0, -14.0), 0.0);
    // The bailey wall, open where the road comes in.
    let gate = Vec2::from_angle(a);
    for (n, along) in [(Vec2::X, Vec2::Y), (Vec2::Y, Vec2::X), (Vec2::NEG_X, Vec2::Y), (Vec2::NEG_Y, Vec2::X)] {
        if n.dot(gate) > 0.72 {
            let hole = along * along.dot(gate) * 38.0;
            for s in [-1.0f32, 1.0] {
                let (a, b) = (along * s * 33.0, hole + along * s * 5.5);
                if (a - b).dot(along) * s > 3.0 {
                    d.put(Build::Rampart { len: a.distance(b), h: 5.0 }, n * 37.0 + (a + b) * 0.5, facing(-n));
                }
            }
        } else {
            d.put(Build::Rampart { len: 66.0, h: 5.0 }, n * 37.0, facing(-n));
        }
    }
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        d.put(Build::Tall(Tall::RoundTower), Vec2::new(x, z) * 37.0, 0.0);
    }
    d.put(Build::Crates { n: 3 }, Vec2::new(-22.0, 6.0), 0.4);
    d.put(Build::Fire, Vec2::new(20.0, 4.0), 0.0);
    d.put(Build::Tent, Vec2::new(24.0, 10.0), 0.7);
    d.rows(Vec2::ZERO, 256.0);
    d.people(2, (2, 3), |_| false);
    d.home(Vec2::new(0.0, -22.0), (3, 5), true);
    d.home(Vec2::new(20.0, 18.0), (2, 4), true);
    d
}

/// Avenues meeting in squares, and what a country was run from.
fn capital(mut d: Draft, wanted: &[Side]) -> Draft {
    let row = Row { shop: 0.24, cafe: 0.12, pharmacy: 0.06, flats: 0.42, garage: 0.03, floors: (3, 6), brick: 0.3, lot: 0.03, gap: 0.08, ..PLAIN };
    let c = |d: &mut Draft, u: f32, v: f32| d.corner(u * 112.0, v * 108.0);
    let top: Vec<usize> = [-2.0f32, -1.0, 1.0, 2.0].iter().map(|u| c(&mut d, *u, -1.0)).collect();
    let mid: Vec<usize> = [-2.0f32, -1.0, 0.0, 1.0, 2.0].iter().map(|u| c(&mut d, *u, 0.0)).collect();
    let low: Vec<usize> = [-2.0f32, -1.0, 0.0, 1.0, 2.0].iter().map(|u| c(&mut d, *u, 1.0)).collect();
    for k in 0..4 {
        d.street(mid[k], mid[k + 1], true, None);
        d.street(low[k], low[k + 1], true, Some(row));
    }
    for k in 0..3 {
        d.street(top[k], top[k + 1], true, Some(row));
    }
    for (a, b) in [(top[0], mid[0]), (top[1], mid[1]), (top[2], mid[3]), (top[3], mid[4]), (mid[0], low[0]), (mid[1], low[1]), (mid[2], low[2]), (mid[3], low[3]), (mid[4], low[4])] {
        d.street(a, b, true, Some(row));
    }
    // The avenues cut across it all.
    for (a, b) in [(top[0], mid[1]), (top[3], mid[3]), (low[0], mid[1]), (low[4], mid[3]), (mid[2], low[1]), (mid[2], low[3])] {
        d.street(a, b, false, Some(row));
    }
    d.gate(wanted, Side::West, mid[0], Vec2::NEG_X);
    d.gate(wanted, Side::East, mid[4], Vec2::X);
    d.gate(wanted, Side::North, top[1], Vec2::NEG_Y);
    d.gate(wanted, Side::South, low[2], Vec2::Y);
    d.pave();
    // The palace looks down the mall.
    d.put(Build::Palace, Vec2::new(0.0, -64.0), PI);
    d.put(Build::Monument { kind: 1 }, Vec2::new(0.0, -34.0), 0.0);
    d.grove(Vec2::new(-46.0, -38.0), Vec2::new(16.0, 22.0), 0.3);
    d.grove(Vec2::new(46.0, -38.0), Vec2::new(16.0, 22.0), 0.3);
    // The ministries along the great avenue.
    for (u, v, side, of, w) in [(-56.0f32, 8.0f32, 1.0f32, Office::Police, 36.0f32), (56.0, 8.0, 1.0, Office::Civic, 36.0), (-168.0, 8.0, 1.0, Office::Hospital, 40.0), (168.0, 8.0, 1.0, Office::Barracks, 40.0), (-168.0, -8.0, -1.0, Office::School, 34.0), (168.0, -8.0, -1.0, Office::Civic, 34.0)] {
        for tries in 0..5 {
            if d.try_put(Build::Hall { w: w - tries as f32 * 4.0, d: 16.0, floors: 4, of }, Vec2::new(u, v), if side > 0.0 { 0.0 } else { PI }, 0.3) {
                break;
            }
        }
    }
    // The ground, out to the east.
    let at = Vec2::new(302.0, 40.0);
    d.put(Build::Green { w: 58.0, d: 88.0 }, at, 0.0);
    for (v, turn) in [(-50.0f32, PI), (50.0, 0.0)] {
        d.put(Build::Stand { len: 52.0, rows: 9 }, at + Vec2::new(0.0, v), turn);
    }
    for (u, turn) in [(-34.0f32, -PI * 0.5), (34.0, PI * 0.5)] {
        d.put(Build::Stand { len: 84.0, rows: 12 }, at + Vec2::new(u, 0.0), turn);
    }
    d.put(Build::Tall(Tall::ClockTower), Vec2::new(0.0, 60.0) + Vec2::new(17.0, -14.0), 0.0);
    d.rows(Vec2::ZERO, 270.0);
    d.people(2, (2, 4), |p| p.length() < 130.0);
    d.home(Vec2::new(0.0, -50.0), (3, 5), true);
    d.home(at, (3, 4), false);
    d
}

/// Two streets winding down a valley, and most of what was on them gone.
fn burnt(mut d: Draft, wanted: &[Side]) -> Draft {
    let row = Row { shop: 0.2, cafe: 0.1, pharmacy: 0.05, flats: 0.3, garage: 0.05, floors: (2, 4), brick: 0.8, burnt: 0.56, lot: 0.3, gap: 0.12 };
    let bend = |u: f32| 38.0 * (u / 95.0).sin();
    let up: Vec<usize> = (0..9).map(|k| -272.0 + k as f32 * 68.0).map(|u| d.corner(u, bend(u) - 24.0)).collect();
    let down: Vec<usize> = (0..9).map(|k| -272.0 + k as f32 * 68.0).map(|u| d.corner(u, bend(u) + 26.0)).collect();
    for k in 0..8 {
        d.street(up[k], up[k + 1], true, Some(row));
        d.street(down[k], down[k + 1], k % 2 == 0, Some(row));
    }
    // (The clock tower stands where the middle one would be.)
    for k in [0, 2, 6, 8] {
        d.street(up[k], down[k], false, None);
    }
    // Spurs up the valley sides.
    for (k, long) in [(1usize, 78.0f32), (4, 92.0), (7, 74.0)] {
        let a = d.corners[up[k]].at;
        let end = d.corner(a.x + 6.0, a.y - long);
        d.street(up[k], end, false, Some(row));
        let b = d.corners[down[k]].at;
        let end = d.corner(b.x - 8.0, b.y + long);
        d.street(down[k], end, false, Some(row));
    }
    d.gate(wanted, Side::West, up[0], Vec2::NEG_X);
    d.gate(wanted, Side::East, down[8], Vec2::X);
    d.gate(wanted, Side::North, up[5], Vec2::NEG_Y);
    d.gate(wanted, Side::South, down[3], Vec2::Y);
    d.pave();
    // What the fire left: a church tower, the hospital, a train that got no further.
    let line = 118.0;
    d.put(Build::Rails { len: 150.0 }, Vec2::new(-10.0, line + 16.0), 0.05);
    for (k, goods) in [false, false, true].into_iter().enumerate() {
        let u = -50.0 + k as f32 * 21.6;
        d.put(Build::Carriage { goods }, Vec2::new(u, line + 16.0 - (u + 10.0) * 0.05), 0.05);
    }
    d.try_put(Build::Church, Vec2::new(150.0, -98.0), PI, 0.5);
    d.try_put(Build::Hall { w: 38.0, d: 17.0, floors: 3, of: Office::Hospital }, Vec2::new(-130.0, -100.0), PI, 0.5);
    d.try_put(Build::Hall { w: 28.0, d: 14.0, floors: 2, of: Office::Police }, Vec2::new(100.0, 96.0), 0.0, 0.5);
    d.put(Build::Tall(Tall::ClockTower), Vec2::new(0.0, 1.0), 0.0);
    d.rows(Vec2::ZERO, 290.0);
    d.people(2, (2, 4), |_| false);
    d
}
