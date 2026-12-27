//! What the big cities have that towns don't, first part: buildings you can go into and climb.
//! Blocks of flats, hospitals and schools, a palace, a keep on a rock, a cathedral. (Foundries,
//! towers, walls and what stands along a harbour or a railway are in works.rs.)
//!
//! Two shapes do most of the work. [`big`] is a building with a passage down the middle, rooms
//! either side and stairs at the back: a hospital and a barracks differ in their size, windows,
//! finish and what's in the rooms. [`lathe`] turns an outline round a post: chimneys, columns,
//! domes and lighthouses.

use crate::{
    computers::Rig,
    goods,
    ground::Ground,
    household::{CHARCOAL, COUNTER, CURTAINS, Joiner, LINEN, OFFICE_CHAIR, PAINTS, PINE, QUILTS, WOOD, deliver},
    items::{ItemId, LootTable},
    locks::Lock,
    mason::Builder,
    region::Office,
    street::{crate_stack, gable_mesh, wall_pieces},
    town::{Spot, spire_mesh},
};
use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::f32::consts::{PI, TAU};

/// A material, and how many metres to a repeat of it.
pub type Finish = (Handle<StandardMaterial>, f32);

/// A box by its middle and size, in the site's own metres.
pub fn bx(b: &mut Builder, o: &Spot, c: [f32; 3], size: [f32; 3], mat: &Finish, solid: bool) {
    b.slab(o.at(c[0], c[1], c[2]), Vec3::from(size), o.yaw, mat.0.clone(), mat.1, solid);
}

/// The same, tilted, and nothing to bump into.
pub fn tilted(b: &mut Builder, o: &Spot, c: [f32; 3], turn: Quat, size: [f32; 3], mat: &Finish) {
    b.board(Transform::from_translation(o.at(c[0], c[1], c[2])).with_rotation(o.rot * turn), Vec3::from(size), mat.0.clone(), mat.1);
}

/// A wall along x with holes in it (`x, width, from, to`), its middle at `at`.
pub fn wall(b: &mut Builder, o: &Spot, at: [f32; 3], (len, h, t): (f32, f32, f32), holes: &[(f32, f32, f32, f32)], mat: &Finish, solid: bool) {
    for (c, s) in wall_pieces(len, h, holes) {
        bx(b, o, [at[0] + c.x, at[1] + c.y, at[2]], [s.x, s.y, t], mat, solid);
    }
}

/// The same along z.
pub fn wall_z(b: &mut Builder, o: &Spot, at: [f32; 3], (len, h, t): (f32, f32, f32), holes: &[(f32, f32, f32, f32)], mat: &Finish, solid: bool) {
    for (c, s) in wall_pieces(len, h, holes) {
        bx(b, o, [at[0], at[1] + c.y, at[2] + c.x], [t, s.y, s.x], mat, solid);
    }
}

/// An outline (`radius, height`, from the bottom up) turned round a post, `tex` metres to a repeat.
pub fn lathe(outline: &[(f32, f32)], sides: usize, tex: f32) -> Mesh {
    let (mut pos, mut nrm, mut tan, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let wide = outline.iter().fold(0.1f32, |r, p| r.max(p.0));
    // A whole number of repeats, so there's no seam.
    let turns = (wide * TAU / tex).round().max(1.0);
    let mut up = 0.0;
    for w in outline.windows(2) {
        let (a, c) = (Vec2::from(w[0]), Vec2::from(w[1]));
        let long = a.distance(c);
        if long < 1e-4 {
            continue;
        }
        let first = pos.len() as u32;
        // Out from a surface going up is to the right of it.
        let n = Vec2::new(c.y - a.y, a.x - c.x) / long;
        for i in 0..=sides {
            let t = i as f32 / sides as f32;
            let (s, k) = (t * TAU).sin_cos();
            for (p, v) in [(a, up), (c, up + long)] {
                pos.push([p.x * s, p.y, p.x * k]);
                nrm.push([n.x * s, n.y, n.x * k]);
                tan.push([k, 0.0, -s, 1.0]);
                uv.push([t * turns, -v / tex]);
            }
        }
        for i in 0..sides as u32 {
            let q = first + i * 2;
            idx.extend([q, q + 2, q + 3, q, q + 3, q + 1]);
        }
        up += long;
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tan)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(bevy::mesh::Indices::U32(idx))
}

/// Something turned, standing at a spot; `solid` is how much of it is in the way, if any.
pub fn turned(b: &mut Builder, o: &Spot, at: [f32; 3], outline: &[(f32, f32)], sides: usize, mat: &Finish, solid: Option<(f32, f32)>) {
    let sides = if b.shell && sides > 9 { sides * 2 / 3 } else { sides };
    b.piece(&lathe(outline, sides, mat.1), Transform::from_translation(o.at(at[0], at[1], at[2])).with_rotation(o.rot), mat.0.clone(), true);
    if let Some((r, h)) = solid {
        b.pillar(o.at(at[0], at[1], at[2]), r, h);
    }
}

/// A straight bar between two points, for lattice and railings.
pub fn bar(b: &mut Builder, o: &Spot, from: Vec3, to: Vec3, thick: f32, mat: &Finish) {
    let d = to - from;
    let long = d.length();
    if long > 0.01 {
        tilted(b, o, ((from + to) * 0.5).to_array(), Quat::from_rotation_arc(Vec3::Y, d / long), [thick, long, thick], mat);
    }
}

/// A flight of steps going along z from `at`, up as it goes, each its own step to stand on.
pub fn flight(b: &mut Builder, o: &Spot, at: [f32; 3], wide: f32, (n, rise, run): (usize, f32, f32), mat: &Finish) {
    for i in 0..n {
        let top = at[1] + rise * (i + 1) as f32;
        bx(b, o, [at[0], top - 0.13, at[2] + run * (i as f32 + 0.5)], [wide, 0.26, run.abs() + 0.02], mat, true);
    }
}

pub fn plain(m: &Handle<StandardMaterial>) -> Finish {
    (m.clone(), 1.0)
}

// --- a building with a passage down the middle ---------------------------------------------------

/// What goes in its rooms.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Fit {
    Flat,
    Ward,
    Class,
    Desks,
    Bunks,
    Cells,
    Suite,
    Hall,
    /// Where a grand hotel gives you breakfast.
    Dining,
    /// Behind a red stag: no window, and everything somebody thought worth hiding.
    Marked,
}

impl Fit {
    /// Whose key opens a room like this, in territory `land`.
    fn key(self, land: usize) -> ItemId {
        match self {
            Fit::Flat => goods::FLATS[land % goods::FLATS.len()],
            Fit::Ward => ItemId::WardKey,
            Fit::Class => ItemId::SchoolKey,
            Fit::Desks => ItemId::OfficeKey,
            Fit::Cells => ItemId::CellKey,
            Fit::Bunks | Fit::Hall | Fit::Dining => ItemId::BarracksKey,
            Fit::Suite => ItemId::HotelKey,
            Fit::Marked => goods::MARKED[land % goods::MARKED.len()],
        }
    }
}

enum Top {
    Flat,
    Pitched(Finish),
    /// Battlements.
    Crowned,
}

struct Big {
    w: f32,
    z0: f32,
    d: f32,
    floors: u8,
    storey: f32,
    wall: Finish,
    thick: f32,
    trim: Handle<StandardMaterial>,
    /// A band of something else under each row of windows.
    band: Option<Finish>,
    /// How wide a window is, how high its sill, and how tall it is.
    win: (f32, f32, f32),
    per_room: usize,
    room: f32,
    fit: Fit,
    /// What's at the back on the ground floor, if it's something else.
    back: Option<Fit>,
    /// How many of the doors along the passage are open.
    open: f64,
    paint: Handle<StandardMaterial>,
    floor: Finish,
    made: Ground,
    top: Top,
    door: (f32, f32),
    balconies: Option<Finish>,
}

const PASSAGE: f32 = 1.9;
/// How far its floor is up from the ground.
pub const FLOOR: f32 = 0.18;
/// Half as wide as the stairs' own room.
const STAIRS: f32 = 1.6;
/// Between the passage and the first step.
const ENTRY: f32 = 1.05;

/// One window: where it is and what's behind it.
struct Pane {
    x: f32,
    w: f32,
    from: f32,
    to: f32,
    /// Into a room you can go into.
    open: bool,
}

