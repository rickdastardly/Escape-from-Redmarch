//! Mip chains and block compression.
//!
//! * Albedo mips are averaged in linear light (averaging sRGB values darkens distant surfaces).
//! * Normal mips are averaged as vectors and renormalised. Where the normals under a mip texel
//!   disagree, that texel's roughness is raised to match (Toksvig), so bumpy surfaces don't
//!   sparkle or crawl in the distance.

use half::f16;
use intel_tex_2::{RSurface, RgSurface, RgbaSurface, bc4, bc5, bc6h, bc7};
use rayon::prelude::*;

/// Rows of pixels handed to one encoder thread at a time (a multiple of the 4-pixel block).
const STRIP: usize = 64;

/// Copy an image out to a multiple of 4 on each side by repeating the edge (mips below 4x4).
fn pad<const N: usize>(px: &[u8], w: usize, h: usize) -> (Vec<u8>, usize, usize) {
    let (pw, ph) = (w.next_multiple_of(4), h.next_multiple_of(4));
    if (pw, ph) == (w, h) {
        return (px.to_vec(), w, h);
    }
    let mut out = Vec::with_capacity(pw * ph * N);
    for y in 0..ph {
        for x in 0..pw {
            let at = (y.min(h - 1) * w + x.min(w - 1)) * N;
            out.extend_from_slice(&px[at..at + N]);
        }
    }
    (out, pw, ph)
}

/// Encode in parallel strips; blocks come out row by row, so the pieces simply concatenate.
fn strips(data: &[u8], w: usize, h: usize, bytes_per_px: usize, f: impl Fn(&[u8], u32) -> Vec<u8> + Sync) -> Vec<u8> {
    let stride = w * bytes_per_px;
    let parts: Vec<Vec<u8>> = data[..stride * h].par_chunks(stride * STRIP).map(|c| f(c, (c.len() / stride) as u32)).collect();
    parts.concat()
}

pub fn bc7(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let (data, w, h) = pad::<4>(rgba, w, h);
    let settings = bc7::opaque_basic_settings();
    strips(&data, w, h, 4, |c, rows| bc7::compress_blocks(&settings, &RgbaSurface { data: c, width: w as u32, height: rows, stride: w as u32 * 4 }))
}

/// BC7 with an alpha channel worth keeping.
pub fn bc7a(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let (data, w, h) = pad::<4>(rgba, w, h);
    let settings = bc7::alpha_basic_settings();
    strips(&data, w, h, 4, |c, rows| bc7::compress_blocks(&settings, &RgbaSurface { data: c, width: w as u32, height: rows, stride: w as u32 * 4 }))
}

pub fn bc4(r: &[u8], w: usize, h: usize) -> Vec<u8> {
    let (data, w, h) = pad::<1>(r, w, h);
    strips(&data, w, h, 1, |c, rows| bc4::compress_blocks(&RSurface { data: c, width: w as u32, height: rows, stride: w as u32 }))
}

pub fn bc5(rg: &[u8], w: usize, h: usize) -> Vec<u8> {
    let (data, w, h) = pad::<2>(rg, w, h);
    strips(&data, w, h, 2, |c, rows| bc5::compress_blocks(&RgSurface { data: c, width: w as u32, height: rows, stride: w as u32 * 2 }))
}

pub fn bc6h(rgb: &[[f32; 3]], w: usize, h: usize) -> Vec<u8> {
    let half: Vec<u8> = rgb
        .iter()
        .flat_map(|p| [p[0], p[1], p[2], 1.0].into_iter().flat_map(|v| f16::from_f32(v.clamp(0.0, 65000.0)).to_le_bytes()))
        .collect();
    let (data, w, h) = pad::<8>(&half, w, h);
    let settings = bc6h::basic_settings();
    strips(&data, w, h, 8, |c, rows| bc6h::compress_blocks(&settings, &RgbaSurface { data: c, width: w as u32, height: rows, stride: w as u32 * 8 }))
}

