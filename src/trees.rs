//! Procedural fir trees built the way game trees usually are: a tapered bark trunk plus layers of
//! alpha-tested "cards", each showing a photographed fir twig from Poly Haven's `fir_tree_01`
//! atlas. Branches come in whorls, droop towards the bottom and shorten towards the top, so the
//! silhouette reads as a real conifer while each tree stays around 1,500 triangles.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use rand::{Rng, rngs::StdRng};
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
    idx: Vec<u32>,
}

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
        let _ = m.generate_tangents();
        m
    }

    /// Tapered tube from `a` to `b` with bark UVs (about 0.8 m of bark per texture repeat).
    fn tube(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, sides: u32, rings: u32, v_off: f32) {
        let axis = (b - a).normalize_or(Vec3::Y);
        let side = if axis.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }.cross(axis).normalize();
        let up = axis.cross(side);
        let len = a.distance(b);
        let reps = ((TAU * r0) / 0.8).ceil().max(1.0);
        let start = self.pos.len() as u32;
        for ring in 0..=rings {
            let t = ring as f32 / rings as f32;
            let c = a.lerp(b, t);
            let r = r0 + (r1 - r0) * t;
            for s in 0..=sides {
                let ang = s as f32 / sides as f32 * TAU;
                let n = side * ang.cos() + up * ang.sin();
                self.v(c + n * r, n, [s as f32 / sides as f32 * reps, v_off + t * len / 1.2]);
            }
        }
        let row = sides + 1;
        for ring in 0..rings {
            for s in 0..sides {
                let i = start + ring * row + s;
                self.idx.extend([i, i + row, i + 1, i + 1, i + row, i + row + 1]);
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
    let mut bark = Geo::default();
    let mut nd = Geo::default();
    let r0 = 0.17 + height * 0.011;
    let lean = Vec3::new(rng.random_range(-0.15..0.15), 0.0, rng.random_range(-0.15..0.15));
    let axis_at = |y: f32| Vec3::new(lean.x * (y / height).powi(2), y, lean.z * (y / height).powi(2));
    // Trunk in three tapering pieces so it can follow the slight lean.
    let cuts = [-0.3, height * 0.35, height * 0.7, height];
    for w in cuts.windows(2) {
        let (ya, yb) = (w[0].max(0.0), w[1]);
        let ra = r0 * (1.0 - ya / height).max(0.04) + 0.02;
        let rb = r0 * (1.0 - yb / height).max(0.04) + 0.01;
        let mut a = axis_at(ya);
        if w[0] < 0.0 {
            a.y = w[0];
        }
        bark.tube(a, axis_at(yb), ra, rb, 10, 3, ya / 1.2);
    }

    let crown_base = height * rng.random_range(0.22..0.36);
    // Dead stubs on the bare lower trunk.
    let mut y = 1.4;
    while y < crown_base {
        for _ in 0..rng.random_range(1..4) {
            let a = rng.random_range(0.0..TAU);
            let dir = Vec3::new(a.cos(), rng.random_range(-0.35..0.05), a.sin()).normalize();
            let p = axis_at(y);
            let l = rng.random_range(0.25..0.9);
            bark.tube(p, p + dir * l, 0.035, 0.008, 4, 1, 0.0);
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
            if len > 0.8 {
                bark.tube(point(0.0), point(0.85), 0.045, 0.012, 4, 2, 0.0);
            }
            let cards = ((len / 0.3).ceil() as i32).max(2);
            for c in 0..cards {
                let t = 0.12 + 0.88 * c as f32 / cards as f32;
                let stem = point(t * 0.92);
                let ahead = (point((t + 0.05).min(1.0)) - point(t.max(0.01) - 0.01)).normalize_or(dir0);
                let swing = if c % 2 == 0 { 1.0 } else { -1.0 } * rng.random_range(0.25..0.6);
                let along = Quat::from_axis_angle(Vec3::Y, swing) * ahead;
                let roll = rng.random_range(-0.35..0.35);
                let across = Quat::from_axis_angle(along, roll) * Vec3::Y.cross(along).normalize_or(side);
                let size = rng.random_range(0.85..1.25) * (0.7 + 0.3 * (len / 2.0).min(1.0));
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
        y += rng.random_range(0.34..0.5) * (1.0 - rel * 0.3);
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
