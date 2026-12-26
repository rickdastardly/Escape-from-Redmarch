//! What makes a base a place to live: a bed, things to train on, fences with a gate in them, cases
//! for what's worth keeping, and a plot to grow food in. The shapes are here, in the terms of
//! `carpentry.rs`; `building.rs` places them, `gym.rs` is what you do with the training things.

use crate::{
    building::{CELL, Make, Piece, Structure},
    carpentry::{Form, Stuff, Work},
    goods,
    items::{Inventory, Item, ItemId, LootBox},
};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How high a fence stands, and how far it goes into the ground so that it can cross a slope.
pub const FENCE: f32 = 2.35;
const ROOTS: f32 = 1.2;
/// How far a panel stops short of the posts.
const PANEL: f32 = CELL * 0.5 - 0.1;
/// Where the hinges of a gate are, and how wide and high its leaf is.
pub const GATE_HINGE: f32 = -1.38;
pub const GATE: Vec2 = Vec2::new(2.76, 2.1);
/// The sill of a farm plot, and the earth in it.
const PLOT: Vec2 = Vec2::new(2.5, 1.5);
const EARTH: f32 = 0.2;

/// A storage piece: what it's called when it's open, its size, and which case's rule says what
/// goes in it (`goods::takes`).
pub fn storage(piece: Piece) -> Option<(&'static str, u8, u8, Option<ItemId>)> {
    let (rw, rh) = crate::rack::GRID;
    Some(match piece {
        Piece::Storage => ("Storage box", 6, 5, None),
        Piece::GunRack => ("Gun rack", rw, rh, None),
        Piece::WeaponCrate => ("Weapon crate", 10, 9, Some(ItemId::WeaponCase)),
        Piece::AmmoLocker => ("Ammunition crates", 8, 9, Some(ItemId::AmmoCase)),
        Piece::MedCabinet => ("Medicine cabinet", 7, 8, Some(ItemId::MedCase)),
        Piece::Strongroom => ("Safe", 7, 8, Some(ItemId::StrongBox)),
        Piece::KeyBoard => ("Key board", HOOKS.0, HOOKS.1, Some(ItemId::KeyCase)),
        _ => return None,
    })
}

/// What it's called and how big it is once it's been built better.
pub fn room(piece: Piece, make: Make) -> Option<(&'static str, u8, u8)> {
    let (name, w, h, _) = storage(piece)?;
    Some(match (piece, make) {
        (Piece::Storage, Make::Stone) => ("Iron-bound box", 8, 7),
        (Piece::Storage, Make::Steel) => ("Steel chest", 10, 9),
        _ => (name, w, h),
    })
}

/// An empty one, or one with what was saved in it.
pub fn stored(piece: Piece, make: Make, saved: Option<crate::items::Grid>) -> Option<LootBox> {
    let only = storage(piece)?.3;
    let (name, w, h) = room(piece, make)?;
    let mut b = LootBox::open(name, w, h, vec![]);
    if let Some(g) = saved {
        b.grid = crate::items::Grid { w: g.w.max(w), h: g.h.max(h), ..g };
    }
    b.grid.only = only;
    Some(b)
}

// --- shapes -------------------------------------------------------------------------------------

impl Work {
    /// A block in a plain colour.
    fn tinted(&mut self, s: Stuff, lo: Vec3, hi: Vec3, tint: Vec3) {
        self.colour(s, tint, |f| f.block(lo, hi, 1.0, false, 1.0));
    }

    /// Whatever `make` adds, in a plain colour.
    fn colour(&mut self, s: Stuff, tint: Vec3, make: impl FnOnce(&mut Form)) {
        let f = self.of(s);
        let from = f.col.len();
        make(f);
        for c in &mut f.col[from..] {
            (c[0], c[1], c[2]) = (c[0] * tint.x, c[1] * tint.y, c[2] * tint.z);
        }
    }
}

const OXBLOOD: Vec3 = Vec3::new(0.17, 0.035, 0.026);
const RUBBER: Vec3 = Vec3::new(0.018, 0.018, 0.02);

/// Adds to `w` if the piece is one of these.
pub fn shape(w: &mut Work, piece: Piece, make: Make) {
    match piece {
        Piece::Fence => fence(w, make),
        Piece::Gate => gate(w, make),
        Piece::Bed => bed(w),
        Piece::PunchBag => punch_bag(w),
        Piece::WeightBench => weight_bench(w),
        Piece::PullUpBar => pull_up_bar(w),
        Piece::KeyBoard => key_board(w),
        Piece::MedCabinet => {
            // A green cross on the door: the only thing about a cupboard that says what's in it.
            let (c, z, g) = (Vec3::new(0.29, 0.62, 0.0), 0.262, Vec3::new(0.02, 0.2, 0.07));
            for h in [Vec2::new(0.11, 0.036), Vec2::new(0.036, 0.11)] {
                w.tinted(Stuff::Paint, c + Vec3::new(-h.x, -h.y, z - 0.03), c + Vec3::new(h.x, h.y, z), g);
            }
        }
        Piece::FarmPlot => plot(w),
        _ => {}
    }
}

