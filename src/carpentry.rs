//! The shapes of base pieces, built board by board: framed timber walls, dry-stone and
//! sheet-steel ones, stairs, doors, benches, sandbags and the rest. `building.rs` places them.
//!
//! Every piece is a few meshes, one per material. Vertex colours give each board and bag its own
//! shade, so a wall doesn't look like one flat sheet.

use crate::building::{CELL, Make, Piece, WALL_H};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

/// What a part of a piece is made of.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Stuff {
    Planks,
    Stone,
    Steel,
    Iron,
    Cloth,
    /// Woven sacking: sandbags and rope.
    Sack,
    Water,
    Glow,
    /// The glass of a floodlight.
    Flood,
    /// Scanned machines, with their own textures: the generator, the radio and what's plugged into it.
    Genset,
    Radio,
    RadioBits,
    /// The crates, cupboard and safe you can put in a base.
    Stash,
    Ammo,
    Cupboard,
    MedBox,
    Safe,
    /// Plain colours, from the vertices: paint, leather, leaves. And dug earth.
    Paint,
    Leather,
    Leaf,
    Soil,
}

/// How far a wall stops short of the corner posts.
const HALF: f32 = CELL * 0.5 - 0.09;
/// How wide a board is.
const BOARD: f32 = 0.185;

/// The hole in a wall: x from, x to, y from, y to.
pub fn hole(piece: Piece) -> Option<[f32; 4]> {
    match piece {
        Piece::Doorway => Some([-0.6, 0.6, 0.0, 2.2]),
        Piece::Window => Some([-0.6, 0.6, 1.0, 2.2]),
        Piece::Loophole => Some([-0.7, 0.7, 1.36, 1.74]),
        _ => None,
    }
}

/// What's left of a wall round its hole, as rectangles: x from, x to, y from, y to.
pub fn round_hole(hole: Option<[f32; 4]>, half: f32) -> Vec<[f32; 4]> {
    let Some([x0, x1, y0, y1]) = hole else { return vec![[-half, half, 0.0, WALL_H]] };
    let mut v = vec![[-half, x0, 0.0, WALL_H], [x1, half, 0.0, WALL_H], [x0, x1, y1, WALL_H]];
    if y0 > 0.0 {
        v.push([x0, x1, 0.0, y0]);
    }
    v
}

/// One mesh in the making.
#[derive(Default)]
pub(crate) struct Form {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub col: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
    n: u32,
}

/// A filled sandbag lying along x: a pillow that's fat in the middle and flat where it's sewn shut at
/// each end, lumpy, and settled onto whatever's under it. No two seeds are the same shape, or cut
/// from the same bit of cloth. `rings` by `sides` faces.
pub fn sandbag(size: Vec3, seed: u32, rings: u32, sides: u32) -> (Vec<Vec3>, Vec<Vec3>, Vec<[f32; 2]>, Vec<u32>) {
    let sq = |x: f32, p: f32| x.signum() * x.abs().powf(p);
    let c = |k: u32| chance(seed, 60 + k);
    let (half, wide) = (size * 0.5, c(0) * 0.08);
    let at = |u: f32, a: f32| {
        let (s, k) = a.sin_cos();
        // Round in the middle, a flat lip at each end.
        let end = u.abs();
        let fat = (1.0 - end.powf(3.4)).max(0.0).powf(0.62);
        let deep = 0.84 + wide + 0.16 * (1.0 - end.powi(4));
        let lump = 1.0 + 0.045 * (u * 4.1 + c(1) * 6.0 + k * 1.7).sin() + 0.035 * (u * 7.3 + c(2) * 6.0 + s * 2.6).sin();
        // Puckers where the cloth is gathered into the seam.
        let pucker = 0.05 * (end - 0.55).max(0.0) * (a * 9.0 + c(3) * 6.0).sin();
        let y = sq(s, 0.8) * fat * if s < 0.0 { 0.9 } else { 1.0 };
        let droop = -0.35 * (end - 0.8).max(0.0);
        Vec3::new(u * half.x * (1.0 - 0.05 * k * k * end.powi(4)), (y * lump + 0.05 * s + pucker * s + droop) * half.y, sq(k, 0.72) * deep * lump * half.z)
    };
    let round = 2.0 * (size.y + size.z) * 0.86;
    let (u0, v0) = (c(4), c(5));
    let (mut pos, mut nrm, mut uv, mut idx) = (vec![], vec![], vec![], vec![]);
    for i in 0..=rings {
        // Closer together towards the ends, where it curves most.
        let u = sq((i as f32 / rings as f32 * 2.0 - 1.0).clamp(-1.0, 1.0), 0.7);
        for j in 0..=sides {
            let a = j as f32 / sides as f32 * TAU;
            let p = at(u, a);
            pos.push(p);
            nrm.push(Vec3::ZERO);
            uv.push([u0 + p.x / 0.5, v0 - j as f32 / sides as f32 * round / 0.5]);
        }
    }
    for i in 0..rings {
        for j in 0..sides {
            let a = i * (sides + 1) + j;
            let b = a + sides + 1;
            for t in [[a, b, a + 1], [a + 1, b, b + 1]] {
                let [p, q, r] = t.map(|k| pos[k as usize]);
                let n = (q - p).cross(r - p);
                t.iter().for_each(|k| nrm[*k as usize] += n);
                idx.extend(t);
            }
        }
    }
    // The cloth goes all the way round: its two edges are one.
    for i in 0..=rings {
        let (a, b) = ((i * (sides + 1)) as usize, (i * (sides + 1) + sides) as usize);
        (nrm[a], nrm[b]) = (nrm[a] + nrm[b], nrm[a] + nrm[b]);
    }
    nrm.iter_mut().for_each(|n: &mut Vec3| *n = n.normalize_or(Vec3::Y));
    (pos, nrm, uv, idx)
}

/// The same, as a mesh by itself.
pub fn sandbag_mesh(size: Vec3, seed: u32, rings: u32, sides: u32) -> Mesh {
    let (pos, nrm, uv, idx) = sandbag(size, seed, rings, sides);
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx));
    let _ = m.generate_tangents();
    m
}

/// A number from 0 to 1 that's always the same for the same `n` and `k`.
pub fn chance(n: u32, k: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0xC2B2_AE3D);
    ((h ^ (h >> 13)) & 0xFFFF) as f32 / 65535.0
}

/// Where one of the photo's nine planks starts, picked by a number from 0 to 1. The two with big
/// pale knots are left out: they'd show again and again across a wall.
fn plank(pick: f32) -> f32 {
    let i = [1.0, 2.0, 3.0, 4.0, 6.0, 7.0][(pick * 5.99) as usize];
    0.0605 + 0.1113 * i
}

const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

impl Form {
    /// One face: its middle, two half-edges, and the texture at -1 and +1 along each.
    fn face(&mut self, c: Vec3, u: Vec3, v: Vec3, uv: [Vec2; 2], shade: f32) {
        let n = u.cross(v).normalize_or(Vec3::Y);
        let base = self.pos.len() as u32;
        for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            self.pos.push((c + u * su + v * sv).to_array());
            self.nrm.push(n.to_array());
            self.uv.push([if su < 0.0 { uv[0].x } else { uv[1].x }, if sv < 0.0 { uv[0].y } else { uv[1].y }]);
            self.col.push([shade, shade, shade, 1.0]);
        }
        self.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// A length of timber. The grain follows its longest side, and each one is cut from its own
    /// plank of the photo (there are nine across it).
    pub fn board(&mut self, c: Vec3, size: Vec3, rot: Quat) {
        self.n += 1;
        let n = self.n;
        let along = if size.x >= size.y && size.x >= size.z { 0 } else if size.y >= size.z { 1 } else { 2 };
        // From the dark joint on one side of its plank to the one on the other. The joints between
        // boards come from the photo: real gaps are thinner than a pixel from across a room, and
        // break up into dots.
        let u0 = plank(chance(n, 1)) - 0.004;
        let v0 = chance(n, 2);
        let shade = 0.8 + 0.34 * chance(n, 3);
        for axis in 0..3 {
            let (l, t) = if axis == along { ((axis + 1) % 3, (axis + 2) % 3) } else { (along, 3 - axis - along) };
            for sign in [-1.0f32, 1.0] {
                let normal = AXES[axis] * sign;
                let mut across = AXES[t] * size[t] * 0.5;
                let up = AXES[l] * size[l] * 0.5;
                if across.cross(up).dot(normal) < 0.0 {
                    across = -across;
                }
                let w = 0.1193 * (size[t] / BOARD).min(1.0);
                let uv = [Vec2::new(u0, v0), Vec2::new(u0 + w, v0 + size[l] / 1.7)];
                // Ends and narrow edges are darker: mostly they face a neighbour across a thin gap.
                let dim = if axis == along { 0.72 } else if size[t] < 0.06 && size[axis] > 0.09 { 0.5 } else { 1.0 };
                self.face(c + rot * (normal * size[axis] * 0.5), rot * across, rot * up, uv, shade * dim);
            }
        }
    }

