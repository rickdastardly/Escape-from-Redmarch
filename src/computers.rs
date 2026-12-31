//! Computers: on desks in offices and homes, and in racks. They're made of the same boards and tubes
//! as the furniture (`household::Joiner`), but cut from a sheet of their own, some of which is lit
//! (`tools/make_computers.py`). A `Joiner` is told where one goes with `rig`; `household::deliver`
//! puts it there, and what's in it (`mason::Builder::computer`).

use crate::{
    household::{Cut, Joiner},
    items::LootTable,
};
use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::f32::consts::PI;

const LOCKED: Cut = Cut(0.0, 0.0, 1024.0, 576.0, 0.5);
const ACCOUNTS: Cut = Cut(1024.0, 0.0, 1024.0, 576.0, 0.5);
const OFF: Cut = Cut(0.0, 576.0, 512.0, 288.0, 0.5);
const GAME: Cut = Cut(0.0, 864.0, 640.0, 288.0, 0.8);
const FRONT: Cut = Cut(640.0, 576.0, 256.0, 576.0, 0.18);
/// Lit, and not.
const FANS: [Cut; 2] = [Cut(896.0, 576.0, 256.0, 576.0, 0.2), Cut(1152.0, 576.0, 256.0, 576.0, 0.2)];
const INSIDE: [Cut; 2] = [Cut(1408.0, 576.0, 320.0, 320.0, 0.42), Cut(1728.0, 576.0, 320.0, 320.0, 0.42)];
const REAR: Cut = Cut(1408.0, 896.0, 160.0, 320.0, 0.18);
const LID: Cut = Cut(1568.0, 896.0, 160.0, 160.0, 0.2);
const KEYS: [Cut; 2] = [Cut(0.0, 1216.0, 1024.0, 304.0, 0.44), Cut(1024.0, 1216.0, 1024.0, 304.0, 0.44)];
const BLACK: Cut = Cut(0.0, 1952.0, 96.0, 96.0, 1.0);
const PAINTED: Cut = Cut(96.0, 1952.0, 96.0, 96.0, 1.0);
const SILVER: Cut = Cut(192.0, 1952.0, 96.0, 96.0, 1.0);
const MAT: Cut = Cut(288.0, 1952.0, 96.0, 96.0, 1.0);
const NOTES: [Cut; 2] = [Cut(384.0, 1952.0, 96.0, 96.0, 0.08), Cut(480.0, 1952.0, 96.0, 96.0, 0.08)];
const LEADS: [Cut; 2] = [Cut(576.0, 1952.0, 96.0, 96.0, 1.0), Cut(672.0, 1952.0, 96.0, 96.0, 1.0)];
const GREEN: Cut = Cut(768.0, 1952.0, 96.0, 96.0, 1.0);
const BLUE: Cut = Cut(864.0, 1952.0, 96.0, 96.0, 1.0);

/// Drives, a box with a name, two switches, a mesh and a blank.
fn unit(n: usize) -> Cut {
    Cut(1024.0 * (n % 2) as f32, 1520.0 + 144.0 * (n / 2) as f32, 1024.0, 144.0, 0.46)
}

/// Which sort. Whoever uses it sits on its +Z side; `f32` is which side of them (x) the case is on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rig {
    Office(f32),
    /// The same with less room: on a front desk.
    Counter(f32),
    Gaming(f32),
    /// Taller than you are, and it stands on the floor.
    Rack,
}

/// How far to the side a case stands, how far back, and half its size.
const OFFICE: (f32, f32, Vec3) = (0.82, -0.2, Vec3::new(0.088, 0.185, 0.18));
const COUNTER: (f32, f32, Vec3) = (0.45, -0.08, OFFICE.2);
const GAMING: (f32, f32, Vec3) = (0.78, -0.12, Vec3::new(0.105, 0.23, 0.215));
const RACK: Vec3 = Vec3::new(0.3, 1.0, 0.36);

