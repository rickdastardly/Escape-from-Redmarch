//! What stands about in the hideout, one piece at a time: every bit of every station as it is at its
//! level, what you've bought to go with them, and what's been done to the floor and the wall round
//! each. A piece is made where it's going to stand, facing its own +z, with its back at nought if it
//! has one. decor.rs says how much room each of them takes.

use super::{
    decor::{self, Got, H, Own, Put, Thing},
    hideout::Spot,
    lair::AT,
};
use crate::{
    building::{BuildAssets, Make, Piece},
    carpentry::Stuff,
    computers::Rig,
    household::{self, Joiner},
    items::ItemId,
    landmarks::{self as lm, Finish},
    mason::Builder,
    street::Kit,
    town,
};
use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const WARM: Color = Color::srgb(1.0, 0.72, 0.42);
pub const BULB: Color = Color::srgb(1.0, 0.84, 0.62);
pub const TUBE: Color = Color::srgb(0.93, 0.97, 1.0);

/// Something put on show, once what it looks like has been fetched (lair.rs).
pub enum Shown {
    /// A gun on its pegs, side on.
    Gun(ItemId, Vec<ItemId>),
    /// Something small that lies or stands there.
    Thing(crate::items::Item),
    /// On the dummy.
    Worn(ItemId),
}

/// Everything going into a piece of it, by its own left and right, up, and out.
pub struct Fit<'a> {
    pub b: Builder<'a>,
    pub o: town::Spot,
    works: &'a BuildAssets,
    /// Furniture, and computers, which are made of something else.
    pub j: Joiner,
    pub pc: Joiner,
    pub dice: StdRng,
    /// Lights: where, how strong (1 is a lantern), and what colour.
    pub lights: Vec<(Vec3, f32, Color)>,
    /// Painted ones: a wall's mesh has no room for colours of its own.
    pub painted: Vec<(Mesh, Transform, Handle<StandardMaterial>)>,
    pub shown: Vec<(Transform, Shown)>,
    /// How high the ceiling is.
    pub high: f32,
    /// Whose colours are up (a mark and a colour), and what they're painted with.
    pub flag: Option<(u8, u8)>,
    pub ink: Option<&'a super::hall::Ink>,
}

impl<'a> Fit<'a> {
    pub fn new(kit: &'a Kit, works: &'a BuildAssets, put: Put, seed: u64) -> Self {
        let mut b = Builder::new(kit, AT, false);
        b.inside = true;
        let yaw = put.yaw();
        let o = town::Spot { rot: Quat::from_rotation_y(yaw), origin: AT + put.at(), yaw };
        Fit { b, o, works, j: default(), pc: default(), dice: StdRng::seed_from_u64(0x4ede ^ seed.wrapping_mul(0x9e37_79b9)), lights: Vec::new(), painted: Vec::new(), shown: Vec::new(), high: H, flag: None, ink: None }
    }

    pub fn kit(&self) -> &'a Kit {
        self.b.kit
    }

    pub fn at(&self, p: Vec3) -> Vec3 {
        self.o.origin + self.o.rot * p
    }

    /// Put the furniture in with the rest.
    pub fn done(&mut self) {
        let base = Transform::from_translation(self.o.origin).with_rotation(self.o.rot);
        let (j, pc) = (std::mem::take(&mut self.j), std::mem::take(&mut self.pc));
        household::deliver(&mut self.b, j, base);
        if pc.tris() > 0 {
            let mat = self.b.kit.computers.clone();
            self.b.piece(&pc.mesh(), base, mat, true);
        }
    }

    pub fn bx(&mut self, c: [f32; 3], size: [f32; 3], mat: &Finish, solid: bool) {
        lm::bx(&mut self.b, &self.o, c, size, mat, solid);
    }

    pub fn tilted(&mut self, c: [f32; 3], turn: Quat, size: [f32; 3], mat: &Finish) {
        lm::tilted(&mut self.b, &self.o, c, turn, size, mat);
    }

    /// One of the things you can build in a base.
    pub fn piece(&mut self, piece: Piece, at: Vec3, yaw: f32) {
        let (p, rot, yaw) = (self.at(at), self.o.rot * Quat::from_rotation_y(yaw), self.o.yaw + yaw);
        for (stuff, mesh) in crate::carpentry::shape(piece, Make::Wood, 0.0).into_iter().chain(crate::homestead::scanned(piece)) {
            let mat: Handle<StandardMaterial> = self.works.of(stuff);
            let at = Transform::from_translation(p).with_rotation(rot);
            if mesh.contains_attribute(Mesh::ATTRIBUTE_COLOR) {
                self.painted.push((mesh, at, mat));
                continue;
            }
            self.b.piece(&mesh, at, mat, !matches!(stuff, Stuff::Glow | Stuff::Water));
        }
        for (c, half) in crate::carpentry::boxes(piece, 0.0) {
            self.b.solid(p + rot * c, half, yaw);
        }
    }

    pub fn prop(&mut self, name: &'static str, at: Vec3, yaw: f32) {
        let mut none = StdRng::seed_from_u64(0);
        let (p, yaw) = (self.at(at), self.o.yaw + yaw);
        self.b.place(name, p, yaw, None, &mut none);
    }

    /// Small, and nothing to walk into.
    pub fn bit(&mut self, name: &'static str, at: Vec3, yaw: f32) {
        let (p, rot) = (self.at(at), self.o.rot * Quat::from_rotation_y(yaw));
        self.b.decor(name, p, rot, 1.0);
    }

    pub fn solid(&mut self, at: Vec3, half: Vec3, yaw: f32) {
        let (p, yaw) = (self.at(at), self.o.yaw + yaw);
        self.b.solid(p, half, yaw);
    }

    /// A pipe or a bar between two points.
    pub fn bar(&mut self, a: [f32; 3], b: [f32; 3], thick: f32, mat: &Finish) {
        lm::bar(&mut self.b, &self.o, a.into(), b.into(), thick, mat);
    }

    pub fn turned(&mut self, at: [f32; 3], outline: &[(f32, f32)], mat: &Finish, solid: Option<(f32, f32)>) {
        lm::turned(&mut self.b, &self.o, at, outline, 18, mat, solid);
    }

    /// A strip light along X, hung `drop` under `from` on two rods.
    pub fn strip(&mut self, from: Vec3, drop: f32) {
        let y = from.y - drop;
        let (black, tin) = (lm::plain(&self.kit().plinth), lm::plain(&self.kit().paint[0]));
        for s in [-1.0f32, 1.0] {
            self.bar([from.x + s * 0.45, y, from.z], [from.x + s * 0.45, from.y, from.z], 0.012, &black);
            self.tilted([from.x, y - 0.035, from.z + s * 0.095], Quat::from_rotation_x(s * 0.42), [1.3, 0.008, 0.15], &tin);
            self.bx([from.x + s * 0.65, y - 0.045, from.z], [0.012, 0.08, 0.2], &tin, false);
        }
        self.bx([from.x, y - 0.012, from.z], [1.3, 0.045, 0.07], &tin, false);
        let Some(ink) = self.ink else { return };
        let lit = lm::plain(&ink.glow[0]);
        for s in [-1.0f32, 1.0] {
            self.bar([from.x - 0.62, y - 0.062, from.z + s * 0.05], [from.x + 0.62, y - 0.062, from.z + s * 0.05], 0.028, &lit);
        }
    }

    /// A bulb under a tin shade, on a flex.
    pub fn bulb(&mut self, from: Vec3, drop: f32) {
        self.j.put(from.with_y(0.0), 0.0).works_lamp(from.y, drop);
        let Some(ink) = self.ink else { return };
        let y = from.y - drop - 0.2;
        self.turned([from.x, y - 0.022, from.z], &[(0.0, 0.0), (0.026, 0.012), (0.036, 0.036), (0.026, 0.06), (0.015, 0.085)], &lm::plain(&ink.glow[1]), None);
    }

    pub fn candle(&mut self, at: Vec3, r: f32, h: f32) {
        let p = self.at(at);
        self.b.candle(p, r, h);
        // (They'd give one light from the middle of them all, and they aren't near each other.)
        self.b.out.candles.clear();
    }

    pub fn emblem(&mut self, at: Vec3, rot: Quat, size: f32) {
        let (p, rot) = (self.at(at), self.o.rot * rot);
        self.b.emblem(p, rot, size);
    }

    /// Chalk on the floor where something could go.
    pub fn chalk(&mut self, x: (f32, f32), z: (f32, f32)) {
        let mat = lm::plain(&self.kit().chalk);
        let (mx, mz, wide, deep) = ((x.0 + x.1) * 0.5, (z.0 + z.1) * 0.5, x.1 - x.0, z.1 - z.0);
        for (c, size) in [([mx, 0.006, z.0], [wide, 0.004, 0.045]), ([mx, 0.006, z.1], [wide, 0.004, 0.045]), ([x.0, 0.006, mz], [0.045, 0.004, deep]), ([x.1, 0.006, mz], [0.045, 0.004, deep])] {
            self.bx(c, size, &mat, false);
        }
    }
}