fn big(b: &mut Builder, o: &Spot, p: &Big, rng: &mut StdRng, loot: &mut StdRng) {
    let conc: Finish = (b.kit.concrete.clone(), 3.0);
    let (t, hw, h) = (p.thick, p.w * 0.5, p.storey * p.floors as f32);
    let (z0, z1) = (p.z0, p.z0 + p.d);
    let zm = (z0 + z1) * 0.5;
    let (iw, deep) = (p.w - t * 2.0, (p.d - t * 2.0 - PASSAGE) * 0.5);
    // The passage's two walls.
    let (pa, pc) = (z0 + t + deep, z0 + t + deep + PASSAGE);
    // An odd number of rooms along each side, so there's one in the middle.
    let nr = ((iw / p.room).round() as usize).max(3) | 1;
    let rw = iw / nr as f32;
    let mid = nr / 2;
    let rx = |k: usize| -iw * 0.5 + rw * (k as f32 + 0.5);
    let pitched = matches!(p.top, Top::Pitched(_));
    b.floor(p.made);
    bx(b, o, [0.0, FLOOR - 0.45, zm], [p.w + 0.12, 0.9, p.d + 0.12], &conc, true);

    // Which rooms you can go into: front ones on even places, back ones on odd.
    let mut open: Vec<bool> = (0..p.floors as usize * nr * 2).map(|_| rng.random_bool(p.open)).collect();
    for f in 0..p.floors as usize {
        // Always the stairs' and the way in, and at least one somewhere on every floor.
        open[(f * nr + mid) * 2 + 1] = true;
        if f == 0 {
            open[mid * 2] = true;
        }
        let k = rng.random_range(0..nr);
        open[(f * nr + k) * 2] = true;
    }
    // Some of the rest are only locked: one for every three floors, and in one big building in
    // three there's a marked room as high up as it goes.
    let mut keyed: Vec<Option<ItemId>> = vec![None; open.len()];
    {
        let mut pick = StdRng::seed_from_u64(o.origin.x.to_bits() as u64 ^ (o.origin.z.to_bits() as u64) << 32 ^ 0x57a6);
        let shut = |keyed: &[Option<ItemId>], open: &[bool], f: usize, pick: &mut StdRng| {
            let free: Vec<usize> = (0..nr).filter(|k| *k != mid).flat_map(|k| [(f * nr + k) * 2, (f * nr + k) * 2 + 1]).filter(|i| keyed[*i].is_none()).collect();
            // (If they're all open, one of them was locked after all.)
            free.iter().copied().filter(|i| !open[*i]).nth(pick.random_range(0..3)).or_else(|| free.get(pick.random_range(0..free.len().max(1))).copied())
        };
        let fit = |i: usize| p.back.filter(|_| i % 2 == 1 && i < nr * 2).unwrap_or(p.fit);
        if pick.random_bool(0.34)
            && let Some(i) = shut(&keyed, &open, p.floors as usize - 1, &mut pick)
        {
            keyed[i] = Some(Fit::Marked.key(b.land));
        }
        for n in 0..1 + p.floors as usize / 3 {
            if let Some(i) = shut(&keyed, &open, (n * 3 + pick.random_range(0..3)) % p.floors as usize, &mut pick) {
                keyed[i] = Some(fit(i).key(b.land));
            }
        }
    }
    let locked = |f: usize, k: usize, back: bool| keyed[(f * nr + k) * 2 + back as usize];
    let marked = |f: usize, k: usize, back: bool| locked(f, k, back).is_some_and(goods::is_marked);
    // (You can go into a locked one, once you've the key.)
    for (o, k) in open.iter_mut().zip(&keyed) {
        *o |= k.is_some();
    }
    let is_open = |f: usize, k: usize, back: bool| open[(f * nr + k) * 2 + back as usize];

    // The outside: every window, floor by floor, with the door in the middle of the front.
    let (ww, sill, wh) = p.win;
    let gap = rw / p.per_room as f32;
    let (dw, dh) = p.door;
    let mut sides: [Vec<Pane>; 2] = [Vec::new(), Vec::new()];
    for f in 0..p.floors as usize {
        let y = f as f32 * p.storey;
        for k in 0..nr {
            for (s, side) in sides.iter_mut().enumerate() {
                let open = is_open(f, k, s == 1) && !marked(f, k, s == 1);
                if k == mid {
                    // (The windows over the door are as wide as it is.)
                    if s == 0 && f > 0 {
                        side.push(Pane { x: 0.0, w: dw, from: y + sill, to: y + sill + wh, open });
                    }
                    continue;
                }
                for i in 0..p.per_room {
                    let x = rx(k) + gap * (i as f32 + 0.5 - p.per_room as f32 * 0.5);
                    side.push(Pane { x, w: ww, from: y + sill, to: y + sill + wh, open });
                }
            }
        }
        // The stairs' window looks out at each half landing.
        if f + 1 < p.floors as usize {
            let y = y + p.storey * 0.5;
            sides[1].push(Pane { x: 0.0, w: 1.1, from: y + 0.95, to: y + 0.95 + (p.storey - 1.4).min(1.6), open: true });
        }
    }
    let base = FLOOR;
    for (s, side) in sides.iter().enumerate() {
        let (z, out) = if s == 0 { (z0 + t * 0.5, -1.0) } else { (z1 - t * 0.5, 1.0) };
        let mut holes: Vec<_> = side.iter().map(|w| (w.x, w.w, w.from, w.to)).collect();
        if s == 0 {
            holes.push((0.0, dw, 0.0, dh));
        }
        wall(b, o, [0.0, base, z], (p.w, h, t), &holes, &p.wall, true);
        let face = z + out * t * 0.5;
        for w in side {
            window(b, o, w, base, face, out, p, rng);
        }
        if let Some(m) = &p.band {
            for f in 1..p.floors {
                bx(b, o, [0.0, base + f as f32 * p.storey + sill * 0.5 - 0.16, face + out * 0.03], [p.w + 0.1, sill - 0.32, 0.07], m, false);
            }
        }
        // Rain has got at the wall from the top, and dirt from the bottom.
        let turn = o.rot * Quat::from_rotation_y(if s == 0 { PI } else { 0.0 });
        b.stain(o.at(0.0, base + h - 0.8, face + out * 0.012), turn, p.w - 0.1, 1.5, 2.4, rng.random(), false);
        b.stain(o.at(0.0, base + 0.5, face + out * 0.012), turn, p.w - 0.1, 1.0, 2.8, rng.random(), true);
    }
    // The ends, with a window on the passage at every floor.
    let ends: Vec<_> = (0..p.floors).map(|f| (0.0, 1.1, f as f32 * p.storey + 0.95, f as f32 * p.storey + 2.25)).collect();
    for s in [-1.0f32, 1.0] {
        let x = s * (hw - t * 0.5);
        wall_z(b, o, [x, base, zm], (p.d - t * 2.0, h, t), &ends, &p.wall, true);
        for e in &ends {
            let y = base + (e.2 + e.3) * 0.5;
            b.pane(o.at(x, y, zm), Vec3::new(0.012, 1.24, 1.04), o.yaw, true);
            if !b.shell {
                for z in [-0.52f32, 0.0, 0.52] {
                    bx(b, o, [x, y, zm + z], [0.07, 1.3, 0.06], &plain(&p.trim), false);
                }
            }
            bx(b, o, [s * (hw + 0.05), base + e.2 - 0.04, zm], [0.2, 0.08, 1.4], &conc, false);
        }
    }

    // The top.
    let y = base + h;
    match &p.top {
        Top::Flat | Top::Crowned => {
            // The stairs come up through it.
            let roof: Finish = (b.kit.roof.clone(), 4.0);
            hole_slab(b, o, y, p, pc, &roof, 0.24, true);
            let crown = matches!(p.top, Top::Crowned);
            let (up, pt) = if crown { (1.0, 0.5) } else { (0.55, 0.24) };
            for (x, z, sx, sz) in [(0.0, z0 + pt * 0.5, p.w, pt), (0.0, z1 - pt * 0.5, p.w, pt), (-hw + pt * 0.5, zm, pt, p.d - pt * 2.0), (hw - pt * 0.5, zm, pt, p.d - pt * 2.0)] {
                bx(b, o, [x, y + up * 0.5, z], [sx, up, sz], &p.wall, true);
                let across = sx > sz;
                if !crown {
                    bx(b, o, [x, y + up + 0.04, z], if across { [sx + 0.12, 0.08, sz + 0.1] } else { [sx + 0.1, 0.08, sz - 0.12] }, &conc, false);
                    continue;
                }
                let long = sx.max(sz);
                let n = (long / 2.2).round() as i32;
                for i in 0..=n {
                    let q = (i as f32 / n as f32 - 0.5) * (long - 1.0);
                    let (c, s) = if across { ([q, y + up + 0.45, z], [1.0, 0.9, pt]) } else { ([x, y + up + 0.45, zm + q], [pt, 0.9, 1.0]) };
                    bx(b, o, c, s, &p.wall, true);
                }
            }
            // The head of the stairs, with a doorway on to the roof.
            let (sh, sz0, sz1) = (2.5, pc + 0.05, z1 - t - 0.02);
            wall(b, o, [0.0, y, sz0], (STAIRS * 2.0 + 0.3, sh, 0.15), &[(-STAIRS * 0.5, 1.05, 0.0, 2.1)], &p.wall, true);
            for s in [-1.0f32, 1.0] {
                bx(b, o, [s * (STAIRS + 0.075), y + sh * 0.5, (sz0 + sz1) * 0.5], [0.15, sh, sz1 - sz0], &p.wall, true);
            }
            bx(b, o, [0.0, y + sh * 0.5, sz1 - 0.07], [STAIRS * 2.0, sh, 0.15], &p.wall, true);
            bx(b, o, [0.0, y + sh + 0.08, (sz0 + sz1) * 0.5], [STAIRS * 2.0 + 0.7, 0.16, sz1 - sz0 + 0.5], &conc, true);
            if !b.shell {
                roof_top(b, o, y, p, rng, loot);
            }
        }
        Top::Pitched(roof) => {
            // Two slopes, with their gables at the ends, and chimneys.
            let (half, over) = (p.d * 0.5, 0.45);
            let pitch: f32 = 0.55;
            let rise = half * pitch.tan();
            let long = (half + over) / pitch.cos();
            bx(b, o, [0.0, y + 0.06, zm], [p.w + 0.3, 0.14, p.d + 0.3], &conc, true);
            for s in [-1.0f32, 1.0] {
                let run = (half + over) * 0.5;
                tilted(b, o, [0.0, y + 0.17 + rise - run * pitch.tan(), zm + s * run], Quat::from_rotation_x(s * pitch), [p.w + 0.7, 0.12, long], roof);
            }
            bx(b, o, [0.0, y + 0.22 + rise, zm], [p.w + 0.7, 0.14, 0.3], &conc, false);
            let gable = gable_mesh(p.d, rise, t, p.wall.1);
            for s in [-1.0f32, 1.0] {
                b.piece(&gable, Transform::from_translation(o.at(s * (hw - t * 0.5), y + 0.12, zm)).with_rotation(o.rot), p.wall.0.clone(), true);
            }
            let n = (p.w / 13.0).ceil() as usize;
            for i in 0..n {
                let x = ((i as f32 + 0.5) / n as f32 - 0.5) * p.w + 2.6;
                let z = zm + if i % 2 == 0 { -1.6 } else { 1.6 };
                let top = y + rise + 1.3;
                bx(b, o, [x, (y + top) * 0.5, z], [1.3, top - y, 0.7], &p.wall, false);
                bx(b, o, [x, top + 0.05, z], [1.5, 0.12, 0.9], &conc, false);
                let pots: Finish = (b.kit.terracotta.clone(), 1.0);
                for q in [-0.38f32, 0.0, 0.38] {
                    turned(b, o, [x + q, top + 0.1, z], &[(0.13, 0.0), (0.11, 0.42), (0.15, 0.46), (0.15, 0.52), (0.09, 0.52)], 9, &pots, None);
                }
            }
        }
    }
    if let Some(m) = &p.balconies {
        for f in 1..p.floors as usize {
            for k in (0..nr).filter(|k| *k != mid && (k + f / 3) % 2 == 0) {
                let y = base + f as f32 * p.storey;
                bx(b, o, [rx(k), y - 0.09, z0 - 0.6], [rw * 0.72, 0.18, 1.2], &conc, true);
                bx(b, o, [rx(k), y + 0.5, z0 - 1.17], [rw * 0.72, 0.95, 0.07], m, true);
                for s in [-1.0f32, 1.0] {
                    bx(b, o, [rx(k) + s * rw * 0.345, y + 0.5, z0 - 0.6], [0.07, 0.95, 1.1], m, true);
                }
            }
        }
    }
    if b.shell {
        bx(b, o, [0.0, base + h * 0.5, zm], [iw - 0.4, h - 0.3, p.d - t * 2.0 - 0.4], &plain(&b.kit.dark_room), false);
        return;
    }

    // --- indoors
    b.inside = true;
    let (walls, ceiling): (Finish, Finish) = ((p.paint.clone(), 2.5), (b.kit.ceiling.clone(), 3.0));
    let (skirt, frame) = (plain(&b.kit.skirting), plain(&p.trim));
    let doors = [&b.kit.steel[0], &b.kit.steel[2], &b.kit.boards, &b.kit.steel[1]];
    let leaf: Finish = (doors[rng.random_range(0..doors.len())].clone(), 2.0);
    let door = if matches!(p.fit, Fit::Suite | Fit::Class) { WOOD } else { PAINTS[(p.floors as usize + p.w as usize) % 3] };
    // The stairs: from the passage to the back wall.
    let (from, to) = (pc + 0.1, z1 - t);
    let steps = ((p.storey * 0.5) / 0.19).ceil() as usize;
    let rise = p.storey * 0.5 / steps as f32;
    let run = ((to - from - ENTRY * 2.0) / steps as f32).min(0.29);
    let landing = from + ENTRY + run * steps as f32;
    for f in 0..p.floors as usize {
        let y = base + f as f32 * p.storey;
        let clear = p.storey - 0.24;
        let last = f + 1 == p.floors as usize;
        // Somewhere people lived has paper on the walls.
        let papered: Finish = if matches!(p.fit, Fit::Flat | Fit::Suite) { (b.kit.papers[(f + p.floors as usize) % b.kit.papers.len()].clone(), 1.0) } else { walls.clone() };
        if f == 0 {
            bx(b, o, [0.0, y + 0.004, zm], [iw, 0.012, p.d - t * 2.0], &p.floor, false);
        } else {
            hole_slab(b, o, y, p, pc, &p.floor, 0.24, true);
        }
        // (The one under the roof has the stairs going up through it, unless it's pitched.)
        if last && pitched {
            bx(b, o, [0.0, y + p.storey - 0.03, zm], [iw, 0.03, p.d - t * 2.0], &ceiling, false);
        } else {
            hole_slab(b, o, y + p.storey - 0.24, p, pc, &ceiling, 0.02, false);
        }
        b.room(Transform::from_translation(o.at(0.0, y + p.storey * 0.5, zm)).with_rotation(o.rot).with_scale(Vec3::new(iw + 0.1, p.storey, p.d - t)));
        // The passage's walls, a door to each room.
        for back in [false, true] {
            let (z, into) = if back { (pc + 0.05, 1.0) } else { (pa - 0.05, -1.0) };
            let holes: Vec<_> = (0..nr)
                .map(|k| match (k == mid, back) {
                    (true, true) => (0.0, STAIRS * 2.0 - 0.2, 0.0, 2.5f32.min(clear)),
                    (true, false) if f == 0 => (0.0, (rw - 0.7).min(3.4), 0.0, 2.5f32.min(clear)),
                    _ => (rx(k), 1.0, 0.0, 2.1),
                })
                .collect();
            wall(b, o, [0.0, y, z], (iw, clear, 0.1), &holes, &walls, true);
            let low: Vec<_> = holes.iter().map(|q| (q.0, q.1 + 0.05, 0.0, 0.1)).collect();
            wall(b, o, [0.0, y, z - into * 0.062], (iw, 0.1, 0.02), &low, &skirt, false);
            for (k, hole) in holes.iter().enumerate().filter(|(_, q)| q.1 == 1.0) {
                for s in [-1.0f32, 1.0] {
                    bx(b, o, [hole.0 + s * 0.52, y + 1.05, z], [0.06, 2.1, 0.14], &frame, false);
                }
                bx(b, o, [hole.0, y + 2.12, z], [1.1, 0.06, 0.14], &frame, false);
                if let Some(key) = locked(f, k, back) {
                    let steel = marked(f, k, back);
                    let mat = if steel { b.kit.steel[3].clone() } else { b.kit.fascias[if p.fit == Fit::Ward { 5 } else { 3 }].clone() };
                    b.door(o.at(hole.0, y + 0.01, z + into * 0.02), o.yaw, Vec3::new(0.98, 2.06, if steel { 0.08 } else { 0.05 }), into, mat, key);
                } else if is_open(f, k, back) {
                    // Swung in, out of the way.
                    let a = rng.random_range(1.5..1.9f32);
                    let c = Vec2::new(hole.0 - 0.48, z) + Vec2::new(a.cos(), into * a.sin()) * 0.46;
                    if b.shell {
                        b.slab(o.at(c.x, y + 1.03, c.y), Vec3::new(0.92, 2.04, 0.045), o.yaw - a * into, leaf.0.clone(), leaf.1, false);
                    }
                    fitted(b, o, |j| j.put(Vec3::new(hole.0 - 0.48, y + 0.01, z), -a * into).door((0.92, 2.04), door));
                } else {
                    fitted(b, o, |j| j.put(Vec3::new(hole.0 - 0.49, y + 0.01, z + into * 0.02), 0.0).door((0.98, 2.06), door));
                    b.solid(o.at(hole.0, y + 1.04, z + into * 0.02), Vec3::new(0.49, 1.03, 0.025), o.yaw);
                }
            }
        }
        let mut x = -iw * 0.5 + 3.0;
        while x < iw * 0.5 - 1.0 {
            b.decor("tube_light", o.at(x, y + p.storey - 0.27, (pa + pc) * 0.5), o.rot, 1.0);
            x += 6.0;
        }
        // Walls between the rooms you can go into, and what's in those.
        for back in [false, true] {
            let (ra, rc) = if back { (pc + 0.1, z1 - t) } else { (z0 + t, pa - 0.1) };
            let seen = |k: usize| (back || f > 0 || k != mid) && !(back && k == mid) && is_open(f, k, back);
            for k in 1..nr {
                if seen(k - 1) || seen(k) || !back && f == 0 && (k == mid || k == mid + 1) {
                    bx(b, o, [-iw * 0.5 + rw * k as f32, y + clear * 0.5, (ra + rc) * 0.5], [0.12, clear, rc - ra], if f == 0 && !back && (k == mid || k == mid + 1) { &walls } else { &papered }, true);
                }
            }
            for k in 0..nr {
                if k == mid && back || !is_open(f, k, back) {
                    continue;
                }
                let (xa, xc) = (rx(k) - rw * 0.5 + 0.06, rx(k) + rw * 0.5 - 0.06);
                // Plaster on the outside wall.
                let (outer, out) = if back { (z1 - t - 0.012, 1.0) } else { (z0 + t + 0.012, -1.0) };
                let lined: Vec<_> = match (k == mid, f) {
                    (true, 0) => vec![(0.0, dw, 0.0, dh.min(clear - 0.05))],
                    (true, _) => vec![(0.0, dw, sill, (sill + wh).min(clear - 0.05))],
                    _ => (0..p.per_room).map(|i| (gap * (i as f32 + 0.5 - p.per_room as f32 * 0.5), ww, sill, (sill + wh).min(clear - 0.05))).collect(),
                };
                let lined = if marked(f, k, back) { vec![] } else { lined };
                wall(b, o, [rx(k), y, outer], (rw - 0.12, clear, 0.02), &lined, if (k, f) == (mid, 0) { &walls } else { &papered }, false);
                if k == mid && f == 0 {
                    lobby(b, o, y, (xa, xc, ra, rc), p.fit, rng, loot);
                    continue;
                }
                let fit = if marked(f, k, back) { Fit::Marked } else { p.back.filter(|_| back && f == 0).unwrap_or(p.fit) };
                furnish(b, o, &Room { x: (xa, xc), z: (ra, rc), y, h: clear, out }, fit, rng, loot);
                if locked(f, k, back).is_some() && fit != Fit::Marked {
                    // What it was locked for, by the door.
                    let (x, turn) = (xc - 0.42, o.yaw - PI * 0.5);
                    let z = if out > 0.0 { ra + 0.95 } else { rc - 0.95 };
                    b.place(if rng.random_bool(0.5) { "stash" } else { "drawers" }, o.at(x, y + 0.01, z), turn, Some(("Locked-up things", 5, 4, LootTable::Locked, 0.85)), loot);
                }
            }
        }
        for s in [-1.0f32, 1.0] {
            bx(b, o, [s * (STAIRS + 0.05), y + p.storey * 0.5, (from + to) * 0.5], [0.1, p.storey, to - from], &walls, true);
        }
        if last && pitched {
            break;
        }
        // Up to the next floor: one flight away from the passage, one back, a wall between.
        flight(b, o, [-STAIRS * 0.5 - 0.03, y, from + ENTRY], STAIRS - 0.1, (steps, rise, run), &conc);
        bx(b, o, [0.0, y + p.storey * 0.5 - 0.13, (landing + to) * 0.5], [STAIRS * 2.0, 0.26, to - landing], &conc, true);
        flight(b, o, [STAIRS * 0.5 + 0.03, y + p.storey * 0.5, landing], STAIRS - 0.1, (steps, rise, -run), &conc);
        bx(b, o, [0.0, y + p.storey * 0.5, (from + ENTRY + landing) * 0.5], [0.1, p.storey, landing - from - ENTRY], &walls, true);
    }
    // At the top the way back down is railed off.
    let y = base + if pitched { h - p.storey } else { h };
    if !pitched || p.floors > 1 {
        bx(b, o, [-STAIRS * 0.5, y + 0.5, from + ENTRY - 0.04], [STAIRS, 1.0, 0.08], &walls, true);
    }
    b.inside = false;
}

