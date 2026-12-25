//! The map of Hollow Pines, drawn from the ground and whatever stands on it: height lines, water,
//! woods, roads and buildings. There are two sheets: one of the whole four kilometres, and one of
//! the few hundred metres round you with every tree, wall and doorway on it, drawn again as you
//! move about. The mini map and the M screen show the one over the other (minimap.rs).

use crate::{
    physics::{ColKind, Collider, Shape},
    region::{Build, REGION, Way},
    street,
    terrain::{HALF, Terrain, smoothstep},
    village::VILLAGES,
};
use bevy::{image::ImageSampler, prelude::*};

/// The sheet of everything: the side of the picture in pixels.
const WHOLE: usize = 4096;
/// The sheet of what's round you: pixels, and the metres it covers.
const CLOSE: usize = 1536;
pub const CLOSE_SPAN: f32 = 400.0;

// (As they look on screen.)
const MEADOW: Vec3 = Vec3::new(0.455, 0.455, 0.350);
const WOODS: Vec3 = Vec3::new(0.345, 0.390, 0.285);
const CROWN: Vec3 = Vec3::new(0.225, 0.275, 0.196);
const CROWN_LIT: Vec3 = Vec3::new(0.330, 0.385, 0.270);
const ROCK: Vec3 = Vec3::new(0.500, 0.480, 0.430);
const LINE: Vec3 = Vec3::new(0.640, 0.590, 0.450);
const SHALLOW: Vec3 = Vec3::new(0.300, 0.430, 0.480);
const DEEP: Vec3 = Vec3::new(0.150, 0.250, 0.320);
const SHORE: Vec3 = Vec3::new(0.620, 0.720, 0.720);
const TARMAC: Vec3 = Vec3::new(0.610, 0.605, 0.580);
const PAVING: Vec3 = Vec3::new(0.500, 0.480, 0.425);
const DIRT: Vec3 = Vec3::new(0.640, 0.560, 0.420);
const FLOOR: Vec3 = Vec3::new(0.760, 0.715, 0.605);
const WALL: Vec3 = Vec3::new(0.085, 0.080, 0.072);
/// What stands about in a base, its stairs, and the sills under its windows.
const FITTING: Vec3 = Vec3::new(0.470, 0.425, 0.345);
const SILL: Vec3 = Vec3::new(0.330, 0.400, 0.430);
const THING: Vec3 = Vec3::new(0.520, 0.480, 0.405);
const WRECK: Vec3 = Vec3::new(0.350, 0.270, 0.220);
const DARK: Vec3 = Vec3::new(0.130, 0.130, 0.110);

/// Something flat to put on the paper.
#[derive(Clone)]
struct Stamp {
    at: Vec2,
    half: Vec2,
    yaw: f32,
    /// Corner radius; half the size of a round one.
    round: f32,
}

impl Stamp {
    fn of(c: &Collider) -> Self {
        match c.shape {
            Shape::Cyl { r, .. } => Stamp { at: c.pos.xz(), half: Vec2::splat(r), yaw: 0.0, round: r },
            Shape::Box { half, yaw } => Stamp { at: c.pos.xz(), half: half.xz(), yaw, round: 0.0 },
        }
    }

    /// Metres outside its edge (negative inside).
    fn off(&self, p: Vec2) -> f32 {
        let d = p - self.at;
        let (s, c) = self.yaw.sin_cos();
        // The way the world turns things: x to -z.
        let q = Vec2::new(d.x * c - d.y * s, d.x * s + d.y * c).abs() - self.half + self.round;
        q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - self.round
    }

    fn grown(mut self, by: f32) -> Self {
        self.half += by;
        self
    }

    /// Never thinner than would show.
    fn stout(mut self, mpp: f32) -> Self {
        self.half = self.half.max(Vec2::splat(mpp * 0.95));
        self
    }
}

pub struct Paper {
    px: Vec<Vec3>,
    /// Pixels a side, metres to a pixel, and what's in the middle.
    n: usize,
    mpp: f32,
    at: Vec2,
}

impl Paper {
    fn blank(n: usize, span: f32, at: Vec2) -> Self {
        Self { px: Vec::with_capacity(n * n), n, mpp: span / n as f32, at }
    }

