//! Villages and hamlets: rows of buildings from the Market Row kit (cottages, a village shop,
//! sometimes a garage) facing each other across a lane, each on a level shelf cut into the
//! hillside, with a dirt track back towards the clearing.
//!
//! Ashcombe is laid out by hand. The others come from `generate`, which lays a village out from
//! a `Spec` (a seed, where it stands, which way and how far its lane runs), so the hundreds of
//! villages Redmarch needs can be placed without drawing each one. The same seed always gives
//! the same village. The buildings themselves are put up by `street::spawn_street`, which owns
//! the kit.

use bevy::prelude::*;
use std::sync::LazyLock;

/// The level shelf eases back into the hillside over this many metres.
const FADE: f32 = 16.0;
pub const LANE_HALF: f32 = 2.2;
/// Front garden between the lane's edge and a cottage's front wall.
pub const GARDEN: f32 = 3.2;
/// A building's footprint behind its front wall, with a metre and a half of back yard.
const FOOTPRINT: f32 = crate::street::DEPTH + 1.5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Use {
    Cottage,
    Shop,
    Garage,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cottage {
    /// Where along the lane (0 its first end, 1 its last) and on which side.
    pub along: f32,
    pub north: bool,
    pub w: f32,
    pub floors: u8,
    pub brick: bool,
    pub kind: Use,
}

const fn c(along: f32, north: bool, w: f32, floors: u8, brick: bool, kind: Use) -> Cottage {
    Cottage { along, north, w, floors, brick, kind }
}

#[derive(PartialEq, Debug)]
pub struct Village {
    pub name: &'static str,
    pub centre: Vec2,
    /// Radius of the level shelf.
    pub r: f32,
    /// The lane through the village: two or more points.
    pub lane: Vec<Vec2>,
    /// The track from one end of the lane out towards the clearing.
    pub track: Vec<Vec2>,
    pub cottages: Vec<Cottage>,
}

/// Every village in Hollow Pines.
pub static VILLAGES: LazyLock<Vec<Village>> = LazyLock::new(|| vec![ashcombe(), generate(&THORNBY)]);

fn ashcombe() -> Village {
    Village {
        name: "ASHCOMBE",
        centre: Vec2::new(-108.0, -22.0),
        r: 30.0,
        lane: vec![Vec2::new(-134.0, -30.0), Vec2::new(-82.0, -13.0)],
        track: vec![Vec2::new(-82.0, -13.0), Vec2::new(-62.0, -8.5), Vec2::new(-40.0, -3.0), Vec2::new(-18.0, 1.0)],
        cottages: vec![
            c(0.16, true, 8.0, 2, true, Use::Cottage),
            c(0.47, true, 9.0, 1, false, Use::Shop),
            c(0.80, true, 8.5, 2, false, Use::Cottage),
            c(0.24, false, 8.5, 1, true, Use::Cottage),
            c(0.56, false, 9.0, 2, true, Use::Cottage),
            c(0.86, false, 7.5, 1, false, Use::Cottage),
        ],
    }
}

/// What `generate` needs to lay a village out.
pub struct Spec {
    pub name: &'static str,
    pub seed: u64,
    pub centre: Vec2,
    /// Which way the lane runs, in radians from east (+X) towards south (+Z).
    pub heading: f32,
    pub length: f32,
    /// How far the lane turns at the village centre, in radians.
    pub bend: f32,
    /// Where the track out goes after leaving the lane's nearer end.
    pub track: &'static [Vec2],
}

/// A hamlet east of the shelter, on the rise towards the eastern hills.
pub const THORNBY: Spec = Spec {
    name: "THORNBY",
    seed: 0x7_4027_b1e5,
    centre: Vec2::new(122.0, 34.0),
    heading: 0.1,
    length: 56.0,
    bend: 0.32,
    track: &[Vec2::new(74.0, 26.0), Vec2::new(50.0, 14.0), Vec2::new(26.0, 3.0)],
};

/// SplitMix64: small, fast and the same everywhere, so a seed means the same village on every
/// machine and in every version of the `rand` crate.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

/// Lay a village out from its spec: a lane with a bend at the centre, buildings down both
/// sides wherever they fit (clear of the lane, the track and each other), the one nearest the
/// middle made the village shop, and in bigger places a garage at one end.
pub fn generate(s: &Spec) -> Village {
    let mut rng = Rng(s.seed);
    let dir = |a: f32| Vec2::new(a.cos(), a.sin());
    let half = s.length * 0.5;
    let lane = vec![s.centre - dir(s.heading - s.bend * 0.5) * half, s.centre, s.centre + dir(s.heading + s.bend * 0.5) * half];
    // The track leaves from whichever end of the lane is nearer where it is going.
    let first = s.track.first().copied().unwrap_or(s.centre);
    let end = if lane[0].distance(first) <= lane[2].distance(first) { lane[0] } else { lane[2] };
    let mut track = vec![end];
    track.extend_from_slice(s.track);
    let mut v = Village { name: s.name, centre: s.centre, r: 0.0, lane, track, cottages: Vec::new() };
    let total = v.lane_length();
    for north in [true, false] {
        let mut at = rng.range(2.0, 6.0);
        loop {
            let w = rng.range(7.0, 9.5);
            if at + w > total - 2.0 {
                break;
            }
            let c = Cottage { along: (at + w * 0.5) / total, north, w, floors: if rng.f() < 0.55 { 2 } else { 1 }, brick: rng.f() < 0.65, kind: Use::Cottage };
            if v.fits(&c) {
                v.cottages.push(c);
                at += w + rng.range(2.5, 6.0);
            } else {
                at += 1.5;
            }
        }
    }
    let mid = (0..v.cottages.len()).min_by(|&a, &b| (v.cottages[a].along - 0.5).abs().total_cmp(&(v.cottages[b].along - 0.5).abs()));
    if let Some(i) = mid {
        v.cottages[i].kind = Use::Shop;
        if v.cottages.len() >= 6 {
            let side = !v.cottages[i].north;
            let far = (0..v.cottages.len()).filter(|&j| v.cottages[j].north == side).max_by(|&a, &b| (v.cottages[a].along - 0.5).abs().total_cmp(&(v.cottages[b].along - 0.5).abs()));
            if let Some(j) = far {
                v.cottages[j].kind = Use::Garage;
                v.cottages[j].floors = 1;
            }
        }
    }
    // The shelf takes in every building, garden and yard, and both ends of the lane.
    let corners = v.cottages.iter().flat_map(|c| v.corners(c, 0.0)).collect::<Vec<_>>();
    let reach = corners.iter().chain(&[v.lane[0], v.lane[2]]).map(|p| p.distance(v.centre)).fold(0.0, f32::max);
    v.r = reach + 1.5;
    v
}

/// Walk `t` (0..1) of the way along a polyline: the point there and the direction it runs.
pub fn along(pts: &[Vec2], t: f32) -> (Vec2, Vec2) {
    let total: f32 = pts.windows(2).map(|s| s[0].distance(s[1])).sum();
    let mut left = t.clamp(0.0, 1.0) * total;
    let last = pts.len() - 2;
    for (i, s) in pts.windows(2).enumerate() {
        let len = s[0].distance(s[1]);
        if left <= len || i == last {
            let d = (s[1] - s[0]) / len;
            return (s[0] + d * left.min(len), d);
        }
        left -= len;
    }
    (pts[0], Vec2::X)
}

fn polyline_dist(pts: &[Vec2], q: Vec2) -> f32 {
    pts.windows(2)
        .map(|s| {
            let (a, b) = (s[0], s[1]);
            let t = ((q - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            q.distance(a + (b - a) * t)
        })
        .fold(f32::MAX, f32::min)
}

impl Village {
    fn lane_length(&self) -> f32 {
        self.lane.windows(2).map(|s| s[0].distance(s[1])).sum()
    }

    /// A cottage's front-wall centre and its facing: the yaw that turns a building's local +Z
    /// (into the building, as in `street::building`) away from the lane.
    pub fn site(&self, c: &Cottage) -> (Vec2, f32) {
        let (p, d) = along(&self.lane, c.along);
        // `perp` turns +X towards +Z, which is south on the map; "north" is the other side.
        let n = if c.north { -d.perp() } else { d.perp() };
        (p + n * (LANE_HALF + GARDEN), n.x.atan2(n.y))
    }

    /// A point in a cottage's own frame: x along its front, z into it from the front wall.
    pub fn local(&self, c: &Cottage, x: f32, z: f32) -> Vec2 {
        let (front, yaw) = self.site(c);
        let (s, co) = yaw.sin_cos();
        front + Vec2::new(co, -s) * x + Vec2::new(s, co) * z
    }

    /// The corners of a cottage's plot (garden wall to back yard), grown by `grow` metres.
    fn corners(&self, c: &Cottage, grow: f32) -> [Vec2; 4] {
        let (x, z0, z1) = (c.w * 0.5 + 0.5 + grow, -GARDEN - grow, FOOTPRINT + grow);
        [self.local(c, -x, z0), self.local(c, x, z0), self.local(c, x, z1), self.local(c, -x, z1)]
    }

    /// Would this cottage stand clear of the lane (round the bend too), the track and the
    /// cottages already placed?
    fn fits(&self, c: &Cottage) -> bool {
        let x = c.w * 0.5 + 0.5;
        let walls = [self.local(c, -x, 0.0), self.local(c, x, 0.0), self.local(c, x, FOOTPRINT), self.local(c, -x, FOOTPRINT)];
        let garden = [self.local(c, -x, -GARDEN + 0.25), self.local(c, x, -GARDEN + 0.25)];
        walls.iter().all(|&p| polyline_dist(&self.lane, p) > LANE_HALF + GARDEN - 0.3)
            && garden.iter().all(|&p| polyline_dist(&self.lane, p) > LANE_HALF + 0.1)
            && walls.iter().all(|&p| polyline_dist(&self.track, p) > 3.0)
            && self.cottages.iter().all(|o| !rects_overlap(&self.corners(c, 0.5), &self.corners(o, 0.5)))
    }

    /// 1 on the village shelf, easing to 0 over the hillside around it.
    pub fn weight(&self, x: f32, z: f32) -> f32 {
        let t = ((Vec2::new(x, z).distance(self.centre) - self.r) / FADE).clamp(0.0, 1.0);
        1.0 - t * t * (3.0 - 2.0 * t)
    }

    pub fn lane_dist(&self, q: Vec2) -> f32 {
        polyline_dist(&self.lane, q)
    }

    pub fn path_dist(&self, q: Vec2) -> f32 {
        self.lane_dist(q).min(polyline_dist(&self.track, q))
    }

    fn in_cottage(&self, q: Vec2, depth: f32) -> bool {
        self.cottages.iter().any(|c| {
            let (front, yaw) = self.site(c);
            let d = q - front;
            let (s, co) = yaw.sin_cos();
            let (lx, lz) = (d.x * co - d.y * s, d.x * s + d.y * co);
            lx.abs() <= c.w * 0.5 && (0.0..=depth).contains(&lz)
        })
    }

    /// Where scavs hang about: the middle of the lane.
    pub fn scav_spot(&self) -> Vec2 {
        along(&self.lane, 0.5).0
    }
}

/// Do two convex quads overlap? (Separating axes: the edges of both.)
fn rects_overlap(a: &[Vec2; 4], b: &[Vec2; 4]) -> bool {
    for poly in [a, b] {
        for i in 0..4 {
            let axis = (poly[(i + 1) % 4] - poly[i]).perp();
            let span = |p: &[Vec2; 4]| p.iter().map(|q| q.dot(axis)).fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
            let ((a0, a1), (b0, b1)) = (span(a), span(b));
            if a1 < b0 || b1 < a0 {
                return false;
            }
        }
    }
    true
}

/// 1 on a village shelf, easing to 0 over the hillside around it.
pub fn flatten_weight(x: f32, z: f32) -> f32 {
    VILLAGES.iter().map(|v| v.weight(x, z)).fold(0.0, f32::max)
}

/// Inside a village (with `margin` metres to spare)?
pub fn in_village(x: f32, z: f32, margin: f32) -> bool {
    VILLAGES.iter().any(|v| Vec2::new(x, z).distance(v.centre) < v.r + margin)
}

/// Distance to the nearest village lane or track.
pub fn path_dist(x: f32, z: f32) -> f32 {
    VILLAGES.iter().map(|v| v.path_dist(Vec2::new(x, z))).fold(f32::MAX, f32::min)
}

/// Distance to the nearest village lane: the stony stretch between the cottages.
pub fn lane_dist(x: f32, z: f32) -> f32 {
    VILLAGES.iter().map(|v| v.lane_dist(Vec2::new(x, z))).fold(f32::MAX, f32::min)
}

/// Inside a village building's footprint (front wall to back wall, `depth` deep)?
pub fn in_cottage(x: f32, z: f32, depth: f32) -> bool {
    VILLAGES.iter().any(|v| v.in_cottage(Vec2::new(x, z), depth))
}

/// Every building's floor, for the map: its middle, how wide, which way it faces, and how deep.
pub fn footprints() -> Vec<((Vec2, f32, f32), f32)> {
    let depth = crate::street::DEPTH;
    VILLAGES.iter().flat_map(|v| v.cottages.iter().map(move |c| ((v.local(c, 0.0, depth * 0.5), c.w, v.site(c).1), depth))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cottages_stand_on_the_shelf_clear_of_the_lane_and_each_other() {
        let depth = crate::street::DEPTH;
        for v in VILLAGES.iter() {
            assert!(v.cottages.len() >= 6, "{} has only {} buildings", v.name, v.cottages.len());
            assert_eq!(v.cottages.iter().filter(|c| c.kind == Use::Shop).count(), 1, "{} needs one shop", v.name);
            for (i, c) in v.cottages.iter().enumerate() {
                for (x, z) in [(-c.w * 0.5, 0.0), (c.w * 0.5, 0.0), (-c.w * 0.5, depth), (c.w * 0.5, depth)] {
                    let p = v.local(c, x, z);
                    assert!(v.weight(p.x, p.y) > 0.99, "{} cottage {i} corner off the shelf at {p}", v.name);
                    assert!(v.lane_dist(p) > LANE_HALF + 1.0, "{} cottage {i} corner in the lane", v.name);
                }
                // The front faces the lane: a step out of the front door is nearer the lane.
                let door = v.local(c, 0.0, -1.0);
                let inside = v.local(c, 0.0, 1.0);
                assert!(v.lane_dist(door) < v.lane_dist(inside), "{} cottage {i} faces away", v.name);
                for (j, o) in v.cottages.iter().enumerate().skip(i + 1) {
                    assert!(!rects_overlap(&v.corners(c, 0.0), &v.corners(o, 0.0)), "{} cottages {i} and {j} overlap", v.name);
                }
            }
        }
    }

    #[test]
    fn a_seed_always_gives_the_same_village() {
        assert_eq!(generate(&THORNBY), generate(&THORNBY));
        let other = generate(&Spec { seed: 99, ..THORNBY });
        assert_ne!(generate(&THORNBY).cottages, other.cottages);
    }

    #[test]
    fn villages_keep_clear_of_each_other_the_lake_and_market_row() {
        let lake = crate::terrain::LAKE;
        for (i, v) in VILLAGES.iter().enumerate() {
            // The lake's bowl reaches 1.5 lake radii (45 m); its shore heights set the water.
            assert!(v.centre.distance(lake) > v.r + FADE + 46.0, "{} is too near the lake", v.name);
            let (x0, x1, z0, z1) = (crate::street::X0 - 10.0, crate::street::X1 + 10.0, crate::street::Z0 - 10.0, crate::street::Z1 + 10.0);
            let reach = v.r + FADE;
            assert!(v.centre.x + reach < x0 || v.centre.x - reach > x1 || v.centre.y + reach < z0 || v.centre.y - reach > z1, "{} is too near Market Row", v.name);
            for o in VILLAGES.iter().skip(i + 1) {
                assert!(v.centre.distance(o.centre) > v.r + o.r + 2.0 * FADE, "{} and {} overlap", v.name, o.name);
            }
            let edge = crate::terrain::HALF - 12.0;
            assert!(v.centre.x.abs() + v.r < edge && v.centre.y.abs() + v.r < edge, "{} runs off the map", v.name);
        }
    }
}