/// A floor of the building, but for where the stairs come up.
fn hole_slab(b: &mut Builder, o: &Spot, top: f32, p: &Big, pc: f32, mat: &Finish, thick: f32, solid: bool) {
    let (t, iw) = (p.thick, p.w - p.thick * 2.0);
    let (za, zc) = (p.z0 + t, p.z0 + p.d - t);
    let edge = pc + 0.1 + ENTRY;
    let y = top - thick * 0.5;
    if b.shell {
        bx(b, o, [0.0, y, (za + zc) * 0.5], [iw, thick, zc - za], mat, solid);
        return;
    }
    bx(b, o, [0.0, y, (za + edge) * 0.5], [iw, thick, edge - za], mat, solid);
    let side = iw * 0.5 - STAIRS;
    for s in [-1.0f32, 1.0] {
        bx(b, o, [s * (STAIRS + side * 0.5), y, (edge + zc) * 0.5], [side, thick, zc - edge], mat, solid);
    }
}

/// A window in a big wall: its sill, its frame, and glass, a curtain or a board.
#[allow(clippy::too_many_arguments)]
fn window(b: &mut Builder, o: &Spot, q: &Pane, base: f32, face: f32, out: f32, p: &Big, rng: &mut StdRng) {
    let conc: Finish = (b.kit.concrete.clone(), 3.0);
    let (x, w, t) = (q.x, q.w, p.thick);
    let (y, h) = (base + (q.from + q.to) * 0.5, q.to - q.from);
    bx(b, o, [x, base + q.from - 0.04, face + out * 0.05], [w + 0.2, 0.08, 0.22], &conc, false);
    let roll: f32 = rng.random();
    let part = rng.random_range(0.05..0.6f32) * w;
    if b.shell {
        return;
    }
    if roll < 0.08 && !q.open {
        bx(b, o, [x, y, face + out * 0.03], [w + 0.1, h + 0.1, 0.05], &(b.kit.planks.clone(), 1.5), false);
        return;
    }
    let frame = plain(&p.trim);
    let z = face - out * t * 0.45;
    for s in [-1.0f32, 1.0] {
        bx(b, o, [x + s * (w * 0.5 - 0.03), y, z], [0.06, h, 0.07], &frame, false);
        bx(b, o, [x, y + s * (h * 0.5 - 0.03), z], [w, 0.06, 0.07], &frame, false);
    }
    let panes = (w / 0.8).round().max(1.0) as usize;
    for i in 1..panes {
        bx(b, o, [x + (i as f32 / panes as f32 - 0.5) * w, y, z], [0.05, h, 0.06], &frame, false);
    }
    if h > 1.7 {
        bx(b, o, [x, y + h * 0.2, z], [w, 0.05, 0.06], &frame, false);
    }
    // Some have had their glass put in.
    if roll > 0.2 {
        b.pane(o.at(x, y, z), Vec3::new(w - 0.08, h - 0.08, 0.012), o.yaw, true);
    }
    if !q.open {
        bx(b, o, [x, y, face - out * (t + 0.35)], [w + 0.5, h + 0.5, 0.02], &plain(&b.kit.dark_room), false);
    }
    if matches!(p.fit, Fit::Flat | Fit::Suite | Fit::Ward) && roll > 0.35 && w < 3.0 {
        if q.open {
            let dice = &mut StdRng::seed_from_u64(roll.to_bits() as u64);
            let of = if p.fit == Fit::Ward { LINEN } else { CURTAINS[dice.random_range(0..2)] };
            fitted(b, o, |j| j.put(Vec3::new(x, base, face - out * (t + 0.02)), if out > 0.0 { PI } else { 0.0 }).curtains((w, q.from, q.to), of, false, dice));
            return;
        }
        let cloth = plain(&b.kit.curtains[(roll * 97.0) as usize % b.kit.curtains.len()]);
        let pw = (w + 0.2 - part) * 0.5;
        for s in [-1.0f32, 1.0] {
            bx(b, o, [x + s * (part + pw) * 0.5, y, face - out * (t + 0.05)], [pw, h + 0.2, 0.03], &cloth, false);
        }
    }
}

fn roof_top(b: &mut Builder, o: &Spot, y: f32, p: &Big, rng: &mut StdRng, loot: &mut StdRng) {
    let conc: Finish = (b.kit.concrete.clone(), 3.0);
    let pipe: Finish = (b.kit.pipe.clone(), 2.0);
    for i in 0..(p.w / 9.0) as usize {
        let (x, z) = ((i as f32 + 0.5) * 9.0 - p.w * 0.5, p.z0 + rng.random_range(1.8..p.d * 0.4));
        match rng.random_range(0..4) {
            0 => b.decor("aircon", o.at(x, y + 0.02, z), o.rot * Quat::from_rotation_y(rng.random_range(0.0..TAU)), 1.4),
            1 => {
                bx(b, o, [x, y + 0.4, z], [1.1, 0.8, 1.1], &conc, true);
                turned(b, o, [x, y + 0.8, z], &[(0.32, 0.0), (0.32, 0.5), (0.5, 0.55), (0.5, 0.62), (0.05, 0.75)], 12, &pipe, None);
            }
            2 => turned(b, o, [x, y, z], &[(0.09, 0.0), (0.09, 1.3), (0.16, 1.32), (0.16, 1.4), (0.02, 1.48)], 8, &pipe, None),
            _ => {}
        }
    }
    // Somebody's been watching from up here.
    if rng.random_bool(0.55) {
        let x = rng.random_range(2.9..p.w * 0.5 - 1.6) * if rng.random_bool(0.5) { 1.0 } else { -1.0 };
        let z = p.z0 + p.d - 1.6;
        b.place("stash", o.at(x, y + 0.01, z), o.yaw + rng.random_range(-0.6..0.6), Some(("Lookout's stash", 5, 3, LootTable::Stash, 0.9)), loot);
        if rng.random_bool(0.5) {
            let i = b.place("weapon_crate", o.at(x, y + 0.01, z - 1.6), o.yaw + 0.3, Some(("Weapon crate", 6, 4, LootTable::Military, 0.9)), loot);
            b.lock(i, Lock::Crate);
        }
    }
    // A mast for the television.
    if !matches!(p.top, Top::Crowned) {
        let (x, z) = (-p.w * 0.5 + 1.2, p.z0 + 1.2);
        let steel = plain(&b.kit.frame);
        bx(b, o, [x, y + 1.9, z], [0.06, 3.8, 0.06], &steel, false);
        for i in 0..4 {
            bx(b, o, [x, y + 2.6 + i as f32 * 0.3, z], [1.3 - i as f32 * 0.22, 0.03, 0.03], &steel, false);
        }
    }
}

// --- what's in the rooms --------------------------------------------------------------------------

struct Room {
    x: (f32, f32),
    z: (f32, f32),
    y: f32,
    h: f32,
    /// Which way its window looks: -1 to the front, 1 to the back.
    out: f32,
}

/// A bed along x, its head at the end `head` points to.
pub fn bed(b: &mut Builder, o: &Spot, at: [f32; 3], head: f32, iron: bool, rng: &mut StdRng) {
    bed_with(b, o, at, head, iron, false, rng);
}

/// The same, and whether what's on it is the hospital's own.
fn bed_with(b: &mut Builder, o: &Spot, at: [f32; 3], head: f32, iron: bool, issued: bool, rng: &mut StdRng) {
    let [x, y, z] = at;
    let frame: Finish = if iron { plain(&b.kit.frame) } else { (b.kit.boards.clone(), 1.6) };
    let sheet = plain(&b.kit.curtains[4]);
    let cover = rng.random_range(0..4u32);
    let (l, w) = (2.0, 0.92);
    // (The bottom one, of two.)
    let here = o.at(x, y + 0.5, z);
    if !b.shell && b.out.beds.iter().all(|p| p.distance(here) > 1.3) {
        b.out.beds.push(here);
    }
    bx(b, o, [x, y + 0.3, z], [l, 0.07, w], &frame, true);
    bx(b, o, [x, y + 0.42, z], [l - 0.06, 0.18, w - 0.05], &sheet, true);
    let dice = &mut StdRng::seed_from_u64(((o.origin.x + x * 7.0).to_bits() as u64) << 32 ^ (z * 5.0 + y).to_bits() as u64 ^ cover as u64);
    let quilt = if issued || iron && cover > 0 { LINEN } else { QUILTS[cover as usize % 2] };
    fitted(b, o, |j| j.put(Vec3::new(x + head * l * 0.5, y, z), -head * PI * 0.5).bedding(w - 0.05, l, 0.51, 1, quilt, dice));
    for (e, h) in [(head, 1.0f32), (-head, 0.72)] {
        for s in [-1.0f32, 1.0] {
            bx(b, o, [x + e * l * 0.5, y + h * 0.5, z + s * (w * 0.5 - 0.03)], [0.05, h, 0.05], &frame, false);
        }
        if iron {
            for i in 0..5 {
                bx(b, o, [x + e * l * 0.5, y + (h + 0.3) * 0.5, z + (i as f32 / 4.0 - 0.5) * (w - 0.1)], [0.022, h - 0.3, 0.022], &frame, false);
            }
            bx(b, o, [x + e * l * 0.5, y + h, z], [0.045, 0.045, w], &frame, false);
        } else {
            bx(b, o, [x + e * l * 0.5, y + 0.3 + (h - 0.3) * 0.5, z], [0.04, h - 0.3, w - 0.06], &frame, false);
        }
    }
}

/// A school desk, facing along x.
fn small_desk(b: &mut Builder, o: &Spot, x: f32, y: f32, z: f32, turn: f32) {
    let (top, legs): (Finish, Finish) = ((b.kit.boards.clone(), 1.4), plain(&b.kit.frame));
    let q = Quat::from_rotation_y(turn);
    let mut part = |c: Vec3, s: Vec3, m: &Finish| {
        let c = q * c;
        b.slab(o.at(x + c.x, y + c.y, z + c.z), s, o.yaw + turn, m.0.clone(), m.1, false);
    };
    part(Vec3::new(0.0, 0.72, 0.0), Vec3::new(0.5, 0.035, 1.05), &top);
    part(Vec3::new(0.0, 0.58, 0.0), Vec3::new(0.4, 0.02, 0.98), &top);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0f32)] {
        part(Vec3::new(sx * 0.21, 0.35, sz * 0.48), Vec3::new(0.03, 0.7, 0.03), &legs);
    }
    // Its bench.
    part(Vec3::new(0.62, 0.43, 0.0), Vec3::new(0.3, 0.035, 0.95), &top);
    for sz in [-1.0f32, 1.0] {
        part(Vec3::new(0.62, 0.21, sz * 0.4), Vec3::new(0.24, 0.42, 0.03), &legs);
    }
    b.solid(o.at(x, y + 0.36, z), Vec3::new(0.26, 0.36, 0.52), o.yaw + turn);
}

