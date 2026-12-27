//! Where the factions live out in the country: a wall round everything, a gateway with a lookout's
//! walk over it, watchtowers you can climb, and long huts full of bunks. Three ways of building it,
//! by what whoever's there had to hand.

use crate::{
    ground::Ground,
    items::LootTable,
    landmarks::{Finish, bar, bed, bx, flight, lathe, plain, tilted, turned, wall, wall_z},
    mason::Builder,
    town::Spot,
};
use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::f32::consts::PI;

/// How high their walls are.
pub const HIGH: f32 = 3.1;

/// What a wall's made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Made {
    /// Trunks, sharpened and set on end.
    Logs,
    /// Roofing sheet on scaffold poles.
    Sheet,
    /// Wire baskets of earth, two high.
    Baskets,
}

impl Made {
    pub fn of(seed: u64) -> Self {
        [Made::Logs, Made::Sheet, Made::Baskets][(seed / 3 % 3) as usize]
    }

    /// Half as thick as it is.
    pub fn half(self) -> f32 {
        match self {
            Made::Logs => 0.16,
            Made::Sheet => 0.1,
            Made::Baskets => 0.55,
        }
    }
}

fn timber(b: &Builder) -> Finish {
    (b.kit.boards.clone(), 1.8)
}

fn canvas(b: &Builder) -> Finish {
    (b.kit.sacking.clone(), 0.7)
}

/// A stretch of wall along x, its outside to the front.
pub fn palisade(b: &mut Builder, o: &Spot, len: f32, made: Made, rng: &mut StdRng) {
    let steel = plain(&b.kit.frame);
    let wood = timber(b);
    match made {
        Made::Logs => {
            let r = 0.15f32;
            let n = (len / (r * 1.86)).round().max(1.0) as usize;
            let step = len / n as f32;
            // (A few of them, used over and over: every log its own mesh would be a lot of meshes.)
            let logs: Vec<Mesh> = (0..4).map(|i| {
                let w = r * (0.94 + i as f32 * 0.05);
                lathe(&[(w, 0.0), (w * 0.97, HIGH - 0.2 + i as f32 * 0.07), (0.015, HIGH + 0.25 + i as f32 * 0.07)], if b.shell { 5 } else { 8 }, 0.9)
            }).collect();
            let bark = b.kit.bark.clone();
            for i in 0..n {
                let x = (i as f32 + 0.5) * step - len * 0.5;
                let turn = Quat::from_rotation_y(rng.random_range(0.0..6.2)) * Quat::from_rotation_z(rng.random_range(-0.018..0.018));
                let at = o.at(x, -0.4 + rng.random_range(-0.08..0.08), rng.random_range(-0.03..0.03));
                b.piece(&logs[rng.random_range(0..logs.len())], Transform::from_translation(at).with_rotation(o.rot * turn), bark.clone(), true);
            }
            for y in [0.9f32, 2.1] {
                bx(b, o, [0.0, y, 0.2], [len, 0.15, 0.09], &wood, false);
            }
        }
        Made::Sheet => {
            let n = (len / 2.1).round().max(1.0) as usize;
            let step = len / n as f32;
            for i in 0..n {
                let x = (i as f32 + 0.5) * step - len * 0.5;
                let sheet = b.kit.sheets[[0, 2, 0, 1, 2][rng.random_range(0..5)] % b.kit.sheets.len()].clone();
                let (up, lean) = (rng.random_range(-0.14..0.14f32), rng.random_range(-0.012..0.012));
                tilted(b, o, [x, HIGH * 0.5 + up, rng.random_range(-0.03..0.03)], Quat::from_rotation_z(lean), [step + 0.12, HIGH + 0.2, 0.05], &sheet);
            }
            for i in 0..=n {
                let x = i as f32 * step - len * 0.5;
                bar(b, o, Vec3::new(x, -0.3, 0.12), Vec3::new(x, HIGH + 0.45, 0.12), 0.06, &steel);
                if i % 2 == 0 {
                    bar(b, o, Vec3::new(x, 0.0, 1.35), Vec3::new(x, 2.1, 0.14), 0.05, &steel);
                }
            }
            for y in [0.7f32, 2.3] {
                bx(b, o, [0.0, y, 0.14], [len, 0.05, 0.05], &steel, false);
            }
        }
        Made::Baskets => {
            let n = (len / 1.15).round().max(1.0) as usize;
            let step = len / n as f32;
            let (sack, wire) = (canvas(b), steel.clone());
            for row in 0..2 {
                let (y, deep, high) = (row as f32 * 1.45, if row == 0 { 1.1 } else { 0.86 }, 1.45);
                for i in 0..n {
                    let x = (i as f32 + 0.5) * step - len * 0.5;
                    let fat = rng.random_range(-0.03..0.05f32);
                    tilted(b, o, [x, y + high * 0.5 - 0.06, 0.0], Quat::from_rotation_y(rng.random_range(-0.03..0.03)), [step - 0.03, high + 0.02, deep + fat], &sack);
                    if !b.shell {
                        for s in [-1.0f32, 1.0] {
                            bx(b, o, [x - step * 0.5, y + high * 0.5, s * deep * 0.52], [0.03, high, 0.03], &wire, false);
                        }
                    }
                }
                if !b.shell {
                    for s in [-1.0f32, 1.0] {
                        for k in 0..4 {
                            bx(b, o, [0.0, y + 0.12 + k as f32 * 0.4, s * (deep * 0.52 + 0.03)], [len, 0.016, 0.016], &wire, false);
                        }
                    }
                }
            }
        }
    }
    if made != Made::Logs {
        razor(b, o, len, if made == Made::Sheet { HIGH + 0.3 } else { 3.05 }, if made == Made::Sheet { 0.12 } else { 0.0 });
    }
    b.solid(o.at(0.0, HIGH * 0.5 - 0.3, 0.0), Vec3::new(len * 0.5, HIGH * 0.5 + 0.35, made.half()), o.yaw);
}

