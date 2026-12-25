//! Washing on a line: sheets and towels, shirts by the shoulders and trousers by the waist, pegged
//! up, slack between the pegs and falling in folds.

use crate::mason::Builder;
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use rand::{Rng, rngs::StdRng};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wash {
    /// How wide and how long: a towel, a tea towel, a sheet.
    Sheet(f32, f32),
    /// How long the sleeves are.
    Shirt(f32),
    Trousers,
}

impl Wash {
    pub fn any(rng: &mut StdRng) -> Self {
        match rng.random_range(0..10) {
            0..3 => Wash::Shirt(if rng.random_bool(0.6) { 0.50 } else { 0.20 }),
            3..6 => Wash::Trousers,
            6..8 => Wash::Sheet(rng.random_range(0.45..0.62), rng.random_range(0.75..1.05)),
            8 => Wash::Sheet(rng.random_range(0.36..0.44), rng.random_range(0.45..0.6)),
            _ => Wash::Sheet(rng.random_range(1.0..1.35), rng.random_range(1.05..1.3)),
        }
    }

    /// How much of the line it takes up.
    pub fn width(self) -> f32 {
        match self {
            Wash::Sheet(w, _) => w,
            Wash::Shirt(long) => 0.50 + long * 0.75,
            Wash::Trousers => 0.44,
        }
    }

    pub fn long(self) -> f32 {
        match self {
            Wash::Sheet(_, h) => h,
            Wash::Shirt(_) => 0.70,
            Wash::Trousers => 1.0,
        }
    }

