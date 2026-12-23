//! Ways on foot: round corners, through doors and gaps. The ground is looked at in small squares,
//! each worked out once, when somebody first needs it, and forgotten when something solid near it
//! comes or goes.

use crate::{physics::Colliders, terrain::Terrain};
use bevy::prelude::*;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};

/// The side of a square. Small enough that a doorway always has one with room to stand in it.
const CELL: f32 = 0.4;
/// Half the width that has to be clear. (Shoulders brush past the rest.)
const ROOM: f32 = 0.24;
/// Squares looked at for one route before settling for the nearest it could get.
const MOST: usize = 2_600;
/// New squares looked at in one frame. A long way through somewhere new takes a few frames.
const FRESH: u32 = 260;

type Cell = (i32, i32);

fn cell(p: Vec3) -> Cell {
    ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32)
}

fn middle(c: Cell) -> Vec2 {
    Vec2::new(c.0 as f32 + 0.5, c.1 as f32 + 0.5) * CELL
}

#[derive(Resource, Default)]
pub struct Nav {
    /// How high the ground is where there's room to stand.
    cells: HashMap<Cell, Option<f32>>,
    /// How far through the changes to `Colliders` this has got.
    seen: usize,
    /// One route a frame, so nobody notices.
    spent: bool,
    fresh: u32,
}

/// A way somewhere, and how far along it somebody is.
#[derive(Default, Clone, Debug)]
pub struct Route {
    goal: Vec3,
    points: Vec<Vec2>,
    next: usize,
    /// It gets all the way there.
    pub whole: bool,
    /// Seconds until it's worth looking again.
    again: f32,
}

impl Nav {
    /// Forget the squares round anything that's come or gone.
    pub fn refresh(&mut self, colliders: &Colliders) {
        (self.spent, self.fresh) = (false, 0);
        let (news, now) = colliders.changes(self.seen);
        self.seen = now;
        let Some(news) = news.filter(|_| self.cells.len() < 150_000) else {
            self.cells.clear();
            return;
        };
        let spread = |(lo, hi): &(Vec2, Vec2)| (cell(Vec3::new(lo.x - 0.6, 0.0, lo.y - 0.6)), cell(Vec3::new(hi.x + 0.6, 0.0, hi.y + 0.6)));
        if news.len() < 200 {
            for (a, b) in news.iter().map(spread) {
                for x in a.0..=b.0 {
                    for z in a.1..=b.1 {
                        self.cells.remove(&(x, z));
                    }
                }
            }
        } else {
            // A whole street's gone up at once: whatever's in the same sixteen cells as any of it.
            let mut squares = bevy::platform::collections::HashSet::new();
            for (a, b) in news.iter().map(spread) {
                for x in a.0 >> 4..=b.0 >> 4 {
                    for z in a.1 >> 4..=b.1 >> 4 {
                        squares.insert((x, z));
                    }
                }
            }
            self.cells.retain(|c, _| !squares.contains(&(c.0 >> 4, c.1 >> 4)));
        }
    }

    fn ground(&mut self, c: Cell, w: (&Colliders, &Terrain)) -> Option<f32> {
        *self.cells.entry(c).or_insert_with(|| {
            self.fresh += 1;
            let (colliders, terrain) = w;
            let m = middle(c);
            let h = terrain.height(m.x, m.y);
            if !terrain.in_play_area(m.x, m.y) || h < terrain.water_at(m.x, m.y) - 0.6 {
                return None;
            }
            let p = Vec3::new(m.x, h, m.y);
            let p = p.with_y(colliders.floor_under(p, 0.2, 0.6).map_or(h, |f| f.max(h)));
            colliders.room_at(p, ROOM, 1.7).then_some(p.y)
        })
    }

    /// Whether you could walk straight there.
    pub fn straight(&mut self, from: Vec3, to: Vec3, w: (&Colliders, &Terrain)) -> bool {
        let way = (to - from).with_y(0.0);
        let n = (way.length() / (CELL * 0.8)).ceil() as i32;
        // (Where they stand now, and the very end, may be a tight squeeze.)
        let mut last = from.y;
        (1..n).all(|i| {
            let h = self.ground(cell(from + way * (i as f32 / n as f32)), w);
            let ok = h.is_some_and(|h| (h - last).abs() < 0.6);
            last = h.unwrap_or(last);
            ok
        })
    }