/// Coils of razor wire along the top of something.
fn razor(b: &mut Builder, o: &Spot, len: f32, y: f32, z: f32) {
    if b.shell {
        return;
    }
    let steel = plain(&b.kit.frame);
    let (r, pitch, steps) = (0.24f32, 0.3f32, 7);
    let n = (len / pitch) as usize * steps;
    let p = |i: usize| {
        let a = i as f32 / steps as f32 * std::f32::consts::TAU;
        Vec3::new(i as f32 / n as f32 * len - len * 0.5, y + r * 0.8 + r * a.sin(), z + r * a.cos())
    };
    for i in 0..n {
        bar(b, o, p(i), p(i + 1), 0.014, &steel);
    }
}

/// The way in, `wide` across: two great posts, leaves tied back against the wall, a lookout's walk
/// over it, and sandbags to stop behind.
pub fn gateway(b: &mut Builder, o: &Spot, wide: f32, made: Made, rng: &mut StdRng) {
    let (wood, steel) = (timber(b), plain(&b.kit.frame));
    let (hw, top) = (wide * 0.5, 4.3f32);
    let post = |b: &mut Builder, x: f32, z: f32| {
        if made == Made::Sheet {
            bx(b, o, [x, top * 0.5, z], [0.2, top + 0.6, 0.2], &steel, true);
        } else {
            let bark = (b.kit.bark.clone(), 0.9);
            turned(b, o, [x, -0.4, z], &[(0.21, 0.0), (0.18, top + 0.5), (0.0, top + 0.5)], 10, &bark, Some((0.2, top + 0.4)));
        }
    };
    for s in [-1.0f32, 1.0] {
        for z in [-0.1f32, 1.5] {
            post(b, s * hw, z);
        }
        // The leaf, swung in against the wall.
        let x = s * (hw + 0.12);
        let sheet = b.kit.sheets[if s > 0.0 { 1 } else { 2 } % b.kit.sheets.len()].clone();
        if made == Made::Sheet {
            bx(b, o, [x, 1.5, 1.6 + hw * 0.5], [0.05, 2.8, hw - 0.2], &sheet, true);
        } else {
            let n = (hw / 0.24) as i32;
            for i in 0..n {
                bx(b, o, [x, 1.5, 1.72 + i as f32 * 0.24], [0.05, 2.8 + (i % 3) as f32 * 0.04, 0.225], &wood, false);
            }
            for y in [0.5f32, 2.4] {
                bx(b, o, [x - s * 0.05, y, 1.6 + hw * 0.5], [0.06, 0.16, hw - 0.2], &wood, false);
            }
            b.solid(o.at(x, 1.5, 1.6 + hw * 0.5), Vec3::new(0.05, 1.4, hw * 0.5 - 0.1), o.yaw);
        }
    }
    // The walk over it, and a rail either side with planks nailed on the outside.
    for z in [-0.1f32, 1.5] {
        bx(b, o, [0.0, top - 0.12, z], [wide + 0.6, 0.22, 0.16], &wood, false);
    }
    let n = ((wide + 0.4) / 0.24) as i32;
    for i in 0..n {
        let x = (i as f32 + 0.5) * 0.24 - (wide + 0.4) * 0.5;
        bx(b, o, [x, top + 0.02, 0.7], [0.225, 0.05, 1.9 + rng.random_range(0.0..0.12)], &wood, false);
    }
    b.solid(o.at(0.0, top - 0.04, 0.7), Vec3::new(hw + 0.2, 0.1, 0.95), o.yaw);
    for k in 0..3 {
        tilted(b, o, [rng.random_range(-0.1..0.1), top + 0.28 + k as f32 * 0.29, -0.2], Quat::from_rotation_z(rng.random_range(-0.012..0.012)), [wide + 0.7, 0.26, 0.05], &wood);
    }
    bx(b, o, [0.0, top + 1.0, 1.6], [wide + 0.4, 0.07, 0.07], &wood, false);
    b.solid(o.at(0.0, top + 0.55, -0.2), Vec3::new(hw + 0.3, 0.5, 0.05), o.yaw);
    b.solid(o.at(0.0, top + 0.55, 1.6), Vec3::new(hw + 0.2, 0.5, 0.04), o.yaw);
    // Something to say whose it is.
    let cloth = plain(&b.kit.curtains[[2, 3, 0][rng.random_range(0..3)]]);
    for s in [-1.0f32, 1.0] {
        bar(b, o, Vec3::new(s * hw, top, -0.1), Vec3::new(s * hw, top + 3.0, -0.1), 0.05, &steel);
        tilted(b, o, [s * hw + 0.5, top + 2.55, -0.1], Quat::from_rotation_z(-0.08), [0.95, 0.62, 0.012], &cloth);
    }
}