    /// A block whose texture is laid out by position, so blocks side by side join up. One repeat
    /// every `metres`; `turn` runs it the other way.
    pub fn block(&mut self, lo: Vec3, hi: Vec3, metres: f32, turn: bool, shade: f32) {
        let (c, h) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
        for (axis, u, v) in [(0, 2, 1), (1, 0, 2), (2, 0, 1)] {
            for sign in [-1.0f32, 1.0] {
                let normal = AXES[axis] * sign;
                let mid = c + normal * h[axis];
                let mut across = AXES[u] * h[u];
                let up = AXES[v] * h[v];
                if across.cross(up).dot(normal) < 0.0 {
                    across = -across;
                }
                let tex = |p: Vec3| {
                    let q = Vec2::new(p[u] + axis as f32 * 0.37, -p[v]) / metres;
                    if turn { Vec2::new(q.y, q.x) } else { q }
                };
                let (a, b) = (tex(mid - across - up), tex(mid + across + up));
                if turn {
                    // Texture x follows the height here, so each corner needs its own.
                    let base = self.pos.len() as u32;
                    for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                        let p = mid + across * su + up * sv;
                        self.pos.push(p.to_array());
                        self.nrm.push(normal.to_array());
                        self.uv.push(tex(p).to_array());
                        self.col.push([shade, shade, shade, 1.0]);
                    }
                    self.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                } else {
                    self.face(mid, across, up, [a, b], shade);
                }
            }
        }
    }

    /// A round pole from `a` to `b`, `ra` and `rb` thick at each end.
    pub fn pole(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32) {
        self.n += 1;
        let (n, shade) = (self.n, 0.8 + 0.3 * chance(self.n, 3));
        let dir = (b - a).normalize_or(Vec3::Y);
        let rot = Quat::from_rotation_arc(Vec3::Y, dir);
        let u0 = plank(chance(n, 1));
        let base = self.pos.len() as u32;
        let sides: u32 = if ra.max(rb) > 0.09 { 28 } else { 10 };
        for i in 0..=sides {
            let t = i as f32 / sides as f32;
            let out = rot * Vec3::new((t * TAU).cos(), 0.0, (t * TAU).sin());
            // Out along one plank of the photo and back, so there's no seam.
            let u = u0 + 0.1 * (1.0 - (2.0 * t - 1.0).abs());
            for (p, r, v) in [(a, ra, 0.0), (b, rb, (b - a).length() / 1.7)] {
                self.pos.push((p + out * r).to_array());
                self.nrm.push((out + dir * (ra - rb) / (b - a).length().max(0.01)).normalize().to_array());
                self.uv.push([u, v]);
                self.col.push([shade, shade, shade, 1.0]);
            }
        }
        for i in 0..sides {
            let k = base + i * 2;
            self.idx.extend_from_slice(&[k, k + 1, k + 2, k + 2, k + 1, k + 3]);
        }
        for (p, r, up) in [(a, ra, -1.0f32), (b, rb, 1.0)] {
            if r > 0.012 {
                self.cap(p, rot * Vec3::X * r, rot * Vec3::Z * r, dir * up, u0, shade * 0.75);
            }
        }
    }

    /// A round end.
    fn cap(&mut self, c: Vec3, x: Vec3, z: Vec3, n: Vec3, u0: f32, shade: f32) {
        let base = self.pos.len() as u32;
        let sides: u32 = if x.length() > 0.09 { 28 } else { 14 };
        for i in 0..sides {
            let (s, k) = (i as f32 / sides as f32 * TAU).sin_cos();
            self.pos.push((c + x * k + z * s).to_array());
            self.nrm.push(n.to_array());
            self.uv.push([u0 + 0.05 + 0.04 * k, 0.04 * s]);
            self.col.push([shade, shade, shade, 1.0]);
        }
        let out = z.cross(x).dot(n) > 0.0;
        for i in 1..sides - 1 {
            let (p, q) = if out { (i, i + 1) } else { (i + 1, i) };
            self.idx.extend_from_slice(&[base, base + q, base + p]);
        }
    }

    /// Something turned about the y axis: (height, radius) from the bottom up. `staves` gives it
    /// that many planks round.
    pub fn turned(&mut self, at: Vec3, profile: &[(f32, f32)], staves: u32, shade: f32) {
        let sides = staves.max(1) * if staves > 1 { 2 } else { 20 };
        // Which way each stretch of the profile faces (outwards, up), for one that goes up its
        // outside and down its inside.
        let facing: Vec<Vec2> = profile.windows(2).map(|w| Vec2::new(w[1].0 - w[0].0, w[0].1 - w[1].1).normalize_or(Vec2::X)).collect();
        // Rounded where it bends a little, crisp at an edge.
        let normal = |k: usize, other: Option<usize>| other.and_then(|o| facing.get(o)).filter(|n| n.dot(facing[k]) > 0.8).map_or(facing[k], |n| (*n + facing[k]).normalize());
        // Each stave has its own strip of the photo and its own shade.
        for i in 0..sides {
            let stave = i * staves.max(1) / sides;
            let (part, tone) = if staves > 1 { ((i % 2) as f32 * 0.5, shade * (0.8 + 0.3 * chance(stave, 9))) } else { (0.0, shade) };
            let u0 = plank(chance(stave, 5)) + 0.006;
            for k in 0..facing.len() {
                let base = self.pos.len() as u32;
                let ends = [(profile[k], normal(k, k.checked_sub(1))), (profile[k + 1], normal(k, Some(k + 1)))];
                for e in 0..2 {
                    let (s, c) = ((i + e) as f32 / sides as f32 * TAU).sin_cos();
                    for ((y, r), n) in ends {
                        self.pos.push((at + Vec3::new(c * r, y, s * r)).to_array());
                        self.nrm.push([c * n.x, n.y, s * n.x]);
                        self.uv.push([u0 + 0.1 * (part + e as f32 * 0.5).min(1.0), chance(stave, 6) + (y + r) / 1.7]);
                        self.col.push([tone, tone, tone, 1.0]);
                    }
                }
                self.idx.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
            }
        }
    }

    /// A stuffed bag: a box with everything rounded off, darker underneath and towards its ends.
    pub fn bag(&mut self, c: Vec3, size: Vec3, yaw: f32, tint: Vec3) {
        self.n += 1;
        let tone = 0.84 + 0.28 * chance(self.n, 3);
        let rot = Quat::from_rotation_y(yaw);
        let base = self.pos.len() as u32;
        const N: u32 = 18;
        const M: u32 = 10;
        let sq = |x: f32, p: f32| x.signum() * x.abs().powf(p);
        for j in 0..=M {
            let (sv, cv) = (j as f32 / M as f32 * std::f32::consts::PI - FRAC_PI_2).sin_cos();
            let cv = cv.max(0.0);
            for i in 0..=N {
                let (su, cu) = (i as f32 / N as f32 * TAU).sin_cos();
                let r = sq(cv, 0.55);
                let p = Vec3::new(sq(cu, 0.45) * r, sq(sv, 0.7), sq(su, 0.45) * r);
                let q = Vec3::new(sq(cu, 1.55) * sq(cv, 1.45), sq(sv, 1.3), sq(su, 1.55) * sq(cv, 1.45)) / size;
                // A little slump where the weight goes.
                let sag = 1.0 + 0.07 * (1.0 - p.y) * (1.0 - p.x.abs());
                let shade = tone * (0.62 + 0.38 * (p.y * 0.5 + 0.5)) * (1.0 - 0.22 * p.x.abs().powi(6));
                self.pos.push((c + rot * (p * size * 0.5 * Vec3::new(1.0, 1.0, sag))).to_array());
                self.nrm.push((rot * q.normalize_or(Vec3::Y)).to_array());
                self.uv.push([p.x * size.x, p.z * size.z + p.y * size.y]);
                self.col.push([tint.x * shade, tint.y * shade, tint.z * shade, 1.0]);
            }
        }
        for j in 0..M {
            for i in 0..N {
                let a = base + j * (N + 1) + i;
                let b = a + N + 1;
                self.idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }

    /// A sandbag (see [`sandbag`]), darker underneath and where it meets its neighbours.
    pub fn sandbag(&mut self, c: Vec3, size: Vec3, yaw: f32) {
        self.n += 1;
        let tone = 0.8 + 0.3 * chance(self.n, 3);
        let rot = Quat::from_rotation_y(yaw);
        let base = self.pos.len() as u32;
        let (pos, nrm, uv, idx) = sandbag(size, self.n, 12, 14);
        for (p, n) in pos.iter().zip(&nrm) {
            let q = *p / (size * 0.5);
            let shade = tone * (0.66 + 0.34 * (q.y * 0.5 + 0.5).clamp(0.0, 1.0)) * (1.0 - 0.25 * q.x.abs().powi(6));
            self.pos.push((c + rot * *p).to_array());
            self.nrm.push((rot * *n).to_array());
            self.col.push([shade, shade, shade, 1.0]);
        }
        self.uv.extend(uv);
        self.idx.extend(idx.iter().map(|i| base + i));
    }

    /// A sheet of cloth over a square of side `w`, seen from both sides. `y` is its height.
    fn sheet(&mut self, c: Vec3, w: f32, tint: Vec3, y: impl Fn(f32, f32) -> f32) {
        const N: u32 = 12;
        for side in [1.0f32, -1.0] {
            let base = self.pos.len() as u32;
            for j in 0..=N {
                for i in 0..=N {
                    let (a, b) = (i as f32 / N as f32 * 2.0 - 1.0, j as f32 / N as f32 * 2.0 - 1.0);
                    let slope = |da: f32, db: f32| (y(a + da, b + db) - y(a - da, b - db)) / (0.04 * w * 0.5);
                    let n = Vec3::new(-slope(0.02, 0.0), 1.0, -slope(0.0, 0.02)).normalize() * side;
                    let fold = 0.9 + 0.1 * ((a * 5.0 + b * 2.0).sin() * (b * 4.0).cos());
                    self.pos.push((c + Vec3::new(a * w * 0.5, y(a, b) + side * 0.002, b * w * 0.5)).to_array());
                    self.nrm.push(n.to_array());
                    self.uv.push([a * w * 0.5, b * w * 0.5]);
                    let t = tint * fold * if side > 0.0 { 1.0 } else { 0.7 };
                    self.col.push([t.x, t.y, t.z, 1.0]);
                }
            }
            for j in 0..N {
                for i in 0..N {
                    let a = base + j * (N + 1) + i;
                    let b = a + N + 1;
                    let tri = if side > 0.0 { [a, b, a + 1, a + 1, b, b + 1] } else { [a, a + 1, b, a + 1, b + 1, b] };
                    self.idx.extend_from_slice(&tri);
                }
            }
        }
    }

    fn finish(self) -> Mesh {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx));
        let _ = m.generate_tangents();
        m
    }
}

/// A piece in the making: one form for each material it uses.
#[derive(Default)]
pub(crate) struct Work(Vec<(Stuff, Form)>);

impl Work {
    pub fn of(&mut self, s: Stuff) -> &mut Form {
        let i = self.0.iter().position(|f| f.0 == s).unwrap_or_else(|| {
            // Start each material's count somewhere else, so they don't share a pattern.
            self.0.push((s, Form { n: self.0.len() as u32 * 50, ..default() }));
            self.0.len() - 1
        });
        &mut self.0[i].1
    }