/// Box-filter to half size (a 1-pixel side stays 1).
pub fn halve<T: Copy + Send + Sync + Default, const N: usize>(px: &[[T; N]], w: usize, h: usize, avg: impl Fn([[T; N]; 4]) -> [T; N] + Sync) -> (Vec<[T; N]>, usize, usize)
where
    [T; N]: Default,
{
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = vec![<[T; N]>::default(); nw * nh];
    out.par_chunks_mut(nw).enumerate().for_each(|(y, row)| {
        let (y0, y1) = ((y * 2).min(h - 1), (y * 2 + 1).min(h - 1));
        for (x, o) in row.iter_mut().enumerate() {
            let (x0, x1) = ((x * 2).min(w - 1), (x * 2 + 1).min(w - 1));
            *o = avg([px[y0 * w + x0], px[y0 * w + x1], px[y1 * w + x0], px[y1 * w + x1]]);
        }
    });
    (out, nw, nh)
}

pub fn mean<const N: usize>(q: [[f32; N]; 4]) -> [f32; N] {
    std::array::from_fn(|i| (q[0][i] + q[1][i] + q[2][i] + q[3][i]) * 0.25)
}

pub fn srgb_to_linear(v: u8) -> f32 {
    let c = v as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn linear_to_srgb(v: f32) -> u8 {
    let c = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (c * 255.0).round().clamp(0.0, 255.0) as u8
}

pub fn byte(v: f32) -> u8 {
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

/// sRGB albedo to a BC7 mip chain.
pub fn albedo_chain(rgb: &[u8], width: usize, height: usize) -> Vec<Vec<u8>> {
    let lut: [f32; 256] = std::array::from_fn(|i| srgb_to_linear(i as u8));
    let mut lin: Vec<[f32; 3]> = rgb.par_chunks(3).map(|p| [lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize]]).collect();
    let (mut w, mut h) = (width, height);
    let mut out = Vec::new();
    loop {
        let rgba: Vec<u8> = lin.par_iter().flat_map_iter(|p| [linear_to_srgb(p[0]), linear_to_srgb(p[1]), linear_to_srgb(p[2]), 255]).collect();
        out.push(bc7(&rgba, w, h));
        if w == 1 && h == 1 {
            return out;
        }
        (lin, w, h) = halve(&lin, w, h, mean);
    }
}

/// Colour with a cut-out mask (its red channel) in alpha.
pub fn cutout_chain(rgb: &[u8], mask: &[u8], size: usize) -> Vec<Vec<u8>> {
    let mut px: Vec<[f32; 4]> = rgb.chunks(3).zip(mask.chunks(3)).map(|(c, a)| [srgb_to_linear(c[0]), srgb_to_linear(c[1]), srgb_to_linear(c[2]), a[0] as f32 / 255.0]).collect();
    let mut levels = Vec::new();
    let mut w = size;
    loop {
        let bytes: Vec<u8> = px.iter().flat_map(|p| [linear_to_srgb(p[0]), linear_to_srgb(p[1]), linear_to_srgb(p[2]), byte(p[3])]).collect();
        levels.push(bc7a(&bytes, w, w));
        if w == 1 {
            return levels;
        }
        px = halve(&px, w, w, mean).0;
        w /= 2;
    }
}

/// sRGB colour with whatever alpha it has to a BC7 mip chain.
pub fn rgba_chain(rgba: &[u8], width: usize, height: usize) -> Vec<Vec<u8>> {
    let see_through = rgba.par_chunks(4).any(|p| p[3] != 255);
    let lut: [f32; 256] = std::array::from_fn(|i| srgb_to_linear(i as u8));
    let mut px: Vec<[f32; 4]> = rgba.par_chunks(4).map(|p| [lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize], p[3] as f32 / 255.0]).collect();
    let (mut w, mut h) = (width, height);
    let mut out = Vec::new();
    loop {
        let bytes: Vec<u8> = px.par_iter().flat_map_iter(|p| [linear_to_srgb(p[0]), linear_to_srgb(p[1]), linear_to_srgb(p[2]), byte(p[3])]).collect();
        out.push(if see_through { bc7a(&bytes, w, h) } else { bc7(&bytes, w, h) });
        if w == 1 && h == 1 {
            return out;
        }
        (px, w, h) = halve(&px, w, h, mean);
    }
}

