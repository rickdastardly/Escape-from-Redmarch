//! The ground: every terrain layer packed into three texture arrays (`assets/textures/ground`).
//!
//! `colour.ktx2` holds colour and, in alpha, height (white high), `normal.ktx2` the normals and
//! `surface.ktx2` occlusion and roughness. The scans come from all over the world, so each is
//! graded here to sit together as one damp, overcast landscape, and its loose bright specks (dry
//! straw, pale pebbles) are calmed so the ground never crawls like film grain as you walk.

use crate::{
    encode,
    ktx2::{self, Format},
    source::{Api, Catalogue},
};
use anyhow::{Context, Result, ensure};
use rayon::prelude::*;
use std::path::Path;

pub const SIZE: usize = 2048;

/// One layer: the Poly Haven set, the average colour to bring it to (sRGB), and how much of its
/// saturation and of its fine contrast to keep.
pub struct Layer {
    pub id: &'static str,
    average: [u8; 3],
    saturation: f32,
    keep: f32,
}

const fn layer(id: &'static str, average: [u8; 3], saturation: f32, keep: f32) -> Layer {
    Layer { id, average, saturation, keep }
}

/// In the order `shaders/terrain.wesl` numbers them.
pub const LAYERS: [Layer; 8] = [
    layer("grass_ground", [72, 78, 47], 1.0, 0.9),        // 0 meadow
    layer("forest_leaves_03", [64, 53, 39], 0.75, 0.75),  // 1 woodland litter
    layer("rock_face_03", [98, 94, 86], 0.45, 0.9),       // 2 rock
    layer("brown_mud_03", [70, 61, 50], 0.9, 0.7),        // 3 churned mud
    layer("raked_dirt", [92, 80, 64], 1.0, 0.7),          // 4 trodden dirt
    layer("muddy_tracks", [68, 57, 45], 0.4, 1.0),        // 5 tyre tracks (run along v)
    layer("brown_mud_leaves_01", [70, 71, 46], 0.75, 0.7), // 6 weeds creeping in
    layer("rocky_trail", [100, 92, 80], 0.7, 0.8),        // 7 stony track
];

fn half<const N: usize>(v: Vec<[f32; N]>, w: usize) -> Vec<[f32; N]>
where
    [f32; N]: Default,
{
    encode::halve(&v, w, w, encode::mean).0
}