fn fence(w: &mut Work, make: Make) {
    let id = Quat::IDENTITY;
    match make {
        Make::Wood | Make::Bound => {
            // Split logs with their tops cut to a point, side by side, and two rails behind.
            let n = 17;
            let step = PANEL * 2.0 / n as f32;
            for i in 0..n {
                let f = w.of(Stuff::Planks);
                let (a, b) = (crate::carpentry::chance(i, 71), crate::carpentry::chance(i, 72));
                let x = -PANEL + (i as f32 + 0.5) * step;
                let top = FENCE - 0.16 + a * 0.14;
                let r = step * (0.5 + 0.05 * b);
                f.pole(Vec3::new(x, -ROOTS, (b - 0.5) * 0.03), Vec3::new(x, top, (a - 0.5) * 0.03), r, r * 0.93);
                f.pole(Vec3::new(x, top, (a - 0.5) * 0.03), Vec3::new(x, top + 0.17, (a - 0.5) * 0.03), r * 0.93, 0.014);
            }
            for y in [0.55, 1.75] {
                w.of(Stuff::Planks).board(Vec3::new(0.0, y, -0.115), Vec3::new(PANEL * 2.0, 0.13, 0.055), id);
                for x in [-0.95, 0.0, 0.95] {
                    w.bar(Vec3::new(x - 0.013, y - 0.013, -0.15), Vec3::new(x + 0.013, y + 0.013, -0.14));
                }
            }
        }
        Make::Stone => {
            w.of(Stuff::Stone).block(Vec3::new(-PANEL, -ROOTS, -0.17), Vec3::new(PANEL, FENCE - 0.1, 0.17), 1.9, false, 1.0);
            // Coping stones, no two the same height.
            let n = 6;
            for i in 0..n {
                let (x, s) = (-PANEL + i as f32 * PANEL * 2.0 / n as f32, PANEL * 2.0 / n as f32);
                let up = 0.02 * crate::carpentry::chance(i, 73);
                w.of(Stuff::Stone).block(Vec3::new(x + 0.006, FENCE - 0.1, -0.215), Vec3::new(x + s - 0.006, FENCE + up, 0.215), 1.9, false, 0.86);
            }
        }
        Make::Steel | Make::Armour => {
            w.of(Stuff::Steel).block(Vec3::new(-PANEL, -ROOTS, -0.03), Vec3::new(PANEL, FENCE - 0.2, 0.03), 1.5, true, 0.95);
            for y in [0.3, 1.15, FENCE - 0.24] {
                w.bar(Vec3::new(-PANEL, y - 0.04, -0.08), Vec3::new(PANEL, y + 0.04, -0.03));
            }
            // Arms leaning out over the top, with wire strung along them.
            for x in [-1.2, 0.0, 1.2] {
                w.of(Stuff::Iron).pole(Vec3::new(x, FENCE - 0.32, 0.0), Vec3::new(x, FENCE + 0.24, 0.26), 0.018, 0.014);
            }
            for k in 0..3 {
                let t = 0.45 + k as f32 * 0.26;
                let at = |x: f32| Vec3::new(x, FENCE - 0.32 + 0.56 * t, 0.26 * t);
                w.of(Stuff::Iron).pole(at(-PANEL), at(PANEL), 0.004, 0.004);
                for i in 0..18 {
                    let c = at(-PANEL + 0.08 + i as f32 * 0.158);
                    let lean = Vec3::new(0.018, 0.026, 0.01) * if i % 2 == 0 { 1.0 } else { -1.0 };
                    w.of(Stuff::Iron).pole(c - lean, c + lean, 0.0035, 0.0015);
                    w.of(Stuff::Iron).pole(c - lean.zyx(), c + lean.zyx(), 0.0035, 0.0015);
                }
            }
        }
    }
}

/// What stands at each end of a fence.
pub fn fence_post(w: &mut Work, make: Make) {
    match make {
        Make::Wood | Make::Bound => {
            let f = w.of(Stuff::Planks);
            f.pole(Vec3::new(0.0, -ROOTS, 0.0), Vec3::new(0.0, FENCE + 0.12, 0.0), 0.135, 0.125);
            f.pole(Vec3::new(0.0, FENCE + 0.12, 0.0), Vec3::new(0.0, FENCE + 0.3, 0.0), 0.125, 0.02);
        }
        Make::Stone => {
            w.of(Stuff::Stone).block(Vec3::new(-0.25, -ROOTS, -0.25), Vec3::new(0.25, FENCE + 0.16, 0.25), 1.9, false, 0.95);
            w.of(Stuff::Stone).block(Vec3::new(-0.3, FENCE + 0.16, -0.3), Vec3::new(0.3, FENCE + 0.26, 0.3), 1.9, false, 0.85);
        }
        Make::Steel | Make::Armour => w.bar(Vec3::new(-0.09, -ROOTS, -0.09), Vec3::new(0.09, FENCE + 0.06, 0.09)),
    }
}