impl Rig {
    pub fn label(self) -> &'static str {
        match self {
            Rig::Office(_) | Rig::Counter(_) => "Computer",
            Rig::Gaming(_) => "Gaming computer",
            Rig::Rack => "Server rack",
        }
    }

    pub fn loot(self) -> (LootTable, (u8, u8)) {
        match self {
            Rig::Office(_) | Rig::Counter(_) => (LootTable::Computer, (4, 2)),
            Rig::Gaming(_) => (LootTable::Gaming, (4, 3)),
            Rig::Rack => (LootTable::Servers, (5, 3)),
        }
    }

    /// What there is of it to bump into and to look at, the case first: the middle of each, and
    /// half its size.
    pub fn solid(self) -> Vec<(Vec3, Vec3)> {
        let case = |s: f32, (x, z, half): (f32, f32, Vec3)| (Vec3::new(s * x, half.y, z), half);
        match self {
            Rig::Office(s) => vec![case(s, OFFICE), (Vec3::new(-s * 0.12, 0.27, -0.2), Vec3::new(0.27, 0.27, 0.06))],
            Rig::Counter(s) => vec![case(s, COUNTER), (Vec3::new(0.0, 0.27, -0.16), Vec3::new(0.27, 0.27, 0.06))],
            Rig::Gaming(s) => vec![case(s, GAMING), (Vec3::new(-s * 0.08, 0.29, -0.2), Vec3::new(0.4, 0.29, 0.09))],
            Rig::Rack => vec![(Vec3::Y * RACK.y, RACK)],
        }
    }
}

/// The time's stopped on one, and the money on the next. Most of them are off.
fn showing(dice: &mut StdRng) -> Cut {
    match dice.random_range(0..10) {
        0..=2 => LOCKED,
        3 => ACCOUNTS,
        _ => OFF,
    }
}

impl Joiner {
    /// One of them, whole.
    pub fn computer(&mut self, rig: Rig, seed: u64) {
        let dice = &mut StdRng::seed_from_u64(seed);
        let wire = |j: &mut Joiner, pts: &[[f32; 3]]| pts.windows(2).for_each(|w| j.rod(w[0].into(), w[1].into(), 0.003, BLACK));
        match rig {
            Rig::Office(s) => {
                let x = -s * 0.12;
                let two = dice.random_bool(0.4);
                let on = showing(dice);
                self.at([x, 0.0, -0.2], dice.random_range(-0.06..0.06), |j| j.monitor(on, dice));
                if two {
                    let on = if on == OFF { OFF } else { showing(dice) };
                    self.at([s * 0.43, 0.0, -0.17], -s * 0.3, |j| j.monitor(on, dice));
                }
                self.at([s * OFFICE.0, 0.0, OFFICE.1], 0.0, |j| j.case(on != OFF));
                self.at([x, 0.0, 0.14], dice.random_range(-0.06..0.06), |j| j.keyboard(KEYS[0]));
                self.at([x + 0.31, 0.0, 0.15], dice.random_range(-0.3..0.3), |j| j.mouse(false));
                wire(self, &[[s * 0.8, 0.05, -0.375], [s * 0.6, 0.004, -0.36], [x, 0.004, -0.33], [x, 0.12, -0.25]]);
            }
            Rig::Counter(s) => {
                let on = showing(dice);
                self.at([0.0, 0.0, -0.16], dice.random_range(-0.1..0.1), |j| j.monitor(on, dice));
                self.at([s * COUNTER.0, 0.0, COUNTER.1], 0.0, |j| j.case(on != OFF));
                self.at([0.0, 0.0, 0.14], dice.random_range(-0.06..0.06), |j| j.keyboard(KEYS[0]));
                self.at([0.29, 0.0, 0.15], dice.random_range(-0.3..0.3), |j| j.mouse(false));
            }
            Rig::Gaming(s) => {
                let on = dice.random_bool(0.45);
                let lit = usize::from(!on);
                let x = -s * 0.08;
                self.face([x, 0.002, 0.16].into(), Vec3::X * 0.4, Vec3::NEG_Z * 0.17, MAT.all(), false);
                self.at([x, 0.0, -0.18], 0.0, |j| j.wide_monitor(if on { GAME } else { OFF }));
                self.at([s * GAMING.0, 0.0, GAMING.1], 0.0, |j| j.gaming_case(s, lit));
                self.at([x - 0.06, 0.003, 0.16], dice.random_range(-0.08..0.08), |j| j.keyboard(KEYS[usize::from(on)]));
                self.at([x + 0.26, 0.003, 0.17], dice.random_range(-0.3..0.3), |j| j.mouse(on));
                self.at([-s * 0.7, 0.0, 0.0], s * 0.5, |j| j.headset());
                wire(self, &[[s * 0.76, 0.06, -0.335], [s * 0.6, 0.004, -0.36], [x, 0.004, -0.34], [x, 0.16, -0.26]]);
            }
            Rig::Rack => self.rack(dice),
        }
    }