/// A platform on four legs with steps up the back, planks to crouch behind and a tin roof.
pub fn watchtower(b: &mut Builder, o: &Spot, rng: &mut StdRng, loot: &mut StdRng) {
    let (wood, sheet) = (timber(b), b.kit.sheets[rng.random_range(0..b.kit.sheets.len())].clone());
    let (r, y, roof) = (1.35f32, 4.35f32, 6.75f32);
    for (x, z) in [(-r, -r), (r, -r), (r, r), (-r, r)] {
        bx(b, o, [x, roof * 0.5 - 0.2, z], [0.2, roof + 0.4, 0.2], &wood, true);
    }
    // Crossed below, all but the back.
    for lift in [0.2f32, 2.2] {
        for (a, c) in [((-r, -r), (r, -r)), ((-r, -r), (-r, r)), ((r, -r), (r, r))] {
            for (p, q) in [(a, c), (c, a)] {
                bar(b, o, Vec3::new(p.0, lift, p.1), Vec3::new(q.0, lift + 1.9, q.1), 0.09, &wood);
            }
        }
    }
    for s in [-1.0f32, 1.0] {
        bx(b, o, [0.0, y - 0.18, s * r], [r * 2.0 + 0.5, 0.2, 0.12], &wood, false);
    }
    let n = 13;
    for i in 0..n {
        let x = (i as f32 + 0.5) / n as f32 * (r * 2.0 + 0.5) - r - 0.25;
        bx(b, o, [x, y - 0.05, 0.0], [0.235, 0.05, r * 2.0 + 0.5], &wood, false);
    }
    b.solid(o.at(0.0, y - 0.12, 0.0), Vec3::new(r + 0.25, 0.1, r + 0.25), o.yaw);
    // Boards to the waist, with a gap to look out of under the top one.
    for k in 0..4 {
        let (v, w) = (y + 0.16 + k as f32 * 0.27, r * 2.0 + 0.34);
        tilted(b, o, [0.0, v, -r - 0.13], Quat::from_rotation_z(rng.random_range(-0.012..0.012)), [w, 0.24, 0.045], &wood);
        for s in [-1.0f32, 1.0] {
            tilted(b, o, [s * (r + 0.13), v, 0.0], Quat::from_rotation_x(rng.random_range(-0.012..0.012)), [0.045, 0.24, w], &wood);
        }
    }
    b.solid(o.at(0.0, y + 0.55, -r - 0.13), Vec3::new(r + 0.2, 0.55, 0.05), o.yaw);
    for s in [-1.0f32, 1.0] {
        b.solid(o.at(s * (r + 0.13), y + 0.55, 0.0), Vec3::new(0.05, 0.55, r + 0.2), o.yaw);
    }
    // (The back's open where the steps come up, on the left.)
    bx(b, o, [0.72, y + 0.95, r + 0.05], [1.3, 0.08, 0.06], &wood, true);
    bx(b, o, [0.72, y + 0.5, r + 0.05], [1.3, 0.08, 0.06], &wood, false);
    // The steps: they start well out behind and come up to the edge.
    let (steps, rise, run) = (17usize, y / 17.0, 0.27f32);
    let foot = r + 0.25 + steps as f32 * run;
    flight(b, o, [-0.72, -0.02, foot], 0.95, (steps, rise, -run), &wood);
    for s in [-1.24f32, -0.2] {
        bar(b, o, Vec3::new(s, 0.95, foot), Vec3::new(s, y + 0.95, r + 0.3), 0.06, &wood);
        for i in [0usize, 6, 11, 16] {
            let (h, z) = (rise * (i + 1) as f32, foot - run * (i as f32 + 0.5));
            bar(b, o, Vec3::new(s, -0.2, z), Vec3::new(s, h + 0.95, z), 0.07, &wood);
        }
    }
    // The roof, one slope, over everything.
    tilted(b, o, [0.0, roof + 0.12, 0.0], Quat::from_rotation_x(0.12), [r * 2.0 + 0.9, 0.05, r * 2.0 + 1.0], &sheet);
    if !b.shell {
        b.place("weapon_crate", o.at(0.65, y - 0.02, 0.55), o.yaw + PI * 0.5, Some(("Lookout's crate", 5, 3, LootTable::Military, 0.9)), loot);
    }
}

