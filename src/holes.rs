//! What the war left in the roads: potholes where the wheels run, and craters where mortars came
//! down. The road's level between them. They're part of the ground itself (terrain.rs), so boots
//! and wheels drop into them, and the ground's shader draws the broken edges.

use crate::{
    carpentry::chance,
    region::{Build, REGION, Way},
    terrain::{HALF, smoothstep},
};
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dug {
    /// Worn through by wheels and frost: shallow and flat-bottomed, with a sharp edge.
    Pot = 1,
    /// Blown out by a mortar: a bowl with a lip of earth round it.
    Mortar = 2,
}

#[derive(Clone, Copy, Debug)]
pub struct Hole {
    pub at: Vec2,
    pub r: f32,
    pub deep: f32,
    pub kind: Dug,
    /// 0 to 15: how its edge wanders, and whether rain stands in it.
    pub seed: u8,
}

impl Hole {
    /// How far out it still shows, for each metre of its size: cracks round a pothole, and earth
    /// thrown out of a crater.
    pub fn shows(&self) -> f32 {
        self.r * if self.kind == Dug::Pot { 2.0 } else { 2.6 }
    }

    /// How far out `p` is: 1 at the edge, which isn't quite round. (The shader has the same sums.)
    pub fn out(&self, p: Vec2) -> f32 {
        let (q, s) = (p - self.at, self.seed as f32);
        let a = q.y.atan2(q.x);
        q.length() / self.r / (1.0 + 0.13 * (2.0 * a + s * 1.7).sin() + 0.10 * (3.0 * a + s * 2.9).sin() + 0.05 * (7.0 * a + s).sin())
    }

    /// What it does to the height of the ground.
    fn cut(&self, p: Vec2) -> f32 {
        if p.distance_squared(self.at) > self.shows().powi(2) {
            return 0.0;
        }
        let d = self.out(p);
        match self.kind {
            Dug::Pot => -self.deep * (1.0 - smoothstep(0.62, 1.0, d)),
            Dug::Mortar => {
                let bowl = (1.0 - (d / 1.05).powi(2)).max(0.0);
                let lip = smoothstep(0.8, 1.1, d) * (1.0 - smoothstep(1.12, 1.9, d));
                self.deep * (0.22 * lip - bowl * (2.0 - bowl).sqrt())
            }
        }
    }
}

/// All of them, by which square of the map they show in.
pub struct Holes {
    all: Vec<Hole>,
    squares: Vec<Vec<u16>>,
}

const SQUARE: f32 = 64.0;
const SQUARES: usize = (HALF * 2.0 / SQUARE) as usize;

/// So far apart that no two are ever in the same piece of ground (terrain.rs `square`).
fn apart(a: &Hole, b: &Hole) -> f32 {
    a.shows() + b.shows() + if a.kind == b.kind && a.kind == Dug::Mortar { 6.0 } else { 3.0 }
}

impl Holes {
    pub fn none() -> Self {
        Self { all: Vec::new(), squares: vec![Vec::new(); SQUARES * SQUARES] }
    }

    fn square(p: Vec2) -> usize {
        let g = ((p + HALF) / SQUARE).clamp(Vec2::ZERO, Vec2::splat(SQUARES as f32 - 1.0));
        g.y as usize * SQUARES + g.x as usize
    }

    /// Put one there, unless there's one too near.
    fn dig(&mut self, h: Hole) {
        let e = 14.0;
        let near = [Vec2::new(-e, -e), Vec2::new(e, -e), Vec2::new(-e, e), Vec2::new(e, e)].map(|o| Self::square(h.at + o));
        if near.iter().flat_map(|s| &self.squares[*s]).any(|i| self.all[*i as usize].at.distance(h.at) < apart(&self.all[*i as usize], &h)) {
            return;
        }
        let n = self.all.len() as u16;
        self.all.push(h);
        let e = h.shows();
        let mut into = [Vec2::new(-e, -e), Vec2::new(e, -e), Vec2::new(-e, e), Vec2::new(e, e)].map(|o| Self::square(h.at + o));
        into.sort();
        for (i, s) in into.iter().enumerate() {
            if i == 0 || into[i - 1] != *s {
                self.squares[*s].push(n);
            }
        }
    }

