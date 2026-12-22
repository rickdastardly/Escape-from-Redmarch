//! The dirt map: a generated, tiling, low-frequency texture the game lays over walls and roads in
//! world space, so a repeating brick or asphalt photo never shows its grid.
//!
//! Every channel is smooth on purpose. The finest detail is 1/64 of the tile (about a third of a
//! metre in the game), so it can't add speckle or grain.
//!
//! * red: broad blotches of grime and fading, 0.5 on average
//! * green: rain streaks and run-off, stretched along V (down a wall)
//! * blue: gentle dips, for where water settles

use crate::{encode, ktx2};
use anyhow::Result;
use rayon::prelude::*;
use std::path::Path;

const SIZE: usize = 1024;

fn hash(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// Smooth gradient noise at (u, v) in 0..1 that repeats every tile, with `px` by `py` cells.
fn perlin(u: f32, v: f32, px: u32, py: u32, seed: u32) -> f32 {
    let (x, y) = (u * px as f32, v * py as f32);
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let corner = |dx: u32, dy: u32| {
        let a = hash((xi as u32 + dx) % px, (yi as u32 + dy) % py, seed) * std::f32::consts::TAU;
        a.cos() * (fx - dx as f32) + a.sin() * (fy - dy as f32)
    };
    let (sx, sy) = (fade(fx), fade(fy));
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * sx;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * sx;
    top + (bottom - top) * sy
}

fn fbm(u: f32, v: f32, cells: (u32, u32), octaves: u32, seed: u32) -> f32 {
    (0..octaves).map(|o| perlin(u, v, cells.0 << o, cells.1 << o, seed + o) * 0.55f32.powi(o as i32)).sum()
}

/// Stretch values so the 2nd and 98th percentiles land on 0 and 1.
fn level(px: &mut [[f32; 3]]) {
    for c in 0..3 {
        let mut v: Vec<f32> = px.iter().map(|p| p[c]).collect();
        v.par_sort_unstable_by(f32::total_cmp);
        let (lo, hi) = (v[v.len() / 50], v[v.len() - 1 - v.len() / 50]);
        px.par_iter_mut().for_each(|p| p[c] = ((p[c] - lo) / (hi - lo)).clamp(0.0, 1.0));
    }
}

fn pixels() -> Vec<[f32; 3]> {
    let mut px: Vec<[f32; 3]> = (0..SIZE * SIZE)
        .into_par_iter()
        .map(|i| {
            let (u, v) = (((i % SIZE) as f32 + 0.5) / SIZE as f32, ((i / SIZE) as f32 + 0.5) / SIZE as f32);
            // Bend the coordinates a little so the blotches look like stains, not clouds.
            let (bu, bv) = (u + fbm(u, v, (4, 4), 2, 90) * 0.06, v + fbm(u, v, (4, 4), 2, 95) * 0.06);
            let (bu, bv) = (bu.rem_euclid(1.0), bv.rem_euclid(1.0));
            let blotch = fbm(bu, bv, (3, 3), 5, 1);
            // Runs of streaks, each a metre or so wide, that come and go along the wall.
            let runs = (fbm(bu, bv, (5, 4), 2, 30) * 2.2 + 0.35).clamp(0.0, 1.0);
            let streak = (perlin(u, v, 24, 2, 20) + 0.45).max(0.0) * runs;
            let dip = fbm(bu, bv, (4, 4), 3, 60);
            [blotch, streak, dip]
        })
        .collect();
    level(&mut px);
    px
}

pub fn build(out: &Path) -> Result<u64> {
    ktx2::write(out, ktx2::Format::Bc7Unorm, SIZE as u32, SIZE as u32, 1, &encode::data_chain(&pixels(), SIZE, SIZE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grunge_tiles_and_stays_smooth() {
        let px = pixels();
        for c in 0..3 {
            for i in 0..SIZE {
                // Neighbours, across the tile's edges too, differ by a few percent at most.
                let row = |x: usize| px[i * SIZE + x % SIZE][c];
                let col = |y: usize| px[(y % SIZE) * SIZE + i][c];
                assert!((row(SIZE - 1) - row(SIZE)).abs() < 0.06, "seam in channel {c}, row {i}");
                assert!((col(SIZE - 1) - col(SIZE)).abs() < 0.06, "seam in channel {c}, column {i}");
            }
            let rough = px.windows(2).enumerate().filter(|(i, w)| i % SIZE != SIZE - 1 && (w[0][c] - w[1][c]).abs() > 0.06).count();
            assert_eq!(rough, 0, "channel {c} has fine detail");
        }
    }
}