/// A length of tree trunk lying on its side, sawn at both ends. `at` is its middle.
fn trunk(b: &mut Builder, at: Vec3, along: Vec3, r: f32, long: f32) {
    let turn = Quat::from_rotation_arc(Vec3::Y, along);
    let tf = Transform::from_translation(at).with_rotation(turn);
    let round = |r: f32, h: f32| Mesh::from(Cylinder::new(r, h).mesh().resolution(12).build()).with_generated_tangents().expect("cylinders have UVs");
    let (bark, wood) = (b.kit.bark.clone(), b.kit.planks.clone());
    b.piece(&round(r, long), tf, bark, true);
    b.piece(&round(r * 0.9, long + 0.012), tf, wood, false);
}

/// What there is about a campfire that people use: logs to sit on, a pot hung over it on three
/// poles, and wood cut for the night. The side towards the way in is left open.
/// Which way round a fire its logs are, in the fire's own turn: always one facing the way in, and
/// usually one either side. (campworks.rs sits people on them.)
pub fn logs(at: Vec2) -> impl Iterator<Item = f32> {
    let mut dice = StdRng::seed_from_u64((at.x.to_bits() as u64) << 32 ^ at.y.to_bits() as u64 ^ 0x5ea7);
    [0.0f32, PI * 0.5, -PI * 0.5].into_iter().enumerate().filter_map(move |(i, a)| {
        let (gone, a) = (dice.random_bool(0.2), a + dice.random_range(-0.18..0.18));
        (i == 0 || !gone).then_some(a)
    })
}