    /// Weatherboards over a rectangle in the xy plane, each one's foot lapping the top of the one
    /// below, so every board throws a line of shadow. They face +z.
    fn weatherboards(&mut self, [x0, x1, y0, y1]: [f32; 4], z: f32) {
        if x1 - x0 < 0.02 || y1 - y0 < 0.02 {
            return;
        }
        let rows = ((y1 - y0) / BOARD).round().max(1.0);
        let w = (y1 - y0) / rows;
        for i in 0..rows as u32 {
            let f = self.of(Stuff::Planks);
            let tilt = Quat::from_rotation_x(-0.085 + (chance(f.n, 11) - 0.5) * 0.02);
            f.board(Vec3::new((x0 + x1) * 0.5, y0 + (i as f32 + 0.5) * w, z), Vec3::new(x1 - x0, w + 0.012, 0.02), tilt);
        }
    }

    /// Boards laid edge to edge over a rectangle in the xy plane, `z` their middle. `upright` runs
    /// them up instead of across.
    pub fn boarding(&mut self, [x0, x1, y0, y1]: [f32; 4], z: f32, thick: f32, upright: bool) {
        let (len, deep) = if upright { (y1 - y0, x1 - x0) } else { (x1 - x0, y1 - y0) };
        if len < 0.02 || deep < 0.02 {
            return;
        }
        let rows = (deep / BOARD).round().max(1.0);
        let w = deep / rows;
        for i in 0..rows as u32 {
            let mid = (i as f32 + 0.5) * w;
            let f = self.of(Stuff::Planks);
            let (c, size) = if upright {
                (Vec3::new(x0 + mid, (y0 + y1) * 0.5, z), Vec3::new(w, len, thick))
            } else {
                (Vec3::new((x0 + x1) * 0.5, y0 + mid, z), Vec3::new(len, w, thick))
            };
            f.board(c, size, Quat::IDENTITY);
        }
    }

    pub fn beam(&mut self, a: Vec3, b: Vec3, w: f32, d: f32) {
        let dir = b - a;
        self.of(Stuff::Planks).board((a + b) * 0.5, Vec3::new(w, dir.length(), d), Quat::from_rotation_arc(Vec3::Y, dir.normalize()));
    }

    pub fn bar(&mut self, lo: Vec3, hi: Vec3) {
        self.of(Stuff::Iron).block(lo, hi, 1.0, false, 1.0);
    }

    /// An iron strap across the outside of something, bolted every so often.
    pub fn strap(&mut self, [x0, x1, y0, y1]: [f32; 4], z: f32, every: f32) {
        self.bar(Vec3::new(x0, y0, z - 0.006), Vec3::new(x1, y1, z + 0.007));
        let n = ((x1 - x0) / every).ceil().max(1.0);
        for i in 0..n as u32 {
            self.bolt(Vec3::new(x0 + (x1 - x0) * (i as f32 + 0.5) / n, (y0 + y1) * 0.5, z + 0.006), 0.016);
        }
    }

    /// The head of a bolt, sticking out towards +z.
    pub fn bolt(&mut self, at: Vec3, r: f32) {
        self.of(Stuff::Iron).pole(at, at + Vec3::Z * r * 0.75, r, r * 0.8);
        self.of(Stuff::Iron).cap(at + Vec3::Z * r * 0.75, Vec3::X * r * 0.8, Vec3::NEG_Y * r * 0.8, Vec3::Z, 0.5, 1.25);
    }

    /// Armour plate over a rectangle, in pieces about a metre across with a bolt at every corner.
    pub fn plates(&mut self, [x0, x1, y0, y1]: [f32; 4], z: f32) {
        if x1 - x0 < 0.05 || y1 - y0 < 0.05 {
            return;
        }
        let (nx, ny) = (((x1 - x0) / 0.95).round().max(1.0), ((y1 - y0) / 0.9).round().max(1.0));
        let (dx, dy) = ((x1 - x0) / nx, (y1 - y0) / ny);
        for i in 0..nx as u32 {
            for j in 0..ny as u32 {
                let lo = Vec2::new(x0 + i as f32 * dx + 0.007, y0 + j as f32 * dy + 0.007);
                let hi = lo + Vec2::new(dx, dy) - 0.014;
                let f = self.of(Stuff::Steel);
                let luck = chance(f.n, 57);
                f.block(lo.extend(z - 0.03), hi.extend(z + 0.004 + luck * 0.012), 1.5, false, 0.55 + 0.22 * luck);
                let e = Vec2::new(dx, dy).min(Vec2::splat(0.5)) * 0.14;
                for c in [lo + e, hi - e, Vec2::new(lo.x + e.x, hi.y - e.y), Vec2::new(hi.x - e.x, lo.y + e.y)] {
                    self.bolt(c.extend(z + 0.004 + luck * 0.012), 0.021);
                }
            }
        }
    }

    pub fn done(self) -> Vec<(Stuff, Mesh)> {
        self.0.into_iter().map(|(s, f)| (s, f.finish())).collect()
    }
}

/// A wall of any make: its outside faces +z.
fn wall(w: &mut Work, piece: Piece, make: Make) {
    let hole = hole(piece);
    match make {
        Make::Bound => {
            // The timber wall, with iron strapped across the outside of it and up its ends.
            wall(w, piece, Make::Wood);
            for y in [0.34, 1.18, 1.98, 2.5] {
                for r in round_hole(hole, HALF) {
                    if r[2] < y - 0.05 && r[3] > y + 0.05 {
                        w.strap([r[0], r[1], y - 0.045, y + 0.045], 0.103, 0.4);
                    }
                }
            }
            for x in [-HALF + 0.05, HALF - 0.05] {
                w.bar(Vec3::new(x - 0.05, 0.02, 0.098), Vec3::new(x + 0.05, WALL_H - 0.02, 0.112));
            }
            return;
        }
        Make::Armour => {
            // Steel behind, with plates bolted over it, no two quite the same colour, and girders
            // up the inside.
            wall(w, piece, Make::Steel);
            for r in round_hole(hole, HALF - 0.06) {
                w.plates([r[0], r[1], r[2].max(0.08), r[3].min(WALL_H - 0.08)], 0.074);
            }
            for x in [-1.05, 1.05] {
                w.bar(Vec3::new(x - 0.07, 0.0, -0.19), Vec3::new(x + 0.07, WALL_H, -0.17));
                w.bar(Vec3::new(x - 0.012, 0.0, -0.17), Vec3::new(x + 0.012, WALL_H, -0.075));
            }
            return;
        }
        Make::Wood => {
            // Weatherboards outside, over sheathing that shows between the studs inside.
            for (i, r) in round_hole(hole, HALF).into_iter().enumerate() {
                // Beside a hole, the rows line up with it: cut them where it starts and ends.
                let mut cuts = vec![r[2], r[3]];
                if let (Some(h), true) = (hole, i < 2) {
                    cuts.extend([h[2], h[3]].into_iter().filter(|y| *y > 0.05));
                }
                cuts.sort_by(f32::total_cmp);
                for y in cuts.windows(2) {
                    w.weatherboards([r[0], r[1], y[0], y[1]], 0.085);
                }
                let from = w.of(Stuff::Planks).col.len();
                w.boarding(r, 0.056, 0.012, false);
                for c in &mut w.of(Stuff::Planks).col[from..] {
                    c[..3].iter_mut().for_each(|v| *v *= 0.66);
                }
            }
            // The frame inside: a plate top and bottom, and studs, broken where the hole is.
            let studs = (-2..=2).map(|i| i as f32 * (HALF - 0.035) / 2.0);
            for x in studs {
                match hole {
                    Some([x0, x1, y0, y1]) if x > x0 - 0.05 && x < x1 + 0.05 => {
                        if y0 > 0.3 {
                            w.beam(Vec3::new(x, 0.08, -0.02), Vec3::new(x, y0, -0.02), 0.07, 0.13);
                        }
                        w.beam(Vec3::new(x, y1, -0.02), Vec3::new(x, WALL_H - 0.08, -0.02), 0.07, 0.13);
                    }
                    _ => w.beam(Vec3::new(x, 0.08, -0.02), Vec3::new(x, WALL_H - 0.08, -0.02), 0.07, 0.13),
                }
            }
            let f = w.of(Stuff::Planks);
            f.board(Vec3::new(0.0, WALL_H - 0.04, -0.01), Vec3::new(HALF * 2.0, 0.08, 0.16), Quat::IDENTITY);
            match hole {
                Some([x0, x1, y0, _]) if y0 < 0.01 => {
                    for (a, b) in [(-HALF, x0), (x1, HALF)] {
                        f.board(Vec3::new((a + b) * 0.5, 0.04, -0.02), Vec3::new(b - a, 0.08, 0.13), Quat::IDENTITY);
                    }
                }
                _ => f.board(Vec3::new(0.0, 0.04, -0.02), Vec3::new(HALF * 2.0, 0.08, 0.13), Quat::IDENTITY),
            }
            // One long brace inside a plain wall.
            if hole.is_none() {
                w.beam(Vec3::new(-HALF + 0.1, 0.12, -0.075), Vec3::new(HALF - 0.1, WALL_H - 0.12, -0.075), 0.1, 0.03);
            }
        }
        Make::Stone => {
            for r in round_hole(hole, HALF) {
                w.of(Stuff::Stone).block(Vec3::new(r[0], r[2], -0.13), Vec3::new(r[1], r[3] - 0.05, 0.13), 1.9, false, 1.0);
            }
            w.of(Stuff::Planks).board(Vec3::new(0.0, WALL_H - 0.025, 0.0), Vec3::new(HALF * 2.0, 0.05, 0.3), Quat::IDENTITY);
        }
        Make::Steel => {
            for r in round_hole(hole, HALF) {
                w.of(Stuff::Steel).block(Vec3::new(r[0], r[2], -0.045), Vec3::new(r[1], r[3], 0.045), 1.5, true, 1.0);
            }
            // An angle-iron frame and two straps, bolted on both sides.
            for y in [0.035, WALL_H - 0.035] {
                match hole {
                    Some([x0, x1, y0, _]) if y0 < 0.01 && y < 1.0 => {
                        w.bar(Vec3::new(-HALF, y - 0.035, -0.07), Vec3::new(x0, y + 0.035, 0.07));
                        w.bar(Vec3::new(x1, y - 0.035, -0.07), Vec3::new(HALF, y + 0.035, 0.07));
                    }
                    _ => w.bar(Vec3::new(-HALF, y - 0.035, -0.07), Vec3::new(HALF, y + 0.035, 0.07)),
                }
            }
            for x in [-HALF + 0.03, HALF - 0.03] {
                w.bar(Vec3::new(x - 0.03, 0.07, -0.07), Vec3::new(x + 0.03, WALL_H - 0.07, 0.07));
            }
            for y in [0.62, 2.42] {
                for r in round_hole(hole, HALF) {
                    if r[2] < y - 0.05 && r[3] > y + 0.05 {
                        for z in [-0.056, 0.056] {
                            w.bar(Vec3::new(r[0], y - 0.05, z - 0.008), Vec3::new(r[1], y + 0.05, z + 0.008));
                            let bolts = ((r[1] - r[0]) / 0.42).ceil();
                            for i in 0..bolts as u32 {
                                let x = r[0] + (r[1] - r[0]) * (i as f32 + 0.5) / bolts;
                                w.bar(Vec3::new(x - 0.014, y - 0.014, z - 0.016), Vec3::new(x + 0.014, y + 0.014, z + 0.016));
                            }
                        }
                    }
                }
            }
        }
    }
    // Trim round the hole, in timber or iron.
    if let Some([x0, x1, y0, y1]) = hole {
        let deep = if make == Make::Stone { 0.32 } else { 0.25 };
        let mut trim = |c: Vec3, size: Vec3| match make {
            Make::Steel => w.bar(c - size * 0.5, c + size * 0.5),
            _ => w.of(Stuff::Planks).board(c, size, Quat::IDENTITY),
        };
        let t = 0.05;
        for x in [x0 + t * 0.5 - 0.02, x1 - t * 0.5 + 0.02] {
            trim(Vec3::new(x, (y0 + y1) * 0.5, 0.0), Vec3::new(t, y1 - y0, deep));
        }
        trim(Vec3::new(0.0, y1 + 0.03, 0.0), Vec3::new(x1 - x0 + 0.22, 0.1, deep + 0.02));
        if y0 > 0.0 {
            trim(Vec3::new(0.0, y0 - 0.01, 0.0), Vec3::new(x1 - x0 + 0.14, 0.05, deep + 0.09));
        }
    }
}