/// The leaf of a gate, its hinge side at x = 0 and its foot at y = 0.
fn gate(w: &mut Work, make: Make) {
    let id = Quat::IDENTITY;
    let (wide, high) = (GATE.x, GATE.y);
    if make <= Make::Bound {
        w.boarding([0.0, wide, 0.12, high], 0.0, 0.045, true);
        for y in [0.36, high * 0.52, high - 0.22] {
            w.of(Stuff::Planks).board(Vec3::new(wide * 0.5, y, -0.05), Vec3::new(wide, 0.16, 0.055), id);
        }
        w.beam(Vec3::new(0.1, 0.42, -0.05), Vec3::new(wide - 0.12, high * 0.52 - 0.06, -0.05), 0.13, 0.05);
        w.beam(Vec3::new(0.1, high * 0.52 + 0.06, -0.05), Vec3::new(wide - 0.12, high - 0.28, -0.05), 0.13, 0.05);
    } else {
        w.of(Stuff::Steel).block(Vec3::new(0.0, 0.1, -0.02), Vec3::new(wide, high, 0.02), 1.5, true, 0.95);
        for y in [0.13, high * 0.5, high - 0.04] {
            w.bar(Vec3::new(0.0, y - 0.04, -0.06), Vec3::new(wide, y + 0.04, 0.045));
        }
        for x in [0.04, wide * 0.5, wide - 0.04] {
            w.bar(Vec3::new(x - 0.04, 0.1, -0.06), Vec3::new(x + 0.04, high, 0.045));
        }
    }
    match make {
        Make::Bound => {
            for y in [0.24, high * 0.34, high * 0.66, high - 0.1] {
                w.strap([0.0, wide, y - 0.045, y + 0.045], 0.03, 0.3);
            }
        }
        Make::Armour => {
            w.plates([0.1, wide * 0.5 - 0.06, 0.2, high - 0.1], 0.07);
            w.plates([wide * 0.5 + 0.06, wide - 0.1, 0.2, high - 0.1], 0.07);
        }
        _ => {}
    }
    // Strap hinges, and a bar to draw across with a ring to pull it by.
    for y in [0.36, high - 0.22] {
        w.bar(Vec3::new(-0.04, y - 0.04, 0.024), Vec3::new(0.95, y + 0.04, 0.05));
        for i in 0..4 {
            let x = 0.12 + i as f32 * 0.23;
            w.bar(Vec3::new(x - 0.014, y - 0.014, 0.05), Vec3::new(x + 0.014, y + 0.014, 0.06));
        }
    }
    w.bar(Vec3::new(wide - 0.72, 1.06, -0.115), Vec3::new(wide + 0.02, 1.13, -0.08));
    for z in [-0.125, 0.075] {
        w.of(Stuff::Iron).pole(Vec3::new(wide - 0.3, 0.9, z), Vec3::new(wide - 0.3, 1.24, z), 0.013, 0.013);
    }
    for y in [0.92, 1.22] {
        w.bar(Vec3::new(wide - 0.315, y - 0.013, -0.125), Vec3::new(wide - 0.285, y + 0.013, 0.075));
    }
}


pub fn bed(w: &mut Work) {
    let id = Quat::IDENTITY;
    let (hw, hl) = (0.52, 1.02);
    // Head at -z.
    for (z, top) in [(-hl, 1.02), (hl, 0.62)] {
        for x in [-hw, hw] {
            w.of(Stuff::Planks).board(Vec3::new(x, top * 0.5, z), Vec3::new(0.075, top, 0.075), id);
        }
        let boards = if z < 0.0 { 3 } else { 1 };
        for i in 0..boards {
            w.of(Stuff::Planks).board(Vec3::new(0.0, top - 0.09 - i as f32 * 0.17, z), Vec3::new(hw * 2.0 - 0.07, 0.155, 0.032), id);
        }
    }
    for x in [-hw, hw] {
        w.of(Stuff::Planks).board(Vec3::new(x, 0.3, 0.0), Vec3::new(0.035, 0.16, hl * 2.0 - 0.07), id);
    }
    for i in 0..9 {
        w.of(Stuff::Planks).board(Vec3::new(0.0, 0.33, -0.9 + i as f32 * 0.225), Vec3::new(hw * 2.0 - 0.04, 0.02, 0.1), id);
    }
    let f = w.of(Stuff::Cloth);
    f.bag(Vec3::new(0.0, 0.43, 0.0), Vec3::new(1.0, 0.2, 1.98), 0.0, Vec3::new(0.62, 0.58, 0.48));
    f.bag(Vec3::new(0.01, 0.565, -0.76), Vec3::new(0.66, 0.15, 0.38), 0.04, Vec3::new(0.74, 0.71, 0.63));
    // An army blanket, turned down at the top and hanging over the sides.
    f.bag(Vec3::new(0.0, 0.445, 0.24), Vec3::new(1.09, 0.255, 1.5), 0.0, Vec3::new(0.16, 0.17, 0.115));
    f.bag(Vec3::new(0.0, 0.56, -0.47), Vec3::new(1.07, 0.06, 0.26), 0.0, Vec3::new(0.66, 0.63, 0.55));
    // Its stripe.
    f.bag(Vec3::new(0.0, 0.448, 0.76), Vec3::new(1.095, 0.257, 0.09), 0.0, Vec3::new(0.4, 0.09, 0.06));
}

/// Where the bag hangs, from its frame's middle.
pub const PUNCH: Vec3 = Vec3::new(0.0, 1.28, 0.0);

fn punch_bag(w: &mut Work) {
    // Two trestles and a beam between them.
    for x in [-0.92, 0.92] {
        for z in [-0.62, 0.62] {
            w.beam(Vec3::new(x, 0.0, z), Vec3::new(x, 2.36, z * 0.08), 0.1, 0.1);
        }
        w.of(Stuff::Planks).board(Vec3::new(x, 0.62, 0.0), Vec3::new(0.045, 0.11, 0.98), Quat::IDENTITY);
    }
    w.of(Stuff::Planks).board(Vec3::new(0.0, 2.41, 0.0), Vec3::new(2.14, 0.13, 0.13), Quat::IDENTITY);
    for s in [-1.0f32, 1.0] {
        w.beam(Vec3::new(s * 0.9, 1.82, 0.0), Vec3::new(s * 0.42, 2.35, 0.0), 0.075, 0.05);
    }
    // A chain from the beam to a ring over the bag, and four straps down to it.
    for i in 0..7 {
        let y = 2.34 - i as f32 * 0.05;
        let r = if i % 2 == 0 { Vec3::X } else { Vec3::Z } * 0.011;
        for s in [-1.0, 1.0] {
            w.of(Stuff::Iron).pole(Vec3::Y * y + r * s, Vec3::Y * (y - 0.055) + r * s, 0.0045, 0.0045);
        }
    }
    for i in 0..4 {
        let a = i as f32 * FRAC_PI_2 + 0.4;
        w.colour(Stuff::Cloth, RUBBER * 2.0, |f| f.pole(Vec3::Y * 2.0, Vec3::new(a.cos() * 0.15, 1.84, a.sin() * 0.15), 0.011, 0.011));
    }
    let c = PUNCH - Vec3::Y * 0.56;
    w.colour(Stuff::Leather, OXBLOOD, |f| {
        f.turned(c, &[(0.0, 0.0), (0.005, 0.12), (0.03, 0.165), (0.1, 0.183), (0.3, 0.187), (0.45, 0.181), (0.6, 0.179), (0.8, 0.177), (1.04, 0.172), (1.1, 0.158), (1.12, 0.12), (1.12, 0.0)], 1, 1.0);
    });
    // Tape round the middle where it's split.
    w.colour(Stuff::Cloth, Vec3::splat(0.3), |f| f.turned(c, &[(0.52, 0.18), (0.521, 0.1845), (0.619, 0.1835), (0.62, 0.178)], 1, 1.0));
}

