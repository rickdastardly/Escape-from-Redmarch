//! An equirectangular 4K HDRI to BC6H cubemaps, laid out the way Bevy samples them (it flips Z
//! when it looks a direction up):
//!
//! * `<id>_cube.ktx2`: the sky to look at (`Skybox`)
//! * `<id>_diffuse.ktx2`, `<id>_specular.ktx2`: the same sky blurred for lighting
//!   (`EnvironmentMapLight`). Filtering here, with a fixed sample pattern, means the game has no
//!   noisy filtering to do at run time.

use crate::{encode, ktx2, source::Api};
use anyhow::{Context, Result};
use rayon::prelude::*;
use std::{
    f32::consts::{PI, TAU},
    path::Path,
};

/// Face size. 2048 keeps all the detail of a 4096-wide HDRI.
const FACE: usize = 2048;

/// The world direction seen at (s, t) in -1..1 on a cube face (+X, -X, +Y, -Y, +Z, -Z).
fn direction(face: usize, s: f32, t: f32) -> [f32; 3] {
    let c = match face {
        0 => [1.0, -t, -s],
        1 => [-1.0, -t, s],
        2 => [s, 1.0, t],
        3 => [s, -1.0, -t],
        4 => [s, -t, 1.0],
        _ => [-s, -t, -1.0],
    };
    let len = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    [c[0] / len, c[1] / len, -c[2] / len]
}

/// Where a world direction falls in the panorama: the middle is forward (-Z), right is +X.
fn panorama_uv(d: [f32; 3]) -> (f32, f32) {
    (d[0].atan2(-d[2]) / (2.0 * PI) + 0.5, d[1].clamp(-1.0, 1.0).acos() / PI)
}

fn sample(px: &[f32], w: usize, h: usize, u: f32, v: f32) -> [f32; 3] {
    let (x, y) = (u * w as f32 - 0.5, (v * h as f32 - 0.5).clamp(0.0, (h - 1) as f32));
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (x - x0, y - y0);
    let at = |xi: i64, yi: usize, c: usize| px[(yi.min(h - 1) * w + xi.rem_euclid(w as i64) as usize) * 3 + c];
    let (xi, yi) = (x0 as i64, y0 as usize);
    std::array::from_fn(|c| {
        let top = at(xi, yi, c) * (1.0 - tx) + at(xi + 1, yi, c) * tx;
        let bottom = at(xi, yi + 1, c) * (1.0 - tx) + at(xi + 1, yi + 1, c) * tx;
        top * (1.0 - ty) + bottom * ty
    })
}

/// Prefiltered map sizes. The specular map's mips run from mirror-sharp to fully rough.
const DIFFUSE: usize = 32;
const SPECULAR: usize = 256;
/// Light bounced off the ground (wet earth and tarmac), as a share of the sky's light. The HDRI is
/// all sky, so without this the underside of everything would be lit from below.
const GROUND: [f32; 3] = [0.13, 0.12, 0.105];

/// The panorama at falling sizes, so a wide blur can be sampled without aliasing.
struct Pyramid(Vec<(Vec<f32>, usize, usize)>);

impl Pyramid {
    fn new(px: Vec<f32>, w: usize, h: usize) -> Self {
        let mut levels = vec![(px, w, h)];
        while levels.last().unwrap().1 > 16 {
            let (p, w, h) = levels.last().unwrap();
            let rgb: Vec<[f32; 3]> = p.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
            let (n, nw, nh) = encode::halve(&rgb, *w, *h, |q| std::array::from_fn(|i| (q[0][i] + q[1][i] + q[2][i] + q[3][i]) * 0.25));
            levels.push((n.into_flattened(), nw, nh));
        }
        Pyramid(levels)
    }

    /// Light from direction `d`, averaged over about `solid_angle` steradians.
    fn light(&self, d: [f32; 3], solid_angle: f32) -> [f32; 3] {
        let (_, w, h) = self.0[0];
        let texel = 2.0 * PI * PI / (w * h) as f32;
        let level = ((solid_angle / texel).max(1.0).log2() * 0.5).round() as usize;
        let (px, w, h) = &self.0[level.min(self.0.len() - 1)];
        let (u, v) = panorama_uv(d);
        sample(px, *w, *h, u, v)
    }
}