/// Tangent-space normals (RGBA in) to a BC7 mip chain, for materials the ray tracer also reads:
/// it can't work out a missing blue channel. The lengths are as in `normal_chain`.
pub fn rgb_normal_chain(rgba: &[u8], width: usize, height: usize) -> (Vec<Vec<u8>>, Vec<Vec<f32>>) {
    let mut vec: Vec<[f32; 3]> = rgba.par_chunks(4).map(|p| unit([p[0], p[1], p[2]].map(|c| c as f32 / 127.5 - 1.0))).collect();
    let (mut w, mut h) = (width, height);
    let (mut out, mut lengths) = (Vec::new(), Vec::new());
    loop {
        lengths.push(vec.par_iter().map(|v| length(*v).min(1.0)).collect());
        let bytes: Vec<u8> = vec.par_iter().flat_map_iter(|v| { let [x, y, z] = unit(*v); [byte(x * 0.5 + 0.5), byte(y * 0.5 + 0.5), byte(z * 0.5 + 0.5), 255] }).collect();
        out.push(bc7(&bytes, w, h));
        if w == 1 && h == 1 {
            return (out, lengths);
        }
        (vec, w, h) = halve(&vec, w, h, mean);
    }
}

fn length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let l = length(v).max(1e-6);
    v.map(|c| c / l)
}

/// Tangent-space normals (OpenGL, +Y up) to a BC5 mip chain. Also returns, per mip, how long the
/// averaged normal is: 1 means flat agreement, shorter means the detail there was lost.
pub fn normal_chain(rgb: &[u8], width: usize, height: usize) -> (Vec<Vec<u8>>, Vec<Vec<f32>>) {
    let mut vec: Vec<[f32; 3]> = rgb
        .par_chunks(3)
        .map(|p| {
            let v: [f32; 3] = std::array::from_fn(|i| p[i] as f32 / 127.5 - 1.0);
            let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
            [v[0] / len, v[1] / len, v[2] / len]
        })
        .collect();
    let (mut w, mut h) = (width, height);
    let (mut out, mut lengths) = (Vec::new(), Vec::new());
    loop {
        let len: Vec<f32> = vec.par_iter().map(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().min(1.0)).collect();
        let rg: Vec<u8> = vec
            .par_iter()
            .zip(&len)
            .flat_map_iter(|(v, l)| [byte(v[0] / l.max(1e-6) * 0.5 + 0.5), byte(v[1] / l.max(1e-6) * 0.5 + 0.5)])
            .collect();
        out.push(bc5(&rg, w, h));
        lengths.push(len);
        if w == 1 && h == 1 {
            return (out, lengths);
        }
        (vec, w, h) = halve(&vec, w, h, mean);
    }
}

/// Toksvig: widen a mip texel's highlight by as much as the normals under it disagreed.
pub fn widen(roughness: f32, normal_len: f32) -> f32 {
    if normal_len > 0.9999 {
        return roughness;
    }
    let alpha2 = roughness.max(0.045).powi(4);
    let power = 2.0 / alpha2 - 2.0;
    let ft = normal_len / (normal_len + power * (1.0 - normal_len));
    (2.0 / (ft * power + 2.0)).powf(0.25).clamp(roughness, 1.0)
}

/// AO (red), roughness (green), metallic (blue), all linear, to a BC7 mip chain.
pub fn orm_chain(orm: &[[u8; 3]], width: usize, height: usize, normal_lengths: &[Vec<f32>]) -> Vec<Vec<u8>> {
    let mut vals: Vec<[f32; 3]> = orm.par_iter().map(|p| std::array::from_fn(|i| p[i] as f32 / 255.0)).collect();
    let (mut w, mut h) = (width, height);
    let mut out = Vec::new();
    loop {
        let lens = normal_lengths.get(out.len()).filter(|l| l.len() == vals.len());
        let rgba: Vec<u8> = vals
            .par_iter()
            .enumerate()
            .flat_map_iter(|(i, p)| {
                let rough = lens.map_or(p[1], |l| widen(p[1], l[i]));
                [byte(p[0]), byte(rough), byte(p[2]), 255]
            })
            .collect();
        out.push(bc7(&rgba, w, h));
        if w == 1 && h == 1 {
            return out;
        }
        (vals, w, h) = halve(&vals, w, h, mean);
    }
}