/// Where the bar lies in its rests.
pub const BENCH_BAR: Vec3 = Vec3::new(0.0, 1.06, -0.5);

fn weight_bench(w: &mut Work) {
    let id = Quat::IDENTITY;
    // The bench: a padded board on a timber frame.
    for z in [-0.55, 0.6] {
        for x in [-0.17, 0.17] {
            w.of(Stuff::Planks).board(Vec3::new(x, 0.2, z), Vec3::new(0.07, 0.4, 0.07), id);
        }
        w.of(Stuff::Planks).board(Vec3::new(0.0, 0.1, z), Vec3::new(0.3, 0.07, 0.04), id);
    }
    w.of(Stuff::Planks).board(Vec3::new(0.0, 0.42, 0.02), Vec3::new(0.36, 0.045, 1.42), id);
    w.colour(Stuff::Leather, OXBLOOD, |f| f.bag(Vec3::new(0.0, 0.475, 0.02), Vec3::new(0.35, 0.085, 1.38), 0.0, Vec3::ONE));
    // The uprights and the rests they end in.
    for x in [-0.52, 0.52] {
        w.of(Stuff::Planks).board(Vec3::new(x, 0.5, -0.5), Vec3::new(0.08, 1.0, 0.08), id);
        w.of(Stuff::Planks).board(Vec3::new(x, 0.03, -0.42), Vec3::new(0.08, 0.06, 0.62), id);
        w.of(Stuff::Steel).block(Vec3::new(x - 0.02, 1.0, -0.55), Vec3::new(x + 0.02, 1.02, -0.45), 1.5, true, 0.8);
        for z in [-0.55, -0.458] {
            w.of(Stuff::Steel).block(Vec3::new(x - 0.02, 1.0, z - 0.008), Vec3::new(x + 0.02, 1.09, z + 0.008), 1.5, true, 0.8);
        }
    }
    w.of(Stuff::Planks).board(Vec3::new(0.0, 0.3, -0.5), Vec3::new(0.98, 0.08, 0.04), id);
    barbell(w, BENCH_BAR);
    // Two more weights leaning on an upright.
    for (k, r) in [(0, 0.15), (1, 0.11)] {
        let at = Vec3::new(0.62 + k as f32 * 0.06, r, -0.28);
        w.of(Stuff::Stone).pole(at - Vec3::X * 0.024, at + Vec3::X * 0.024, r, r);
    }
}

/// A scaffold pole with weights cast in concrete on it, which is what there is.
fn barbell(w: &mut Work, at: Vec3) {
    w.of(Stuff::Iron).pole(at - Vec3::X * 0.92, at + Vec3::X * 0.92, 0.0145, 0.0145);
    for s in [-1.0f32, 1.0] {
        for (k, r, t) in [(0.0, 0.2, 0.05), (1.0, 0.2, 0.05), (2.15, 0.13, 0.035)] {
            plate(w, at + Vec3::X * s * (0.62 + k * 0.058), r, t);
        }
        w.of(Stuff::Iron).pole(at + Vec3::X * s * 0.79, at + Vec3::X * s * 0.82, 0.026, 0.026);
    }
}

fn plate(w: &mut Work, at: Vec3, r: f32, thick: f32) {
    let t = Vec3::X * thick * 0.5;
    w.colour(Stuff::Paint, Vec3::new(0.04, 0.042, 0.046), |f| {
        f.pole(at - t, at + t, r, r);
        f.pole(at - t * 1.3, at + t * 1.3, r * 0.35, r * 0.35);
    });
    w.colour(Stuff::Paint, Vec3::new(0.27, 0.055, 0.03), |f| f.pole(at - t * 1.04, at + t * 1.04, r * 0.86, r * 0.86));
    w.colour(Stuff::Paint, Vec3::new(0.05, 0.05, 0.055), |f| f.pole(at - t * 1.08, at + t * 1.08, r * 0.76, r * 0.76));
}

/// How high the bar is.
pub const PULL_UP: f32 = 2.28;

fn pull_up_bar(w: &mut Work) {
    for x in [-0.68, 0.68] {
        w.of(Stuff::Planks).board(Vec3::new(x, 1.2, 0.0), Vec3::new(0.115, 2.4, 0.115), Quat::IDENTITY);
        w.of(Stuff::Planks).board(Vec3::new(x, 0.05, 0.0), Vec3::new(0.1, 0.1, 1.24), Quat::IDENTITY);
        for z in [-0.54, 0.54] {
            w.beam(Vec3::new(x, 0.08, z), Vec3::new(x, 0.86, 0.0), 0.08, 0.05);
        }
    }
    w.of(Stuff::Iron).pole(Vec3::new(-0.78, PULL_UP, 0.0), Vec3::new(0.78, PULL_UP, 0.0), 0.017, 0.017);
    // Tape where the hands go.
    for s in [-1.0f32, 1.0] {
        w.colour(Stuff::Cloth, Vec3::splat(0.28), |f| f.pole(Vec3::new(s * 0.2, PULL_UP, 0.0), Vec3::new(s * 0.4, PULL_UP, 0.0), 0.021, 0.021));
        // Dip handles lower down, on the way out.
        w.of(Stuff::Iron).pole(Vec3::new(s * 0.68, 1.12, 0.0), Vec3::new(s * 0.68, 1.12, 0.5), 0.018, 0.018);
        w.beam(Vec3::new(s * 0.68, 0.72, 0.04), Vec3::new(s * 0.68, 1.1, 0.42), 0.05, 0.04);
    }
}