/// How far a log is from the middle of the fire.
pub const LOG: f32 = 1.78;

pub fn round_the_fire(b: &mut Builder, o: &Spot, ground: &dyn Fn(f32, f32) -> Vec3) {
    if b.shell {
        return;
    }
    let dice = &mut StdRng::seed_from_u64((o.origin.x.to_bits() as u64) << 32 ^ o.origin.z.to_bits() as u64 ^ 0xf1e);
    let wood = timber(b);
    for a in logs(o.origin.xz()) {
        let (x, z) = (a.sin() * LOG, a.cos() * LOG);
        let (r, long) = (dice.random_range(0.17..0.21), dice.random_range(1.15..1.5f32));
        let across = Vec3::new(a.cos(), 0.0, -a.sin()) * long * 0.4;
        let (p, q) = (ground(x - across.x, z - across.z), ground(x + across.x, z + across.z));
        let mid = (p + q) * 0.5 + Vec3::Y * (r - 0.03);
        trunk(b, mid, (q - p).normalize_or(Vec3::X), r, long);
        b.block("log seat", mid, Vec3::new(long * 0.5, r, r), o.yaw + a);
        if dice.random_bool(0.5) {
            // A mug left on it.
            let mut j = crate::household::Joiner::default();
            j.put(Vec3::Y * (r - 0.004), 0.0).left_behind(dice);
            let at = mid + (q - p).normalize_or(Vec3::X) * dice.random_range(-0.4..0.4);
            crate::household::deliver(b, j, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(dice.random_range(0.0..6.0))));
        }
    }
    // Nobody walks through it.
    b.solid(ground(0.0, 0.0) + Vec3::Y * 0.4, Vec3::new(0.5, 0.4, 0.5), o.yaw);
    // The pot.
    if dice.random_bool(0.75) {
        let top = ground(0.0, 0.0) + Vec3::Y * 1.72;
        for i in 0..3 {
            let a = PI / 3.0 + i as f32 * PI * 2.0 / 3.0 + dice.random_range(-0.1..0.1);
            let foot = ground(a.sin() * 0.82, a.cos() * 0.82) - Vec3::Y * 0.06;
            let way = top - foot;
            let tf = Transform::from_translation(foot + way * 0.54).with_rotation(Quat::from_rotation_arc(Vec3::Y, way.normalize()));
            b.board(tf, Vec3::new(0.045, way.length() * 1.08, 0.045), wood.0.clone(), wood.1);
        }
        let iron = b.kit.pipe.clone();
        b.board(Transform::from_translation(top - Vec3::Y * 0.28), Vec3::new(0.014, 0.56, 0.014), iron.clone(), 1.0);
        let pot = lathe(&[(0.0, 0.0), (0.1, 0.012), (0.165, 0.07), (0.18, 0.15), (0.155, 0.235), (0.175, 0.26), (0.165, 0.262), (0.145, 0.235), (0.16, 0.15), (0.0, 0.14)], 18, 1.0);
        b.piece(&pot, Transform::from_translation(top - Vec3::Y * 0.96), iron.clone(), true);
        // Its handle.
        for (s, e) in [(-1.0f32, 0.0f32), (0.0, 1.0)] {
            let at = |u: f32| top + Vec3::new(u * 0.165, -0.55 - u.abs() * 0.16, 0.0);
            let (p, q) = (at(s), at(e));
            b.board(Transform::from_translation((p + q) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::X, (q - p).normalize())), Vec3::new(p.distance(q), 0.012, 0.012), iron.clone(), 1.0);
        }
    }
    // Firewood, cut and heaped to one side of the way in.
    let s = if dice.random_bool(0.5) { 1.0f32 } else { -1.0 };
    let at = ground(s * 1.75, -1.55);
    let along = (o.rot * Vec3::new(s * 0.75, 0.0, 0.66)).normalize();
    let side = along.cross(Vec3::Y);
    for row in 0..3 {
        for k in 0..4 - row {
            let r = 0.062 + dice.random_range(-0.008..0.008);
            let p = at + side * ((k as f32 - (3 - row) as f32 * 0.5) * 0.135) + Vec3::Y * (0.05 + row as f32 * 0.112) + along * dice.random_range(-0.03..0.03);
            trunk(b, p, along, r, dice.random_range(0.38..0.46));
        }
    }
    b.block("firewood", at + Vec3::Y * 0.16, Vec3::new(0.24, 0.16, 0.24), o.yaw);
}