/// A corner post, where walls meet.
pub fn post(make: Make) -> Vec<(Stuff, Mesh)> {
    let mut w = Work::default();
    match make {
        Make::Wood => w.of(Stuff::Planks).board(Vec3::Y * WALL_H * 0.5, Vec3::new(0.23, WALL_H, 0.23), Quat::IDENTITY),
        Make::Stone => w.of(Stuff::Stone).block(Vec3::new(-0.18, 0.0, -0.18), Vec3::new(0.18, WALL_H, 0.18), 1.9, false, 0.95),
        Make::Steel => w.bar(Vec3::new(-0.1, 0.0, -0.1), Vec3::new(0.1, WALL_H, 0.1)),
        Make::Bound => {
            w.of(Stuff::Planks).board(Vec3::Y * WALL_H * 0.5, Vec3::new(0.23, WALL_H, 0.23), Quat::IDENTITY);
            for y in [0.34, 1.18, 1.98, 2.5] {
                w.bar(Vec3::new(-0.124, y - 0.045, -0.124), Vec3::new(0.124, y + 0.045, 0.124));
            }
        }
        Make::Armour => {
            w.bar(Vec3::new(-0.13, 0.0, -0.13), Vec3::new(0.13, WALL_H, 0.13));
            for y in [0.02, WALL_H - 0.14] {
                w.of(Stuff::Steel).block(Vec3::new(-0.16, y, -0.16), Vec3::new(0.16, y + 0.12, 0.16), 1.5, false, 0.6);
            }
        }
    }
    w.done()
}

/// A post between lengths of fence.
pub fn fence_post(make: Make) -> Vec<(Stuff, Mesh)> {
    let mut w = Work::default();
    crate::homestead::fence_post(&mut w, make);
    w.done()
}