/// Something from `household.rs`, in the site's own metres.
fn fitted(b: &mut Builder, o: &Spot, make: impl FnOnce(&mut Joiner)) {
    let mut j = Joiner::default();
    make(&mut j);
    deliver(b, j, Transform::from_translation(o.at(0.0, 0.0, 0.0)).with_rotation(o.rot));
}

/// A rug in the middle of the floor, `z` along, and pictures on the walls.
fn homely(b: &mut Builder, o: &Spot, r: &Room, z: f32, rng: &mut StdRng) {
    let (xa, xc) = r.x;
    // Dice of its own, so that the rest of the room comes out as it always did.
    let dice = &mut StdRng::seed_from_u64(rng.random());
    let taste = dice.random_range(0..4usize);
    fitted(b, o, |j| {
        j.put(Vec3::new((xa + xc) * 0.5, r.y + 0.01, z), if xc - xa > 3.6 { PI * 0.5 } else { 0.0 }).rug(taste, 1.15, 1.7, dice);
        for (x, turn) in [(xa, PI * 0.5), (xc, -PI * 0.5)] {
            if dice.random_bool(0.6) {
                let (tilt, size) = (dice.random_range(-0.05..0.05), if dice.random_bool(0.5) { (0.6, 0.45) } else { (0.36, 0.46) });
                j.put(Vec3::new(x, r.y, z), turn).framed(1.65, size, taste + dice.random_range(0..4), tilt);
            }
        }
    });
}

fn furnish(b: &mut Builder, o: &Spot, r: &Room, fit: Fit, rng: &mut StdRng, loot: &mut StdRng) {
    let (xa, xc) = r.x;
    let (w, xm, y) = (xc - xa, (xa + xc) * 0.5, r.y + 0.01);
    // Along z from the window wall in.
    let deep = r.z.1 - r.z.0;
    let z = |d: f32| if r.out > 0.0 { r.z.1 - d } else { r.z.0 + d };
    let (px, nx) = (o.yaw + PI * 0.5, o.yaw - PI * 0.5);
    let inward = if r.out > 0.0 { o.yaw + PI } else { o.yaw };
    let side = |rng: &mut StdRng| if rng.random_bool(0.5) { -1.0f32 } else { 1.0 };
    match fit {
        Fit::Flat => {
            // A bed one side, the rest of a life the other.
            homely(b, o, r, z(deep.min(3.2) * 0.5 + 0.35), rng);
            if rng.random_bool(0.7) {
                let s = side(rng);
                bed(b, o, [if s > 0.0 { xc - 1.12 } else { xa + 1.12 }, y, z(0.75)], s, false, rng);
                b.place("drawers", o.at(if s > 0.0 { xa + 0.35 } else { xc - 0.35 }, y, z(0.9)), if s > 0.0 { px } else { nx }, Some(("Drawers", 4, 3, LootTable::Bedroom, 0.75)), loot);
            } else {
                b.place("sofa", o.at(xm - 0.2, y, z(0.65)), inward, None, loot);
                b.place("low_table", o.at(xm - 0.2, y, z(1.75)), inward + rng.random_range(-0.1..0.1), None, loot);
                b.on_top("low_table", o.at(xm - 0.2, y, z(1.75)), inward, LootTable::OnTable);
            }
            if deep > 3.2 {
                let s = side(rng);
                let (x, into) = if s > 0.0 { (xc - 0.34, nx) } else { (xa + 0.34, px) };
                match rng.random_range(0..4) {
                    0 if deep > 3.6 => {
                        // A kitchen of sorts.
                        let (wall, mid) = (if s > 0.0 { xc } else { xa }, z(deep - 1.35));
                        let paint = PAINTS[rng.random_range(0..3)];
                        fitted(b, o, |j| j.put(Vec3::new(wall, y, mid), into - o.yaw).kitchen(3, paint, rng));
                        b.store("Kitchen cupboards", o.at(wall - s * 0.31, y + 0.45, mid), into, (4, 4, LootTable::Kitchen, 0.8), Some(Vec3::new(0.9, 0.45, 0.31)), loot);
                        0
                    }
                    0 => b.place("cupboard", o.at(x, y, z(deep - 1.2)), into, Some(("Kitchen cupboard", 4, 4, LootTable::Kitchen, 0.8)), loot),
                    1 => b.place("sideboard", o.at(x, y, z(deep - 1.4)), into, Some(("Sideboard", 5, 3, LootTable::Wardrobe, 1.3)), loot),
                    2 => b.place("suitcase", o.at(x - s * 0.5, y, z(deep - 1.4)), rng.random_range(0.0..TAU), Some(("Suitcase", 4, 3, LootTable::Suitcase, 0.55)), loot),
                    _ => b.place("box", o.at(x - s * 0.2, y, z(deep - 1.4)), rng.random_range(0.0..TAU), Some(("Box", 3, 2, LootTable::Civilian, 0.5)), loot),
                };
            }
        }
        Fit::Ward => {
            let n = ((deep - 1.2) / 1.7).max(1.0) as usize;
            for i in 0..n {
                for s in [-1.0f32, 1.0] {
                    if rng.random_bool(0.2) || w < 4.6 && s > 0.0 {
                        continue;
                    }
                    bed_with(b, o, [if s > 0.0 { xc - 1.08 } else { xa + 1.08 }, y, z(0.7 + i as f32 * 1.7)], s, true, true, rng);
                }
            }
            let dice = &mut StdRng::seed_from_u64(rng.random());
            let mut lockers = vec![];
            fitted(b, o, |j| {
                // A locker between each bed and the next, charts over them, and a screen left out.
                for (x, turn) in [(xa, PI * 0.5), (xc, -PI * 0.5)] {
                    for i in 0..n {
                        let d = 0.7 + i as f32 * 1.7 + 0.72;
                        if d < deep - 1.4 && (w >= 4.6 || x == xa) {
                            j.put(Vec3::new(x, y, z(d)), turn).bedside(dice);
                            lockers.push(Vec3::new(x + if x == xa { 0.2 } else { -0.2 }, y + 0.37, z(d)));
                        }
                    }
                    if dice.random_bool(0.6) {
                        j.put(Vec3::new(x, y, z(0.7)), turn).chart(x == xa);
                    }
                }
                if w > 5.6 {
                    j.put(Vec3::new(xm + dice.random_range(-0.2..0.2), y, z(0.7 + dice.random_range(0.0..0.6))), PI * 0.5 + dice.random_range(-0.4..0.4)).screen(dice);
                }
                j.put(Vec3::new(xa + 1.2, y, z(deep) ), if r.out > 0.0 { 0.0 } else { PI }).basin();
            });
            for at in lockers {
                b.block("locker", o.at(at.x, at.y, at.z), Vec3::new(0.19, 0.37, 0.19), o.yaw);
            }
            // (What the laboratory sent up was kept locked.)
            let lab = rng.random_bool(0.35);
            let has = if lab { ("Laboratory cupboard", 4, 4, LootTable::Laboratory, 0.8) } else { ("Medicine cupboard", 4, 4, LootTable::MedCabinet, 0.8) };
            let i = b.place("cupboard", o.at(xc - 0.36, y, z(deep - 0.75)), nx, Some(has), loot);
            if lab {
                b.lock(i, Lock::Cabinet);
            }
            if rng.random_bool(0.6) {
                b.place("medbox", o.at(xa + 0.6, y, z(deep - 0.7)), px, Some(("First aid box", 3, 2, LootTable::Medical, 0.5)), loot);
            }
        }
        Fit::Class => {
            // Rows of desks facing a blackboard.
            let (zm, wide) = ((r.z.0 + r.z.1) * 0.5, (deep - 1.2).min(3.4));
            let dice = &mut StdRng::seed_from_u64(rng.random());
            let desk = b.kit.props["desk"].size.y;
            let computer = dice.random_bool(0.45);
            fitted(b, o, |j| {
                j.put(Vec3::new(xa, y, zm), PI * 0.5).blackboard(wide.min(3.0));
                j.put(Vec3::new(xa + 0.38, y, zm + 0.3), PI * 0.5 + dice.random_range(-0.5..0.5)).chair(WOOD);
                j.put(Vec3::new(xa + 1.15, y, zm + 0.3), -PI * 0.5).desk_top(desk, computer, dice);
                j.globe(Vec3::new(-0.42, desk, 0.12));
                // At the back, for when nobody's listening.
                j.put(Vec3::new(xc, y, z(1.1)), -PI * 0.5).map();
                if deep > 3.4 {
                    j.put(Vec3::new(xc, y, z(2.1)), -PI * 0.5).chart(false);
                }
                j.put(Vec3::new(xa + 0.35, y, z(0.4)), 0.0).bin(dice);
            });
            b.place("desk", o.at(xa + 1.15, y, zm + 0.3), nx, Some(("Teacher's desk", 4, 2, LootTable::Classroom, 0.9)), loot);
            let mut x = xa + 2.5;
            while x < xc - 1.1 {
                for i in 0..((deep - 1.4) / 1.35).max(1.0) as usize {
                    if rng.random_bool(0.85) {
                        small_desk(b, o, x, y, z(0.75 + i as f32 * 1.35), if rng.random_bool(0.2) { rng.random_range(-0.5..0.5) } else { 0.0 });
                    }
                }
                x += 1.5;
            }
            if rng.random_bool(0.6) {
                let dice = &mut StdRng::seed_from_u64(rng.random());
                fitted(b, o, |j| j.put(Vec3::new(xc, y, z(deep - 1.7)), -PI * 0.5).bookcase(PINE, dice));
                b.store("Bookcase", o.at(xc - 0.14, y + 0.95, z(deep - 1.7)), nx, (4, 3, LootTable::Bookcase, 0.75), Some(Vec3::new(0.45, 0.95, 0.14)), loot);
            }
        }
        Fit::Desks => {
            for s in [-1.0f32, 1.0] {
                if w < 4.4 && s > 0.0 {
                    continue;
                }
                let x = if s > 0.0 { xc - 1.15 } else { xa + 1.15 };
                let turn = inward + PI + rng.random_range(-0.08..0.08);
                b.place("desk", o.at(x, y, z(1.4)), turn, Some(("Desk", 4, 2, LootTable::Office, 0.9)), loot);
                let (dice, high) = (&mut StdRng::seed_from_u64(rng.random()), b.kit.props["desk"].size.y);
                let computer = dice.random_bool(0.8);
                fitted(b, o, |j| {
                    j.put(Vec3::new(x, y, z(1.4)), turn - o.yaw).desk_top(high, computer, dice);
                    j.put(Vec3::new(x - s * 1.0, y, z(1.0)), 0.0).bin(dice);
                    let (wall, face) = (if s > 0.0 { xc } else { xa }, -s * PI * 0.5);
                    j.put(Vec3::new(wall, y, z(1.5)), face);
                    match dice.random_range(0..3) {
                        0 => j.notices(),
                        1 => j.map(),
                        _ => j.framed(1.65, (0.7, 0.5), dice.random_range(0..4), 0.0),
                    }
                    if s < 0.0 {
                        j.put(Vec3::new(wall, y, z(2.6)), face).clock(2.0);
                    }
                });
                // Pushed back from the desk, however it was left turned.
                let clear = 1.4 - b.kit.props["desk"].size.z * 0.5 - OFFICE_CHAIR - 0.05;
                let (askew, of) = (rng.random_range(-0.7..0.7), if s > 0.0 { PAINTS[2] } else { CHARCOAL });
                fitted(b, o, |j| j.put(Vec3::new(x + 0.05, y, z(clear)), turn - o.yaw + PI + askew).office_chair(of));
            }
            if deep > 3.4 {
                b.place("drawers", o.at(xa + 0.34, y, z(deep - 0.9)), px, Some(("Filing cabinet", 4, 3, LootTable::Office, 0.75)), loot);
                if rng.random_bool(0.25) {
                    let i = b.place("safe", o.at(xc - 0.4, y, z(deep - 0.8)), nx, Some(("Safe", 4, 3, LootTable::Safe, 0.6)), loot);
                    b.lock(i, Lock::Safe);
                } else {
                    // Or where they kept the servers.
                    let p = o.at(xc - 0.42, y, z(deep - 0.8));
                    if StdRng::seed_from_u64((p.x.to_bits() as u64) << 32 | (p.z.to_bits() ^ p.y.to_bits()) as u64).random_bool(0.16) {
                        fitted(b, o, |j| j.put(Vec3::new(xc - 0.42, y, z(deep - 0.8)), -PI * 0.5).rig(Vec3::ZERO, Rig::Rack));
                    }
                }
            }
        }
        Fit::Bunks => {
            for i in 0..((deep - 0.9) / 1.6).max(1.0) as usize {
                for s in [-1.0f32, 1.0] {
                    if w < 4.6 && s > 0.0 || rng.random_bool(0.12) {
                        continue;
                    }
                    let (x, z) = (if s > 0.0 { xc - 1.08 } else { xa + 1.08 }, z(0.65 + i as f32 * 1.6));
                    bed(b, o, [x, y, z], s, true, rng);
                    bed(b, o, [x, y + 1.0, z], s, true, rng);
                }
            }
            match rng.random_range(0..3) {
                0 => {
                    let i = b.place("weapon_crate", o.at(xm, y, z(deep - 1.7)), o.yaw + PI * 0.5 + rng.random_range(-0.2..0.2), Some(("Weapon crate", 6, 4, LootTable::Military, 0.9)), loot);
                    if rng.random_bool(0.5) {
                        b.lock(i, Lock::Crate);
                    }
                }
                1 => {
                    b.place("stash", o.at(xm, y, z(0.6)), inward, Some(("Kit box", 5, 3, LootTable::Stash, 0.9)), loot);
                    b.on_top("stash", o.at(xm, y, z(0.6)), inward, LootTable::OnBunk);
                }
                _ => {
                    b.place("cupboard", o.at(xm, y, z(0.4)), inward, Some(("Locker", 4, 4, LootTable::Locker, 0.8)), loot);
                }
            }
        }
        Fit::Cells => {
            // Bars across it, with a gap where the gate stands open.
            let steel = plain(&b.kit.steel[3]);
            let zb = z(deep - 1.5);
            let mut x = xa + 0.08;
            while x < xc {
                if (x - xm).abs() > 0.5 {
                    bx(b, o, [x, y + r.h * 0.5, zb], [0.03, r.h, 0.03], &steel, false);
                }
                x += 0.13;
            }
            bx(b, o, [xm, y + 2.1, zb], [w, 0.06, 0.06], &steel, false);
            let half = (w * 0.5 - 0.5) * 0.5;
            for s in [-1.0f32, 1.0] {
                b.solid(o.at(xm + s * (0.5 + half), y + r.h * 0.5, zb), Vec3::new(half, r.h * 0.5, 0.03), o.yaw);
            }
            bed(b, o, [xa + 1.08, y, z(0.6)], -1.0, true, rng);
            if deep > 3.2 {
                fitted(b, o, |j| {
                    j.put(Vec3::new(xc, y, z(1.35)), -PI * 0.5).toilet();
                    j.put(Vec3::new(xa + 0.35, y, z(1.4)), 0.0).bucket();
                });
                b.block("toilet", o.at(xc - 0.3, y + 0.22, z(1.35)), Vec3::new(0.3, 0.22, 0.2), o.yaw);
            }
            if rng.random_bool(0.5) {
                b.place("stash", o.at(xc - 0.6, y, z(0.6)), inward, Some(("Evidence box", 5, 3, LootTable::Evidence, 0.9)), loot);
            }
        }
        Fit::Suite => {
            let s = side(rng);
            homely(b, o, r, z(1.65), rng);
            if deep > 7.0 {
                // The half of it away from the window: somewhere to sit, and something to read.
                let (dice, wall, turn) = (&mut StdRng::seed_from_u64(rng.random()), if s > 0.0 { xa } else { xc }, s * PI * 0.5);
                fitted(b, o, |j| {
                    j.put(Vec3::new(xm, r.y + 0.01, z(5.2)), 0.0).rug(dice.random_range(0..2), 1.9, 2.6, dice);
                    j.put(Vec3::new(wall + s * 0.75, y, z(4.7)), turn + dice.random_range(-0.4..0.4)).armchair(dice);
                    j.put(Vec3::new(wall, y, z(6.2)), turn).bookcase(WOOD, dice);
                    for (x, turn, d) in [(xa, PI * 0.5, 3.9), (xc, -PI * 0.5, 4.6)] {
                        j.put(Vec3::new(x, y, z(d)), turn).framed(1.75, (0.85, 0.62), dice.random_range(0..4), dice.random_range(-0.03..0.03));
                    }
                });
                b.block("armchair", o.at(wall + s * 0.75, y + 0.25, z(4.7)), Vec3::new(0.38, 0.25, 0.38), o.yaw);
                b.block("bookcase", o.at(wall + s * 0.14, y + 0.95, z(6.2)), Vec3::new(0.14, 0.95, 0.45), o.yaw);
            }
            let (x, opposite, into) = if s > 0.0 { (xc - 1.1, xa + 0.4, px) } else { (xa + 1.1, xc - 0.4, nx) };
            bed(b, o, [x, y, z(1.2)], s, false, rng);
            bed(b, o, [x, y, z(2.12)], s, false, rng);
            b.place("cupboard", o.at(opposite, y, z(1.3)), into, Some(("Wardrobe", 4, 4, LootTable::Wardrobe, 0.8)), loot);
            if deep > 4.8 {
                b.place("sofa", o.at(opposite + s * 0.2, y, z(deep - 2.0)), into, None, loot);
                b.place("suitcase", o.at(x, y, z(deep - 1.4)), rng.random_range(0.0..TAU), Some(("Guest's case", 4, 3, LootTable::Suitcase, 0.55)), loot);
            }
        }
        Fit::Marked => {
            // Bricked up, and lit by whoever was here last. The chest's at the far end, under the
            // stag; what they traded in is stacked down the sides.
            let turn = if r.out > 0.0 { o.rot * Quat::from_rotation_y(PI) } else { o.rot };
            b.emblem(o.at(xm, y + 1.75, z(0.03)), turn, 1.3);
            b.place("weapon_crate", o.at(xm, y, z(0.55)), inward, Some(("Marked chest", 8, 6, LootTable::Marked, 0.95)), loot);
            b.place("stash", o.at(xa + 0.6, y, z(0.6)), inward, Some(("Gun crate", 6, 4, LootTable::Military, 0.9)), loot);
            b.place("safe", o.at(xc - 0.45, y, z(0.5)), inward, Some(("Safe", 4, 3, LootTable::Safe, 0.6)), loot);
            if deep > 3.4 {
                b.place("shelves", o.at(xa + 0.3, y, z(deep - 1.7)), px, Some(("Shelves", 6, 4, LootTable::Locked, 0.8)), loot);
                b.place("cupboard", o.at(xc - 0.36, y, z(deep - 1.9)), nx, Some(("Medicine cupboard", 4, 4, LootTable::MedCabinet, 0.8)), loot);
            }
            // Candles, round the chest.
            for i in 0..9 {
                let a = PI * (0.08 + 0.84 * i as f32 / 8.0);
                let (cx, cz, h) = (xm + a.cos() * 1.05, 0.62 + a.sin() * 0.95, 0.08 + 0.1 * ((i * 5) % 4) as f32 / 3.0);
                b.candle(o.at(cx, y, z(cz)), 0.022 + 0.004 * (i % 3) as f32, h);
            }
        }
        Fit::Dining => {
            let dice = &mut StdRng::seed_from_u64(rng.random());
            let n = ((deep - 2.2) / 2.2).clamp(1.0, 4.0) as usize;
            for i in 0..n {
                let c = Vec3::new(xm + dice.random_range(-0.15..0.15), y, z(1.4 + i as f32 * 2.2));
                fitted(b, o, |j| {
                    j.put(c, PI * 0.5 + dice.random_range(-0.06..0.06)).table(1.3, WOOD, dice);
                    for (s, e) in [(-1.0f32, -0.34f32), (-1.0, 0.34), (1.0, -0.34), (1.0, 0.34)] {
                        // Some pushed in, some pushed back, and some taken for firewood.
                        if dice.random_bool(0.8) {
                            j.put(c + Vec3::new(s * dice.random_range(0.55..0.85), 0.0, e), -s * PI * 0.5 + dice.random_range(-0.3..0.3)).chair(WOOD);
                        }
                    }
                });
                b.block("table", o.at(c.x, y + 0.375, c.z), Vec3::new(0.39, 0.375, 0.65), o.yaw);
            }
            fitted(b, o, |j| {
                j.put(Vec3::new(xa, y, z(deep - 1.6)), PI * 0.5).dresser(WOOD, dice);
                for (x, turn) in [(xa, PI * 0.5), (xc, -PI * 0.5)] {
                    for d in [1.8, 4.4] {
                        if d < deep - 2.4 && dice.random_bool(0.85) {
                            j.put(Vec3::new(x, y, z(d)), turn).framed(1.75, (0.85, 0.62), dice.random_range(0..4), dice.random_range(-0.04..0.04));
                        }
                    }
                }
                j.put(Vec3::new(xc, y, z(deep - 2.6)), -PI * 0.5).clock(2.1);
            });
            b.block("dresser", o.at(xa + 0.21, y + 0.95, z(deep - 1.6)), Vec3::new(0.21, 0.95, 0.6), o.yaw);
            let i = b.place("weapon_crate", o.at(xc - 0.7, y, z(deep - 1.2)), nx, Some(("Armoury chest", 6, 4, LootTable::Military, 0.9)), loot);
            if rng.random_bool(0.6) {
                b.lock(i, Lock::Crate);
            }
        }
        Fit::Hall => {
            // A long table and benches, or stores round the walls.
            let wood: Finish = (b.kit.boards.clone(), 2.0);
            if rng.random_bool(0.5) {
                let l = (deep - 2.6).max(1.6);
                let zt = z(0.7 + l * 0.5);
                bx(b, o, [xm, y + 0.76, zt], [0.95, 0.08, l], &wood, true);
                for s in [-1.0f32, 1.0] {
                    bx(b, o, [xm, y + 0.38, zt + s * l * 0.4], [0.7, 0.72, 0.1], &wood, false);
                    bx(b, o, [xm + s * 0.8, y + 0.42, zt], [0.3, 0.06, l], &wood, true);
                    for e in [-1.0f32, 1.0] {
                        bx(b, o, [xm + s * 0.8, y + 0.2, zt + e * l * 0.4], [0.26, 0.4, 0.07], &wood, false);
                    }
                }
                // Laid, for whoever's still coming.
                let dice = &mut StdRng::seed_from_u64(rng.random());
                fitted(b, o, |j| {
                    for i in 0..(l / 0.62) as usize {
                        for s in [-1.0f32, 1.0] {
                            if dice.random_bool(0.7) {
                                j.put(Vec3::new(xm + s * 0.3, y + 0.802, zt - l * 0.5 + 0.35 + i as f32 * 0.62), dice.random_range(0.0..TAU)).left_behind(dice);
                            }
                        }
                    }
                });
            } else {
                b.place("barrel", o.at(xa + 0.5, y, z(0.6)), 0.0, None, loot);
                b.place("barrel", o.at(xa + 0.5, y, z(1.3)), 0.6, None, loot);
                crate_stack(b, o.at(xc - 0.5, y, z(0.7)), o.yaw + 0.2, rng);
            }
            let i = b.place("weapon_crate", o.at(xc - 0.7, y, z(deep - 1.2)), nx, Some(("Armoury chest", 6, 4, LootTable::Military, 0.9)), loot);
            if rng.random_bool(0.6) {
                b.lock(i, Lock::Crate);
            }
        }
    }
    for _ in 0..rng.random_range(0..3) {
        let p = Vec2::new(rng.random_range(xa + 0.4..xc - 0.4), rng.random_range(r.z.0 + 0.4..r.z.1 - 0.4));
        b.decor(if rng.random_bool(0.6) { "rusty_can" } else { "trash_bag" }, o.at(p.x, y + 0.04, p.y), Quat::from_rotation_y(rng.random_range(0.0..TAU)), rng.random_range(0.7..1.0));
    }
}

