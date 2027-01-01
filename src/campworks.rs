//! What goes on in a faction's camp. Nobody puts tents up in a field and stands about: soldiers have
//! a range, an armourer and a table with a map on it; raiders have what they've stripped, and a cage
//! for whoever they stripped it from; growers have beds dug and a kitchen; hunters have hides
//! stretched and meat on the smoke. Each of those is a piece here, laid out by `region.rs`.

use crate::{
    household::{self, Joiner, PINE},
    items::LootTable,
    landmarks::{Finish, bar, bx, lathe, plain, tilted, turned},
    mason::Builder,
    town::Spot,
};
use bevy::prelude::*;
use rand::{Rng, rngs::StdRng};
use std::f32::consts::{PI, TAU};

/// Who a camp belongs to, by how they live.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trade {
    Soldiers,
    Raiders,
    Growers,
    Hunters,
}

impl Trade {
    pub fn of(seed: u64) -> Self {
        [Trade::Soldiers, Trade::Raiders, Trade::Growers, Trade::Hunters][(seed / 7 % 4) as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Works {
    /// A table with a map on it under canvas, a wireless, and a board of notices.
    Ops,
    /// Somewhere to shoot: a bench, and boards at the far end with a bank behind them.
    Range { len: f32 },
    /// A lean-to over a workbench.
    Armourer,
    /// The hut nobody wants to sleep next to.
    Latrine,
    /// Bars, a bucket and a blanket.
    Cage,
    /// Doors, tyres, drums and pipe, in a heap by kind.
    Scrap,
    /// Dug beds in rows, sticks for the beans, and something in a hat to keep the crows off.
    Garden { w: f32, d: f32 },
    /// A long table under a roof, a range made from a drum, and the stores.
    Cookhouse,
    /// Hides stretched on frames, and strips of meat over a slow fire.
    Racks,
    /// Sharpened stakes, leaning out, in the way of anything that'd come at a run.
    Stakes { len: f32 },
}

impl Works {
    /// Half as wide as it is, and where it starts and stops from its front.
    pub fn floor(self) -> (f32, f32, f32) {
        match self {
            Works::Ops => (2.3, -0.1, 3.5),
            Works::Range { len } => (1.5, -0.6, len),
            Works::Armourer => (1.4, -0.2, 2.0),
            Works::Latrine => (0.7, -0.75, 1.35),
            Works::Cage => (1.35, -0.1, 2.6),
            Works::Scrap => (2.4, 0.0, 3.2),
            Works::Garden { w, d } => (w * 0.5, 0.0, d),
            Works::Cookhouse => (2.9, -0.1, 3.9),
            Works::Racks => (2.4, 0.0, 2.8),
            Works::Stakes { len } => (len * 0.5, -0.9, 0.6),
        }
    }
}

/// What somebody does when they've got to where they do it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Act {
    /// On a log by the fire, gun across their knees.
    #[default]
    Sit,
    /// Hands out to it.
    Warm,
    /// Something on a bench or a table in front of them.
    Work,
    /// Stirring what's on the stove.
    Cook,
    /// Gun in hand, looking out.
    Guard,
    /// Down on one knee with a hammer, putting something up (settle.rs).
    Build,
}

/// Somewhere to be in a camp: where to stand, which way to face, and what for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Post {
    pub at: Vec2,
    pub yaw: f32,
    pub act: Act,
}

/// The posts at a fire: sat on each of its logs, and stood warming their hands in the gaps.
fn by_fire(at: Vec2) -> Vec<Post> {
    let mut all: Vec<Post> = crate::outposts::logs(at)
        .map(|a| Post { at: Vec2::new(a.sin(), a.cos()) * (crate::outposts::LOG - 0.50), yaw: a, act: Act::Sit })
        .collect();
    all.extend([PI * 0.25, -PI * 0.25, PI].map(|a| Post { at: Vec2::new(a.sin(), a.cos()) * 1.38, yaw: a, act: Act::Warm }));
    all
}

/// Where people can be at a place in a camp, in the world.
pub fn posts(site: &crate::region::Site) -> Vec<Post> {
    use crate::region::Build;
    // (Facing away from the front of a place is a half turn.)
    let one = |x: f32, z: f32, yaw: f32, act| vec![Post { at: Vec2::new(x, z), yaw, act }];
    let mut all = match site.build {
        Build::Fire => by_fire(site.at),
        Build::Gateway { .. } => one(1.35, 1.7, 0.0, Act::Guard).into_iter().chain(one(-1.35, 1.7, 0.0, Act::Guard)).collect(),
        Build::Life(Works::Ops) => one(0.35, 0.62, PI, Act::Work),
        Build::Life(Works::Armourer) => one(0.1, 0.72, PI, Act::Work),
        Build::Life(Works::Cookhouse) => one(1.5, 2.28, PI, Act::Cook),
        Build::Life(Works::Range { .. }) => one(0.3, -0.75, PI, Act::Guard),
        Build::Life(Works::Cage) => one(-0.6, -0.8, 0.0, Act::Guard),
        _ => vec![],
    };
    let turn = Quat::from_rotation_y(site.yaw);
    for p in &mut all {
        p.at = site.at + (turn * Vec3::new(p.at.x, 0.0, p.at.y)).xz();
        p.yaw += site.yaw;
    }
    all
}

/// The floor of a watchtower standing within `reach` of `at`, and which way it looks.
pub fn lookout(at: Vec2, reach: f32) -> Option<(Vec2, f32)> {
    crate::region::REGION.sites_near(at).find(|s| matches!(s.build, crate::region::Build::Watchtower) && s.at.distance(at) < reach).map(|s| (s.at - (Quat::from_rotation_y(s.yaw) * Vec3::Z).xz() * 0.55, s.yaw))
}

/// How high that floor is above the ground.
pub const LOOKOUT: f32 = 4.33;

pub(crate) fn timber(b: &Builder) -> Finish {
    (b.kit.boards.clone(), 1.8)
}

fn canvas(b: &Builder) -> Finish {
    (b.kit.sacking.clone(), 0.7)
}

/// A pole cut from a sapling, from one point to another in the spot's own space.
fn pole(b: &mut Builder, o: &Spot, from: Vec3, to: Vec3, r: f32) {
    let way = to - from;
    let long = way.length();
    let mesh = lathe(&[(0.0, 0.0), (r, 0.0), (r * 0.86, long), (0.0, long)], 7, 0.6);
    let bark = b.kit.bark.clone();
    b.piece(&mesh, Transform::from_translation(o.at(from.x, from.y, from.z)).with_rotation(o.rot * Quat::from_rotation_arc(Vec3::Y, way / long)), bark, true);
}

/// Canvas stretched over a ridge between poles: `w` across, `d` deep, from `eave` up to `top`.
pub(crate) fn fly(b: &mut Builder, o: &Spot, (w, d): (f32, f32), eave: f32, top: f32) {
    let cloth: Finish = (b.kit.sacking.clone(), 2.1);
    for z in [0.12f32, d - 0.12] {
        pole(b, o, Vec3::new(0.0, -0.9, z), Vec3::new(0.0, top + 0.06, z), 0.05);
        b.pillar(o.at(0.0, 0.0, z), 0.06, top);
        for s in [-1.0f32, 1.0] {
            let x = s * (w * 0.5 - 0.06);
            pole(b, o, Vec3::new(x, -0.9, z), Vec3::new(x, eave + 0.02, z), 0.042);
            b.pillar(o.at(x, 0.0, z), 0.05, eave);
            // A rope to a peg, out past the corner.
            let out = if z < d * 0.5 { -0.95 } else { 0.95 };
            b.wire(o.at(x, eave, z), o.at(x + s * 0.35, 0.0, z + out), 0.0);
        }
    }
    pole(b, o, Vec3::new(0.0, top, -0.1), Vec3::new(0.0, top, d + 0.1), 0.04);
    let (run, rise) = (w * 0.5 + 0.12, top - eave);
    let slope = (rise / run).atan();
    // Three lengths a side, each hanging a little lower than the last where it's not held up.
    for s in [-1.0f32, 1.0] {
        for i in 0..3 {
            let (u0, u1) = (i as f32 / 3.0, (i + 1) as f32 / 3.0);
            let dip = |u: f32| 0.10 * 4.0 * u * (1.0 - u);
            let (y0, y1) = (top + 0.04 - rise * u0 - dip(u0), top + 0.04 - rise * u1 - dip(u1));
            let (x0, x1) = (run * u0, run * u1);
            let a = ((y0 - y1) / (x1 - x0)).atan();
            let long = (x1 - x0).hypot(y0 - y1);
            tilted(b, o, [s * (x0 + x1) * 0.5, (y0 + y1) * 0.5, d * 0.5], Quat::from_rotation_z(-s * a), [long + 0.02, 0.012, d + 0.3], &cloth);
        }
    }
    let _ = slope;
}

/// Planks for a floor, laid on the ground.
pub(crate) fn duckboard(b: &mut Builder, o: &Spot, (x0, x1): (f32, f32), (z0, z1): (f32, f32), rng: &mut StdRng) {
    let wood = timber(b);
    let n = ((z1 - z0) / 0.22).round().max(1.0) as usize;
    for i in 0..n {
        let z = z0 + (i as f32 + 0.5) * (z1 - z0) / n as f32;
        tilted(b, o, [(x0 + x1) * 0.5, 0.045, z], Quat::from_rotation_y(rng.random_range(-0.012..0.012)), [x1 - x0, 0.035, 0.18], &wood);
    }
}

pub fn build(b: &mut Builder, o: &Spot, what: Works, rng: &mut StdRng, loot: &mut StdRng) {
    match what {
        Works::Ops => ops(b, o, rng, loot),
        Works::Range { len } => range(b, o, len, rng, loot),
        Works::Armourer => armourer(b, o, rng, loot),
        Works::Latrine => latrine(b, o, rng),
        Works::Cage => cage(b, o, rng, loot),
        Works::Scrap => scrap(b, o, rng, loot),
        Works::Garden { w, d } => garden(b, o, w, d, rng),
        Works::Cookhouse => cookhouse(b, o, rng, loot),
        Works::Racks => racks(b, o, rng),
        Works::Stakes { len } => stakes(b, o, len, rng),
    }
}

fn ops(b: &mut Builder, o: &Spot, rng: &mut StdRng, loot: &mut StdRng) {
    fly(b, o, (4.4, 3.4), 1.95, 2.65);
    if b.shell {
        return;
    }
    duckboard(b, o, (-1.7, 1.7), (0.3, 3.1), rng);
    let wood = timber(b);
    // Trestles, boards across them, and the map pinned down with whatever was to hand.
    for s in [-1.0f32, 1.0] {
        for z in [1.2f32, 2.0] {
            bar(b, o, Vec3::new(s * 0.72, 0.06, z - 0.22), Vec3::new(s * 0.72, 0.78, z), 0.05, &wood);
            bar(b, o, Vec3::new(s * 0.72, 0.06, z + 0.22), Vec3::new(s * 0.72, 0.78, z), 0.05, &wood);
        }
    }
    for i in 0..5 {
        bx(b, o, [0.0, 0.81, 1.16 + i as f32 * 0.22], [2.0, 0.035, 0.21], &wood, false);
    }
    b.block("table", o.at(0.0, 0.41, 1.6), Vec3::new(1.0, 0.41, 0.55), o.yaw);
    // (Curling a little at the edges, where it's been folded.)
    let map = crate::market::cloth(12, 8, Vec2::ONE, false, |u, v| {
        let (x, z) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
        Vec3::new(x * 0.56, 0.004 + 0.010 * (x * z).abs().powi(3) + 0.003 * (u * TAU * 2.0).sin().abs(), z * 0.385)
    });
    let paper = b.kit.wares[MAP].clone();
    b.piece(&map, Transform::from_translation(o.at(0.1, 0.830, 1.6)).with_rotation(o.rot * Quat::from_rotation_y(0.05)), paper, false);
    let mut j = Joiner::default();
    j.put(Vec3::new(-0.72, 0.83, 1.35), 0.3).left_behind(rng);
    j.put(Vec3::new(0.82, 0.83, 1.95), 1.9).left_behind(rng);
    j.put(Vec3::new(-0.45, 0.06, 0.72), 0.2).chair(PINE);
    j.put(Vec3::new(0.65, 0.06, 2.62), PI - 0.3).chair(PINE);
    household::deliver(b, j, Transform::from_translation(o.origin).with_rotation(o.rot));
    // The board of orders along the back.
    for s in [-1.0f32, 1.0] {
        bar(b, o, Vec3::new(s * 0.75, -0.2, 3.18), Vec3::new(s * 0.75, 1.85, 3.18), 0.05, &wood);
    }
    bx(b, o, [0.0, 1.35, 3.16], [1.6, 0.9, 0.03], &wood, false);
    for (x, w, h) in [(-0.45f32, 0.42f32, 0.6f32), (0.08, 0.4, 0.56), (0.55, 0.36, 0.5)] {
        b.notice(o.at(x, 1.36 + rng.random_range(-0.06..0.06), 3.14), o.rot * Quat::from_rotation_y(PI) * Quat::from_rotation_z(rng.random_range(-0.05..0.05)), Vec2::new(w, h), rng.random_range(0..12));
    }
    let i = b.place("weapon_crate", o.at(-1.75, 0.0, 2.3), o.yaw + PI * 0.5, Some(("Officer's trunk", 6, 4, LootTable::Military, 0.9)), loot);
    if rng.random_bool(0.5) {
        b.lock(i, crate::locks::Lock::Crate);
    }
}

fn range(b: &mut Builder, o: &Spot, len: f32, rng: &mut StdRng, loot: &mut StdRng) {
    let (wood, sack) = (timber(b), canvas(b));
    // Earth in bags, banked up at the end and round the sides of it.
    for (z, deep, high) in [(len - 0.35, 0.7f32, 0.8f32), (len - 0.25, 0.5, 1.55), (len - 0.2, 0.38, 2.1)] {
        bx(b, o, [0.0, high * 0.5 - 0.1, z], [3.0, high, deep], &sack, false);
    }
    b.solid(o.at(0.0, 1.0, len - 0.35), Vec3::new(1.5, 1.05, 0.35), o.yaw);
    if b.shell {
        return;
    }
    // The boards: a man's shape in planks, shot to bits.
    for (i, x) in [-0.85f32, 0.05, 0.92].into_iter().enumerate() {
        let z = len - 1.05 - 0.25 * (i % 2) as f32;
        let lean = Quat::from_rotation_z(rng.random_range(-0.07..0.07));
        bar(b, o, Vec3::new(x, -0.3, z), Vec3::new(x, 1.5, z), 0.055, &wood);
        tilted(b, o, [x, 1.12, z - 0.045], lean, [0.46, 0.72, 0.03], &wood);
        tilted(b, o, [x, 1.62, z - 0.045], lean, [0.22, 0.27, 0.03], &wood);
        b.solid(o.at(x, 0.9, z), Vec3::new(0.23, 0.9, 0.05), o.yaw);
        b.notice(o.at(x, 1.16, z - 0.066), o.rot * Quat::from_rotation_y(PI) * lean, Vec2::new(0.3, 0.42), i);
    }
    // The bench, bags to rest on, and rails so nobody wanders in front.
    for i in 0..3 {
        bx(b, o, [0.0, 0.86, -0.25 + i as f32 * 0.2], [2.5, 0.04, 0.19], &wood, false);
    }
    for s in [-1.0f32, 1.0] {
        for z in [-0.25f32, 0.15] {
            bx(b, o, [s * 1.1, 0.42, z], [0.08, 0.86, 0.08], &wood, false);
        }
        for z in [len * 0.3, len * 0.62] {
            bar(b, o, Vec3::new(s * 1.42, -0.2, z), Vec3::new(s * 1.42, 0.8, z), 0.06, &wood);
        }
        bar(b, o, Vec3::new(s * 1.42, 0.74, 0.3), Vec3::new(s * 1.42, 0.74, len * 0.66), 0.05, &wood);
    }
    b.block("bench", o.at(0.0, 0.44, -0.05), Vec3::new(1.25, 0.44, 0.3), o.yaw);
    let bag = crate::carpentry::sandbag_mesh(Vec3::new(0.5, 0.17, 0.28), 3, 8, 10);
    for x in [-0.55f32, 0.5] {
        b.piece(&bag, Transform::from_translation(o.at(x, 0.96, 0.02)).with_rotation(o.rot * Quat::from_rotation_y(rng.random_range(-0.2..0.2))), sack.0.clone(), true);
    }
    b.place("box", o.at(1.0, 0.0, 0.85), o.yaw + 0.2, Some(("Range box", 3, 2, LootTable::Military, 0.6)), loot);
}

fn armourer(b: &mut Builder, o: &Spot, rng: &mut StdRng, loot: &mut StdRng) {
    let (wood, sheet) = (timber(b), b.kit.sheets[rng.random_range(0..b.kit.sheets.len())].clone());
    // Boards at the back and one side, a tin roof down to the back.
    for (x, z, h) in [(-1.25f32, 0.0f32, 2.35f32), (1.25, 0.0, 2.35), (-1.25, 1.85, 2.0), (1.25, 1.85, 2.0)] {
        bx(b, o, [x, h * 0.5 - 0.15, z], [0.1, h + 0.3, 0.1], &wood, true);
    }
    for i in 0..9 {
        bx(b, o, [0.0, 0.12 + i as f32 * 0.212, 1.9], [2.6, 0.2, 0.025], &wood, false);
    }
    b.solid(o.at(0.0, 1.0, 1.9), Vec3::new(1.3, 1.0, 0.05), o.yaw);
    tilted(b, o, [0.0, 2.24, 0.88], Quat::from_rotation_x(0.185), [3.0, 0.045, 2.5], &sheet);
    if b.shell {
        return;
    }
    duckboard(b, o, (-1.15, 1.15), (0.1, 1.8), rng);
    let mut j = Joiner::default();
    j.put(Vec3::new(0.0, 0.06, 1.82), PI).workbench(rng);
    household::deliver(b, j, Transform::from_translation(o.origin).with_rotation(o.rot));
    b.block("workbench", o.at(0.0, 0.47, 1.5), Vec3::new(0.9, 0.47, 0.33), o.yaw);
    b.place("weapon_crate", o.at(-0.98, 0.06, 0.55), o.yaw + PI * 0.5, Some(("Armourer's crate", 6, 4, LootTable::Military, 0.9)), loot);
    b.on_top("weapon_crate", o.at(-0.98, 0.06, 0.55), o.yaw + PI * 0.5, LootTable::OnBench);
    b.place("toolbox", o.at(0.95, 0.06, 0.5), o.yaw - 0.4, Some(("Toolbox", 3, 2, LootTable::Tools, 0.6)), loot);
}

fn latrine(b: &mut Builder, o: &Spot, rng: &mut StdRng) {
    let (wood, sheet) = (timber(b), b.kit.sheets[0].clone());
    let (w, d) = (1.1f32, 1.2f32);
    for s in [-1.0f32, 1.0] {
        for i in 0..5 {
            tilted(b, o, [s * w * 0.5, 1.0 + rng.random_range(-0.03..0.03), 0.12 + i as f32 * 0.24], Quat::IDENTITY, [0.03, 2.05, 0.23], &wood);
        }
        b.solid(o.at(s * w * 0.5, 1.0, d * 0.5), Vec3::new(0.03, 1.0, d * 0.5), o.yaw);
    }
    for i in 0..5 {
        tilted(b, o, [-0.44 + i as f32 * 0.22, 1.0, d], Quat::from_rotation_z(rng.random_range(-0.01..0.01)), [0.21, 2.0, 0.03], &wood);
    }
    b.solid(o.at(0.0, 1.0, d), Vec3::new(w * 0.5, 1.0, 0.03), o.yaw);
    tilted(b, o, [0.0, 2.1, d * 0.5], Quat::from_rotation_x(0.12), [w + 0.3, 0.04, d + 0.4], &sheet);
    if b.shell {
        return;
    }
    // The seat, and the door hanging open on one hinge.
    bx(b, o, [0.0, 0.22, d - 0.28], [w, 0.44, 0.5], &wood, true);
    let dark = plain(&b.kit.dark_room);
    turned(b, o, [0.0, 0.441, d - 0.28], &[(0.0, 0.0), (0.13, 0.0), (0.13, 0.004), (0.0, 0.004)], 16, &dark, None);
    let turn = Quat::from_rotation_y(rng.random_range(0.9..1.3));
    tilted(b, o, [-w * 0.5 + (turn * Vec3::X).x * w * 0.48, 0.98, (turn * Vec3::X).z * w * 0.48], turn * Quat::from_rotation_z(-0.03), [w * 0.94, 1.86, 0.03], &wood);
    let mut j = Joiner::default();
    j.put(Vec3::new(0.32, 0.0, 0.34), 0.0).bucket();
    household::deliver(b, j, Transform::from_translation(o.origin).with_rotation(o.rot));
}

fn cage(b: &mut Builder, o: &Spot, rng: &mut StdRng, loot: &mut StdRng) {
    let (steel, wood) = (plain(&b.kit.frame), timber(b));
    let (w, d, h) = (1.25f32, 2.5f32, 2.05f32);
    let rails = |b: &mut Builder, p: Vec3, q: Vec3| {
        for y in [0.12f32, 1.05, h] {
            bar(b, o, p.with_y(y), q.with_y(y), 0.05, &steel);
        }
        let n = if b.shell { 5 } else { ((q - p).length() / 0.13) as usize };
        for i in 0..=n {
            let at = p.lerp(q, i as f32 / n as f32);
            bar(b, o, at.with_y(0.0), at.with_y(h), 0.022, &steel);
        }
        let mid = (p + q) * 0.5;
        let half = ((q - p).abs() * 0.5).max(Vec3::splat(0.03));
        b.solid(o.at(mid.x, h * 0.5, mid.z), Vec3::new(half.x, h * 0.5, half.z), o.yaw);
    };
    rails(b, Vec3::new(-w, 0.0, 0.0), Vec3::new(-w, 0.0, d));
    rails(b, Vec3::new(w, 0.0, 0.0), Vec3::new(w, 0.0, d));
    rails(b, Vec3::new(-w, 0.0, d), Vec3::new(w, 0.0, d));
    rails(b, Vec3::new(-w, 0.0, 0.0), Vec3::new(-0.05, 0.0, 0.0));
    // Its gate, swung open: whoever was in it has gone, one way or the other.
    let hinge = Vec3::new(w, 0.0, 0.0);
    let swing = Quat::from_rotation_y(rng.random_range(1.9..2.4)) * Vec3::X * 1.2;
    for y in [0.14f32, 1.05, h - 0.03] {
        bar(b, o, hinge.with_y(y), (hinge + swing).with_y(y), 0.04, &steel);
    }
    for i in 0..=9 {
        let at = hinge + swing * (i as f32 / 9.0);
        bar(b, o, at.with_y(0.1), at.with_y(h), 0.02, &steel);
    }
    let sheet = b.kit.sheets[1 % b.kit.sheets.len()].clone();
    tilted(b, o, [0.0, h + 0.07, d * 0.5], Quat::from_rotation_z(0.05), [w * 2.0 + 0.35, 0.04, d + 0.3], &sheet);
    if b.shell {
        return;
    }
    // A pallet to lie on, a blanket, a bucket, and what was in their pockets.
    for i in 0..5 {
        bx(b, o, [-0.62, 0.1, 0.65 + i as f32 * 0.38], [0.85, 0.03, 0.3], &wood, false);
    }
    let mut j = Joiner::default();
    j.put(Vec3::new(0.85, 0.0, 2.15), 0.0).bucket();
    household::deliver(b, j, Transform::from_translation(o.origin).with_rotation(o.rot));
    let cloth: Finish = (b.kit.linen[rng.random_range(0..b.kit.linen.len())].clone(), 1.0);
    tilted(b, o, [-0.62, 0.14, 1.55], Quat::from_rotation_y(0.12), [0.78, 0.05, 1.0], &cloth);
    b.place("suitcase", o.at(0.7, 0.0, 0.6), o.yaw + 0.8, Some(("Somebody's things", 4, 3, LootTable::Suitcase, 0.6)), loot);
}

fn scrap(b: &mut Builder, o: &Spot, rng: &mut StdRng, loot: &mut StdRng) {
    let steel = plain(&b.kit.frame);
    // Sheets and doors on edge against a rail.
    for s in [-1.0f32, 1.0] {
        bar(b, o, Vec3::new(s * 2.1, -0.3, 2.9), Vec3::new(s * 2.1, 1.35, 2.9), 0.08, &steel);
    }
    bar(b, o, Vec3::new(-2.15, 1.25, 2.9), Vec3::new(2.15, 1.25, 2.9), 0.06, &steel);
    for i in 0..7 {
        let of: Finish = if i % 3 == 1 { plain(&b.kit.steel[rng.random_range(0..b.kit.steel.len())]) } else { b.kit.sheets[rng.random_range(0..b.kit.sheets.len())].clone() };
        let (w, h) = if i % 3 == 1 { (0.85, 1.95) } else { (rng.random_range(0.8..1.2f32), rng.random_range(1.4..2.1f32)) };
        let lean = 0.32 + 0.03 * i as f32;
        tilted(b, o, [-1.6 + i as f32 * 0.52, h * 0.5 * lean.cos(), 2.84 - h * 0.5 * lean.sin() - i as f32 * 0.02], Quat::from_rotation_x(lean) * Quat::from_rotation_z(rng.random_range(-0.06..0.06)), [w, h, 0.035], &of);
    }
    b.solid(o.at(0.0, 0.8, 2.55), Vec3::new(2.1, 0.8, 0.35), o.yaw);
    if b.shell {
        return;
    }
    // Pipe in a stack, tyres in another, and drums.
    for row in 0..3 {
        for k in 0..5 - row {
            let (y, z) = (0.05 + row as f32 * 0.085, 1.35 + (k as f32 + row as f32 * 0.5) * 0.1);
            let from = Vec3::new(-2.2 + rng.random_range(-0.1..0.1), y, z);
            bar(b, o, from, from + Vec3::X * rng.random_range(2.0..2.5), 0.075, &steel);
        }
    }
    b.block("pipe", o.at(-1.0, 0.15, 1.55), Vec3::new(1.2, 0.15, 0.27), o.yaw);
    for i in 0..5 {
        b.decor("tyre", o.at(1.75 + rng.random_range(-0.05..0.05), 0.08 + 0.17 * i as f32, 0.75 + rng.random_range(-0.05..0.05)), Quat::from_rotation_y(rng.random_range(0.0..TAU)), 1.0);
    }
    b.block("tyres", o.at(1.75, 0.45, 0.75), Vec3::new(0.32, 0.45, 0.32), o.yaw);
    b.place("barrel", o.at(-1.9, 0.0, 0.55), rng.random_range(0.0..TAU), None, loot);
    b.place("barrel", o.at(-1.22, 0.0, 0.42), rng.random_range(0.0..TAU), None, loot);
    b.place("tool_chest", o.at(0.25, 0.0, 0.5), o.yaw + rng.random_range(-0.2..0.2), Some(("Stripped parts", 5, 3, LootTable::Industrial, 0.7)), loot);
}

/// Where dug earth and leaves are among `Kit::wares`.
const SOIL: usize = 11;
const LEAVES: usize = 12;
const MAP: usize = 15;

/// What's in a bed.
#[derive(Clone, Copy, PartialEq)]
enum Crop {
    Cabbage,
    Potato,
    Onion,
    Bean,
}

impl Crop {
    fn leaf(self) -> usize {
        LEAVES + match self {
            Crop::Cabbage => 0,
            Crop::Potato | Crop::Bean => 1,
            Crop::Onion => 2,
        }
    }
}

/// One leaf: out from `from` at `turn`, starting `rise` radians up and dropping by `sag` as it goes,
/// `long` by `wide`, with its sides folded up by `fold`.
fn leaf(from: Vec3, turn: f32, rise: f32, sag: f32, long: f32, wide: f32, fold: f32) -> Mesh {
    let (steps, out) = (3, Vec3::new(turn.sin(), 0.0, turn.cos()));
    let side = Vec3::Y.cross(out);
    crate::market::cloth(steps, 2, Vec2::ONE, false, |u, v| {
        let (mut p, n) = (from, (u * 12.0) as usize);
        for i in 0..=n {
            let step = if i == n { u - n as f32 / 12.0 } else { 1.0 / 12.0 };
            let a = rise - sag * i as f32 / 12.0;
            p += (out * a.cos() + Vec3::Y * a.sin()) * long * step;
        }
        // Widest past the middle, and never quite to nothing.
        let w = wide * 0.5 * (0.16 + 0.84 * (u.powf(0.8) * PI).sin().max(0.0));
        let s = v * 2.0 - 1.0;
        p + side * s * w + Vec3::Y * s.abs() * w * fold
    })
}

/// A whole plant, standing on the ground.
fn plant(crop: Crop, rng: &mut StdRng) -> Mesh {
    let mut leaves = Vec::new();
    let mut spin = rng.random_range(0.0..TAU);
    match crop {
        Crop::Cabbage => {
            for (n, rise, sag, long, wide) in [(6, 0.35, 0.75, 0.21, 0.20), (5, 0.95, 0.35, 0.17, 0.18), (4, 1.45, -0.55, 0.14, 0.16), (3, 1.7, -0.9, 0.12, 0.13)] {
                for _ in 0..n {
                    spin += TAU / n as f32 + rng.random_range(-0.15..0.15);
                    leaves.push(leaf(Vec3::Y * 0.015, spin, rise + rng.random_range(-0.1..0.1), sag, long * rng.random_range(0.88..1.1), wide, 0.35));
                }
                spin += 0.5;
            }
        }
        Crop::Potato => {
            for i in 0..18 {
                // Up a few stalks, the young ones at the top.
                let up = i as f32 / 18.0;
                spin += 2.4;
                let from = Vec3::new(spin.sin() * 0.05 * up, 0.03 + 0.24 * up, spin.cos() * 0.05 * up);
                leaves.push(leaf(from, spin, rng.random_range(0.35..0.75), 1.0, rng.random_range(0.13..0.20) * (1.15 - 0.5 * up), 0.085, 0.25));
            }
        }
        Crop::Onion => {
            for _ in 0..7 {
                spin += 2.4;
                leaves.push(leaf(Vec3::ZERO, spin, rng.random_range(1.15..1.5), rng.random_range(0.3..1.3), rng.random_range(0.26..0.40), 0.022, 0.9));
            }
        }
        Crop::Bean => {
            for i in 0..5 {
                spin += 2.4;
                leaves.push(leaf(Vec3::Y * (i as f32 - 2.0) * 0.07, spin, 0.5, 1.1, rng.random_range(0.09..0.14), 0.085, 0.15));
            }
        }
    }
    let mut all = leaves.pop().unwrap();
    for l in &leaves {
        all.merge(l).unwrap();
    }
    all
}

fn garden(b: &mut Builder, o: &Spot, w: f32, d: f32, rng: &mut StdRng) {
    let (wood, sack) = (timber(b), canvas(b));
    let soil: Finish = (b.kit.wares[SOIL].clone(), 1.6);
    let grown = [Crop::Cabbage, Crop::Potato, Crop::Onion, Crop::Bean].map(|c| (c, b.kit.wares[c.leaf()].clone(), std::array::from_fn::<Mesh, 3, _>(|_| plant(c, rng))));
    // Beds with a path between each, boarded round.
    let n = (w / 1.75).floor().max(1.0) as usize;
    let step = w / n as f32;
    for i in 0..n {
        let x = (i as f32 + 0.5) * step - w * 0.5;
        let (half, z0, z1) = (step * 0.5 - 0.3, 0.45f32, d - 0.45);
        bx(b, o, [x, 0.08, (z0 + z1) * 0.5], [half * 2.0, 0.22, z1 - z0], &soil, false);
        for s in [-1.0f32, 1.0] {
            bx(b, o, [x + s * half, 0.1, (z0 + z1) * 0.5], [0.04, 0.27, z1 - z0], &wood, false);
        }
        for z in [z0, z1] {
            bx(b, o, [x, 0.1, z], [half * 2.0 + 0.04, 0.27, 0.04], &wood, false);
        }
        b.solid(o.at(x, 0.1, (z0 + z1) * 0.5), Vec3::new(half, 0.12, (z1 - z0) * 0.5), o.yaw);
        if b.shell {
            continue;
        }
        if i % 3 == 1 {
            // Beans up sticks, tied at the top.
            let rows = ((z1 - z0) / 0.75) as usize;
            for k in 0..rows {
                let z = z0 + 0.4 + k as f32 * 0.75;
                for s in [-1.0f32, 1.0] {
                    pole(b, o, Vec3::new(x + s * half * 0.75, 0.1, z), Vec3::new(x - s * 0.06, 1.75, z + rng.random_range(-0.03..0.03)), 0.012);
                }
                for y in 0..10 {
                    let (_, mat, looks) = &grown[3];
                    let s = if y % 2 == 0 { 1.0 } else { -1.0 };
                    let up = 0.24 + (y / 2) as f32 * 0.33 + rng.random_range(-0.06..0.06);
                    b.piece(&looks[y % 3], Transform::from_translation(o.at(x + s * half * 0.75 * (1.0 - up / 1.8), up, z)).with_rotation(Quat::from_rotation_y(rng.random_range(0.0..TAU))).with_scale(Vec3::splat(rng.random_range(1.0..1.5))), mat.clone(), true);
                }
            }
            bar(b, o, Vec3::new(x, 1.7, z0 + 0.3), Vec3::new(x, 1.7, z1 - 0.3), 0.02, &wood);
        } else {
            // Rows along the ridges, a gap here and there where one's been pulled.
            let (_, mat, looks) = &grown[[0, 1, 2][i % 3 * 2 % 3]];
            let apart = if i % 3 == 0 { 0.42 } else { 0.32 };
            let (rows, along) = (((half * 2.0) / apart).max(1.0) as usize, ((z1 - z0 - 0.3) / apart) as usize);
            for r in 0..rows {
                let rx = x - half + (r as f32 + 0.5) * half * 2.0 / rows as f32;
                tilted(b, o, [rx, 0.17, (z0 + z1) * 0.5], Quat::from_rotation_z(PI * 0.25), [0.12, 0.12, z1 - z0 - 0.1], &soil);
                for k in 0..along {
                    if rng.random_bool(0.12) {
                        continue;
                    }
                    let at = o.at(rx + rng.random_range(-0.03..0.03), 0.235, z0 + 0.25 + k as f32 * apart + rng.random_range(-0.03..0.03));
                    b.piece(&looks[(r + k) % 3], Transform::from_translation(at).with_rotation(Quat::from_rotation_y(rng.random_range(0.0..TAU))).with_scale(Vec3::splat(rng.random_range(0.8..1.2))), mat.clone(), true);
                }
            }
        }
    }
    if b.shell {
        return;
    }
    // Something in a coat and a sack for a head.
    let (x, z) = (-w * 0.5 + step, d * 0.5);
    pole(b, o, Vec3::new(x, -0.3, z), Vec3::new(x, 1.75, z), 0.03);
    pole(b, o, Vec3::new(x - 0.62, 1.38, z), Vec3::new(x + 0.62, 1.42, z), 0.022);
    let coat: Finish = (b.kit.linen[rng.random_range(0..b.kit.linen.len())].clone(), 1.0);
    for s in [-1.0f32, 1.0] {
        tilted(b, o, [x + s * 0.12, 1.08, z - 0.03], Quat::from_rotation_z(s * 0.06), [0.27, 0.7, 0.04], &coat);
        tilted(b, o, [x + s * 0.42, 1.32, z - 0.01], Quat::from_rotation_z(s * 0.05), [0.42, 0.2, 0.05], &coat);
    }
    turned(b, o, [x, 1.6, z], &[(0.0, 0.0), (0.09, 0.03), (0.125, 0.12), (0.11, 0.22), (0.05, 0.27), (0.0, 0.275)], 12, &sack, None);
    let mut j = Joiner::default();
    j.put(Vec3::new(w * 0.5 - step, 0.0, 0.25), 0.4).bucket();
    household::deliver(b, j, Transform::from_translation(o.origin).with_rotation(o.rot));
}

fn cookhouse(b: &mut Builder, o: &Spot, rng: &mut StdRng, loot: &mut StdRng) {
    let (wood, tin) = (timber(b), b.kit.sheets[rng.random_range(0..b.kit.sheets.len())].clone());
    let (hw, d) = (2.65f32, 3.7f32);
    for (z, h) in [(0.1f32, 2.55f32), (d - 0.1, 2.15)] {
        for x in [-hw, 0.0, hw] {
            if x == 0.0 && z < 1.0 {
                continue;
            }
            pole(b, o, Vec3::new(x, -0.3, z), Vec3::new(x, h, z), 0.07);
            b.pillar(o.at(x, 0.0, z), 0.07, h);
        }
        pole(b, o, Vec3::new(-hw - 0.2, h - 0.04, z), Vec3::new(hw + 0.2, h - 0.04, z), 0.06);
    }
    tilted(b, o, [0.0, 2.42, d * 0.5], Quat::from_rotation_x((0.4f32 / d).atan()), [hw * 2.0 + 0.6, 0.045, d + 0.6], &tin);
    if b.shell {
        return;
    }
    // The table, benches either side, and what's on it.
    for i in 0..4 {
        bx(b, o, [-0.55, 0.76, 1.0 + i as f32 * 0.21], [3.0, 0.045, 0.2], &wood, false);
    }
    for x in [-1.75f32, 0.65] {
        for z in [1.05f32, 1.6] {
            bx(b, o, [x, 0.37, z], [0.09, 0.75, 0.09], &wood, false);
        }
        for z in [0.55f32, 2.1] {
            bx(b, o, [x, 0.2, z], [0.08, 0.42, 0.26], &wood, false);
        }
    }
    for z in [0.55f32, 2.1] {
        bx(b, o, [-0.55, 0.43, z], [2.9, 0.045, 0.29], &wood, false);
        b.block("bench", o.at(-0.55, 0.22, z), Vec3::new(1.45, 0.22, 0.14), o.yaw);
    }
    b.block("table", o.at(-0.55, 0.39, 1.32), Vec3::new(1.5, 0.39, 0.42), o.yaw);
    let mut j = Joiner::default();
    for i in 0..5 {
        j.put(Vec3::new(-1.8 + i as f32 * 0.6 + rng.random_range(-0.1..0.1), 0.785, 1.12 + rng.random_range(0.0..0.45)), rng.random_range(0.0..TAU)).left_behind(rng);
    }
    j.put(Vec3::new(2.2, 0.0, 0.75), 0.0).bucket();
    household::deliver(b, j, Transform::from_translation(o.origin).with_rotation(o.rot));
    // The range: a drum on its side in a cradle of stones, a plate on top and its pipe out through
    // the roof.
    let iron = plain(&b.kit.pipe);
    let drum = lathe(&[(0.0, 0.0), (0.29, 0.0), (0.3, 0.02), (0.29, 0.3), (0.305, 0.31), (0.29, 0.32), (0.29, 0.58), (0.305, 0.59), (0.29, 0.6), (0.3, 0.88), (0.29, 0.9), (0.0, 0.9)], 22, 1.0);
    b.piece(&drum, Transform::from_translation(o.at(1.15, 0.5, 3.0)).with_rotation(o.rot * Quat::from_rotation_z(-PI * 0.5)), iron.0.clone(), true);
    for x in [1.3f32, 1.85] {
        bx(b, o, [x, 0.11, 3.0], [0.16, 0.3, 0.62], &wood, false);
    }
    bx(b, o, [1.6, 0.805, 3.0], [0.9, 0.025, 0.5], &iron, false);
    b.block("range", o.at(1.6, 0.4, 3.0), Vec3::new(0.48, 0.4, 0.32), o.yaw);
    turned(b, o, [1.9, 0.8, 3.1], &[(0.07, 0.0), (0.07, 2.2), (0.14, 2.22), (0.0, 2.38)], 10, &iron, None);
    let pot = lathe(&[(0.0, 0.0), (0.15, 0.0), (0.16, 0.02), (0.16, 0.2), (0.17, 0.205), (0.15, 0.205), (0.15, 0.03), (0.0, 0.03)], 18, 1.0);
    b.piece(&pot, Transform::from_translation(o.at(1.42, 0.82, 2.96)).with_rotation(o.rot), iron.0.clone(), true);
    b.place("shelves", o.at(-1.6, 0.0, d - 0.45), o.yaw + PI, Some(("Cook's stores", 5, 4, LootTable::Kitchen, 0.8)), loot);
}

fn racks(b: &mut Builder, o: &Spot, rng: &mut StdRng) {
    let hide: Finish = (b.kit.wares[9].clone(), 1.0);
    // Two hides laced into frames, leaning.
    for (x, turn) in [(-1.45f32, 0.18f32), (0.35, -0.1)] {
        let (w, h, z) = (1.35f32, 1.7f32, 2.3f32);
        let lean = 0.16f32;
        let at = |u: f32, v: f32| {
            let r = Quat::from_rotation_y(turn) * Quat::from_rotation_x(lean);
            Vec3::new(x, 0.0, z) + r * Vec3::new(u * w * 0.5, v, 0.0)
        };
        for s in [-1.0f32, 1.0] {
            pole(b, o, at(s, -0.15), at(s, h + 0.15), 0.035);
        }
        for v in [0.2f32, h] {
            pole(b, o, at(-1.12, v), at(1.12, v), 0.03);
        }
        // The hide: a body and four legs' worth of corners.
        let turned = Quat::from_rotation_y(turn) * Quat::from_rotation_x(lean);
        for (u, v, ww, hh, roll) in [(0.0f32, 0.95f32, 0.82f32, 1.05f32, 0.0f32), (-0.52, 1.42, 0.42, 0.2, -0.5), (0.52, 1.42, 0.42, 0.2, 0.5), (-0.52, 0.5, 0.42, 0.2, 0.5), (0.52, 0.5, 0.42, 0.2, -0.5), (0.0, 1.53, 0.26, 0.2, 0.0)] {
            let p = at(u, v);
            tilted(b, o, [p.x, p.y, p.z], turned * Quat::from_rotation_z(roll), [ww, hh, 0.012], &hide);
        }
        if !b.shell {
            for (u, v, eu, ev) in [(-0.72f32, 1.55f32, -1.0f32, h), (0.72, 1.55, 1.0, h), (-0.72, 0.38, -1.0, 0.2), (0.72, 0.38, 1.0, 0.2), (0.0, 1.62, 0.0, h), (-0.6, 0.95, -1.0, 0.95), (0.6, 0.95, 1.0, 0.95)] {
                let (p, q) = (at(u, v), at(eu, ev));
                b.wire(o.at(p.x, p.y, p.z), o.at(q.x, q.y, q.z), 0.0);
            }
        }
        b.solid(o.at(x, 0.9, z + 0.12), Vec3::new(w * 0.5, 0.9, 0.12), o.yaw + turn);
    }
    // Meat over a slow fire: two forked sticks each end, poles across, strips hung from them.
    for x in [-1.7f32, 0.1] {
        for s in [-1.0f32, 1.0] {
            pole(b, o, Vec3::new(x, -0.2, 0.7 + s * 0.42), Vec3::new(x, 1.42, 0.7 - s * 0.05), 0.03);
        }
    }
    b.solid(o.at(-0.8, 0.7, 0.7), Vec3::new(0.95, 0.7, 0.3), o.yaw);
    let meat: Finish = (b.kit.wares[0].clone(), 1.0);
    for (k, z) in [0.62f32, 0.8].into_iter().enumerate() {
        pole(b, o, Vec3::new(-1.85, 1.34 - k as f32 * 0.02, z), Vec3::new(0.25, 1.35, z), 0.018);
        if !b.shell {
            for i in 0..11 {
                let long = rng.random_range(0.22..0.4f32);
                tilted(b, o, [-1.55 + i as f32 * 0.155 + rng.random_range(-0.02..0.02), 1.33 - long * 0.5, z], Quat::from_rotation_y(rng.random_range(-0.5..0.5)), [0.07, long, 0.014], &meat);
            }
        }
    }
    // A block with a hatchet's work on it.
    let bark = (b.kit.bark.clone(), 0.6);
    turned(b, o, [1.75, -0.03, 0.9], &[(0.0, 0.0), (0.27, 0.0), (0.25, 0.1), (0.24, 0.52), (0.0, 0.52)], 12, &bark, Some((0.25, 0.5)));
}

fn stakes(b: &mut Builder, o: &Spot, len: f32, rng: &mut StdRng) {
    let n = (len / 0.42).round() as usize;
    let bark = b.kit.bark.clone();
    let r = 0.065f32;
    let long = 2.0f32;
    let stake = lathe(&[(0.0, 0.0), (r, 0.0), (r * 0.95, long - 0.32), (0.006, long)], if b.shell { 4 } else { 7 }, 0.6);
    for i in 0..n {
        let x = (i as f32 + 0.5) * len / n as f32 - len * 0.5;
        // Leaning out at whoever's coming, a rail behind to hold them up.
        let turn = Quat::from_rotation_y(rng.random_range(-0.1..0.1)) * Quat::from_rotation_x(-0.72 + rng.random_range(-0.06..0.06));
        b.piece(&stake, Transform::from_translation(o.at(x, -0.35, 0.35)).with_rotation(o.rot * turn), bark.clone(), true);
    }
    pole(b, o, Vec3::new(-len * 0.5 - 0.15, 0.5, -0.05), Vec3::new(len * 0.5 + 0.15, 0.5, -0.05), 0.05);
    for s in [-1.0f32, 1.0] {
        pole(b, o, Vec3::new(s * (len * 0.5 - 0.2), -0.3, 0.5), Vec3::new(s * (len * 0.5 - 0.2), 0.62, -0.1), 0.05);
    }
    b.solid(o.at(0.0, 0.55, -0.15), Vec3::new(len * 0.5, 0.55, 0.5), o.yaw);
}
