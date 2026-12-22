//! The map of Hollow Pines, drawn once from the ground and whatever stands on it: height lines,
//! water, woods tree by tree, roads, and every building as a plan with its doorways. The mini map
//! and the M screen both show it (minimap.rs).

use crate::{
    physics::{ColKind, Collider, Shape},
    street, terrain,
    terrain::{HALF, Terrain, smoothstep},
    village::VILLAGES,
};
use bevy::{image::ImageSampler, prelude::*};

/// The side of the picture, and how much ground a pixel covers.
pub const SIZE: usize = 2048;
const MPP: f32 = HALF * 2.0 / SIZE as f32;
/// The height between lines, metres. Every fifth is drawn heavier.
const LINES: f32 = 2.0;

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
    fn stout(mut self) -> Self {
        self.half = self.half.max(Vec2::splat(MPP * 0.95));
        self
    }
}

pub struct Paper {
    px: Vec<Vec3>,
}

fn world(i: usize, j: usize) -> Vec2 {
    Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * MPP - HALF
}

/// How much of a pixel is inside an edge `d` metres away.
fn cover(d: f32) -> f32 {
    (0.5 - d / MPP).clamp(0.0, 1.0)
}

impl Paper {
    /// Go over every pixel within `reach` of a stamp's edge.
    fn over(&mut self, s: &Stamp, reach: f32, f: impl Fn(Vec2, f32, &mut Vec3)) {
        let r = s.half.length() + reach + MPP;
        let to = |v: f32| ((v + HALF) / MPP).clamp(0.0, SIZE as f32) as usize;
        for j in to(s.at.y - r)..to(s.at.y + r) {
            for i in to(s.at.x - r)..to(s.at.x + r) {
                let p = world(i, j);
                let d = s.off(p);
                if d < reach + MPP {
                    f(p, d, &mut self.px[j * SIZE + i]);
                }
            }
        }
    }

    fn fill(&mut self, s: &Stamp, c: Vec3, a: f32) {
        self.over(s, 0.0, |_, d, px| *px = px.lerp(c, cover(d) * a));
    }

    /// A soft shadow down and to the right, the way the light falls on a drawn map.
    fn shade(&mut self, s: &Stamp, soft: f32, a: f32) {
        self.over(s, soft, |_, d, px| *px *= 1.0 - a * (1.0 - smoothstep(-0.2, soft, d)));
    }
}

/// The ground's height with the corners of its grid rounded off, and which way it rises.
fn eased(t: &Terrain, p: Vec2) -> (f32, Vec2) {
    let step = HALF * 2.0 / (t.n - 1) as f32;
    let g = (p + HALF) / step;
    let (i, j) = (g.x.floor(), g.y.floor());
    let w = |f: f32| {
        let (a, b) = (1.0 - f, f);
        (
            [a * a * a / 6.0, (3.0 * f * f * f - 6.0 * f * f + 4.0) / 6.0, (3.0 * a * a * a - 6.0 * a * a + 4.0) / 6.0, b * b * b / 6.0],
            [-a * a * 0.5, (3.0 * f * f - 4.0 * f) * 0.5, (-3.0 * a * a + 4.0 * a) * 0.5, b * b * 0.5],
        )
    };
    let ((wx, dx), (wz, dz)) = (w(g.x - i), w(g.y - j));
    let last = t.n as i32 - 1;
    let (mut h, mut up) = (0.0, Vec2::ZERO);
    for b in 0..4 {
        let row = (j as i32 + b as i32 - 1).clamp(0, last) as usize * t.n;
        for a in 0..4 {
            let v = t.heights[row + (i as i32 + a as i32 - 1).clamp(0, last) as usize];
            h += v * wx[a] * wz[b];
            up += Vec2::new(v * dx[a] * wz[b], v * wx[a] * dz[b]);
        }
    }
    (h, up / step)
}

/// The land itself: relief, woods, water and height lines.
fn land(t: &Terrain) -> Paper {
    // (The woods' edges are soft: every eighth pixel is plenty.)
    const EVERY: usize = 8;
    let n = SIZE / EVERY + 1;
    let woods: Vec<f32> = (0..n * n).map(|k| t.forest((k % n) as f32 * MPP * EVERY as f32 - HALF, (k / n) as f32 * MPP * EVERY as f32 - HALF)).collect();
    let light = Vec3::new(-0.55, 0.75, -0.55).normalize();
    let mut px = Vec::with_capacity(SIZE * SIZE);
    for j in 0..SIZE {
        for i in 0..SIZE {
            let p = world(i, j);
            let (h, up) = eased(t, p);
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
            let gap = LINES / slope.max(0.01);
            let line = |every: f32, wide: f32| {
                let d = (h - (h / every).round() * every).abs() / slope.max(0.02);
                cover(d - wide * 0.5) * smoothstep(1.4, 4.0, gap * every / LINES)
            };
            c = c.lerp(LINE, line(LINES, 0.22) * 0.45);
            c = c.lerp(LINE * 1.12, line(LINES * 5.0, 0.42) * 0.8);
            let depth = t.water_at(p.x, p.y) - h;
            if depth > -2.0 {
                let d = -depth / slope.max(0.05);
                let water = SHALLOW.lerp(DEEP, smoothstep(0.0, 3.5, depth));
                c = c.lerp(water, cover(d));
                c = c.lerp(SHORE, cover(d.abs() - 0.35) * 0.9);
            }
            // Nobody gets past the ridge.
            let out = smoothstep(HALF - 26.0, HALF - 8.0, p.x.abs().max(p.y.abs()));
            px.push(c.lerp(DARK, out * 0.75));
        }
    }
    Paper { px }
}

