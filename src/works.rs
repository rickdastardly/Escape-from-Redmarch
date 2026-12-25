//! What the big cities have that towns don't, second part: foundries, everything tall enough to
//! steer by, city walls, a harbour, a railway, and what's left of a street that burned. (The
//! buildings you can climb, and the tools all of it is made with, are in landmarks.rs.)

use crate::{
    ground::Ground,
    items::LootTable,
    landmarks::{Finish, Palette, bar, bx, dial, lathe, plain, tilted, turned, wall, wall_z},
    locks::Lock,
    mason::Builder,
    region::Tall,
    street::{DEPTH, ROAD_HALF, WALK, crate_stack, kerb_mesh, stock},
    town::{Extra, Spot, spire_mesh},
};
use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};
use rand::{Rng, rngs::StdRng};
use std::f32::consts::{PI, TAU};

/// The four corners of anything square, going round.
const CORNERS: [(f32, f32); 4] = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];

/// A lattice mast: four legs from `foot` apart to `top` apart, crossed all the way up.
fn lattice(b: &mut Builder, o: &Spot, base: Vec3, (h, foot, top): (f32, f32, f32), step: f32, thick: f32, mat: &Finish) {
    let n = (h / step).round().max(1.0) as usize;
    let at = |i: usize, c: (f32, f32)| {
        let t = i as f32 / n as f32;
        let r = (foot + (top - foot) * t) * 0.5;
        base + Vec3::new(c.0 * r, h * t, c.1 * r)
    };
    for k in 0..4 {
        let (a, c) = (CORNERS[k], CORNERS[(k + 1) % 4]);
        bar(b, o, at(0, a), at(n, a), thick * 1.6, mat);
        for i in 0..n {
            let (p, q) = if i % 2 == 0 { (a, c) } else { (c, a) };
            bar(b, o, at(i, p), at(i + 1, q), thick, mat);
            bar(b, o, at(i + 1, a), at(i + 1, c), thick, mat);
        }
    }
}

/// A foundry shed: brick to the sill, glass over it, and a roof like a saw.
pub fn works(b: &mut Builder, extras: &mut Vec<Extra>, o: &Spot, (w, d, h): (f32, f32, f32), pal: &Palette, rng: &mut StdRng, loot: &mut StdRng) {
    let k = b.kit;
    let (brick, sheet, steel) = (pal.brick.clone(), k.sheets[pal.nth % k.sheets.len()].clone(), plain(&k.frame));
    let rust = k.sheets[2 % k.sheets.len()].clone();
    let conc: Finish = (k.concrete.clone(), 3.0);
    let (t, y, hw) = (0.36f32, 0.06f32, w * 0.5);
    bx(b, o, [0.0, -0.12, d * 0.5], [w, 0.36, d], &conc, true);
    b.floor(Ground::Concrete);
    let door = 5.0f32;
    let dh = 4.6f32.min(h - 1.0);
    let bays = (w / 5.0).round() as usize | 1;
    let bw = w / bays as f32;
    let lit: Vec<_> = (0..bays).filter(|i| *i != bays / 2).map(|i| ((i as f32 + 0.5) * bw - hw, 2.8, 2.0, h - 1.0)).collect();
    let front = [lit.clone(), vec![(0.0, door, 0.0, dh)]].concat();
    let back = [lit.clone(), vec![(0.0, 1.2, 0.0, 2.2)]].concat();
    wall(b, o, [0.0, y, t * 0.5], (w, h, t), &front, &brick, true);
    wall(b, o, [0.0, y, d - t * 0.5], (w, h, t), &back, &brick, true);
    let deep = (d / 6.0).round() as usize;
    let dz = d / deep as f32;
    let side: Vec<_> = (0..deep).map(|i| ((i as f32 + 0.5) * dz - d * 0.5, 3.0, 2.0, h - 1.0)).collect();
    for s in [-1.0f32, 1.0] {
        wall_z(b, o, [s * (hw - t * 0.5), y, d * 0.5], (d - t * 2.0, h, t), &side, &brick, true);
        for i in 0..=deep {
            bx(b, o, [s * (hw + 0.1), y + h * 0.5, (i as f32 * dz).clamp(0.35, d - 0.35)], [0.4, h, 0.7], &brick, false);
        }
    }
    // Small panes in iron, some of them out.
    for (z, holes, across) in [(t * 0.5, &lit, true), (d - t * 0.5, &lit, true), (-hw + t * 0.5, &side, false), (hw - t * 0.5, &side, false)] {
        for q in if b.shell { &[][..] } else { &holes[..] } {
            let (cy, wh) = (y + (q.2 + q.3) * 0.5, q.3 - q.2);
            let at = |u: f32, v: f32| if across { [q.0 + u, cy + v, z] } else { [z, cy + v, d * 0.5 + q.0 + u] };
            let size = |u: f32, v: f32, t: f32| if across { [u, v, t] } else { [t, v, u] };
            for i in 0..=4 {
                bx(b, o, at((i as f32 / 4.0 - 0.5) * q.1, 0.0), size(0.05, wh, 0.06), &steel, false);
            }
            let rows = (wh / 0.7).round() as i32;
            let ph = wh / rows as f32;
            for j in 0..=rows {
                let v = j as f32 * ph - wh * 0.5;
                bx(b, o, at(0.0, v), size(q.1, 0.05, 0.06), &steel, false);
                for i in 0..if j < rows { 4 } else { 0 } {
                    if rng.random_bool(0.72) {
                        let c = at(((i as f32 + 0.5) / 4.0 - 0.5) * q.1, v + ph * 0.5);
                        b.pane(o.at(c[0], c[1], c[2]), size(q.1 / 4.0, ph, 0.012).into(), o.yaw, false);
                    }
                }
            }
            // (You can't climb through what's left of the iron.)
            let c = at(0.0, 0.0);
            b.solid(o.at(c[0], c[1], c[2]), Vec3::from(size(q.1, wh, 0.06)) * 0.5, o.yaw);
        }
    }
    // The saw: each tooth a slope of sheet, and an upright of glass.
    let tooth = 2.6f32;
    let pitch = (tooth / dz).atan();
    for i in 0..deep {
        let z = i as f32 * dz;
        tilted(b, o, [0.0, y + h + tooth * 0.5 + 0.05, z + dz * 0.5], Quat::from_rotation_x(-pitch) * Quat::from_rotation_y(PI * 0.5), [dz / pitch.cos() + 0.2, 0.08, w + 0.3], &sheet);
        let zr = z + dz - 0.05;
        bx(b, o, [0.0, y + h + 0.2, zr], [w, 0.4, 0.12], &sheet, false);
        bx(b, o, [0.0, y + h + tooth - 0.1, zr], [w, 0.3, 0.12], &sheet, false);
        if b.shell {
            bx(b, o, [0.0, y + h + tooth * 0.5, zr], [w - 0.2, tooth - 0.5, 0.12], &plain(&k.dark_room), false);
        } else {
            let n = (w / 1.2) as i32;
            for q in 0..=n {
                bx(b, o, [(q as f32 / n as f32 - 0.5) * (w - 0.1), y + h + tooth * 0.5, zr], [0.06, tooth - 0.6, 0.07], &steel, false);
            }
            b.pane(o.at(0.0, y + h + tooth * 0.5, zr), Vec3::new(w, tooth - 0.6, 0.012), o.yaw, false);
        }
        // The ends of it.
        for s in [-1.0f32, 1.0] {
            for j in 0..6 {
                let f = (j as f32 + 0.5) / 6.0;
                bx(b, o, [s * (hw - 0.1), y + h + tooth * f * 0.5, z + dz * f], [0.12, tooth * f, dz / 6.0 + 0.01], &sheet, false);
            }
        }
    }
    // Two doors as tall as a lorry, slid back.
    for x in [-door * 0.76, door * 0.76] {
        bx(b, o, [x, y + dh * 0.5, -0.12], [door * 0.5, dh, 0.12], &plain(&k.steel[pal.nth % k.steel.len()]), true);
    }
    bx(b, o, [0.0, y + dh + 0.1, -0.12], [door * 2.1, 0.16, 0.14], &steel, false);
    if b.shell {
        bx(b, o, [0.0, y + h * 0.48, d * 0.5], [w - 1.2, h * 0.9, d - 1.2], &plain(&k.dark_room), false);
        return;
    }
    b.inside = true;
    // One light for each half of a long one, so it isn't stretched too far.
    let lots = (d / 26.0).ceil() as usize;
    for i in 0..lots {
        let l = d / lots as f32;
        b.room(Transform::from_translation(o.at(0.0, y + (h + tooth) * 0.5, l * (i as f32 + 0.5))).with_rotation(o.rot).with_scale(Vec3::new(w, h + tooth + 0.5, l)));
    }
    for i in 0..=deep {
        let z = (i as f32 * dz).clamp(0.6, d - 0.6);
        // A girder, and the posts it stands on.
        let (up, down) = (y + h - 0.12, y + h - 0.82);
        for yy in [up, down] {
            bx(b, o, [0.0, yy, z], [w - 0.6, 0.14, 0.2], &steel, false);
        }
        let n = (w / 1.4) as i32;
        for q in 0..n {
            let at = |q: i32| (q as f32 / n as f32 - 0.5) * (w - 0.8);
            let (p, r) = if q % 2 == 0 { (up, down) } else { (down, up) };
            bar(b, o, Vec3::new(at(q), p, z), Vec3::new(at(q + 1), r, z), 0.07, &steel);
        }
        for s in if w > 22.0 { &[-1.0f32, 1.0][..] } else { &[][..] } {
            bx(b, o, [s * w * 0.22, y + h * 0.5, z], [0.32, h, 0.32], &steel, true);
        }
    }
    // The travelling crane.
    let (cz, cy) = (rng.random_range(d * 0.3..d * 0.7), y + h - 1.5);
    let yellow = plain(&k.frames[1 % k.frames.len()]);
    for s in [-1.0f32, 1.0] {
        bx(b, o, [s * (hw - 0.7), cy - 0.45, d * 0.5], [0.3, 0.4, d - 1.0], &steel, false);
        bx(b, o, [0.0, cy, cz + s * 0.6], [w - 1.2, 0.5, 0.3], &yellow, false);
    }
    let hook = rng.random_range(-hw * 0.5..hw * 0.5);
    bx(b, o, [hook, cy + 0.4, cz], [1.4, 0.6, 1.6], &yellow, false);
    bar(b, o, Vec3::new(hook, cy, cz), Vec3::new(hook, y + 3.2, cz), 0.05, &steel);
    turned(b, o, [hook, y + 2.7, cz], &[(0.05, 0.0), (0.22, 0.15), (0.22, 0.4), (0.05, 0.55)], 10, &steel, None);
    // Furnaces, presses, racks and stores down both sides.
    let green = plain(&k.steel[0]);
    let mut z = 6.0;
    while z < d - 5.0 {
        for s in [-1.0f32, 1.0] {
            let x = s * (hw - 3.4);
            let into = o.yaw - s * PI * 0.5;
            match rng.random_range(0..6) {
                0 if h > 8.0 => {
                    turned(b, o, [x, y, z], &[(2.1, 0.0), (2.1, 0.5), (1.8, 0.6), (1.7, 3.0), (1.2, 3.8), (0.6, 4.2), (0.55, h - 0.4)], 20, &rust, Some((2.0, 5.0)));
                    bx(b, o, [x - s * 1.78, y + 1.1, z], [0.12, 0.9, 1.1], &plain(&k.dark_room), false);
                }
                0 | 1 => {
                    // A press: a bed, two uprights, a head and a wheel.
                    bx(b, o, [x, y + 0.45, z], [1.7, 0.9, 2.2], &green, true);
                    for q in [-0.75f32, 0.75] {
                        bx(b, o, [x, y + 1.7, z + q], [0.6, 1.7, 0.3], &green, true);
                    }
                    bx(b, o, [x, y + 2.8, z], [1.0, 0.7, 1.9], &green, false);
                    let wheel = lathe(&[(0.45, -0.08), (0.6, -0.08), (0.62, 0.0), (0.6, 0.08), (0.45, 0.08), (0.45, -0.08)], 20, 1.0);
                    b.piece(&wheel, Transform::from_translation(o.at(x, y + 2.6, z + 1.2)).with_rotation(o.rot * Quat::from_rotation_x(PI * 0.5)), steel.0.clone(), true);
                    bx(b, o, [x, y + 2.6, z + 1.2], [1.1, 0.07, 0.07], &steel, false);
                    bx(b, o, [x, y + 2.6, z + 1.2], [0.07, 1.1, 0.07], &steel, false);
                }
                2 => {
                    // Bar stock, racked.
                    for l in [0.5f32, 1.1, 1.7] {
                        bx(b, o, [x, y + l, z], [1.0, 0.06, 3.0], &steel, false);
                        for q in 0..5 {
                            bx(b, o, [x - 0.4 + q as f32 * 0.2, y + l + 0.09, z], [0.11, 0.11, 2.8], &rust, false);
                        }
                    }
                    for (e, q) in CORNERS {
                        bx(b, o, [x + e * 0.5, y + 1.0, z + q * 1.2], [0.08, 2.0, 0.08], &steel, false);
                    }
                    b.solid(o.at(x, y + 1.0, z), Vec3::new(0.55, 1.0, 1.5), o.yaw);
                }
                3 => {
                    let at = o.at(s * (hw - 0.85), y, z);
                    b.place("shelves", at, into, Some(("Stores", 4, 3, LootTable::Industrial, 0.75)), loot);
                    stock(b, at, into, &["toolbox", "jerrycan", "crate", "box"], 0.6, rng);
                    b.place("tool_chest", o.at(s * (hw - 0.85), y, z + 1.7), into, Some(("Tool chest", 4, 3, LootTable::Tools, 0.7)), loot);
                }
                4 => {
                    for q in 0..3 {
                        b.place("barrel", o.at(x + (q % 2) as f32 * 0.7, y, z + q as f32 * 0.62), rng.random_range(0.0..TAU), None, loot);
                    }
                    b.place("jerrycan", o.at(x - 0.8, y, z), rng.random_range(0.0..TAU), Some(("Jerrycan", 2, 2, LootTable::Fuel, 0.35)), loot);
                }
                _ => {
                    crate_stack(b, o.at(x, y, z), o.yaw + 0.3, rng);
                    let i = b.place("weapon_crate", o.at(x - s * 1.4, y, z + 0.8), o.yaw + rng.random_range(-0.4..0.4), Some(("Weapon crate", 6, 4, LootTable::Military, 0.9)), loot);
                    if rng.random_bool(0.6) {
                        b.lock(i, Lock::Crate);
                    }
                }
            }
        }
        z += rng.random_range(5.0..7.5);
    }
    extras.push(Extra::Car { id: ["pickup", "van", "pirozhok"][rng.random_range(0..3)], at: o.at(rng.random_range(-0.8..0.8), y, d * 0.3), yaw: o.yaw + if rng.random_bool(0.5) { PI } else { 0.0 }, nth: 100 });
    b.inside = false;
}

