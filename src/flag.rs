//! Flags, as cloth: a canvas heading with brass eyelets, panels sewn side by side, the mark cut from
//! another cloth and stitched round its edge, patches, and what the weather has done since.

use bevy::prelude::*;

/// Metres along and down.
pub const SIZE: Vec2 = Vec2::new(2.4, 1.6);

/// Is `p` (-1 to 1 each way, y up) inside this outline?
fn inside(poly: &[(f32, f32)], p: Vec2) -> bool {
    let mut odd = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.1 > p.y) != (b.1 > p.y) && p.x < (b.0 - a.0) * (p.y - a.1) / (b.1 - a.1) + a.0 {
            odd = !odd;
        }
    }
    odd
}

/// What's drawn on a flag.
pub fn drawn(k: u8, p: Vec2) -> bool {
    let line = |a: (f32, f32), b: (f32, f32), w: f32| crate::region::off(Vec2::from(a), Vec2::from(b), p) < w;
    let ring = |c: (f32, f32), r: f32, w: f32| (p.distance(Vec2::from(c)) - r).abs() < w;
    let m = Vec2::new(p.x.abs(), p.y);
    let mirror = |poly: &[(f32, f32)]| inside(poly, m);
    match k {
        // A pine.
        0 => mirror(&[(-0.01, 0.92), (0.34, 0.42), (0.18, 0.42), (0.5, 0.02), (0.28, 0.02), (0.68, -0.52), (0.09, -0.52), (0.09, -0.86), (-0.01, -0.86)]),
        // A star in a gear ring.
        1 => {
            let a = p.x.atan2(p.y).rem_euclid(std::f32::consts::TAU / 5.0) - std::f32::consts::PI / 5.0;
            let q = Vec2::new(a.abs(), p.length());
            let edge = 0.60 / (1.0 + (std::f32::consts::PI / 5.0 - q.x) * 2.3).max(0.2);
            q.y < edge || ring((0.0, 0.0), 0.82, 0.07)
        }
        // Three breaking waves.
        2 => [0.42, -0.08, -0.58].iter().any(|y| (p.y - y - 0.15 * ((p.x * 4.4 + y * 3.0).sin().abs().powf(0.7) * 2.0 - 1.0)).abs() < 0.095 && p.x.abs() < 0.86),
        // A bell under a cross.
        3 => {
            mirror(&[(-0.01, 0.42), (0.2, 0.36), (0.3, 0.12), (0.36, -0.28), (0.6, -0.52), (-0.01, -0.52)]) || p.distance(Vec2::new(0.0, -0.66)) < 0.12 || line((0.0, 0.42), (0.0, 0.94), 0.055) || line((-0.2, 0.74), (0.2, 0.74), 0.055)
        }
        // An anchor.
        4 => {
            ring((0.0, 0.7), 0.14, 0.055)
                || line((0.0, 0.54), (0.0, -0.76), 0.07)
                || line((-0.32, 0.34), (0.32, 0.34), 0.06)
                || ring((0.0, -0.18), 0.6, 0.075) && p.y < -0.3
                || mirror(&[(0.44, -0.34), (0.78, -0.34), (0.66, -0.04)])
        }
        // A heron among reeds.
        5 => {
            line((-0.05, -0.8), (-0.05, -0.2), 0.035)
                || line((0.1, -0.8), (0.1, -0.2), 0.035)
                || ((p - Vec2::new(0.06, -0.02)) / Vec2::new(0.4, 0.22)).length() < 1.0
                || line((-0.24, 0.08), (-0.34, 0.42), 0.065)
                || line((-0.34, 0.42), (-0.2, 0.68), 0.06)
                || inside(&[(-0.26, 0.78), (-0.1, 0.72), (-0.16, 0.6), (-0.78, 0.6)], p)
                || line((0.62, -0.84), (0.68, 0.5), 0.032)
                || line((0.68, 0.34), (0.69, 0.66), 0.075)
                || line((0.8, -0.84), (0.86, 0.16), 0.032)
                || line((0.86, 0.02), (0.87, 0.32), 0.075)
        }
        // A drop with a leaf in it.
        6 => {
            let drop = if p.y > -0.1 { p.x.abs() < 0.56 * ((0.9 - p.y) / 1.0).max(0.0).powf(1.25) } else { p.distance(Vec2::new(0.0, -0.22)) < 0.565 };
            let leaf = p.distance(Vec2::new(-0.26, -0.24)) < 0.42 && p.distance(Vec2::new(0.26, -0.24)) < 0.42;
            drop && (!leaf || line((0.0, -0.55), (0.0, 0.02), 0.03))
        }
        // A bolt between two pylons' wires.
        7 => inside(&[(0.16, 0.9), (-0.44, -0.06), (-0.04, -0.06), (-0.2, -0.9), (0.44, 0.14), (0.04, 0.14)], p) || (p.x.abs() > 0.5 && [0.34, 0.0, -0.34].iter().any(|y| (p.y - y + 0.1 * (p.x.abs() - 0.75).powi(2) * 4.0).abs() < 0.045) && p.x.abs() < 0.94),
        // A wolf, head on.
        8 => {
            let head = mirror(&[(-0.01, 0.36), (0.2, 0.42), (0.5, 0.92), (0.62, 0.3), (0.84, -0.06), (0.52, -0.16), (0.42, -0.36), (0.2, -0.5), (0.13, -0.86), (-0.01, -0.9)]);
            let eye = mirror(&[(0.16, 0.0), (0.46, 0.17), (0.38, -0.02)]);
            let nose = mirror(&[(-0.01, -0.62), (0.09, -0.62), (0.05, -0.74), (-0.01, -0.77)]);
            head && !eye && !nose
        }
        // Two peaks with snow on them.
        9 => {
            let big = inside(&[(-0.94, -0.62), (-0.2, 0.72), (0.56, -0.62)], p);
            let small = inside(&[(0.1, -0.62), (0.52, 0.24), (0.96, -0.62)], p);
            let snow = inside(&[(-0.52, 0.12), (-0.36, 0.0), (-0.22, 0.14), (-0.06, -0.02), (0.12, 0.13), (0.12, 0.06), (-0.06, -0.1), (-0.22, 0.05), (-0.36, -0.1), (-0.56, 0.04)], p);
            (big || small) && !snow
        }
        // A hammer and a spanner, crossed.
        10 => {
            let (c, s) = (std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2);
            let q = Vec2::new(p.x * c + p.y * s, -p.x * s + p.y * c);
            let r = Vec2::new(-p.x * c + p.y * s, p.x * s + p.y * c);
            let hammer = q.y.abs() < 0.075 && q.x.abs() < 0.88 || (0.52..0.86).contains(&q.x) && q.y.abs() < 0.33;
            let spanner = r.y.abs() < 0.08 && r.x.abs() < 0.68 || (r - Vec2::new(0.74, 0.0)).length() < 0.24 && !(r.x > 0.72 && r.y.abs() < 0.1) || ((r + Vec2::new(0.74, 0.0)).length() - 0.13).abs() < 0.075;
            hammer || spanner
        }
        // A flame.
        11 => {
            let out = inside(&[(0.02, 0.95), (0.3, 0.5), (0.28, 0.24), (0.42, 0.38), (0.6, -0.06), (0.56, -0.5), (0.3, -0.84), (-0.3, -0.84), (-0.58, -0.48), (-0.56, -0.04), (-0.36, 0.3), (-0.26, 0.06), (-0.16, 0.5)], p);
            let core = inside(&[(0.04, 0.12), (0.22, -0.22), (0.24, -0.54), (0.1, -0.72), (-0.12, -0.72), (-0.26, -0.5), (-0.16, -0.24), (-0.08, -0.34)], p);
            out && !core
        }
        // A stag's head and antlers.
        12 => {
            mirror(&[(-0.01, -0.02), (0.14, 0.02), (0.38, 0.1), (0.2, -0.14), (0.17, -0.42), (0.09, -0.84), (-0.01, -0.88)])
                || [((0.1, 0.0), (0.24, 0.36)), ((0.24, 0.36), (0.58, 0.5)), ((0.58, 0.5), (0.66, 0.9)), ((0.42, 0.44), (0.4, 0.82)), ((0.2, 0.26), (0.12, 0.62)), ((0.6, 0.6), (0.84, 0.72))].iter().any(|(a, b)| crate::region::off(Vec2::from(*a), Vec2::from(*b), m) < 0.05)
        }
        // Three arrows, tied.
        13 => {
            [-0.62f32, 0.0, 0.62].iter().any(|a| {
                let q = Vec2::from_angle(-*a).rotate(p + Vec2::Y * 0.12);
                q.x.abs() < 0.045 && q.y.abs() < 0.74 || inside(&[(-0.14, 0.62), (0.0, 0.98), (0.14, 0.62)], q) || q.y < -0.5 && q.y > -0.82 && q.x.abs() < 0.13 && (q.x.abs() * 1.0 + q.y * 6.0).rem_euclid(0.6) < 0.36
            }) || p.x.abs() < 0.26 && (p.y + 0.12).abs() < 0.075
        }
        // A crown.
        _ => mirror(&[(-0.01, 0.62), (0.2, 0.02), (0.56, 0.42), (0.68, -0.46), (-0.01, -0.46)]) || [(0.0, 0.7), (0.6, 0.5)].iter().any(|c| m.distance(Vec2::from(*c)) < 0.1) || p.x.abs() < 0.68 && (-0.7..-0.55).contains(&p.y),
    }
}