/// Point `i` of `n` on an even, repeatable spread over the unit square.
fn hammersley(i: usize, n: usize) -> (f32, f32) {
    ((i as f32 + 0.5) / n as f32, (i as u32).reverse_bits() as f32 / 4_294_967_296.0)
}

/// Turn a direction around +Z into one around `n`.
fn around(n: [f32; 3], v: [f32; 3]) -> [f32; 3] {
    let up = if n[1].abs() < 0.99 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let t = cross(up, n);
    let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
    let t = t.map(|c| c / len);
    let b = cross(n, t);
    std::array::from_fn(|i| t[i] * v[0] + b[i] * v[1] + n[i] * v[2])
}

/// Average the light over a lobe around `n`: cosine-weighted for diffuse, GGX for `roughness`.
fn filter(light: &(impl Fn([f32; 3], f32) -> [f32; 3] + Sync), n: [f32; 3], lobe: Option<f32>, samples: usize) -> [f32; 3] {
    let (mut sum, mut weight) = ([0.0f32; 3], 0.0f32);
    for i in 0..samples {
        let (a, b) = hammersley(i, samples);
        let phi = TAU * b;
        let (l, w, pdf) = match lobe {
            None => {
                let (sin, cos) = (a.sqrt(), (1.0 - a).sqrt());
                ([sin * phi.cos(), sin * phi.sin(), cos], 1.0, cos / PI)
            }
            Some(rough) => {
                // Sample the half vector, then reflect the view (straight along the normal).
                let alpha2 = rough.powi(4);
                let cos_h = ((1.0 - a) / (1.0 + (alpha2 - 1.0) * a)).sqrt();
                let sin_h = (1.0 - cos_h * cos_h).max(0.0).sqrt();
                let l = [2.0 * cos_h * sin_h * phi.cos(), 2.0 * cos_h * sin_h * phi.sin(), 2.0 * cos_h * cos_h - 1.0];
                let d = cos_h * cos_h * (alpha2 - 1.0) + 1.0;
                (l, l[2], alpha2 / (PI * d * d) / 4.0)
            }
        };
        if w <= 0.0 {
            continue;
        }
        let c = light(around(n, l), 1.0 / (samples as f32 * pdf.max(1e-6)));
        for k in 0..3 {
            sum[k] += c[k] * w;
        }
        weight += w;
    }
    sum.map(|v| v / weight)
}