/// Just inside the front door: a counter, somewhere to wait.
fn lobby(b: &mut Builder, o: &Spot, y: f32, (xa, xc, za, zc): (f32, f32, f32, f32), fit: Fit, rng: &mut StdRng, loot: &mut StdRng) {
    if fit == Fit::Flat || xc - xa < 4.6 {
        b.place("box", o.at(xc - 0.5, y, za + 0.8), o.yaw, Some(("Parcel", 3, 2, LootTable::Cargo, 0.5)), loot);
        return;
    }
    let zm = (za + zc) * 0.5;
    let l = (zc - za - 1.6).min(3.0);
    fitted(b, o, |j| j.put(Vec3::new(xc - 1.0, y, zm), -PI * 0.5).counter(l, WOOD, PINE));
    b.loose(o.at(xc - 0.98, y + COUNTER, zm + l * 0.22), o.yaw - PI * 0.5, LootTable::OnDesk);
    // Whoever sat behind it had a computer, more often than not.
    let at = Vec3::new(xc - 1.02, y + COUNTER, zm - l * 0.22);
    let p = o.at(at.x, at.y, at.z);
    let dice = &mut StdRng::seed_from_u64((p.x.to_bits() as u64) << 32 | p.z.to_bits() as u64);
    if l > 1.8 && dice.random_bool(0.7) {
        fitted(b, o, |j| j.put(at, PI * 0.5).rig(Vec3::ZERO, Rig::Counter(-1.0)));
    }
    b.block("counter", o.at(xc - 1.0, y + COUNTER * 0.5, zm), Vec3::new(0.31, COUNTER * 0.5, l * 0.5), o.yaw);
    b.place("drawers", o.at(xc - 0.3, y, zm), o.yaw - PI * 0.5, Some(("Front desk drawers", 4, 3, LootTable::Office, 0.75)), loot);
    for i in 0..3 {
        b.decor("cafe_chair", o.at(xa + 0.4, y, zm - 0.8 + i as f32 * 0.75), Quat::from_rotation_y(o.yaw + PI * 0.5 + rng.random_range(-0.1..0.1)), 1.0);
    }
}

// --- each of them ----------------------------------------------------------------------------------

/// Which finishes a place would use here, and which building of its own this is.
pub struct Palette {
    pub brick: Finish,
    pub render: Finish,
    pub roof: Finish,
    pub nth: usize,
}