/// Everything a piece is made of, in its own space.
pub fn shape(piece: Piece, make: Make, depth: f32) -> Vec<(Stuff, Mesh)> {
    let mut w = Work::default();
    let id = Quat::IDENTITY;
    match piece {
        Piece::Foundation => {
            let h = CELL * 0.5;
            w.of(Stuff::Stone).block(Vec3::new(-h, -depth, -h), Vec3::new(h, -0.05, h), 1.9, false, 0.92);
            deck(&mut w, 0.0);
        }
        Piece::Wall | Piece::Doorway | Piece::Window | Piece::Loophole => wall(&mut w, piece, make),
        Piece::Floor => {
            deck(&mut w, 0.2);
            let h = CELL * 0.5;
            w.of(Stuff::Planks).block(Vec3::new(-h, 0.142, -h), Vec3::new(h, 0.152, h), 1.7, false, 0.55);
            for i in 0..6 {
                let x = -h + 0.25 + i as f32 * 0.5;
                w.of(Stuff::Planks).board(Vec3::new(x, 0.075, 0.0), Vec3::new(0.07, 0.135, CELL - 0.1), id);
            }
            for s in [-1.0, 1.0] {
                w.of(Stuff::Planks).board(Vec3::new(0.0, 0.08, s * (h - 0.025)), Vec3::new(CELL, 0.145, 0.05), id);
                w.of(Stuff::Planks).board(Vec3::new(s * (h - 0.025), 0.08, 0.0), Vec3::new(0.05, 0.145, CELL - 0.1), id);
            }
        }
        Piece::Door => door(&mut w, make),
        Piece::Pitch => pitch(&mut w),
        Piece::Stairs => stairs(&mut w),
        Piece::Campfire => {
            for i in 0..9 {
                let a = i as f32 / 9.0 * TAU;
                w.of(Stuff::Stone).block(Vec3::new(a.cos() * 0.5 - 0.1, 0.0, a.sin() * 0.5 - 0.1), Vec3::new(a.cos() * 0.5 + 0.1, 0.16, a.sin() * 0.5 + 0.1), 1.9, false, 1.0);
            }
        }
        Piece::Storage if make == Make::Steel => {
            // Plate, folded and welded: pressed ribs down the sides, a lid with a lip, two catches.
            for (lo, hi) in [([-0.5, 0.045, -0.29], [0.5, 0.075, 0.29]), ([-0.5, 0.045, -0.29], [0.5, 0.5, -0.27]), ([-0.5, 0.045, 0.27], [0.5, 0.5, 0.29]), ([-0.5, 0.045, -0.27], [-0.48, 0.5, 0.27]), ([0.48, 0.045, -0.27], [0.5, 0.5, 0.27])] {
                w.of(Stuff::Steel).block(lo.into(), hi.into(), 0.8, false, 0.86);
            }
            w.of(Stuff::Steel).block(Vec3::new(-0.52, 0.505, -0.31), Vec3::new(0.52, 0.6, 0.31), 0.8, true, 1.0);
            for s in [-1.0f32, 1.0] {
                for x in [-0.36, -0.12, 0.12, 0.36] {
                    let z = [s * 0.285, s * 0.305];
                    w.of(Stuff::Steel).block(Vec3::new(x - 0.045, 0.1, z[0].min(z[1])), Vec3::new(x + 0.045, 0.44, z[0].max(z[1])), 0.8, true, 1.0);
                }
                // Skids, corner irons, and a handle at each end.
                w.bar(Vec3::new(s * 0.36 - 0.05, 0.0, -0.3), Vec3::new(s * 0.36 + 0.05, 0.046, 0.3));
                for z in [-1.0f32, 1.0] {
                    w.bar(Vec3::new(s * 0.49 - 0.02, 0.045, z * 0.28 - 0.02), Vec3::new(s * 0.49 + 0.02, 0.5, z * 0.28 + 0.02));
                }
                let x = s * 0.535;
                w.of(Stuff::Iron).pole(Vec3::new(x, 0.34, -0.1), Vec3::new(x, 0.34, 0.1), 0.011, 0.011);
                for z in [-0.1, 0.1] {
                    w.of(Stuff::Iron).pole(Vec3::new(s * 0.495, 0.36, z), Vec3::new(x, 0.34, z), 0.011, 0.011);
                }
                w.bar(Vec3::new(s * 0.24 - 0.03, 0.41, 0.3), Vec3::new(s * 0.24 + 0.03, 0.56, 0.325));
            }
        }
        Piece::Storage => {
            if make == Make::Stone {
                // Iron up every corner and round top and bottom, and a third strap with a lock on it.
                for s in [-1.0f32, 1.0] {
                    for z in [-1.0f32, 1.0] {
                        w.bar(Vec3::new(s * 0.49 - 0.032, 0.01, z * 0.292 - 0.03), Vec3::new(s * 0.49 + 0.032, 0.552, z * 0.292 + 0.03));
                    }
                    for y in [0.03, 0.49] {
                        let z = s * 0.312;
                        w.bar(Vec3::new(-0.5, y, z - 0.01), Vec3::new(0.5, y + 0.045, z + 0.01));
                        w.bar(Vec3::new(s * 0.518 - 0.006, y, -0.3), Vec3::new(s * 0.518 + 0.006, y + 0.045, 0.3));
                    }
                    w.bar(Vec3::new(s * 0.525 - 0.012, 0.545, -0.322), Vec3::new(s * 0.525 + 0.012, 0.598, 0.322));
                }
                w.bar(Vec3::new(-0.035, 0.588, -0.325), Vec3::new(0.035, 0.597, 0.33));
                w.bar(Vec3::new(-0.05, 0.36, 0.322), Vec3::new(0.05, 0.47, 0.35));
            }
            for s in [-1.0, 1.0] {
                w.boarding([-0.5, 0.5, 0.02, 0.54], s * 0.28, 0.03, false);
                for x in [-0.44, 0.44] {
                    w.of(Stuff::Planks).board(Vec3::new(x, 0.28, s * 0.305), Vec3::new(0.08, 0.52, 0.025), id);
                }
                for i in 0..3 {
                    w.of(Stuff::Planks).board(Vec3::new(s * 0.5, 0.107 + i as f32 * 0.173, 0.0), Vec3::new(0.03, 0.166, 0.56), id);
                }
            }
            for i in 0..3 {
                w.of(Stuff::Planks).board(Vec3::new(0.0, 0.57, -0.213 + i as f32 * 0.213), Vec3::new(1.06, 0.04, 0.206), id);
            }
            w.of(Stuff::Planks).board(Vec3::new(0.0, 0.04, 0.0), Vec3::new(0.97, 0.03, 0.53), id);
            // Straps over the lid, a hasp, and carrying handles.
            for x in [-0.3, 0.3] {
                w.bar(Vec3::new(x - 0.025, 0.588, -0.325), Vec3::new(x + 0.025, 0.594, 0.325));
                w.bar(Vec3::new(x - 0.025, 0.36, 0.32), Vec3::new(x + 0.025, 0.594, 0.326));
            }
            w.bar(Vec3::new(-0.04, 0.42, 0.296), Vec3::new(0.04, 0.6, 0.312));
            for s in [-1.0f32, 1.0] {
                w.bar(Vec3::new(s * 0.54 - 0.012, 0.36, -0.1), Vec3::new(s * 0.54 + 0.012, 0.385, 0.1));
            }
        }
        Piece::Workbench => workbench(&mut w),
        Piece::SleepingBag => {
            let f = w.of(Stuff::Cloth);
            f.bag(Vec3::new(0.0, 0.035, 0.0), Vec3::new(0.78, 0.06, 2.0), 0.0, Vec3::new(0.105, 0.1, 0.082));
            for i in 0..6 {
                f.bag(Vec3::new(0.0, 0.1, -0.5 + i as f32 * 0.27), Vec3::new(0.66 - i as f32 * 0.025, 0.13, 0.31), 0.0, Vec3::new(0.05, 0.066, 0.034));
            }
            f.bag(Vec3::new(0.0, 0.12, -0.8), Vec3::new(0.5, 0.13, 0.3), 0.0, Vec3::new(0.15, 0.125, 0.088));
        }
        Piece::Sandbags => {
            // Seven courses laid like brick, the bottom ones two deep: enough to kneel behind.
            for row in 0..7 {
                let y = 0.08 + row as f32 * 0.152;
                let (n, off) = if row % 2 == 0 { (4, 0.0) } else { (3, 0.0) };
                let deep: &[f32] = if row < 3 { &[-0.13, 0.13] } else { &[0.0] };
                for (k, z) in deep.iter().enumerate() {
                    for i in 0..n {
                        let x = (i as f32 - (n as f32 - 1.0) * 0.5) * 0.48 + off;
                        let f = w.of(Stuff::Sack);
                        let j = |q: u32| chance(f.n + 1, 20 + q) - 0.5;
                        let (at, yaw) = (Vec3::new(x + j(0) * 0.03, y + j(1) * 0.008, z + j(2) * 0.03), j(3) * 0.12);
                        f.sandbag(at, Vec3::new(0.54, 0.195, if row < 3 { 0.33 } else { 0.37 }), yaw + k as f32 * 0.02);
                    }
                }
            }
        }
        Piece::Stakes => {
            let f = w.of(Stuff::Planks);
            f.pole(Vec3::new(-1.12, 0.52, 0.0), Vec3::new(1.12, 0.52, 0.0), 0.075, 0.065);
            for i in 0..9 {
                let x = -1.0 + i as f32 * 0.25;
                let s = if i % 2 == 0 { 1.0 } else { -1.0 };
                let wild = (chance(i, 40) - 0.5) * 0.14;
                let (foot, neck) = (Vec3::new(x, 0.0, -0.5 * s), Vec3::new(x + wild, 0.94, 0.38 * s));
                f.pole(foot, neck, 0.05, 0.043);
                f.pole(neck, neck + (neck - foot).normalize() * 0.24, 0.043, 0.004);
            }
            // Rope round each crossing.
            for i in 0..9 {
                let x = -1.0 + i as f32 * 0.25;
                w.of(Stuff::Cloth).bag(Vec3::new(x, 0.53, 0.0), Vec3::new(0.1, 0.2, 0.2), 0.0, Vec3::new(0.16, 0.115, 0.065));
            }
        }
        Piece::Lantern => {
            let f = w.of(Stuff::Planks);
            f.pole(Vec3::ZERO, Vec3::Y * 2.05, 0.05, 0.04);
            f.pole(Vec3::new(0.0, 1.95, 0.05), Vec3::new(0.0, 1.95, -0.42), 0.028, 0.022);
            f.pole(Vec3::new(0.0, 1.62, -0.03), Vec3::new(0.0, 1.93, -0.3), 0.02, 0.02);
            for i in 0..5 {
                let a = i as f32 / 5.0 * TAU + 0.3;
                w.of(Stuff::Stone).block(Vec3::new(a.cos() * 0.11 - 0.07, 0.0, a.sin() * 0.11 - 0.07), Vec3::new(a.cos() * 0.11 + 0.07, 0.11, a.sin() * 0.11 + 0.07), 1.9, false, 1.0);
            }
            let at = LAMP;
            let f = w.of(Stuff::Iron);
            f.turned(at, &[(-0.12, 0.0), (-0.12, 0.062), (-0.075, 0.062), (-0.07, 0.045)], 1, 1.0);
            f.turned(at, &[(0.045, 0.045), (0.05, 0.062), (0.085, 0.035), (0.1, 0.0)], 1, 1.0);
            for i in 0..4 {
                let a = i as f32 / 4.0 * TAU + FRAC_PI_4;
                f.pole(at + Vec3::new(a.cos() * 0.055, -0.08, a.sin() * 0.055), at + Vec3::new(a.cos() * 0.055, 0.05, a.sin() * 0.055), 0.004, 0.004);
            }
            f.pole(at + Vec3::Y * 0.09, Vec3::new(0.0, 1.94, at.z), 0.005, 0.005);
            w.of(Stuff::Glow).turned(at, &[(-0.07, 0.038), (-0.04, 0.046), (0.01, 0.046), (0.045, 0.038)], 1, 1.0);
        }
        Piece::RainBarrel => {
            w.of(Stuff::Planks).turned(Vec3::ZERO, &[(0.0, 0.0), (0.0, 0.27), (0.2, 0.305), (0.45, 0.32), (0.7, 0.305), (0.9, 0.27), (0.9, 0.245), (0.7, 0.275)], 15, 1.0);
            for (y, r) in [(0.1, 0.292), (0.3, 0.317), (0.6, 0.317), (0.8, 0.292)] {
                w.of(Stuff::Iron).turned(Vec3::Y * (y - 0.02), &[(0.0, r), (0.0, r + 0.006), (0.04, r + 0.006), (0.04, r)], 1, 1.0);
            }
            let f = w.of(Stuff::Water);
            f.cap(Vec3::Y * 0.8, Vec3::X * 0.262, Vec3::Z * 0.262, Vec3::Y, 0.0, 1.0);
            // A tarp slung between four poles, low in the middle, over the barrel.
            for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let tall = if z < 0.0 { 1.95 } else { 1.72 };
                w.of(Stuff::Planks).pole(Vec3::new(x * 0.66, 0.0, z * 0.66), Vec3::new(x * 0.6, tall, z * 0.6), 0.03, 0.024);
            }
            w.of(Stuff::Cloth).sheet(Vec3::ZERO, 1.24, Vec3::new(0.055, 0.07, 0.045), |a, b| {
                let edge = 1.8 - 0.11 * b;
                let r = (a * a + b * b).sqrt().min(1.0);
                let droop = 0.07 * (1.0 - a * a).max(0.0) * b.abs().powi(4) + 0.07 * (1.0 - b * b).max(0.0) * a.abs().powi(4);
                edge - droop - 0.66 * (1.0 - r).powf(1.5)
            });
        }
        Piece::Generator => {
            // The engine stands on a pallet, off the wet ground (`building.rs` adds the engine).
            for z in [-0.3, 0.0, 0.3] {
                w.of(Stuff::Planks).board(Vec3::new(0.0, 0.05, z), Vec3::new(1.04, 0.1, 0.09), Quat::IDENTITY);
            }
            for i in 0..6 {
                w.of(Stuff::Planks).board(Vec3::new(-0.44 + i as f32 * 0.176, 0.112, 0.0), Vec3::new(0.15, 0.024, 0.74), Quat::IDENTITY);
            }
        }
        Piece::Floodlight => {
            let f = w.of(Stuff::Planks);
            f.pole(Vec3::ZERO, Vec3::Y * 2.36, 0.055, 0.045);
            for i in 0..3 {
                let a = i as f32 / 3.0 * TAU + FRAC_PI_2;
                f.pole(Vec3::new(a.cos() * 0.46, 0.0, a.sin() * 0.46), Vec3::Y * 0.92, 0.035, 0.03);
            }
            w.bar(Vec3::new(-0.42, FLOODS.y - 0.018, -0.066), Vec3::new(0.42, FLOODS.y + 0.018, -0.03));
            let tilt = Quat::from_rotation_x(-0.24);
            for x in [-0.22, 0.22] {
                let at = FLOODS + Vec3::X * x;
                let f = w.of(Stuff::Iron);
                f.board(at, Vec3::new(0.34, 0.25, 0.09), tilt);
                // A lip round the glass, and cooling ribs behind.
                for (c, s) in [(Vec3::new(0.0, 0.118, -0.055), Vec3::new(0.34, 0.014, 0.03)), (Vec3::new(0.0, -0.118, -0.055), Vec3::new(0.34, 0.014, 0.03)), (Vec3::new(-0.163, 0.0, -0.055), Vec3::new(0.014, 0.222, 0.03)), (Vec3::new(0.163, 0.0, -0.055), Vec3::new(0.014, 0.222, 0.03))] {
                    f.board(at + tilt * c, s, tilt);
                }
                for k in 0..5 {
                    f.board(at + tilt * Vec3::new(-0.12 + k as f32 * 0.06, 0.0, 0.06), Vec3::new(0.012, 0.2, 0.035), tilt);
                }
                w.of(Stuff::Flood).face(at + tilt * Vec3::new(0.0, 0.0, -0.047), tilt * Vec3::NEG_X * 0.156, tilt * Vec3::Y * 0.111, [Vec2::ZERO, Vec2::ONE], 1.0);
            }
        }
        Piece::Radio => {
            // A little table with the set on it, a battery below and an aerial up the back.
            let id = Quat::IDENTITY;
            for i in 0..3 {
                w.of(Stuff::Planks).board(Vec3::new(0.0, RADIO_TOP - 0.018, -0.17 + i as f32 * 0.17), Vec3::new(0.86, 0.036, 0.164), id);
                w.of(Stuff::Planks).board(Vec3::new(0.0, 0.2, -0.15 + i as f32 * 0.15), Vec3::new(0.74, 0.024, 0.144), id);
            }
            for (x, z) in [(-0.36, -0.2), (0.36, -0.2), (-0.36, 0.2), (0.36, 0.2)] {
                w.of(Stuff::Planks).board(Vec3::new(x, RADIO_TOP * 0.5 - 0.018, z), Vec3::new(0.06, RADIO_TOP - 0.036, 0.06), id);
            }
            for z in [-0.2, 0.2] {
                w.of(Stuff::Planks).board(Vec3::new(0.0, RADIO_TOP - 0.08, z), Vec3::new(0.66, 0.08, 0.026), id);
            }
            w.bar(Vec3::new(-0.2, 0.213, -0.09), Vec3::new(0.08, 0.38, 0.09));
            for x in [-0.15, 0.03] {
                w.bar(Vec3::new(x - 0.014, 0.38, -0.014), Vec3::new(x + 0.014, 0.4, 0.014));
            }
            let f = w.of(Stuff::Iron);
            f.pole(Vec3::new(0.36, 0.1, -0.27), Vec3::new(0.36, 1.5, -0.27), 0.016, 0.014);
            f.pole(Vec3::new(0.36, 1.5, -0.27), Vec3::new(0.36, 2.5, -0.27), 0.011, 0.007);
        }
        Piece::GunRack => {
            // Boards across two uprights, with a pair of iron hooks for each gun.
            let id = Quat::IDENTITY;
            for x in [-0.54, 0.54] {
                w.of(Stuff::Planks).board(Vec3::new(x, 0.88, -0.115), Vec3::new(0.085, 1.76, 0.045), id);
                w.of(Stuff::Planks).board(Vec3::new(x, 0.035, 0.03), Vec3::new(0.085, 0.07, 0.36), id);
            }
            w.of(Stuff::Planks).board(Vec3::new(0.0, 1.785, -0.095), Vec3::new(1.26, 0.035, 0.12), id);
            w.boarding([-0.6, 0.6, 0.2, 1.765], -0.08, 0.026, false);
            for y in RACK_ROWS {
                for x in RACK_PEGS {
                    w.bar(Vec3::new(x - 0.008, y - 0.028, -0.07), Vec3::new(x + 0.008, y - 0.014, 0.05));
                    // Turned up at the end, so they don't roll off, on a plate screwed to the boards.
                    w.bar(Vec3::new(x - 0.008, y - 0.028, 0.038), Vec3::new(x + 0.008, y + 0.018, 0.05));
                    w.bar(Vec3::new(x - 0.02, y - 0.055, -0.068), Vec3::new(x + 0.02, y + 0.012, -0.062));
                }
            }
        }
        Piece::Cans => {
            let f = w.of(Stuff::Planks);
            for s in [-1.0f32, 1.0] {
                f.pole(Vec3::new(s * 1.3, 0.0, 0.0), Vec3::new(s * 1.27, 0.56, 0.0), 0.032, 0.026);
            }
            // The string sags a little, with a tin hung on it every so often.
            let y = |x: f32| 0.36 + 0.1 * (x / 1.27).powi(2);
            let f = w.of(Stuff::Cloth);
            for i in 0..8 {
                let (a, b) = (-1.27 + i as f32 * 0.3175, -1.27 + (i + 1) as f32 * 0.3175);
                f.pole(Vec3::new(a, y(a), 0.0), Vec3::new(b, y(b), 0.0), 0.008, 0.008);
            }
            for i in 0..7 {
                let x = -1.02 + i as f32 * 0.34;
                let turn = chance(i, 60) * 0.03;
                w.of(Stuff::Steel).turned(Vec3::new(x, y(x) - 0.13 - turn, 0.0), &[(0.0, 0.0), (0.0, 0.036), (0.112, 0.036), (0.112, 0.031), (0.01, 0.031), (0.01, 0.0)], 1, 1.0);
            }
        }
        _ => {}
    }
    crate::homestead::shape(&mut w, piece, make);
    w.done()
}

