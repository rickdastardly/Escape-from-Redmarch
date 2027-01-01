//! Where online raids are: eleven stretches of the country, each with its own edge, ways in and ways
//! out. They're windows on the same world you walk about in on your own, so none of them needs
//! anything more of your computer than that does.
//!
//! What's where is in assets/map/raids.ron. Everything there is roughly where it says: it's put on
//! the nearest clear ground, and tests make sure there is some.

// (The server uses all of it, and the game some.)
#![cfg_attr(not(feature = "referee"), allow(dead_code))]

use super::rules::As;
use crate::{
    items::ItemId,
    region::{Build, REGION},
};
use bevy::prelude::*;
use serde::Deserialize;
use std::{collections::HashSet, sync::LazyLock};

/// How near you have to be to a way out, metres, and for how long, seconds.
pub const NEAR: f32 = 6.0;
const STAND: f32 = 8.0;
/// Of the ways out that are for you, about how many you're given: the furthest from where you came in.
const GIVEN: f32 = 0.6;

/// What it takes to get out by one.
#[derive(Deserialize, Clone, PartialEq, Debug)]
pub enum How {
    /// Always there.
    Open,
    /// Somebody's there this many times in a hundred, with green smoke if they are.
    Chance(u8),
    /// A driver, who wants this many notes and leaves a minute after the first of you's paid.
    Fare(u32),
    /// There's a switch to throw first, somewhere else.
    Switch(Vec2),
    /// Any one of these on you.
    Needs(Vec<ItemId>),
    /// No pack on your back.
    Light,
    /// In after this many minutes, and off again so many after that.
    Train { from: u8, stays: u8 },
}

impl How {
    /// It can be counted on: always there, for anybody, for nothing.
    pub fn sure(&self) -> bool {
        *self == How::Open
    }

    /// A few words on it, for the list.
    pub fn about(&self) -> String {
        match self {
            How::Open => "Always open".into(),
            How::Chance(_) => "Only if there's green smoke".into(),
            How::Fare(n) => format!("Costs {n} notes. Leaves a minute after the first of you pays"),
            How::Switch(_) => "Needs the power put on".into(),
            How::Needs(any) => format!("Needs {}", super::rules::either(any)),
            How::Light => "No pack on your back".into(),
            How::Train { from, .. } => format!("A train, some {from} minutes in"),
        }
    }
}

#[derive(Deserialize, Debug)]
pub struct Exit {
    pub name: String,
    pub at: Vec2,
    pub how: How,
    /// Only for these.
    #[serde(default)]
    pub who: Option<As>,
}

impl Exit {
    pub fn secs(&self) -> f32 {
        match self.how {
            How::Train { .. } => STAND * 2.0,
            _ => STAND,
        }
    }
}

/// Somewhere in it that people get sent to.
#[derive(Deserialize, Debug)]
pub struct Sight {
    pub name: String,
    pub at: Vec2,
}

/// How near one you have to be to have been there, and to have something happen there.
pub const THERE: f32 = 12.0;
pub const ROUND_IT: f32 = 130.0;

/// Somewhere to go on a raid.
#[derive(Deserialize, Debug)]
pub struct Ground {
    pub name: String,
    pub about: String,
    pub mins: u16,
    /// How many can be in it at once, and how many scavs there are about.
    pub most: u8,
    pub scavs: u8,
    pub edge: Vec<Vec2>,
    /// Ways in, all round it a little inside the edge.
    #[serde(skip)]
    pub ins: Vec<Vec2>,
    pub outs: Vec<Exit>,
    /// Where the traders send people. (What they've been told to do goes by the number: only ever add
    /// to the end.)
    pub sights: Vec<Sight>,
}

/// Every one of them. The server and the game go by the same list, by number.
pub static GROUNDS: LazyLock<Vec<Ground>> = LazyLock::new(|| {
    let mut all: Vec<Ground> = ron::from_str(include_str!("../../assets/map/raids.ron")).unwrap_or_else(|e| panic!("assets/map/raids.ron: {e}"));
    for g in &mut all {
        g.ins = g.all_round(g.most as usize + 2, 120.0).into_iter().map(clear).collect();
        for e in &mut g.outs {
            e.at = clear(e.at);
            if let How::Switch(s) = &mut e.how {
                *s = clear(*s);
            }
        }
        for s in &mut g.sights {
            s.at = clear(s.at);
        }
    }
    all
});