pub fn build(api: &Api, catalogue: &Catalogue, dir: &Path) -> Result<u64> {
    std::fs::create_dir_all(dir)?;
    let count = LAYERS.len();
    // Per map, per mip level, the layers one after another.
    let mut out: [Vec<Vec<u8>>; 3] = Default::default();
    for (i, l) in LAYERS.iter().enumerate() {
        let c = catalogue.get("polyhaven", l.id).with_context(|| format!("no set called {}", l.id))?;
        let maps = api.download_maps(c)?;
        let (height, hw, hh) = api.download_height(c)?;
        ensure!(maps.width == maps.height && maps.width.is_power_of_two() && hw == hh, "{} isn't square", l.id);
        let lut: Vec<f32> = (0..=255).map(|v| encode::srgb_to_linear(v as u8)).collect();
        let mut w = maps.width;
        let mut colour: Vec<[f32; 3]> = maps.albedo.par_chunks(3).map(|p| [lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize]]).collect();
        let mut normal: Vec<[f32; 3]> = maps.normal.par_chunks(3).map(|p| std::array::from_fn(|k| p[k] as f32 / 127.5 - 1.0)).collect();
        let mut orm: Vec<[f32; 3]> = maps.orm.par_iter().map(|p| std::array::from_fn(|k| p[k] as f32 / 255.0)).collect();
        drop(maps);
        while w > SIZE {
            (colour, normal, orm) = (half(colour, w), half(normal, w), half(orm, w));
            w /= 2;
        }
        ensure!(w == SIZE, "{} is smaller than {SIZE}", l.id);
        let height = {
            let (mut h, mut hw): (Vec<[f32; 1]>, usize) = (height.into_iter().map(|v| [v]).collect(), hw);
            while hw > SIZE {
                h = half(h, hw);
                hw /= 2;
            }
            ensure!(hw == SIZE, "{}: height map is smaller than {SIZE}", l.id);
            // Stretched so every layer's relief runs from 0 to 1.
            let mut sorted: Vec<f32> = h.iter().step_by(97).map(|v| v[0]).collect();
            sorted.sort_by(f32::total_cmp);
            let (lo, hi) = (sorted[sorted.len() / 100], sorted[sorted.len() * 99 / 100]);
            h.into_iter().map(|v| ((v[0] - lo) / (hi - lo).max(1e-4)).clamp(0.0, 1.0)).collect::<Vec<f32>>()
        };
        grade(&mut colour, l);

        let mut px: Vec<[f32; 4]> = colour.iter().zip(&height).map(|(c, h)| [c[0], c[1], c[2], *h]).collect();
        let mut surf: Vec<[f32; 2]> = orm.iter().map(|p| [p[0], p[1]]).collect();
        let mut level = 0;
        let mut w = SIZE;
        loop {
            let lens: Vec<f32> = normal.par_iter().map(|v| v.iter().map(|k| k * k).sum::<f32>().sqrt().clamp(1e-6, 1.0)).collect();
            let rgba: Vec<u8> = px.par_iter().flat_map_iter(|p| [encode::linear_to_srgb(p[0]), encode::linear_to_srgb(p[1]), encode::linear_to_srgb(p[2]), encode::byte(p[3])]).collect();
            let rg: Vec<u8> = normal.par_iter().zip(&lens).flat_map_iter(|(v, l)| [encode::byte(v[0] / l * 0.5 + 0.5), encode::byte(v[1] / l * 0.5 + 0.5)]).collect();
            // As the bumps blur away, the roughness takes over from them.
            let ao: Vec<u8> = surf.par_iter().zip(&lens).flat_map_iter(|(p, l)| [encode::byte(p[0]), encode::byte(if level == 0 { p[1] } else { encode::widen(p[1], *l) })]).collect();
            for (map, blocks) in out.iter_mut().zip([encode::bc7a(&rgba, w, w), encode::bc5(&rg, w, w), encode::bc5(&ao, w, w)]) {
                if map.len() <= level {
                    map.push(Vec::with_capacity(blocks.len() * count));
                }
                map[level].extend(blocks);
            }
            if w == 1 {
                break;
            }
            (px, normal, surf) = (half(px, w), half(normal, w), half(surf, w));
            w /= 2;
            level += 1;
        }
        println!("ground {i} {}", l.id);
    }
    let mut bytes = 0;
    for (levels, (name, format)) in out.iter().zip([("colour", Format::Bc7Srgb), ("normal", Format::Bc5Unorm), ("surface", Format::Bc5Unorm)]) {
        bytes += ktx2::write_array(&dir.join(format!("{name}.ktx2")), format, SIZE as u32, SIZE as u32, count as u32, levels)?;
    }
    Ok(bytes)
}

/// Mute and calm one layer's colour, and bring its average to where the others are.
fn grade(px: &mut [[f32; 3]], l: &Layer) {
    // The local average: a blur over 1/64 of the tile.
    let (mut low, mut w) = (px.to_vec(), SIZE);
    while w > SIZE / 32 {
        low = half(low, w);
        w /= 2;
    }
    let at = |x: i64, y: i64| low[(y.rem_euclid(w as i64) * w as i64 + x.rem_euclid(w as i64)) as usize];
    px.par_chunks_mut(SIZE).enumerate().for_each(|(y, row)| {
        let fy = (y as f32 + 0.5) / SIZE as f32 * w as f32 - 0.5;
        let (y0, ty) = (fy.floor() as i64, fy - fy.floor());
        for (x, p) in row.iter_mut().enumerate() {
            let fx = (x as f32 + 0.5) / SIZE as f32 * w as f32 - 0.5;
            let (x0, tx) = (fx.floor() as i64, fx - fx.floor());
            let (a, b, c, d) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
            for k in 0..3 {
                let mean = (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + d[k] * tx) * ty;
                let off = p[k] - mean;
                // Bright specks are pulled in harder than dark crevices.
                p[k] = mean + off * if off > 0.0 { l.keep * l.keep } else { l.keep };
            }
            let grey = p[0] * 0.2126 + p[1] * 0.7152 + p[2] * 0.0722;
            for k in 0..3 {
                p[k] = (grey + (p[k] - grey) * l.saturation).max(0.0);
            }
        }
    });
    let mean = px.par_iter().map(|p| p.map(f64::from)).reduce(|| [0.0; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]]).map(|v| (v / (SIZE * SIZE) as f64) as f32);
    let gain: [f32; 3] = std::array::from_fn(|k| encode::srgb_to_linear(l.average[k]) / mean[k].max(1e-4));
    px.par_iter_mut().for_each(|p| *p = std::array::from_fn(|k| (p[k] * gain[k]).min(1.0)));
}