/// Rungs up the front of something.
fn ladder(b: &mut Builder, o: &Spot, from: f32, to: f32, z: impl Fn(f32) -> f32) {
    if b.shell {
        return;
    }
    let steel = plain(&b.kit.frame);
    for s in [-0.24f32, 0.24] {
        bar(b, o, Vec3::new(s, from, z(from)), Vec3::new(s, to, z(to)), 0.045, &steel);
    }
    let mut y = from + 0.2;
    while y < to {
        bx(b, o, [0.0, y, z(y)], [0.48, 0.03, 0.03], &steel, false);
        y += 0.32;
    }
}

/// What you steer by.
pub fn tall(b: &mut Builder, o: &Spot, what: Tall, pal: &Palette, rng: &mut StdRng) {
    let k = b.kit;
    let (conc, steel, dark): (Finish, Finish, Finish) = ((k.concrete.clone(), 3.0), plain(&k.frame), plain(&k.dark_room));
    let foot = what.foot();
    // A point `r` out from the middle.
    let round = |a: f32, r: f32, y: f32| Vec3::new(a.sin() * r, y, a.cos() * r);
    match what {
        Tall::Chimney { h } => {
            let top = foot * 0.62;
            let brick = pal.brick.clone();
            bx(b, o, [0.0, 0.7, 0.0], [foot * 2.0 + 0.8, 2.0, foot * 2.0 + 0.8], &brick, true);
            turned(b, o, [0.0, 1.6, 0.0], &[(foot, 0.0), (foot * 0.9, h * 0.3), (top, h - 3.6), (top + 0.18, h - 3.3), (top + 0.18, h - 2.9), (top, h - 2.7), (top, h - 1.2), (top + 0.3, h - 0.8), (top + 0.3, h - 0.2), (top - 0.35, h - 0.2), (top - 0.4, h - 2.0)], 24, &brick, Some((foot, h)));
            let r = |y: f32| foot + (top - foot) * ((y - 1.6) / h).max(0.0) + 0.06;
            for i in 1..(h / 7.0) as i32 {
                let y = 1.6 + i as f32 * 7.0;
                turned(b, o, [0.0, y, 0.0], &[(r(y), -0.07), (r(y) + 0.03, 0.0), (r(y), 0.07)], 24, &steel, None);
            }
            ladder(b, o, 1.7, h, |y| -r(y) - 0.18);
        }
        Tall::Cooling { h } => {
            // Drawn in at the waist, open at the top, standing on slanted legs.
            let (r, waist) = (foot - 1.0, foot * 0.62);
            let out: Vec<(f32, f32)> = (0..=16)
                .map(|i| i as f32 / 16.0)
                .map(|q| {
                    let a = (q - 0.78) / 0.78;
                    ((waist * waist + (r * r - waist * waist) * a * a).sqrt(), 5.0 + q * (h - 5.0))
                })
                .collect();
            let cast = k.renders[5 % k.renders.len()].clone();
            let inner = std::iter::once(out[16]).chain(out.iter().rev().map(|p| (p.0 - 0.4, p.1)));
            let whole: Vec<_> = out.iter().copied().chain(inner).collect();
            turned(b, o, [0.0, 0.0, 0.0], &whole, 40, &cast, None);
            for i in 0..36 {
                let a = i as f32 / 36.0 * TAU;
                let lean = if i % 2 == 0 { 0.09 } else { -0.09 };
                bar(b, o, round(a, r + 0.6, -0.4), round(a + lean, r - 0.2, 5.3), 0.55, &cast);
                let p = round(a, r + 0.4, 0.0);
                b.pillar(o.at(p.x, p.y, p.z), 0.35, 3.0);
            }
            turned(b, o, [0.0, -0.3, 0.0], &[(r + 1.2, 0.0), (r + 1.2, 0.5), (r + 0.9, 0.5), (r + 0.9, 0.35), (0.0, 0.36)], 40, &conc, None);
        }
        Tall::GasHolder { r } => {
            // An iron drum inside a ring of columns, part sunk.
            let green = plain(&k.steel[0]);
            let rust = k.sheets[2 % k.sheets.len()].clone();
            let up = rng.random_range(6.0..13.0);
            turned(b, o, [0.0, -0.3, 0.0], &[(r + 0.3, 0.0), (r + 0.3, 1.2), (r - 0.6, 1.2)], 36, &pal.brick, Some((r + 0.2, up)));
            turned(b, o, [0.0, 0.0, 0.0], &[(r - 1.0, 0.8), (r - 1.0, up), (r * 0.5, up + 1.4), (0.0, up + 1.9)], 36, &rust, None);
            const N: usize = 14;
            let at = |i: usize, y: f32| round(i as f32 / N as f32 * TAU, r - 0.2, y);
            for i in 0..N {
                bar(b, o, at(i, 0.0), at(i, 17.0), 0.38, &green);
                for y in [6.0f32, 11.5, 17.0] {
                    bar(b, o, at(i, y), at(i + 1, y), 0.3, &green);
                }
                for (y0, y1) in [(6.0f32, 11.5f32), (11.5, 17.0)] {
                    bar(b, o, at(i, y0), at(i + 1, y1), 0.13, &green);
                    bar(b, o, at(i + 1, y0), at(i, y1), 0.13, &green);
                }
            }
        }
        Tall::WaterTower => {
            let cast = k.renders[1 % k.renders.len()].clone();
            for i in 0..8 {
                let (a, c) = ((i as f32 + 0.5) / 8.0 * TAU, (i as f32 + 1.5) / 8.0 * TAU);
                bar(b, o, round(a, 3.1, -0.4), round(a, 2.7, 17.0), 0.5, &cast);
                let p = round(a, 3.05, 0.0);
                b.pillar(o.at(p.x, p.y, p.z), 0.35, 16.0);
                for y in [5.6f32, 11.2] {
                    bar(b, o, round(a, 2.95, y), round(c, 2.95, y), 0.32, &cast);
                }
            }
            turned(b, o, [0.0, 16.6, 0.0], &[(1.0, 0.0), (3.2, 0.5), (4.9, 2.4), (5.0, 7.0), (5.2, 7.1), (5.2, 7.5), (4.4, 7.7), (0.0, 9.0)], 28, &cast, None);
            turned(b, o, [0.0, 0.0, 0.0], &[(0.6, 0.0), (0.6, 16.8)], 12, &plain(&k.pipe), Some((0.6, 16.0)));
        }
        Tall::Mast { h } => {
            bx(b, o, [0.0, 0.1, 0.0], [3.2, 0.6, 3.2], &conc, true);
            lattice(b, o, Vec3::new(0.0, 0.35, 0.0), (h, 2.4, 0.9), 3.0, 0.09, &steel);
            for (x, z) in CORNERS {
                b.pillar(o.at(x * 1.2, 0.0, z * 1.2), 0.16, 6.0);
            }
            for i in 0..3 {
                let (y, a) = (h * (0.62 + 0.13 * i as f32), i as f32 * 2.2);
                let dish = lathe(&[(0.0, 0.0), (0.5, 0.06), (0.95, 0.3), (0.95, 0.34), (0.5, 0.1), (0.0, 0.05)], 20, 1.0);
                let p = round(a, 0.9, y);
                b.piece(&dish, Transform::from_translation(o.at(p.x, p.y, p.z)).with_rotation(o.rot * Quat::from_rotation_y(a) * Quat::from_rotation_x(PI * 0.5)), k.trim.clone(), true);
            }
            bx(b, o, [0.0, h + 2.0, 0.0], [0.12, 4.0, 0.12], &steel, false);
        }
        Tall::Lighthouse => {
            let (white, red) = (k.renders[11 % k.renders.len()].clone(), plain(&k.steel[1]));
            let r = |y: f32| 3.0 - y * 0.062;
            for i in 0..5 {
                let (a, c) = (i as f32 * 4.6, (i + 1) as f32 * 4.6);
                turned(b, o, [0.0, -0.3, 0.0], &[(r(a), a), (r(c), c)], 28, if i % 2 == 0 { &white } else { &red }, None);
            }
            b.pillar(o.at(0.0, -0.3, 0.0), 3.0, 27.0);
            turned(b, o, [0.0, 22.7, 0.0], &[(1.6, 0.0), (2.4, 0.5), (2.4, 0.75), (1.0, 0.75)], 28, &conc, None);
            for i in 0..16 {
                let (a, q) = (i as f32 / 16.0 * TAU, (i + 1) as f32 / 16.0 * TAU);
                bar(b, o, round(a, 2.3, 23.4), round(a, 2.3, 24.4), 0.05, &steel);
                bar(b, o, round(a, 2.3, 24.4), round(q, 2.3, 24.4), 0.05, &steel);
            }
            // The lantern.
            for i in 0..10 {
                let a = i as f32 / 10.0 * TAU;
                bar(b, o, round(a, 1.3, 23.4), round(a, 1.3, 26.0), 0.12, &steel);
                let p = round(a + TAU / 20.0, 1.24, 24.7);
                b.pane(o.at(p.x, p.y, p.z), Vec3::new(0.78, 2.5, 0.012), o.yaw + a + TAU / 20.0, false);
            }
            turned(b, o, [0.0, 23.4, 0.0], &[(0.4, 0.0), (0.5, 0.6), (0.62, 1.2), (0.5, 1.8), (0.2, 2.1)], 14, &plain(&k.trim), None);
            turned(b, o, [0.0, 26.0, 0.0], &[(1.6, 0.0), (1.55, 0.2), (0.8, 1.1), (0.2, 1.4), (0.18, 1.7), (0.05, 1.8), (0.04, 3.0)], 24, &red, None);
            for (i, y) in [3.0f32, 9.0, 15.0].into_iter().enumerate() {
                let a = i as f32 * 2.1;
                let p = round(a, r(y), y);
                b.slab(o.at(p.x, p.y, p.z), Vec3::new(0.7, 1.2, 0.14), o.yaw + a, dark.0.clone(), 1.0, false);
            }
            bx(b, o, [0.0, 1.0, -2.98], [1.1, 2.2, 0.2], &plain(&k.steel[0]), false);
        }
        Tall::Turbine => {
            // A windmill: a tower tapering to a cap, and four sails.
            let (tar, white) = (plain(&k.steel[3]), plain(&k.trim));
            turned(b, o, [0.0, -0.3, 0.0], &[(1.8, 0.0), (1.75, 0.6), (1.15, 9.5)], 8, &(k.boards.clone(), 2.0), Some((1.75, 9.5)));
            turned(b, o, [0.0, 9.2, 0.0], &[(1.45, 0.0), (1.45, 0.3), (1.2, 1.1), (0.6, 1.8), (0.0, 2.0)], 16, &tar, None);
            bar(b, o, Vec3::new(0.0, 9.9, 0.0), Vec3::new(0.0, 10.1, -2.0), 0.24, &tar);
            let c = Vec3::new(0.0, 10.1, -1.95);
            for i in 0..4 {
                let a = i as f32 * PI * 0.5 + 0.35;
                let d = Vec3::new(a.sin(), a.cos(), 0.0);
                let q = d.cross(Vec3::Z);
                bar(b, o, c, c + d * 6.4, 0.16, &white);
                for j in 0..11 {
                    let p = c + d * (1.4 + j as f32 * 0.5);
                    bar(b, o, p, p + q * 1.25, 0.045, &white);
                }
                bar(b, o, c + d * 1.4 + q * 1.25, c + d * 6.4 + q * 1.25, 0.05, &white);
            }
            bx(b, o, [0.0, 0.95, -1.72], [0.95, 2.0, 0.12], &plain(&k.steel[0]), false);
        }
        Tall::ClockTower => {
            let ash = k.stone[1 % k.stone.len()].clone();
            let h = 21.0;
            bx(b, o, [0.0, 0.5, 0.0], [6.0, 1.6, 6.0], &ash, true);
            bx(b, o, [0.0, h * 0.5 + 0.5, 0.0], [4.6, h, 4.6], &pal.brick, true);
            for y in [5.0f32, 13.2, h - 0.1] {
                bx(b, o, [0.0, y, 0.0], [5.2, 0.35, 5.2], &ash, false);
            }
            for (x, z) in CORNERS {
                bx(b, o, [x * 2.2, h * 0.5 + 0.5, z * 2.2], [0.8, h, 0.8], &ash, false);
                b.piece(&spire_mesh(0.42, 2.0, 1.0), Transform::from_translation(o.at(x * 2.2, h + 0.9, z * 2.2)).with_rotation(o.rot), ash.0.clone(), true);
            }
            for i in 0..4 {
                let a = i as f32 * PI * 0.5;
                let p = Quat::from_rotation_y(a) * Vec3::new(0.0, 0.0, -2.3);
                dial(b, o, [p.x, 16.6, p.z], a, 1.55, 10.17);
                b.slab(o.at(p.x, 9.0, p.z), Vec3::new(0.8, 2.6, 0.12), o.yaw + a, dark.0.clone(), 1.0, false);
            }
            bx(b, o, [0.0, 2.4, -2.32], [1.4, 2.6, 0.12], &(k.boards.clone(), 2.0), false);
            let roof = k.roofs[0].clone();
            b.piece(&spire_mesh(2.5, 6.5, roof.1), Transform::from_translation(o.at(0.0, h + 0.6, 0.0)).with_rotation(o.rot), roof.0, true);
            bx(b, o, [0.0, h + 7.7, 0.0], [0.12, 2.4, 0.12], &steel, false);
        }
        Tall::RoundTower => {
            let stone = k.stone[2 % k.stone.len()].clone();
            let h = 9.0;
            turned(b, o, [0.0, -0.8, 0.0], &[(4.2, 0.0), (3.75, 2.2), (3.6, h), (4.05, h + 0.8), (4.05, h + 2.2), (3.4, h + 2.2), (3.4, h + 1.2), (0.0, h + 1.2)], 28, &stone, Some((3.8, h + 1.4)));
            for i in 0..10 {
                let a = i as f32 / 10.0 * TAU;
                let p = round(a, 3.72, h + 1.8);
                b.slab(o.at(p.x, p.y, p.z), Vec3::new(1.2, 0.9, 0.62), o.yaw + a, stone.0.clone(), stone.1, false);
            }
            for i in 0..5 {
                let a = i as f32 / 5.0 * TAU + 0.4;
                let p = round(a, 3.62, 5.2);
                b.slab(o.at(p.x, p.y, p.z), Vec3::new(0.2, 1.5, 0.14), o.yaw + a, dark.0.clone(), 1.0, false);
            }
        }
    }
}

