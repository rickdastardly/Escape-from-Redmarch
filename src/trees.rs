//! Procedural fir trees built the way game trees usually are: a tapered bark trunk plus layers of
//! alpha-tested "cards", each showing a photographed fir twig from Poly Haven's `fir_tree_01`
//! atlas. Branches come in whorls, droop towards the bottom and shorten towards the top, so the
//! silhouette reads as a real conifer while each tree stays around 2,000 triangles.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::f32::consts::TAU;

/// Twig sprays in the atlas: (u0, u1, v0, v1). The stem of each spray is at the bottom (v1).
const TWIGS: [[f32; 4]; 5] = [
    [0.655, 0.935, 0.045, 0.370],
    [0.190, 0.427, 0.049, 0.310],
    [0.309, 0.640, 0.407, 0.775],
    [0.639, 0.953, 0.455, 0.830],
    [0.494, 0.629, 0.264, 0.400],
];

#[derive(Default)]
struct Geo {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    /// Vertex colours, on bark only.
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

/// The bark photograph is a metre across.
const BARK: f32 = 1.05;

impl Geo {
    fn v(&mut self, p: Vec3, n: Vec3, uv: [f32; 2]) -> u32 {
        self.pos.push(p.to_array());
        self.nrm.push(n.normalize_or(Vec3::Y).to_array());
        self.uv.push(uv);
        self.pos.len() as u32 - 1
    }
    fn mesh(self) -> Mesh {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.idx));
        if !self.col.is_empty() {
            m.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        }
        let _ = m.generate_tangents();
        m
    }

    /// The trunk, from under the ground to the top: roots that spread where it meets the earth, a
    /// girth that isn't quite round, and darker, greener bark near the ground. `luck` (0..1) makes
    /// each one its own.
    fn trunk(&mut self, axis_at: &dyn Fn(f32) -> Vec3, r0: f32, height: f32, sides: u32, luck: [f32; 3]) {
        let [a, b, c] = luck.map(|l| l * TAU);
        let roots = if luck[1] > 0.5 { 5.0 } else { 4.0 };
        let at = |y: f32, ang: f32| {
            let up = y.max(0.0);
            // Under the ground the roots keep spreading, so a slope never shows the end of them.
            let flare = (-up / 0.34).exp() + (-y).max(0.0) * 0.5;
            let root = ((ang * roots + a + (ang * 2.0 + b).sin() * 0.5).cos() * 0.5 + 0.5).powi(2);
            let lumps = 0.05 * (ang * 2.0 + b + up * 0.35).sin() + 0.028 * (ang * 5.0 + c - up * 0.8).sin();
            let r = (r0 * (1.0 - up / height).max(0.04) + 0.015) * (1.0 + lumps + flare * (0.14 + 0.5 * root));
            let mut p = axis_at(up) + Vec3::new(ang.cos(), 0.0, -ang.sin()) * r;
            p.y = y;
            p
        };
        let mut ys = vec![-0.6, -0.12, 0.05, 0.18, 0.34, 0.56, CHEST[0], CHEST[1], 2.5];
        ys.extend([0.3, 0.45, 0.6, 0.75, 0.88, 1.0].map(|t| height * t).into_iter().filter(|y| *y > 3.0));
        let reps = (TAU * r0 / BARK).round().max(1.0);
        let start = self.pos.len() as u32;
        for y in &ys {
            let low = 1.0 - (y / 1.1).clamp(0.0, 1.0);
            let shade = Vec3::ONE.lerp(Vec3::new(0.42, 0.46, 0.34), low * low);
            for s in 0..=sides {
                let ang = s as f32 / sides as f32 * TAU;
                // (The grain winds slowly up the tree, so the knots don't stack.)
                let n = (at(*y, ang + 0.02) - at(*y, ang - 0.02)).cross(at(y + 0.02, ang) - at(y - 0.02, ang));
                self.v(at(*y, ang), n, [s as f32 / sides as f32 * reps + luck[0] + y * 0.17, -y / BARK + luck[2]]);
                self.col.push([shade.x, shade.y, shade.z, 1.0]);
            }
        }
        let row = sides + 1;
        for ring in 0..ys.len() as u32 - 1 {
            for s in 0..sides {
                let i = start + ring * row + s;
                self.idx.extend([i, i + 1, i + row, i + 1, i + row + 1, i + row]);
            }
        }
    }

    /// Tapered tube from `a` to `b`, for branches and stubs.
    fn tube(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, sides: u32, rings: u32, v_off: f32) {
        let axis = (b - a).normalize_or(Vec3::Y);
        let side = if axis.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }.cross(axis).normalize();
        let up = axis.cross(side);
        let len = a.distance(b);
        let reps = (TAU * r0 / BARK).max(0.25);
        let start = self.pos.len() as u32;
        for ring in 0..=rings {
            let t = ring as f32 / rings as f32;
            let c = a.lerp(b, t);
            let r = r0 + (r1 - r0) * t;
            for s in 0..=sides {
                let ang = s as f32 / sides as f32 * TAU;
                let n = side * ang.cos() + up * ang.sin();
                self.v(c + n * r, n, [s as f32 / sides as f32 * reps, v_off + t * len / BARK]);
                // (Limbs are in the shade of their own needles.)
                let k = if r0 < 0.06 { 0.75 } else { 1.0 };
                self.col.push([0.5 * k, 0.48 * k, 0.45 * k, 1.0]);
            }
        }
        let row = sides + 1;
        for ring in 0..rings {
            for s in 0..sides {
                let i = start + ring * row + s;
                self.idx.extend([i, i + 1, i + row, i + 1, i + row + 1, i + row]);
            }
        }
    }

    /// One twig card. `along` points from the stem to the tip, `across` spans the card's width;
    /// `n` is the normal the whole card shades with.
    fn card(&mut self, stem: Vec3, along: Vec3, across: Vec3, len: f32, width: f32, twig: [f32; 4], n: Vec3) {
        let [u0, u1, v0, v1] = twig;
        let h = across * width * 0.5;
        let tip = stem + along * len;
        let a = self.v(stem - h, n, [u0, v1]);
        let b = self.v(stem + h, n, [u1, v1]);
        let c = self.v(tip + h, n, [u1, v0]);
        let d = self.v(tip - h, n, [u0, v0]);
        self.idx.extend([a, b, c, a, c, d]);
    }
}