/// Linear RGB data in 0..1 (no colour space) to a BC7 mip chain.
pub fn data_chain(px: &[[f32; 3]], width: usize, height: usize) -> Vec<Vec<u8>> {
    let (mut vals, mut w, mut h) = (px.to_vec(), width, height);
    let mut out = Vec::new();
    loop {
        let rgba: Vec<u8> = vals.par_iter().flat_map_iter(|p| [byte(p[0]), byte(p[1]), byte(p[2]), 255]).collect();
        out.push(bc7(&rgba, w, h));
        if w == 1 && h == 1 {
            return out;
        }
        (vals, w, h) = halve(&vals, w, h, mean);
    }
}

/// How wide a relief map is. The parallax shader only ever reads heights, and fine height detail
/// makes relief shimmer, so 1K is plenty (the 4K normal map carries the fine detail).
pub const RELIEF_WIDTH: usize = 1024;

/// Take out height changes wider than about an eighth of the tile.
fn flatten(height: Vec<f32>, w: usize, h: usize) -> Vec<f32> {
    let mut low: Vec<[f32; 1]> = height.iter().map(|v| [*v]).collect();
    let (mut lw, mut lh) = (w, h);
    while lw > 16 && lh > 1 {
        (low, lw, lh) = halve(&low, lw, lh, mean);
    }
    let at = |x: i64, y: i64| low[y.rem_euclid(lh as i64) as usize * lw + x.rem_euclid(lw as i64) as usize][0];
    // Quadratic B-spline weights: a smooth blur over three coarse texels, wrapping at the edges.
    let weights = |t: f32| [0.5 * (0.5 - t) * (0.5 - t), 0.75 - t * t, 0.5 * (0.5 + t) * (0.5 + t)];
    height
        .par_iter()
        .enumerate()
        .map(|(i, v)| {
            let (fx, fy) = (((i % w) as f32 + 0.5) / w as f32 * lw as f32 - 0.5, ((i / w) as f32 + 0.5) / h as f32 * lh as f32 - 0.5);
            let (cx, cy) = (fx.round(), fy.round());
            let (wx, wy) = (weights(fx - cx), weights(fy - cy));
            let mut local = 0.0;
            for (j, wy) in wy.iter().enumerate() {
                for (k, wx) in wx.iter().enumerate() {
                    local += at(cx as i64 + k as i64 - 1, cy as i64 + j as i64 - 1) * wx * wy;
                }
            }
            v - local
        })
        .collect()
}

/// A height map (white high) to a relief depth map for Bevy's `StandardMaterial::depth_map`:
/// black is the surface, white the deepest point. Shrunk to `RELIEF_WIDTH`, softened by a texel,
/// flattened (some scans bulge across the whole tile, which would swamp the joints), and
/// stretched so the common surface level sits at zero and only joints, chips and cracks go in.
pub fn relief_chain(height: &[f32], width: usize, rows: usize) -> (Vec<Vec<u8>>, usize, usize) {
    let mut px: Vec<[f32; 1]> = height.iter().map(|v| [*v]).collect();
    let (mut w, mut h) = (width, rows);
    while w > RELIEF_WIDTH {
        (px, w, h) = halve(&px, w, h, mean);
    }
    // 3x3 tent blur, wrapping (the maps tile).
    let at = |x: usize, y: usize| px[(y % h) * w + x % w][0];
    let soft: Vec<f32> = (0..w * h)
        .into_par_iter()
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let mut sum = 0.0;
            for (dy, wy) in [(h - 1, 1.0), (0, 2.0), (1, 1.0)] {
                for (dx, wx) in [(w - 1, 1.0), (0, 2.0), (1, 1.0)] {
                    sum += at(x + dx, y + dy) * wx * wy;
                }
            }
            sum / 16.0
        })
        .collect();
    let soft = flatten(soft, w, h);
    let mut sorted = soft.clone();
    sorted.par_sort_unstable_by(f32::total_cmp);
    let pick = |q: f32| sorted[((sorted.len() - 1) as f32 * q) as usize];
    let (low, high) = (pick(0.01), pick(0.8));
    let span = (high - low).max(1e-4);
    let mut depth: Vec<[f32; 1]> = soft.iter().map(|v| [((high - v) / span).clamp(0.0, 1.0)]).collect();
    let (fw, fh) = (w, h);
    let mut out = Vec::new();
    loop {
        let r: Vec<u8> = depth.iter().map(|p| byte(p[0])).collect();
        out.push(bc4(&r, w, h));
        if w == 1 && h == 1 {
            return (out, fw, fh);
        }
        (depth, w, h) = halve(&depth, w, h, mean);
    }
}