    fn world(&self, i: usize, j: usize) -> Vec2 {
        Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * self.mpp - self.n as f32 * self.mpp * 0.5 + self.at
    }

    /// How much of a pixel is inside an edge `d` metres away.
    fn cover(&self, d: f32) -> f32 {
        (0.5 - d / self.mpp).clamp(0.0, 1.0)
    }

    /// Go over every pixel within `reach` of a stamp's edge.
    fn over(&mut self, s: &Stamp, reach: f32, f: impl Fn(Vec2, f32, &mut Vec3)) {
        let r = s.half.length() + reach + self.mpp;
        let to = |v: f32| (v / self.mpp + self.n as f32 * 0.5).clamp(0.0, self.n as f32) as usize;
        let c = s.at - self.at;
        for j in to(c.y - r)..to(c.y + r) {
            for i in to(c.x - r)..to(c.x + r) {
                let p = self.world(i, j);
                let d = s.off(p);
                if d < reach + self.mpp {
                    f(p, d, &mut self.px[j * self.n + i]);
                }
            }
        }
    }

    fn fill(&mut self, s: &Stamp, c: Vec3, a: f32) {
        let mpp = self.mpp;
        self.over(s, 0.0, |_, d, px| *px = px.lerp(c, (0.5 - d / mpp).clamp(0.0, 1.0) * a));
    }

    /// A soft shadow down and to the right, the way the light falls on a drawn map.
    fn shade(&mut self, s: &Stamp, soft: f32, a: f32) {
        self.over(s, soft, |_, d, px| *px *= 1.0 - a * (1.0 - smoothstep(-0.2, soft, d)));
    }
}

/// The ground's height with the corners of its grid rounded off, and which way it rises.
fn eased(t: &Terrain, p: Vec2, step: f32) -> (f32, Vec2) {
    let g = p / step;
    let (i, j) = (g.x.floor(), g.y.floor());
    let w = |f: f32| {
        let (a, b) = (1.0 - f, f);
        (
            [a * a * a / 6.0, (3.0 * f * f * f - 6.0 * f * f + 4.0) / 6.0, (3.0 * a * a * a - 6.0 * a * a + 4.0) / 6.0, b * b * b / 6.0],
            [-a * a * 0.5, (3.0 * f * f - 4.0 * f) * 0.5, (-3.0 * a * a + 4.0 * a) * 0.5, b * b * 0.5],
        )
    };
    let ((wx, dx), (wz, dz)) = (w(g.x - i), w(g.y - j));
    let (mut h, mut up) = (0.0, Vec2::ZERO);
    for b in 0..4 {
        for a in 0..4 {
            let v = t.height((i + a as f32 - 1.0) * step, (j + b as f32 - 1.0) * step);
            h += v * wx[a] * wz[b];
            up += Vec2::new(v * dx[a] * wz[b], v * wx[a] * dz[b]);
        }
    }
    (h, up / step)
}