pub struct TreeMeshes {
    pub bark: Mesh,
    pub needles: Mesh,
}

/// A fir about `height` metres tall.
pub fn fir(rng: &mut StdRng, height: f32) -> TreeMeshes {
    fir_of(rng, height, 1.0)
}

/// Every fir there is, with how wide (from the middle) and how tall each one stands.
pub fn firs() -> Vec<(TreeMeshes, Vec2)> {
    let mut rng = StdRng::seed_from_u64(42);
    (0..FIRS)
        .map(|_| {
            let h = rng.random_range(12.0..24.0);
            let t = fir(&mut rng, h);
            let mut size = Vec2::ZERO;
            if let Some(VertexAttributeValues::Float32x3(p)) = t.needles.attribute(Mesh::ATTRIBUTE_POSITION) {
                for p in p {
                    size = size.max(Vec2::new(p[0].abs(), p[1]));
                }
            }
            (t, size)
        })
        .collect()
}

/// Where a trunk's bark is at the height an axe goes in, all the way round, at two heights.
#[derive(Clone, Default)]
pub struct Girth([(f32, Vec<f32>); 2]);

impl Girth {
    /// The two rings of the trunk either side of chest height. (Not whatever sticks out of it.)
    pub fn of(bark: &Mesh) -> Self {
        let Some(VertexAttributeValues::Float32x3(p)) = bark.attribute(Mesh::ATTRIBUTE_POSITION) else { return default() };
        Self(CHEST.map(|y| (y, p.iter().skip_while(|p| p[1] != y).take_while(|p| p[1] == y).map(|p| p[0].hypot(p[2])).collect())))
    }

    /// From the middle to the bark at height `y`, looking along (sin `way`, cos `way`).
    pub fn at(&self, y: f32, way: f32) -> f32 {
        let [low, high] = &self.0;
        let round = |r: &[f32]| {
            let Some(n) = r.len().checked_sub(1).filter(|n| *n > 0) else { return 0.36 };
            let t = ((way - TAU / 4.0) / TAU).rem_euclid(1.0) * n as f32;
            let i = (t as usize).min(n - 1);
            r[i] + (r[i + 1] - r[i]) * (t - i as f32)
        };
        let (a, b) = (round(&low.1), round(&high.1));
        a + (b - a) * ((y - low.0) / (high.0 - low.0).max(0.01)).clamp(0.0, 1.0)
    }

