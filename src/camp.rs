//! Camp furniture: an old canvas ridge tent with its door tied back, a bedroll on the
//! groundsheet, poles, and guy ropes pegged out.

use crate::{
    procgen::{MeshBuilder, lin},
    scans::cable,
    terrain::Terrain,
    world::WorldAssets,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::PI;

/// Half the width at the ground, the ridge's height, half the length.
const HALF_W: f32 = 1.35;
const RIDGE: f32 = 1.85;
const HALF_L: f32 = 1.95;

/// Soft low-frequency unevenness, -1 to 1.
fn wobble(x: f32, y: f32) -> f32 {
    ((x * 1.7 + y * 0.9).sin() + (x * 0.6 - y * 2.3 + 1.3).sin() * 0.7 + (x * 3.1 + y * 1.9 + 4.0).sin() * 0.35) / 2.05
}

/// Faded along the top, dark with damp where it meets the ground, seams between the widths.
fn canvas(along: f32, up: f32, seed: f32) -> [f32; 4] {
    let mut k = 0.86 + 0.12 * wobble(along * 1.3 + seed, up * 2.0);
    k *= 0.55 + 0.45 * (up * 3.2).min(1.0);
    k *= 1.0 + 0.16 * up;
    let seam = ((along / 0.95 + 0.5).rem_euclid(1.0) - 0.5).abs() * 0.95;
    if seam < 0.035 {
        k *= 0.80;
    }
    // Mud splashed up from the ground.
    let mud = ((0.22 - up) / 0.22).clamp(0.0, 1.0) * (0.55 + 0.45 * wobble(along * 2.6, seed));
    let c = [1.0 + 0.10 * mud, 1.0 - 0.10 * mud, 1.0 - 0.30 * mud];
    [c[0] * k, c[1] * k, c[2] * k, 1.0]
}

/// A sheet of `nu` by `nv` cells, each corner placed and coloured by `f(u, v)`.
fn sheet(mb: &mut MeshBuilder, nu: usize, nv: usize, f: impl Fn(f32, f32) -> (Vec3, [f32; 4])) {
    let base = mb.pos.len() as u32;
    for j in 0..=nv {
        for i in 0..=nu {
            let (p, c) = f(i as f32 / nu as f32, j as f32 / nv as f32);
            mb.vert(p, c);
        }
    }
    let row = nu as u32 + 1;
    for j in 0..nv as u32 {
        for i in 0..nu as u32 {
            let a = base + j * row + i;
            mb.quad(a, a + 1, a + row + 1, a + row);
        }
    }
}

/// The ridge between its poles, dipping where the canvas pulls it down.
fn ridge(z: f32) -> f32 {
    RIDGE - 0.07 * (1.0 - (z / HALF_L).powi(2))
}

/// Tent canvas in its own space: the door faces -Z. `ground` is the lie of the land under it.
fn canvas_mesh(seed: f32, ground: &impl Fn(f32, f32) -> f32) -> Mesh {
    let mut mb = MeshBuilder::default();
    // The two slopes, sagging in between the ridge and the pegs.
    for side in [-1.0f32, 1.0] {
        sheet(&mut mb, 40, 14, |u, v| {
            let z = -HALF_L + u * 2.0 * HALF_L;
            // v runs from the ridge down to the ground.
            let sag = (v * PI).sin();
            let folds = ((z / 0.975 + 1.0) * PI).cos().abs();
            let x = HALF_W * v - 0.10 * sag * (0.6 + 0.4 * folds) + 0.02 * wobble(z * 2.0 + seed, v * 5.0) * sag;
            // Held down by a peg about every metre, lifting a little in between.
            let hem = 0.05 * (1.0 - folds) * v * v;
            let y = ridge(z) * (1.0 - v) - 0.05 * sag + hem;
            let p = Vec3::new(side * x, y + ground(side * x, z) * v, z);
            (p, canvas(z + side * 3.0, 1.0 - v, seed))
        });
    }
    // The back, laced shut.
    sheet(&mut mb, 16, 12, |u, v| {
        let half = HALF_W * v;
        let x = (u * 2.0 - 1.0) * half;
        let y = ridge(HALF_L) * (1.0 - v);
        let z = HALF_L - 0.05 * (v * PI).sin() + 0.015 * (x * 14.0).sin() * v;
        (Vec3::new(x, y + ground(x, z) * v, z), canvas(x * 0.8 + 7.0, 1.0 - v, seed + 2.0))
    });
    // The door: two flaps rolled back and tied, each a soft bunch of folds.
    for side in [-1.0f32, 1.0] {
        sheet(&mut mb, 12, 14, |u, v| {
            let tied = (-((v - 0.62) / 0.16).powi(2)).exp();
            let wide = (0.10 + 0.52 * v) * (1.0 - 0.55 * tied);
            let outer = HALF_W * v * 0.985;
            let x = (outer - wide * u).max(0.02);
            let z = -HALF_L - 0.02 - (0.05 + 0.07 * v) * (u * PI * 3.0).sin().abs() * (0.4 + 0.6 * v) - 0.10 * tied * u;
            let y = ridge(-HALF_L) * (1.0 - v);
            let (p, mut c) = (Vec3::new(side * x, y + ground(side * x, z) * v, z), canvas(x + 11.0, 1.0 - v, seed + 5.0));
            let fold = 0.72 + 0.28 * (u * PI * 3.0).sin().abs();
            c = [c[0] * fold, c[1] * fold, c[2] * fold, 1.0];
            (p, c)
        });
    }
    // Groundsheet.
    sheet(&mut mb, 8, 10, |u, v| {
        let (x, z) = ((u * 2.0 - 1.0) * (HALF_W - 0.08), (v * 2.0 - 1.0) * (HALF_L - 0.05));
        let k = 0.34 + 0.06 * wobble(x * 2.0, z * 2.0);
        (Vec3::new(x, ground(x, z) + 0.025, z), [k, k * 0.96, k * 0.85, 1.0])
    });
    lay_weave(mb.build_smooth(0.0))
}

/// Lays the weave along the cloth, in metres: down the slopes, and flat across the ends and floor.
fn lay_weave(mut m: Mesh) -> Mesh {
    use bevy::mesh::VertexAttributeValues::Float32x3;
    let (Some(Float32x3(pos)), Some(Float32x3(nrm))) = (m.attribute(Mesh::ATTRIBUTE_POSITION), m.attribute(Mesh::ATTRIBUTE_NORMAL)) else { return m };
    let uv: Vec<[f32; 2]> = pos
        .iter()
        .zip(nrm)
        .map(|(&[x, y, z], n)| if n[2].abs() > 0.7 { [x, -y] } else if n[1].abs() > 0.93 { [x, z] } else { [z, x.hypot(RIDGE - y)] })
        .collect();
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    let _ = m.generate_tangents();
    m
}

/// Upright poles, the ridge pole and the pegs, in one mesh of rough timber.
fn poles(ground: &impl Fn(f32, f32) -> f32) -> Mesh {
    let mut mb = MeshBuilder::default();
    let mut rod = |a: Vec3, b: Vec3, r: f32, c: [f32; 4]| {
        let along = (b - a).normalize();
        let s = along.any_orthonormal_vector();
        let t = along.cross(s);
        let base = mb.pos.len() as u32;
        for p in [a, b] {
            for k in 0..8 {
                let (sn, cs) = (k as f32 / 8.0 * 2.0 * PI).sin_cos();
                mb.vert(p + (s * cs + t * sn) * r, c);
            }
        }
        for k in 0..8u32 {
            let n = (k + 1) % 8;
            mb.quad(base + k, base + n, base + 8 + n, base + 8 + k);
        }
        // A flat top.
        for k in 1..7u32 {
            mb.tri(base + 8, base + 8 + k, base + 8 + k + 1);
        }
    };
    let wood = lin(0.42, 0.33, 0.24);
    for z in [-HALF_L - 0.03, HALF_L + 0.03] {
        rod(Vec3::new(0.0, ground(0.0, z) - 0.1, z), Vec3::new(0.0, RIDGE + 0.09, z), 0.026, wood);
    }
    rod(Vec3::new(0.0, RIDGE - 0.03, -HALF_L - 0.09), Vec3::new(0.0, RIDGE - 0.03, HALF_L + 0.09), 0.024, wood);
    for (p, _) in ropes(ground) {
        let lean = Vec3::new(p.x, 0.0, p.z).normalize_or(Vec3::Z) * 0.06;
        rod(p - Vec3::Y * 0.12 - lean, p + Vec3::Y * 0.10 + lean, 0.016, lin(0.36, 0.29, 0.21));
    }
    mb.build_smooth(0.0)
}

/// Guy ropes: the peg on the ground, and where the rope ties on.
fn ropes(ground: &impl Fn(f32, f32) -> f32) -> Vec<(Vec3, Vec3)> {
    let mut out = Vec::new();
    for end in [-1.0f32, 1.0] {
        let top = Vec3::new(0.0, RIDGE + 0.05, end * (HALF_L + 0.03));
        for side in [-1.0f32, 1.0] {
            let (x, z) = (side * 1.0, end * (HALF_L + 1.55));
            out.push((Vec3::new(x, ground(x, z), z), top));
        }
    }
    out
}

pub fn spawn_tent(commands: &mut Commands, assets: &WorldAssets, meshes: &mut Assets<Mesh>, terrain: &Terrain, at: Vec3, yaw: f32) -> Entity {
    let y = terrain.height(at.x, at.z);
    let turn = Quat::from_rotation_y(yaw);
    let ground = |x: f32, z: f32| {
        let p = turn * Vec3::new(x, 0.0, z);
        terrain.height(at.x + p.x, at.z + p.z) - y
    };
    let seed = at.x * 0.31 + at.z * 0.17;
    commands
        .spawn((
            Name::new("Tent"),
            Mesh3d(meshes.add(canvas_mesh(seed, &ground))),
            MeshMaterial3d(assets.cloth_mat.clone()),
            Transform::from_xyz(at.x, y, at.z).with_rotation(turn),
        ))
        .with_children(|p| {
            p.spawn((Mesh3d(meshes.add(poles(&ground))), MeshMaterial3d(assets.log_mat.clone())));
            for (peg, tie) in ropes(&ground) {
                p.spawn((Mesh3d(meshes.add(cable(tie, peg + Vec3::Y * 0.06, 0.03, 0.004))), MeshMaterial3d(assets.rope_mat.clone()), NotShadowCaster));
            }
            // A bedroll laid out down one side.
            let bed = crate::shelter::cushion(Vec3::new(0.31, 0.045, 0.92));
            p.spawn((Mesh3d(meshes.add(bed)), MeshMaterial3d(assets.bedroll_mat.clone()), Transform::from_xyz(-0.62, ground(-0.62, 0.3) + 0.07, 0.35)));
            let pillow = crate::shelter::cushion(Vec3::new(0.23, 0.065, 0.14));
            p.spawn((Mesh3d(meshes.add(pillow)), MeshMaterial3d(assets.bedroll_mat.clone()), Transform::from_xyz(-0.62, ground(-0.62, 1.1) + 0.17, 1.12)));
        })
        .id()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tent_stands_on_the_ground_even_on_a_slope() {
        let slope = |x: f32, z: f32| x * 0.18 + z * 0.1;
        let m = canvas_mesh(1.0, &slope);
        let pos = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        for p in pos {
            assert!(p.iter().all(|v| v.is_finite()));
            let clear = p[1] - slope(p[0], p[2]);
            assert!(clear > -0.12 && clear < RIDGE + 0.5, "canvas at {p:?} is {clear} above the ground");
        }
        assert!(pos.iter().any(|p| p[1] > RIDGE - 0.1));
    }
}