    /// The shortest way there, or as near as it can get. None: not worked out yet, ask again next
    /// frame.
    fn route(&mut self, from: Vec3, to: Vec3, w: (&Colliders, &Terrain)) -> Option<Route> {
        self.spent = true;
        let (a, b) = (cell(from), cell(to));
        // A bit more than straight-line distance: it goes for the goal rather than exploring.
        let left = |c: Cell| {
            let (x, z) = ((c.0 - b.0).abs(), (c.1 - b.1).abs());
            (x.max(z) * 10 + x.min(z) * 4) * 5 / 4
        };
        let mut best: HashMap<Cell, (i32, Cell)> = HashMap::from([(a, (0, a))]);
        let mut open = BinaryHeap::from([Reverse((left(a), 0, a))]);
        let mut near = (left(a), a);
        let mut looked = 0;
        while let Some(Reverse((_, cost, c))) = open.pop() {
            if best[&c].0 < cost {
                continue;
            }
            if left(c) < near.0 {
                near = (left(c), c);
            }
            if self.fresh > FRESH {
                return None;
            }
            looked += 1;
            if left(c) <= 12 || looked > MOST {
                break;
            }
            let here = if c == a { Some(from.y) } else { self.ground(c, w) };
            let Some(here) = here else { continue };
            let mut free = [false; 4];
            for (i, d) in [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)].into_iter().enumerate() {
                // Not cutting a corner between two things that touch.
                if i >= 4 && !(free[i - 4] && free[(i - 3) % 4]) {
                    continue;
                }
                let to = (c.0 + d.0, c.1 + d.1);
                let Some(h) = self.ground(to, w) else { continue };
                if (h - here).abs() > 0.6 {
                    continue;
                }
                if i < 4 {
                    free[i] = true;
                }
                let sum = cost + if i < 4 { 10 } else { 14 };
                if best.get(&to).is_none_or(|b| sum < b.0) {
                    best.insert(to, (sum, c));
                    open.push(Reverse((sum + left(to), sum, to)));
                }
            }
        }
        let mut line = vec![near.1];
        while line[line.len() - 1] != a {
            line.push(best[&line[line.len() - 1]].1);
        }
        line.reverse();
        // Pull it tight: from each point, straight to the furthest one there's a clear walk to.
        let mut points = Vec::new();
        let mut i = 0;
        let mut at = from;
        while i + 1 < line.len() {
            let mut j = i + 1;
            let mut hop = 16;
            while hop > 0 {
                let far = (j + hop).min(line.len() - 1);
                let m = middle(line[far]);
                if far > j && self.straight(at, Vec3::new(m.x, at.y, m.y), w) {
                    j = far;
                } else {
                    hop /= 2;
                }
            }
            let m = middle(line[j]);
            at = Vec3::new(m.x, self.ground(line[j], w).unwrap_or(at.y), m.y);
            points.push(m);
            i = j;
        }
        Some(Route { goal: to, points, next: 0, whole: left(near.1) <= 12, again: 5.0 })
    }
}

impl Route {
    /// As near as they can get, and it isn't there.
    pub fn no_further(&self) -> bool {
        !self.whole && self.again > 0.0 && self.next >= self.points.len()
    }

    /// Which way to walk now to get to `goal`. None: straight at it is as good as anything.
    pub fn steer(&mut self, pos: Vec3, goal: Vec3, dt: f32, nav: &mut Nav, w: (&Colliders, &Terrain)) -> Option<Vec3> {
        self.again -= dt;
        let moved = self.goal.with_y(0.0).distance(goal.with_y(0.0)) > 1.5;
        if moved || self.again <= 0.0 {
            if nav.straight(pos, goal, w) {
                *self = Route { goal, whole: true, again: 0.8, ..default() };
            } else if !nav.spent
                && let Some(way) = nav.route(pos, goal, w)
            {
                *self = way;
            }
        }
        while let Some(p) = self.points.get(self.next) {
            let to = Vec3::new(p.x - pos.x, 0.0, p.y - pos.z);
            if to.length() > 0.35 {
                return Some(to.normalize());
            }
            self.next += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> (Colliders, Terrain) {
        (Colliders::read_back(include_str!("../tests/market_row.txt")), Terrain::generate(crate::terrain::SEED))
    }

    /// From the road into every shop on Market Row that has a way in, and nowhere through a wall.
    #[test]
    fn into_the_shops() {
        let (c, t) = row();
        let mut nav = Nav::default();
        let from = Vec3::new(-10.0, t.height(-10.0, 97.0), 97.0);
        let (mut inside, mut slowest) = (0, 0.0f32);
        let mut all = String::new();
        for z in [84.0, 86.0, 108.0, 110.0] {
            for x in (-52..32).step_by(6) {
                let to = Vec3::new(x as f32, t.height(x as f32, z), z);
                let (mut frames, mut ms) = (0, 0.0f32);
                let r = loop {
                    let t0 = std::time::Instant::now();
                    nav.refresh(&c);
                    let r = nav.route(from, to, (&c, &t));
                    ms = ms.max(t0.elapsed().as_secs_f32() * 1000.0);
                    frames += 1;
                    if let Some(r) = r {
                        break r;
                    }
                };
                slowest = slowest.max(ms);
                inside += r.whole as u32;
                all += &format!("{x},{z}: {} {} points {ms:.1} ms, {frames} frames\n", r.whole, r.points.len());
                let mut at = from;
                for p in &r.points {
                    let p = Vec3::new(p.x, at.y, p.y);
                    assert!(nav.straight(at, p, (&c, &t)), "to {to}: {at} to {p}");
                    at = p.with_y(nav.ground(cell(p), (&c, &t)).unwrap());
                }
            }
        }
        println!("{all}{inside} of 56, slowest {slowest:.1} ms");
        assert!(inside > 25, "{all}");
    }
}