    /// How thick to take it for, to walk into or shoot.
    pub fn most(&self) -> f32 {
        self.0[0].1.iter().copied().reduce(f32::max).unwrap_or(0.36)
    }
}

/// The rings of a trunk an axe goes in between.
const CHEST: [f32; 2] = [0.9, 1.5];

pub const FIRS: usize = 8;

/// Where a fir's picture is on the sheet of them (`assets/textures/far_firs`): u0, v0, u1, v1.
pub fn far_uv(nth: usize) -> [f32; 4] {
    let (x, y) = ((nth % 4) as f32 / 4.0, (nth / 4) as f32 / 2.0);
    [x, y, x + 1.0 / 4.0, y + 1.0 / 2.0]
}

/// `coarse` spaces the foliage out and makes each spray bigger to fill the gaps.
fn fir_of(rng: &mut StdRng, height: f32, coarse: f32) -> TreeMeshes {
    let mut bark = Geo::default();
    let mut nd = Geo::default();
    let r0 = 0.17 + height * 0.011;
    let lean = Vec3::new(rng.random_range(-0.15..0.15), 0.0, rng.random_range(-0.15..0.15));
    let axis_at = |y: f32| Vec3::new(lean.x * (y / height).powi(2), y, lean.z * (y / height).powi(2));
    // (Its own luck comes out of what's been rolled already, so nothing else on the map moves.)
    let luck = [lean.x * 91.7, lean.z * 77.3, height * 13.1].map(|v| v.rem_euclid(1.0));
    bark.trunk(&axis_at, r0, height, if coarse < 1.5 { 18 } else { 10 }, luck);

    let crown_base = height * rng.random_range(0.22..0.36);
    // Dead stubs on the bare lower trunk.
    let mut y = 1.4;
    while y < crown_base {
        for _ in 0..rng.random_range(1..4) {
            let a = rng.random_range(0.0..TAU);
            let dir = Vec3::new(a.cos(), rng.random_range(-0.35..0.05), a.sin()).normalize();
            let p = axis_at(y);
            let l = rng.random_range(0.25..0.9);
            bark.tube(p, p + dir * l, 0.032, 0.008, 5, 1, 0.0);
        }
        y += rng.random_range(0.5..0.9);
    }

    // Whorls of foliage branches.
    let mut y = crown_base;
    let mut whorl = 0;
    while y < height - 0.6 {
        let rel = (y - crown_base) / (height - crown_base); // 0 at the bottom of the crown, 1 at the top
        let count = rng.random_range(5..8);
        let spin = rng.random_range(0.0..TAU);
        for b in 0..count {
            let a = spin + b as f32 / count as f32 * TAU + rng.random_range(-0.3..0.3);
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let len = ((height - y) * rng.random_range(0.26..0.34)).clamp(0.45, 4.2);
            // Low branches sag, high ones reach up.
            let pitch = -0.38 + rel * 0.6 + rng.random_range(-0.08..0.08);
            let base = axis_at(y);
            let dir0 = (out * pitch.cos() + Vec3::Y * pitch.sin()).normalize();
            let side = Vec3::Y.cross(out).normalize();
            // The branch bends down along its length.
            let droop = 0.1 + (1.0 - rel) * 0.25;
            let point = |t: f32| base + dir0 * (len * t) - Vec3::Y * (droop * len * t * t);
            if len > 0.8 && coarse < 1.5 {
                bark.tube(point(0.0), point(0.85), 0.045, 0.012, 4, 2, 0.0);
            }
            let cards = ((len / (0.3 * coarse)).ceil() as i32).max(2);
            for c in 0..cards {
                let t = 0.12 + 0.88 * c as f32 / cards as f32;
                let stem = point(t * 0.92);
                let ahead = (point((t + 0.05).min(1.0)) - point(t.max(0.01) - 0.01)).normalize_or(dir0);
                let swing = if c % 2 == 0 { 1.0 } else { -1.0 } * rng.random_range(0.25..0.6);
                let along = Quat::from_axis_angle(Vec3::Y, swing) * ahead;
                let roll = rng.random_range(-0.35..0.35);
                let across = Quat::from_axis_angle(along, roll) * Vec3::Y.cross(along).normalize_or(side);
                let size = rng.random_range(0.85..1.25) * (0.55 + 0.45 * coarse) * (0.7 + 0.3 * (len / 2.0).min(1.0));
                // Shade as a soft cone: outward from the trunk, and upward.
                let radial = (stem - Vec3::new(base.x, stem.y, base.z)).normalize_or(out);
                let n = (radial * 0.75 + Vec3::Y * 0.65).normalize();
                let twig = TWIGS[rng.random_range(0..4)];
                nd.card(stem - along * size * 0.15, along, across, size, size * 0.95, twig, n);
                // A second, tilted layer gives each branch some thickness.
                let across2 = Quat::from_axis_angle(along, roll + if c % 2 == 0 { 0.7 } else { -0.7 }) * across;
                let twig2 = TWIGS[rng.random_range(0..5)];
                nd.card(stem - along * size * 0.05 - Vec3::Y * 0.05, along, across2, size * 0.8, size * 0.8, twig2, n);
            }
        }
        whorl += 1;
        y += rng.random_range(0.34..0.5) * (0.35 + 0.65 * coarse) * (1.0 - rel * 0.3);
    }
    let _ = whorl;
    // Leader: crossed upright cards at the top.
    let top = axis_at(height - 0.9);
    for k in 0..3 {
        let a = k as f32 / 3.0 * std::f32::consts::PI + rng.random_range(0.0..0.5);
        let across = Vec3::new(a.cos(), 0.0, a.sin());
        let n = Vec3::new(-a.sin(), 0.6, a.cos()).normalize();
        nd.card(top, Vec3::Y, across, 1.2, 0.8, TWIGS[rng.random_range(0..4)], n);
    }
    TreeMeshes { bark: bark.mesh(), needles: nd.mesh() }
}