/// A city wall you can't see over, with its walk along the top.
pub fn rampart(b: &mut Builder, o: &Spot, len: f32, h: f32, nth: usize) {
    let stone = b.kit.stone[[2, 0][nth % 2] % b.kit.stone.len()].clone();
    bx(b, o, [0.0, h * 0.5 - 0.6, 0.0], [len, h + 1.2, 2.0], &stone, true);
    bx(b, o, [0.0, 0.1, 0.0], [len, 1.8, 2.7], &stone, true);
    // (The outside is the front.)
    bx(b, o, [0.0, h + 0.45, -0.8], [len, 0.9, 0.4], &stone, true);
    bx(b, o, [0.0, h - 0.12, 0.0], [len, 0.22, 2.3], &stone, false);
    let n = (len / 1.9).floor().max(1.0) as i32;
    for i in 0..n {
        bx(b, o, [((i as f32 + 0.5) / n as f32 - 0.5) * len, h + 1.3, -0.8], [1.05, 0.85, 0.4], &stone, false);
    }
}

/// Two round towers and an arch between them, wide enough for a lorry.
pub fn gatehouse(b: &mut Builder, o: &Spot) {
    let k = b.kit;
    let stone = k.stone[2 % k.stone.len()].clone();
    let h = 9.5;
    for s in [-1.0f32, 1.0] {
        turned(b, o, [s * 6.6, -0.8, 0.0], &[(2.9, 0.0), (2.6, 2.0), (2.5, h + 1.0), (2.85, h + 1.7), (2.85, h + 3.0), (2.3, h + 3.0)], 24, &stone, Some((2.6, h + 3.0)));
        turned(b, o, [s * 6.6, h + 2.1, 0.0], &[(3.0, 0.0), (0.0, 4.6)], 24, &k.roofs[0].clone(), None);
        for y in [3.6f32, 7.0] {
            bx(b, o, [s * 6.6, y, -2.54], [0.2, 1.4, 0.14], &plain(&k.dark_room), false);
        }
    }
    // Over the road.
    bx(b, o, [0.0, 7.7, 0.0], [9.0, 3.6, 3.4], &stone, true);
    bx(b, o, [0.0, 9.9, -1.5], [9.0, 0.8, 0.4], &stone, false);
    for i in 0..5 {
        bx(b, o, [(i as f32 - 2.0) * 1.75, 10.6, -1.5], [0.95, 0.8, 0.4], &stone, false);
    }
    // The arch: stones round a flattened curve, up under what's over it.
    let p = |i: i32| {
        let a = i as f32 / 10.0 * PI;
        Vec3::new(-4.3 * a.cos(), 4.3 + 1.75 * a.sin(), 0.0)
    };
    for i in 0..10 {
        let (a, c) = (p(i), p(i + 1));
        let d = c - a;
        let turn = Quat::from_rotation_z(d.y.atan2(d.x));
        tilted(b, o, ((a + c) * 0.5 + turn * Vec3::Y * 0.3).to_array(), turn, [d.length() + 0.12, 0.6, 3.5], &stone);
    }
    // The points of the portcullis, stuck half way.
    let iron = plain(&k.steel[3]);
    for i in 0..if b.shell { 0 } else { 13 } {
        bx(b, o, [(i as f32 - 6.0) * 0.6, 5.5, 0.3], [0.09, 1.5, 0.09], &iron, false);
    }
    for y in [5.2f32, 5.8] {
        bx(b, o, [0.0, y, 0.3], [7.0, 0.08, 0.1], &iron, false);
    }
}