/// The hooks on a key board, across and down, and where the first is.
pub const HOOKS: (u8, u8) = (8, 6);
fn hook(x: u8, y: u8) -> Vec3 {
    Vec3::new(-0.42 + x as f32 * 0.12, 1.66 - y as f32 * 0.14, -0.045)
}

fn key_board(w: &mut Work) {
    let id = Quat::IDENTITY;
    for x in [-0.46, 0.46] {
        w.of(Stuff::Planks).board(Vec3::new(x, 0.93, -0.1), Vec3::new(0.075, 1.86, 0.045), id);
        w.of(Stuff::Planks).board(Vec3::new(x, 0.035, 0.0), Vec3::new(0.075, 0.07, 0.36), id);
    }
    // A felt-covered board in a frame, with a shelf under it and a little roof.
    w.boarding([-0.52, 0.52, 0.84, 1.8], -0.075, 0.022, false);
    w.tinted(Stuff::Cloth, Vec3::new(-0.48, 0.88, -0.066), Vec3::new(0.48, 1.76, -0.058), Vec3::new(0.045, 0.085, 0.055));
    w.of(Stuff::Planks).board(Vec3::new(0.0, 1.82, -0.05), Vec3::new(1.12, 0.035, 0.14), id);
    w.of(Stuff::Planks).board(Vec3::new(0.0, 0.83, -0.02), Vec3::new(1.08, 0.03, 0.18), id);
    for y in 0..HOOKS.1 {
        for x in 0..HOOKS.0 {
            let c = hook(x, y);
            w.of(Stuff::Iron).pole(c - Vec3::Z * 0.014, c + Vec3::Z * 0.016, 0.0032, 0.0032);
            w.of(Stuff::Iron).pole(c + Vec3::Z * 0.016, c + Vec3::new(0.0, 0.014, 0.02), 0.0032, 0.0026);
            w.tinted(Stuff::Paint, c + Vec3::new(-0.012, 0.022, -0.013), c + Vec3::new(0.012, 0.036, -0.0115), Vec3::new(0.6, 0.55, 0.4));
        }
    }
}

/// A key hanging by its bow, with a tag: brass and paper, or red for a marked one.
fn key(marked: bool) -> Vec<(Stuff, Mesh)> {
    let mut w = Work::default();
    let brass = Vec3::new(0.45, 0.28, 0.08);
    let metal = if marked { Vec3::new(0.16, 0.15, 0.14) } else { brass };
    w.colour(Stuff::Paint, metal, |f| {
        for i in 0..10 {
            let p = |k: f32| Vec3::new((k / 10.0 * TAU).sin() * 0.013, -0.012 + (k / 10.0 * TAU).cos() * 0.013, 0.012);
            f.pole(p(i as f32), p(i as f32 + 1.0), 0.0032, 0.0032);
        }
        f.pole(Vec3::new(0.0, -0.025, 0.012), Vec3::new(0.0, -0.074, 0.012), 0.0032, 0.003);
        for (y, l) in [(-0.057, 0.012), (-0.066, 0.015)] {
            f.block(Vec3::new(0.0, y - 0.003, 0.0105), Vec3::new(l, y + 0.003, 0.0135), 1.0, false, 1.0);
        }
    });
    let tag = if marked { Vec3::new(0.42, 0.02, 0.015) } else { Vec3::new(0.55, 0.5, 0.36) };
    w.tinted(Stuff::Paint, Vec3::new(-0.034, -0.062, 0.007), Vec3::new(-0.008, -0.022, 0.009), tag);
    w.done()
}

fn plot(w: &mut Work) {
    let id = Quat::IDENTITY;
    let (x, z) = (PLOT.x * 0.5, PLOT.y * 0.5);
    for s in [-1.0, 1.0] {
        w.of(Stuff::Planks).board(Vec3::new(0.0, 0.08, s * z), Vec3::new(PLOT.x + 0.05, 0.32, 0.05), id);
        w.of(Stuff::Planks).board(Vec3::new(s * x, 0.08, 0.0), Vec3::new(0.05, 0.32, PLOT.y - 0.05), id);
        for t in [-1.0, 1.0] {
            w.of(Stuff::Planks).board(Vec3::new(s * (x - 0.05), 0.1, t * (z - 0.05)), Vec3::new(0.07, 0.36, 0.07), id);
        }
    }
    // Earth in three ridges.
    const N: usize = 30;
    const M: usize = 24;
    let y = |i: usize, j: usize| {
        let v = j as f32 / M as f32;
        let rough = crate::carpentry::chance((i * 41 + j) as u32, 74) * 0.028;
        EARTH - 0.05 + 0.065 * (v * 3.0 * TAU - FRAC_PI_2).sin() + rough
    };
    let f = w.of(Stuff::Soil);
    let base = f.pos.len() as u32;
    let at = |i: usize, j: usize| Vec3::new((i as f32 / N as f32 - 0.5) * (PLOT.x - 0.05), y(i, j), (j as f32 / M as f32 - 0.5) * (PLOT.y - 0.05));
    for j in 0..=M {
        for i in 0..=N {
            let p = at(i, j);
            let dx = at((i + 1).min(N), j) - at(i.saturating_sub(1), j);
            let dz = at(i, (j + 1).min(M)) - at(i, j.saturating_sub(1));
            let n = dz.cross(dx).normalize_or(Vec3::Y);
            f.pos.push(p.to_array());
            f.nrm.push(n.to_array());
            f.uv.push([p.x / 1.3, p.z / 1.3]);
            // Damp and dark in the furrows.
            let s = 0.6 + 0.5 * ((p.y - EARTH + 0.12) / 0.16).clamp(0.0, 1.0);
            f.col.push([s, s, s, 1.0]);
        }
    }
    let row = N as u32 + 1;
    for j in 0..M as u32 {
        for i in 0..N as u32 {
            let a = base + j * row + i;
            f.idx.extend_from_slice(&[a, a + row, a + 1, a + 1, a + row, a + row + 1]);
        }
    }
}