    /// Every road and street on the map, looked over. `dry` says whether a spot's clear of water.
    pub fn make(dry: impl Fn(Vec2) -> bool) -> Self {
        let r = &*REGION;
        let mut all = Self::none();
        // Whether there's room: no house there, and nothing parked.
        let clear = |p: Vec2, room: f32| !r.sites_near(p).any(|s| !matches!(s.build, Build::Street { .. } | Build::Circus { .. } | Build::Junction { .. }) && s.covers(p, room)) && !crate::drive::stands_near(p, room + 4.0);
        // The craters first, in the stretches that were fought over. There's always a way round.
        for (n, road) in r.roads.iter().enumerate().filter(|(_, w)| w.way == Way::Tarmac) {
            along(&road.points, 9.0, |k, walked, at, side| {
                let roll = |i: u32| chance(k as u32 * 8 + i, 900 + n as u32);
                let fought = chance((walked / 330.0) as u32, 300 + n as u32);
                if fought < 0.62 || roll(0) > 0.17 {
                    return;
                }
                // Half of them on the road, the rest on its verges.
                let across = if roll(1) < 0.5 { 0.9 + 1.6 * roll(2) } else { 4.0 + 3.0 * roll(2) } * if roll(3) < 0.5 { -1.0 } else { 1.0 };
                let h = Hole { at: at + side * across, r: 0.85 + 0.75 * roll(4) * roll(5), deep: 0.0, kind: Dug::Mortar, seed: (roll(6) * 15.0) as u8 };
                let h = Hole { deep: h.r * 0.24, ..h };
                if r.levelled(h.at) < 0.05 && dry(h.at) && clear(h.at, h.r * 1.8) {
                    all.dig(h);
                }
            });
        }
        // Potholes come in runs, where the road was laid badly.
        let mut pots = |points: &[Vec2], n: u32, share: f32, half: f32| {
            along(points, 4.0, |k, walked, at, side| {
                let roll = |i: u32| chance(k as u32 * 8 + i, 7000 + n);
                let worn = chance((walked / 70.0) as u32, 5000 + n);
                if roll(0) > share * (0.15 + 1.7 * worn * worn) {
                    return;
                }
                // Mostly where the wheels go.
                let across = (0.5 + (half - 0.8) * roll(1).sqrt()) * if roll(2) < 0.5 { -1.0 } else { 1.0 };
                let r = 0.26 + 0.34 * roll(3) * roll(4).sqrt();
                let h = Hole { at: at + side * across, r, deep: 0.035 + 0.05 * roll(5) * r / 0.5, kind: Dug::Pot, seed: (roll(6) * 15.0) as u8 };
                if clear(h.at, 0.5) {
                    all.dig(h);
                }
            });
        };
        for (n, road) in r.roads.iter().enumerate().filter(|(_, w)| w.way == Way::Tarmac) {
            pots(&road.points, n as u32, 0.16, road.way.half());
        }
        for (n, s) in r.sites.iter().enumerate() {
            if let Build::Street { len, .. } = s.build {
                pots(&[s.spot(Vec2::new(-len * 0.5, 0.0)), s.spot(Vec2::new(len * 0.5, 0.0))], 1000 + n as u32, 0.13, crate::street::ROAD_HALF - 0.4);
            }
        }
        all
    }

    pub fn near(&self, p: Vec2) -> impl Iterator<Item = &Hole> {
        self.squares[Self::square(p)].iter().map(|i| &self.all[*i as usize])
    }

    /// What they do to the ground's height at `p`.
    pub fn cut(&self, p: Vec2) -> f32 {
        self.near(p).map(|h| h.cut(p)).sum()
    }

    /// The one you'd be standing in at `p`.
    pub fn at(&self, p: Vec2) -> Option<&Hole> {
        self.near(p).find(|h| p.distance_squared(h.at) < h.r * h.r * 2.0 && h.out(p) < 1.0)
    }

    pub fn all(&self) -> &[Hole] {
        &self.all
    }
}

/// Every `each` metres along a line: how many so far, how far along, where, and which way is right.
fn along(points: &[Vec2], each: f32, mut f: impl FnMut(usize, f32, Vec2, Vec2)) {
    let (mut walked, mut n) = (0.0, 0);
    for s in points.windows(2) {
        let long = s[0].distance(s[1]);
        let side = (s[1] - s[0]).normalize_or_zero().perp();
        while (n as f32 + 0.5) * each < walked + long {
            let d = (n as f32 + 0.5) * each;
            f(n, d, s[0] + (s[1] - s[0]) * ((d - walked) / long.max(1e-3)), side);
            n += 1;
        }
        walked += long;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roads_have_holes_but_always_a_way_round() {
        let t = crate::terrain::Terrain::generate(crate::terrain::SEED);
        let all = t.holes.all();
        let mortars = all.iter().filter(|h| h.kind == Dug::Mortar).count();
        println!("{} potholes, {mortars} craters", all.len() - mortars);
        assert!((250..4000).contains(&mortars) && all.len() - mortars > 1500 && all.len() < u16::MAX as usize);
        for h in all.iter().filter(|h| h.kind == Dug::Mortar) {
            let Some((road, off)) = REGION.road(h.at) else { continue };
            // A truck's width is left on one side of it, counting a wheel on the verge.
            assert!(road.way.half() + off - h.r * 1.1 > 1.9, "no way round the crater at {:.0}", h.at);
        }
        // Where to stand to look at some of them.
        for h in all.iter().filter(|h| REGION.road(h.at).is_some()).step_by(137) {
            let from = h.at + Vec2::new(3.0, 5.0);
            println!("HOLE {:?} {:.1} m, {} by {:.1},{:.1},0.54", h.kind, h.r * 2.0, all.iter().filter(|q| q.at.distance(h.at) < 40.0).count(), from.x, from.y);
        }
        for h in all {
            // (Against the lie of the land there: a verge may slope by more than the hole's deep.)
            assert!(t.holes.cut(h.at) < -0.9 * h.deep, "the hole at {:.1} isn't one", h.at);
        }
    }
}