/// What there is to know about the rest of it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct State {
    pub got: Got,
    pub power: bool,
    pub cans: u32,
    pub tags: u8,
    /// Your guild's mark and colour.
    pub flag: Option<(u8, u8)>,
}

/// All of a box's floor.
fn floor_of(takes: &[decor::B]) -> ((f32, f32), (f32, f32)) {
    let (mut x, mut z) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN));
    for b in takes.iter().filter(|b| b.2 < 60) {
        x = (x.0.min(b.0 as f32 * 0.01), x.1.max(b.1 as f32 * 0.01));
        z = (z.0.min(b.4 as f32 * 0.01), z.1.max(b.5 as f32 * 0.01));
    }
    (x, z)
}

/// Where a station isn't yet: chalk on the floor, and what somebody left lying there.
pub fn unbuilt(f: &mut Fit, s: Spot) {
    let takes = decor::takes(s, 0, 1);
    let ((x0, x1), (z0, z1)) = floor_of(&takes);
    if x0 >= x1 {
        // (On the wall: four nails and the shape of what was there.)
        let Some(b) = takes.first() else { return };
        let mat = lm::plain(&f.kit().chalk);
        let (x, y) = ((b.0 as f32 * 0.01, b.1 as f32 * 0.01), (b.2 as f32 * 0.01, b.3 as f32 * 0.01));
        for (c, size) in [([0.0, y.0, 0.004], [x.1 - x.0, 0.03, 0.004]), ([0.0, y.1, 0.004], [x.1 - x.0, 0.03, 0.004]), ([x.0, (y.0 + y.1) * 0.5, 0.004], [0.03, y.1 - y.0, 0.004]), ([x.1, (y.0 + y.1) * 0.5, 0.004], [0.03, y.1 - y.0, 0.004])] {
            f.bx(c, size, &mat, false);
        }
        return;
    }
    let z0 = z0.max(0.04 + z0.min(0.0));
    f.chalk((x0, x1), (z0, z1));
    let mut dice = f.dice.clone();
    let mut p = |k: f32| Vec3::new(dice.random_range(x0 + k..(x1 - k).max(x0 + k + 0.01)), 0.0, dice.random_range(z0 + k..(z1 - k).max(z0 + k + 0.01)));
    let (a, b, c) = (p(0.25), p(0.2), p(0.15));
    match s {
        Spot::Kitchen | Spot::Rest | Spot::Library | Spot::Water => {
            f.bit("trash_bag", a, a.x * 9.0);
            f.bit("rusty_can", b, 1.0);
            f.bit("rusty_can", c, 2.6);
        }
        Spot::Laboratory | Spot::Intel | Spot::Cards | Spot::Air => {
            f.bit("box", a, a.x * 7.0);
            f.bit("trash_bag", b, 2.0);
        }
        Spot::Generator | Spot::Heating | Spot::Still => {
            f.bit("tyre", a, 0.0);
            f.bit("rusty_can", b, 0.4);
        }
        _ => rubble(f, a, 0.4, 7),
    }
}

/// Bits of wall that have come down, within `r` of there.
pub fn rubble(f: &mut Fit, at: Vec3, r: f32, n: usize) {
    let kit = f.kit();
    let (brick, lump) = (kit.bricks[0].clone(), kit.renders[10 % kit.renders.len()].clone());
    for i in 0..n {
        let (a, far) = (f.dice.random_range(0.0..TAU), r * f.dice.random::<f32>().sqrt());
        let c = at + Vec3::new(a.sin() * far, 0.0, a.cos() * far);
        let turn = Quat::from_euler(EulerRot::YXZ, f.dice.random_range(0.0..TAU), f.dice.random_range(-0.35..0.35), f.dice.random_range(-0.35..0.35));
        if i % 3 == 0 {
            let k = f.dice.random_range(0.08..0.24);
            f.tilted([c.x, k * 0.32, c.z], turn, [k * 1.3, k * 0.7, k], &lump);
        } else {
            let up = 0.035 + 0.06 * (1.0 - far / r) * f.dice.random::<f32>() * 2.0;
            f.tilted([c.x, up, c.z], turn, [0.21, 0.065, 0.1], &brick);
        }
    }
}