    /// Where along it the pegs go.
    pub fn pegs(self) -> Vec<f32> {
        match self {
            Wash::Sheet(w, _) => {
                let n = (w / 0.42).ceil().max(1.0) as i32;
                (0..=n).map(|i| (i as f32 / n as f32 - 0.5) * (w - 0.05)).collect()
            }
            Wash::Shirt(_) => vec![-0.17, 0.17],
            Wash::Trousers => vec![-0.17, 0.17],
        }
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How the folds of one piece of washing run.
struct Fall {
    pegs: Vec<f32>,
    long: f32,
    way: [f32; 4],
    sway: f32,
}

impl Fall {
    /// How far out of its flat shape a place on it hangs: `x` along the line, `y` down from it.
    fn at(&self, x: f32, y: f32) -> Vec3 {
        let d = (y / self.long).clamp(0.0, 1.0);
        // Slack between two pegs, which pulls out straight lower down.
        let i = self.pegs.iter().position(|p| *p > x).unwrap_or(self.pegs.len());
        let slack = if i == 0 || i == self.pegs.len() {
            // Past the last peg it flops over.
            let past = (x - self.pegs[if i == 0 { 0 } else { i - 1 }]).abs();
            past * 0.22
        } else {
            let (a, b) = (self.pegs[i - 1], self.pegs[i]);
            let t = (x - a) / (b - a);
            0.07 * (b - a) * 4.0 * t * (1.0 - t)
        };
        let deep = 0.007 + 0.026 * smoothstep(0.0, 0.9, d);
        let [a, b, c, e] = self.way;
        let run = x * TAU / 0.27 + a + 0.7 * (d * 3.0 + b).sin();
        let z = deep * (0.62 * run.sin() + 0.30 * (x * TAU / 0.12 + c - d * 1.4).sin()) + 0.02 * (d * PI + e).sin() * d;
        Vec3::new(-x * 0.05 * d, -slack * (1.0 - 0.65 * d) + 0.010 * d * (run + 1.0).cos(), z + self.sway * y)
    }
}

#[derive(Default)]
struct Sewn {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    tan: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl Sewn {
    /// A panel, front and back: `at` says where each point of it hangs, from nought to one across
    /// and down. `full` is how far it stands off from itself in the middle, in metres.
    fn panel(&mut self, across: usize, down: usize, full: f32, at: impl Fn(f32, f32) -> Vec3) {
        const E: f32 = 0.02;
        for side in [1.0f32, -1.0] {
            let there = |u: f32, v: f32| {
                let round = (1.0 - (2.0 * u - 1.0).powi(2)).max(0.0).sqrt();
                at(u, v) + Vec3::Z * side * (0.002 + full * round)
            };
            let first = self.pos.len() as u32;
            for j in 0..=down {
                for i in 0..=across {
                    let (u, v) = (i as f32 / across as f32, j as f32 / down as f32);
                    let du = there((u + E).min(1.0), v) - there((u - E).max(0.0), v);
                    let dv = there(u, (v + E).min(1.0)) - there(u, (v - E).max(0.0));
                    // (Across, then down: away from you. The other way round for the front.)
                    let n = dv.cross(du).normalize_or(Vec3::Z);
                    let p = there(u, v);
                    self.pos.push(p.to_array());
                    self.nrm.push((n * side * n.z.signum()).to_array());
                    self.tan.push(du.normalize_or(Vec3::X).extend(side).to_array());
                    self.uv.push([p.x * 2.2, -p.y * 2.2]);
                }
            }
            let row = across as u32 + 1;
            for j in 0..down as u32 {
                for i in 0..across as u32 {
                    let q = first + j * row + i;
                    let (a, b) = if side > 0.0 { (q + row, q + 1) } else { (q + 1, q + row) };
                    self.idx.extend([q, a, b, b, a, q + row + 1]);
                }
            }
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tan)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// One piece of washing, hung from the middle of its top edge.
fn sew(what: Wash, sway: f32, rng: &mut StdRng) -> Mesh {
    let f = Fall { pegs: what.pegs(), long: what.long(), way: std::array::from_fn(|_| rng.random_range(0.0..TAU)), sway };
    let hang = |x: f32, y: f32| Vec3::new(x, -y, 0.0) + f.at(x, y);
    let mut s = Sewn::default();
    match what {
        Wash::Sheet(w, h) => s.panel((w * 17.0) as usize + 5, 12, 0.0, |u, v| hang((u - 0.5) * w, v * h)),
        Wash::Shirt(sleeve) => {
            let h = what.long();
            // In at the waist, out at the tail, which is longer in the middle.
            s.panel(14, 12, 0.012, |u, v| {
                let half = 0.235 - 0.022 * (v * PI).sin() + 0.012 * v;
                let x = (u * 2.0 - 1.0) * half;
                // The neck's cut out, and the shoulders slope away from it.
                let k = (x / 0.085).abs();
                let top = if k < 1.0 { 0.075 * (1.0 - k * k) } else { 0.030 * (x.abs() - 0.085) / 0.15 };
                let tail = 0.045 * (1.0 - (x / half).powi(2)) * v;
                hang(x, top * (1.0 - v) + v * h + tail)
            });
            for side in [-1.0f32, 1.0] {
                let lean = 0.30f32;
                s.panel(6, if sleeve > 0.3 { 10 } else { 5 }, 0.010, |u, v| {
                    // (Always left to right, so that both sleeves are the right way out.)
                    let u = if side > 0.0 { u } else { 1.0 - u };
                    let wide = 0.20 - 0.08 * v * (sleeve / 0.5);
                    // From the shoulder down, with the top edge going on from the seam.
                    let along = Vec2::new(lean.sin(), lean.cos()) * sleeve * v;
                    let over = Vec2::new(lean.cos(), -lean.sin()) * (u - 1.0) * wide;
                    let p = Vec2::new(0.262, 0.045) + along + over;
                    let sag = 0.05 * v * v * sleeve;
                    hang(side * (p.x - sag), p.y.max(0.02)) + Vec3::Z * 0.004
                });
            }
        }
        Wash::Trousers => {
            const FORK: f32 = 0.27;
            s.panel(12, 5, 0.014, |u, v| hang((u - 0.5) * (0.40 + 0.05 * v), v * FORK));
            for side in [-1.0f32, 1.0] {
                s.panel(7, 11, 0.013, |u, v| {
                    let wide = 0.222 - 0.055 * v;
                    let mid = side * (0.112 + 0.018 * v);
                    hang(mid + (u - 0.5) * wide, FORK - 0.012 + v * (what.long() - FORK))
                });
            }
        }
    }
    s.mesh()
}

/// Pegs one up on a line. `mid` is where on the line its middle goes, `turn` which way the line
/// runs, and `dip` how far below that the line is, so far along from there.
pub fn peg(b: &mut Builder, what: Wash, mid: Vec3, turn: Quat, dip: impl Fn(f32) -> f32, mat: Handle<StandardMaterial>, rng: &mut StdRng) {
    let sway = rng.random_range(-0.07..0.07f32);
    let slope = (dip(0.2) - dip(-0.2)) / 0.4;
    let turn = turn * Quat::from_rotation_z(-slope.atan());
    let mesh = sew(what, sway, rng);
    b.piece(&mesh, Transform::from_translation(mid - Vec3::Y * 0.004).with_rotation(turn), mat, true);
    if b.shell {
        return;
    }
    let wood = b.kit.planks.clone();
    for x in what.pegs() {
        let size = Vec3::new(0.012, 0.062, 0.016);
        b.board(Transform::from_translation(mid + turn * Vec3::new(x, -0.012, 0.0)).with_rotation(turn * Quat::from_rotation_z(rng.random_range(-0.15..0.15))), size, wood.clone(), 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn washing_hangs_below_the_line_and_faces_out() {
        let mut rng = StdRng::seed_from_u64(7);
        for what in [Wash::Sheet(0.5, 0.9), Wash::Sheet(1.3, 1.2), Wash::Shirt(0.5), Wash::Shirt(0.2), Wash::Trousers] {
            let m = sew(what, 0.05, &mut rng);
            let read = |a| m.attribute(a).unwrap().as_float3().unwrap().iter().map(|p| Vec3::from(*p)).collect::<Vec<_>>();
            let (pos, nrm) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_NORMAL));
            assert!(pos.iter().all(|p| p.is_finite() && p.y < 0.03 && p.y > -what.long() - 0.1 && p.z.abs() < 0.16 && p.x.abs() < what.width() * 0.5 + 0.03), "{what:?}");
            let idx: Vec<usize> = m.indices().unwrap().iter().collect();
            assert!(idx.len() / 3 < 1400, "{what:?}: {}", idx.len() / 3);
            // Each side's drawn from its own side.
            let wrong = idx.chunks(3).filter(|t| (pos[t[1]] - pos[t[0]]).cross(pos[t[2]] - pos[t[0]]).dot(nrm[t[0]]) < 0.0).count();
            assert!(wrong * 50 < idx.len() / 3, "{what:?}: {wrong} faces inside out");
        }
    }
}