type Line = ((f32, f32), (f32, f32));

/// The needlework inside a mark: lines in the other colour, and whether they're the same both sides.
fn sewn(k: u8) -> (&'static [Line], bool) {
    match k {
        0 => (&[((0.0, 0.80), (0.0, -0.50)), ((0.0, 0.62), (0.15, 0.50)), ((0.0, 0.40), (0.24, 0.20)), ((0.0, 0.22), (0.33, 0.07)), ((0.0, 0.0), (0.33, -0.22)), ((0.0, -0.20), (0.48, -0.45)), ((0.0, -0.36), (0.26, -0.48))], true),
        1 => (&[((0.0, 0.0), (0.0, 0.52)), ((0.0, 0.0), (0.49, 0.16)), ((0.0, 0.0), (0.30, -0.42)), ((0.0, 0.0), (0.0, -0.20)), ((0.0, 0.0), (0.19, 0.06)), ((0.0, 0.0), (0.12, 0.17)), ((0.0, 0.0), (0.19, -0.06))], true),
        3 => (&[((0.0, 0.29), (0.24, 0.23)), ((0.0, 0.23), (0.25, 0.17)), ((0.0, -0.25), (0.35, -0.25)), ((0.0, -0.31), (0.36, -0.31)), ((0.0, -0.45), (0.50, -0.45)), ((0.17, 0.10), (0.21, -0.18)), ((0.09, 0.12), (0.10, -0.18))], true),
        4 => (&[((0.0, 0.50), (0.0, -0.70)), ((0.05, 0.40), (-0.05, 0.28)), ((0.05, 0.20), (-0.05, 0.08)), ((0.05, 0.0), (-0.05, -0.12)), ((0.05, -0.20), (-0.05, -0.32)), ((0.05, -0.40), (-0.05, -0.52)), ((-0.26, 0.34), (0.26, 0.34))], false),
        5 => (&[((-0.18, 0.05), (0.10, 0.06)), ((0.10, 0.06), (0.38, -0.05)), ((-0.18, 0.0), (0.12, -0.03)), ((0.12, -0.03), (0.34, -0.11)), ((-0.12, -0.07), (0.10, -0.11)), ((0.10, -0.11), (0.26, -0.16)), ((-0.23, 0.68), (-0.19, 0.68)), ((-0.70, 0.62), (-0.30, 0.67)), ((-0.24, 0.72), (-0.14, 0.64))], false),
        6 => (&[((0.24, 0.10), (0.40, -0.12)), ((0.40, -0.12), (0.44, -0.30)), ((0.44, -0.30), (0.34, -0.52)), ((0.12, 0.42), (0.26, 0.22))], true),
        8 => (&[((0.0, 0.28), (0.0, -0.30)), ((0.24, 0.40), (0.46, 0.74)), ((0.46, 0.74), (0.50, 0.32)), ((0.20, 0.20), (0.52, 0.27)), ((0.56, 0.10), (0.74, -0.06)), ((0.50, 0.02), (0.60, -0.10)), ((0.44, -0.10), (0.46, -0.20)), ((0.10, -0.10), (0.16, -0.44)), ((0.16, -0.44), (0.09, -0.56)), ((0.24, -0.22), (0.32, -0.36)), ((0.06, 0.26), (0.14, 0.34))], true),
        9 => (&[((-0.20, -0.10), (-0.10, -0.56)), ((-0.36, -0.14), (-0.44, -0.56)), ((-0.36, -0.14), (-0.62, -0.50)), ((-0.06, -0.14), (0.14, -0.50)), ((0.52, 0.16), (0.46, -0.52)), ((0.52, 0.0), (0.70, -0.50)), ((-0.20, 0.62), (-0.20, 0.18))], false),
        11 => (&[((0.36, 0.16), (0.48, -0.10)), ((0.48, -0.10), (0.46, -0.46)), ((0.12, 0.62), (0.18, 0.20)), ((0.18, 0.20), (0.34, -0.16)), ((-0.44, -0.08), (-0.46, -0.44)), ((-0.18, 0.28), (-0.16, -0.04)), ((-0.36, 0.10), (-0.30, -0.30))], false),
        12 => (&[((0.09, -0.14), (0.15, -0.20)), ((0.15, -0.20), (0.10, -0.24)), ((0.0, -0.10), (0.05, -0.60)), ((0.02, -0.76), (0.07, -0.72)), ((0.18, 0.0), (0.32, 0.07)), ((0.12, 0.06), (0.24, 0.36)), ((0.24, 0.36), (0.58, 0.50)), ((0.58, 0.50), (0.65, 0.84))], true),
        14 => (&[((0.0, -0.36), (0.64, -0.36)), ((0.0, -0.18), (0.62, -0.18)), ((0.0, -0.21), (0.06, -0.27)), ((0.06, -0.27), (0.0, -0.33)), ((0.30, -0.21), (0.36, -0.27)), ((0.36, -0.27), (0.30, -0.33)), ((0.30, -0.33), (0.24, -0.27)), ((0.24, -0.27), (0.30, -0.21)), ((0.05, 0.44), (0.19, -0.08)), ((0.22, -0.08), (0.52, 0.28))], true),
        _ => (&[], false),
    }
}