#[cfg(test)]
mod tests {
    /// Every face of the wood looks the way its normals say: the limbs were once inside out, and
    /// shone white.
    #[test]
    fn no_wood_is_inside_out() {
        let mut g = Geo::default();
        for to in [Vec3::Y, Vec3::X, Vec3::new(-0.6, -0.3, 0.7)] {
            g.tube(Vec3::ZERO, to, 0.05, 0.02, 5, 2, 0.0);
        }
        g.trunk(&|y| Vec3::Y * y, 0.3, 9.0, 10, [0.3, 0.7, 0.2]);
        for t in g.idx.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(g.pos[i as usize]));
            let n = Vec3::from(g.nrm[t[0] as usize]) + Vec3::from(g.nrm[t[1] as usize]) + Vec3::from(g.nrm[t[2] as usize]);
            assert!((b - a).cross(c - a).dot(n) > 0.0, "{a} {b} {c}");
        }
    }

    use super::*;

    /// A picture read from the assets, to look up as the graphics card would.
    struct Sheet(image::RgbImage);
    impl Sheet {
        fn open(file: &str) -> Self {
            Self(image::open(format!("assets/textures/{file}.jpg")).unwrap().to_rgb8())
        }
        fn at(&self, uv: Vec2) -> Vec3 {
            let (w, h) = self.0.dimensions();
            let p = Vec2::new(uv.x.rem_euclid(1.0) * w as f32, uv.y.rem_euclid(1.0) * h as f32).as_uvec2();
            let c = self.0.get_pixel(p.x.min(w - 1), p.y.min(h - 1)).0;
            Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) / 255.0
        }
    }

    #[test]
    fn trunks_are_as_thick_as_they_look() {
        for (t, _) in firs() {
            let r = Girth::of(&t.bark).most();
            assert!((0.27..0.56).contains(&r) && r != 0.36, "{r}");
        }
    }

    /// Draws every fir from the side and saves the sheet that stands in for them far off:
    /// `cargo test --release bake_the_far_firs -- --ignored`
    #[test]
    #[ignore = "makes assets/textures/far_firs"]
    fn bake_the_far_firs() {
        const TILE: [usize; 2] = [512, 1024];
        /// Little pixels to a pixel, each way.
        const FINE: usize = 4;
        let (w, h) = (TILE[0] * FINE, TILE[1] * FINE);
        let twig = [Sheet::open("fir_twig/diff"), Sheet::open("fir_twig/arm"), Sheet::open("fir_twig/alpha")];
        let bark = [Sheet::open("fir_bark/diff"), Sheet::open("fir_bark/arm")];
        let linear = |c: Vec3| c.powf(2.2);
        let blank = || image::RgbImage::new(TILE[0] as u32 * 4, TILE[1] as u32 * 2);
        let (mut diff, mut nor, mut arm, mut alpha) = (blank(), blank(), blank(), blank());
        for (nth, (t, size)) in firs().into_iter().enumerate() {
            // Depth, colour, normal, and occlusion with roughness.
            let mut dots = vec![(f32::MIN, Vec3::ZERO, Vec3::ZERO, Vec2::ZERO); w * h];
            for (mesh, needles) in [(&t.bark, false), (&t.needles, true)] {
                let read = |a| match mesh.attribute(a) {
                    Some(VertexAttributeValues::Float32x3(v)) => v.iter().map(|v| Vec3::from(*v)).collect::<Vec<_>>(),
                    _ => vec![],
                };
                let (pos, nrm) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_NORMAL));
                let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else { panic!() };
                let tint = |i: usize| match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
                    Some(VertexAttributeValues::Float32x4(c)) => Vec3::new(c[i][0], c[i][1], c[i][2]),
                    _ => Vec3::new(0.694, 0.787, 0.694),
                };
                let idx: Vec<usize> = mesh.indices().unwrap().iter().collect();
                for t in idx.chunks(3) {
                    let on = |i: usize| Vec2::new((pos[i].x / size.x * 0.5 + 0.5) * w as f32, (1.0 - pos[i].y / size.y) * h as f32);
                    let [a, b, c] = [on(t[0]), on(t[1]), on(t[2])];
                    let area = (b - a).perp_dot(c - a);
                    if area.abs() < 1e-3 {
                        continue;
                    }
                    let (lo, hi) = (a.min(b).min(c).max(Vec2::ZERO), a.max(b).max(c).min(Vec2::new(w as f32, h as f32)));
                    for y in lo.y as usize..hi.y.ceil() as usize {
                        for x in lo.x as usize..hi.x.ceil() as usize {
                            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                            let k = Vec3::new((c - b).perp_dot(p - b), (a - c).perp_dot(p - c), (b - a).perp_dot(p - a)) / area;
                            if k.min_element() < 0.0 {
                                continue;
                            }
                            let at = pos[t[0]] * k.x + pos[t[1]] * k.y + pos[t[2]] * k.z;
                            let dot = &mut dots[y * w + x];
                            if at.z <= dot.0 {
                                continue;
                            }
                            let u = Vec2::from(uv[t[0]]) * k.x + Vec2::from(uv[t[1]]) * k.y + Vec2::from(uv[t[2]]) * k.z;
                            if needles && twig[2].at(u).x < 0.5 {
                                continue;
                            }
                            let set = if needles { &twig[..2] } else { &bark[..] };
                            let n = nrm[t[0]] * k.x + nrm[t[1]] * k.y + nrm[t[2]] * k.z;
                            let s = set[1].at(u);
                            // Dark in by the trunk and under the skirts, open at the tips.
                            let reach = (size.y - at.y).max(0.6) * 0.27;
                            let open = (at.xz().length() / reach.min(size.x)).clamp(0.0, 1.0);
                            let shade = 0.34 + 0.66 * open * open * (3.0 - 2.0 * open);
                            *dot = (at.z, linear(set[0].at(u)) * tint(t[0]), n.normalize_or(Vec3::Z), Vec2::new(shade * s.x, s.y));
                        }
                    }
                }
            }
            // Down to size.
            let mut small = vec![(Vec3::ZERO, Vec3::ZERO, Vec2::ZERO, 0.0f32); TILE[0] * TILE[1]];
            for (i, d) in dots.iter().enumerate().filter(|(_, d)| d.0 > f32::MIN) {
                let s = &mut small[i / w / FINE * TILE[0] + i % w / FINE];
                *s = (s.0 + d.1, s.1 + d.2, s.2 + d.3, s.3 + 1.0);
            }
            for s in &mut small {
                if s.3 > 0.0 {
                    *s = (s.0 / s.3, s.1 / s.3, s.2 / s.3, s.3 / (FINE * FINE) as f32);
                }
            }
            // The colours carry on past the edge, so none of the background shows round it.
            let mut known: Vec<bool> = small.iter().map(|s| s.3 > 0.0).collect();
            for _ in 0..40 {
                let (was, had) = (small.clone(), known.clone());
                for y in 0..TILE[1] {
                    for x in 0..TILE[0] {
                        let i = y * TILE[0] + x;
                        if had[i] {
                            continue;
                        }
                        let mut sum = (Vec3::ZERO, Vec3::ZERO, Vec2::ZERO, 0.0);
                        for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                            if nx < 0 || ny < 0 || nx >= TILE[0] as i32 || ny >= TILE[1] as i32 {
                                continue;
                            }
                            let j = ny as usize * TILE[0] + nx as usize;
                            if had[j] {
                                sum = (sum.0 + was[j].0, sum.1 + was[j].1, sum.2 + was[j].2, sum.3 + 1.0);
                            }
                        }
                        if sum.3 > 0.0 {
                            small[i] = (sum.0 / sum.3, sum.1 / sum.3, sum.2 / sum.3, 0.0);
                            known[i] = true;
                        }
                    }
                }
            }
            let n = small.iter().filter(|s| s.3 > 0.5).count() as f32;
            let usual = small.iter().filter(|s| s.3 > 0.5).fold((Vec3::ZERO, Vec3::ZERO, Vec2::ZERO), |t, s| (t.0 + s.0 / n, t.1 + s.1 / n, t.2 + s.2 / n));
            for (s, _) in small.iter_mut().zip(&known).filter(|(_, k)| !**k) {
                *s = (usual.0, usual.1, usual.2, 0.0);
            }
            let [u, v, ..] = far_uv(nth);
            let (x0, y0) = ((u * 4.0) as usize * TILE[0], (v * 2.0) as usize * TILE[1]);
            for (i, s) in small.iter().enumerate() {
                let (x, y) = ((x0 + i % TILE[0]) as u32, (y0 + i / TILE[0]) as u32);
                let px = |v: Vec3| image::Rgb((v.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).round().to_array().map(|c| c as u8));
                diff.put_pixel(x, y, px(s.0.powf(1.0 / 2.2)));
                nor.put_pixel(x, y, px(s.1.normalize_or(Vec3::Z).with_z(s.1.z.max(0.05)).normalize() * 0.5 + 0.5));
                arm.put_pixel(x, y, px(Vec3::new(s.2.x, s.2.y, 0.0)));
                // A needle's width of cover is enough to count at arm's length; keep that far off.
                alpha.put_pixel(x, y, px(Vec3::splat(s.3)));
            }
        }
        std::fs::create_dir_all("assets/textures/far_firs").unwrap();
        for (name, sheet) in [("diff", diff), ("nor", nor), ("arm", arm), ("alpha", alpha)] {
            let mut out = std::fs::File::create(format!("assets/textures/far_firs/{name}.jpg")).unwrap();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 94).encode_image(&sheet).unwrap();
        }
    }

    #[test]
    fn a_trunk_faces_out_and_spreads_at_its_foot() {
        let mut g = Geo::default();
        g.trunk(&|y| Vec3::Y * y, 0.33, 14.0, 18, [0.2, 0.7, 0.4]);
        for (p, n) in g.pos.iter().zip(&g.nrm) {
            let out = Vec3::new(p[0], 0.0, p[2]).normalize();
            assert!(Vec3::from_array(*n).dot(out) > 0.3, "{p:?} {n:?}");
        }
        for t in g.idx.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from_array(g.pos[i as usize]));
            let n = (b - a).cross(c - a);
            assert!(n.dot(Vec3::from_array(g.nrm[t[0] as usize])) > 0.0, "a face looks inwards");
        }
        let girth = |y: f32| g.pos.iter().filter(|p| (p[1] - y).abs() < 0.01).map(|p| p[0].hypot(p[2])).fold(0.0, f32::max);
        assert!(girth(0.05) > girth(2.5) * 1.3);
        let t = fir(&mut StdRng::seed_from_u64(3), 14.0);
        assert!(t.bark.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
    }
}