/// The edge of the harbour. Both sides go straight down, so it doesn't matter which the water's on.
pub fn quay(b: &mut Builder, extras: &mut Vec<Extra>, o: &Spot, len: f32, rng: &mut StdRng, loot: &mut StdRng) {
    let k = b.kit;
    let stone = k.stone[1 % k.stone.len()].clone();
    bx(b, o, [0.0, -3.6, 0.0], [len, 7.4, 9.6], &stone, true);
    bx(b, o, [0.0, 0.13, 0.0], [len, 0.06, 9.0], &k.yard.clone(), true);
    b.floor(Ground::Concrete);
    for s in [-1.0f32, 1.0] {
        bx(b, o, [0.0, 0.14, s * 4.65], [len, 0.16, 0.5], &(k.concrete.clone(), 3.0), true);
    }
    extras.push(Extra::Stand { id: "pole_lamp", at: o.at(0.0, 0.16, 3.4), yaw: o.yaw + PI, block: Vec3::new(0.34, 6.6, 0.3), nth: None });
    if b.shell {
        return;
    }
    let iron = plain(&k.steel[3]);
    let n = (len / 9.0) as i32;
    for i in 0..n {
        let x = ((i as f32 + 0.5) / n as f32 - 0.5) * len;
        for s in [-1.0f32, 1.0] {
            turned(b, o, [x, 0.2, s * 4.2], &[(0.3, 0.0), (0.2, 0.08), (0.18, 0.42), (0.3, 0.5), (0.3, 0.62), (0.12, 0.7), (0.0, 0.7)], 14, &iron, Some((0.25, 0.7)));
            b.decor("tyre", o.at(x + 2.5, -0.9, s * 4.95), o.rot, 1.3);
        }
        match rng.random_range(0..6) {
            0 => crate_stack(b, o.at(x + 1.5, 0.16, 2.4), o.yaw + 0.3, rng),
            1 => {
                b.place("barrel", o.at(x + 1.0, 0.16, 2.8), 0.0, None, loot);
                b.place("barrel", o.at(x + 1.7, 0.16, 2.6), 1.0, None, loot);
            }
            2 => {
                b.place("stash", o.at(x + 1.2, 0.16, 3.0), o.yaw + 0.2, Some(("Smuggler's chest", 5, 3, LootTable::Stash, 0.9)), loot);
            }
            3 => {
                b.place("jerrycan", o.at(x + 0.8, 0.16, 3.2), o.yaw, Some(("Jerrycan", 2, 2, LootTable::Fuel, 0.35)), loot);
            }
            _ => {}
        }
    }
}