/// Between the two lamps of a floodlight, and how high a radio stands.
pub const FLOODS: Vec3 = Vec3::new(0.0, 2.3, -0.1);
pub const RADIO_TOP: f32 = 0.74;
/// Where the guns lie on a rack, from the top: how high their grips are. And how far along the pegs
/// are, one under the handguard and one under the stock.
pub const RACK_ROWS: [f32; 4] = [1.55, 1.19, 0.83, 0.47];
const RACK_PEGS: [f32; 2] = [-0.11, 0.36];
/// The top of a generator's pallet.
pub const PALLET: f32 = 0.124;

/// Where a lantern's light is on its post.
pub const LAMP: Vec3 = Vec3::new(0.0, 1.74, -0.36);

/// A square of floorboards whose top is at `y`.
fn deck(w: &mut Work, y: f32) {
    let h = CELL * 0.5;
    for i in 0..16 {
        let z = -h + (i as f32 + 0.5) * CELL / 16.0;
        let f = w.of(Stuff::Planks);
        // Two lengths to a row, joined in a different place each time.
        let cut = [-0.5, 0.45, -0.05, 0.7][(i % 4) as usize];
        for (a, b) in [(-h, cut), (cut, h)] {
            f.board(Vec3::new((a + b) * 0.5, y - 0.025, z), Vec3::new(b - a, 0.05, CELL / 16.0), Quat::IDENTITY);
        }
    }
}

/// The leaf of a door, its middle at the origin.
/// How high the ridge of a pitched roof is, and how far its eaves hang out past the wall.
pub const RIDGE: f32 = 1.55;
const EAVES: f32 = 0.42;

/// One side of a pitched roof: highest along -z, its eaves at +z, on a flat roof.
fn pitch(w: &mut Work) {
    let (h, id) = (CELL * 0.5, Quat::IDENTITY);
    let fall = (RIDGE / CELL).atan();
    let tilt = Quat::from_rotation_x(fall);
    // The middle of the slope at z, `up` off it.
    let on = |x: f32, z: f32, up: f32| Vec3::new(x, RIDGE * (h - z) / CELL, z) + tilt * Vec3::Y * up;
    // Shingles in courses, each lapping the one below it, no two quite the same.
    let long = (CELL + EAVES) / fall.cos();
    let courses = 11;
    for r in 0..courses {
        let f = w.of(Stuff::Planks);
        let mut x = -h;
        while x < h - 0.01 {
            let wide = (0.2 + 0.16 * chance(f.n + 1, 41)).min(h - x);
            let wide = if h - x - wide < 0.12 { h - x } else { wide };
            let (slip, lift) = ((chance(f.n, 42) - 0.5) * 0.05, chance(f.n, 43) * 0.012);
            let z = -h + (r as f32 + 0.5) / courses as f32 * long * fall.cos() + slip;
            f.board(on(x + wide * 0.5, z, 0.075 + lift), Vec3::new(wide - 0.006, 0.026, long / courses as f32 + 0.1), tilt * Quat::from_rotation_x(0.07));
            x += wide;
        }
    }
    // What they're nailed to, and the ends of the rafters under the eaves.
    w.of(Stuff::Planks).board(on(0.0, EAVES * 0.5, 0.03), Vec3::new(CELL, 0.024, long), tilt);
    for i in 0..6 {
        w.of(Stuff::Planks).board(on(-h + 0.25 + i as f32 * 0.5, h + EAVES * 0.5 - 0.09, -0.04), Vec3::new(0.07, 0.1, EAVES + 0.2), tilt);
    }
    // The gables: boards under the slope, and one along the edge of it.
    for s in [-1.0f32, 1.0] {
        let n = 14;
        for i in 0..n {
            let z = -h + (i as f32 + 0.5) / n as f32 * CELL;
            let tall = RIDGE * (h - z) / CELL + 0.02;
            if tall > 0.09 {
                w.of(Stuff::Planks).board(Vec3::new(s * (h - 0.045), tall * 0.5, z), Vec3::new(0.03, tall, CELL / n as f32), id);
            }
        }
        w.of(Stuff::Planks).board(on(s * (h - 0.014), EAVES * 0.5, -0.04), Vec3::new(0.034, 0.17, long), tilt);
    }
    // The tall side, for when there's nothing behind it, and half of the ridge.
    w.boarding([-h, h, 0.0, RIDGE], -h + 0.02, 0.03, true);
    w.of(Stuff::Planks).board(on(0.0, -h + 0.07, 0.112), Vec3::new(CELL, 0.03, 0.2), tilt);
}