/// How wide and how deep a hut is.
pub const HUT: (f32, f32) = (5.6, 9.0);

/// A table by the door where they eat when it's dry, and their washing down one side under the
/// eaves, between the windows.
fn outside_a_hut(b: &mut Builder, o: &Spot, (w, y): (f32, f32), wood: &Finish) {
    use crate::{household, washing};
    let dice = &mut StdRng::seed_from_u64((o.origin.x.to_bits() as u64) << 32 ^ o.origin.z.to_bits() as u64 ^ 0x4a7);
    let mut j = household::Joiner::default();
    j.put(Vec3::new(1.85, y - 0.2, -0.5), 0.0).table(1.15, household::PINE, dice);
    for (x, z, turn) in [(1.55, -1.12, 0.0f32), (2.72, -0.5, -PI * 0.5)] {
        j.put(Vec3::new(x, y - 0.2, z), turn + dice.random_range(-0.4..0.4)).chair(household::PINE);
    }
    household::deliver(b, j, Transform::from_translation(o.origin).with_rotation(o.rot));
    b.block("table", o.at(1.85, y + 0.17, -0.5), Vec3::new(0.575, 0.37, 0.39), o.yaw);
    let s = if dice.random_bool(0.5) { 1.0f32 } else { -1.0 };
    let (x, up) = (s * (w * 0.5 + 0.36), y + 2.12);
    let (z0, z1) = (2.85f32, 5.95f32);
    for z in [z0, z1] {
        bx(b, o, [s * (w * 0.5 + 0.2), up + 0.02, z], [0.42, 0.05, 0.05], wood, false);
    }
    b.wire(o.at(x, up, z0), o.at(x, up, z1), 0.07);
    let sag = |z: f32| {
        let t = ((z - z0) / (z1 - z0)).clamp(0.0, 1.0);
        0.07 * 4.0 * t * (1.0 - t)
    };
    let mut z = z0 + 0.12;
    loop {
        let what = washing::Wash::any(dice);
        let wide = what.width();
        if z + wide > z1 - 0.1 {
            break;
        }
        let mid = z + wide * 0.5;
        let linen = b.kit.linen[dice.random_range(0..b.kit.linen.len())].clone();
        // (Its own x runs along the wall.)
        let turn = o.rot * Quat::from_rotation_y(-PI * 0.5);
        washing::peg(b, what, o.at(x, up - sag(mid), mid), turn, |by| sag(mid + by) - sag(mid), linen, dice);
        z += wide + dice.random_range(0.06..0.3);
    }
}