/// A tower block: concrete, balconies, a coloured band.
pub fn block(b: &mut Builder, o: &Spot, (w, d, floors): (f32, f32, u8), pal: &Palette, rng: &mut StdRng, loot: &mut StdRng) {
    let k = b.kit;
    let concrete = [1usize, 5, 1, 10][pal.nth % 4] % k.renders.len();
    let panel = [&k.fascias[5], &k.steel[1], &k.frames[1], &k.fascias[4], &k.fascias[3]][pal.nth % 5].clone();
    let long = w / d > 2.0;
    let p = Big {
        w,
        z0: 0.0,
        d,
        floors,
        storey: 3.0,
        wall: k.renders[concrete].clone(),
        thick: 0.28,
        trim: k.upvc.clone(),
        band: (floors < 6).then(|| pal.render.clone()),
        win: (1.7, 0.9, 1.35),
        per_room: if long { 1 } else { 2 },
        room: if long { 5.0 } else { 5.8 },
        fit: Fit::Flat,
        back: None,
        open: if floors > 6 { 0.12 } else { 0.22 },
        paint: k.paint[2].clone(),
        floor: k.floors[2].clone(),
        made: Ground::Wood,
        top: Top::Flat,
        door: (2.2, 2.4),
        balconies: Some(plain(&panel)),
    };
    big(b, o, &p, rng, loot);
    canopy(b, o, 0.0, 3.4, 1.9, 2.6);
    bx(b, o, [0.0, FLOOR + 2.95, -0.06], [2.6, 0.4, 0.08], &plain(&panel), false);
}

/// A porch over a door: a slab on two posts.
fn canopy(b: &mut Builder, o: &Spot, z0: f32, w: f32, d: f32, h: f32) {
    let conc: Finish = (b.kit.concrete.clone(), 3.0);
    bx(b, o, [0.0, FLOOR + h, z0 - d * 0.5], [w, 0.18, d], &conc, true);
    bx(b, o, [0.0, FLOOR - 0.12, z0 - d * 0.5], [w, 0.24, d], &conc, true);
    for s in [-1.0f32, 1.0] {
        bx(b, o, [s * (w * 0.5 - 0.12), FLOOR + h * 0.5, z0 - d + 0.14], [0.12, h, 0.12], &plain(&b.kit.frame), true);
    }
}

/// Columns across the front, `n` of them, with a pediment on top.
fn portico(b: &mut Builder, o: &Spot, (w, h, deep): (f32, f32, f32), n: usize, stone: &Finish, slate: &Finish) {
    let conc: Finish = (b.kit.concrete.clone(), 3.0);
    for i in 0..3 {
        let more = 0.35 * (2 - i) as f32;
        bx(b, o, [0.0, FLOOR - 0.42 + 0.14 * i as f32, -(deep + more) * 0.5], [w + more * 2.0, 0.28, deep + more], &conc, true);
    }
    let r = 0.42;
    for i in 0..n {
        let x = (i as f32 / (n - 1) as f32 - 0.5) * (w - 1.2);
        turned(b, o, [x, FLOOR, 0.6 - deep], &[(r + 0.16, 0.0), (r + 0.16, 0.16), (r + 0.05, 0.22), (r, 0.4), (r * 0.98, h * 0.4), (r * 0.84, h - 0.45), (r * 0.98, h - 0.3), (r + 0.12, h - 0.18), (r + 0.12, h)], 18, stone, Some((r, h)));
    }
    bx(b, o, [0.0, FLOOR + h + 0.45, -deep * 0.5], [w, 0.9, deep], stone, false);
    bx(b, o, [0.0, FLOOR + h + 0.96, -deep * 0.5 - 0.12], [w + 0.4, 0.14, deep + 0.35], stone, false);
    // The pediment runs back to the wall.
    let rise = w * 0.13;
    let pitch = (rise / (w * 0.5)).atan();
    let y = FLOOR + h + 1.02;
    let gable = gable_mesh(w, rise, 0.4, stone.1);
    b.piece(&gable, Transform::from_translation(o.at(0.0, y, 0.35 - deep)).with_rotation(o.rot * Quat::from_rotation_y(PI * 0.5)), stone.0.clone(), true);
    for s in [-1.0f32, 1.0] {
        tilted(b, o, [s * (w * 0.25 + 0.05), y + rise * 0.5 + 0.06, -deep * 0.5 - 0.1], Quat::from_rotation_z(-s * pitch), [(w * 0.5 + 0.3) / pitch.cos(), 0.16, deep + 0.4], slate);
    }
}

/// A clock face looking along -z (turned by `turn`), stopped at `hour`.
pub fn dial(b: &mut Builder, o: &Spot, at: [f32; 3], turn: f32, r: f32, hour: f32) {
    let (white, black) = (plain(&b.kit.chalk), plain(&b.kit.dark_room));
    let q = Quat::from_rotation_y(turn);
    let up = Transform::from_translation(o.at(at[0], at[1], at[2])).with_rotation(o.rot * q * Quat::from_rotation_x(-PI * 0.5));
    b.piece(&lathe(&[(r, 0.0), (r, 0.06), (0.0, 0.061)], 28, 1.0), up, white.0, true);
    b.piece(&lathe(&[(r + 0.09, 0.0), (r + 0.09, 0.1), (r - 0.02, 0.1)], 28, 1.0), up, black.0.clone(), true);
    let mut on = |a: f32, from: f32, to: f32, wide: f32, lift: f32| {
        let (s, c) = a.sin_cos();
        let m = (from + to) * 0.5;
        let p = Vec3::from(at) + q * Vec3::new(-s * m, c * m, -0.06 - lift);
        tilted(b, o, p.to_array(), q * Quat::from_rotation_z(a), [wide, to - from, 0.02], &black);
    };
    for i in 0..12 {
        on(i as f32 * TAU / 12.0, r * if i % 3 == 0 { 0.74 } else { 0.82 }, r * 0.93, r * 0.05, 0.01);
    }
    on(hour / 12.0 * TAU, -r * 0.1, r * 0.5, r * 0.075, 0.02);
    on(hour.fract() * TAU, -r * 0.14, r * 0.78, r * 0.05, 0.03);
}

pub fn hall(b: &mut Builder, o: &Spot, (w, d, floors): (f32, f32, u8), of: Office, pal: &Palette, rng: &mut StdRng, loot: &mut StdRng) {
    let k = b.kit;
    let ashlar = k.stone[1 % k.stone.len()].clone();
    let slate = k.roofs[0].clone();
    let conc = k.renders[1 % k.renders.len()].clone();
    let base = Big {
        w,
        z0: 0.0,
        d,
        floors,
        storey: 3.7,
        wall: pal.brick.clone(),
        thick: 0.35,
        trim: k.upvc.clone(),
        band: None,
        win: (1.5, 0.95, 1.8),
        per_room: 2,
        room: 5.4,
        fit: Fit::Desks,
        back: None,
        open: 0.5,
        paint: k.paint[0].clone(),
        floor: k.floors[0].clone(),
        made: Ground::Tile,
        top: Top::Flat,
        door: (2.4, 2.7),
        balconies: None,
    };
    match of {
        Office::Hospital => {
            let p = Big { wall: k.renders[11 % k.renders.len()].clone(), band: Some(conc), win: (2.1, 0.95, 1.6), fit: Fit::Ward, paint: k.paint[1].clone(), floor: k.floors[1].clone(), open: 0.45, ..base };
            big(b, o, &p, rng, loot);
            canopy(b, o, 0.0, 9.0, 4.5, 3.3);
            // A green cross on the roof.
            let y = FLOOR + floors as f32 * 3.7 + 2.0;
            for s in [[2.6, 0.85, 0.3], [0.85, 2.6, 0.32]] {
                bx(b, o, [0.0, y, 0.2], s, &plain(&k.steel[0]), false);
            }
            for x in [-0.3f32, 0.3] {
                bx(b, o, [x, y - 1.3, 0.3], [0.12, 1.4, 0.12], &plain(&k.frame), false);
            }
        }
        Office::School => {
            let p = Big { win: (2.2, 0.85, 2.1), room: 7.4, fit: Fit::Class, paint: k.paint[4].clone(), floor: k.floors[2].clone(), made: Ground::Wood, top: Top::Pitched(pal.roof.clone()), open: 0.6, trim: k.frames[4 % k.frames.len()].clone(), ..base };
            big(b, o, &p, rng, loot);
            canopy(b, o, 0.0, 4.4, 2.2, 3.0);
            // A little turret for the bell.
            let y = FLOOR + floors as f32 * 3.7 + d * 0.5 * 0.55f32.tan();
            let white = plain(&k.trim);
            for (x, z) in [(-0.7, -0.7), (0.7, -0.7), (0.7, 0.7), (-0.7, 0.7f32)] {
                bx(b, o, [x, y + 1.2, d * 0.5 + z], [0.18, 2.4, 0.18], &white, false);
            }
            bx(b, o, [0.0, y + 0.1, d * 0.5], [1.9, 0.7, 1.9], &white, false);
            turned(b, o, [0.0, y + 1.3, d * 0.5], &[(0.36, 0.0), (0.28, 0.2), (0.2, 0.5), (0.05, 0.6)], 12, &plain(&k.terracotta), None);
            b.piece(&spire_mesh(1.1, 1.7, pal.roof.1), Transform::from_translation(o.at(0.0, y + 2.4, d * 0.5)).with_rotation(o.rot), pal.roof.0.clone(), true);
        }
        Office::Police => {
            let blue = plain(&k.fascias[3]);
            let p = Big { wall: conc, win: (1.3, 1.25, 1.2), back: Some(Fit::Cells), paint: k.paint[3].clone(), floor: k.floors[3].clone(), made: Ground::Concrete, open: 0.6, ..base };
            big(b, o, &p, rng, loot);
            canopy(b, o, 0.0, 4.6, 2.4, 3.0);
            bx(b, o, [0.0, FLOOR + 3.4, -0.05], [w + 0.1, 0.5, 0.1], &blue, false);
            for s in [-1.0f32, 1.0] {
                bx(b, o, [s * 3.1, FLOOR + 1.2, -2.2], [0.14, 2.9, 0.14], &plain(&k.frame), true);
                turned(b, o, [s * 3.1, FLOOR + 2.65, -2.2], &[(0.05, 0.0), (0.2, 0.05), (0.22, 0.3), (0.12, 0.45), (0.0, 0.46)], 10, &blue, None);
            }
        }
        Office::Civic => {
            let p = Big { wall: ashlar.clone(), thick: 0.45, storey: 4.2, win: (1.4, 0.95, 2.3), paint: k.paint[5].clone(), floor: k.floors[4].clone(), open: 0.55, door: (2.6, 3.1), ..base };
            big(b, o, &p, rng, loot);
            portico(b, o, ((w * 0.42).clamp(8.0, 15.0), 4.2 * floors.min(2) as f32 - 0.6, 3.6), if w > 30.0 { 6 } else { 4 }, &ashlar, &slate);
            // A cornice, and a course of stone between the floors.
            for f in 1..floors {
                bx(b, o, [0.0, FLOOR + 4.2 * f as f32, -0.03], [w + 0.16, 0.26, 0.14], &ashlar, false);
            }
            bx(b, o, [0.0, FLOOR + 4.2 * floors as f32 + 0.1, -0.12], [w + 0.7, 0.32, 0.5], &ashlar, false);
        }
        Office::Barracks => {
            let p = Big { fit: Fit::Bunks, back: Some(Fit::Hall), win: (1.2, 1.0, 1.4), top: Top::Pitched(k.sheets[0].clone()), paint: k.paint[3].clone(), floor: k.floors[3].clone(), made: Ground::Concrete, trim: k.frames[2 % k.frames.len()].clone(), open: 0.55, storey: 3.3, door: (2.0, 2.4), ..base };
            big(b, o, &p, rng, loot);
            canopy(b, o, 0.0, 3.6, 1.6, 2.7);
        }
        Office::Station => {
            let p = Big { storey: 4.4, win: (1.4, 0.9, 2.5), top: Top::Pitched(slate), paint: k.paint[4].clone(), floor: k.floors[4].clone(), open: 0.7, door: (2.8, 3.0), trim: k.frames[4 % k.frames.len()].clone(), ..base };
            big(b, o, &p, rng, loot);
            // Glass on iron along both faces.
            let iron = plain(&k.steel[0]);
            for (z, s) in [(0.0, -1.0f32), (d, 1.0)] {
                tilted(b, o, [0.0, FLOOR + 3.75, z + s * 1.5], Quat::from_rotation_x(s * 0.12), [w, 0.08, 3.1], &k.sheets[0].clone());
                let n = (w / 5.0) as i32 | 1;
                for i in 0..=n {
                    let x = (i as f32 / n as f32 - 0.5) * (w - 0.6);
                    turned(b, o, [x, 0.0, z + s * 2.75], &[(0.16, 0.0), (0.16, 0.3), (0.075, 0.42), (0.065, 3.2), (0.14, 3.35), (0.14, 3.6)], 10, &iron, Some((0.09, 3.5)));
                }
                // Its valance, cut into points.
                for i in 0..if b.shell { 0 } else { (w / 0.34) as i32 } {
                    tilted(b, o, [(i as f32 + 0.5) * 0.34 - w * 0.5, FLOOR + 3.52, z + s * 3.02], Quat::from_rotation_z(PI * 0.25), [0.2, 0.2, 0.02], &plain(&k.trim));
                }
            }
            dial(b, o, [0.0, FLOOR + 3.3, -3.0], 0.0, 0.5, 4.6);
        }
    }
}