/// What's been done to the floor and the wall round a station by the time it's at that level. It goes
/// with it, wherever it's stood.
pub fn setting(f: &mut Fit, s: Spot, level: u8) {
    let kit = f.kit();
    let goes = decor::parts(s)[0].goes;
    let takes = decor::takes(s, 0, level);
    let ((x0, x1), (_, z1)) = floor_of(&takes);
    if x0 >= x1 || level == 0 {
        return;
    }
    let back = matches!(goes, decor::Goes::Back);
    let edge = lm::plain(&kit.steel[3 % kit.steel.len()]);
    let boards = lm::plain(&kit.boards);
    // Out in front of it: boards to stand on, then something laid properly, then the same with an edge to it.
    let laid: Option<Finish> = match (s, level) {
        (Spot::Kitchen | Spot::Wash, 2..) => Some(kit.floors[4].clone()),
        (Spot::Laboratory, 2..) => Some(kit.floors[0].clone()),
        (Spot::Workbench | Spot::Rack | Spot::Generator | Spot::Air | Spot::Still, 2..) => Some((kit.plinth.clone(), 1.0)),
        (Spot::Intel | Spot::Library | Spot::Rest, 2..) | (Spot::Library, 1) => Some(kit.floors[2].clone()),
        _ => None,
    };
    let (wide, near, far) = (x1 - x0 + 0.24, if back { 0.0 } else { -0.35 }, z1 + if back { 0.75 } else { 0.35 });
    let mid = [(x0 + x1) * 0.5, 0.0, (near + far) * 0.5];
    match laid {
        // (None of it's over a centimetre, and a rug would still go on top.)
        Some(laid) if back => {
            f.bx([mid[0], 0.003, mid[2]], [wide, 0.008, far - near], &laid, false);
            if level >= 3 {
                f.bx([mid[0], 0.004, far], [wide + 0.04, 0.011, 0.04], &edge, false);
                for x in [x0 - 0.12, x1 + 0.12] {
                    f.bx([x, 0.004, mid[2]], [0.04, 0.011, far - near], &edge, false);
                }
            }
        }
        None if back => {
            for i in 0..5 {
                let z = z1 + 0.12 + 0.13 * i as f32;
                f.bx([mid[0], 0.012, z], [wide - 0.1 * (i % 2) as f32, 0.018, 0.11], &boards, false);
            }
        }
        _ => {}
    }
    // Behind it.
    if back && level >= 2 {
        let (mat, from, to): (Finish, f32, f32) = match s {
            Spot::Kitchen | Spot::Wash => (kit.floors[1].clone(), 0.0, if level >= 3 { 2.2 } else { 1.5 }),
            Spot::Laboratory => (kit.floors[0].clone(), 0.0, if level >= 3 { 2.3 } else { 1.6 }),
            Spot::Workbench => (boards.clone(), 0.85, 2.2),
            _ => return,
        };
        f.bx([mid[0], (from + to) * 0.5, 0.008], [wide, to - from, 0.014], &mat, false);
        if level >= 3 {
            f.bx([mid[0], to + 0.015, 0.012], [wide + 0.03, 0.03, 0.024], &edge, false);
        }
    }
}