/// A dockside crane on four legs, reaching out over the water.
pub fn crane(b: &mut Builder, o: &Spot, rng: &mut StdRng) {
    let k = b.kit;
    let paint = plain([&k.steel[2], &k.fascias[5], &k.steel[1]][rng.random_range(0..3)]);
    let steel = plain(&k.frame);
    let h = 9.0;
    for i in 0..4 {
        let ((x, z), (cx, cz)) = (CORNERS[i], CORNERS[(i + 1) % 4]);
        bar(b, o, Vec3::new(x * 3.0, 0.3, z * 3.0), Vec3::new(x * 1.86, h, z * 1.86), 0.42, &paint);
        bx(b, o, [x * 3.0, 0.35, z * 3.0], [1.0, 0.5, 0.6], &steel, false);
        b.pillar(o.at(x * 3.0, 0.0, z * 3.0), 0.35, 3.0);
        for (y, r) in [(4.4f32, 2.45f32), (8.8, 1.9)] {
            bar(b, o, Vec3::new(x * r, y, z * r), Vec3::new(cx * r, y, cz * r), 0.3, &paint);
        }
        bar(b, o, Vec3::new(x * 2.45, 4.4, z * 2.45), Vec3::new(cx * 1.9, 8.8, cz * 1.9), 0.14, &paint);
    }
    bx(b, o, [0.0, h + 0.2, 0.0], [4.6, 0.4, 4.6], &paint, false);
    turned(b, o, [0.0, h + 0.4, 0.0], &[(1.5, 0.0), (1.5, 0.7), (0.0, 0.7)], 20, &steel, None);
    // Everything above there swings.
    let slew = rng.random_range(-0.7..0.7f32);
    let s = Spot { rot: o.rot * Quat::from_rotation_y(slew), origin: o.at(0.0, h + 1.1, 0.0), yaw: o.yaw + slew };
    bx(b, &s, [0.0, 1.6, 1.4], [3.0, 3.2, 5.0], &paint, false);
    bx(b, &s, [0.0, 3.3, 1.4], [3.3, 0.16, 5.3], &steel, false);
    bx(b, &s, [0.0, 1.7, 4.2], [2.8, 1.8, 0.9], &(k.concrete.clone(), 3.0), false);
    bx(b, &s, [1.0, 2.0, -1.7], [1.5, 2.0, 1.5], &plain(&k.dark_room), false);
    // The jib.
    let (root, tip) = (Vec3::new(0.0, 1.0, -1.0), Vec3::new(0.0, 15.0, -15.0));
    let up = Vec3::X.cross((tip - root).normalize());
    const N: usize = 13;
    let p = |i: usize, c: (f32, f32)| {
        let t = i as f32 / N as f32;
        let r = 0.75 * (1.0 - (t * 2.0 - 0.7).abs().min(1.0) * 0.65);
        root.lerp(tip, t) + Vec3::X * c.0 * r + up * c.1 * r
    };
    for q in 0..4 {
        let (a, c) = (CORNERS[q], CORNERS[(q + 1) % 4]);
        for i in 0..N {
            bar(b, &s, p(i, a), p(i + 1, a), 0.14, &paint);
            let (f, t) = if i % 2 == 0 { (a, c) } else { (c, a) };
            bar(b, &s, p(i, f), p(i + 1, t), 0.075, &paint);
        }
    }
    let mast = Vec3::new(0.0, 7.5, 2.0);
    for x in [-0.8f32, 0.8] {
        bar(b, &s, Vec3::new(x, 3.2, 1.0), mast, 0.2, &paint);
        bar(b, &s, Vec3::new(x, 3.2, 3.6), mast, 0.2, &paint);
    }
    bar(b, &s, mast, tip, 0.06, &steel);
    let drop = rng.random_range(6.0..17.0);
    bar(b, &s, tip, tip - Vec3::Y * drop, 0.05, &steel);
    turned(b, &s, (tip - Vec3::Y * (drop + 0.7)).to_array(), &[(0.06, 0.0), (0.28, 0.2), (0.28, 0.55), (0.05, 0.7)], 10, &paint, None);
}

/// Shipping containers, side by side, end to end and one on another. The first's been opened.
pub fn containers(b: &mut Builder, o: &Spot, n: u8, rng: &mut StdRng, loot: &mut StdRng) {
    let k = b.kit;
    const L: f32 = 6.06;
    const W: f32 = 2.44;
    const H: f32 = 2.59;
    let places = [(-3.15f32, -1.28f32, 0.0f32), (3.15, 1.28, 0.0), (-3.15, 1.28, 0.0), (-3.0, 1.2, H), (3.1, -1.28, 0.0)];
    let first = rng.random_range(0..3);
    for (i, &(x, z, y)) in places.iter().take(n as usize).enumerate() {
        let coat = k.sheets[(i + first) % k.sheets.len()].clone();
        let steel = plain(&k.steel[(i + first) % k.steel.len()]);
        let y = y + 0.05;
        // Corners and rails first.
        for (sx, sz) in CORNERS {
            bx(b, o, [x + sx * (L * 0.5 - 0.08), y + H * 0.5, z + sz * (W * 0.5 - 0.08)], [0.17, H, 0.17], &steel, false);
        }
        for s in [-1.0f32, 1.0] {
            for yy in [0.08, H - 0.07] {
                bx(b, o, [x + s * (L * 0.5 - 0.05), y + yy, z], [0.12, 0.15, W], &steel, false);
                bx(b, o, [x, y + yy, z + s * (W * 0.5 - 0.05)], [L, 0.15, 0.12], &steel, false);
            }
            bx(b, o, [x, y + H * 0.5, z + s * (W * 0.5 - 0.07)], [L - 0.3, H - 0.25, 0.05], &coat, false);
        }
        bx(b, o, [x, y + H - 0.06, z], [L - 0.1, 0.05, W - 0.1], &coat, false);
        bx(b, o, [x + L * 0.5 - 0.07, y + H * 0.5, z], [0.05, H - 0.2, W - 0.2], &coat, false);
        if i > 0 {
            b.solid(o.at(x, y + H * 0.5, z), Vec3::new(L * 0.5, H * 0.5, W * 0.5), o.yaw);
            for sz in [-0.55f32, 0.55] {
                bx(b, o, [x - L * 0.5 + 0.05, y + H * 0.5, z + sz], [0.06, H - 0.25, 1.06], &coat, false);
                for q in [-0.3f32, 0.3] {
                    bx(b, o, [x - L * 0.5 - 0.01, y + H * 0.5, z + sz + q], [0.04, H - 0.3, 0.04], &plain(&k.trim), false);
                }
            }
            continue;
        }
        bx(b, o, [x, y + 0.13, z], [L - 0.15, 0.06, W - 0.2], &(k.planks.clone(), 1.6), true);
        for s in [-1.0f32, 1.0] {
            b.solid(o.at(x, y + H * 0.5, z + s * (W * 0.5 - 0.07)), Vec3::new(L * 0.5, H * 0.5, 0.05), o.yaw);
            // Its doors, swung right out.
            let door = o.at(x - L * 0.5 - 0.5, y + H * 0.5, z + s * (W * 0.5 + 0.12));
            b.slab(door, Vec3::new(1.15, H - 0.2, 0.06), o.yaw + s * 0.25, coat.0.clone(), coat.1, true);
        }
        b.solid(o.at(x + L * 0.5 - 0.07, y + H * 0.5, z), Vec3::new(0.05, H * 0.5, W * 0.5), o.yaw);
        b.solid(o.at(x, y + H - 0.06, z), Vec3::new(L * 0.5, 0.06, W * 0.5), o.yaw);
        b.place("weapon_crate", o.at(x + 2.0, y + 0.17, z), o.yaw + PI * 0.5, Some(("Cargo crate", 6, 4, LootTable::Military, 0.9)), loot);
        if !b.shell {
            crate_stack(b, o.at(x + 0.4, y + 0.17, z + 0.7), o.yaw, rng);
        }
        b.place("box", o.at(x - 0.6, y + 0.17, z - 0.6), o.yaw + 0.2, Some(("Box", 3, 2, LootTable::Civilian, 0.5)), loot);
    }
}

/// Stalls under striped canvas.
pub fn market(b: &mut Builder, o: &Spot, w: f32, d: f32, rng: &mut StdRng, loot: &mut StdRng) {
    let k = b.kit;
    let wood: Finish = (k.boards.clone(), 2.0);
    let (nx, nz) = ((w / 4.6) as i32, ((d / 5.2) as i32).max(1));
    for i in 0..nx {
        for j in 0..nz {
            if rng.random_bool(0.18) {
                continue;
            }
            let (x, z) = (((i as f32 + 0.5) / nx as f32 - 0.5) * w, ((j as f32 + 0.5) / nz as f32 - 0.5) * d);
            let turn = rng.random_range(-0.06..0.06f32);
            let s = Spot { rot: o.rot * Quat::from_rotation_y(turn), origin: o.at(x, 0.0, z), yaw: o.yaw + turn };
            let canvas: Finish = (k.awnings[rng.random_range(0..k.awnings.len())].clone(), 0.6);
            for (px, pz) in CORNERS {
                bx(b, &s, [px * 1.4, 1.1, pz * 0.9], [0.12, 2.2, 0.12], &wood, false);
            }
            for e in [-1.0f32, 1.0] {
                tilted(b, &s, [0.0, 2.42, e * 0.52], Quat::from_rotation_x(e * 0.3), [3.1, 0.12, 1.15], &canvas);
                bx(b, &s, [0.0, 2.12, e * 1.06], [3.1, 0.24, 0.02], &canvas, false);
                bx(b, &s, [e * 1.2, 0.4, 0.0], [0.08, 0.78, 1.1], &wood, false);
            }
            bx(b, &s, [0.0, 0.8, 0.0], [2.8, 0.07, 1.3], &wood, false);
            b.solid(s.at(0.0, 0.42, 0.0), Vec3::new(1.4, 0.42, 0.65), s.yaw);
            for q in 0..rng.random_range(1..4) {
                let name = ["crate", "box", "crate", "suitcase"][rng.random_range(0..4)];
                b.decor(name, s.at(-1.0 + q as f32 * 0.8, 0.84, rng.random_range(-0.2..0.2)), s.rot * Quat::from_rotation_y(rng.random_range(-0.3..0.3)), 0.8);
            }
            match rng.random_range(0..5) {
                0 => {
                    b.place("box", s.at(0.9, 0.0, 1.2), s.yaw + 0.2, Some(("Trader's box", 3, 2, LootTable::Groceries, 0.5)), loot);
                }
                1 => {
                    b.place("stash", s.at(-0.7, 0.0, 1.5), s.yaw, Some(("Trader's chest", 5, 3, LootTable::Civilian, 0.9)), loot);
                }
                2 => {
                    b.place("till", s.at(1.1, 0.84, 0.2), s.yaw + PI, Some(("Cash tin", 3, 2, LootTable::Till, 0.7)), loot);
                }
                _ => {}
            }
        }
    }
}