/// One mip of a cubemap (all six faces) from a function of direction, BC6H encoded.
fn faces(size: usize, f: impl Fn([f32; 3]) -> [f32; 3] + Sync) -> Vec<u8> {
    (0..6)
        .flat_map(|face| {
            let img: Vec<[f32; 3]> = (0..size * size)
                .into_par_iter()
                .map(|i| {
                    let at = |v: usize| (v as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                    f(direction(face, at(i % size), at(i / size)))
                })
                .collect();
            encode::bc6h(&img, size, size)
        })
        .collect()
}

fn build_lighting(px: Vec<f32>, w: usize, h: usize, id: &str, dir: &Path) -> Result<u64> {
    let sky = Pyramid::new(px, w, h);
    // What the ground gives back: its colour times the average light falling on it.
    let falling = filter(&|d, a| sky.light(d, a), [0.0, 1.0, 0.0], None, 4096);
    let ground: [f32; 3] = std::array::from_fn(|i| falling[i] * GROUND[i]);
    println!("sky light on flat ground: {falling:.3?} (times pi for lux per unit of brightness)");
    let light = |d: [f32; 3], solid_angle: f32| {
        let c = sky.light(d, solid_angle);
        let t = (d[1] / 0.06 + 0.5).clamp(0.0, 1.0);
        std::array::from_fn(|i| ground[i] + (c[i] - ground[i]) * t)
    };
    let diffuse = [faces(DIFFUSE, |n| filter(&light, n, None, 2048))];
    let mut bytes = ktx2::write(&dir.join(format!("{id}_diffuse.ktx2")), ktx2::Format::Bc6hUfloat, DIFFUSE as u32, DIFFUSE as u32, 6, &diffuse)?;
    let mips = SPECULAR.ilog2() as usize + 1;
    let specular: Vec<Vec<u8>> = (0..mips)
        .map(|m| {
            let rough = m as f32 / (mips - 1) as f32;
            let size = SPECULAR >> m;
            let texel = 4.0 * PI / (6 * size * size) as f32;
            if m == 0 { faces(size, |n| light(n, texel)) } else { faces(size, |n| filter(&light, n, Some(rough), 1024)) }
        })
        .collect();
    bytes += ktx2::write(&dir.join(format!("{id}_specular.ktx2")), ktx2::Format::Bc6hUfloat, SPECULAR as u32, SPECULAR as u32, 6, &specular)?;
    Ok(bytes)
}

pub fn build(api: &Api, id: &str, dir: &Path) -> Result<u64> {
    let files = api.polyhaven_files(id)?;
    let url = files["hdri"]["4k"]["hdr"]["url"].as_str().context("no 4K .hdr for this HDRI")?;
    let pano = image::load_from_memory_with_format(&api.bytes(url)?, image::ImageFormat::Hdr)?.to_rgb32f();
    let (pw, ph) = (pano.width() as usize, pano.height() as usize);
    let px = pano.into_raw();
    let bytes = build_lighting(px.clone(), pw, ph, id, dir)?;
    let out = dir.join(format!("{id}_cube.ktx2"));

    let mut levels: Vec<Vec<u8>> = Vec::new();
    for face in 0..6 {
        // 2x2 samples per texel.
        let mut img = vec![[0.0f32; 3]; FACE * FACE];
        img.par_chunks_mut(FACE).enumerate().for_each(|(y, row)| {
            for (x, o) in row.iter_mut().enumerate() {
                for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    let s = (x as f32 + dx) / FACE as f32 * 2.0 - 1.0;
                    let t = (y as f32 + dy) / FACE as f32 * 2.0 - 1.0;
                    let (u, v) = panorama_uv(direction(face, s, t));
                    let c = sample(&px, pw, ph, u, v);
                    for k in 0..3 {
                        o[k] += c[k] * 0.25;
                    }
                }
            }
        });
        let (mut w, mut h, mut level) = (FACE, FACE, 0);
        loop {
            if levels.len() <= level {
                levels.push(Vec::new());
            }
            // Faces are appended in order, so each mip level ends up holding all six.
            levels[level].extend(encode::bc6h(&img, w, h));
            if w == 1 {
                break;
            }
            (img, w, h) = encode::halve(&img, w, h, |q| std::array::from_fn(|i| (q[0][i] + q[1][i] + q[2][i] + q[3][i]) * 0.25));
            level += 1;
        }
    }
    Ok(bytes + ktx2::write(&out, ktx2::Format::Bc6hUfloat, FACE as u32, FACE as u32, 6, &levels)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_faces_point_the_right_way() {
        // Up is the top of the panorama, down the bottom.
        assert!(panorama_uv(direction(2, 0.0, 0.0)).1 < 0.01);
        assert!(panorama_uv(direction(3, 0.0, 0.0)).1 > 0.99);
        // Forward (-Z, which is the cube's +Z face) is the middle, and moving right on that face
        // moves right in the panorama, so the sky isn't mirrored.
        let (mid, _) = panorama_uv(direction(4, 0.0, 0.0));
        assert!((mid - 0.5).abs() < 0.01);
        assert!(panorama_uv(direction(4, 0.5, 0.0)).0 > mid);
    }

    #[test]
    fn filtering_keeps_even_light_even_and_faces_the_light() {
        for lobe in [None, Some(0.3), Some(1.0)] {
            let c = filter(&|_, _| [0.5, 1.0, 2.0], [0.6, 0.0, 0.8], lobe, 256);
            assert!((c[0] - 0.5).abs() < 1e-4 && (c[2] - 2.0).abs() < 1e-4);
            // Light only from above: a surface facing up gets more than one facing sideways.
            let above = |d: [f32; 3], _: f32| if d[1] > 0.0 { [1.0; 3] } else { [0.0; 3] };
            let (up, side) = (filter(&above, [0.0, 1.0, 0.0], lobe, 256), filter(&above, [1.0, 0.0, 0.0], lobe, 256));
            assert!(up[0] > 0.99 && (side[0] - 0.5).abs() < 0.05, "{lobe:?}: {up:?} {side:?}");
        }
    }
}