fn door(w: &mut Work, make: Make) {
    let id = Quat::IDENTITY;
    if make <= Make::Bound {
        w.boarding([-0.58, 0.58, -1.08, 1.08], 0.0, 0.04, true);
        for y in [-0.8, 0.0, 0.8] {
            w.of(Stuff::Planks).board(Vec3::new(0.0, y, -0.035), Vec3::new(1.06, 0.14, 0.03), id);
        }
        for y in [-0.73, 0.07] {
            w.beam(Vec3::new(-0.46, y, -0.032), Vec3::new(0.46, y + 0.66, -0.032), 0.1, 0.03);
        }
        for y in [-0.8, 0.8] {
            w.bar(Vec3::new(-0.58, y - 0.028, 0.02), Vec3::new(0.12, y + 0.028, 0.029));
        }
    } else {
        w.of(Stuff::Steel).block(Vec3::new(-0.58, -1.08, -0.025), Vec3::new(0.58, 1.08, 0.025), 1.5, true, 0.9);
        for y in [-1.05, -0.35, 0.35, 1.05] {
            w.bar(Vec3::new(-0.58, y - 0.03, -0.04), Vec3::new(0.58, y + 0.03, 0.04));
        }
        for x in [-0.55, 0.55] {
            w.bar(Vec3::new(x - 0.03, -1.08, -0.04), Vec3::new(x + 0.03, 1.08, 0.04));
        }
        w.bar(Vec3::new(-0.2, 0.12, -0.07), Vec3::new(0.57, 0.17, -0.04));
    }
    match make {
        Make::Bound => {
            // Straps right across, up both edges, and studs between them.
            for y in [-0.94, -0.42, 0.42, 0.94] {
                w.strap([-0.58, 0.58, y - 0.04, y + 0.04], 0.027, 0.22);
            }
            for x in [-0.545, 0.545] {
                w.bar(Vec3::new(x - 0.035, -1.08, 0.02), Vec3::new(x + 0.035, 1.08, 0.031));
            }
            for (i, y) in [-0.66, 0.66].into_iter().enumerate() {
                for k in 0..4 {
                    w.bolt(Vec3::new(-0.36 + k as f32 * 0.24, y + 0.02 * (i as f32 - 0.5), 0.02), 0.02);
                }
            }
        }
        Make::Armour => {
            w.plates([-0.5, 0.5, -1.0, 0.42], 0.062);
            w.plates([-0.5, 0.5, 0.72, 1.0], 0.062);
            // A slit to look out of, with a shutter pushed to one side.
            for y in [0.44, 0.7] {
                w.bar(Vec3::new(-0.5, y - 0.02, 0.04), Vec3::new(0.5, y + 0.02, 0.085));
            }
            w.of(Stuff::Paint).block(Vec3::new(-0.2, 0.52, 0.026), Vec3::new(0.2, 0.62, 0.029), 1.0, false, 0.02);
            w.of(Stuff::Steel).block(Vec3::new(-0.46, 0.47, 0.03), Vec3::new(-0.22, 0.67, 0.07), 1.5, false, 0.6);
            // Three bolts across the inside, drawn by a wheel.
            for y in [-0.7, 0.05, 0.8] {
                w.of(Stuff::Iron).pole(Vec3::new(-0.1, y, -0.075), Vec3::new(0.57, y, -0.075), 0.026, 0.026);
            }
            w.of(Stuff::Iron).pole(Vec3::new(-0.1, -0.72, -0.075), Vec3::new(-0.1, 0.82, -0.075), 0.016, 0.016);
        }
        _ => {}
    }
    // A pull on both sides.
    for s in [-1.0f32, 1.0] {
        let z = |a: f32, b: f32| (s * a).min(s * b)..(s * a).max(s * b);
        for y in [-0.16, 0.02] {
            let r = z(0.02, 0.085);
            w.bar(Vec3::new(0.44, y - 0.012, r.start), Vec3::new(0.465, y + 0.012, r.end));
        }
        let r = z(0.07, 0.09);
        w.bar(Vec3::new(0.438, -0.18, r.start), Vec3::new(0.467, 0.04, r.end));
    }
}

/// How many steps, and how wide.
pub const STEPS: usize = 12;
pub const STAIR_HALF: f32 = 0.75;

/// A flight from the floor (at +z) up to the storey above (at -z).
fn stairs(w: &mut Work) {
    let (rise, run) = ((WALL_H + 0.2) / STEPS as f32, CELL / STEPS as f32);
    let slope = Quat::from_rotation_x(rise.atan2(run));
    let len = Vec2::new(WALL_H + 0.2, CELL).length();
    for x in [-STAIR_HALF + 0.03, STAIR_HALF - 0.03] {
        w.of(Stuff::Planks).board(Vec3::new(x, (WALL_H + 0.2) * 0.5 - 0.15, 0.0), Vec3::new(0.05, 0.26, len - 0.2), slope);
    }
    for k in 0..STEPS {
        let (y, z) = ((k + 1) as f32 * rise, CELL * 0.5 - (k as f32 + 0.5) * run);
        w.of(Stuff::Planks).board(Vec3::new(0.0, y - 0.022, z), Vec3::new(STAIR_HALF * 2.0 - 0.02, 0.044, run + 0.035), Quat::IDENTITY);
    }
    // Two pairs of legs, and a rail up the right.
    for (x, z) in [(-1.0, -1.42), (1.0, -1.42), (-1.0, -0.2), (1.0, -0.2)] {
        let top = (CELL * 0.5 - z) / CELL * (WALL_H + 0.2) - 0.2;
        w.of(Stuff::Planks).board(Vec3::new(x * (STAIR_HALF - 0.09), top * 0.5, z), Vec3::new(0.09, top, 0.09), Quat::IDENTITY);
    }
    let rail = |k: f32| Vec3::new(STAIR_HALF - 0.03, (k + 1.0) * rise + 0.86, CELL * 0.5 - (k + 0.5) * run);
    for k in [0.0f32, 5.5, 11.0] {
        let p = rail(k);
        w.of(Stuff::Planks).board(p - Vec3::Y * 0.45, Vec3::new(0.06, 0.9, 0.06), Quat::IDENTITY);
    }
    w.beam(rail(-0.6), rail(11.4), 0.045, 0.08);
}

/// Doorsteps: how much each goes down, and how far out.
pub const DOORSTEP: (f32, f32) = (0.2, 0.27);
pub const DOORSTEP_HALF: f32 = 0.72;

/// `n` steps from a doorway's sill (the origin) down and out along +z.
pub fn doorsteps(n: usize) -> Vec<(Stuff, Mesh)> {
    let mut w = Work::default();
    let (rise, run) = DOORSTEP;
    let id = Quat::IDENTITY;
    let tread = |k: usize| Vec3::new(0.0, -(k as f32 + 1.0) * rise, 0.1 + (k as f32 + 0.5) * run);
    for k in 0..n {
        let c = tread(k) - Vec3::Y * 0.025;
        for (z, d) in [(-0.075, 0.15), (0.075, 0.15)] {
            w.of(Stuff::Planks).board(c + Vec3::Z * z, Vec3::new(DOORSTEP_HALF * 2.0, 0.05, d), id);
        }
        // Boxed in underneath with a stone, down past the ground.
        let (side, foot) = (DOORSTEP_HALF - 0.05, -(n as f32) * rise - 0.5);
        w.of(Stuff::Stone).block(Vec3::new(-side, foot, c.z - run * 0.5), Vec3::new(side, c.y - 0.025, c.z + run * 0.5), 1.9, false, 0.85);
    }
    // A rail, when it's more than a couple.
    if n > 3 {
        let (a, b) = (tread(0) + Vec3::new(DOORSTEP_HALF - 0.05, 0.0, 0.0), tread(n - 1) + Vec3::new(DOORSTEP_HALF - 0.05, 0.0, 0.0));
        for p in [a, b] {
            w.of(Stuff::Planks).board(p + Vec3::Y * 0.42, Vec3::new(0.07, 0.94, 0.07), id);
        }
        w.beam(a + Vec3::new(0.0, 0.93, -0.12), b + Vec3::new(0.0, 0.83, 0.12), 0.05, 0.09);
    }
    w.done()
}

fn workbench(w: &mut Work) {
    let id = Quat::IDENTITY;
    for i in 0..4 {
        w.of(Stuff::Planks).board(Vec3::new(0.0, 0.905, -0.3 + i as f32 * 0.2), Vec3::new(1.7, 0.055, 0.194), id);
    }
    for (x, z) in [(-0.76, -0.33), (0.76, -0.33), (-0.76, 0.33), (0.76, 0.33)] {
        w.of(Stuff::Planks).board(Vec3::new(x, 0.44, z), Vec3::new(0.09, 0.88, 0.09), id);
    }
    for z in [-0.33, 0.33] {
        w.of(Stuff::Planks).board(Vec3::new(0.0, 0.81, z), Vec3::new(1.44, 0.12, 0.04), id);
    }
    for i in 0..3 {
        w.of(Stuff::Planks).board(Vec3::new(0.0, 0.22, -0.22 + i as f32 * 0.22), Vec3::new(1.6, 0.03, 0.2), id);
    }
    // The tool board behind.
    for x in [-0.7, 0.7] {
        w.of(Stuff::Planks).board(Vec3::new(x, 1.24, -0.38), Vec3::new(0.06, 0.66, 0.04), id);
    }
    w.boarding([-0.8, 0.8, 1.02, 1.57], -0.35, 0.022, false);
    // Hammer, saw and spanners on it.
    w.of(Stuff::Planks).board(Vec3::new(-0.5, 1.26, -0.325), Vec3::new(0.026, 0.28, 0.024), id);
    w.bar(Vec3::new(-0.57, 1.39, -0.342), Vec3::new(-0.44, 1.43, -0.306));
    w.of(Stuff::Iron).board(Vec3::new(-0.08, 1.33, -0.332), Vec3::new(0.42, 0.09, 0.004), Quat::from_rotation_z(-0.06));
    w.of(Stuff::Planks).board(Vec3::new(0.16, 1.32, -0.328), Vec3::new(0.05, 0.13, 0.026), Quat::from_rotation_z(0.2));
    for i in 0..4 {
        let (x, l) = (0.36 + i as f32 * 0.07, 0.24 - i as f32 * 0.035);
        w.bar(Vec3::new(x - 0.008, 1.45 - l, -0.338), Vec3::new(x + 0.008, 1.45, -0.33));
        for y in [1.45 - l, 1.45] {
            w.bar(Vec3::new(x - 0.016, y - 0.014, -0.339), Vec3::new(x + 0.016, y + 0.014, -0.329));
        }
    }
    // The vise, a tin and an offcut.
    w.bar(Vec3::new(0.5, 0.933, 0.12), Vec3::new(0.66, 0.965, 0.36));
    w.bar(Vec3::new(0.52, 0.965, 0.14), Vec3::new(0.64, 1.07, 0.22));
    w.bar(Vec3::new(0.52, 0.965, 0.27), Vec3::new(0.64, 1.07, 0.35));
    w.bar(Vec3::new(0.56, 0.99, 0.35), Vec3::new(0.6, 1.02, 0.47));
    w.bar(Vec3::new(0.48, 0.998, 0.462), Vec3::new(0.68, 1.012, 0.476));
    w.of(Stuff::Steel).turned(Vec3::new(-0.62, 0.933, 0.05), &[(0.0, 0.0), (0.0, 0.05), (0.13, 0.05), (0.13, 0.044), (0.02, 0.044), (0.02, 0.0)], 1, 1.0);
    w.of(Stuff::Planks).board(Vec3::new(-0.2, 0.95, 0.16), Vec3::new(0.34, 0.035, 0.09), Quat::from_rotation_y(0.4));
    // A crate on the shelf below.
    w.of(Stuff::Planks).board(Vec3::new(-0.35, 0.36, 0.0), Vec3::new(0.5, 0.22, 0.34), id);
}