/// A leaf: from `at` along `out`, bending over, `len` long and `wide` across, cupped up at its
/// edges. Seen from both sides.
fn leaf(f: &mut Form, at: Vec3, out: Vec3, rise: f32, len: f32, wide: f32, tint: Vec3) {
    const N: usize = 5;
    let side = out.cross(Vec3::Y).normalize_or(Vec3::X);
    let base = f.pos.len() as u32;
    for i in 0..=N {
        let t = i as f32 / N as f32;
        // Up first, then over.
        let a = rise - t * 1.15;
        let mid = at + (out * a.cos().max(0.2) + Vec3::Y * a.sin() * 0.8) * len * t;
        let half = wide * 0.5 * (t * PI * 0.93 + 0.12).sin().max(0.05);
        for (k, s) in [-1.0f32, 0.0, 1.0].into_iter().enumerate() {
            let wave = 0.12 * wide * (t * 19.0 + s * 2.0).sin() * s.abs();
            f.pos.push((mid + side * s * half + Vec3::Y * (s.abs() * half * 0.35 + wave)).to_array());
            f.nrm.push((Vec3::Y + out * 0.25 - side * s * 0.45).normalize().to_array());
            f.uv.push([k as f32 * 0.5, t]);
            // The rib is pale, and it's darker down in the heart.
            let shade = (0.55 + 0.55 * t) * if s == 0.0 { 1.25 } else { 1.0 };
            f.col.push([tint.x * shade, tint.y * shade, tint.z * shade, 1.0]);
        }
    }
    for i in 0..N as u32 {
        for k in 0..2 {
            let a = base + i * 3 + k;
            f.idx.extend_from_slice(&[a, a + 1, a + 3, a + 3, a + 1, a + 4]);
        }
    }
}

/// A bed's worth of plants, full grown: cabbages and beet, or potatoes.
fn crop(potatoes: bool) -> Vec<(Stuff, Mesh)> {
    let mut w = Work::default();
    let mut n = 0u32;
    for row in 0..3 {
        for k in 0..6 {
            n += 1;
            let r = |s: u32| crate::carpentry::chance(n, 80 + s);
            let c = Vec3::new(-1.02 + k as f32 * 0.41 + (r(0) - 0.5) * 0.08, EARTH - 0.01, (row as f32 - 1.0) * 0.48 + (r(1) - 0.5) * 0.05);
            let f = w.of(Stuff::Leaf);
            let big = 0.85 + 0.3 * r(2);
            if potatoes {
                // Stalks with leaves in pairs up them.
                for s in 0..5 {
                    let a = s as f32 / 5.0 * TAU + r(3) * 3.0;
                    let lean = Vec3::new(a.cos(), 0.0, a.sin());
                    for l in 0..5 {
                        let t = (l as f32 + 1.0) / 5.0;
                        let p = c + lean * 0.13 * t * big + Vec3::Y * 0.33 * t * big;
                        for side in [-0.9, 0.9] {
                            let b = a + side + l as f32 * 0.7;
                            leaf(f, p, Vec3::new(b.cos(), 0.0, b.sin()), 0.5, 0.16 * big, 0.085 * big, Vec3::new(0.075, 0.17, 0.035));
                        }
                    }
                }
            } else if row == 1 {
                // Beet: tall leaves with dark red ribs.
                for s in 0..9 {
                    let a = s as f32 * 2.4 + r(3) * 3.0;
                    leaf(f, c, Vec3::new(a.cos(), 0.0, a.sin()), 1.25, (0.26 + 0.1 * r(4)) * big, 0.11 * big, Vec3::new(0.12, 0.13, 0.05));
                }
            } else {
                // Cabbage: a rosette, tighter and paler towards a round heart.
                for s in 0..16 {
                    let t = s as f32 / 16.0;
                    let a = s as f32 * 2.4 + r(3) * 3.0;
                    leaf(f, c + Vec3::Y * 0.05 * t, Vec3::new(a.cos(), 0.0, a.sin()), 0.55 + t * 0.95, (0.27 - 0.12 * t) * big, (0.25 - 0.09 * t) * big, Vec3::new(0.09, 0.2, 0.1).lerp(Vec3::new(0.27, 0.42, 0.18), t));
                }
            }
        }
    }
    w.done()
}