/// The palace (Queenswell's grand hotel): tall windows behind columns, under a dome.
pub fn palace(b: &mut Builder, o: &Spot, rng: &mut StdRng, loot: &mut StdRng) {
    let k = b.kit;
    let stone = k.stone[1 % k.stone.len()].clone();
    let copper = plain(&k.fascias[5]);
    let p = Big {
        w: 47.0,
        z0: 0.0,
        d: 21.5,
        floors: 3,
        storey: 4.6,
        wall: stone.clone(),
        thick: 0.55,
        trim: k.upvc.clone(),
        band: None,
        win: (1.5, 1.0, 2.7),
        per_room: 2,
        room: 5.4,
        fit: Fit::Suite,
        back: Some(Fit::Dining),
        open: 0.5,
        paint: k.paint[5].clone(),
        floor: k.floors[4].clone(),
        made: Ground::Tile,
        top: Top::Flat,
        door: (3.0, 3.4),
        balconies: None,
    };
    big(b, o, &p, rng, loot);
    portico(b, o, (17.0, 8.6, 4.0), 6, &stone, &k.roofs[0].clone());
    let h = FLOOR + 13.8;
    bx(b, o, [0.0, h + 0.05, -0.14], [48.2, 0.4, 0.6], &stone, false);
    for f in 1..3 {
        bx(b, o, [0.0, FLOOR + 4.6 * f as f32, -0.04], [47.2, 0.3, 0.16], &stone, false);
    }
    // Pilasters between the windows at each end.
    for s in [-1.0f32, 1.0] {
        for x in [23.1f32, 18.0, 12.8] {
            bx(b, o, [s * x, FLOOR + 6.9, -0.12], [0.55, 13.6, 0.26], &stone, false);
        }
    }
    // A drum of little columns, and the dome on it, clear of the stairs' own roof.
    let z = 6.0;
    turned(b, o, [0.0, h, z], &[(4.9, 0.0), (4.9, 1.0), (4.5, 1.0), (4.5, 3.6), (5.0, 3.7), (5.0, 4.0), (4.7, 4.05)], 32, &stone, Some((4.7, 6.0)));
    for i in 0..16 {
        let a = i as f32 / 16.0 * TAU;
        turned(b, o, [a.sin() * 4.72, h + 1.0, z + a.cos() * 4.72], &[(0.2, 0.0), (0.17, 2.6)], 8, &stone, None);
        if i % 2 == 0 {
            let m = a + TAU / 32.0;
            b.slab(o.at(m.sin() * 4.46, h + 2.3, z + m.cos() * 4.46), Vec3::new(0.7, 1.9, 0.12), o.yaw + m, k.dark_room.clone(), 1.0, false);
        }
    }
    let dome: Vec<(f32, f32)> = (0..=9).map(|i| (i as f32 / 9.0 * 1.42).sin_cos()).map(|(s, c)| (4.7 * c, 4.05 + 4.6 * s)).collect();
    turned(b, o, [0.0, h, z], &dome, 32, &copper, None);
    turned(b, o, [0.0, h + 8.5, z], &[(0.75, 0.0), (0.7, 1.2), (0.95, 1.25), (0.85, 1.45), (0.35, 2.0), (0.06, 2.3), (0.04, 4.2)], 14, &copper, None);
}

/// A castle keep: walls a yard thick, slits, and corner turrets.
pub fn keep(b: &mut Builder, o: &Spot, rng: &mut StdRng, loot: &mut StdRng) {
    let k = b.kit;
    let stone = k.stone[2 % k.stone.len()].clone();
    let p = Big {
        w: 20.0,
        z0: 2.0,
        d: 20.0,
        floors: 4,
        storey: 4.2,
        wall: stone.clone(),
        thick: 1.0,
        trim: k.frame.clone(),
        band: None,
        win: (0.7, 1.2, 1.7),
        per_room: 2,
        room: 5.6,
        fit: Fit::Hall,
        back: None,
        open: 0.75,
        paint: k.stone[0].0.clone(),
        floor: (k.boards.clone(), 2.2),
        made: Ground::Wood,
        top: Top::Crowned,
        door: (2.2, 2.9),
        balconies: None,
    };
    big(b, o, &p, rng, loot);
    let h = 4.2 * 4.0 + FLOOR;
    let slate = k.roofs[0].clone();
    for (x, z) in [(-10.0, 2.0), (10.0, 2.0), (10.0, 22.0), (-10.0, 22.0f32)] {
        turned(b, o, [x, -0.6, z], &[(2.2, 0.0), (1.95, 1.4), (1.9, h + 1.0), (2.25, h + 1.7), (2.25, h + 3.2), (1.9, h + 3.2)], 20, &stone, Some((1.95, h + 3.8)));
        turned(b, o, [x, h + 2.4, z], &[(2.45, 0.0), (0.0, 4.4)], 20, &slate, None);
        let q = Vec2::new(x, z - 12.0).normalize();
        for y in [4.0f32, 9.0, 14.0] {
            b.slab(o.at(x + q.x * 1.9, y, z + q.y * 1.9), Vec3::new(0.18, 1.3, 0.12), o.yaw + q.x.atan2(q.y), k.dark_room.clone(), 1.0, false);
        }
    }
    // Up to the door, and a flag over it all.
    bx(b, o, [0.0, -0.05, 1.3], [3.4, 0.4, 1.5], &(k.concrete.clone(), 3.0), true);
    bx(b, o, [6.0, h + 4.0, 5.0], [0.12, 7.0, 0.12], &plain(&k.frame), false);
    let flag = plain(&k.curtains[2]);
    for i in 0..5 {
        let a = (i as f32 * 1.1).sin() * 0.25;
        tilted(b, o, [6.35 + i as f32 * 0.58, h + 6.6 - i as f32 * 0.05, 5.0 + a * 0.4], Quat::from_rotation_y(a), [0.62, 1.7, 0.03], &flag);
    }
}

/// Two towers, a nave as tall as four houses, coloured glass, and aisles you can walk.
pub fn cathedral(b: &mut Builder, o: &Spot, rng: &mut StdRng, loot: &mut StdRng) {
    let k = b.kit;
    let stone = k.stone[1 % k.stone.len()].clone();
    let slate = k.roofs[0].clone();
    let conc: Finish = (k.concrete.clone(), 3.0);
    let (dark, iron) = (plain(&k.dark_room), plain(&k.frame));
    let y = 0.3f32;
    let (hw, z1, low, high, t) = (10.4f32, 43.0f32, 6.8f32, 14.5f32, 0.8f32);
    let nave = 5.6f32;
    bx(b, o, [0.0, y - 0.6, z1 * 0.5 - 1.0], [hw * 2.0 + 0.4, 1.2, z1 + 2.4], &conc, true);
    for i in 0..2 {
        let i = i as f32;
        bx(b, o, [0.0, y - 0.75 - 0.15 * i, -3.4], [11.0 + i * 1.0, 1.2, 4.4 + i], &conc, true);
    }
    b.floor(Ground::Tile);
    // The aisles' outside walls, and the clerestory over the arcades.
    let n = 7;
    let bay = z1 / n as f32;
    let middle = |i: usize| (i as f32 + 0.5) * bay - z1 * 0.5;
    let wins: Vec<_> = (0..n).map(|i| (middle(i), 1.9, 1.8, 5.6)).collect();
    let lights: Vec<_> = (0..n).map(|i| (middle(i), 1.7, 1.2, 5.2)).collect();
    for s in [-1.0f32, 1.0] {
        let x = s * (hw - t * 0.5);
        wall_z(b, o, [x, y, z1 * 0.5], (z1, low, t), &wins, &stone, true);
        wall_z(b, o, [s * nave, y + high - 6.4, z1 * 0.5], (z1, 6.4, 0.6), &lights, &stone, true);
        // Lean-to roofs over the aisles.
        let run = hw - nave + 0.3;
        let pitch: f32 = 0.32;
        tilted(b, o, [s * (nave + run * 0.5), y + low + run * 0.5 * pitch.tan() + 0.1, z1 * 0.5], Quat::from_rotation_z(-s * pitch), [run / pitch.cos() + 0.3, 0.16, z1 + 0.6], &slate);
        for i in 0..n {
            let z = z1 * 0.5 + middle(i);
            pointed(b, o, [x, y, z], (1.9, 1.8, 5.6), t, &stone, i + if s > 0.0 { 3 } else { 0 });
            pointed(b, o, [s * nave, y + high - 6.4, z], (1.7, 1.2, 5.2), 0.6, &stone, i * 2 + 1);
        }
        for i in 0..=n {
            // Buttresses, and the arches that fly from them to the high wall.
            let z = i as f32 * bay;
            bx(b, o, [s * (hw + 0.45), y + 3.0, z], [1.1, 6.6, 0.8], &stone, true);
            bx(b, o, [s * (hw + 0.45), y + 7.4, z], [0.7, 3.0, 0.7], &stone, false);
            b.piece(&spire_mesh(0.45, 1.6, 1.0), Transform::from_translation(o.at(s * (hw + 0.45), y + 8.9, z)).with_rotation(o.rot), stone.0.clone(), true);
            let f = |q: f32| Vec3::new(s * (hw + 0.4 - q * (hw - nave)), y + 7.9 + 3.6 * (q * PI * 0.5).sin(), z);
            for j in 0..5 {
                bar(b, o, f(j as f32 / 5.0), f((j + 1) as f32 / 5.0), 0.42, &stone);
            }
        }
    }
    // The back wall, and the great window over the altar.
    wall(b, o, [0.0, y, z1 - t * 0.5], (nave * 2.0 + 0.6, high, t), &[(0.0, 5.2, 4.0, 12.6)], &stone, true);
    pointed_head(b, o, [0.0, y, z1 - t * 0.5], (5.2, 12.6), t - 0.04, &stone);
    if !b.shell {
        for i in 1..4 {
            bx(b, o, [(i as f32 / 4.0 - 0.5) * 5.2, y + 8.3, z1 - t * 0.5], [0.16, 8.6, 0.2], &stone, false);
        }
        leaded(b, o, [0.0, y + 8.3, z1 - t * 0.5], (5.2, 8.6), false, 4);
    }
    for s in [-1.0f32, 1.0] {
        bx(b, o, [s * (hw + nave) * 0.5, y + low * 0.5 + 0.6, z1 - t * 0.5], [hw - nave, low + 1.2, t], &stone, true);
    }
    // The west front: a door, a rose window, a tower either side.
    let door = 3.0f32;
    wall(b, o, [0.0, y, t * 0.5], (nave * 2.0 + 0.4, high, t), &[(0.0, door, 0.0, 4.6)], &stone, true);
    pointed_head(b, o, [0.0, y, t * 0.5], (door, 4.6), t + 0.3, &stone);
    for i in 0..3 {
        let g = i as f32 * 0.22;
        for s in [-1.0f32, 1.0] {
            turned(b, o, [s * (door * 0.5 + 0.2 + g), y, -0.1 - g * 0.8], &[(0.16, 0.0), (0.12, 0.2), (0.12, 3.0), (0.18, 3.15)], 9, &stone, None);
        }
    }
    rose(b, o, [0.0, y + 9.4, -0.02], 2.3);
    let pitch: f32 = 0.82;
    let rise = (nave + 0.3) * pitch.tan();
    let gable = gable_mesh(nave * 2.0 + 0.6, rise, t, stone.1);
    for z in [t * 0.5, z1 - t * 0.5] {
        b.piece(&gable, Transform::from_translation(o.at(0.0, y + high, z)).with_rotation(o.rot * Quat::from_rotation_y(PI * 0.5)), stone.0.clone(), true);
    }
    for s in [-1.0f32, 1.0] {
        let run = nave + 0.7;
        tilted(b, o, [s * run * 0.5, y + high + rise - run * 0.5 * pitch.tan() + 0.08, z1 * 0.5], Quat::from_rotation_z(-s * pitch), [run / pitch.cos(), 0.16, z1 + 0.5], &slate);
    }
    bx(b, o, [0.0, y + high + rise + 0.1, z1 * 0.5], [0.3, 0.3, z1 + 0.6], &conc, false);
    for s in [-1.0f32, 1.0] {
        let (x, r, th) = (s * 8.2f32, 2.6f32, 24.0f32);
        bx(b, o, [x, y + th * 0.5, 0.0], [r * 2.0, th, r * 2.0], &stone, true);
        for (cx, cz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
            bx(b, o, [x + cx * r, y + th * 0.5 - 1.0, cz * r], [0.9, th - 2.0, 0.9], &stone, false);
            b.piece(&spire_mesh(0.4, 2.6, 1.0), Transform::from_translation(o.at(x + cx * (r - 0.2), y + th, cz * (r - 0.2))).with_rotation(o.rot), stone.0.clone(), true);
        }
        for h in [7.0f32, 13.0, th] {
            bx(b, o, [x, y + h, 0.0], [r * 2.0 + 0.9, 0.3, r * 2.0 + 0.9], &stone, false);
        }
        for i in 0..4 {
            // Louvres by the bells, a slit lower down.
            let q = Quat::from_rotation_y(i as f32 * PI * 0.5);
            let face = o.yaw + i as f32 * PI * 0.5;
            let at = |u: f32, up: f32, out: f32| Vec3::new(x, y + up, 0.0) + q * Vec3::new(u, 0.0, -r - out);
            for u in [-0.85f32, 0.85] {
                let c = at(u, 18.0, 0.0);
                b.slab(o.at(c.x, c.y, c.z), Vec3::new(1.0, 6.2, 0.12), face, dark.0.clone(), 1.0, false);
                for j in 0..if b.shell { 0 } else { 9 } {
                    tilted(b, o, at(u, 15.4 + j as f32 * 0.64, 0.05).to_array(), q * Quat::from_rotation_x(-0.5), [1.0, 0.05, 0.26], &(k.boards.clone(), 2.0));
                }
            }
            let c = at(0.0, 9.8, 0.0);
            b.slab(o.at(c.x, c.y, c.z), Vec3::new(0.7, 3.2, 0.12), face, dark.0.clone(), 1.0, false);
        }
        b.piece(&spire_mesh(r - 0.2, 13.0, slate.1), Transform::from_translation(o.at(x, y + th + 0.1, 0.0)).with_rotation(o.rot), slate.0.clone(), true);
        bx(b, o, [x, y + th + 13.9, 0.0], [0.12, 2.0, 0.12], &iron, false);
        bx(b, o, [x, y + th + 14.3, 0.0], [0.9, 0.12, 0.12], &iron, false);
    }
    if b.shell {
        bx(b, o, [0.0, y + high * 0.5, z1 * 0.5], [nave * 2.0 - 1.0, high - 0.4, z1 - 2.0], &dark, false);
        bx(b, o, [0.0, y + low * 0.5, z1 * 0.5], [hw * 2.0 - 2.0, low - 0.4, z1 - 2.0], &dark, false);
        return;
    }
    b.inside = true;
    b.room(Transform::from_translation(o.at(0.0, y + 9.0, z1 * 0.5)).with_rotation(o.rot).with_scale(Vec3::new(nave * 2.0 + 1.0, 19.0, z1)));
    for s in [-1.0f32, 1.0] {
        b.room(Transform::from_translation(o.at(s * (hw + nave) * 0.5, y + 3.6, z1 * 0.5)).with_rotation(o.rot).with_scale(Vec3::new(hw - nave, 7.4, z1)));
    }
    bx(b, o, [0.0, y + 0.006, z1 * 0.5], [hw * 2.0 - t * 2.0, 0.012, z1 - t], &k.floors[4].clone(), false);
    // The arcades: columns, and arches from each to the next.
    let spring = high - 6.4 - 2.6;
    let at = |i: usize| (i as f32 * bay).clamp(1.0, z1 - 1.2);
    for s in [-1.0f32, 1.0] {
        for i in 0..=n {
            turned(b, o, [s * nave, y, at(i)], &[(0.8, 0.0), (0.8, 0.25), (0.62, 0.4), (0.55, 0.6), (0.52, spring - 0.4), (0.62, spring - 0.25), (0.8, spring - 0.1), (0.8, spring)], 14, &stone, Some((0.6, spring)));
            // A shaft from there up to the roof.
            turned(b, o, [s * (nave - 0.36), y + spring, at(i)], &[(0.16, 0.0), (0.13, 0.2), (0.13, high - spring), (0.2, high - spring + 0.1)], 8, &stone, None);
            if i < n {
                arch(b, o, [s * nave, y + spring, (i as f32 + 0.5) * bay], bay - 1.1, 2.6, 0.55, true, &stone);
            }
        }
    }
    // Ribs across the roof.
    for i in 0..=n {
        arch(b, o, [0.0, y + high - 2.0, at(i)], nave * 2.0 - 0.6, rise * 0.55 + 2.0, 0.3, false, &stone);
    }
    for r in 0..11 {
        for s in [-1.0f32, 1.0] {
            let (gone, turn, shove) = (rng.random_bool(0.16), if rng.random_bool(0.2) { rng.random_range(-0.4..0.4f32) } else { 0.0 }, rng.random_range(-0.1..0.1f32));
            if !gone {
                pew(b, o, [s * 2.75 + shove, y, 7.0 + r as f32 * 1.7], 3.6, turn);
            }
        }
    }
    // Up three steps to the altar.
    for i in 0..3 {
        let step = i as f32;
        bx(b, o, [0.0, y + 0.08 + 0.16 * step, z1 - 5.4 + step * 0.4], [nave * 2.0 - 1.6, 0.16, 8.8 - step * 0.8], &stone, true);
    }
    let up = y + 0.48;
    bx(b, o, [0.0, up + 0.5, z1 - 3.4], [3.0, 1.0, 1.1], &stone, true);
    bx(b, o, [0.0, up + 1.03, z1 - 3.4], [3.3, 0.06, 1.3], &plain(&k.curtains[4]), false);
    for s in [-1.0f32, 1.0] {
        turned(b, o, [s * 2.4, up, z1 - 3.4], &[(0.24, 0.0), (0.24, 0.05), (0.05, 0.12), (0.05, 1.5), (0.16, 1.56), (0.03, 1.62), (0.03, 1.95), (0.0, 1.96)], 10, &plain(&k.frames[1 % k.frames.len()]), Some((0.2, 1.6)));
    }
    for x in [-0.95f32, 0.8] {
        b.loose(o.at(x, up + 1.06, z1 - 3.6), o.yaw + PI, LootTable::OnAltar);
    }
    let i = b.place("safe", o.at(-3.9, up, z1 - 2.0), o.yaw + PI * 0.5, Some(("Treasury safe", 4, 3, LootTable::Safe, 0.6)), loot);
    b.lock(i, Lock::Safe);
    b.place("sideboard", o.at(3.9, up, z1 - 3.2), o.yaw - PI * 0.5, Some(("Vestry sideboard", 5, 3, LootTable::Church, 1.3)), loot);
    b.place("stash", o.at(-8.4, y, z1 - 3.0), o.yaw + 0.4, Some(("Hidden stash", 5, 3, LootTable::Stash, 0.9)), loot);
    b.place("medbox", o.at(8.8, y, 24.0), o.yaw - PI * 0.5, Some(("First aid box", 3, 2, LootTable::Medical, 0.5)), loot);
    b.place("suitcase", o.at(8.6, y, 9.0), 1.2, Some(("Suitcase", 4, 3, LootTable::Suitcase, 0.55)), loot);
    b.place("suitcase", o.at(-8.6, y, 17.0), 0.3, Some(("Suitcase", 4, 3, LootTable::Suitcase, 0.55)), loot);
    // People have been sleeping in the aisles.
    for (x, z) in [(8.0f32, 13.0f32), (8.2, 16.5), (-8.2, 27.0), (-8.0, 30.5)] {
        bed(b, o, [x, y, z], x.signum(), true, rng);
    }
    b.inside = false;
}