/// Where a storage box's lid hangs.
pub const LID: Vec3 = Vec3::new(0.0, 0.552, -0.31);

/// A storage box that opens: the box, its lid measured from `LID`, and what shows when there's
/// something in it.
pub fn storage_box(make: Make) -> [Vec<(Stuff, Mesh)>; 3] {
    let (mut under, mut lid) = (Vec::new(), Vec::new());
    for (stuff, mesh) in shape(Piece::Storage, make, 1.0) {
        let Some((of, idx, bounds, _)) = crate::gun_anim::pieces(&mesh) else { continue };
        // Whatever's on top goes with it, and the straps that hang down in front.
        let lifts = |i: u32| {
            let (lo, hi) = bounds[i as usize];
            lo.y >= 0.5 || hi.y > 0.556 && lo.z > 0.29
        };
        for (to, up) in [(&mut under, false), (&mut lid, true)] {
            if (0..bounds.len() as u32).any(|i| lifts(i) == up) {
                let part = crate::gun_anim::only(&mesh, &idx, &of, |i| lifts(i) == up);
                to.push((stuff, if up { part.translated_by(-LID) } else { part }));
            }
        }
    }
    let mut w = Work::default();
    let f = w.of(Stuff::Sack);
    for (x, z, yaw, size) in [(-0.27, -0.10, 0.2, [0.36, 0.22, 0.28]), (-0.22, 0.14, -0.3, [0.40, 0.18, 0.22]), (0.16, 0.02, 0.1, [0.34, 0.26, 0.42])] {
        f.bag(Vec3::new(x, 0.20, z), size.into(), yaw, Vec3::new(0.62, 0.60, 0.50));
    }
    w.of(Stuff::Planks).board(Vec3::new(0.39, 0.19, -0.04), Vec3::new(0.14, 0.22, 0.34), Quat::from_rotation_y(0.06));
    w.of(Stuff::Iron).pole(Vec3::new(0.02, 0.36, -0.2), Vec3::new(-0.16, 0.33, 0.2), 0.02, 0.02);
    [under, lid, w.done()]
}

/// How tall and wide a piece's plain collision boxes are, in its own space: (middle, half size).
pub fn boxes(piece: Piece, depth: f32) -> Vec<(Vec3, Vec3)> {
    let cell = CELL * 0.5;
    match piece {
        Piece::Foundation => vec![(Vec3::new(0.0, -depth * 0.5, 0.0), Vec3::new(cell, depth * 0.5, cell))],
        Piece::Wall | Piece::Doorway | Piece::Window | Piece::Loophole => {
            round_hole(hole(piece), cell).into_iter().map(|[x0, x1, y0, y1]| (Vec3::new((x0 + x1) * 0.5, (y0 + y1) * 0.5, 0.0), Vec3::new((x1 - x0) * 0.5, (y1 - y0) * 0.5, 0.1))).collect()
        }
        Piece::Floor => vec![(Vec3::new(0.0, 0.1, 0.0), Vec3::new(cell, 0.1, cell))],
        Piece::Door => vec![(Vec3::new(0.0, 1.08, 0.0), Vec3::new(0.58, 1.08, 0.05))],
        Piece::Stairs => {
            let (rise, run) = ((WALL_H + 0.2) / STEPS as f32, CELL / STEPS as f32);
            (0..STEPS)
                .map(|k| {
                    let top = (k + 1) as f32 * rise;
                    let half = (top * 0.5).min(0.2);
                    (Vec3::new(0.0, top - half, cell - (k as f32 + 0.5) * run), Vec3::new(STAIR_HALF, half, run * 0.5))
                })
                .collect()
        }
        Piece::Pitch => (0..5)
            .map(|k| {
                let top = RIDGE * (k as f32 + 0.5) / 5.0;
                (Vec3::new(0.0, top * 0.5, cell - (k as f32 + 0.5) * CELL / 5.0), Vec3::new(cell, top * 0.5, CELL / 10.0))
            })
            .collect(),
        Piece::Storage => vec![(Vec3::new(0.0, 0.3, 0.0), Vec3::new(0.52, 0.3, 0.32))],
        Piece::Workbench => vec![(Vec3::new(0.0, 0.47, 0.0), Vec3::new(0.85, 0.47, 0.4))],
        Piece::Sandbags => vec![(Vec3::new(0.0, 0.55, 0.0), Vec3::new(0.95, 0.55, 0.25))],
        Piece::Stakes => vec![(Vec3::new(0.0, 0.45, 0.0), Vec3::new(1.1, 0.45, 0.3))],
        Piece::Lantern => vec![(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.06, 1.0, 0.06))],
        Piece::RainBarrel => vec![(Vec3::new(0.0, 0.45, 0.0), Vec3::new(0.29, 0.45, 0.29))],
        Piece::Generator => vec![(Vec3::new(0.0, 0.35, 0.0), Vec3::new(0.5, 0.35, 0.36))],
        Piece::Floodlight => vec![(Vec3::new(0.0, 1.18, 0.0), Vec3::new(0.09, 1.18, 0.09))],
        Piece::Radio => vec![(Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.43, 0.5, 0.27))],
        Piece::GunRack => vec![(Vec3::new(0.0, 0.9, -0.05), Vec3::new(0.61, 0.9, 0.13))],
        Piece::Cans => [-1.29, 1.29].map(|x| (Vec3::new(x, 0.28, 0.0), Vec3::new(0.05, 0.28, 0.05))).to_vec(),
        Piece::Campfire | Piece::SleepingBag => vec![],
        _ => crate::homestead::boxes(piece),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::PIECES;

    /// Signed volume: positive when every face points outwards.
    fn volume(m: &Mesh) -> f32 {
        let p: Vec<Vec3> = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| Vec3::from_array(*p)).collect();
        let i: Vec<usize> = m.indices().unwrap().iter().collect();
        i.chunks(3).map(|t| p[t[0]].dot(p[t[1]].cross(p[t[2]])) / 6.0).sum()
    }

    #[test]
    fn storage_boxes_have_a_lid_and_an_inside() {
        for make in Piece::Storage.makes() {
            let [under, lid, full] = storage_box(*make);
            let span = |parts: &[(Stuff, Mesh)], off: Vec3| {
                parts.iter().filter_map(|(_, m)| crate::gun_anim::pieces(m)).flat_map(|p| p.2).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |s, b| (s.0.min(b.0 + off), s.1.max(b.1 + off)))
            };
            let (box_, top, inside) = (span(&under, Vec3::ZERO), span(&lid, LID), span(&full, Vec3::ZERO));
            assert!(box_.1.y < 0.56 && box_.0.y < 0.05, "{make:?}: the box is {box_:?}");
            assert!(top.1.y > 0.58 && top.0.x < -0.5 && top.1.x > 0.5 && top.0.z < -0.3, "{make:?}: the lid is {top:?}");
            assert!(inside.0.cmpgt(Vec3::new(-0.49, 0.05, -0.29)).all() && inside.1.cmplt(Vec3::new(0.49, 0.5, 0.29)).all(), "{make:?}: it won't shut on {inside:?}");
        }
    }

    #[test]
    fn every_piece_is_built_the_right_way_out() {
        let mut wrong = Vec::new();
        for piece in PIECES {
            for make in piece.makes() {
                let parts = shape(piece, *make, 1.0);
                assert!(!parts.is_empty() || !crate::homestead::scanned(piece).is_empty(), "{piece:?} is empty");
                for (stuff, m) in &parts {
                    if !matches!(stuff, Stuff::Water | Stuff::Glow | Stuff::Flood | Stuff::Soil) && volume(m) <= 0.0 {
                        wrong.push(format!("{piece:?} {make:?} {stuff:?} is inside out"));
                    }
                    assert!(m.attribute(Mesh::ATTRIBUTE_TANGENT).is_some(), "{piece:?} {stuff:?} has no tangents");
                    // Faces agree with their normals.
                    let p = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
                    let n = m.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
                    let i: Vec<usize> = m.indices().unwrap().iter().collect();
                    let bad = i.chunks(3).filter(|t| {
                        let q = |k: usize| Vec3::from_array(p[t[k]]);
                        let f = (q(1) - q(0)).cross(q(2) - q(0));
                        let n = t.iter().map(|k| Vec3::from_array(n[*k])).sum::<Vec3>();
                        f.length() > 1e-6 && f.normalize().dot(n.normalize_or_zero()) < -0.2
                    });
                    let count = bad.count();
                    if count > 0 {
                        wrong.push(format!("{piece:?} {make:?} {stuff:?}: {count} of {} faces against their normals", i.len() / 3));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn you_can_see_and_shoot_through_a_firing_slit_standing_up() {
        let [_, _, lo, hi] = hole(Piece::Loophole).unwrap();
        let eye = crate::player::STAND_EYE;
        assert!(lo + 0.1 < eye && eye < hi - 0.05);
    }

    #[test]
    fn doorsteps_are_the_right_way_out() {
        for (stuff, m) in doorsteps(5) {
            assert!(volume(&m) > 0.0, "{stuff:?} is inside out");
        }
    }

    #[test]
    fn stairs_reach_the_floor_above_in_steps_you_can_climb() {
        let b = boxes(Piece::Stairs, 0.0);
        let tops: Vec<f32> = b.iter().map(|(c, h)| c.y + h.y).collect();
        assert!((tops.last().unwrap() - (WALL_H + 0.2)).abs() < 1e-3);
        assert!(tops.windows(2).all(|t| t[1] - t[0] < 0.45));
    }
}