/// The nth piece of a station.
pub fn station(f: &mut Fit, s: Spot, n: u8, level: u8, look: &State) {
    let kit = f.kit();
    let pipe = lm::plain(&kit.pipe);
    let steel = lm::plain(&kit.steel[3]);
    let wood = lm::plain(&kit.boards);
    let sheet = kit.sheets[0].clone();
    let white = lm::plain(&kit.upvc);
    let brass = lm::plain(&kit.wares[8 % kit.wares.len()]);
    let black = lm::plain(&kit.plinth);
    let v = Vec3::new;
    let mut dice = f.dice.clone();
    let dice = &mut dice;
    match (s, n) {
        (Spot::Stash, 0..5) => {
            // More on all of them the more of them there are.
            let goods = ["box", "beans", "milk", "tomatoes", "toolbox", "medbox", "jerrycan", "sardines"];
            f.prop("shelves", v(0.0, 0.0, 0.26), 0.0);
            let p = f.at(v(0.0, 0.0, 0.26));
            crate::street::stock(&mut f.b, p, f.o.yaw, &goods, 0.45 + 0.12 * level as f64, dice);
        }
        (Spot::Stash, 5) | (Spot::Workbench, 3) => f.prop("weapon_crate", Vec3::ZERO, 0.0),
        (Spot::Stash, _) => f.prop("safe", Vec3::ZERO, 0.0),
        (Spot::Generator, 0) => {
            f.piece(Piece::Generator, Vec3::ZERO, 0.0);
            f.bar([0.42, 0.6, -0.1], [0.42, H, -0.1], 0.08, &pipe);
            if look.power {
                f.lights.push((v(-0.3, 0.85, 0.4), 0.10, Color::srgb(0.4, 1.0, 0.45)));
            }
        }
        (Spot::Generator, 1) => {
            for i in 0..look.cans.min(6) {
                f.bit("jerrycan", v(0.2 - 0.2 * (i % 3) as f32, 0.0, -0.36 + 0.4 * (i / 3) as f32), FRAC_PI_2);
            }
            if look.cans == 0 {
                f.bit("jerrycan", v(0.1, 0.09, -0.1), 0.6);
            }
        }
        (Spot::Generator, 2) => f.prop("utility", v(0.0, 0.0, 0.26), 0.0),
        (Spot::Generator, _) => f.prop("barrel", Vec3::ZERO, 0.0),
        (Spot::Heating, 0) => {
            // A drum with a door cut in it, and a pipe out through the roof.
            for (x, z) in [(-0.2f32, -0.2f32), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)] {
                f.bx([x, 0.09, z], [0.05, 0.18, 0.05], &black, false);
            }
            f.turned([0.0, 0.18, 0.0], &[(0.0, 0.0), (0.31, 0.0), (0.32, 0.04), (0.32, 0.8), (0.29, 0.84), (0.0, 0.85)], &black, Some((0.34, 0.85)));
            f.bx([0.0, 0.42, 0.315], [0.2, 0.09, 0.02], &lm::plain(&kit.flame), false);
            f.lights.push((v(0.0, 0.42, 0.62), 0.4, Color::srgb(1.0, 0.45, 0.16)));
            f.bar([0.0, 0.95, 0.0], [0.0, H, 0.0], 0.13, &black);
            // What it stands on: a sheet, then a brick hearth, then a tiled one with its wood stacked by it.
            match level {
                1 => f.bx([0.0, 0.012, 0.0], [1.1, 0.02, 1.1], &sheet, false),
                2 => f.bx([0.0, 0.03, 0.0], [1.16, 0.06, 1.16], &kit.bricks[4 % kit.bricks.len()].clone(), false),
                _ => {
                    f.bx([0.0, 0.03, 0.0], [1.2, 0.06, 1.2], &kit.stone[1 % kit.stone.len()].clone(), false);
                    f.turned([0.0, 1.15, 0.0], &[(0.075, 0.0), (0.1, 0.01), (0.1, 0.05), (0.075, 0.06)], &brass, None);
                }
            }
            let logs = lm::plain(&kit.bark);
            for i in 0..(level as usize * 3) {
                let (r, k) = (i / 3, i % 3);
                f.bar([-0.42 + 0.02 * r as f32, 0.1 + 0.09 * r as f32, 0.38 + 0.1 * k as f32 - 0.05 * (r % 2) as f32], [-0.42 + 0.02 * r as f32 + 0.3, 0.1 + 0.09 * r as f32, 0.38 + 0.1 * k as f32 - 0.05 * (r % 2) as f32], 0.085, &logs);
            }
        }
        (Spot::Heating, _) | (Spot::Workbench, 2) => f.bit("gas", Vec3::ZERO, 0.0),
        (Spot::Water, _) => {
            f.piece(Piece::RainBarrel, v(0.0, 0.0, 0.42), 0.0);
            f.bar([0.0, 0.95, 0.25], [0.0, H, 0.25], 0.05, &pipe);
            if level >= 3 && n == 0 {
                f.turned([0.16, 1.35, 0.25], &[(0.0, 0.0), (0.08, 0.02), (0.09, 0.05), (0.09, 0.42), (0.05, 0.47), (0.0, 0.48)], &white, None);
                f.bar([0.0, 1.62, 0.25], [0.16, 1.62, 0.25], 0.035, &pipe);
            }
            if level >= 2 {
                f.turned([0.0, 1.0, 0.25], &[(0.0, 0.0), (0.05, 0.0), (0.05, 0.05), (0.0, 0.05)], &brass, None);
            }
        }
        (Spot::Wash, 0) => {
            f.j.put(Vec3::ZERO, 0.0).basin();
            f.j.put(v(0.6, 0.0, 0.35), 0.0).bucket();
            f.solid(v(0.0, 0.4, 0.2), v(0.24, 0.4, 0.22), 0.0);
            if level >= 2 {
                // A mirror, with a steel edge to it.
                f.bx([0.0, 1.55, 0.02], [0.5, 0.64, 0.02], &steel, false);
                let p = f.at(v(0.0, 1.55, 0.034));
                f.b.slab(p, v(0.45, 0.59, 0.006), f.o.yaw, kit.glazed.clone(), 1.0, false);
            }
        }
        (Spot::Wash, 1) => {
            f.j.put(Vec3::ZERO, 0.0).toilet();
            f.solid(v(0.0, 0.3, 0.32), v(0.22, 0.4, 0.32), 0.0);
        }
        (Spot::Wash, _) => {
            // The machine.
            f.bx([0.0, 0.43, 0.32], [0.6, 0.86, 0.6], &white, true);
            let p = Transform::from_translation(f.at(v(0.0, 0.46, 0.625))).with_rotation(f.o.rot * Quat::from_rotation_x(FRAC_PI_2));
            f.b.piece(&Mesh::from(Cylinder::new(0.17, 0.03).mesh().resolution(28).build()), p, kit.plinth.clone(), false);
            f.bx([0.0, 0.79, 0.625], [0.52, 0.08, 0.01], &pipe, false);
        }
        (Spot::Laboratory, 0) => {
            f.j.put(v(0.0, 0.0, 0.3), 0.0).counter(1.9, household::PAINTS[1], household::TILE);
            f.solid(v(0.0, 0.47, 0.3), v(0.95, 0.47, 0.3), 0.0);
            f.bit("medbox", v(0.5, household::COUNTER, 0.25), 0.2);
            // Glass, and what's in it.
            let glass = [&kit.wares[2 % kit.wares.len()], &kit.wares[0], &kit.wares[4 % kit.wares.len()]].map(lm::plain);
            for i in 0..(3 + 3 * level) as usize {
                let (r, h) = (0.022 + 0.008 * (i % 3) as f32, 0.09 + 0.03 * (i % 4) as f32);
                f.turned([-0.75 + 0.1 * i as f32, household::COUNTER, 0.16 + 0.08 * (i % 2) as f32], &[(0.0, 0.0), (r, 0.0), (r, h * 0.6), (r * 0.4, h * 0.8), (r * 0.4, h), (0.0, h)], &glass[i % 3], None);
            }
            if level >= 3 {
                f.pc.put(v(-0.05, household::COUNTER, 0.32), 0.0).computer(Rig::Counter(1.0), 3);
                f.bit("wall_lamp", v(0.0, 1.9, 0.0), 0.0);
                f.lights.push((v(0.0, 1.75, 0.5), 0.4, TUBE));
                f.bx([-0.5, 1.62, 0.13], [1.0, 0.03, 0.24], &white, false);
            }
        }
        (Spot::Laboratory, 1) => f.piece(Piece::MedCabinet, Vec3::ZERO, 0.0),
        (Spot::Laboratory, _) => _ = f.j.put(Vec3::ZERO, 0.0).chart(false),
        (Spot::Kitchen, 0) => {
            let n = [0, 3, 4, 5][level.min(3) as usize];
            f.j.put(Vec3::ZERO, 0.0).kitchen(n, household::PAINTS[level as usize % 3], dice);
            f.solid(v(0.0, 0.45, 0.31), v(0.3 * n as f32, 0.45, 0.31), 0.0);
        }
        (Spot::Kitchen, 1) => {
            f.piece(Piece::FarmPlot, Vec3::ZERO, 0.0);
            f.bx([0.0, 2.2, 0.0], [1.5, 0.05, 0.4], &white, false);
            for x in [-0.6f32, 0.6] {
                f.bar([x, 2.2, 0.0], [x, H, 0.0], 0.012, &pipe);
            }
            if look.power {
                f.bx([0.0, 2.17, 0.0], [1.4, 0.012, 0.3], &lm::plain(&kit.trim), false);
                f.lights.push((v(0.0, 1.9, 0.0), 0.35, Color::srgb(1.0, 0.72, 0.95)));
            }
        }
        (Spot::Kitchen, _) => {
            f.j.put(Vec3::ZERO, 0.0).fridge(dice);
            f.solid(v(0.0, 0.8, 0.33), v(0.32, 0.8, 0.33), 0.0);
        }
        (Spot::Rest, 0) => match level {
            1 => f.piece(Piece::Bed, v(0.0, 0.0, 0.1), FRAC_PI_2),
            _ => {
                f.prop("sofa", v(0.0, 0.0, -0.5), 0.0);
                // (It stays with the sofa. The rest of what's on the rug can go where you like.)
                f.j.put(v(0.0, 0.0, 0.3), 0.0).rug(0, 2.4, 1.7, dice);
            }
        },
        (Spot::Rest, 1) => {
            f.j.put(Vec3::ZERO, 0.0).armchair(dice);
            f.solid(v(0.0, 0.4, 0.0), v(0.42, 0.4, 0.42), 0.0);
        }
        (Spot::Rest, 2) => f.prop("low_table", Vec3::ZERO, 0.0),
        (Spot::Rest, 3) => f.piece(Piece::Radio, Vec3::ZERO, 0.0),
        (Spot::Rest, _) => {
            f.j.put(Vec3::ZERO, 0.0).lamp();
            f.lights.push((v(0.0, 1.7, 0.2), 0.35, BULB));
        }
        (Spot::Workbench, 0) => {
            f.j.put(Vec3::ZERO, 0.0).workbench(dice);
            f.solid(v(0.0, 0.45, 0.33), v(0.9, 0.45, 0.33), 0.0);
            if level >= 2 {
                f.bit("toolbox", v(0.55, 0.88, 0.42), 0.3);
            }
            if level >= 3 {
                f.bit("wall_lamp", v(0.0, 2.05, 0.0), 0.0);
                f.lights.push((v(0.0, 1.75, 0.45), 0.4, BULB));
            }
        }
        (Spot::Workbench, _) => f.prop("tool_chest", v(0.0, 0.0, 0.26), 0.0),
        (Spot::Intel, 0) => {
            let top = kit.props["desk"].size.y;
            f.prop("desk", Vec3::ZERO, 0.0);
            f.j.put(v(0.0, 0.0, 0.73), PI + 0.3).office_chair(household::CHARCOAL);
            if level == 1 {
                f.j.put(Vec3::ZERO, 0.0).desk_top(top, false, dice);
            } else {
                f.pc.put(v(0.0, top, 0.0), 0.0).computer(Rig::Office(1.0), 11);
            }
        }
        (Spot::Intel, 1) => _ = f.j.put(Vec3::ZERO, 0.0).map(),
        (Spot::Intel, 2) => _ = f.j.put(Vec3::ZERO, 0.0).notices(),
        (Spot::Intel, _) => {
            f.pc.put(Vec3::ZERO, 0.0).computer(Rig::Rack, 5);
            f.solid(v(0.0, 0.95, 0.0), v(0.3, 0.95, 0.4), 0.0);
        }
        (Spot::Rack, 0) => f.piece(Piece::GunRack, Vec3::ZERO, 0.0),
        (Spot::Rack, _) => f.piece(Piece::AmmoLocker, Vec3::ZERO, 0.0),
        (Spot::Gym, _) => {
            // (Each on a mat of its own.)
            let b = decor::takes(s, n, level)[0];
            let mid = [(b.0 + b.1) as f32 * 0.005, 0.006, (b.4 + b.5) as f32 * 0.005];
            f.bx(mid, [(b.1 - b.0) as f32 * 0.01, 0.014, (b.5 - b.4) as f32 * 0.01], &black, false);
            f.piece([Piece::WeightBench, Piece::PunchBag, Piece::PullUpBar][n as usize % 3], Vec3::ZERO, 0.0);
        }
        (Spot::Library, _) => {
            f.dice = StdRng::seed_from_u64(77 + n as u64);
            let mut own = f.dice.clone();
            f.j.put(Vec3::ZERO, 0.0).bookcase(household::WOOD, &mut own);
            f.solid(v(0.0, 1.0, 0.16), v(0.46, 1.0, 0.17), 0.0);
        }
        (Spot::Runner, 0) => f.prop("stash", Vec3::ZERO, 0.0),
        (Spot::Runner, _) => _ = f.j.put(Vec3::ZERO, 0.0).framed(1.7, (0.5, 0.36), 2, 0.03),
        (Spot::Cards, _) => {
            f.pc.put(Vec3::ZERO, 0.0).computer(Rig::Rack, 20 + n as u64);
            f.solid(v(0.0, 0.95, 0.0), v(0.3, 0.95, 0.4), 0.0);
        }
        (Spot::Air, _) => {
            for y in [0.45f32, 1.35] {
                f.bx([0.0, y, 0.32], [0.8, 0.82, 0.62], &sheet, true);
                for i in 0..7 {
                    f.bx([0.0, y - 0.27 + 0.09 * i as f32, 0.635], [0.62, 0.02, 0.02], &pipe, false);
                }
            }
            f.bar([0.0, 1.8, 0.3], [0.0, H, 0.3], 0.2, &steel);
        }
        (Spot::Still, _) => {
            // A copper on a ring, the worm, and what it drips into.
            f.turned([0.0, 0.0, 0.2], &[(0.0, 0.0), (0.2, 0.0), (0.22, 0.05), (0.22, 0.3), (0.0, 0.31)], &black, Some((0.24, 0.9)));
            f.turned([0.0, 0.31, 0.2], &[(0.0, 0.0), (0.2, 0.01), (0.23, 0.12), (0.22, 0.36), (0.1, 0.5), (0.05, 0.56), (0.045, 0.72), (0.0, 0.73)], &brass, None);
            f.bar([0.0, 1.0, 0.2], [0.55, 0.92, 0.2], 0.03, &brass);
            for i in 0..5 {
                f.turned([0.62, 0.42 + 0.09 * i as f32, 0.2], &[(0.11, 0.0), (0.125, 0.015), (0.11, 0.03), (0.095, 0.015), (0.11, 0.0)], &brass, None);
            }
            f.j.put(v(0.62, 0.0, 0.2), 0.0).bucket();
        }
        (Spot::Trophies, _) => {
            let (wide, high) = [(0.9, 0.7), (0.9, 0.7), (1.2, 0.9), (1.5, 1.1)][level.min(3) as usize];
            f.bx([0.0, 1.55, 0.02], [wide, high, 0.03], &wood, false);
            // The tags, in rows, each on its nail.
            let per = (wide / 0.1) as usize - 1;
            for n in 0..look.tags as usize {
                let (x, y) = (-wide * 0.5 + 0.1 * (n % per) as f32 + 0.1, 1.55 + high * 0.5 - 0.1 - 0.15 * (n / per) as f32);
                f.bx([x, y, 0.042], [0.03, 0.05, 0.004], &steel, false);
                f.bx([x, y + 0.045, 0.04], [0.004, 0.05, 0.004], &brass, false);
            }
            if level >= 2 {
                // A frame round it, and then a light on it.
                for (c, size) in [([0.0, 1.55 + high * 0.5, 0.03], [wide + 0.05, 0.05, 0.05]), ([0.0, 1.55 - high * 0.5, 0.03], [wide + 0.05, 0.05, 0.05]), ([-wide * 0.5, 1.55, 0.03], [0.05, high, 0.05]), ([wide * 0.5, 1.55, 0.03], [0.05, high, 0.05])] {
                    f.bx(c, size, &wood, false);
                }
            }
            if level >= 3 {
                f.j.put(Vec3::ZERO, 0.0).framed(2.4, (0.5, 0.4), 5, 0.0);
                f.lights.push((v(0.0, 2.2, 0.6), 0.25, BULB));
            }
        }
        (Spot::Circle, _) => {
            let stone = kit.stone[0].clone();
            for i in 0..11 {
                let a = i as f32 / 11.0 * TAU;
                f.tilted([a.cos() * 0.95, 0.09, a.sin() * 0.95], Quat::from_euler(EulerRot::YXZ, a * 1.9, 0.2, 0.12), [0.26, 0.2 + 0.05 * (i % 3) as f32, 0.2], &stone);
                if i % 2 == 0 {
                    f.candle(v(a.cos() * 1.18, 0.0, a.sin() * 1.18), 0.03, 0.06 + 0.03 * (i % 4) as f32);
                }
            }
            f.lights.push((Vec3::Y * 0.6, 0.4, WARM));
            f.emblem(Vec3::Y * 0.008, Quat::from_rotation_x(-FRAC_PI_2), 1.2);
        }
        _ => {}
    }
}