/// What stands in the middle of a square: 0 an obelisk, 1 a fountain, 2 a soldier on a plinth.
pub fn monument(b: &mut Builder, o: &Spot, kind: u8) {
    let k = b.kit;
    let ash = k.stone[1 % k.stone.len()].clone();
    let bronze = plain(&k.steel[0]);
    for i in 0..3 {
        let r = 5.2 - i as f32 * 0.9;
        bx(b, o, [0.0, 0.02 + i as f32 * 0.16, 0.0], [r, 0.3, r], &ash, true);
    }
    let y = 0.49;
    match kind {
        0 => {
            bx(b, o, [0.0, y + 0.9, 0.0], [1.9, 1.8, 1.9], &ash, true);
            bx(b, o, [0.0, y + 1.85, 0.0], [2.2, 0.16, 2.2], &ash, false);
            b.piece(&spire_mesh(0.62, 12.0, ash.1), Transform::from_translation(o.at(0.0, y + 1.9, 0.0)).with_rotation(o.rot), ash.0.clone(), true);
            b.pillar(o.at(0.0, y + 1.9, 0.0), 0.6, 8.0);
            bx(b, o, [0.0, y + 0.95, -0.97], [1.2, 0.9, 0.05], &bronze, false);
        }
        1 => {
            turned(b, o, [0.0, y - 0.1, 0.0], &[(2.5, 0.0), (2.5, 0.55), (2.6, 0.6), (2.6, 0.75), (2.2, 0.75), (2.2, 0.25), (0.0, 0.25)], 28, &ash, Some((2.5, 0.75)));
            turned(b, o, [0.0, y + 0.1, 0.0], &[(0.55, 0.0), (0.4, 0.3), (0.28, 1.4), (0.45, 1.6), (1.35, 1.95), (1.4, 2.1), (1.15, 2.05), (0.2, 1.9), (0.18, 2.9), (0.3, 3.0), (0.7, 3.2), (0.72, 3.3), (0.1, 3.2), (0.08, 3.7), (0.0, 3.8)], 24, &ash, None);
        }
        _ => {
            bx(b, o, [0.0, y + 1.2, 0.0], [1.6, 2.4, 1.6], &ash, true);
            bx(b, o, [0.0, y + 2.45, 0.0], [1.9, 0.18, 1.9], &ash, false);
            let s = y + 2.54;
            // Greatcoat, shoulders, head and cap, and a rifle at rest.
            turned(b, o, [0.0, s, 0.0], &[(0.36, 0.0), (0.3, 0.5), (0.24, 1.05), (0.3, 1.45), (0.2, 1.62), (0.09, 1.68), (0.09, 1.74), (0.13, 1.8), (0.14, 1.94), (0.2, 1.96), (0.18, 2.02), (0.0, 2.08)], 14, &bronze, None);
            for e in [-1.0f32, 1.0] {
                bar(b, o, Vec3::new(e * 0.33, s + 1.45, 0.0), Vec3::new(e * 0.12, s + 0.95, -0.3), 0.14, &bronze);
            }
            bar(b, o, Vec3::new(0.0, s, -0.4), Vec3::new(0.0, s + 1.35, -0.32), 0.12, &bronze);
        }
    }
}

/// Half as far apart as the rails.
const GAUGE: f32 = 0.76;

pub fn rails(b: &mut Builder, o: &Spot, len: f32, rng: &mut StdRng) {
    let k = b.kit;
    bx(b, o, [0.0, 0.0, 0.0], [len, 0.2, 3.3], &(k.yard.0.clone(), 1.6), true);
    b.floor(Ground::Gravel);
    let steel = plain(&k.frame);
    for s in [-1.0f32, 1.0] {
        bx(b, o, [0.0, 0.25, s * GAUGE], [len, 0.14, 0.12], &steel, false);
    }
    if b.shell {
        return;
    }
    let wood: Finish = (k.boards.clone(), 2.0);
    for i in 0..(len / 0.72) as i32 {
        if rng.random_bool(0.96) {
            bx(b, o, [(i as f32 + 0.5) * 0.72 - len * 0.5, 0.13, rng.random_range(-0.04..0.04)], [0.25, 0.14, 2.6], &wood, false);
        }
    }
    for _ in 0..(len * 0.5) as i32 {
        let weed = &k.weeds[rng.random_range(0..k.weeds.len())];
        let at = o.at(rng.random_range(-0.5..0.5) * len, 0.08, rng.random_range(-1.6..1.6));
        b.piece(weed, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(rng.random_range(0.0..TAU))).with_scale(Vec3::splat(rng.random_range(1.2..2.0))), k.weed_mat.clone(), false);
    }
}

/// What's standing on the line: a goods wagon, or a passenger coach with its doors open.
pub fn carriage(b: &mut Builder, o: &Spot, goods: bool, nth: usize, rng: &mut StdRng, loot: &mut StdRng) {
    let k = b.kit;
    let (steel, white) = (plain(&k.steel[3]), plain(&k.trim));
    let coat = if goods { k.sheets[nth % k.sheets.len()].clone() } else { plain(&k.steel[[1, 0, 2][nth % 3]]) };
    let (l, w, fy, h) = (if goods { 11.0f32 } else { 17.0 }, 2.8f32, 1.15f32, 2.6f32);
    // Under the floor: bogies, wheels, buffers.
    bx(b, o, [0.0, fy - 0.16, 0.0], [l, 0.3, w - 0.3], &steel, true);
    let wheel = lathe(&[(0.0, -0.07), (0.44, -0.07), (0.46, 0.0), (0.44, 0.07), (0.3, 0.05), (0.0, 0.08)], 18, 1.0);
    for s in [-1.0f32, 1.0] {
        let x = s * (l * 0.5 - 2.0);
        for q in [-0.95f32, 0.95] {
            for e in [-1.0f32, 1.0] {
                b.piece(&wheel, Transform::from_translation(o.at(x + q, 0.76, e * GAUGE)).with_rotation(o.rot * Quat::from_rotation_x(PI * 0.5 * e)), k.frame.clone(), true);
            }
            bar(b, o, Vec3::new(x + q, 0.76, -0.9), Vec3::new(x + q, 0.76, 0.9), 0.12, &steel);
        }
        for e in [-1.0f32, 1.0] {
            bx(b, o, [x, 0.8, e * 0.98], [2.6, 0.24, 0.12], &steel, false);
            bar(b, o, Vec3::new(s * l * 0.5, fy - 0.15, e * 0.85), Vec3::new(s * (l * 0.5 + 0.45), fy - 0.15, e * 0.85), 0.16, &steel);
            bx(b, o, [s * (l * 0.5 + 0.48), fy - 0.15, e * 0.85], [0.06, 0.4, 0.4], &steel, false);
        }
        b.solid(o.at(x, 0.6, 0.0), Vec3::new(1.4, 0.45, 1.0), o.yaw);
    }
    bx(b, o, [0.0, fy + 0.02, 0.0], [l - 0.1, 0.05, w - 0.1], &(k.planks.clone(), 1.6), true);
    // Steps up to the doorway on each side.
    let (door, at) = if goods { (2.2, 0.0) } else { (1.1, l * 0.5 - 1.2) };
    let mut holes = vec![(at, door, 0.0, 2.15)];
    if !goods {
        holes.extend((0..8).map(|i| (-l * 0.5 + 1.5 + i as f32 * 1.75, 1.2, 0.95, 1.95)));
    }
    for e in [-1.0f32, 1.0] {
        for i in 0..2 {
            bx(b, o, [at, 0.38 + 0.4 * i as f32, e * (w * 0.5 + 0.5 - 0.25 * i as f32)], [door - 0.1, 0.07, 0.36], &steel, true);
        }
        wall(b, o, [0.0, fy + 0.04, e * (w * 0.5 - 0.05)], (l, h, 0.08), &holes, &coat, true);
        if goods {
            bx(b, o, [at + door, fy + 1.2, e * (w * 0.5 + 0.05)], [door, 2.3, 0.06], &coat, false);
            bx(b, o, [at + door * 0.5, fy + 2.36, e * (w * 0.5 + 0.05)], [door * 2.2, 0.08, 0.1], &steel, false);
        } else {
            for q in &holes[1..] {
                b.pane(o.at(q.0, fy + 1.49, e * (w * 0.5 - 0.05)), Vec3::new(1.2, 1.0, 0.012), o.yaw, true);
                bx(b, o, [q.0, fy + 1.72, e * (w * 0.5 - 0.02)], [1.2, 0.05, 0.06], &white, false);
            }
            bx(b, o, [-0.9, fy + 0.72, e * (w * 0.5 - 0.005)], [l - 1.8, 0.12, 0.03], &white, false);
        }
    }
    for s in [-1.0f32, 1.0] {
        bx(b, o, [s * (l * 0.5 - 0.04), fy + 0.04 + h * 0.5, 0.0], [0.08, h, w - 0.1], &coat, true);
    }
    // A rounded roof.
    let curve = |i: i32| {
        let (s, c) = ((i as f32 / 6.0 - 0.5) * PI * 0.8).sin_cos();
        Vec2::new(s * 1.5, c * 0.62)
    };
    for i in 0..6 {
        let (p, q) = (curve(i), curve(i + 1));
        let (m, d) = ((p + q) * 0.5, q - p);
        tilted(b, o, [0.0, fy + h - 0.18 + m.y, m.x], Quat::from_rotation_x(-d.y.atan2(d.x)), [l + 0.3, 0.05, d.length() + 0.02], &steel);
    }
    b.solid(o.at(0.0, fy + h + 0.15, 0.0), Vec3::new(l * 0.5, 0.12, w * 0.5), o.yaw);
    if b.shell {
        return;
    }
    b.inside = true;
    b.room(Transform::from_translation(o.at(0.0, fy + h * 0.5 + 0.1, 0.0)).with_rotation(o.rot).with_scale(Vec3::new(l, h + 0.4, w)));
    let y = fy + 0.05;
    if goods {
        crate_stack(b, o.at(-l * 0.5 + 1.0, y, 0.6), o.yaw, rng);
        crate_stack(b, o.at(-l * 0.5 + 1.1, y, -0.5), o.yaw + 0.2, rng);
        let i = b.place("weapon_crate", o.at(l * 0.5 - 1.3, y, 0.2), o.yaw + PI * 0.5, Some(("Freight crate", 6, 4, LootTable::Military, 0.9)), loot);
        if rng.random_bool(0.5) {
            b.lock(i, Lock::Crate);
        }
        b.place("stash", o.at(l * 0.5 - 2.9, y, -0.7), o.yaw, Some(("Freight box", 5, 3, LootTable::Industrial, 0.9)), loot);
    } else {
        let seat = plain(&k.curtains[2]);
        for i in 0..7 {
            let x = -l * 0.5 + 1.2 + i as f32 * 1.85;
            for e in [-1.0f32, 1.0] {
                bx(b, o, [x, y + 0.42, e * 0.85], [0.5, 0.14, 0.95], &seat, true);
                bx(b, o, [x, y + 0.18, e * 0.85], [0.4, 0.36, 0.8], &steel, false);
                bx(b, o, [x - 0.24, y + 0.85, e * 0.85], [0.1, 0.9, 0.95], &seat, true);
            }
        }
        b.place("suitcase", o.at(-l * 0.5 + 2.2, y, 0.0), 0.4, Some(("Suitcase", 4, 3, LootTable::Suitcase, 0.55)), loot);
        b.place("suitcase", o.at(l * 0.5 - 2.4, y, 0.8), 1.4, Some(("Suitcase", 4, 3, LootTable::Suitcase, 0.55)), loot);
    }
    b.inside = false;
}