/// 0 to 1, the same every time for the same numbers.
fn dice(a: i32, b: i32, seed: u32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.0
}

/// Smooth lumps, 0 to 1, one to a unit.
fn lumps(p: Vec2, seed: u32) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let at = |x: i32, y: i32| dice(i.x as i32 + x, i.y as i32 + y, seed);
    let (a, b) = (at(0, 0) + (at(1, 0) - at(0, 0)) * f.x, at(0, 1) + (at(1, 1) - at(0, 1)) * f.x);
    a + (b - a) * f.y
}

fn clouds(p: Vec2, seed: u32) -> f32 {
    lumps(p, seed) * 0.55 + lumps(p * 2.3 + 7.0, seed + 1) * 0.3 + lumps(p * 5.1 + 3.0, seed + 2) * 0.15
}

fn ramp(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far into the second colour's panels a place is, in metres: under nothing is the main colour.
/// Every people cuts its flag a different way.
fn cut(k: u8, p: Vec2) -> f32 {
    let (fly, foot) = (SIZE.x - p.x, SIZE.y - p.y);
    match k % 7 {
        // Bars along the top and bottom.
        0 => 0.2 - p.y.min(foot),
        // A bar down each end.
        1 => 0.38 - p.x.min(fly),
        // A wedge driven in from the pole.
        2 => 0.56 - p.x * 0.78 - (p.y - SIZE.y * 0.5).abs() * 0.62,
        // Two thin stripes across, top and bottom.
        3 => 0.045 - ((p.y - SIZE.y * 0.5).abs() - 0.655).abs(),
        // The corners turned.
        4 => (0.62 - (p.x.min(fly) + p.y.min(foot))) * 0.707,
        // A border all round.
        5 => 0.12 - p.x.min(fly).min(p.y.min(foot)),
        // A wide bar by the pole.
        _ => 0.5 - p.x,
    }
}

/// Thread by thread along a line of stitching: `along` it and `off` it in metres, `long` each. How
/// much of the place is thread.
fn stitch(along: f32, off: f32, long: f32) -> f32 {
    let u = (along / long).rem_euclid(1.0);
    ramp(0.0024, 0.0009, off.abs()) * ramp(0.0, 0.12, u) * ramp(0.72, 0.6, u)
}

/// A flag's picture and the shape of its surface, `w` across: colour with what's worn away left
/// clear, and height in millimetres.
fn weave(k: u8, dye: Vec3, w: usize) -> (Vec<[f32; 4]>, Vec<f32>) {
    let h = w * 2 / 3;
    let m = SIZE.x / w as f32;
    let seed = 100 + k as u32 * 17 + (dye.x * 251.0) as u32 * 3 + (dye.z * 241.0) as u32 * 7;
    let light = dye.dot(Vec3::new(0.3, 0.59, 0.11));
    // Pale on dark, dark on pale.
    let ink = if light > 0.5 { Vec3::new(0.13, 0.115, 0.12) } else { Vec3::new(0.86, 0.81, 0.69) };
    let second = if light > 0.5 {
        dye * 0.34
    } else if light < 0.06 {
        Vec3::new(0.40, 0.09, 0.07)
    } else {
        dye * 0.42
    };
    let canvas = Vec3::new(0.72, 0.67, 0.55);

    // The mark, and how deep into it each place is, from a soft copy of itself.
    let mut mark = vec![0.0f32; w * h];
    let half = 0.66;
    let lines = sewn(k);
    for y in 0..h {
        for x in 0..w {
            let mut n = 0;
            for (sx, sy) in [(0.17, 0.33), (0.5, 0.83), (0.83, 0.17), (0.33, 0.67), (0.67, 0.5), (0.95, 0.95)] {
                let p = Vec2::new((x as f32 + sx) * m - SIZE.x * 0.5 - 0.02, SIZE.y * 0.5 - (y as f32 + sy) * m) / half;
                n += (p.abs().max_element() < 1.0 && drawn(k, p)) as u32;
            }
            mark[y * w + x] = n as f32 / 6.0;
        }
    }
    let soft = {
        let r = ((0.011 / m).round() as usize).max(1);
        let mut a = mark.clone();
        for _ in 0..2 {
            for (count, stride, lines, step) in [(w, 1, h, w), (h, w, w, 1)] {
                let mut row = vec![0.0f32; count];
                for l in 0..lines {
                    let at = |i: usize| l * step + i * stride;
                    let mut sum: f32 = (0..=r).map(|i| a[at(i.min(count - 1))]).sum::<f32>() + a[at(0)] * r as f32;
                    for (i, v) in row.iter_mut().enumerate() {
                        *v = sum / (2 * r + 1) as f32;
                        sum += a[at((i + r + 1).min(count - 1))] - a[at(i.saturating_sub(r))];
                    }
                    for (i, v) in row.iter().enumerate() {
                        a[at(i)] = *v;
                    }
                }
            }
        }
        a
    };

    // Patches: where, which way round, how big, and what of.
    let patches: Vec<(Vec2, Vec2, Vec2, Vec3)> = (0..2)
        .map(|i| {
            let d = |j: i32| dice(i, j, seed);
            let at = Vec2::new(if i == 0 { 1.95 + d(0) * 0.22 } else { 0.3 + d(0) * 0.35 }, if d(1) < 0.5 { 0.22 + d(2) * 0.2 } else { 1.18 + d(2) * 0.2 });
            let cloth = [Vec3::new(0.34, 0.33, 0.22), Vec3::new(0.42, 0.37, 0.29), Vec3::new(0.22, 0.25, 0.30), dye.lerp(Vec3::splat(0.4), 0.35)][(d(3) * 3.99) as usize];
            (at, Vec2::from_angle((d(4) - 0.5) * 0.5), Vec2::new(0.06 + d(5) * 0.05, 0.05 + d(6) * 0.04), cloth)
        })
        .collect();
    let holes: Vec<(Vec2, f32)> = (0..4).map(|i| (Vec2::new(0.5 + dice(i, 20, seed) * 1.8, 0.12 + dice(i, 21, seed) * 1.36), 0.006 + dice(i, 22, seed) * 0.009)).collect();
    // One long tear in from the fly.
    let tear = (0.35 + dice(0, 30, seed) * 0.9, 0.16 + dice(0, 31, seed) * 0.2);

    let mut out = Vec::with_capacity(w * h);
    let mut high = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * m;
            let i = y * w + x;
            let (warp, weft) = (dice((p.x / 0.0032) as i32, 0, seed), dice(0, (p.y / 0.0032) as i32, seed + 5));
            // Threads: no two quite the same colour or thickness.
            let over = ((x + y) % 2) as f32;
            let mut c;
            let mut z = 0.10 * over + 0.16 * (warp + weft);
            let thread = 0.90 + 0.10 * warp + 0.10 * weft + 0.03 * over;
            let head = 0.062;
            if p.x < head {
                // The heading: doubled canvas, two rows of stitching, a brass eyelet at each end.
                c = canvas * (0.86 + 0.18 * lumps(p * 330.0, seed + 9)) * thread;
                z += 1.3;
                let s = stitch(p.y, p.x - head + 0.006, 0.011).max(stitch(p.y + 0.004, p.x - 0.007, 0.011));
                c = c.lerp(Vec3::new(0.86, 0.82, 0.72), s);
                z += s * 0.5 - 0.5 * ramp(0.006, 0.0, (p.x - head + 0.006).abs());
                for ey in [0.05, SIZE.y * 0.5, SIZE.y - 0.05] {
                    let r = p.distance(Vec2::new(0.029, ey));
                    if r < 0.0185 {
                        let round = ((r - 0.0135) / 0.005).clamp(-1.0, 1.0);
                        c = Vec3::new(0.52, 0.40, 0.17) * (0.75 + 0.4 * lumps(p * 260.0, seed + 11));
                        z = 1.5 + 2.4 * (1.0 - round * round).max(0.0).sqrt();
                        if r < 0.009 {
                            c = Vec3::splat(0.03);
                            z = 0.0;
                        }
                    } else {
                        // Rust and old rope have run from it.
                        let run = ramp(0.05, 0.015, r) + ramp(0.012, 0.0, (p.x - 0.029).abs()) * ramp(0.14, 0.0, p.y - ey) * ((p.y > ey) as u32 as f32);
                        c = c.lerp(Vec3::new(0.30, 0.17, 0.08), 0.5 * run.min(1.0));
                    }
                }
            } else {
                // Panels, felled together: a raised seam with a row of stitches down each side of it.
                let d = cut(k, p);
                let main = if d > 0.0 { second } else { dye };
                c = main * thread;
                // Which way the seam runs, to lay the stitches along it.
                let e = 0.004;
                let g = Vec2::new(cut(k, p + Vec2::X * e) - cut(k, p - Vec2::X * e), cut(k, p + Vec2::Y * e) - cut(k, p - Vec2::Y * e)).normalize_or_zero();
                let along = p.dot(g.perp());
                let fold = ramp(0.0115, 0.0085, d.abs());
                z += 0.9 * fold;
                c *= 1.0 - 0.22 * ramp(0.004, 0.0, (d.abs() - 0.012).abs());
                let s = stitch(along, d.abs() - 0.0068, 0.0095);
                c = c.lerp(main * 0.55 + Vec3::splat(0.30), s * 0.85);
                z += s * 0.35 - 0.35 * ramp(0.004, 0.001, (d.abs() - 0.0068).abs());

                // The mark, on top: its own cloth, a satin-stitched edge, and a pucker round it.
                let (on, deep) = (mark[i], soft[i]);
                if on > 0.0 {
                    let at = |x: usize, y: usize| soft[y.min(h - 1) * w + x.min(w - 1)];
                    let g = Vec2::new(at(x + 2, y) - at(x.saturating_sub(2), y), at(x, y + 2) - at(x, y.saturating_sub(2)));
                    let edge = ramp(0.93, 0.84, deep);
                    let mut a = ink * (0.87 + 0.08 * warp + 0.09 * weft);
                    // Satin: threads side by side, straight out across the edge.
                    let t = p.dot(g.normalize_or(Vec2::X).perp()) / 0.0036;
                    let satin = (t.rem_euclid(1.0) * std::f32::consts::PI).sin();
                    let of = dice(t.floor() as i32, 3, seed);
                    a = a.lerp(ink * (0.62 + 0.34 * satin + 0.12 * of), edge);
                    z += on * (0.55 + edge * (0.75 + 0.3 * satin));
                    // Needlework: a cord laid on and whipped down.
                    let q = Vec2::new(p.x - SIZE.x * 0.5 - 0.02, SIZE.y * 0.5 - p.y) / half;
                    let q = if lines.1 { Vec2::new(q.x.abs(), q.y) } else { q };
                    let near = lines.0.iter().map(|(a, b)| (crate::region::off(Vec2::from(*a), Vec2::from(*b), q) * half, (Vec2::from(*b) - Vec2::from(*a)).normalize_or_zero())).min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((d, way)) = near.filter(|n| n.0 < 0.012) {
                        let cord = ramp(0.0052, 0.0038, d);
                        let twist = ((q.dot(way) * half + d * 0.8) / 0.0075).rem_euclid(1.0);
                        let twist = (twist * std::f32::consts::PI).sin();
                        a = a.lerp(second.lerp(dye, 0.35) * (0.55 + 0.6 * twist), cord) * (1.0 - 0.25 * ramp(0.011, 0.004, d) * (1.0 - cord));
                        z += cord * (0.8 + 0.4 * twist);
                    }
                    c = c.lerp(a, on);
                }
                // Drawn in where it's stitched, and in its own shade.
                let near = ramp(0.0, 0.42, deep) * (1.0 - on);
                c *= 1.0 - 0.28 * near;
                z -= 0.35 * near;
            }

            for (at, turn, size, cloth) in &patches {
                let q = turn.rotate(p - *at);
                let ragged = 0.003 * (lumps(p * 120.0, seed + 13) - 0.5);
                let d = (q.abs() - *size).max_element() + ragged;
                if d < 0.0 {
                    let check = if cloth.x > 0.4 { 0.88 + 0.16 * ((q.x / 0.014).floor() as i32 & 1) as f32 + 0.12 * ((q.y / 0.014).floor() as i32 & 1) as f32 } else { 1.0 };
                    c = *cloth * thread * check;
                    z = 0.8 + 0.12 * over + 0.16 * (warp + weft);
                    // Hand sewn, by somebody in a hurry.
                    let side = if q.x.abs() - size.x > q.y.abs() - size.y { (q.y, q.x.abs() - size.x) } else { (q.x, q.y.abs() - size.y) };
                    let s = stitch(side.0 + 0.004 * lumps(q * 90.0, seed), side.1 + 0.008, 0.017);
                    c = c.lerp(Vec3::new(0.80, 0.76, 0.66), s);
                    z += 0.5 * s;
                } else if d < 0.006 {
                    c *= 0.72 + d * 46.0;
                }
            }

            // Hemmed top and bottom.
            let hem = p.y.min(SIZE.y - p.y);
            if p.x > head {
                z += 0.7 * ramp(0.021, 0.019, hem);
                let s = stitch(p.x, hem - 0.0165, 0.0095);
                c *= 1.0 - 0.2 * ramp(0.003, 0.0, (hem - 0.021).abs());
                c = c.lerp(c * 0.5 + Vec3::splat(0.30), s * 0.8);
                z += 0.3 * s;
            }

            // Sun and weather: bleached toward the fly, grey with soot where it's creased, a tide mark.
            let far = p.x / SIZE.x;
            let grey = Vec3::splat(c.dot(Vec3::new(0.3, 0.59, 0.11)));
            let bleach = 0.10 + 0.22 * ramp(0.35, 1.0, far) + 0.24 * (clouds(p * 2.4, seed + 40) - 0.45);
            c = c.lerp(grey * 0.72 + Vec3::new(0.135, 0.125, 0.105), bleach.clamp(0.0, 0.55));
            let soot = ramp(0.50, 0.82, clouds(p * Vec2::new(3.1, 2.2), seed + 50)) * 0.34 + ramp(0.78, 1.0, p.y / SIZE.y + 0.16 * clouds(p * 4.0, seed + 51)) * 0.22;
            c = c.lerp(c * Vec3::new(0.52, 0.47, 0.40), soot);
            let tide = clouds(p * 1.7 + 11.0, seed + 60);
            c = c.lerp(c * Vec3::new(0.66, 0.56, 0.42), 0.34 * ramp(0.014, 0.0, (tide - 0.68).abs()) + 0.20 * ramp(0.68, 0.72, tide));
            // Folded away for years: the creases never came out.
            let crease = |v: f32, n: f32| ramp(0.007, 0.0, ((v * n).fract() - 0.5).abs() / n);
            let folds = crease(p.x / SIZE.x, 4.0).max(crease(p.y / SIZE.y, 3.0) * 0.8) * (0.5 + lumps(p * 9.0, seed + 70));
            c += (Vec3::splat(0.34) - c) * 0.13 * folds.min(1.0);
            z -= 0.45 * folds;
            z += 2.2 * clouds(p * 6.0, seed + 80);

            // What's gone: the fly's come apart into threads, there's a tear, and it's been shot at.
            let mut a = 1.0f32;
            let left = SIZE.x - p.x;
            let ragged = 0.018 + 0.075 * clouds(Vec2::new(p.y * 6.0, 1.0), seed + 90).powi(2);
            if left < ragged {
                // Threads hang on past the cloth, thinning out.
                let row = (p.y + 0.004 * lumps(Vec2::new(p.x * 60.0, p.y * 30.0), seed + 91)) / 0.0055;
                let keeps = dice(row.floor() as i32, 7, seed + 92);
                a = if keeps * ragged < left - 0.002 && row.rem_euclid(1.0) < 0.62 { 1.0 } else { 0.0 };
                c = c.lerp(c * 0.7 + Vec3::splat(0.12), 0.6);
            } else if left < ragged + 0.03 {
                c = c.lerp(c * 0.75 + Vec3::splat(0.08), ramp(0.03, 0.0, left - ragged));
            }
            if left < tear.1 {
                let gone = (tear.1 - left) * 0.11;
                let mid = tear.0 + 0.02 * (lumps(Vec2::new(p.x * 14.0, 0.0), seed + 93) - 0.5) + 0.004 * (lumps(Vec2::new(p.x * 90.0, 0.0), seed + 94) - 0.5);
                let d = (p.y - mid).abs() - gone * (0.7 + 0.6 * dice((p.x / 0.005) as i32, 8, seed));
                a = a.min(if d < 0.0 { 0.0 } else { 1.0 });
                c *= 1.0 - 0.3 * ramp(0.008, 0.0, d);
            }
            for (at, r) in &holes {
                let q = p - *at;
                let d = q.length() - r * (0.75 + 0.6 * lumps(Vec2::new(q.to_angle() * 2.2 + 9.0, r * 900.0), seed + 95));
                if d < 0.0 {
                    a = 0.0;
                }
                c *= 1.0 - 0.75 * ramp(0.007, 0.0, d);
            }
            out.push([c.x.clamp(0.0, 1.0), c.y.clamp(0.0, 1.0), c.z.clamp(0.0, 1.0), a]);
            high.push(z);
        }
    }
    (out, high)
}