    /// Something made standing at the origin, put down over there and turned.
    fn at(&mut self, p: [f32; 3], yaw: f32, make: impl FnOnce(&mut Joiner)) {
        let was = self.frame;
        self.frame = was * Transform::from_translation(p.into()).with_rotation(Quat::from_rotation_y(yaw));
        make(self);
        self.frame = was;
    }

    /// Twenty-four inches of it, on a stand, and now and then a note stuck to it.
    fn monitor(&mut self, on: Cut, dice: &mut StdRng) {
        let (w, h, y) = (0.545, 0.32, 0.345);
        self.bx([0.0, 0.004, 0.0], [0.23, 0.008, 0.19], PAINTED);
        self.bx([0.0, 0.16, -0.045], [0.05, 0.31, 0.016], SILVER);
        self.bx([0.0, 0.3, -0.03], [0.1, 0.1, 0.025], BLACK);
        let was = self.frame;
        self.frame = was * Transform::from_xyz(0.0, y, 0.0).with_rotation(Quat::from_rotation_x(-0.07));
        self.bx([0.0, -0.01, -0.012], [0.36, 0.2, 0.024], BLACK);
        self.bx([0.0, 0.0, 0.004], [w, h, 0.012], BLACK);
        // (Hardly any frame but along the bottom.)
        self.face(Vec3::new(0.0, 0.006, 0.0108), Vec3::X * (w * 0.5 - 0.006), Vec3::Y * (h * 0.5 - 0.011), on.all(), false);
        self.bx([w * 0.5 - 0.03, -h * 0.5 + 0.0045, 0.0105], [0.008, 0.0025, 0.002], if on == OFF { SILVER } else { GREEN });
        for (i, of) in NOTES.into_iter().enumerate() {
            if dice.random_bool(0.22) {
                let p = Vec3::new((i as f32 - 0.5) * 0.4 + dice.random_range(-0.04..0.04), -h * 0.5 - 0.012, 0.0125);
                let q = Quat::from_rotation_z(dice.random_range(-0.12..0.12));
                self.face(p, q * Vec3::X * 0.026, q * Vec3::Y * 0.026, of.all(), false);
            }
        }
        self.frame = was;
    }

    /// One that goes most of the way round you.
    fn wide_monitor(&mut self, on: Cut) {
        let (w, h, y, bend) = (0.81f32, 0.35, 0.37, 1.0f32);
        // Its foot: two legs, spread.
        for s in [-1.0f32, 1.0] {
            self.rod(Vec3::new(0.0, 0.012, -0.08), Vec3::new(s * 0.2, 0.008, 0.08), 0.008, SILVER);
        }
        self.bx([0.0, 0.18, -0.085], [0.06, 0.35, 0.03], BLACK);
        self.bx([0.0, y, -0.06], [0.3, 0.2, 0.05], PAINTED);
        self.bx([0.0, y, -0.086], [0.2, 0.006, 0.003], if on == OFF { SILVER } else { BLUE });
        let round = |u: f32, r: f32| {
            let a = (u - 0.5) * w / bend;
            Vec3::new(a.sin() * r, 0.0, bend - 0.03 - a.cos() * r)
        };
        let side = |lift: f32, r: f32, grow: f32| move |u: f32, v: f32| round(0.5 + (u - 0.5) * grow, r) + Vec3::Y * (lift + y + (0.5 - v) * (h - (1.0 - grow) * w));
        self.drape(14, 1, BLACK.all(), false, side(0.0, bend, 1.0));
        self.drape(14, 1, on.all(), false, side(0.002, bend - 0.003, 0.982));
        // Its back, and its edges.
        self.drape(14, 1, BLACK.all(), false, |u, v| side(0.0, bend + 0.018, 1.0)(1.0 - u, v));
        for s in [-1.0f32, 1.0] {
            self.drape(14, 1, BLACK.all(), false, |u, v| round(u, bend + 0.018 * if s > 0.0 { 1.0 - v } else { v }) + Vec3::Y * (y + s * h * 0.5));
            let p = [0.0, 0.018].map(|d| round(0.5 + s * 0.5, bend + d));
            let along = (p[0] - p[1]) * 0.5 * -s;
            self.face((p[0] + p[1]) * 0.5 + Vec3::Y * y, along, Vec3::Y * h * 0.5, BLACK.all(), false);
        }
    }