/// Somewhere to wait for a train that isn't coming.
pub fn platform(b: &mut Builder, o: &Spot, len: f32, rng: &mut StdRng, loot: &mut StdRng) {
    let k = b.kit;
    let h = 0.95;
    bx(b, o, [0.0, h * 0.5 - 0.35, 0.0], [len, h + 0.6, 3.7], &k.bricks[0].clone(), true);
    bx(b, o, [0.0, h, 0.0], [len, 0.12, 4.0], &k.paving.clone(), true);
    b.floor(Ground::Concrete);
    for s in [-1.0f32, 1.0] {
        bx(b, o, [0.0, h + 0.064, s * 1.55], [len, 0.006, 0.12], &plain(&k.chalk), false);
        for i in 0..3 {
            bx(b, o, [s * (len * 0.5 + 0.2 + 0.36 * i as f32), h - 0.24 * (i + 1) as f32 - 0.06, 0.0], [0.4, 0.3, 3.0], &(k.concrete.clone(), 3.0), true);
        }
    }
    let iron = plain(&k.steel[0]);
    let n = (len * 0.6 / 5.0) as i32;
    for i in 0..=n {
        let x = (i as f32 / n as f32 - 0.5) * len * 0.6;
        turned(b, o, [x, h + 0.06, 0.0], &[(0.17, 0.0), (0.17, 0.3), (0.08, 0.42), (0.07, 2.9), (0.16, 3.1), (0.16, 3.4)], 10, &iron, Some((0.1, 3.3)));
        for s in [-1.0f32, 1.0] {
            bar(b, o, Vec3::new(x, h + 2.9, 0.0), Vec3::new(x, h + 3.5, s * 1.5), 0.08, &iron);
        }
    }
    for s in [-1.0f32, 1.0] {
        tilted(b, o, [0.0, h + 3.55, s * 1.05], Quat::from_rotation_x(-s * 0.14), [len * 0.6 + 2.0, 0.12, 2.2], &k.sheets[0].clone());
    }
    if b.shell {
        return;
    }
    let wood: Finish = (k.boards.clone(), 2.0);
    for i in 0..3 {
        let x = (i as f32 - 1.0) * len * 0.2 + 1.2;
        bx(b, o, [x, h + 0.5, 0.35], [1.9, 0.06, 0.42], &wood, true);
        bx(b, o, [x, h + 0.82, 0.57], [1.9, 0.4, 0.05], &wood, false);
        for e in [-0.8f32, 0.8] {
            bx(b, o, [x + e, h + 0.28, 0.35], [0.07, 0.44, 0.4], &iron, false);
        }
        if rng.random_bool(0.6) {
            b.place("suitcase", o.at(x + 1.5, h + 0.06, 0.4), rng.random_range(0.0..TAU), Some(("Suitcase", 4, 3, LootTable::Suitcase, 0.55)), loot);
        }
    }
    b.place("bin", o.at(-len * 0.12, h + 0.06, -0.5), o.yaw, Some(("Bin", 3, 2, LootTable::Scav, 0.6)), loot);
    dial(b, o, [0.0, h + 2.6, -0.24], 0.0, 0.34, 4.6);
    dial(b, o, [0.0, h + 2.6, 0.24], PI, 0.34, 4.6);
}

/// A house that burned: what's left of its walls, and its floors in a heap.
pub fn burnt(b: &mut Builder, o: &Spot, w: f32, floors: u8, pal: &Palette, rng: &mut StdRng, loot: &mut StdRng) {
    let k = b.kit;
    let brick = pal.brick.clone();
    let conc: Finish = (k.concrete.clone(), 3.0);
    let (t, h) = (0.3f32, 3.2 * floors as f32);
    bx(b, o, [0.0, -0.02, DEPTH * 0.5], [w, 0.36, DEPTH], &conc, true);
    // The front and back, bay by bay, each stopping where it broke off.
    let n = (w / 2.4).round().max(2.0) as usize;
    let bw = w / n as f32;
    for (z, out, door) in [(t * 0.5, -1.0f32, 0usize), (DEPTH - t * 0.5, 1.0, n - 1)] {
        let turn = o.rot * Quat::from_rotation_y(if out < 0.0 { PI } else { 0.0 });
        let mut top = h * rng.random_range(0.5..1.0);
        for i in 0..n {
            top = (top + rng.random_range(-1.8..1.8f32)).clamp(1.4, h);
            let x = (i as f32 + 0.5) * bw - w * 0.5;
            let holes: Vec<_> = (0..floors)
                .map(|f| (0.0, 1.15, f as f32 * 3.2 + if f == 0 && i == door { 0.0 } else { 0.95 }, f as f32 * 3.2 + 2.3))
                // (What the wall broke off at stays a way in, if it's the door.)
                .filter_map(|q| if q.3 < top - 0.25 { Some(q) } else if q.2 == 0.0 { Some((q.0, q.1, 0.0, top)) } else { None })
                .collect();
            wall(b, o, [x, 0.16, z], (bw, top, t), &holes, &brick, true);
            for q in holes.iter().filter(|q| q.3 < top) {
                // Smoke has been up the wall over every window.
                b.stain(o.at(x, 0.16 + q.3 + 0.6, z + out * (t * 0.5 + 0.012)), turn, 1.5, 1.1, 1.4, rng.random(), true);
                bx(b, o, [x, 0.16 + q.3 + 0.08, z], [1.4, 0.16, t + 0.04], &conc, false);
            }
            // Loose bricks along the top.
            for j in 0..if i == door { 0 } else { 4 } {
                let (l, up) = (bw / 4.0, rng.random_range(0.05..0.5f32));
                bx(b, o, [x + (j as f32 - 1.5) * l, 0.16 + top + up * 0.5, z], [l, up, t], &brick, false);
            }
        }
    }
    for s in [-1.0f32, 1.0] {
        let (mut z, mut top) = (t, h * rng.random_range(0.6..1.0));
        while z < DEPTH - t - 0.1 {
            let l = rng.random_range(0.9..2.0f32).min(DEPTH - t - z);
            bx(b, o, [s * (w * 0.5 - t * 0.5), 0.16 + top * 0.5, z + l * 0.5], [t, top, l], &brick, true);
            top = (top + rng.random_range(-1.4..1.2f32)).clamp(1.2, h);
            z += l;
        }
    }
    if b.shell {
        return;
    }
    // Beams, charred, lying where they fell.
    let wood = plain(&k.skirting);
    for _ in 0..(w * 1.2) as i32 {
        let (x, z) = (rng.random_range(-0.3..0.3) * w, rng.random_range(1.8..DEPTH - 1.8));
        let q = Quat::from_rotation_y(rng.random_range(0.0..TAU)) * Quat::from_rotation_z(rng.random_range(0.05..0.6));
        tilted(b, o, [x, rng.random_range(0.35..1.1), z], q, [rng.random_range(1.6..3.0), 0.2, 0.12], &wood);
    }
    for _ in 0..70 {
        let size = if rng.random_bool(0.75) { [0.22, 0.07, 0.1] } else { [0.45, 0.22, 0.32] };
        let q = Quat::from_rotation_y(rng.random_range(0.0..TAU)) * Quat::from_rotation_x(rng.random_range(-0.4..0.4));
        tilted(b, o, [rng.random_range(-0.46..0.46) * w, 0.2, rng.random_range(0.5..DEPTH - 0.5)], q, size, &brick);
    }
    // Heaps of it, high enough to get up by.
    for i in 0..2 {
        let (x, z) = (rng.random_range(-0.2..0.2) * w, 2.8 + i as f32 * 3.2);
        for j in 0..3 {
            let r = 1.5 - j as f32 * 0.42;
            b.slab(o.at(x, 0.26 + j as f32 * 0.24, z), Vec3::new(r * 1.5, 0.3, r), o.yaw + j as f32 * 0.5, brick.0.clone(), brick.1, true);
        }
    }
    if rng.random_bool(0.55) {
        b.place("suitcase", o.at(w * 0.3, 0.17, DEPTH - 1.2), 0.7, Some(("Scorched case", 4, 3, LootTable::Suitcase, 0.55)), loot);
    } else {
        b.place("stash", o.at(-w * 0.3, 0.17, DEPTH - 1.3), o.yaw + 0.2, Some(("Hidden stash", 5, 3, LootTable::Stash, 0.9)), loot);
    }
}