/// A small one, for the lists: just the picture.
pub fn picture(k: u8, dye: Vec3, w: usize) -> Vec<u8> {
    weave(k, dye, w).0.iter().flatten().map(|v| (v * 255.0) as u8).collect()
}

/// One to fly: the picture and which way its surface faces, each with every smaller size after it.
pub fn flown(k: u8, dye: Vec3, w: usize) -> [Vec<u8>; 2] {
    let (c, z) = weave(k, dye, w);
    let h = w * 2 / 3;
    let mm = SIZE.x / w as f32 * 1000.0;
    let at = |x: usize, y: usize| z[y.min(h - 1) * w + x.min(w - 1)];
    let mut n = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let g = Vec2::new(at(x + 1, y) - at(x.saturating_sub(1), y), at(x, y + 1) - at(x, y.saturating_sub(1))) / (2.0 * mm);
            let v = Vec3::new(-g.x, g.y, 1.0).normalize();
            n.push([v.x, v.y, v.z, 1.0]);
        }
    }
    [sizes(c, w, true), sizes(n, w, false)]
}

/// How many sizes `sizes` makes of a picture `w` across.
pub fn levels(w: usize) -> u32 {
    (w * 2 / 3).ilog2() + 1
}

fn sizes(mut a: Vec<[f32; 4]>, mut w: usize, colour: bool) -> Vec<u8> {
    let mut h = w * 2 / 3;
    let mut out = Vec::with_capacity(w * h * 16 / 3);
    for level in 0..levels(w) {
        if level > 0 {
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            let mut b = Vec::with_capacity(nw * nh);
            for y in 0..nh {
                for x in 0..nw {
                    let mut s = [0.0; 4];
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let v = a[(y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)];
                        (0..4).for_each(|i| s[i] += v[i] * 0.25);
                    }
                    b.push(s);
                }
            }
            (a, w, h) = (b, nw, nh);
        }
        for v in &a {
            out.extend(if colour { v.map(|v| (v * 255.0) as u8) } else { v.map(|v| ((v * 0.5 + 0.5) * 255.0) as u8) });
        }
    }
    out
}