fn pew(b: &mut Builder, o: &Spot, at: [f32; 3], w: f32, turn: f32) {
    let wood: Finish = (b.kit.boards.clone(), 2.0);
    let q = Quat::from_rotation_y(turn);
    let mut part = |c: Vec3, s: Vec3, solid: bool| {
        let c = Vec3::from(at) + q * c;
        b.slab(o.at(c.x, c.y, c.z), s, o.yaw + turn, wood.0.clone(), wood.1, solid);
    };
    part(Vec3::new(0.0, 0.44, 0.0), Vec3::new(w, 0.05, 0.42), true);
    part(Vec3::new(0.0, 0.7, -0.22), Vec3::new(w, 0.62, 0.05), true);
    for e in [-1.0f32, 1.0] {
        part(Vec3::new(e * w * 0.5, 0.48, -0.03), Vec3::new(0.07, 0.96, 0.5), false);
    }
}

/// A pointed arch of short straight stones: across x, or along z.
#[allow(clippy::too_many_arguments)]
fn arch(b: &mut Builder, o: &Spot, at: [f32; 3], span: f32, rise: f32, thick: f32, along_z: bool, mat: &Finish) {
    const N: usize = 7;
    let lean = PI * 0.5 * 0.82;
    let p = |s: f32, i: usize| {
        let a = i as f32 / N as f32;
        let (u, v) = (s * span * 0.5 * (1.0 - (1.0 - (a * lean).cos()) / (1.0 - lean.cos())), rise * (a * lean).sin() / lean.sin());
        Vec3::from(at) + if along_z { Vec3::new(0.0, v, u) } else { Vec3::new(u, v, 0.0) }
    };
    for s in [-1.0f32, 1.0] {
        for i in 0..N {
            let (a, c) = (p(s, i), p(s, i + 1));
            let d = (c - a) * 0.06;
            bar(b, o, a - d, c + d, thick, mat);
        }
    }
}

/// The two slanting corners that make a square hole's top a point.
fn pointed_head(b: &mut Builder, o: &Spot, at: [f32; 3], (w, top): (f32, f32), t: f32, mat: &Finish) {
    for s in [-1.0f32, 1.0] {
        tilted(b, o, [at[0] + s * w * 0.42, at[1] + top - w * 0.2, at[2]], Quat::from_rotation_z(-s * 0.98), [w * 0.95, w * 0.3, t], mat);
    }
}

/// A tall window in a wall along z: a pointed head, a mullion, and coloured glass.
#[allow(clippy::too_many_arguments)]
fn pointed(b: &mut Builder, o: &Spot, at: [f32; 3], (w, from, to): (f32, f32, f32), t: f32, mat: &Finish, nth: usize) {
    for s in [-1.0f32, 1.0] {
        tilted(b, o, [at[0], at[1] + to - w * 0.2, at[2] + s * w * 0.42], Quat::from_rotation_x(s * 0.98), [t - 0.04, w * 0.3, w * 0.95], mat);
    }
    if b.shell {
        return;
    }
    let y = at[1] + (from + to) * 0.5;
    bx(b, o, [at[0], y, at[2]], [0.14, to - from, 0.12], mat, false);
    leaded(b, o, [at[0], y, at[2]], (w, to - from), true, nth);
}

/// Coloured glass in lead, a panel at a time.
fn leaded(b: &mut Builder, o: &Spot, at: [f32; 3], (w, h): (f32, f32), along_z: bool, nth: usize) {
    let lead = plain(&b.kit.frame);
    let (nx, ny) = ((w / 0.45).round().max(2.0) as usize, (h / 0.55).round() as usize);
    let (pw, ph) = (w / nx as f32, h / ny as f32);
    let put = |u: f32, v: f32| if along_z { [at[0], at[1] + v, at[2] + u] } else { [at[0] + u, at[1] + v, at[2]] };
    let size = |u: f32, v: f32, t: f32| if along_z { [t, v, u] } else { [u, v, t] };
    for i in 0..nx {
        for j in 0..ny {
            let c = put((i as f32 + 0.5) * pw - w * 0.5, (j as f32 + 0.5) * ph - h * 0.5);
            let glass = &b.kit.stained[(i * 3 + j * 5 + nth * 2 + (i * j + nth) % 3) % b.kit.stained.len()];
            b.glass(o.at(c[0], c[1], c[2]), size(pw, ph, 0.02).into(), o.yaw, glass);
        }
    }
    b.solid(o.at(at[0], at[1], at[2]), Vec3::from(size(w, h, 0.05)) * 0.5, o.yaw);
    for i in 1..nx {
        bx(b, o, put(i as f32 * pw - w * 0.5, 0.0), size(0.025, h, 0.035), &lead, false);
    }
    for j in 1..ny {
        bx(b, o, put(0.0, j as f32 * ph - h * 0.5), size(w, 0.025, 0.035), &lead, false);
    }
}

/// A round window: spokes of stone, petals of glass.
fn rose(b: &mut Builder, o: &Spot, at: [f32; 3], r: f32) {
    let stone = b.kit.stone[1 % b.kit.stone.len()].clone();
    let dark = b.kit.dark_room.clone();
    let up = Transform::from_translation(o.at(at[0], at[1], at[2])).with_rotation(o.rot * Quat::from_rotation_x(-PI * 0.5));
    b.piece(&lathe(&[(r + 0.45, -0.1), (r + 0.4, 0.22), (r, 0.24), (r, 0.0)], 32, stone.1), up, stone.0.clone(), true);
    b.piece(&lathe(&[(r, 0.0), (0.0, 0.01)], 32, 1.0), up, dark, true);
    for i in 0..12 {
        let a = i as f32 / 12.0 * TAU;
        let (s, c) = a.sin_cos();
        tilted(b, o, [at[0] + s * r * 0.55, at[1] + c * r * 0.55, at[2] - 0.12], Quat::from_rotation_z(-a), [0.12, r * 0.95, 0.14], &stone);
        if !b.shell {
            let m = a + TAU / 24.0;
            let (s, c) = m.sin_cos();
            let glass = plain(&b.kit.stained[i % b.kit.stained.len()]);
            tilted(b, o, [at[0] + s * r * 0.62, at[1] + c * r * 0.62, at[2] - 0.06], Quat::from_rotation_z(-m), [r * 0.26, r * 0.62, 0.03], &glass);
        }
    }
    b.piece(&lathe(&[(0.42, 0.1), (0.4, 0.26), (0.0, 0.28)], 16, stone.1), up, stone.0, true);
}

/// For the kit: windows' coloured glass.
pub fn stained(mats: &mut Assets<StandardMaterial>) -> Vec<Handle<StandardMaterial>> {
    [[0.55, 0.05, 0.05], [0.05, 0.12, 0.55], [0.75, 0.48, 0.06], [0.06, 0.38, 0.14], [0.36, 0.08, 0.42], [0.65, 0.72, 0.75]]
        .into_iter()
        .map(|c| mats.add(StandardMaterial { base_color: Color::srgba(c[0], c[1], c[2], 0.62), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.15, reflectance: 0.6, double_sided: true, cull_mode: None, ..default() }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_shape_faces_outwards() {
        let m = lathe(&[(1.0, 0.0), (0.8, 2.0)], 12, 1.0);
        let read = |a| m.attribute(a).unwrap().as_float3().unwrap().iter().map(|p| Vec3::from(*p)).collect::<Vec<_>>();
        let (p, n) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_NORMAL));
        let i: Vec<usize> = m.indices().unwrap().iter().collect();
        for t in i.chunks(3) {
            let f = (p[t[1]] - p[t[0]]).cross(p[t[2]] - p[t[0]]);
            assert!(f.dot(n[t[0]]) > 0.0 && n[t[0]].dot(p[t[0]].with_y(0.0)) > 0.0);
        }
    }
}