/// Concrete steps for a crowd, going up as they go back.
pub fn stand(b: &mut Builder, o: &Spot, len: f32, rows: u8) {
    let conc = b.kit.renders[1 % b.kit.renders.len()].clone();
    let seat = plain(&b.kit.fascias[3]);
    for r in 0..rows {
        let (y, z) = ((r + 1) as f32 * 0.42, r as f32 * 0.8 + 0.4);
        bx(b, o, [0.0, y * 0.5 - 0.3, z], [len, y + 0.6, 0.82], &conc, true);
        if r % 2 == 0 {
            bx(b, o, [0.0, y + 0.1, z + 0.2], [len - 1.0, 0.05, 0.3], &seat, false);
        }
    }
    bx(b, o, [0.0, rows as f32 * 0.42 + 0.2, rows as f32 * 0.8 + 0.1], [len, 1.6, 0.16], &conc, true);
}

/// Sandbags in a ring, left open on one side.
pub fn sandbags(b: &mut Builder, o: &Spot, r: f32, height: impl Fn(Vec3) -> f32, rng: &mut StdRng) {
    let canvas = b.kit.sacking.clone();
    let bags: Vec<Mesh> = (0..7).map(|i| crate::carpentry::sandbag_mesh(Vec3::new(0.64, 0.225, 0.36), i, 8, 10)).collect();
    let n = (TAU * r / 0.58) as i32;
    for row in 0..5 {
        for i in 0..n {
            let a = (i as f32 + (row % 2) as f32 * 0.5) / n as f32 * TAU;
            // (The way in.)
            if (a - PI).abs() < 0.9 / r {
                continue;
            }
            let p = o.at(a.sin() * r, 0.0, a.cos() * r);
            // Along the ring, either end first.
            let turn = o.rot * Quat::from_rotation_y(a + rng.random_range(-0.08..0.08));
            let face = if rng.random_bool(0.5) { PI } else { 0.0 };
            b.piece(&bags[rng.random_range(0..bags.len())], Transform::from_translation(p.with_y(height(p) + 0.1 + row as f32 * 0.19)).with_rotation(turn * Quat::from_rotation_y(face)), canvas.clone(), true);
            if row == 0 {
                b.solid(p.with_y(height(p) + 0.5), Vec3::new(0.33, 0.52, 0.2), o.yaw + a);
            }
        }
    }
}

/// A few great stones lying about.
pub fn boulders(b: &mut Builder, o: &Spot, n: u8, height: impl Fn(Vec3) -> f32, rng: &mut StdRng) {
    let stone = b.kit.stone[2 % b.kit.stone.len()].clone();
    for i in 0..n {
        let (a, out) = (i as f32 / n as f32 * TAU + rng.random_range(-0.4..0.4), rng.random_range(3.0..7.5));
        let p = o.at(a.sin() * out, 0.0, a.cos() * out);
        let r = rng.random_range(0.6..1.5f32);
        let line: Vec<(f32, f32)> = (0..=6).map(|j| (j as f32 / 6.0 * PI).sin_cos()).map(|(s, c)| (r * s * rng.random_range(0.86..1.1), r * (0.45 - c * 0.75))).collect();
        let turn = Quat::from_rotation_y(rng.random_range(0.0..TAU)) * Quat::from_rotation_z(rng.random_range(-0.4..0.4));
        b.piece(&lathe(&line, 9, stone.1), Transform::from_translation(p.with_y(height(p))).with_rotation(turn).with_scale(Vec3::new(1.2, 1.0, 0.9)), stone.0.clone(), true);
        b.pillar(p.with_y(height(p) - 0.5), r, r * 1.2 + 0.5);
    }
}

/// Where streets meet at any angle: pavement between each street and the next, with a kerb along
/// it. (The road is painted on the ground.) `spokes` are ways out, in the site's own frame.
pub fn circus(b: &mut Builder, o: &Spot, spokes: &[f32], r: f32, rng: &mut StdRng) {
    const IN: f32 = ROAD_HALF;
    const OUT: f32 = ROAD_HALF + WALK;
    let (paving, tex) = b.kit.paving.clone();
    let mut ways: Vec<f32> = spokes.iter().map(|a| a.rem_euclid(TAU)).collect();
    ways.sort_by(f32::total_cmp);
    let (mut pos, mut idx) = (Vec::new(), Vec::new());
    for (i, a) in ways.iter().enumerate() {
        let mut gap = (ways[(i + 1) % ways.len()] - a).rem_euclid(TAU);
        if gap < 0.01 {
            gap = TAU;
        }
        // Where two edges `off` out from their streets' middles cross.
        let corner = |off: f32| Vec2::from_angle(a + gap * 0.5) * (off / (gap * 0.5).sin().max(0.05));
        for (way, side) in [(*a, 1.0f32), (a + gap, -1.0)] {
            let d = Vec2::from_angle(way);
            let n = d.perp() * side;
            let (near, far) = (corner(IN), corner(OUT));
            let (from, to) = (near.dot(d), far.dot(d).min(r));
            if from > r - 0.05 {
                continue;
            }
            let end = |off: f32| d * r + n * off;
            let quad = [near, end(IN), end(OUT), if far.dot(d) > r { end(OUT) } else { far }];
            let first = pos.len() as u32;
            pos.extend(quad.map(|p| [p.x, 0.15, p.y]));
            // Wound to face up, whichever side of the street it's on.
            let up = (quad[1] - quad[0]).perp_dot(quad[2] - quad[0]) < 0.0;
            idx.extend(if up { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] }.map(|k| first + k));
            // To stand on.
            let start = (from + to) * 0.5;
            let mid = d * (start + r) * 0.5 + n * (IN + OUT) * 0.5;
            b.solid(o.at(mid.x, 0.0, mid.y), Vec3::new((r - start) * 0.5 + 0.2, 0.15, WALK * 0.5), o.yaw - d.to_angle());
            if !b.shell && r - from > 0.3 {
                let k = d * (from + r) * 0.5 + n * (IN + 0.135);
                let face = (-n.x).atan2(-n.y);
                b.piece(&kerb_mesh(r - from, rng), Transform::from_translation(o.at(k.x, 0.156, k.y)).with_rotation(o.rot * Quat::from_rotation_y(face)), b.kit.kerb.clone(), false);
            }
        }
    }
    if !idx.is_empty() {
        let n = pos.len();
        let uv: Vec<[f32; 2]> = pos.iter().map(|p| [p[0] / tex, p[2] / tex]).collect();
        let m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0, 0.0, 0.0, -1.0]; n])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(bevy::mesh::Indices::U32(idx));
        b.piece(&m, Transform::from_translation(o.origin).with_rotation(o.rot), paving, true);
    }
    if !b.shell {
        b.iron("manhole", o.at(rng.random_range(-1.5..1.5), 0.026, rng.random_range(-1.5..1.5)), 0.4);
    }
}