/// Bake a set wet: water darkens the colour, turns the surface glossy and fills the pores, so the
/// normals flatten (which also stops a glossy rough surface from sparkling).
pub fn wet(albedo: &mut [u8], normal: &mut [u8], orm: &mut [[u8; 3]], amount: f32) {
    let w = amount.clamp(0.0, 1.0);
    let dark = 1.0 - 0.35 * w;
    albedo.par_iter_mut().for_each(|v| *v = (*v as f32 * dark).round() as u8);
    normal.par_chunks_mut(3).for_each(|p| {
        for c in &mut p[..2] {
            *c = (127.5 + (*c as f32 - 127.5) * (1.0 - 0.6 * w)).round() as u8;
        }
    });
    orm.par_iter_mut().for_each(|p| {
        let r = p[1] as f32 / 255.0;
        p[1] = byte(r + (r.min(0.12) - r) * w);
    });
}

/// DirectX (-Y) normal maps point green the other way; flip it to OpenGL (+Y).
pub fn dx_to_gl(rgb: &mut [u8]) {
    rgb.par_chunks_mut(3).for_each(|p| p[1] = 255 - p[1]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dx_normals_flip_green_only() {
        let mut p = [10, 20, 30];
        dx_to_gl(&mut p);
        assert_eq!(p, [10, 235, 30]);
    }

    #[test]
    fn flat_normals_keep_roughness_and_bumpy_ones_widen_it() {
        assert_eq!(widen(0.3, 1.0), 0.3);
        assert!(widen(0.3, 0.9) > 0.45);
    }

    #[test]
    fn relief_is_zero_on_the_surface_and_deep_in_the_joints() {
        // Courses of 24 rows of brick and 8 of mortar, on a wall that bulges in the middle.
        let height: Vec<f32> = (0..256 * 256)
            .map(|i| {
                let bulge = (i as f32 / 65536.0 * std::f32::consts::TAU).cos() * 0.3;
                bulge + if (i / 256) % 32 < 24 { 0.8 } else { 0.6 }
            })
            .collect();
        let (levels, w, h) = relief_chain(&height, 256, 256);
        assert_eq!((w, h, levels.len()), (256, 256, 9));
        // BC4 blocks are eight bytes; the first two are the block's end values.
        assert_eq!(levels[0].len(), 64 * 64 * 8);
        for course in 0..8 {
            let row = |y: usize| levels[0][(course * 8 + y) * 64 * 8].max(levels[0][(course * 8 + y) * 64 * 8 + 1]);
            assert!(row(3) < 90, "brick face {course} should be near the surface, not {}", row(3));
            assert!(row(6) > 180, "mortar {course} should be deep, not {}", row(6));
        }
    }

    #[test]
    fn block_counts_cover_tiny_mips() {
        for (w, h) in [(1usize, 1usize), (2, 2), (4, 4), (8, 8)] {
            let blocks = w.div_ceil(4) * h.div_ceil(4);
            assert_eq!(bc7(&vec![128; w * h * 4], w, h).len(), blocks * 16);
            assert_eq!(bc5(&vec![128; w * h * 2], w, h).len(), blocks * 16);
        }
    }
}