/// Collision boxes, as `carpentry::boxes`.
pub fn boxes(piece: Piece) -> Vec<(Vec3, Vec3)> {
    let b = |c: [f32; 3], h: [f32; 3]| (Vec3::from(c), Vec3::from(h));
    match piece {
        Piece::Fence => vec![b([0.0, (FENCE - ROOTS) * 0.5, 0.0], [CELL * 0.5, (FENCE + ROOTS) * 0.5, 0.12])],
        Piece::Gate => vec![b([0.0, GATE.y * 0.5, 0.0], [CELL * 0.5, GATE.y * 0.5, 0.09])],
        Piece::Bed => vec![b([0.0, 0.26, 0.0], [0.55, 0.26, 1.05])],
        Piece::PunchBag => vec![b([-0.92, 1.2, 0.0], [0.08, 1.2, 0.5]), b([0.92, 1.2, 0.0], [0.08, 1.2, 0.5]), b([0.0, 1.28, 0.0], [0.17, 0.56, 0.17])],
        Piece::WeightBench => vec![b([0.0, 0.25, 0.02], [0.2, 0.25, 0.72]), b([0.0, 0.55, -0.5], [0.58, 0.55, 0.08])],
        Piece::PullUpBar => vec![b([-0.68, 1.2, 0.0], [0.09, 1.2, 0.09]), b([0.68, 1.2, 0.0], [0.09, 1.2, 0.09])],
        Piece::WeaponCrate => vec![b([0.0, 0.24, 0.0], [0.62, 0.24, 0.27])],
        Piece::AmmoLocker => vec![b([0.0, 0.31, 0.0], [0.42, 0.31, 0.25])],
        Piece::MedCabinet => vec![b([0.0, 0.6, 0.0], [0.6, 0.6, 0.28])],
        Piece::Strongroom => vec![b([0.0, 0.43, 0.0], [0.28, 0.43, 0.36])],
        Piece::KeyBoard => vec![b([0.0, 0.93, -0.07], [0.54, 0.93, 0.08])],
        Piece::FarmPlot => vec![b([0.0, 0.06, 0.0], [PLOT.x * 0.5, 0.14, PLOT.y * 0.5])],
        _ => vec![],
    }
}

/// The scanned things some pieces are.
pub fn scanned(piece: Piece) -> Vec<(Stuff, Mesh)> {
    use crate::models::{CUPBOARD, MED_BOX, MILITARY_CRATE, SAFE, STASH_CRATE, whole};
    let crates = |suffix: &'static str| whole(&MILITARY_CRATE, move |n| n.ends_with(suffix));
    match piece {
        Piece::WeaponCrate => vec![(Stuff::Stash, whole(&STASH_CRATE, |_| true))],
        Piece::AmmoLocker => vec![
            (Stuff::Ammo, crates("_a")),
            (Stuff::Ammo, crates("_a").rotated_by(Quat::from_rotation_y(PI + 0.05)).translated_by(Vec3::new(0.02, 0.305, 0.01))),
        ],
        Piece::MedCabinet => vec![
            (Stuff::Cupboard, whole(&CUPBOARD, |_| true)),
            (Stuff::MedBox, whole(&MED_BOX, |_| true).rotated_by(Quat::from_rotation_y(0.2)).translated_by(Vec3::new(-0.2, 1.18, 0.0))),
        ],
        Piece::Strongroom => vec![(Stuff::Safe, whole(&SAFE, |_| true))],
        _ => vec![],
    }
}

// --- keys on their hooks ------------------------------------------------------------------------

#[derive(Component)]
struct OnHook;

#[derive(Resource)]
struct Looks {
    key: [Vec<(Handle<Mesh>, Stuff)>; 2],
    crop: [Vec<(Handle<Mesh>, Stuff)>; 2],
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut keep = |parts: Vec<(Stuff, Mesh)>| parts.into_iter().map(|(s, m)| (meshes.add(m), s)).collect::<Vec<_>>();
    let looks = Looks { key: [keep(key(false)), keep(key(true))], crop: [keep(crop(false)), keep(crop(true))] };
    commands.insert_resource(looks);
}

fn hang_keys(mut commands: Commands, looks: Res<Looks>, a: Res<crate::building::BuildAssets>, boards: Query<(Entity, &Structure, &LootBox, Option<&Children>), Changed<LootBox>>, old: Query<(), With<OnHook>>) {
    for (e, s, b, children) in &boards {
        if s.piece != Piece::KeyBoard {
            continue;
        }
        for c in children.into_iter().flatten().filter(|c| old.contains(**c)) {
            commands.entity(*c).despawn();
        }
        commands.entity(e).with_children(|p| {
            for k in &b.grid.items {
                let turn = Quat::from_rotation_z((crate::carpentry::chance(k.item.uid as u32, 90) - 0.5) * 0.2);
                p.spawn((OnHook, Transform::from_translation(hook(k.x, k.y)).with_rotation(turn), Visibility::default())).with_children(|p| {
                    for (m, stuff) in &looks.key[goods::is_marked(k.item.id) as usize] {
                        p.spawn((Mesh3d(m.clone()), MeshMaterial3d(a.of(*stuff))));
                    }
                });
            }
        });
    }
}

// --- growing food -------------------------------------------------------------------------------

/// Days from planting to picking, and with fertiliser dug in.
const DAYS: f32 = 1.6;
const DAYS_FED: f32 = 0.9;

/// The plants in a plot, and which sort they are.
#[derive(Component)]
struct Crop(bool);

/// Fertiliser dug into a plot, until it's picked.
#[derive(Component)]
pub struct Fed;