/// Whether there's nothing in the way of standing there. (A street's all right, and so's a square.)
fn is_clear(p: Vec2) -> bool {
    let street = |b: &Build| matches!(b, Build::Street { .. } | Build::Junction { .. } | Build::Circus { .. } | Build::CarPark { .. });
    let wet = REGION.lakes_near(p).iter().map(|l| &REGION.lakes[*l as usize]).any(|l| l.at.distance(p) < l.r * 1.35 + 6.0);
    // (All round it: a square only knows of what's in it.)
    !wet && [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|o| !REGION.sites_near(p + o * 4.0).any(|s| !street(&s.build) && s.covers(p, 3.5)))
}

/// The nearest clear ground to `p`.
fn clear(p: Vec2) -> Vec2 {
    (0..90).flat_map(|ring| (0..12).map(move |k| p + Vec2::from_angle(k as f32 / 12.0 * std::f32::consts::TAU + ring as f32) * ring as f32 * 2.0)).find(|q| is_clear(*q)).unwrap_or(p)
}

impl Ground {
    /// So many places evenly along the edge, and so far in from it.
    fn all_round(&self, many: usize, inside: f32) -> Vec<Vec2> {
        let (mid, _) = self.round();
        let sides: Vec<(Vec2, Vec2)> = (0..self.edge.len()).map(|i| (self.edge[i], self.edge[(i + 1) % self.edge.len()])).collect();
        let step = sides.iter().map(|(a, b)| a.distance(*b)).sum::<f32>() / many as f32;
        (0..many).map(|k| {
            let mut left = (k as f32 + 0.5) * step;
            let (a, b) = *sides.iter().find(|(a, b)| {
                let len = a.distance(*b);
                left -= len;
                left <= 0.0
            }).unwrap_or(&sides[0]);
            let p = b + (b - a).normalize_or(Vec2::X) * left.min(0.0);
            p + (mid - p).normalize_or(Vec2::X) * inside
        }).collect()
    }

    /// The middle of it, and how far the furthest corner is from there.
    pub fn round(&self) -> (Vec2, f32) {
        let lo = self.edge.iter().copied().fold(Vec2::MAX, Vec2::min);
        let hi = self.edge.iter().copied().fold(Vec2::MIN, Vec2::max);
        let mid = (lo + hi) * 0.5;
        (mid, self.edge.iter().map(|p| p.distance(mid)).fold(0.0, f32::max))
    }