/// Something of your own, and what's on show on it.
pub fn own(f: &mut Fit, t: &Thing, power: bool) {
    let kit = f.kit();
    let steel = lm::plain(&kit.steel[3 % kit.steel.len()]);
    let wood = lm::plain(&kit.boards);
    let trim = lm::plain(&kit.trim);
    let black = lm::plain(&kit.plinth);
    let v = Vec3::new;
    let k = t.look as usize;
    let mut dice = f.dice.clone();
    let dice = &mut dice;
    let cuts = [household::WOOD, household::PINE, household::PAINTS[0], household::PAINTS[1], household::PAINTS[2]];
    let cut = cuts[k % cuts.len()];
    // (With no power, only what burns is any use.)
    let mut lit = Vec::new();
    match t.what {
        Own::Armchair => {
            f.j.put(Vec3::ZERO, 0.0).armchair(dice);
            f.solid(v(0.0, 0.4, 0.0), v(0.42, 0.4, 0.42), 0.0);
        }
        Own::Sofa => f.prop("sofa", Vec3::ZERO, 0.0),
        Own::Chair => {
            f.j.put(Vec3::ZERO, 0.0).chair(cut);
            f.solid(v(0.0, 0.3, 0.0), v(0.2, 0.3, 0.2), 0.0);
        }
        Own::CafeChair => f.prop("cafe_chair", Vec3::ZERO, 0.0),
        Own::OfficeChair => {
            f.j.put(Vec3::ZERO, 0.0).office_chair([household::CHARCOAL, household::PAINTS[2], household::CURTAINS[0]][k % 3]);
            f.solid(v(0.0, 0.3, 0.0), v(0.25, 0.3, 0.25), 0.0);
        }
        Own::Bed => {
            f.j.put(Vec3::ZERO, 0.0).bed(household::QUILTS[k % 2], dice);
            f.solid(v(0.0, 0.28, 1.05), v(0.72, 0.28, 1.05), 0.0);
        }
        Own::Bunk => f.piece(Piece::Bed, Vec3::ZERO, 0.0),
        Own::Screen => {
            f.dice = StdRng::seed_from_u64(3);
            let mut own = f.dice.clone();
            f.j.put(v(0.0, 0.0, 0.1), 0.0).screen(&mut own);
            f.solid(v(0.0, 0.8, 0.15), v(0.8, 0.8, 0.1), 0.0);
        }
        Own::Table | Own::LongTable => {
            let long = if t.what == Own::Table { 1.4 } else { 2.2 };
            f.j.put(Vec3::ZERO, 0.0).table(long, cut, dice);
            f.solid(v(0.0, 0.375, 0.0), v(long * 0.5, 0.375, 0.38), 0.0);
        }
        Own::LowTable => f.prop("low_table", Vec3::ZERO, 0.0),
        Own::CafeTable => f.prop("cafe_table", Vec3::ZERO, 0.0),
        Own::Desk | Own::Computer => {
            let top = kit.props["desk"].size.y;
            f.prop("desk", Vec3::ZERO, 0.0);
            if t.what == Own::Computer {
                f.pc.put(v(0.0, top, 0.0), 0.0).computer(Rig::Office(1.0), 40 + t.id as u64);
            } else {
                f.dice = StdRng::seed_from_u64(40 + k as u64 * 7);
                let mut own = f.dice.clone();
                f.j.put(Vec3::ZERO, 0.0).desk_top(top, false, &mut own);
            }
        }
        Own::Counter => {
            f.j.put(v(0.0, 0.0, 0.3), 0.0).counter(1.8, household::PAINTS[k % 3], household::WOOD);
            f.solid(v(0.0, 0.47, 0.3), v(0.9, 0.47, 0.3), 0.0);
        }
        Own::Bookcase => {
            f.j.put(Vec3::ZERO, 0.0).bookcase(cut, dice);
            f.solid(v(0.0, 0.95, 0.15), v(0.45, 0.95, 0.15), 0.0);
        }
        Own::Cupboard => f.prop("cupboard", Vec3::ZERO, 0.0),
        Own::Drawers => f.prop("drawers", Vec3::ZERO, 0.0),
        Own::Sideboard => f.prop("sideboard", Vec3::ZERO, 0.0),
        Own::Dresser => {
            f.j.put(Vec3::ZERO, 0.0).dresser([household::WOOD, household::PAINTS[0], household::PAINTS[1]][k % 3], dice);
            f.solid(v(0.0, 0.95, 0.23), v(0.6, 0.95, 0.23), 0.0);
        }
        Own::ToolChest => f.prop("tool_chest", Vec3::ZERO, 0.0),
        Own::Shelves => {
            f.prop("shelves", Vec3::ZERO, 0.0);
            let p = f.at(Vec3::ZERO);
            crate::street::stock(&mut f.b, p, f.o.yaw, &["box", "toolbox", "jerrycan", "beans"], 0.5, dice);
        }
        Own::Locker => {
            let grey = lm::plain(&kit.steel[0]);
            f.bx([0.0, 0.93, 0.21], [0.8, 1.86, 0.42], &grey, true);
            for s in [-1.0f32, 1.0] {
                f.bx([s * 0.2, 0.95, 0.424], [0.385, 1.76, 0.012], &grey, false);
                f.bx([s * 0.05, 1.0, 0.436], [0.02, 0.13, 0.02], &steel, false);
                for i in 0..4 {
                    f.bx([s * 0.2, 1.62 + 0.035 * i as f32, 0.432], [0.2, 0.012, 0.006], &black, false);
                }
            }
        }
        Own::Fridge => {
            f.j.put(Vec3::ZERO, 0.0).fridge(dice);
            f.solid(v(0.0, 0.8, 0.33), v(0.32, 0.8, 0.33), 0.0);
        }
        Own::FloorLamp => {
            f.j.put(Vec3::ZERO, 0.0).lamp();
            f.solid(v(0.0, 0.8, 0.0), v(0.06, 0.8, 0.06), 0.0);
            lit.push((v(0.0, 1.5, 0.0), 0.5, BULB));
        }
        Own::Lantern => {
            f.turned([0.0, 0.0, 0.0], &[(0.0, 0.0), (0.09, 0.0), (0.09, 0.05), (0.055, 0.065)], &black, None);
            f.turned([0.0, 0.065, 0.0], &[(0.05, 0.0), (0.06, 0.05), (0.045, 0.13)], &lm::plain(&kit.flame), None);
            for i in 0..4 {
                let (s, c) = (i as f32 * FRAC_PI_2).sin_cos();
                f.bar([s * 0.075, 0.05, c * 0.075], [s * 0.05, 0.21, c * 0.05], 0.008, &black);
            }
            f.turned([0.0, 0.2, 0.0], &[(0.075, 0.0), (0.06, 0.02), (0.03, 0.05), (0.03, 0.08), (0.0, 0.085)], &black, None);
            f.lights.push((v(0.0, 0.3, 0.0), 0.55, WARM));
        }
        Own::Candle => {
            for (x, z, h) in [(-0.08f32, 0.03f32, 0.14f32), (0.07, -0.05, 0.2), (0.05, 0.1, 0.09), (-0.05, -0.11, 0.11)] {
                f.candle(v(x, 0.0, z), 0.03, h);
            }
            f.lights.push((v(0.0, 0.35, 0.0), 0.4, WARM));
        }
        Own::Bench => {
            for z in [-0.075f32, 0.075] {
                f.bx([0.0, 0.45, z], [1.78, 0.034, 0.14], &wood, false);
            }
            for x in [-0.7f32, 0.7] {
                f.bx([x, 0.215, 0.0], [0.05, 0.43, 0.27], &wood, false);
            }
            f.bx([0.0, 0.2, 0.0], [1.4, 0.07, 0.03], &wood, false);
            f.solid(v(0.0, 0.23, 0.0), v(0.88, 0.23, 0.15), 0.0);
        }
        Own::Banner => super::hall::banner(f, v(0.0, 2.55, 0.0), 0.76, 1.75),
        Own::Brazier => {
            // An oil drum with holes knocked in it, and what's left of a few pallets.
            let rust = lm::plain(&kit.steel[1 % kit.steel.len()]);
            f.turned([0.0, 0.0, 0.0], &[(0.0, 0.02), (0.27, 0.0), (0.285, 0.02), (0.275, 0.05), (0.275, 0.25), (0.288, 0.27), (0.275, 0.29), (0.275, 0.62), (0.29, 0.64), (0.26, 0.64), (0.25, 0.5), (0.0, 0.48)], &rust, Some((0.28, 0.64)));
            let glow = lm::plain(&kit.flame);
            f.turned([0.0, 0.485, 0.0], &[(0.235, 0.0), (0.2, 0.03), (0.0, 0.05)], &glow, None);
            for i in 0..9 {
                let a = i as f32 * PI * 2.0 / 9.0;
                let (s, c) = a.sin_cos();
                f.tilted([s * 0.277, 0.15, c * 0.277], Quat::from_rotation_y(a), [0.045, 0.045, 0.006], &glow);
            }
            for i in 0..5 {
                let a = i as f32 * 1.25;
                f.tilted([a.sin() * 0.09, 0.58, a.cos() * 0.09], Quat::from_rotation_y(a) * Quat::from_rotation_x(0.75), [0.05, 0.42, 0.035], &wood);
            }
            f.lights.push((v(0.0, 0.95, 0.0), 1.15, WARM));
        }
        Own::Pendant => {
            if f.high > H {
                f.bar([0.0, H - 0.02, 0.0], [0.0, f.high, 0.0], 0.008, &black);
            }
            f.j.put(Vec3::ZERO, 0.0).pendant(H);
            lit.push((v(0.0, H - 0.75, 0.0), 0.9, BULB));
        }
        Own::WorksLamp => {
            f.j.put(Vec3::ZERO, 0.0).works_lamp(f.high, 0.35 + f.high - H);
            lit.push((v(0.0, H - 0.7, 0.0), 1.0, BULB));
        }
        Own::WallLamp => {
            f.bit("wall_lamp", v(0.0, 2.0, 0.0), 0.0);
            lit.push((v(0.0, 1.95, 0.4), 0.5, BULB));
        }
        Own::Painting => _ = f.j.put(Vec3::ZERO, 0.0).framed(1.5, (0.74, 0.54), k, 0.0),
        Own::BigPainting => _ = f.j.put(Vec3::ZERO, 0.0).framed(1.56, (1.48, 1.02), k, 0.0),
        Own::Poster => {
            let p = f.at(v(0.0, 1.59, 0.006));
            f.b.notice(p, f.o.rot, Vec2::new(0.66, 0.99), k % 16);
        }
        Own::Scrawl => {
            let p = f.at(v(0.0, 1.55, 0.006));
            f.b.notice(p, f.o.rot, Vec2::new(1.58, 0.98), 16 + k % 16);
        }
        Own::Clock => _ = f.j.put(Vec3::ZERO, 0.0).clock(2.0),
        Own::Map => _ = f.j.put(Vec3::ZERO, 0.0).map(),
        Own::Notices => _ = f.j.put(Vec3::ZERO, 0.0).notices(),
        Own::Blackboard => _ = f.j.put(Vec3::ZERO, 0.0).blackboard(1.6),
        Own::Chart => _ = f.j.put(Vec3::ZERO, 0.0).chart(k == 0),
        Own::Stag => f.emblem(v(0.0, 1.6, 0.007), Quat::IDENTITY, 1.45),
        Own::Rug => _ = f.j.put(Vec3::ZERO, 0.0).rug(k, 2.4, 1.7, dice),
        Own::BigRug => _ = f.j.put(Vec3::ZERO, 0.0).rug(k, 3.6, 2.5, dice),
        Own::Globe => {
            f.turned([0.0, 0.0, 0.0], &[(0.0, 0.0), (0.17, 0.0), (0.16, 0.03), (0.03, 0.06), (0.025, 0.58), (0.2, 0.61), (0.22, 0.62), (0.22, 0.64), (0.0, 0.645)], &wood, Some((0.2, 0.65)));
            f.j.put(Vec3::ZERO, 0.0).globe(Vec3::Y * 0.645);
        }
        Own::Bin => _ = f.j.put(Vec3::ZERO, 0.0).bin(dice),
        Own::Plant => {
            let clay = lm::plain(&kit.terracotta);
            f.turned([0.0, 0.0, 0.0], &[(0.0, 0.0), (0.12, 0.0), (0.17, 0.28), (0.185, 0.28), (0.185, 0.33), (0.16, 0.33), (0.155, 0.29), (0.0, 0.29)], &clay, Some((0.18, 0.33)));
            if !kit.weeds.is_empty() {
                for i in 0..5 {
                    let m = &kit.weeds[(t.id as usize + i) % kit.weeds.len()];
                    let a = i as f32 * 1.3;
                    let at = Transform::from_translation(f.at(v(a.sin() * 0.05, 0.28, a.cos() * 0.05))).with_rotation(f.o.rot * Quat::from_rotation_y(a)).with_scale(Vec3::splat(0.9));
                    f.b.piece(m, at, kit.weed_mat.clone(), true);
                }
            }
        }
        Own::Drum => f.prop("barrel", Vec3::ZERO, 0.0),
        Own::Tyres => {
            let h = kit.props["tyre"].size.y.max(0.05);
            for i in 0..3 {
                f.bit("tyre", v(0.02 * (i % 2) as f32, h * i as f32, 0.02 * (i / 2) as f32), i as f32 * 1.1);
            }
            f.solid(v(0.0, h * 1.5, 0.0), v(0.3, h * 1.5, 0.3), 0.0);
        }
        Own::Crates => {
            let h = kit.props["crate"].size.y;
            for i in 0..3 {
                f.bit("crate", v(0.0, h * i as f32, 0.02 * i as f32), 0.12 * (i as f32 - 1.0));
            }
            f.solid(v(0.0, h * 1.5, 0.0), v(0.2, h * 1.5, 0.25), 0.0);
        }
        Own::Boxes => {
            let h = kit.props["box"].size.y;
            for (x, y, z, a) in [(-0.17, 0.0, 0.0, 0.1), (0.2, 0.0, 0.05, -0.2), (0.0, h, 0.0, 0.5)] {
                f.bit("box", v(x, y, z), a);
            }
            f.solid(v(0.0, h, 0.0), v(0.36, h, 0.27), 0.0);
        }
        Own::WarCrate => f.prop("weapon_crate", Vec3::ZERO, 0.0),
        Own::Sandbags => f.piece(Piece::Sandbags, Vec3::ZERO, 0.0),
        Own::Barrier => f.prop("barrier", Vec3::ZERO, 0.0),
        Own::Ladder => f.prop("stepladder", Vec3::ZERO, 0.0),
        Own::Radio => f.piece(Piece::Radio, Vec3::ZERO, 0.0),
        Own::Server => {
            f.pc.put(Vec3::ZERO, 0.0).computer(Rig::Rack, 60 + t.id as u64);
            f.solid(v(0.0, 0.95, 0.0), v(0.3, 0.95, 0.4), 0.0);
        }
        Own::GunPegs | Own::GunBoard => {
            let rows: &[f32] = if t.what == Own::GunPegs { &[1.42] } else { &[1.98, 1.68, 1.38, 1.08] };
            if t.what == Own::GunBoard {
                f.bx([0.0, 1.5, 0.012], [1.36, 1.26, 0.022], &wood, false);
                for y in [0.88f32, 2.12] {
                    f.bx([0.0, y, 0.022], [1.4, 0.05, 0.044], &wood, false);
                }
            }
            for y in rows {
                for x in [-0.26f32, 0.2] {
                    f.bar([x, y - 0.03, 0.0], [x, y - 0.03, 0.1], 0.018, &black);
                    f.bar([x, y - 0.03, 0.1], [x, y + 0.0, 0.12], 0.018, &black);
                }
            }
            for (n, i) in &t.on {
                let y = rows[*n as usize % rows.len()];
                f.shown.push((Transform::from_xyz(0.12, y, 0.075).with_rotation(Quat::from_rotation_y(FRAC_PI_2)), Shown::Gun(i.id, i.mods.clone())));
            }
        }
        Own::Ledge => {
            f.bx([0.0, 1.27, 0.12], [1.0, 0.024, 0.24], &wood, false);
            for s in [-1.0f32, 1.0] {
                f.bx([s * 0.38, 1.21, 0.09], [0.024, 0.1, 0.17], &wood, false);
            }
            for (n, i) in &t.on {
                f.shown.push((Transform::from_xyz(-0.36 + 0.24 * (*n % 4) as f32, 1.284, 0.13), Shown::Thing(i.clone())));
            }
        }
        Own::Case => {
            f.bx([0.0, 0.45, 0.0], [0.56, 0.9, 0.56], &wood, true);
            f.bx([0.0, 0.905, 0.0], [0.6, 0.03, 0.6], &black, false);
            for (x, z) in [(-0.27f32, -0.27f32), (0.27, -0.27), (-0.27, 0.27), (0.27, 0.27)] {
                f.bx([x, 1.11, z], [0.014, 0.4, 0.014], &steel, false);
            }
            f.bx([0.0, 1.312, 0.0], [0.56, 0.012, 0.56], &steel, false);
            let p = f.at(v(0.0, 1.11, 0.0));
            for (x, z, wide, deep) in [(0.0, 0.27, 0.53, 0.004), (0.0, -0.27, 0.53, 0.004), (0.27, 0.0, 0.004, 0.53), (-0.27, 0.0, 0.004, 0.53)] {
                f.b.glass(p + f.o.rot * v(x, 0.0, z), v(wide, 0.39, deep), f.o.yaw, &kit.glass);
            }
            lit.push((v(0.0, 1.27, 0.0), 0.12, TUBE));
            for (_, i) in &t.on {
                f.shown.push((Transform::from_xyz(0.0, 0.922, 0.0), Shown::Thing(i.clone())));
            }
        }
        Own::Cabinet => {
            for s in [-1.0f32, 1.0] {
                f.bx([s * 0.49, 0.99, 0.2], [0.025, 1.98, 0.4], &wood, false);
            }
            f.bx([0.0, 0.99, 0.01], [1.0, 1.98, 0.02], &wood, false);
            for y in [0.0f32, 1.96] {
                f.bx([0.0, y + 0.04, 0.2], [1.0, 0.08, 0.4], &wood, false);
            }
            for i in 0..4 {
                f.bx([0.0, 0.3 + 0.42 * i as f32, 0.2], [0.96, 0.018, 0.37], &trim, false);
            }
            f.solid(v(0.0, 0.99, 0.2), v(0.5, 0.99, 0.2), 0.0);
            lit.push((v(0.0, 1.85, 0.3), 0.18, BULB));
            for (n, i) in &t.on {
                f.shown.push((Transform::from_xyz(-0.36 + 0.24 * (*n % 4) as f32, 0.31 + 0.42 * (*n / 4 + 1) as f32, 0.2), Shown::Thing(i.clone())));
            }
        }
        Own::Dummy => {
            // A tailor's one: a stand, a body with no arms, and a head like an egg.
            let cloth = (kit.sacking.clone(), 0.5);
            f.turned([0.0, 0.0, 0.0], &[(0.0, 0.0), (0.24, 0.0), (0.23, 0.03), (0.03, 0.05), (0.024, 0.9), (0.0, 0.9)], &wood, None);
            let shape = |f: &mut Fit, y: f32, outline: &[(f32, f32)], flat: f32| {
                let at = Transform::from_translation(f.at(v(0.0, y, 0.0))).with_rotation(f.o.rot).with_scale(v(1.0, 1.0, flat));
                f.b.piece(&lm::lathe(outline, 26, cloth.1), at, cloth.0.clone(), true);
            };
            shape(f, 0.86, &[(0.0, 0.0), (0.165, 0.01), (0.17, 0.1), (0.145, 0.24), (0.165, 0.38), (0.195, 0.5), (0.19, 0.58), (0.12, 0.645), (0.06, 0.67), (0.055, 0.74), (0.0, 0.745)], 0.62);
            shape(f, 1.57, &[(0.0, 0.0), (0.045, 0.012), (0.075, 0.07), (0.09, 0.14), (0.08, 0.21), (0.045, 0.25), (0.0, 0.26)], 1.12);
            f.solid(v(0.0, 0.9, 0.0), v(0.18, 0.9, 0.14), 0.0);
            for (_, i) in &t.on {
                f.shown.push((Transform::IDENTITY, Shown::Worn(i.id)));
            }
        }
    }
    if power {
        f.lights.append(&mut lit);
    }
}