    /// The box itself: black, narrow, a mesh down the front of it.
    fn case(&mut self, on: bool) {
        let h = OFFICE.2;
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0f32)] {
            self.bx([x * (h.x - 0.02), 0.004, z * (h.z - 0.03)], [0.022, 0.008, 0.022], BLACK);
        }
        self.cut(Vec3::new(0.0, h.y + 0.004, -0.006), Vec3::new(h.x * 2.0, h.y * 2.0 - 0.008, h.z * 2.0 - 0.012), Quat::IDENTITY, PAINTED, None);
        self.cut(Vec3::new(0.0, h.y + 0.004, h.z - 0.006), Vec3::new(h.x * 2.0 - 0.004, h.y * 2.0 - 0.012, 0.012), Quat::IDENTITY, BLACK, Some(FRONT.all()));
        self.face(Vec3::new(0.0, h.y + 0.004, -h.z - 0.001), Vec3::NEG_X * (h.x - 0.006), Vec3::Y * (h.y - 0.01), REAR.all(), false);
        if on {
            self.bx([0.055, h.y * 2.0 - 0.04, h.z + 0.0005], [0.006, 0.006, 0.002], GREEN);
        }
    }

    /// Fans in the front, and glass in the side of it that faces whoever's sitting there. `lit`: 0
    /// if it's on.
    fn gaming_case(&mut self, s: f32, lit: usize) {
        let h = GAMING.2;
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0f32)] {
            self.bx([x * (h.x - 0.025), 0.008, z * (h.z - 0.04)], [0.034, 0.016, 0.05], BLACK);
        }
        let (mid, tall) = (h.y + 0.008, h.y - 0.008);
        self.bx([0.0, mid, 0.0], [h.x * 2.0 - 0.006, tall * 2.0, h.z * 2.0 - 0.02], PAINTED);
        self.cut(Vec3::new(0.0, mid, h.z - 0.005), Vec3::new(h.x * 2.0, tall * 2.0, 0.012), Quat::IDENTITY, BLACK, Some(FANS[lit].all()));
        self.face(Vec3::new(0.0, mid, -h.z + 0.009), Vec3::NEG_X * (h.x - 0.006), Vec3::Y * (tall - 0.004), REAR.all(), false);
        self.face(Vec3::new(0.0, h.y * 2.0 + 0.001, -0.02), Vec3::X * (h.x - 0.016), Vec3::NEG_Z * (h.z - 0.05), LID.all(), false);
        // (The glass is on the side towards the middle of the desk.)
        self.face(Vec3::new(-s * (h.x - 0.001), mid, -0.004), Vec3::Z * s * (h.z - 0.012), Vec3::Y * (tall - 0.006), INSIDE[lit].all(), false);
    }

    fn keyboard(&mut self, keys: Cut) {
        let was = self.frame;
        self.frame = was * Transform::from_xyz(0.0, 0.012, 0.0).with_rotation(Quat::from_rotation_x(0.05));
        self.bx([0.0, 0.0, 0.0], [0.44, 0.015, 0.134], BLACK);
        self.face(Vec3::Y * 0.0085, Vec3::X * 0.219, Vec3::NEG_Z * 0.066, keys.all(), false);
        self.frame = was;
    }

    fn mouse(&mut self, on: bool) {
        // Turned, then squeezed in at the sides.
        let was = self.frame;
        self.frame = was * Transform::from_rotation(Quat::from_rotation_x(0.05)).with_scale(Vec3::new(0.56, 1.0, 1.0));
        self.round(Vec3::Y * 0.002, &[(0.053, 0.0), (0.056, 0.01), (0.05, 0.022), (0.034, 0.032), (0.0, 0.036)], 16, BLACK);
        self.frame = was;
        self.bx([0.0, 0.034, -0.024], [0.007, 0.008, 0.016], if on { BLUE } else { PAINTED });
    }

    /// Lying on its side by the screen.
    fn headset(&mut self) {
        for s in [-1.0f32, 1.0] {
            self.round(Vec3::new(s * 0.085, 0.0, 0.0), &[(0.0, 0.0), (0.036, 0.0), (0.041, 0.012), (0.041, 0.03), (0.03, 0.042), (0.0, 0.044)], 14, if s > 0.0 { BLACK } else { PAINTED });
        }
        let on = |k: i32| {
            let a = k as f32 / 8.0 * PI;
            Vec3::new(a.cos() * 0.09, 0.022, -0.02 - a.sin() * 0.115)
        };
        for k in 0..8 {
            self.rod(on(k), on(k + 1), 0.009, BLACK);
        }
        self.rod(Vec3::new(0.09, 0.02, 0.03), Vec3::new(0.05, 0.018, 0.11), 0.003, SILVER);
    }

    /// Servers in a frame, most of them still going.
    fn rack(&mut self, dice: &mut StdRng) {
        let h = RACK;
        self.bx([0.0, 0.03, 0.0], [h.x * 2.0, 0.06, h.z * 2.0], BLACK);
        self.bx([0.0, h.y * 2.0 - 0.02, 0.0], [h.x * 2.0, 0.04, h.z * 2.0], BLACK);
        for s in [-1.0f32, 1.0] {
            self.bx([s * (h.x - 0.008), h.y, 0.0], [0.016, h.y * 2.0 - 0.1, h.z * 2.0 - 0.02], PAINTED);
            self.bx([s * (h.x - 0.035), h.y, h.z - 0.03], [0.05, h.y * 2.0 - 0.1, 0.04], BLACK);
        }
        self.bx([0.0, h.y, -h.z + 0.02], [h.x * 2.0 - 0.03, h.y * 2.0 - 0.1, 0.012], PAINTED);
        self.bx([0.0, h.y, h.z - 0.2], [h.x * 2.0 - 0.04, h.y * 2.0 - 0.1, 0.01], BLACK);
        const EACH: f32 = 0.0665;
        for i in 0..28 {
            // Switches at the top, and room left at the bottom.
            let of = match i {
                0..3 => 5,
                25 | 26 => 2 + (i - 25),
                _ => [0, 0, 1, 1, 4, 4, 5][dice.random_range(0..7)],
            };
            let out = if of == 5 { 0.0 } else { dice.random_range(0.0..0.008) };
            self.cut(Vec3::new(0.0, 0.066 + EACH * (i as f32 + 0.5), h.z - 0.055 + out), Vec3::new(0.482, EACH - 0.003, 0.05), Quat::IDENTITY, PAINTED, Some(unit(of).all()));
        }
        // Leads, down from the switches.
        for i in 0..7 {
            let (x, y) = (dice.random_range(-0.19..0.19), 0.066 + EACH * 25.4);
            let (s, down) = (if x < 0.0 { -1.0 } else { 1.0 }, dice.random_range(0.3..1.3));
            let z = h.z - 0.02;
            let side = s * (0.236 + i as f32 * 0.002);
            let pts = [Vec3::new(x, y, z), Vec3::new(x + s * 0.02, y - 0.05, z + 0.03), Vec3::new(side, y - 0.09, z + 0.018), Vec3::new(side, y - down, z + 0.018), Vec3::new(side - s * 0.05, y - down - 0.04, z + 0.002)];
            for w in pts.windows(2) {
                self.rod(w[0], w[1], 0.0035, LEADS[i % 2]);
            }
        }
    }
}