    pub fn holds(&self, p: Vec2) -> bool {
        let n = self.edge.len();
        (0..n).filter(|i| {
            let (a, b) = (self.edge[*i], self.edge[(i + 1) % n]);
            (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x
        }).count() % 2 == 1
    }

    /// How far it is to the edge, whichever side of it you're on.
    pub fn to_edge(&self, p: Vec2) -> f32 {
        let n = self.edge.len();
        (0..n).map(|i| crate::region::off(self.edge[i], self.edge[(i + 1) % n], p)).fold(f32::MAX, f32::min)
    }

    /// Metres past the edge, 0 inside it.
    pub fn outside(&self, p: Vec2) -> f32 {
        if self.holds(p) { 0.0 } else { self.to_edge(p) }
    }

    /// The way out that `p` is standing at.
    pub fn at_exit(&self, p: Vec2) -> Option<usize> {
        self.outs.iter().position(|e| e.at.distance(p) < NEAR)
    }

    /// The sight something happened near, if it was near one.
    pub fn sight(&self, p: Vec2) -> Option<u8> {
        let (d, n) = self.sights.iter().enumerate().map(|(n, s)| (s.at.distance(p), n as u8)).min_by(|a, b| a.0.total_cmp(&b.0))?;
        (d < ROUND_IT).then_some(n)
    }

    pub fn switch(&self, n: usize) -> Option<Vec2> {
        if let How::Switch(s) = self.outs[n].how { Some(s) } else { None }
    }

    pub fn way_in(&self, n: u8) -> Vec2 {
        self.ins[n as usize % self.ins.len()]
    }

    /// Whether whoever came in there can go by that one. You're sent across the map: it's the far
    /// ones that are yours, and always a couple that can be counted on.
    pub fn takes(&self, n: usize, is: As, from: u8) -> bool {
        // (Everybody's heard when the train is.)
        if matches!(self.outs[n].how, How::Train { .. }) {
            return is == As::Yourself;
        }
        let at = self.way_in(from);
        let mut mine: Vec<usize> = (0..self.outs.len()).filter(|i| self.outs[*i].who.is_none_or(|w| w == is)).collect();
        // (Scavs know nobody with a car, and have no business with trains.)
        if is == As::Scav {
            mine.retain(|i| self.outs[*i].who.is_some() || matches!(self.outs[*i].how, How::Open | How::Light));
        }
        mine.sort_by(|a, b| self.outs[*b].at.distance(at).total_cmp(&self.outs[*a].at.distance(at)));
        let some = ((mine.len() as f32 * GIVEN).ceil() as usize).max(3);
        let sure: HashSet<usize> = mine.iter().copied().filter(|i| self.outs[*i].how.sure()).take(2).collect();
        mine.iter().position(|i| *i == n).is_some_and(|place| place < some || sure.contains(&n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_map_can_be_got_into_and_out_of() {
        assert!(GROUNDS.len() >= 11);
        for g in GROUNDS.iter() {
            let (mid, r) = g.round();
            println!("{}: {:.0} m to its furthest corner, {} in, {} out", g.name, r, g.ins.len(), g.outs.len());
            assert!((700.0..1500.0).contains(&r), "{} is {r} m", g.name);
            assert!((mid.abs().max_element() + r) < crate::terrain::HALF + 300.0, "{} runs off the map", g.name);
            assert!(g.edge.iter().all(|p| p.abs().max_element() < crate::terrain::HALF - 60.0), "{} has a corner off the map", g.name);
            assert!(g.ins.len() >= g.most as usize && g.outs.len() >= 8, "{}", g.name);
            // Several sorts of way out, not one sort several times.
            let sorts: HashSet<_> = g.outs.iter().map(|e| std::mem::discriminant(&e.how)).collect();
            assert!(sorts.len() >= 5, "{} has {} sorts", g.name, sorts.len());
            let names: HashSet<_> = g.outs.iter().map(|e| &e.name).collect();
            assert_eq!(names.len(), g.outs.len());
            let points = g.outs.iter().map(|e| (e.name.as_str(), e.at)).chain((0..g.outs.len()).filter_map(|n| Some(("a switch", g.switch(n)?)))).chain(g.ins.iter().map(|p| ("a way in", *p)));
            for (what, p) in points {
                assert!(g.holds(p) && g.to_edge(p) > 8.0, "{}: {what} at {p} is past the edge", g.name);
                assert!(is_clear(p), "{}: {what} at {p} is in something", g.name);
            }
            for (i, a) in g.outs.iter().enumerate() {
                assert!(g.outs[..i].iter().all(|b| b.at.distance(a.at) > 150.0), "{}: {} is by another", g.name, a.name);
            }
            for (i, a) in g.ins.iter().enumerate() {
                assert!(g.ins[..i].iter().all(|b| b.distance(*a) > 120.0), "{}: two ways in by {a}", g.name);
            }
        }
    }

    #[test]
    fn whoever_comes_in_anywhere_has_somewhere_far_off_to_go() {
        for g in GROUNDS.iter() {
            for from in 0..g.ins.len() as u8 {
                for is in [As::Yourself, As::Scav] {
                    let mine: Vec<&Exit> = (0..g.outs.len()).filter(|n| g.takes(*n, is, from)).map(|n| &g.outs[n]).filter(|e| !matches!(e.how, How::Train { .. })).collect();
                    assert!(mine.len() >= 3 && mine.iter().filter(|e| e.how.sure()).count() >= 2, "{} from {from} as {is:?}: {mine:?}", g.name);
                    let near = mine.iter().map(|e| e.at.distance(g.way_in(from))).fold(f32::MAX, f32::min);
                    assert!(near > 250.0, "{} from {from}: one's only {near} m off", g.name);
                }
            }
        }
    }

    /// Where people are sent is in it, not in the water or a wall, and nowhere near the next one.
    #[test]
    fn theres_somewhere_to_be_sent_in_every_one() {
        for g in GROUNDS.iter() {
            assert!(g.sights.len() >= 8, "{}", g.name);
            for (n, s) in g.sights.iter().enumerate() {
                assert!(g.holds(s.at) && g.to_edge(s.at) > 30.0, "{}: {} is past the edge", g.name, s.name);
                assert!(is_clear(s.at), "{}: {} is in something", g.name, s.name);
                assert_eq!(g.sight(s.at), Some(n as u8));
                assert!(g.sights[..n].iter().all(|b| b.name != s.name && b.at.distance(s.at) > 30.0), "{}: {}", g.name, s.name);
            }
        }
    }

    /// `cargo test ground_pictures -- --ignored`: each of them from above, in /tmp/raid-<n>.ppm.
    #[test]
    #[ignore]
    fn ground_pictures() {
        const N: usize = 1000;
        for (n, g) in GROUNDS.iter().enumerate() {
            let (mid, r) = g.round();
            let m = (r + 100.0) * 2.0 / N as f32;
            let mut px = vec![[70u8, 84, 60]; N * N];
            for j in 0..N {
                for i in 0..N {
                    let p = mid + (Vec2::new(i as f32, j as f32) + 0.5 - N as f32 * 0.5) * m;
                    let c = &mut px[j * N + i];
                    if REGION.lakes_near(p).iter().any(|l| REGION.lakes[*l as usize].at.distance(p) < REGION.lakes[*l as usize].r) {
                        *c = [70, 110, 150];
                    }
                    if REGION.road_dist(p) < 0.5 {
                        *c = [235, 225, 200];
                    }
                    for s in REGION.sites_near(p).filter(|s| s.covers(p, 0.0)) {
                        *c = if s.plan().is_some() { [40, 30, 25] } else if matches!(s.build, Build::Rails { .. }) { [200, 60, 200] } else if matches!(s.build, Build::Rampart { .. } | Build::Palisade { .. }) { [250, 120, 0] } else { [165, 160, 150] };
                    }
                    if !g.holds(p) {
                        *c = c.map(|v| v / 2);
                    }
                    if ((p.x + 1e5) % 500.0 < m) || ((p.y + 1e5) % 500.0 < m) {
                        *c = c.map(|v| v.saturating_add(25));
                    }
                }
            }
            let mut dot = |p: Vec2, size: i32, c: [u8; 3]| {
                let q = (p - mid) / m + N as f32 * 0.5;
                for (a, b) in (-size..=size).flat_map(|a| (-size..=size).map(move |b| (a, b))) {
                    if let Some(x) = px.get_mut(((q.y as i32 + b) * N as i32 + q.x as i32 + a).max(0) as usize) {
                        *x = c;
                    }
                }
            };
            for h in REGION.homes.iter() {
                if g.holds(h.at) {
                    dot(h.at, 2, [230, 40, 30]);
                }
            }
            g.ins.iter().for_each(|p| dot(*p, 4, [60, 200, 255]));
            for (k, e) in g.outs.iter().enumerate() {
                dot(e.at, 5, if e.how.sure() { [0, 255, 0] } else if e.who.is_some() { [255, 255, 0] } else { [150, 230, 60] });
                if let Some(s) = g.switch(k) {
                    dot(s, 3, [255, 255, 255]);
                }
            }
            let mut out = format!("P6 {N} {N} 255\n").into_bytes();
            out.extend(px.iter().flatten());
            std::fs::write(format!("/tmp/raid-{n}.ppm"), out).unwrap();
        }
    }
}