/// The land itself: relief, woods, water and height lines.
fn land(t: &Terrain, mut paper: Paper) -> Paper {
    // (The woods' edges are soft: every eighth pixel is plenty.)
    const EVERY: usize = 8;
    let (size, mpp) = (paper.n, paper.mpp);
    let n = size / EVERY + 1;
    let corner = paper.world(0, 0) - mpp * 0.5;
    let woods: Vec<f32> = (0..n * n).map(|k| corner + Vec2::new((k % n) as f32, (k / n) as f32) * mpp * EVERY as f32).map(|p| t.forest(p.x, p.y)).collect();
    let light = Vec3::new(-0.55, 0.75, -0.55).normalize();
    // The height between lines, metres. Every fifth is drawn heavier.
    let lines = if mpp > 1.0 { 10.0 } else { 2.0 };
    let row = |j: usize| {
        (0..size).map(|i| {
            let p = paper.world(i, j);
            let (h, up) = eased(t, p, (mpp * 0.5).clamp(2.0, 4.0));
            let slope = up.length();
            let (a, b) = (i / EVERY, j / EVERY);
            let (u, v) = ((i % EVERY) as f32 / EVERY as f32, (j % EVERY) as f32 / EVERY as f32);
            let w = |a: usize, b: usize| woods[b * n + a];
            let wood = (w(a, b) * (1.0 - u) + w(a + 1, b) * u) * (1.0 - v) + (w(a, b + 1) * (1.0 - u) + w(a + 1, b + 1) * u) * v;
            let mut c = MEADOW.lerp(WOODS, smoothstep(0.25, 0.75, wood));
            c = c.lerp(ROCK, smoothstep(0.75, 1.25, slope) * 0.7);
            let nn = Vec3::new(-up.x, 1.0, -up.y).normalize();
            c *= (0.52 + nn.dot(light) * 0.64).clamp(0.55, 1.22);
            // Height lines, thinning out where they'd run together.
            let gap = lines / slope.max(0.01);
            let line = |every: f32, wide: f32| {
                let d = (h - (h / every).round() * every).abs() / slope.max(0.02);
                paper.cover(d - wide * 0.5) * smoothstep(1.4, 4.0, gap * every / lines / mpp.max(1.0))
            };
            c = c.lerp(LINE, line(lines, 0.22 * mpp.max(1.0)) * 0.45);
            c = c.lerp(LINE * 1.12, line(lines * 5.0, 0.42 * mpp.max(1.0)) * 0.8);
            let depth = t.water_at(p.x, p.y) - h;
            if depth > -2.0 {
                let d = -depth / slope.max(0.05);
                let water = SHALLOW.lerp(DEEP, smoothstep(0.0, 3.5, depth));
                c = c.lerp(water, paper.cover(d));
                c = c.lerp(SHORE, paper.cover(d.abs() - 0.35 * mpp.max(1.0)) * 0.9);
            }
            // Nobody gets past the ridge.
            let out = smoothstep(HALF - 60.0, HALF - 8.0, p.x.abs().max(p.y.abs()));
            c.lerp(DARK, out * 0.75)
        }).collect::<Vec<Vec3>>()
    };
    // (Shared out, because the sheet of everywhere is sixteen million pixels.)
    let hands = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 9) - 1;
    let each = size.div_ceil(hands);
    let px = std::thread::scope(|s| {
        let parts: Vec<_> = (0..hands).map(|k| s.spawn({ let row = &row; move || (k * each..((k + 1) * each).min(size)).flat_map(row).collect::<Vec<Vec3>>() })).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    paper.px = px;
    paper
}

/// Tarmac, pavements, tracks and lanes, each with a dark edge.
fn roads(paper: &mut Paper) {
    let mpp = paper.mpp;
    let edge = 0.45 * mpp.max(1.0);
    // (On the sheet of everything they're drawn a bit wider than they are, to show.)
    let wide = (mpp - 0.5).max(0.0) * 0.7;
    let cover = |d: f32| (0.5 - d / mpp).clamp(0.0, 1.0);
    let lay = |px: &mut Vec3, d: f32, c: Vec3| {
        *px = px.lerp(DARK, cover(d - edge) * 0.75);
        *px = px.lerp(c, cover(d));
    };
    for j in 0..paper.n {
        for i in 0..paper.n {
            let p = paper.world(i, j);
            // The middle's own, and everybody else's.
            let mut way = f32::MAX;
            if p.abs().max_element() < 220.0 {
                let lanes = VILLAGES.iter().map(|v| v.path_dist(p) - crate::village::LANE_HALF).fold(f32::MAX, f32::min);
                way = (street::track_dist(p.x, p.y) - 1.4).min(lanes);
            }
            let mut tar = f32::MAX;
            for &(r, k) in REGION.ways_near(p) {
                let road = &REGION.roads[r as usize];
                let d = crate::region::off(road.points[k as usize], road.points[k as usize + 1], p);
                match road.way {
                    Way::Tarmac => tar = tar.min(d - 3.1),
                    _ => way = way.min(d - 1.6),
                }
            }
            let px = &mut paper.px[j * paper.n + i];
            if way - wide < edge * 3.0 {
                lay(px, way - wide * 0.4, DIRT);
            }
            if tar - wide < edge * 3.0 {
                lay(px, tar - wide, TARMAC);
            }
            let row = Vec2::new((p.x - (street::X0 + street::X1) * 0.5).abs() - (street::X1 - street::X0) * 0.5, (p.y - street::ROAD_Z).abs());
            let walk = row.x.max(row.y - street::ROAD_HALF - street::WALK);
            // (Its road runs on to meet the ones out of town.)
            if (row.x - 2.0).max(row.y - 3.1) < 0.0 {
                *px = TARMAC;
            }
            if walk < edge * 3.0 {
                lay(px, walk, PAVING);
                let road = row.x.max(row.y - street::ROAD_HALF);
                *px = px.lerp(PAVING * 0.72, cover(road - 0.2));
                *px = px.lerp(TARMAC, cover(road));
            }
        }
    }
    // The towns' streets: all the pavements first, then the road over every one of them.
    let half = paper.n as f32 * mpp * 0.5 + 60.0;
    let at = paper.at;
    let near: Vec<_> = REGION.sites.iter().filter(|s| (s.at - at).abs().max_element() < half).collect();
    let (side, road) = (street::ROAD_HALF + street::WALK, street::ROAD_HALF);
    // (Where streets meet at any angle, each way out of it is a street of its own.)
    let ways = |s: &crate::region::Site, wide: f32| -> Vec<Stamp> {
        let Build::Circus { spokes, r } = &s.build else { return Vec::new() };
        spokes.iter().map(|a| Stamp { at: s.spot(Vec2::from_angle(*a) * r * 0.5), half: Vec2::new(r * 0.5 + 0.1, wide), yaw: s.yaw - a, round: 0.0 }).collect()
    };
    for s in &near {
        for w in ways(s, side) {
            paper.fill(&w, PAVING, 1.0);
        }
        let half = match s.build {
            Build::Street { len, .. } => Vec2::new(len * 0.5, side),
            Build::Junction { .. } => Vec2::splat(side),
            _ => continue,
        };
        paper.fill(&Stamp { at: s.at, half: half + 0.1, yaw: s.yaw, round: 0.0 }, PAVING, 1.0);
    }
    for s in &near {
        match s.build {
            Build::Street { len, .. } => paper.fill(&Stamp { at: s.at, half: Vec2::new(len * 0.5 + 0.1, road), yaw: s.yaw, round: 0.0 }, TARMAC, 1.0),
            Build::Junction { open } => {
                paper.fill(&Stamp { at: s.at, half: Vec2::splat(road), yaw: s.yaw, round: 0.0 }, TARMAC, 1.0);
                for (i, d) in [Vec2::NEG_X, Vec2::X, Vec2::NEG_Y, Vec2::Y].into_iter().enumerate().filter(|(i, _)| open[*i]) {
                    let along = if i < 2 { Vec2::new(side * 0.5, road) } else { Vec2::new(road, side * 0.5) };
                    paper.fill(&Stamp { at: s.spot(d * side * 0.5), half: along + 0.05, yaw: s.yaw, round: 0.0 }, TARMAC, 1.0);
                }
            }
            Build::Circus { .. } => ways(s, road).iter().for_each(|w| paper.fill(w, TARMAC, 1.0)),
            Build::Rails { len } => {
                paper.fill(&Stamp { at: s.at, half: Vec2::new(len * 0.5, 0.35 * mpp.max(2.0)), yaw: s.yaw, round: 0.0 }, DARK, 0.8);
            }
            Build::Rampart { len, .. } => paper.fill(&Stamp { at: s.at, half: Vec2::new(len * 0.5, 0.5 * mpp.max(2.6)), yaw: s.yaw, round: 0.0 }, WALL, 1.0),
            Build::Tall(what) => {
                let r = what.foot().max(mpp);
                paper.fill(&Stamp { at: s.at, half: Vec2::splat(r), yaw: s.yaw, round: r }, WALL, 1.0);
            }
            Build::Forecourt | Build::CarPark { .. } | Build::Quay { .. } | Build::Platform { .. } => {
                let (at, half) = s.floor().map(|(w, a, b)| (s.spot(Vec2::new(0.0, (a + b) * 0.5)), Vec2::new(w, (b - a) * 0.5))).unwrap();
                paper.fill(&Stamp { at, half, yaw: s.yaw, round: 0.0 }, PAVING, 1.0);
            }
            _ => {}
        }
    }
}

/// The floors of everything with a roof on it, about here.
fn roofed(at: Vec2, half: f32) -> impl Iterator<Item = Stamp> {
    let middle = street::footprints().into_iter().chain(crate::village::footprints()).map(|(pl, depth)| Stamp { at: pl.0, half: Vec2::new(pl.1, depth) * 0.5, yaw: pl.2, round: 0.0 });
    let rest = REGION.sites.iter().filter_map(|s| s.plan().map(|(at, half)| Stamp { at, half, yaw: s.yaw, round: 0.0 }));
    middle.chain(rest).filter(move |s| (s.at - at).abs().max_element() < half + 20.0)
}

/// All of Hollow Pines.
pub fn whole(t: &Terrain) -> Paper {
    let mut paper = land(t, Paper::blank(WHOLE, HALF * 2.0, Vec2::ZERO));
    roads(&mut paper);
    for s in roofed(Vec2::ZERO, HALF) {
        paper.fill(&s.clone().grown(0.7), WALL, 0.9);
        paper.fill(&s.grown(-0.9), FLOOR * 0.92, 0.8);
    }
    paper
}

/// What's round `at`, up close. `all` is everything solid that's standing there now.
pub fn close(t: &Terrain, all: &[Collider], at: Vec2) -> Paper {
    let mut paper = land(t, Paper::blank(CLOSE, CLOSE_SPAN, at));
    let mpp = paper.mpp;
    roads(&mut paper);
    // What each thing is, seen from above.
    let ground = |c: &Collider| if street::in_street(c.pos.x, c.pos.z, 0.0) { t.street_y } else { t.height(c.pos.x, c.pos.z) };
    let (mut floors, mut walls, mut sills, mut things, mut wrecks, mut trees, mut rocks) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    for c in all {
        let up = c.top() - ground(c);
        let foot = match c.shape {
            Shape::Cyl { .. } => 0.0,
            Shape::Box { half, .. } => c.pos.y - half.y - ground(c),
        };
        match (c.kind, c.shape) {
            (ColKind::Tree, _) => trees.push(c),
            (ColKind::Rock | ColKind::Ore, _) => rocks.push(c),
            // Upstairs, roofs and the tops of doorways.
            _ if foot > 1.3 => {}
            (_, Shape::Box { half, .. }) if up < 0.7 && c.kind == ColKind::Masonry => {
                // (The pavement has a colour of its own.)
                let kerb = street::in_street(c.pos.x, c.pos.z, 2.0) && (c.pos.z - street::ROAD_Z).abs() < street::ROAD_HALF + street::WALK
                    || REGION.sites_near(c.pos.xz()).any(|s| matches!(s.build, Build::Street { .. } | Build::Junction { .. }) && s.covers(c.pos.xz(), 0.0));
                if half.x.min(half.z) > 0.8 && !kerb {
                    floors.push(c);
                }
            }
            // Door frames, pipes.
            (ColKind::Masonry, Shape::Box { half, .. }) if half.x.max(half.z) < 0.2 => {}
            (ColKind::Masonry | ColKind::Structure | ColKind::Rampart, _) if up > 1.6 => walls.push(c),
            (ColKind::Masonry, _) if up > 0.5 => sills.push(c),
            (_, Shape::Box { half, .. }) if up > 0.9 && half.x.max(half.z) > 1.5 && half.x.min(half.z) > 0.6 => wrecks.push(c),
            _ if up > 0.45 => things.push(c),
            _ => {}
        }
    }
    let shadow = Vec2::new(0.9, 0.9);
    for c in &walls {
        let mut s = Stamp::of(c);
        s.at += shadow;
        paper.shade(&s, 1.6, 0.10);
    }
    for s in roofed(at, CLOSE_SPAN * 0.5) {
        // (An outline round the ones too far off to have their walls up.)
        paper.fill(&s.clone().grown(0.2), WALL, 1.0);
        paper.fill(&s.grown(-0.1), FLOOR, 1.0);
    }
    for c in &floors {
        paper.fill(&Stamp::of(c), FLOOR, 1.0);
    }
    for c in &things {
        paper.fill(&Stamp::of(c).stout(mpp), THING, 0.75);
    }
    for c in &sills {
        paper.fill(&Stamp::of(c).stout(mpp), SILL, 1.0);
    }
    for c in &walls {
        paper.fill(&Stamp::of(c).grown(0.06).stout(mpp), WALL, 1.0);
    }
    for c in &wrecks {
        let mut s = Stamp::of(c);
        s.round = s.half.min_element() * 0.45;
        paper.fill(&s, DARK, 0.9);
        s.half -= 0.28;
        paper.fill(&s, WRECK * 1.35, 1.0);
    }
    for c in &rocks {
        let mut s = Stamp::of(c);
        s.at += shadow * 0.4;
        paper.shade(&s, 0.8, 0.25);
        paper.fill(&Stamp::of(c), ROCK, 0.8);
    }
    // Shadows first, so no tree darkens the next one's crown.
    let crown = |c: &Collider| if let Shape::Cyl { r, .. } = c.shape { r * 6.2 } else { 2.0 };
    for c in &trees {
        let r = crown(c);
        paper.shade(&Stamp { at: c.pos.xz() + shadow, half: Vec2::splat(r), yaw: 0.0, round: r }, 0.9, 0.32);
    }
    for c in &trees {
        let (r, at) = (crown(c), c.pos.xz());
        paper.over(&Stamp { at, half: Vec2::splat(r), yaw: 0.0, round: r }, 0.0, |p, d, px| {
            let lit = 0.5 - (p - at).dot(Vec2::splat(0.707)) / r * 0.5;
            *px = px.lerp(CROWN.lerp(CROWN_LIT, smoothstep(0.35, 1.0, lit)), (0.5 - d / mpp).clamp(0.0, 1.0) * 0.92);
        });
    }
    paper
}

/// Everything you've built, on a clear sheet `n` pixels square covering `span` metres about `at`.
pub fn plan(pieces: &[Collider], ground: f32, at: Vec2, span: f32, n: u32) -> Image {
    let mpp = span / n as f32;
    let mut px = vec![[0u8; 4]; (n * n) as usize];
    let mut lay = |s: &Stamp, c: Vec3, a: f32| {
        let r = s.half.length() + mpp;
        let to = |v: f32| ((v + span * 0.5) / mpp).clamp(0.0, n as f32) as u32;
        for j in to(s.at.y - at.y - r)..to(s.at.y - at.y + r) {
            for i in to(s.at.x - at.x - r)..to(s.at.x - at.x + r) {
                let p = (Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * mpp - span * 0.5) + at;
                let k = (0.5 - s.off(p) / mpp).clamp(0.0, 1.0) * a;
                let o = &mut px[(j * n + i) as usize];
                let was = o[3] as f32 / 255.0;
                let now = k + was * (1.0 - k);
                if now > 0.0 {
                    for (o, c) in o.iter_mut().zip(c.to_array()) {
                        *o = ((c * 255.0 * k + *o as f32 * was * (1.0 - k)) / now) as u8;
                    }
                    o[3] = (now * 255.0) as u8;
                }
            }
        }
    };
    // What's wide both ways is walked on: a foundation is a metre deep or more, and still a floor.
    let half = |c: &Collider| match c.shape {
        Shape::Box { half, .. } => half,
        Shape::Cyl { r, h } => Vec3::new(r, h * 0.5, r),
    };
    let wide = |c: &Collider| half(c).x.min(half(c).z) > 0.6;
    // The storey the base stands on, however high it goes.
    let ground = pieces.iter().filter(|c| wide(c)).map(Collider::top).min_by(f32::total_cmp).unwrap_or(ground);
    // Nothing over a doorway or upstairs, and no doors, or every way in would look bricked up.
    let here = |c: &&Collider| c.top() - half(c).y * 2.0 < ground + 1.2 && half(c).x.min(half(c).z) > 0.055;
    let mut here: Vec<_> = pieces.iter().filter(here).collect();
    let rank = |c: &Collider| if wide(c) { 0 } else if half(c).y < 0.6 { 1 } else { 2 };
    here.sort_by_key(|c| rank(c));
    for c in here {
        // (Floors reach a little under each other, so no seam shows between them.)
        let s = if wide(c) { Stamp::of(c).grown(mpp * 0.5) } else { Stamp::of(c).stout(0.195) };
        lay(&s, [FLOOR, FITTING, WALL][rank(c)], 1.0);
    }
    let mut img = crate::procgen::image_with_mips(n, px, true);
    img.sampler = ImageSampler::linear();
    img
}

impl Paper {
    pub fn image(self) -> Image {
        let px = self.px.into_iter().map(|c| { let c = c.clamp(Vec3::ZERO, Vec3::ONE) * 255.0; [c.x as u8, c.y as u8, c.z as u8, 255] }).collect();
        let mut img = crate::procgen::image_with_mips(self.n as u32, px, true);
        img.sampler = ImageSampler::linear();
        img
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room you've built: floor inside, walls round it, and a gap where the doorway is.
    #[test]
    fn it_draws_your_base() {
        use crate::{building::Piece, physics::ColKind};
        let e = Entity::from_raw_u32(1).unwrap();
        let mut built = Vec::new();
        let mut put = |piece, at: Vec3| {
            for (c, half) in crate::carpentry::boxes(piece, 1.4) {
                built.push(Collider { entity: e, pos: at + c, shape: Shape::Box { half, yaw: 0.0 }, kind: ColKind::Rampart, solid: true });
            }
        };
        let c = crate::building::CELL * 0.5;
        put(Piece::Foundation, Vec3::Y * 5.0);
        put(Piece::Wall, Vec3::new(0.0, 5.0, -c));
        put(Piece::Doorway, Vec3::new(0.0, 5.0, c));
        put(Piece::Door, Vec3::new(0.0, 5.0, c));
        put(Piece::Floor, Vec3::new(0.0, 7.8, 0.0));
        put(Piece::Wall, Vec3::new(0.0, 8.0, c));
        // (The middle of it all is upstairs.)
        let img = plan(&built, 6.6, Vec2::ZERO, 72.0, 512);
        let px = |x: f32, z: f32| {
            let (i, j) = (((x + 36.0) / 72.0 * 512.0) as usize, ((z + 36.0) / 72.0 * 512.0) as usize);
            let k = (j * 512 + i) * 4;
            (img.data.as_ref().unwrap()[k] as f32 / 255.0, img.data.as_ref().unwrap()[k + 3])
        };
        assert!(px(0.0, 0.0).0 > 0.6, "the floor is {:?}", px(0.0, 0.0));
        assert!(px(0.0, -c).0 < 0.3, "the wall is {:?}", px(0.0, -c));
        assert!(px(0.0, c - 0.1).0 > 0.6, "the doorway is {:?}", px(0.0, c - 0.1));
        assert!(px(c - 0.2, c - 0.1).0 < 0.4, "beside the doorway is {:?}", px(c - 0.2, c - 0.1));
        assert_eq!(px(8.0, 8.0).1, 0);
    }

    /// Draws both sheets and checks the road and the lakes came out as they should.
    /// `HOLDOUT_MAP=<file>` keeps the pictures (raw RGBA, `<file>.whole` and `<file>.close`).
    #[test]
    fn it_draws_the_map() {
        let c = crate::physics::Colliders::read_back(include_str!("../tests/market_row.txt"));
        let t = Terrain::generate(crate::terrain::SEED);
        let row = Vec2::new(-4.0, street::ROAD_Z);
        for (name, paper) in [("whole", whole(&t)), ("close", close(&t, &c.all(), row))] {
            let half = paper.n as f32 * paper.mpp * 0.5;
            let at = |p: Vec2| {
                let q = (p - paper.at + half) / paper.mpp;
                paper.px[q.y as usize * paper.n + q.x as usize]
            };
            let road = at(Vec2::new(-24.0, street::ROAD_Z + 0.5));
            assert!(road.distance(TARMAC) < 0.2, "{name}: the road is {road}");
            for l in REGION.lakes.iter().filter(|l| (l.at - paper.at).abs().max_element() < half) {
                let c = at(l.at);
                assert!(c.z > c.x, "{name}: {} is {c}", l.name);
            }
            let n = paper.n;
            let img = paper.image();
            if let Ok(f) = std::env::var("HOLDOUT_MAP") {
                std::fs::write(format!("{f}.{name}"), &img.data.as_ref().unwrap()[..n * n * 4]).unwrap();
            }
        }
    }
}