/// What E does to a plot, and what it says.
pub fn tend(commands: &mut Commands, e: Entity, s: &mut Structure, fed: bool, inv: &mut Inventory, rng: &mut impl rand::Rng) -> &'static str {
    if s.fill <= 0.0 {
        if inv.count(ItemId::SeedPacket) > 0 {
            inv.take(ItemId::SeedPacket, 1);
            (s.on, s.fill) = (false, 0.001);
            "You put the seed in and firm it down. Cabbages and beet, in a day or two."
        } else if inv.count(ItemId::Potatoes) >= 2 {
            inv.take(ItemId::Potatoes, 2);
            (s.on, s.fill) = (true, 0.001);
            "Two potatoes, cut up and in the ground. There'll be more in a day or two."
        } else {
            "It needs something to grow: a packet of seed, or two potatoes"
        }
    } else if s.fill >= 1.0 {
        let extra = rng.random_range(0..4);
        if s.on {
            inv.add(Item::new(ItemId::Potatoes, 7 + extra));
        } else {
            inv.add(Item::new(ItemId::Cabbage, 3 + extra / 2));
            inv.add(Item::new(ItemId::Beetroot, 4 + extra));
            if extra > 1 {
                inv.add(Item::new(ItemId::SeedPacket, 1));
            }
        }
        s.fill = 0.0;
        commands.entity(e).remove::<Fed>();
        if s.on { "You turn the earth over and there they are" } else { "You cut the cabbages and pull the beet" }
    } else if !fed && inv.count(ItemId::Fertiliser) > 0 {
        inv.take(ItemId::Fertiliser, 1);
        commands.entity(e).insert(Fed);
        "Fertiliser dug in. It'll be ready a good deal sooner."
    } else {
        "It's coming up. Leave it be."
    }
}

/// Whether a plot has had fertiliser.
pub type IsFed<'w, 's> = Query<'w, 's, Has<Fed>>;

fn plot_label(s: &Structure, days: f32) -> String {
    if s.fill <= 0.0 {
        "Plant something (seed, or two potatoes)".into()
    } else if s.fill >= 1.0 {
        if s.on { "Dig up the potatoes".into() } else { "Pick the cabbages and beet".into() }
    } else {
        let left = (1.0 - s.fill) * days * 24.0;
        format!("{}: ready in about {} hours", if s.on { "Potatoes" } else { "Cabbages and beet" }, left.ceil().max(1.0) as u32)
    }
}

fn grow(
    time: Res<Time>,
    clock: Res<crate::sky::DayClock>,
    looks: Res<Looks>,
    a: Res<crate::building::BuildAssets>,
    mut commands: Commands,
    mut plots: Query<(Entity, &mut Structure, &mut crate::Interactable, Has<Fed>, Option<&Children>)>,
    mut crops: Query<(&Crop, &mut Transform)>,
) {
    for (e, mut s, mut it, fed, children) in &mut plots {
        if s.piece != Piece::FarmPlot {
            continue;
        }
        let days = if fed { DAYS_FED } else { DAYS };
        if s.fill > 0.0 && s.fill < 1.0 {
            s.fill = (s.fill + time.delta_secs() * clock.speed.max(1.0) / (clock.day_length * days)).min(1.0);
        }
        let label = plot_label(&s, days);
        if it.label != label {
            it.label = label;
        }
        let standing = children.into_iter().flatten().copied().find(|c| crops.contains(*c));
        match standing {
            Some(c) if s.fill <= 0.0 => commands.entity(c).despawn(),
            Some(c) => {
                if let Ok((crop, mut t)) = crops.get_mut(c) {
                    if crop.0 != s.on {
                        commands.entity(c).despawn();
                    } else {
                        // Up out of the ground, then out. They come up together, near enough.
                        let k = 0.12 + 0.88 * s.fill.sqrt();
                        let want = Vec3::new(1.0, k, 1.0);
                        if t.scale.distance(want) > 0.004 {
                            t.scale = want;
                            t.translation.y = EARTH * (1.0 - k);
                        }
                    }
                }
            }
            None if s.fill > 0.0 => {
                commands.entity(e).with_children(|p| {
                    p.spawn((Crop(s.on), Transform::from_scale(Vec3::new(1.0, 0.12, 1.0)), Visibility::default())).with_children(|p| {
                        for (m, stuff) in &looks.crop[s.on as usize] {
                            p.spawn((Mesh3d(m.clone()), MeshMaterial3d(a.of(*stuff))));
                        }
                    });
                });
            }
            None => {}
        }
    }
}

pub struct HomesteadPlugin;

impl Plugin for HomesteadPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, (hang_keys, grow));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plot_gives_back_more_than_you_put_in() {
        let mut world = World::new();
        let e = world.spawn_empty().id();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, &world);
        let mut rng = rand::rng();
        let mut inv = Inventory::starter();
        let mut s = crate::power::piece(Piece::FarmPlot);
        tend(&mut commands, e, &mut s, false, &mut inv, &mut rng);
        assert_eq!(s.fill, 0.0, "nothing to plant");
        inv.add(Item::new(ItemId::Potatoes, 2));
        tend(&mut commands, e, &mut s, false, &mut inv, &mut rng);
        assert!(s.on && s.fill > 0.0 && inv.count(ItemId::Potatoes) == 0);
        s.fill = 1.0;
        tend(&mut commands, e, &mut s, false, &mut inv, &mut rng);
        assert!(s.fill == 0.0 && inv.count(ItemId::Potatoes) >= 7);
    }

    #[test]
    fn storage_takes_only_what_it_is_for() {
        for (piece, yes, no) in [
            (Piece::WeaponCrate, ItemId::Rifle, ItemId::Bandage),
            (Piece::AmmoLocker, ItemId::Ammo762, ItemId::Rifle),
            (Piece::MedCabinet, ItemId::Bandage, ItemId::Wood),
            (Piece::Strongroom, ItemId::GoldBar, ItemId::Wood),
            (Piece::KeyBoard, ItemId::SafeKey, ItemId::GoldBar),
        ] {
            let mut b = stored(piece, Make::Wood, None).unwrap();
            assert!(b.grid.insert(Item::new(yes, 1)).is_none(), "{piece:?} won't take {yes:?}");
            assert!(b.grid.insert(Item::new(no, 1)).is_some(), "{piece:?} takes {no:?}");
        }
    }

    #[test]
    fn a_gate_fills_its_gap() {
        assert!(GATE_HINGE + GATE.x > CELL * 0.5 - 0.15 && GATE_HINGE > -CELL * 0.5);
    }
}