/// Tarmac, pavements, tracks and lanes, each with a dark edge.
fn roads(paper: &mut Paper) {
    let edge = 0.45;
    let lay = |px: &mut Vec3, d: f32, c: Vec3| {
        *px = px.lerp(DARK, cover(d - edge) * 0.75);
        *px = px.lerp(c, cover(d));
    };
    for j in 0..SIZE {
        for i in 0..SIZE {
            let p = world(i, j);
            let px = &mut paper.px[j * SIZE + i];
            let track = street::track_dist(p.x, p.y) - 1.4;
            let lanes = VILLAGES.iter().map(|v| v.path_dist(p) - crate::village::LANE_HALF).fold(f32::MAX, f32::min);
            let way = track.min(lanes);
            if way < 1.0 {
                lay(px, way, DIRT);
            }
            let row = Vec2::new((p.x - (street::X0 + street::X1) * 0.5).abs() - (street::X1 - street::X0) * 0.5, (p.y - street::ROAD_Z).abs());
            let walk = row.x.max(row.y - street::ROAD_HALF - street::WALK);
            if walk < 1.0 {
                lay(px, walk, PAVING);
                let road = row.x.max(row.y - street::ROAD_HALF);
                *px = px.lerp(PAVING * 0.72, cover(road - 0.2));
                *px = px.lerp(TARMAC, cover(road));
            }
        }
    }
}

/// Draw it all. `all` is everything solid that was there from the start.
pub fn draw(t: &Terrain, all: &[Collider]) -> Paper {
    let mut paper = land(t);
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
                let kerb = street::in_street(c.pos.x, c.pos.z, 2.0) && (c.pos.z - street::ROAD_Z).abs() < street::ROAD_HALF + street::WALK;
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
    for (pl, depth) in street::footprints().into_iter().chain(crate::village::footprints()) {
        let s = Stamp { at: pl.0, half: Vec2::new(pl.1, depth) * 0.5, yaw: pl.2, round: 0.0 };
        paper.fill(&s, FLOOR, 1.0);
    }
    for c in &floors {
        paper.fill(&Stamp::of(c), FLOOR, 1.0);
    }
    for c in &things {
        paper.fill(&Stamp::of(c).stout(), THING, 0.75);
    }
    for c in &sills {
        paper.fill(&Stamp::of(c).stout(), SILL, 1.0);
    }
    for c in &walls {
        paper.fill(&Stamp::of(c).grown(0.06).stout(), WALL, 1.0);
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
            *px = px.lerp(CROWN.lerp(CROWN_LIT, smoothstep(0.35, 1.0, lit)), cover(d) * 0.92);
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
        let s = if wide(c) { Stamp::of(c).grown(mpp * 0.5) } else { Stamp::of(c).stout() };
        lay(&s, [FLOOR, FITTING, WALL][rank(c)], 1.0);
    }
    let mut img = crate::procgen::image_with_mips(n, px, true);
    img.sampler = ImageSampler::linear();
    img
}

impl Paper {
    pub fn image(self) -> Image {
        let px = self.px.into_iter().map(|c| { let c = c.clamp(Vec3::ZERO, Vec3::ONE) * 255.0; [c.x as u8, c.y as u8, c.z as u8, 255] }).collect();
        let mut img = crate::procgen::image_with_mips(SIZE as u32, px, true);
        img.sampler = ImageSampler::linear();
        img
    }
}

/// Where the lake is, for its name.
pub const LAKE: Vec2 = terrain::LAKE;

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

    /// Draws Market Row and checks the road, a wall and the lake came out as they should.
    /// `HOLDOUT_MAP=<file>` keeps the picture (raw RGBA, `SIZE` square).
    #[test]
    fn it_draws_the_row() {
        let c = crate::physics::Colliders::read_back(include_str!("../tests/market_row.txt"));
        let t = Terrain::generate(terrain::SEED);
        let t0 = std::time::Instant::now();
        let paper = draw(&t, &c.all());
        println!("drawn in {:?}", t0.elapsed());
        let at = |x: f32, z: f32| paper.px[((z + HALF) / MPP) as usize * SIZE + ((x + HALF) / MPP) as usize];
        assert!(at(-24.0, street::ROAD_Z + 0.5).distance(TARMAC) < 0.2);
        let lake = at(LAKE.x, LAKE.y);
        assert!(lake.z > lake.x, "{lake}");
        let img = paper.image();
        if let Ok(f) = std::env::var("HOLDOUT_MAP") {
            std::fs::write(f, &img.data.as_ref().unwrap()[..SIZE * SIZE * 4]).unwrap();
        }
    }
}