/// A long hut, its door in the front: bunks down one side, lockers and a table down the other, and
/// a stove at the end.
pub fn hut(b: &mut Builder, o: &Spot, rng: &mut StdRng, loot: &mut StdRng) {
    let ((w, d), h, t) = (HUT, 2.5f32, 0.14f32);
    let k = b.kit;
    let nth = rng.random_range(0..12usize);
    let clad: Finish = if nth.is_multiple_of(3) { k.sheets[nth % k.sheets.len()].clone() } else { k.cladding[nth % k.cladding.len()].clone() };
    let (wood, tin) = (timber(b), k.sheets[[0, 2][nth % 2] % k.sheets.len()].clone());
    let y = 0.16f32;
    bx(b, o, [0.0, -0.05, d * 0.5], [w, 0.4, d], &wood, true);
    bx(b, o, [0.0, -0.12, -0.35], [1.5, 0.3, 0.5], &wood, true);
    b.floor(Ground::Wood);
    let door = (0.0, 1.05, 0.0, 2.08);
    let look = [(-1.8, 0.8, 1.05, 1.85), (1.8, 0.8, 1.05, 1.85)];
    wall(b, o, [0.0, y, t * 0.5], (w, h, t), &[door, look[0], look[1]], &clad, true);
    wall(b, o, [0.0, y, d - t * 0.5], (w, h, t), &[(0.0, 0.9, 1.05, 1.85)], &clad, true);
    let side = [(-2.3, 1.0, 1.05, 1.85), (2.0, 1.0, 1.05, 1.85)];
    for s in [-1.0f32, 1.0] {
        wall_z(b, o, [s * (w - t) * 0.5, y, d * 0.5], (d - t * 2.0, h, t), &side, &clad, true);
        for q in side {
            b.pane(o.at(s * (w - t) * 0.5, y + 1.45, d * 0.5 + q.0), Vec3::new(0.02, 0.8, 1.0), o.yaw, true);
            for v in [1.02f32, 1.88] {
                bx(b, o, [s * (w * 0.5 + 0.01), y + v, d * 0.5 + q.0], [0.1, 0.07, 1.14], &wood, false);
            }
        }
        for z in [0.04f32, d - 0.04] {
            bx(b, o, [s * (w * 0.5 - 0.03), y + h * 0.5, z], [0.16, h, 0.16], &wood, false);
        }
    }
    for q in look {
        b.pane(o.at(q.0, y + 1.45, t * 0.5), Vec3::new(0.8, 0.8, 0.02), o.yaw, true);
        for v in [1.02f32, 1.88] {
            bx(b, o, [q.0, y + v, -0.01], [0.94, 0.07, 0.1], &wood, false);
        }
    }
    b.pane(o.at(0.0, y + 1.45, d - t * 0.5), Vec3::new(0.9, 0.8, 0.02), o.yaw, true);
    // The door, standing open, and its frame.
    for s in [-1.0f32, 1.0] {
        bx(b, o, [s * 0.57, y + 1.04, 0.05], [0.09, 2.1, 0.2], &wood, false);
    }
    bx(b, o, [0.0, y + 2.12, 0.05], [1.24, 0.09, 0.2], &wood, false);
    bx(b, o, [-1.08, y + 1.02, -0.05], [1.0, 2.02, 0.05], &wood, true);
    // A pitched roof on it, and gables.
    let (pitch, over) = (0.42f32, 0.35f32);
    let (run, rise) = (w * 0.5 + over, w * 0.5 * pitch.tan());
    for s in [-1.0f32, 1.0] {
        let tilt = Quat::from_rotation_z(-s * pitch);
        let at = [s * run * 0.5, y + h + rise - run * 0.5 * pitch.tan() + 0.05, d * 0.5];
        tilted(b, o, at, tilt * Quat::from_rotation_y(PI * 0.5), [d + over * 2.0, 0.05, run / pitch.cos()], &tin);
    }
    bx(b, o, [0.0, y + h + rise + 0.07, d * 0.5], [0.3, 0.07, d + over * 2.0], &plain(&k.pipe), false);
    let gable = crate::street::gable_mesh(w, rise + 0.02, t, clad.1);
    for z in [t * 0.5, d - t * 0.5] {
        b.piece(&gable, Transform::from_translation(o.at(0.0, y + h - 0.01, z)).with_rotation(o.rot * Quat::from_rotation_y(PI * 0.5)), clad.0.clone(), true);
    }
    b.solid(o.at(0.0, y + h + 0.15, d * 0.5), Vec3::new(w * 0.5, 0.12, d * 0.5), o.yaw);
    // The stove's pipe, up through the roof.
    let (sx, sz) = (w * 0.5 - 0.75, d - 1.0);
    let iron = plain(&k.steel[3]);
    turned(b, o, [sx, y + 0.9, sz], &[(0.08, 0.0), (0.08, 3.1), (0.17, 3.12), (0.0, 3.32)], 10, &iron, None);
    if b.shell {
        bx(b, o, [0.0, y + h * 0.5, d * 0.5], [w - 0.5, h - 0.2, d - 0.5], &plain(&k.dark_room), false);
        return;
    }
    outside_a_hut(b, o, (w, y), &wood);
    b.inside = true;
    b.room(Transform::from_translation(o.at(0.0, 1.5, d * 0.5)).with_rotation(o.rot).with_scale(Vec3::new(w - 0.3, h + rise + 0.6, d - 0.3)));
    for i in 0..5 {
        let z = 0.5 + i as f32 * (d - 1.0) / 4.0;
        bx(b, o, [0.0, y + h - 0.08, z], [w - 0.3, 0.16, 0.11], &wood, false);
    }
    turned(b, o, [sx, y, sz], &[(0.24, 0.0), (0.26, 0.12), (0.3, 0.2), (0.3, 0.78), (0.2, 0.92), (0.0, 0.94)], 16, &iron, Some((0.32, 0.94)));
    // Bunks down the left, two high at the far end.
    for i in 0..3 {
        let z = 1.35 + i as f32 * 2.7;
        let at = [-(w * 0.5 - t - 1.05), y, z];
        bed(b, o, at, -1.0, true, rng);
        if i > 0 {
            bed(b, o, [at[0], y + 1.12, z], -1.0, true, rng);
            for (dx, dz) in [(-1.0f32, -0.43f32), (-1.0, 0.43), (1.0, -0.43), (1.0, 0.43)] {
                bx(b, o, [at[0] + dx, y + 0.75, z + dz], [0.05, 1.5, 0.05], &plain(&k.frame), false);
            }
        }
        if i < 2 {
            b.place(if i == 0 { "stash" } else { "suitcase" }, o.at(-(w * 0.5 - 0.65), y, z + 1.35), o.yaw + PI * 0.5, Some(("Kit box", 5, 3, LootTable::Stash, 0.9)), loot);
        }
    }
    // Lockers, a rack of guns' crate and somewhere to eat down the right.
    let x = w * 0.5 - t;
    for i in 0..2 {
        b.place("cupboard", o.at(x - 0.3, y, 1.1 + i as f32 * 1.15), o.yaw - PI * 0.5, Some(("Locker", 4, 4, LootTable::Locker, 0.8)), loot);
    }
    b.place("weapon_crate", o.at(x - 0.45, y, 3.9), o.yaw - PI * 0.5, Some(("Gun crate", 6, 4, LootTable::Military, 0.9)), loot);
    let table = o.at(x - 0.7, y, 5.9);
    b.place("drawers", table, o.yaw - PI * 0.5, Some(("Drawers", 4, 3, LootTable::Office, 0.75)), loot);
    b.on_top("drawers", table, o.yaw - PI * 0.5, LootTable::OnBunk);
    if rng.random_bool(0.6) {
        b.notice(o.at(x - 0.012, y + 1.6, 3.2), o.rot * Quat::from_rotation_y(-PI * 0.5), Vec2::new(0.5, 0.75), nth);
    }
    b.inside = false;
}
