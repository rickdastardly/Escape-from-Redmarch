//! What's in people's homes and behind shop counters: kitchens, tables and chairs, beds, bookcases,
//! curtains, rugs, pictures. All of it is cut from one sheet (`tools/make_household.py`), so however
//! much there is in a house it's gathered into one mesh and drawn at once.

use crate::{computers::Rig, items::LootTable, mason::Builder};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// A part of the sheet: where it starts, how big it is (in pixels, of 2048), and how many metres
/// it is across at its natural size.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cut(pub f32, pub f32, pub f32, pub f32, pub f32);

/// How much room an office chair needs, from its middle.
pub const OFFICE_CHAIR: f32 = 0.36;

pub const WOOD: Cut = Cut(0.0, 0.0, 512.0, 512.0, 1.1);
pub const PINE: Cut = Cut(512.0, 0.0, 512.0, 512.0, 1.5);
pub const TILE: Cut = Cut(1024.0, 0.0, 512.0, 512.0, 0.6);
pub const PAINTS: [Cut; 3] = [Cut(1536.0, 0.0, 256.0, 512.0, 0.7), Cut(1792.0, 0.0, 256.0, 512.0, 0.7), Cut(1536.0, 512.0, 256.0, 512.0, 0.7)];
const ENAMEL: Cut = Cut(256.0, 1920.0, 128.0, 128.0, 1.2);
const STEEL: Cut = Cut(1792.0, 768.0, 256.0, 256.0, 0.8);
const RUGS: [Cut; 2] = [Cut(0.0, 512.0, 512.0, 768.0, 1.6), Cut(512.0, 512.0, 512.0, 768.0, 1.6)];
pub const QUILTS: [Cut; 2] = [Cut(1024.0, 512.0, 512.0, 512.0, 1.6), Cut(1024.0, 1024.0, 512.0, 256.0, 1.6)];
pub const LINEN: Cut = Cut(1536.0, 1024.0, 512.0, 256.0, 1.6);
pub const CURTAINS: [Cut; 2] = [Cut(0.0, 1280.0, 256.0, 512.0, 0.7), Cut(256.0, 1280.0, 256.0, 512.0, 0.7)];
const BOOKS: [Cut; 2] = [Cut(512.0, 1280.0, 512.0, 256.0, 0.8), Cut(512.0, 1536.0, 512.0, 256.0, 0.8)];
const COOKER: Cut = Cut(1024.0, 1536.0, 256.0, 256.0, 0.58);
const HOB: Cut = Cut(1280.0, 1536.0, 256.0, 256.0, 0.58);
const SCREEN: Cut = Cut(1536.0, 1536.0, 256.0, 256.0, 0.5);
const CLOCK: Cut = Cut(1792.0, 1536.0, 256.0, 256.0, 0.3);
const SOOT: Cut = Cut(0.0, 1792.0, 128.0, 128.0, 1.0);
/// What office chairs are covered in.
pub const CHARCOAL: Cut = Cut(130.0, 1794.0, 124.0, 124.0, 1.0);
const BLACK: Cut = Cut(128.0, 1792.0, 128.0, 128.0, 1.0);
const BRASS: Cut = Cut(0.0, 1920.0, 128.0, 128.0, 1.0);
const SHADE: Cut = Cut(128.0, 1920.0, 128.0, 128.0, 0.8);
const STONE: Cut = Cut(256.0, 1792.0, 128.0, 128.0, 1.0);
const PACKETS: Cut = Cut(1280.0, 1792.0, 256.0, 256.0, 0.5);
const CHINA: Cut = Cut(384.0, 1792.0, 128.0, 128.0, 1.0);
const BOARD: Cut = Cut(512.0, 1792.0, 512.0, 256.0, 2.4);
const EYES: Cut = Cut(1024.0, 1792.0, 128.0, 256.0, 0.5);
const BODY: Cut = Cut(1152.0, 1792.0, 128.0, 256.0, 0.5);
const MAP: Cut = Cut(1536.0, 1792.0, 256.0, 256.0, 1.2);
const CORK: Cut = Cut(1792.0, 512.0, 256.0, 256.0, 1.2);
const PAPER: Cut = Cut(1792.0, 1792.0, 256.0, 256.0, 0.4);

fn picture(n: usize) -> Cut {
    Cut(1024.0 + 256.0 * (n % 4) as f32, 1280.0, 256.0, 256.0, 0.5)
}

impl Cut {
    /// The whole of it, but for a sliver round the edge so that its neighbours don't bleed in.
    pub(crate) fn all(self) -> Rect {
        Rect::new(self.0 + 4.0, self.1 + 4.0, self.0 + self.2 - 4.0, self.1 + self.3 - 4.0)
    }

    /// One of `n` upright strips of it.
    fn strip(self, i: usize, n: usize) -> Rect {
        let r = self.all();
        let w = self.2 / n as f32;
        Rect::new(self.0 + w * i as f32 + 2.0, r.min.y, self.0 + w * (i + 1) as f32 - 2.0, r.max.y)
    }

    /// A piece `w` by `h` metres, from somewhere in it.
    fn piece(self, w: f32, h: f32, salt: u32) -> Rect {
        let r = self.all();
        let size = (Vec2::new(w, h) * self.2 / self.4).min(r.size());
        let slip = Vec2::new((salt as f32 * 0.618).fract(), (salt as f32 * 0.414).fract());
        let from = r.min + (r.size() - size) * slip;
        Rect::from_corners(from, from + size)
    }
}

/// Things being made, all into the one mesh. Each is made standing at the origin with its back to
/// a wall and its front towards +Z, wherever `frame` puts that.
#[derive(Default)]
pub struct Joiner {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    tan: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
    pub(crate) frame: Transform,
    cuts: u32,
    /// Clear places on it where something might have been left (`Builder::loose`).
    spots: Vec<(Transform, LootTable)>,
    /// The computers on it, which are made of something else.
    rigs: Vec<(Transform, Rig)>,
}

impl Joiner {
    pub fn put(&mut self, at: Vec3, yaw: f32) -> &mut Self {
        self.frame = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw));
        self
    }

    /// Somewhere clear to leave something.
    /// There's a computer here.
    pub fn rig(&mut self, at: Vec3, rig: Rig) {
        self.rigs.push((self.frame * Transform::from_translation(at), rig));
    }

    fn spot(&mut self, at: Vec3, of: LootTable) {
        self.spots.push((self.frame * Transform::from_translation(at), of));
    }

    pub fn tris(&self) -> usize {
        self.idx.len() / 3
    }

    fn corner(&mut self, p: Vec3, n: Vec3, t: Vec3, uv: Vec2) -> u32 {
        self.pos.push(self.frame.transform_point(p).to_array());
        self.nrm.push((self.frame.rotation * n).to_array());
        self.tan.push((self.frame.rotation * t).extend(1.0).to_array());
        self.uv.push((uv / 2048.0).to_array());
        self.pos.len() as u32 - 1
    }

    /// A flat face: its middle, half its width (to its right) and half its height (up).
    pub(crate) fn face(&mut self, c: Vec3, right: Vec3, up: Vec3, uv: Rect, turned: bool) {
        let n = right.cross(up).normalize_or(Vec3::Y);
        let t = right.normalize_or(Vec3::X);
        let mut k = [0; 4];
        for (i, (x, y)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)].into_iter().enumerate() {
            let (s, d) = (x * 0.5 + 0.5, 0.5 - y * 0.5);
            let (s, d) = if turned { (d, s) } else { (s, d) };
            k[i] = self.corner(c + right * x + up * y, n, t, uv.min + uv.size() * Vec2::new(s, d));
        }
        self.idx.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
    }

    /// A box, turned about its middle, its front cut from somewhere of its own if `front` says so.
    pub(crate) fn cut(&mut self, c: Vec3, size: Vec3, turn: Quat, of: Cut, front: Option<Rect>) {
        const SIDES: [(Vec3, Vec3, Vec3); 6] =
            [(Vec3::Z, Vec3::X, Vec3::Y), (Vec3::X, Vec3::NEG_Z, Vec3::Y), (Vec3::NEG_X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::X, Vec3::NEG_Z), (Vec3::NEG_Y, Vec3::X, Vec3::Z), (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y)];
        // The grain runs along a board, whichever way up it is.
        let grain = [WOOD, PINE].contains(&of);
        for (i, (n, u, v)) in SIDES.into_iter().enumerate() {
            let (w, h) = ((u * size).abs().max_element(), (v * size).abs().max_element());
            self.cuts += 1;
            let turned = grain && h > w;
            let uv = match front {
                Some(r) if i == 0 => r,
                _ if turned => of.piece(h, w, self.cuts),
                _ => of.piece(w, h, self.cuts),
            };
            self.face(c + turn * (n * size * 0.5), turn * u * w * 0.5, turn * v * h * 0.5, uv, turned && !(front.is_some() && i == 0));
        }
    }

    pub(crate) fn bx(&mut self, c: [f32; 3], size: [f32; 3], of: Cut) {
        self.cut(c.into(), size.into(), Quat::IDENTITY, of, None);
    }

    /// Turned on a lathe: how wide it is at each height, from the bottom, standing on `at`.
    pub(crate) fn round(&mut self, at: Vec3, shape: &[(f32, f32)], sides: usize, of: Cut) {
        let whole = of.all();
        for (k, s) in shape.windows(2).enumerate() {
            let ((r0, y0), (r1, y1)) = (s[0], s[1]);
            let slope = Vec2::new(y1 - y0, r0 - r1).normalize_or(Vec2::X);
            let first = self.pos.len() as u32;
            for i in 0..=sides {
                let a = i as f32 / sides as f32;
                let (sn, cs) = (a * TAU).sin_cos();
                let out = Vec3::new(sn, 0.0, cs);
                let n = out * slope.x + Vec3::Y * slope.y;
                for (r, y, v) in [(r0, y0, k), (r1, y1, k + 1)] {
                    let uv = whole.min + whole.size() * Vec2::new(a, 1.0 - v as f32 / (shape.len() - 1) as f32);
                    self.corner(at + out * r + Vec3::Y * y, n, Vec3::new(cs, 0.0, -sn), uv);
                }
            }
            for i in 0..sides as u32 {
                let q = first + i * 2;
                self.idx.extend([q, q + 2, q + 1, q + 1, q + 2, q + 3]);
            }
        }
    }

    pub(crate) fn rod(&mut self, a: Vec3, b: Vec3, r: f32, of: Cut) {
        let was = self.frame;
        self.frame = was * Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y)));
        self.round(Vec3::ZERO, &[(0.0, 0.0), (r, 0.0), (r, a.distance(b)), (0.0, a.distance(b))], 7, of);
        self.frame = was;
    }

    /// Cloth: where each point of it lies, from nought to one across and down. `both`: seen from
    /// behind as well.
    pub(crate) fn drape(&mut self, across: usize, down: usize, uv: Rect, both: bool, at: impl Fn(f32, f32) -> Vec3) {
        const E: f32 = 0.01;
        for side in if both { &[1.0f32, -1.0][..] } else { &[1.0f32][..] } {
            let first = self.pos.len() as u32;
            for j in 0..=down {
                for i in 0..=across {
                    let (u, v) = (i as f32 / across as f32, j as f32 / down as f32);
                    let du = at((u + E).min(1.0), v) - at((u - E).max(0.0), v);
                    let dv = at(u, (v + E).min(1.0)) - at(u, (v - E).max(0.0));
                    let n = dv.cross(du).normalize_or(Vec3::Y) * *side;
                    self.corner(at(u, v) + n * 0.001, n, du.normalize_or(Vec3::X), uv.min + uv.size() * Vec2::new(u, v));
                }
            }
            let row = across as u32 + 1;
            for j in 0..down as u32 {
                for i in 0..across as u32 {
                    let q = first + j * row + i;
                    let (a, b) = if *side > 0.0 { (q + row, q + 1) } else { (q + 1, q + row) };
                    self.idx.extend([q, a, b, b, a, q + row + 1]);
                }
            }
        }
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tan)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.idx))
    }

    // --- the kitchen --------------------------------------------------------------------------------

    /// A panelled door or drawer front, hung on its left edge at `x` and standing `open` radians.
    fn panel(&mut self, x: f32, y: f32, z: f32, (w, h): (f32, f32), open: f32, of: Cut) {
        let was = self.frame;
        self.frame = was * Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(-open));
        let (w, h) = (w - 0.006, h - 0.006);
        let rail = 0.055f32.min(h * 0.28);
        self.bx([w * 0.5 + 0.003, h * 0.5, 0.008], [w, h, 0.012], of);
        for (cx, cy, sx, sy) in [(rail * 0.5, h * 0.5, rail, h), (w - rail * 0.5, h * 0.5, rail, h), (w * 0.5, rail * 0.5, w - rail * 2.0, rail), (w * 0.5, h - rail * 0.5, w - rail * 2.0, rail)] {
            self.bx([cx + 0.003, cy, 0.018], [sx, sy, 0.012], of);
        }
        // A knob on a door, a bar across a drawer.
        if h > w {
            let ky = if y > 1.2 { 0.09 } else { h - 0.1 };
            self.rod(Vec3::new(w - rail * 0.5, ky, 0.02), Vec3::new(w - rail * 0.5, ky, 0.05), 0.013, BRASS);
        } else {
            for s in [-1.0, 1.0] {
                self.rod(Vec3::new(w * 0.5 + s * 0.05, h * 0.5, 0.02), Vec3::new(w * 0.5 + s * 0.05, h * 0.5, 0.045), 0.005, BRASS);
            }
            self.rod(Vec3::new(w * 0.5 - 0.065, h * 0.5, 0.047), Vec3::new(w * 0.5 + 0.065, h * 0.5, 0.047), 0.006, BRASS);
        }
        self.frame = was;
    }

    /// A cupboard with a door on it, or left open with what's in it gone.
    fn cupboard(&mut self, x: f32, y: f32, (h, deep): (f32, f32), of: Cut, dice: &mut StdRng) {
        const W: f32 = 0.6;
        let open = dice.random_bool(0.2);
        if !open {
            self.bx([x, y + h * 0.5, deep * 0.5], [W, h, deep], of);
        }
        if open {
            for s in [-1.0f32, 1.0] {
                self.bx([x + s * (W * 0.5 - 0.009), y + h * 0.5, deep * 0.5], [0.018, h, deep], of);
            }
            for v in [0.009, h * 0.5, h - 0.009] {
                self.bx([x, y + v, deep * 0.5], [W - 0.036, 0.018, deep - 0.01], of);
            }
            self.bx([x, y + h * 0.5, 0.01], [W, h, 0.012], WOOD);
            for v in [0.018, h * 0.5 + 0.009] {
                match dice.random_range(0..4) {
                    0 => self.packet(Vec3::new(x - 0.12, y + v, deep * 0.4), dice.random_range(-0.5..0.5), dice.random_range(0..4)),
                    1 => self.plates(Vec3::new(x + 0.08, y + v, deep * 0.5), dice.random_range(2..7)),
                    2 => self.mug(Vec3::new(x + 0.15, y + v, deep * 0.6), CHINA),
                    _ => {}
                }
            }
            let open = dice.random_range(1.2..2.3);
            self.panel(x - W * 0.5, y, deep, (W, h), open, of);
        } else if y < 0.5 && dice.random_bool(0.35) {
            let each = h / 3.0;
            for i in 0..3 {
                self.panel(x - W * 0.5, y + each * i as f32, deep + if dice.random_bool(0.2) { 0.09 } else { 0.0 }, (W, each), 0.0, of);
            }
        } else {
            self.panel(x - W * 0.5, y, deep, (W, h), 0.0, of);
        }
    }

    fn mug(&mut self, at: Vec3, of: Cut) {
        self.round(at, &[(0.0, 0.0), (0.036, 0.0), (0.04, 0.09), (0.035, 0.09), (0.03, 0.015), (0.0, 0.012)], 10, of);
        self.rod(at + Vec3::new(0.038, 0.022, 0.0), at + Vec3::new(0.062, 0.045, 0.0), 0.005, of);
        self.rod(at + Vec3::new(0.062, 0.045, 0.0), at + Vec3::new(0.038, 0.072, 0.0), 0.005, of);
    }

    /// Whatever somebody had in their hand.
    pub fn left_behind(&mut self, dice: &mut StdRng) {
        match dice.random_range(0..3) {
            0 => self.plates(Vec3::ZERO, 1),
            1 => self.mug(Vec3::ZERO, PAINTS[2]),
            _ => self.mug(Vec3::ZERO, STEEL),
        }
    }

    pub fn plates(&mut self, at: Vec3, n: usize) {
        for i in 0..n {
            self.round(at + Vec3::Y * 0.011 * i as f32, &[(0.0, 0.0), (0.06, 0.0), (0.12, 0.016), (0.12, 0.02), (0.065, 0.007), (0.0, 0.006)], 14, CHINA);
        }
    }

    fn packet(&mut self, at: Vec3, turn: f32, nth: usize) {
        let size = [Vec3::new(0.11, 0.15, 0.07), Vec3::new(0.15, 0.22, 0.06), Vec3::new(0.16, 0.23, 0.07), Vec3::new(0.09, 0.19, 0.06)][nth % 4];
        let was = self.frame;
        self.frame = was * Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn));
        let r = PACKETS.strip(nth % 4, 4);
        for (n, u) in [(Vec3::Z, Vec3::X), (Vec3::X, Vec3::NEG_Z), (Vec3::NEG_X, Vec3::Z), (Vec3::NEG_Z, Vec3::NEG_X)] {
            self.face(Vec3::Y * size.y * 0.5 + n * size * 0.5, u * (u.abs() * size).element_sum() * 0.5, Vec3::Y * size.y * 0.5, r, false);
        }
        let lid = Rect::new(r.min.x, r.min.y, r.max.x, r.min.y + 14.0);
        self.face(Vec3::Y * size.y, Vec3::X * size.x * 0.5, Vec3::NEG_Z * size.z * 0.5, lid, false);
        self.frame = was;
    }

    fn kettle(&mut self, at: Vec3, turn: f32) {
        let was = self.frame;
        self.frame = was * Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn));
        self.round(Vec3::ZERO, &[(0.0, 0.0), (0.098, 0.0), (0.106, 0.03), (0.09, 0.1), (0.05, 0.145), (0.016, 0.155), (0.014, 0.17), (0.0, 0.175)], 16, STEEL);
        self.rod(Vec3::new(0.085, 0.07, 0.0), Vec3::new(0.155, 0.14, 0.0), 0.014, STEEL);
        for (a, b) in [((-0.06, 0.135), (-0.055, 0.215)), ((-0.055, 0.215), (0.055, 0.215)), ((0.055, 0.215), (0.06, 0.135))] {
            self.rod(Vec3::new(a.0, a.1, 0.0), Vec3::new(b.0, b.1, 0.0), 0.008, BLACK);
        }
        self.frame = was;
    }

    fn pan(&mut self, at: Vec3, turn: f32, r: f32) {
        self.round(at, &[(0.0, 0.0), (r, 0.0), (r * 1.04, r * 0.75), (r * 0.98, r * 0.75), (r * 0.94, 0.008), (0.0, 0.008)], 16, STEEL);
        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
        self.rod(at + out * r + Vec3::Y * r * 0.62, at + out * (r + 0.17) + Vec3::Y * r * 0.72, 0.01, BLACK);
    }

    /// Kitchen units along a wall, `n` of them at 60 cm each: a sink, a cooker, cupboards over and
    /// under, tiles between, and whatever got left out.
    pub fn kitchen(&mut self, n: usize, of: Cut, dice: &mut StdRng) {
        const W: f32 = 0.6;
        const TOP: f32 = 0.9;
        let x = |i: usize| (i as f32 - n as f32 * 0.5 + 0.5) * W;
        let sink = if n > 3 { 1 } else { 0 };
        let cooker = if n > 4 { n - 2 } else { n - 1 };
        let top = if of == PAINTS[0] { WOOD } else { PINE };
        for i in 0..n {
            let x = x(i);
            // The tiles behind.
            self.face(Vec3::new(x, TOP + 0.3, 0.006), Vec3::X * W * 0.5, Vec3::Y * 0.3, TILE.all(), false);
            if i == cooker {
                self.bx([x, 0.45, 0.3], [0.58, 0.9, 0.56], ENAMEL);
                self.face(Vec3::new(x, 0.47, 0.582), Vec3::X * 0.285, Vec3::Y * 0.42, COOKER.all(), false);
                self.face(Vec3::new(x, 0.902, 0.31), Vec3::X * 0.285, Vec3::NEG_Z * 0.265, HOB.all(), false);
                self.bx([x, 0.99, 0.025], [0.58, 0.18, 0.02], ENAMEL);
                self.rod(Vec3::new(x - 0.2, 0.715, 0.61), Vec3::new(x + 0.2, 0.715, 0.61), 0.009, STEEL);
                if dice.random_bool(0.6) {
                    self.kettle(Vec3::new(x + 0.12, 0.905, 0.2), dice.random_range(-0.6..0.9));
                }
                if dice.random_bool(0.6) {
                    self.pan(Vec3::new(x - 0.12, 0.905, 0.43), dice.random_range(0.4..2.4), 0.1);
                }
                // A shelf over it, with what's left of the shopping.
                self.bx([x, 1.62, 0.12], [W, 0.025, 0.24], top);
                for s in [-1.0f32, 1.0] {
                    self.bx([x + s * 0.2, 1.57, 0.1], [0.02, 0.08, 0.18], top);
                }
                for k in 0..3 {
                    if dice.random_bool(0.7) {
                        let (turn, kind) = (dice.random_range(-0.4..0.4), dice.random_range(0..4));
                        self.packet(Vec3::new(x - 0.19 + k as f32 * 0.19, 1.633, 0.12), turn, kind);
                    }
                }
                continue;
            }
            self.bx([x, 0.05, 0.25], [W, 0.1, 0.46], BLACK);
            self.cupboard(x, 0.1, (TOP - 0.14, 0.53), of, dice);
            if i == sink {
                // A steel sink let into its own top.
                let (y, z) = (TOP - 0.02, 0.3);
                let (hw, hd) = (0.2, 0.17);
                self.bx([x, y, 0.065], [W, 0.04, 0.13], STEEL);
                self.bx([x, y, 0.545], [W, 0.04, 0.15], STEEL);
                for s in [-1.0f32, 1.0] {
                    self.bx([x + s * 0.25, y, z], [0.1, 0.04, hd * 2.0], STEEL);
                    self.face(Vec3::new(x + s * hw, y - 0.07, z), Vec3::Z * s * hd, Vec3::Y * 0.09, STEEL.all(), false);
                    self.face(Vec3::new(x, y - 0.07, z + s * hd), Vec3::NEG_X * s * hw, Vec3::Y * 0.09, STEEL.all(), false);
                }
                self.face(Vec3::new(x, y - 0.03, z), Vec3::X * hw, Vec3::NEG_Z * hd, ENAMEL.piece(0.3, 0.3, 5), false);
                self.round(Vec3::new(x, TOP, 0.07), &[(0.024, 0.0), (0.02, 0.03), (0.011, 0.04), (0.011, 0.2)], 9, STEEL);
                self.rod(Vec3::new(x, TOP + 0.195, 0.065), Vec3::new(x, TOP + 0.215, 0.16), 0.011, STEEL);
                self.rod(Vec3::new(x, TOP + 0.215, 0.16), Vec3::new(x, TOP + 0.17, 0.2), 0.011, STEEL);
                for s in [-1.0f32, 1.0] {
                    self.rod(Vec3::new(x + s * 0.06, TOP, 0.07), Vec3::new(x + s * 0.06, TOP + 0.045, 0.07), 0.013, STEEL);
                    self.rod(Vec3::new(x + s * 0.06 - 0.022, TOP + 0.05, 0.07), Vec3::new(x + s * 0.06 + 0.022, TOP + 0.05, 0.07), 0.007, STEEL);
                }
            } else {
                self.bx([x, TOP - 0.02, 0.31], [W, 0.04, 0.62], top);
                for _ in 0..dice.random_range(0..3) {
                    let at = Vec3::new(x + dice.random_range(-0.2..0.2), TOP, dice.random_range(0.14..0.42));
                    match dice.random_range(0..5) {
                        0 => self.mug(at, CHINA),
                        1 => self.mug(at, PAINTS[2]),
                        2 => self.plates(at, dice.random_range(1..6)),
                        k => self.packet(at.with_z(0.12), dice.random_range(-0.5..0.5), k + dice.random_range(0..4)),
                    }
                }
            }
            if i != sink {
                self.cupboard(x, 1.5, (0.66, 0.31), of, dice);
            }
        }
    }

    /// A dresser: cupboards below, and the good plates stood up along the shelves over them.
    pub fn dresser(&mut self, of: Cut, dice: &mut StdRng) {
        const W: f32 = 1.2;
        self.bx([0.0, 0.05, 0.2], [W - 0.06, 0.1, 0.36], BLACK);
        for s in [-1.0f32, 1.0] {
            self.cupboard(s * 0.3, 0.1, (0.72, 0.42), of, dice);
            self.bx([s * (W * 0.5 - 0.0125), 1.44, 0.12], [0.025, 1.16, 0.22], of);
        }
        self.bx([0.0, 0.84, 0.225], [W + 0.04, 0.035, 0.47], PINE);
        self.bx([0.0, 1.44, 0.01], [W, 1.16, 0.014], of);
        self.bx([0.0, 2.04, 0.13], [W + 0.08, 0.05, 0.28], of);
        for (i, y) in [1.2, 1.56].into_iter().enumerate() {
            self.bx([0.0, y, 0.115], [W - 0.05, 0.022, 0.2], of);
            for k in 0..4 {
                let x = -0.42 + 0.28 * k as f32;
                if dice.random_bool(0.72) {
                    // Leaning back on the boards behind.
                    let was = self.frame;
                    self.frame = was * Transform::from_xyz(x, y + 0.135, 0.075).with_rotation(Quat::from_rotation_x(FRAC_PI_2 - 0.22));
                    self.round(Vec3::ZERO, &[(0.0, 0.004), (0.07, 0.004), (0.122, 0.02), (0.122, 0.024), (0.07, 0.01), (0.0, 0.009)], 16, if (k + i) % 3 == 0 { PAINTS[2] } else { CHINA });
                    self.frame = was;
                }
            }
        }
        for k in 0..4 {
            let at = Vec3::new(-0.42 + 0.27 * k as f32, 0.858, dice.random_range(0.12..0.3));
            match dice.random_range(0..6) {
                0 => self.mug(at, CHINA),
                1 => self.plates(at, dice.random_range(2..5)),
                2 => self.packet(at, dice.random_range(-0.5..0.5), dice.random_range(0..4)),
                3 => self.round(at, &[(0.0, 0.0), (0.05, 0.0), (0.09, 0.08), (0.07, 0.16), (0.045, 0.19), (0.055, 0.22)], 14, PAINTS[2]),
                _ => {}
            }
        }
    }

    /// An armchair, somebody's blanket over it.
    pub fn armchair(&mut self, dice: &mut StdRng) {
        let of = CURTAINS[1];
        self.bx([0.0, 0.25, -0.02], [0.62, 0.26, 0.66], of);
        for s in [-1.0f32, 1.0] {
            self.bx([s * 0.37, 0.33, 0.0], [0.13, 0.42, 0.7], of);
            self.rod(Vec3::new(s * 0.375, 0.55, -0.33), Vec3::new(s * 0.375, 0.55, 0.36), 0.082, of);
            for e in [-1.0f32, 1.0] {
                self.round(Vec3::new(s * 0.36, 0.0, e * 0.3), &[(0.016, 0.0), (0.028, 0.12)], 8, WOOD);
            }
        }
        let was = self.frame;
        self.frame = was * Transform::from_xyz(0.0, 0.36, -0.31).with_rotation(Quat::from_rotation_x(-0.2));
        self.bx([0.0, 0.26, -0.04], [0.74, 0.56, 0.13], of);
        self.rod(Vec3::new(-0.37, 0.53, -0.04), Vec3::new(0.37, 0.53, -0.04), 0.075, of);
        self.frame = was;
        // The seat cushion, sat in.
        self.drape(10, 10, CURTAINS[1].all(), false, |u, v| {
            let (p, q) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
            let full = ((1.0 - p.powi(6)) * (1.0 - q.powi(6))).max(0.0).powf(0.5);
            Vec3::new(p * 0.305, 0.36 + 0.13 * full - 0.035 * (1.0 - p * p) * (1.0 - q * q), 0.02 + q * 0.35)
        });
        // A blanket down one side of the back and over the seat.
        let (x, a) = (dice.random_range(-0.12..0.12), dice.random_range(0.0..TAU));
        let down = [Vec2::new(-0.56, 0.62), Vec2::new(-0.52, 0.9), Vec2::new(-0.42, 1.0), Vec2::new(-0.33, 0.92), Vec2::new(-0.22, 0.55), Vec2::new(0.0, 0.5), Vec2::new(0.3, 0.5), Vec2::new(0.42, 0.3)];
        self.drape(8, 21, QUILTS[1].all(), true, |u, v| {
            let t = v.min(0.9999) * 7.0;
            let p = down[t as usize].lerp(down[t as usize + 1], t.fract());
            Vec3::new(x + (u - 0.5) * 0.44 + 0.015 * (v * 9.0 + a).sin(), p.y + 0.008 * (u * 11.0 + v * 7.0 + a).sin(), p.x + 0.006 * (u * 9.0 + a).cos())
        });
    }

    pub fn fridge(&mut self, dice: &mut StdRng) {
        self.bx([0.0, 0.77, 0.29], [0.6, 1.48, 0.56], ENAMEL);
        self.bx([0.0, 0.02, 0.29], [0.54, 0.05, 0.5], BLACK);
        self.bx([0.0, 0.9, 0.575], [0.585, 1.19, 0.012], BLACK);
        self.bx([0.0, 0.9, 0.603], [0.6, 1.2, 0.045], ENAMEL);
        self.bx([0.0, 0.17, 0.603], [0.6, 0.24, 0.045], ENAMEL);
        self.rod(Vec3::new(0.24, 0.84, 0.65), Vec3::new(0.24, 1.1, 0.65), 0.012, STEEL);
        for y in [0.85, 1.09] {
            self.rod(Vec3::new(0.24, y, 0.62), Vec3::new(0.24, y, 0.65), 0.009, STEEL);
        }
        if dice.random_bool(0.5) {
            self.face(Vec3::new(-0.08, 1.26, 0.627), Vec3::X * 0.075, Vec3::Y * 0.1, PAPER.all(), false);
        }
        if dice.random_bool(0.6) {
            self.packet(Vec3::new(-0.12, 1.51, 0.25), dice.random_range(-0.5..0.5), dice.random_range(0..4));
        }
    }

    // --- everything else ------------------------------------------------------------------------------

    pub fn chair(&mut self, of: Cut) {
        self.bx([0.0, 0.45, 0.0], [0.42, 0.035, 0.41], of);
        for s in [-1.0f32, 1.0] {
            self.bx([s * 0.18, 0.22, 0.17], [0.036, 0.44, 0.036], of);
            self.cut(Vec3::new(s * 0.18, 0.47, -0.2), Vec3::new(0.036, 0.96, 0.036), Quat::from_rotation_x(-0.07), of, None);
            self.bx([s * 0.18, 0.2, -0.01], [0.022, 0.03, 0.34], of);
        }
        for (y, h) in [(0.62, 0.05), (0.75, 0.05), (0.89, 0.08)] {
            self.bx([0.0, y, -0.2 - (y - 0.47) * 0.07], [0.34, h, 0.018], of);
        }
    }

    /// One that turns, on five wheels, for a desk. All of it's within `OFFICE_CHAIR` of the middle,
    /// whichever way it's facing.
    pub fn office_chair(&mut self, of: Cut) {
        for i in 0..5 {
            let (s, c) = (i as f32 / 5.0 * TAU).sin_cos();
            let end = Vec3::new(s * 0.29, 0.062, c * 0.29);
            self.rod(Vec3::new(0.0, 0.095, 0.0), end, 0.016, BLACK);
            self.rod(end + Vec3::new(c * 0.02, -0.034, -s * 0.02), end + Vec3::new(-c * 0.02, -0.034, s * 0.02), 0.027, BLACK);
        }
        self.round(Vec3::Y * 0.07, &[(0.045, 0.0), (0.045, 0.05), (0.026, 0.06), (0.026, 0.2), (0.016, 0.2), (0.016, 0.34)], 12, STEEL);
        self.bx([0.0, 0.415, -0.02], [0.16, 0.035, 0.24], BLACK);
        // The seat: thickest in the middle, and rounded off at the front.
        self.bx([0.0, 0.44, 0.0], [0.36, 0.024, 0.34], BLACK);
        let seat = |u: f32, v: f32| {
            let (p, q) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
            let (x, z) = (p * (1.0 - q.powi(4) * 0.14), q * (1.0 - p.powi(4) * 0.14));
            Vec3::new(x * 0.245, 0.435 + 0.082 * (1.0 - p.powi(6)).max(0.0).sqrt() * (1.0 - q.powi(6)).max(0.0).sqrt(), z * 0.235)
        };
        self.drape(8, 8, of.piece(0.5, 0.5, 1), false, seat);
        // Its back, bent to fit one, and what holds that up.
        let back = |side: f32| move |u: f32, v: f32| {
            let (p, q) = ((u * 2.0 - 1.0) * side, 1.0 - v);
            let wide = 0.215 - 0.05 * (q * 2.0 - 1.0).powi(4);
            let thick = 0.018 * (1.0 - p.powi(6)).max(0.0).sqrt() * (1.0 - (q * 2.0 - 1.0).powi(8)).max(0.0).sqrt();
            Vec3::new(p * wide, 0.56 + q * 0.5, -0.255 - q * 0.03 + 0.03 * (q * PI).sin() + p * p * 0.05 + side * thick)
        };
        for side in [1.0f32, -1.0] {
            self.drape(6, 8, of.piece(0.4, 0.5, 2), false, back(side));
        }
        self.rod(Vec3::new(0.0, 0.42, -0.12), Vec3::new(0.0, 0.47, -0.27), 0.017, BLACK);
        self.rod(Vec3::new(0.0, 0.47, -0.27), Vec3::new(0.0, 0.82, -0.262), 0.017, BLACK);
        for s in [-1.0f32, 1.0] {
            self.rod(Vec3::new(s * 0.18, 0.43, -0.03), Vec3::new(s * 0.27, 0.46, -0.03), 0.012, BLACK);
            self.rod(Vec3::new(s * 0.27, 0.46, -0.03), Vec3::new(s * 0.27, 0.65, -0.03), 0.012, BLACK);
            self.bx([s * 0.27, 0.66, -0.01], [0.06, 0.024, 0.23], BLACK);
        }
    }

    /// A table, laid and left. `long` metres of it along x.
    pub fn table(&mut self, long: f32, of: Cut, dice: &mut StdRng) {
        const Y: f32 = 0.75;
        self.bx([0.0, Y - 0.018, 0.0], [long, 0.036, 0.78], of);
        for s in [-1.0f32, 1.0] {
            self.bx([0.0, Y - 0.08, s * 0.32], [long - 0.16, 0.09, 0.022], of);
            self.bx([s * (long * 0.5 - 0.09), Y - 0.08, 0.0], [0.022, 0.09, 0.62], of);
            for e in [-1.0f32, 1.0] {
                self.round(Vec3::new(s * (long * 0.5 - 0.1), 0.0, e * 0.31), &[(0.02, 0.0), (0.03, 0.1), (0.022, 0.2), (0.036, 0.5), (0.028, 0.56), (0.036, 0.58), (0.036, Y - 0.036)], 9, of);
            }
        }
        self.spot(Vec3::new(0.05, Y, -0.24), LootTable::OnTable);
        let was = self.frame;
        self.frame = was * Transform::from_xyz(dice.random_range(-0.2..0.2), Y + 0.002, 0.05).with_rotation(Quat::from_rotation_y(dice.random_range(-0.7..0.7)));
        self.face(Vec3::ZERO, Vec3::X * 0.15, Vec3::NEG_Z * 0.2, PAPER.all(), false);
        self.frame = was;
        for s in [-1.0f32, 1.0] {
            let at = Vec3::new(s * (long * 0.5 - 0.22), Y, dice.random_range(-0.12..0.12));
            if dice.random_bool(0.7) {
                self.plates(at, 1);
            }
            if dice.random_bool(0.6) {
                self.mug(at + Vec3::new(-s * 0.08, 0.0, 0.2), if dice.random_bool(0.5) { CHINA } else { PAINTS[1] });
            }
        }
    }

    /// A double bed, its head against the wall.
    pub fn bed(&mut self, quilt: Cut, dice: &mut StdRng) {
        const W: f32 = 1.36;
        const L: f32 = 2.0;
        self.bx([0.0, 0.52, 0.03], [W + 0.08, 1.04, 0.045], WOOD);
        self.bx([0.0, 1.06, 0.035], [W + 0.14, 0.05, 0.075], WOOD);
        self.bx([0.0, 0.32, L + 0.05], [W + 0.08, 0.64, 0.04], WOOD);
        for s in [-1.0f32, 1.0] {
            self.bx([s * (W * 0.5 + 0.01), 0.28, L * 0.5 + 0.04], [0.035, 0.16, L], WOOD);
            self.bx([s * (W * 0.5 + 0.02), 0.34, L + 0.05], [0.07, 0.68, 0.07], WOOD);
        }
        self.bx([0.0, 0.4, L * 0.5 + 0.04], [W - 0.04, 0.22, L - 0.04], LINEN);
        self.bedding(W, L, 0.51, 2, quilt, dice);
    }

    /// A quilt and pillows on a mattress `wide` by `long` whose top is at `top`, the head at the
    /// origin and the foot out along +Z.
    #[allow(non_snake_case)]
    pub fn bedding(&mut self, W: f32, L: f32, top: f32, pillows: usize, quilt: Cut, dice: &mut StdRng) {
        // Thrown back on one side, by somebody who left in a hurry.
        let (a, b) = (dice.random_range(0.0..TAU), dice.random_range(0.0..TAU));
        let hurry = dice.random_range(0.1..0.55f32);
        let side = if dice.random_bool(0.5) { 1.0 } else { -1.0 };
        // Threads run right along the mattress's edges, or it would come through between them.
        let (half, hem) = ((W * 8.0) as usize, W * 0.5 + 0.035);
        let edge = (half - 2) as f32 / half as f32;
        self.drape(half * 2, 15, quilt.all(), false, |u, v| {
            let q = u * 2.0 - 1.0;
            let over = (q.abs() - edge).max(0.0) / (1.0 - edge) * 0.2;
            let x = q / edge * hem;
            let back = 0.62 + hurry * ((x * side / W + 0.5).clamp(0.0, 1.0)).powi(2);
            let z = back + v * (L - 0.02 - back);
            let puff = 0.045 * (1.0 - (x / (W * 0.5)).abs().min(1.0).powi(4)) * (v * 14.0).min(1.0).sqrt();
            let folds = 0.016 * (x * 9.0 + z * 4.0 + a).sin() + 0.012 * (z * 11.0 - x * 5.0 + b).sin();
            Vec3::new(x.clamp(-hem, hem) + x.signum() * 0.02 * (z * 13.0 + a).sin() * (over * 6.0).min(1.0), top + 0.015 + (puff + folds).max(0.004) - over * 0.9, z)
        });
        for i in 0..pillows {
            let s = (i as f32 * 2.0 + 1.0) / pillows as f32 - 1.0;
            let (x, tilt) = (s * W * 0.48 + dice.random_range(-0.03..0.03), dice.random_range(-0.2..0.2f32));
            let was = self.frame;
            self.frame = was * Transform::from_xyz(x, top + 0.075, 0.3).with_rotation(Quat::from_rotation_y(tilt) * Quat::from_rotation_x(0.2));
            for up in [1.0f32, -1.0] {
                self.drape(10, 8, LINEN.all(), false, |u, v| {
                    let (p, q) = (u * 2.0 - 1.0, (v * 2.0 - 1.0) * up);
                    let full = ((1.0 - p.powi(4)) * (1.0 - q.powi(4))).max(0.0).powf(0.6);
                    Vec3::new(p * (0.31 - 0.02 * q * q), up * 0.075 * full, q * (0.2 - 0.014 * p * p))
                });
            }
            self.frame = was;
        }
    }

    /// A rug, `w` by `l` metres. None of them lies quite flat.
    pub fn rug(&mut self, nth: usize, w: f32, l: f32, dice: &mut StdRng) {
        let a = dice.random_range(0.0..TAU);
        self.drape(12, 16, RUGS[nth % 2].all(), false, |u, v| {
            let edge = (u.min(1.0 - u) * 7.0).min(v.min(1.0 - v) * 9.0).min(1.0);
            Vec3::new((u - 0.5) * w, 0.007 + 0.011 * edge * (0.5 + 0.5 * (u * 5.0 + v * 9.0 + a).sin()), (v - 0.5) * l)
        });
    }

    /// Something framed on the wall, `y` up to its middle.
    pub fn framed(&mut self, y: f32, (w, h): (f32, f32), nth: usize, tilt: f32) {
        let was = self.frame;
        self.frame = was * Transform::from_xyz(0.0, y, 0.0).with_rotation(Quat::from_rotation_z(tilt));
        let of = if nth % 3 == 0 { BRASS } else { WOOD };
        self.face(Vec3::Z * 0.012, Vec3::X * w * 0.5, Vec3::Y * h * 0.5, picture(nth).all(), false);
        for s in [-1.0f32, 1.0] {
            self.bx([s * (w * 0.5 + 0.018), 0.0, 0.016], [0.04, h + 0.076, 0.03], of);
            self.bx([0.0, s * (h * 0.5 + 0.018), 0.016], [w, 0.04, 0.03], of);
        }
        self.frame = was;
    }

    pub fn clock(&mut self, y: f32) {
        let was = self.frame;
        self.frame = was * Transform::from_xyz(0.0, y, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
        self.round(Vec3::ZERO, &[(0.15, 0.0), (0.155, 0.03), (0.14, 0.045), (0.138, 0.036)], 24, BRASS);
        self.frame = was;
        // (The corners of its picture are the same wood as whatever it's hung on, and behind the rim.)
        let r = CLOCK.all();
        let n = 24;
        let mid = self.corner(Vec3::new(0.0, y, 0.038), Vec3::Z, Vec3::X, r.center());
        for i in 0..=n {
            let (s, c) = (i as f32 / n as f32 * TAU).sin_cos();
            self.corner(Vec3::new(s * 0.14, y + c * 0.14, 0.038), Vec3::Z, Vec3::X, r.center() + Vec2::new(s, -c) * r.width() * 0.47);
        }
        for i in 0..n as u32 {
            self.idx.extend([mid, mid + i + 2, mid + i + 1]);
        }
    }

    /// Shelves of books, 90 cm wide and as tall as somebody can reach.
    pub fn bookcase(&mut self, of: Cut, dice: &mut StdRng) {
        const W: f32 = 0.9;
        const H: f32 = 1.9;
        const D: f32 = 0.28;
        for s in [-1.0f32, 1.0] {
            self.bx([s * (W * 0.5 - 0.0125), H * 0.5, D * 0.5], [0.025, H, D], of);
        }
        self.bx([0.0, H * 0.5, 0.008], [W, H, 0.012], of);
        self.bx([0.0, 0.04, D * 0.5 - 0.02], [W, 0.08, D - 0.04], of);
        let each = (H - 0.1) / 5.0;
        for i in 0..6 {
            self.bx([0.0, 0.09 + each * i as f32, D * 0.5], [W - 0.05, 0.022, D - 0.01], of);
        }
        for i in 0..5 {
            let y = 0.101 + each * i as f32;
            let full = if dice.random_bool(0.55) { 1.0 } else { dice.random_range(0.0..0.8f32) };
            if full > 0.15 {
                let h = each * 0.86;
                let r = BOOKS[dice.random_range(0..2)].all();
                let w = (W - 0.06) * full;
                let uv = Rect::new(r.min.x, r.min.y, r.min.x + r.width() * full, r.max.y);
                let c = Vec3::new(-(W - 0.06) * 0.5 + w * 0.5, y + h * 0.5, 0.2);
                self.face(c, Vec3::X * w * 0.5, Vec3::Y * h * 0.5, uv, false);
                self.face(c + Vec3::new(w * 0.5, -h * 0.12, -0.08), Vec3::NEG_Z * 0.08, Vec3::Y * h * 0.36, SOOT.all(), false);
            }
            if full < 0.75 {
                let at = Vec3::new(W * 0.5 - 0.16, y, 0.15);
                match dice.random_range(0..4) {
                    0 => self.round(at, &[(0.0, 0.0), (0.04, 0.0), (0.075, 0.07), (0.06, 0.14), (0.028, 0.19), (0.036, 0.22)], 14, PAINTS[2]),
                    1 => self.round(at, &[(0.0, 0.0), (0.05, 0.0), (0.012, 0.02), (0.012, 0.13), (0.03, 0.15), (0.03, 0.16)], 12, BRASS),
                    2 => self.mug(at, CHINA),
                    _ => {}
                }
            }
        }
    }

    /// A radiator under a window, `w` across.
    fn radiator(&mut self, w: f32) {
        let n = (w / 0.09) as usize;
        for i in 0..n {
            self.bx([(i as f32 - (n - 1) as f32 * 0.5) * 0.09, 0.42, 0.075], [0.062, 0.52, 0.07], ENAMEL);
        }
        for y in [0.2, 0.64] {
            self.rod(Vec3::new(-w * 0.5, y, 0.075), Vec3::new(w * 0.5, y, 0.075), 0.022, ENAMEL);
        }
        for s in [-1.0f32, 1.0] {
            self.rod(Vec3::new(s * w * 0.46, 0.0, 0.075), Vec3::new(s * w * 0.46, 0.2, 0.075), 0.011, BRASS);
        }
    }

    /// Curtains at a window `w` wide, from `bot` to `top`: open, half drawn, or come down on one side.
    pub fn curtains(&mut self, (w, bot, top): (f32, f32, f32), of: Cut, fine: bool, dice: &mut StdRng) {
        let (pole, half) = (top + 0.13, w * 0.5 + 0.2);
        self.rod(Vec3::new(-half, pole, 0.08), Vec3::new(half, pole, 0.08), 0.014, BRASS);
        for s in [-1.0f32, 1.0] {
            self.round(Vec3::new(s * half, pole - 0.026, 0.08), &[(0.0, 0.0), (0.026, 0.014), (0.026, 0.038), (0.0, 0.052)], 9, BRASS);
            self.bx([s * (half - 0.06), pole, 0.04], [0.02, 0.03, 0.08], BRASS);
            let wide = if dice.random_bool(0.2) { w * 0.52 } else { dice.random_range(0.26..0.42) };
            let (edge, a) = (s * (half - 0.03), dice.random_range(0.0..TAU));
            let foot = bot - dice.random_range(0.12..0.3);
            let down = dice.random_bool(0.1);
            let gathers = (wide / 0.075).max(4.0);
            self.drape((gathers * if fine { 6.0 } else { 4.0 }) as usize, if fine { 9 } else { 4 }, of.all(), true, |u, v| {
                let u = if s > 0.0 { u } else { 1.0 - u };
                // From the wall end in; and let go of at the inside end, if it's come off its hooks.
                let sag = if down { (1.0 - u).powi(2) * 0.55 } else { 0.0 };
                let x = edge - s * (1.0 - u) * wide * (1.0 - 0.12 * (v * PI).sin());
                let deep = 0.022 + 0.02 * v;
                let z = 0.08 + deep * (u * gathers * TAU + a + 0.5 * (v * 3.0).sin()).sin();
                Vec3::new(x, pole - 0.01 - sag - v * (pole - foot), z)
            });
        }
    }

    /// A lamp hanging from the ceiling at `y`.
    pub fn pendant(&mut self, y: f32) {
        self.round(Vec3::Y * (y - 0.03), &[(0.0, 0.0), (0.05, 0.0), (0.05, 0.03)], 12, CHINA);
        self.rod(Vec3::Y * (y - 0.42), Vec3::Y * (y - 0.02), 0.004, BLACK);
        for s in [&[(0.19, 0.0), (0.1, 0.2)][..], &[(0.098, 0.2), (0.188, 0.0)][..]] {
            self.round(Vec3::Y * (y - 0.6), s, 20, SHADE);
        }
        self.round(Vec3::Y * (y - 0.53), &[(0.0, 0.0), (0.028, 0.02), (0.028, 0.045), (0.013, 0.08), (0.013, 0.13)], 10, CHINA);
    }

    /// An old television.
    fn telly(&mut self) {
        self.bx([0.0, 0.225, 0.0], [0.6, 0.42, 0.32], WOOD);
        self.bx([0.0, 0.225, -0.2], [0.42, 0.3, 0.12], BLACK);
        self.bx([0.0, 0.225, 0.163], [0.57, 0.39, 0.012], BLACK);
        // Its glass bulges.
        self.drape(8, 8, SCREEN.all(), false, |u, v| {
            let (p, q) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
            Vec3::new(p * 0.2 - 0.06, 0.225 - q * 0.165, 0.17 + 0.022 * (1.0 - p * p) * (1.0 - q * q))
        });
        for (i, y) in [0.33, 0.25].into_iter().enumerate() {
            self.rod(Vec3::new(0.215, y, 0.165), Vec3::new(0.215, y, 0.19), 0.026 - 0.006 * i as f32, STEEL);
        }
        for i in 0..5 {
            self.bx([0.215, 0.1 + i as f32 * 0.018, 0.17], [0.08, 0.007, 0.004], STEEL);
        }
        for s in [-1.0f32, 1.0] {
            self.rod(Vec3::new(0.0, 0.435, -0.05), Vec3::new(s * 0.2, 0.8, -0.1), 0.003, STEEL);
        }
        self.round(Vec3::new(0.0, 0.43, -0.05), &[(0.05, 0.0), (0.04, 0.02), (0.0, 0.025)], 10, BLACK);
    }

    /// A fireplace: a tiled hearth, a wooden surround, and what people stood on the mantelpiece.
    fn fireplace(&mut self, dice: &mut StdRng) {
        self.bx([0.0, 0.03, 0.26], [1.3, 0.06, 0.5], STONE);
        self.bx([0.0, 0.42, 0.02], [0.5, 0.74, 0.02], SOOT);
        for s in [-1.0f32, 1.0] {
            self.bx([s * 0.52, 0.56, 0.08], [0.2, 1.0, 0.15], WOOD);
            self.bx([s * 0.52, 0.12, 0.085], [0.24, 0.14, 0.18], WOOD);
            self.cut(Vec3::new(s * 0.335, 0.5, 0.05), Vec3::new(0.17, 0.88, 0.06), Quat::IDENTITY, TILE, Some(TILE.strip(if s > 0.0 { 1 } else { 0 }, 4)));
        }
        self.bx([0.0, 0.83, 0.06], [0.84, 0.18, 0.08], WOOD);
        self.bx([0.0, 1.0, 0.085], [1.24, 0.16, 0.16], WOOD);
        self.bx([0.0, 1.1, 0.12], [1.42, 0.045, 0.24], WOOD);
        // The grate, and what was last burnt in it.
        for i in 0..7 {
            self.rod(Vec3::new(-0.18 + 0.06 * i as f32, 0.1, 0.17), Vec3::new(-0.18 + 0.06 * i as f32, 0.3, 0.17), 0.007, BLACK);
        }
        for y in [0.12, 0.29] {
            self.rod(Vec3::new(-0.21, y, 0.17), Vec3::new(0.21, y, 0.17), 0.009, BLACK);
        }
        for i in 0..4 {
            let turn = Quat::from_rotation_y(dice.random_range(-0.5..0.5)) * Quat::from_rotation_z(dice.random_range(-0.3..0.3));
            self.cut(Vec3::new(dice.random_range(-0.06..0.06), 0.13 + 0.04 * i as f32, 0.1), Vec3::new(0.32, 0.045, 0.045), turn, SOOT, None);
        }
        for s in [-1.0f32, 1.0] {
            self.round(Vec3::new(s * 0.52, 1.122, 0.12), &[(0.0, 0.0), (0.045, 0.0), (0.012, 0.022), (0.012, 0.14), (0.026, 0.16), (0.012, 0.165), (0.012, 0.25), (0.0, 0.255)], 12, if s > 0.0 { BRASS } else { CHINA });
        }
        self.spot(Vec3::new(0.31, 1.122, 0.13), LootTable::OnMantel);
        if dice.random_bool(0.7) {
            // A mantel clock.
            self.bx([0.0, 1.222, 0.11], [0.3, 0.2, 0.12], WOOD);
            self.face(Vec3::new(0.0, 1.225, 0.172), Vec3::X * 0.075, Vec3::Y * 0.075, CLOCK.all(), false);
        }
    }

    /// A standard lamp.
    pub fn lamp(&mut self) {
        self.round(Vec3::ZERO, &[(0.0, 0.0), (0.15, 0.0), (0.14, 0.03), (0.03, 0.05), (0.018, 0.2), (0.026, 0.4), (0.016, 0.6), (0.016, 1.35), (0.0, 1.36)], 14, WOOD);
        for s in [&[(0.23, 0.0), (0.12, 0.28)][..], &[(0.118, 0.28), (0.228, 0.0)][..]] {
            self.round(Vec3::Y * 1.28, s, 20, SHADE);
        }
    }

    // --- offices, schools, hospitals and workshops ------------------------------------------------------

    /// An inside door, `w` by `h`: hung at the origin, and +X along it. Four panels, a brass plate to
    /// push it by and one to kick.
    pub fn door(&mut self, (w, h): (f32, f32), of: Cut) {
        self.bx([w * 0.5, h * 0.5, 0.0], [w, h, 0.04], of);
        for (u, v, pw, ph) in [(0.29, 0.72, 0.32, 0.42), (0.71, 0.72, 0.32, 0.42), (0.29, 0.28, 0.32, 0.26), (0.71, 0.28, 0.32, 0.26)] {
            let (x, y, pw, ph) = (w * u, h * v, w * pw, h * ph);
            for s in [-1.0f32, 1.0] {
                self.bx([x, y + s * ph * 0.5, 0.0], [pw + 0.024, 0.024, 0.058], of);
                self.bx([x + s * pw * 0.5, y, 0.0], [0.024, ph, 0.058], of);
            }
        }
        self.bx([w * 0.5, 0.11, 0.0], [w - 0.06, 0.18, 0.044], BRASS);
        self.bx([w - 0.07, h * 0.485, 0.0], [0.06, 0.26, 0.046], BRASS);
        for s in [-1.0f32, 1.0] {
            self.rod(Vec3::new(w - 0.07, h * 0.485, 0.0), Vec3::new(w - 0.07, h * 0.485, s * 0.06), 0.009, BRASS);
            self.rod(Vec3::new(w - 0.06, h * 0.485, s * 0.06), Vec3::new(w - 0.18, h * 0.485, s * 0.06), 0.01, BRASS);
        }
    }

    /// Something printed on the wall, in a thin frame if it has one, `y` up to its middle.
    fn hung(&mut self, y: f32, (w, h): (f32, f32), what: Cut, frame: Option<Cut>) {
        self.face(Vec3::new(0.0, y, 0.012), Vec3::X * w * 0.5, Vec3::Y * h * 0.5, what.all(), false);
        match frame {
            Some(of) => {
                for s in [-1.0f32, 1.0] {
                    self.bx([s * (w * 0.5 + 0.015), y, 0.014], [0.03, h + 0.06, 0.028], of);
                    self.bx([0.0, y + s * (h * 0.5 + 0.015), 0.014], [w, 0.03, 0.028], of);
                }
            }
            // On a roller, top and bottom.
            None => {
                for s in [-1.0f32, 1.0] {
                    self.rod(Vec3::new(-w * 0.5 - 0.03, y + s * h * 0.5, 0.016), Vec3::new(w * 0.5 + 0.03, y + s * h * 0.5, 0.016), 0.013, WOOD);
                }
            }
        }
    }

    pub fn blackboard(&mut self, w: f32) {
        self.hung(1.55, (w, 1.15), BOARD, Some(PINE));
        self.bx([0.0, 0.94, 0.05], [w + 0.06, 0.02, 0.09], PINE);
        for (i, x) in [-0.4f32, -0.31, 0.2].into_iter().enumerate() {
            self.rod(Vec3::new(x * w, 0.956, 0.05), Vec3::new(x * w + 0.05 + 0.02 * i as f32, 0.956, 0.06), 0.006, CHINA);
        }
        self.bx([0.36 * w, 0.972, 0.05], [0.13, 0.04, 0.05], WOOD);
    }

    /// What's pinned up: a map, notices, an eye test, how a person's put together.
    pub fn map(&mut self) {
        self.hung(1.6, (1.15, 1.15), MAP, None);
    }

    pub fn notices(&mut self) {
        self.hung(1.55, (1.2, 0.9), CORK, Some(PINE));
    }

    pub fn chart(&mut self, eyes: bool) {
        self.hung(1.6, (0.46, 0.92), if eyes { EYES } else { BODY }, None);
    }

    /// What's on somebody's desk. They sit on the +Z side of it. `computer`: they had one.
    pub fn desk_top(&mut self, y: f32, computer: bool, dice: &mut StdRng) {
        // A lamp on a bent arm.
        let s = if dice.random_bool(0.5) { 1.0f32 } else { -1.0 };
        let foot = Vec3::new(s * 0.56, y, -0.18);
        let (knee, head) = (foot + Vec3::new(s * 0.05, 0.27, -0.03), foot + Vec3::new(-s * 0.1, 0.43, 0.08));
        self.round(foot, &[(0.0, 0.0), (0.075, 0.0), (0.07, 0.018), (0.0, 0.025)], 14, BLACK);
        self.rod(foot, knee, 0.007, BRASS);
        self.rod(knee, head, 0.007, BRASS);
        self.round(head - Vec3::Y * 0.075, &[(0.085, 0.0), (0.06, 0.05), (0.028, 0.085), (0.0, 0.09)], 14, PAINTS[1]);
        self.round(head - Vec3::Y * 0.075, &[(0.0, 0.08), (0.026, 0.08), (0.058, 0.048), (0.083, 0.0)], 14, CHINA);
        self.spot(Vec3::new(-s * 0.62, y, 0.14), LootTable::OnDesk);
        // Papers, some of them straight.
        for i in 0..dice.random_range(2..5) {
            let was = self.frame;
            self.frame = was * Transform::from_xyz(-s * if computer { dice.random_range(0.42..0.55) } else { dice.random_range(0.25..0.5) }, y + 0.002 + i as f32 * 0.002, dice.random_range(-0.1..0.12)).with_rotation(Quat::from_rotation_y(dice.random_range(-0.6..0.6)));
            self.face(Vec3::ZERO, Vec3::X * 0.105, Vec3::NEG_Z * 0.148, if i % 3 == 1 { PAPER.all() } else { CHINA.piece(0.2, 0.3, i) }, false);
            self.frame = was;
        }
        if computer {
            self.rig(Vec3::Y * y, Rig::Office(-s));
        } else if dice.random_bool(0.6) {
            // A typewriter.
            let was = self.frame;
            self.frame = was * Transform::from_xyz(0.0, y, 0.0).with_rotation(Quat::from_rotation_y(dice.random_range(-0.15..0.15)));
            self.bx([0.0, 0.035, 0.0], [0.33, 0.06, 0.3], PAINTS[2]);
            self.bx([0.0, 0.09, -0.07], [0.31, 0.07, 0.14], PAINTS[2]);
            self.rod(Vec3::new(-0.2, 0.135, -0.09), Vec3::new(0.2, 0.135, -0.09), 0.02, BLACK);
            for row in 0..4 {
                for k in 0..9 {
                    self.bx([(k as f32 - 4.0) * 0.03 + row as f32 * 0.006 - 0.009, 0.07 + 0.009 * (3 - row) as f32, 0.032 + row as f32 * 0.029], [0.019, 0.012, 0.019], BLACK);
                }
            }
            self.cut(Vec3::new(0.0, 0.2, -0.1), Vec3::new(0.2, 0.15, 0.002), Quat::from_rotation_x(-0.2), CHINA, None);
            self.frame = was;
        } else {
            // A telephone.
            let at = Vec3::new(-0.05, y, -0.1);
            self.round(at, &[(0.0, 0.0), (0.105, 0.0), (0.095, 0.03), (0.06, 0.085), (0.0, 0.09)], 12, BLACK);
            self.cut(at + Vec3::new(0.0, 0.062, 0.076), Vec3::new(0.075, 0.075, 0.006), Quat::from_rotation_x(-0.75), CHINA, None);
            self.rod(at + Vec3::new(-0.1, 0.115, 0.0), at + Vec3::new(0.1, 0.115, 0.0), 0.014, BLACK);
            for e in [-1.0f32, 1.0] {
                self.round(at + Vec3::new(e * 0.1, 0.075, 0.0), &[(0.0, 0.0), (0.03, 0.0), (0.026, 0.03), (0.012, 0.05)], 10, BLACK);
            }
        }
        if dice.random_bool(0.6) {
            self.mug(if computer { Vec3::new(s * 0.66, y, 0.17) } else { Vec3::new(s * 0.36, y, 0.12) }, if dice.random_bool(0.5) { CHINA } else { PAINTS[1] });
        }
    }

    /// A wire-sided bin, and what missed it.
    pub fn bin(&mut self, dice: &mut StdRng) {
        self.round(Vec3::ZERO, &[(0.0, 0.0), (0.11, 0.0), (0.145, 0.3), (0.137, 0.3), (0.104, 0.012), (0.0, 0.012)], 14, PAINTS[2]);
        for _ in 0..4 {
            let inside = dice.random_bool(0.5);
            let (a, r) = (dice.random_range(0.0..TAU), if inside { 0.05 } else { dice.random_range(0.2..0.42) });
            let at = Vec3::new(a.sin() * r, if inside { 0.24 } else { 0.0 }, a.cos() * r);
            self.round(at, &[(0.0, 0.0), (0.03, 0.012), (0.036, 0.036), (0.022, 0.06), (0.0, 0.064)], 6, CHINA);
        }
    }

    pub fn globe(&mut self, at: Vec3) {
        self.round(at, &[(0.0, 0.0), (0.09, 0.0), (0.085, 0.015), (0.014, 0.025), (0.012, 0.075)], 14, WOOD);
        let ball: Vec<_> = (0..=10).map(|i| (i as f32 / 10.0 * PI).sin_cos()).map(|(s, c)| (0.13 * s, 0.205 - 0.13 * c)).collect();
        self.round(at, &ball, 18, MAP);
        for i in 0..8 {
            let p = |i: i32| at + Vec3::new((i as f32 / 8.0 * PI).sin() * 0.145, 0.205 - (i as f32 / 8.0 * PI).cos() * 0.145, 0.0);
            self.rod(p(i), p(i + 1), 0.005, BRASS);
        }
    }

    /// By a hospital bed: a steel locker with a jug on it, and sometimes a drip.
    pub fn bedside(&mut self, dice: &mut StdRng) {
        self.bx([0.0, 0.4, 0.2], [0.38, 0.62, 0.38], ENAMEL);
        self.bx([0.0, 0.725, 0.2], [0.42, 0.025, 0.42], STEEL);
        self.bx([0.0, 0.6, 0.393], [0.35, 0.16, 0.012], ENAMEL);
        self.bx([0.0, 0.3, 0.393], [0.35, 0.38, 0.012], ENAMEL);
        for y in [0.6, 0.42] {
            self.rod(Vec3::new(-0.05, y, 0.415), Vec3::new(0.05, y, 0.415), 0.006, STEEL);
        }
        for (x, z) in [(-0.16, 0.05), (0.16, 0.05), (-0.16, 0.35), (0.16, 0.35)] {
            self.rod(Vec3::new(x, 0.0, z), Vec3::new(x, 0.1, z), 0.014, STEEL);
        }
        self.spot(Vec3::new(0.0, 0.738, 0.33), LootTable::OnBedside);
        match dice.random_range(0..3) {
            0 => self.round(Vec3::new(-0.06, 0.738, 0.14), &[(0.0, 0.0), (0.05, 0.0), (0.06, 0.07), (0.045, 0.14), (0.052, 0.18), (0.047, 0.18), (0.04, 0.14), (0.0, 0.03)], 12, CHINA),
            1 => self.mug(Vec3::new(0.05, 0.738, 0.13), CHINA),
            _ => {}
        }
        if dice.random_bool(0.45) {
            let x = 0.36;
            for i in 0..4 {
                let (s, c) = (i as f32 * FRAC_PI_2 + 0.4).sin_cos();
                self.rod(Vec3::new(x, 0.09, 0.3), Vec3::new(x + s * 0.2, 0.03, 0.3 + c * 0.2), 0.01, STEEL);
            }
            self.rod(Vec3::new(x, 0.08, 0.3), Vec3::new(x, 1.85, 0.3), 0.011, STEEL);
            self.rod(Vec3::new(x - 0.11, 1.85, 0.3), Vec3::new(x + 0.11, 1.85, 0.3), 0.007, STEEL);
            self.round(Vec3::new(x + 0.1, 1.55, 0.3), &[(0.0, 0.0), (0.016, 0.01), (0.02, 0.04), (0.045, 0.07), (0.045, 0.24), (0.0, 0.26)], 10, CHINA);
            self.rod(Vec3::new(x + 0.1, 1.56, 0.3), Vec3::new(x + 0.04, 1.0, 0.33), 0.003, CHINA);
        }
    }

    /// A folding screen: three frames of cloth on feet.
    pub fn screen(&mut self, dice: &mut StdRng) {
        let mut from = Vec3::new(-0.85, 0.0, 0.0);
        for i in 0..3 {
            let a = if i % 2 == 0 { 1.0f32 } else { -1.0 } * dice.random_range(0.2..0.45f32);
            let to = from + Vec3::new(a.cos(), 0.0, a.sin()) * 0.6;
            for p in [from, to] {
                self.rod(p + Vec3::Y * 0.02, p + Vec3::Y * 1.72, 0.012, STEEL);
            }
            for y in [0.25, 1.7] {
                self.rod(from + Vec3::Y * y, to + Vec3::Y * y, 0.009, STEEL);
            }
            let n = (to - from).cross(Vec3::Y).normalize();
            self.drape(12, 3, LINEN.all(), true, |u, v| from.lerp(to, 0.03 + u * 0.94) + Vec3::Y * (1.69 - v * 1.42) + n * 0.014 * (u * 5.0 * TAU).sin());
            from = to;
        }
    }

    /// A basin on the wall.
    pub fn basin(&mut self) {
        let was = self.frame;
        self.frame = was * Transform::from_xyz(0.0, 0.66, 0.22);
        self.round(Vec3::ZERO, &[(0.06, 0.0), (0.16, 0.06), (0.21, 0.17), (0.215, 0.19), (0.185, 0.19), (0.14, 0.08), (0.0, 0.05)], 18, CHINA);
        self.frame = was;
        self.bx([0.0, 0.79, 0.055], [0.43, 0.13, 0.11], CHINA);
        self.rod(Vec3::new(0.0, 0.0, 0.2), Vec3::new(0.0, 0.68, 0.2), 0.045, CHINA);
        for s in [-1.0f32, 1.0] {
            self.rod(Vec3::new(s * 0.1, 0.85, 0.06), Vec3::new(s * 0.1, 0.91, 0.06), 0.012, STEEL);
            self.rod(Vec3::new(s * 0.1, 0.905, 0.06), Vec3::new(s * 0.07, 0.89, 0.14), 0.009, STEEL);
        }
    }

    pub fn toilet(&mut self) {
        self.bx([0.0, 0.62, 0.09], [0.4, 0.32, 0.17], CHINA);
        self.rod(Vec3::new(0.0, 0.3, 0.12), Vec3::new(0.0, 0.48, 0.1), 0.03, CHINA);
        self.round(Vec3::new(0.0, 0.0, 0.4), &[(0.13, 0.0), (0.1, 0.12), (0.11, 0.22), (0.19, 0.37), (0.2, 0.4), (0.15, 0.4), (0.1, 0.28), (0.0, 0.22)], 18, CHINA);
        self.bx([0.0, 0.35, 0.24], [0.2, 0.1, 0.16], CHINA);
    }

    pub fn bucket(&mut self) {
        self.round(Vec3::ZERO, &[(0.0, 0.0), (0.1, 0.0), (0.14, 0.27), (0.147, 0.275), (0.133, 0.27), (0.095, 0.012), (0.0, 0.012)], 16, STEEL);
        for (a, b) in [((-0.14, 0.26), (-0.09, 0.4)), ((-0.09, 0.4), (0.09, 0.4)), ((0.09, 0.4), (0.14, 0.26))] {
            self.rod(Vec3::new(a.0, a.1, 0.0), Vec3::new(b.0, b.1, 0.0), 0.005, STEEL);
        }
    }

    /// A workbench 1.8 m long, a vice on it, and its tools hung on a board behind.
    pub fn workbench(&mut self, dice: &mut StdRng) {
        const W: f32 = 1.8;
        const Y: f32 = 0.88;
        self.bx([0.0, Y - 0.035, 0.33], [W, 0.07, 0.64], PINE);
        for s in [-1.0f32, 1.0] {
            for z in [0.09, 0.56] {
                self.bx([s * (W * 0.5 - 0.1), (Y - 0.07) * 0.5, z], [0.09, Y - 0.07, 0.09], WOOD);
            }
        }
        self.bx([0.0, Y - 0.14, 0.6], [W - 0.1, 0.13, 0.03], WOOD);
        self.bx([0.0, 0.22, 0.32], [W - 0.12, 0.03, 0.5], PINE);
        // The board, with what's left on it.
        self.bx([0.0, 1.42, 0.012], [W - 0.1, 0.86, 0.02], PAINTS[1]);
        for i in 0..6 {
            let x = -0.72 + 0.115 * i as f32;
            let long = 0.13 + 0.025 * i as f32;
            if dice.random_bool(0.75) {
                // Spanners, small to big.
                self.bx([x, 1.72 - long * 0.5, 0.032], [0.014 + 0.002 * i as f32, long, 0.007], STEEL);
                for y in [1.72, 1.72 - long] {
                    self.round(Vec3::new(x, y - 0.012, 0.032), &[(0.0, 0.0), (0.013 + 0.0022 * i as f32, 0.0), (0.013 + 0.0022 * i as f32, 0.024), (0.0, 0.024)], 6, STEEL);
                }
            }
        }
        if dice.random_bool(0.8) {
            // A hammer.
            self.rod(Vec3::new(0.12, 1.4, 0.04), Vec3::new(0.12, 1.7, 0.04), 0.013, PINE);
            self.bx([0.12, 1.715, 0.04], [0.12, 0.032, 0.032], STEEL);
        }
        if dice.random_bool(0.8) {
            // A saw.
            self.cut(Vec3::new(0.5, 1.66, 0.028), Vec3::new(0.46, 0.1, 0.003), Quat::from_rotation_z(-0.06), STEEL, None);
            self.bx([0.74, 1.645, 0.032], [0.11, 0.13, 0.022], WOOD);
        }
        for i in 0..4 {
            // Screwdrivers in a row.
            let x = 0.32 + 0.09 * i as f32;
            if dice.random_bool(0.7) {
                self.rod(Vec3::new(x, 1.36, 0.04), Vec3::new(x, 1.45, 0.04), 0.012, PAINTS[if i % 2 == 0 { 0 } else { 2 }]);
                self.rod(Vec3::new(x, 1.22, 0.04), Vec3::new(x, 1.36, 0.04), 0.004, STEEL);
            }
        }
        // The vice.
        let x = -W * 0.5 + 0.34;
        self.round(Vec3::new(x, Y, 0.46), &[(0.0, 0.0), (0.075, 0.0), (0.07, 0.03), (0.04, 0.05), (0.04, 0.08)], 12, PAINTS[2]);
        self.bx([x, Y + 0.11, 0.42], [0.13, 0.1, 0.1], PAINTS[2]);
        self.bx([x, Y + 0.11, 0.56], [0.13, 0.1, 0.05], PAINTS[2]);
        self.bx([x, Y + 0.075, 0.5], [0.05, 0.04, 0.26], PAINTS[2]);
        for z in [0.474, 0.533] {
            self.bx([x, Y + 0.15, z], [0.13, 0.03, 0.01], STEEL);
        }
        self.rod(Vec3::new(x, Y + 0.075, 0.6), Vec3::new(x, Y + 0.075, 0.71), 0.011, STEEL);
        self.rod(Vec3::new(x - 0.08, Y + 0.1, 0.7), Vec3::new(x + 0.08, Y + 0.05, 0.7), 0.006, STEEL);
        for x in [-0.12, 0.42] {
            self.spot(Vec3::new(x, Y, 0.46), LootTable::OnBench);
        }
        // Tins, and what's underneath.
        for _ in 0..dice.random_range(2..6) {
            let (x, z, of) = (dice.random_range(-0.2..0.8), dice.random_range(0.1..0.26), [PAINTS[0], PAINTS[1], PAINTS[2], STEEL, BRASS][dice.random_range(0..5)]);
            let (r, h) = (dice.random_range(0.035..0.06), dice.random_range(0.08..0.15));
            self.round(Vec3::new(x, Y, z), &[(0.0, 0.0), (r, 0.0), (r, h), (r * 0.9, h), (r * 0.9, h - 0.006), (0.0, h - 0.006)], 12, of);
        }
        if dice.random_bool(0.7) {
            let was = self.frame;
            self.frame = was * Transform::from_xyz(0.45, 0.236, 0.32);
            self.bucket();
            self.frame = was;
        }
        self.bx([-0.35, 0.33, 0.3], [0.5, 0.19, 0.32], PINE);
    }

    /// An enamelled lamp on a flex, for a workshop.
    pub fn works_lamp(&mut self, y: f32, drop: f32) {
        self.rod(Vec3::Y * (y - drop), Vec3::Y * y, 0.005, BLACK);
        let foot = Vec3::Y * (y - drop - 0.2);
        self.round(foot, &[(0.21, 0.0), (0.2, 0.02), (0.07, 0.11), (0.045, 0.2), (0.0, 0.21)], 18, PAINTS[1]);
        self.round(foot, &[(0.0, 0.1), (0.068, 0.1), (0.197, 0.016), (0.208, 0.0)], 18, CHINA);
        self.round(foot + Vec3::Y * 0.01, &[(0.0, 0.0), (0.03, 0.025), (0.03, 0.05), (0.014, 0.09)], 10, CHINA);
    }

    /// A shop's counter, `l` long along x, its public side towards +Z.
    pub fn counter(&mut self, l: f32, front: Cut, top: Cut) {
        const H: f32 = 0.95;
        const D: f32 = 0.56;
        self.bx([0.0, 0.05, 0.0], [l - 0.06, 0.1, D - 0.1], BLACK);
        let n = (l / 0.62).round().max(1.0) as usize;
        let each = l / n as f32;
        // The front stands on its own; behind it are shelves.
        self.bx([0.0, 0.1 + (H - 0.14) * 0.5, D * 0.5 - 0.02], [l, H - 0.14, 0.03], front);
        for s in [-1.0f32, 1.0] {
            self.bx([s * (l * 0.5 - 0.015), 0.1 + (H - 0.14) * 0.5, 0.0], [0.03, H - 0.14, D], front);
        }
        for y in [0.115, 0.5] {
            self.bx([0.0, y, -0.01], [l - 0.05, 0.022, D - 0.05], front);
        }
        if front == TILE {
            for i in 0..n {
                self.face(Vec3::new((i as f32 + 0.5) * each - l * 0.5, 0.5, D * 0.5 - 0.003), Vec3::X * each * 0.5, Vec3::Y * 0.4, TILE.all(), false);
            }
            self.bx([0.0, 0.13, D * 0.5 + 0.004], [l, 0.07, 0.02], top);
        } else {
            for i in 0..=n {
                self.bx([(i as f32 * each - l * 0.5).clamp(-l * 0.5 + 0.035, l * 0.5 - 0.035), 0.1 + (H - 0.14) * 0.5, D * 0.5], [0.07, H - 0.14, 0.036], front);
            }
            for y in [0.145, H - 0.09] {
                self.bx([0.0, y, D * 0.5], [l, 0.09, 0.03], front);
            }
        }
        self.bx([0.0, H - 0.02, 0.0], [l + 0.06, 0.04, D + 0.1], top);
    }
}

/// How high a counter's top is, for what stands on it.
pub const COUNTER: f32 = 0.95;

/// Finishes what's been made: `base` is where its own metres start from.
pub fn deliver(b: &mut Builder, j: Joiner, base: Transform) {
    if b.shell {
        return;
    }
    if !j.rigs.is_empty() {
        let mut all = Joiner::default();
        for (at, rig) in &j.rigs {
            let p = base * *at;
            b.computer(*rig, p.translation, p.rotation.to_euler(EulerRot::YXZ).0);
            all.frame = *at;
            all.computer(*rig, (p.translation.x.to_bits() as u64) << 32 | (p.translation.z.to_bits() ^ p.translation.y.to_bits()) as u64);
        }
        b.piece(&all.mesh(), base, b.kit.computers.clone(), true);
    }
    if j.tris() > 0 {
        for (at, of) in &j.spots {
            let at = base * *at;
            b.loose(at.translation, at.rotation.to_euler(EulerRot::YXZ).0, *of);
        }
        let mat = b.kit.things.clone();
        b.piece(&j.mesh(), base, mat, true);
    }
}

/// The ground floor of a home, in the building's own metres (see `street::furnish`).
pub struct Home<'a> {
    /// Half its width, and how far back it goes, inside.
    pub inner: f32,
    pub back: f32,
    pub ceil: f32,
    /// Where the wall is that divides the front room from the kitchen, and where it starts: past
    /// the end of it is the hall, between the front door and the back.
    pub across: f32,
    pub hall: f32,
    /// The back corner is a locked room.
    pub shut: bool,
    /// How far across the kitchen's end of the back is free, if it isn't.
    pub flats: bool,
    /// Holes in the front wall (`x, width, from, to`), and how far in its inside is.
    pub front: &'a [(f32, f32, f32, f32)],
    pub wall: f32,
    /// A sideboard was put down the hall.
    pub sideboard: bool,
    /// How far across the desk against the dividing wall comes.
    pub desk: f32,
}

/// Everything a home has in it that's nobody's idea of loot, and then the kitchen, which is.
/// `rest`: what's on the floor already, and what gets added to it.
pub fn fit_out(b: &mut Builder, at: &dyn Fn(Vec3) -> Vec3, yaw: f32, h: &Home, rest: &mut Vec<(Vec2, Vec2)>, loot: &mut StdRng) {
    let spot = at(Vec3::ZERO);
    let dice = &mut StdRng::seed_from_u64((spot.x.to_bits() as u64) << 32 ^ spot.z.to_bits() as u64 ^ 0x40e5);
    let mut j = Joiner::default();
    let (inner, back) = (h.inner, h.back);
    let (street, left, right) = (PI, FRAC_PI_2, -FRAC_PI_2);
    let paint = PAINTS[dice.random_range(0..3)];
    let table_of = if dice.random_bool(0.5) { WOOD } else { PINE };
    let cloth = CURTAINS[dice.random_range(0..2)];
    let taste = dice.random_range(0..4usize);

    // The front room: curtains and radiators, a rug, a lamp and something on the walls.
    for &(cx, w, bot, top) in h.front.iter().filter(|o| o.2 > 0.0) {
        j.put(Vec3::new(cx, 0.0, h.wall), 0.0).curtains((w, bot, top), cloth, true, dice);
        j.radiator(w * 0.8);
    }
    let turn = FRAC_PI_2 + dice.random_range(-0.06..0.06);
    j.put(Vec3::new(inner - 1.75, 0.0, 3.1), turn).rug(taste, 1.5, 2.25, dice);
    j.put(Vec3::new((h.hall + inner) * 0.5, 0.0, (h.wall + h.across) * 0.5), 0.3).pendant(h.ceil);
    let tilt = |dice: &mut StdRng| if dice.random_bool(0.3) { dice.random_range(-0.12..0.12) } else { 0.0 };
    j.put(Vec3::new(inner, 0.0, 3.2), right).framed(1.62, (0.72, 0.52), taste, tilt(dice));
    if dice.random_bool(0.6) {
        j.put(Vec3::new(inner, 0.0, 2.3), right).framed(1.66, (0.34, 0.42), taste + 1, tilt(dice));
    }
    j.put(Vec3::new(inner - 0.32, 0.0, h.wall + 0.55), 0.0).lamp();
    rest.push((Vec2::new(inner - 0.6, 0.0), Vec2::new(inner, h.wall + 0.8)));
    // A fireplace if there's the room for one between the desk and the settee, or some books.
    let (a, z) = (h.desk + 0.15, inner - 0.95);
    let face = h.across - 0.06;
    if z - a > 1.4 {
        let mut x = (a + z) * 0.5;
        if z - a > 2.6 {
            // By the settee, with books either side of it if there's the wall for them, and somewhere
            // else to sit.
            x = z - 0.85 - if z - a > 4.4 { 0.9 } else { 0.0 };
            for (i, bx) in [x - 1.25, x + 1.25].into_iter().enumerate() {
                if i == 0 || z - a > 4.4 {
                    j.put(Vec3::new(bx, 0.0, face), street).bookcase(table_of, dice);
                    b.block("bookcase", at(Vec3::new(bx, 0.95, face - 0.14)), Vec3::new(0.45, 0.95, 0.14), yaw);
                }
            }
            if z - a > 4.4 {
                let (p, turn) = (Vec3::new(x - 1.0, 0.0, h.wall + 1.9), 1.0 + dice.random_range(-0.25..0.25));
                j.put(p, turn).armchair(dice);
                b.block("armchair", at(p + Vec3::Y * 0.3), Vec3::new(0.42, 0.3, 0.38), yaw + turn);
                rest.push((p.xz() - 0.6, p.xz() + 0.6));
            }
        }
        j.put(Vec3::new(x, 0.0, face), street).fireplace(dice);
        j.framed(1.78, (0.62, 0.62), taste + 2, tilt(dice));
        b.block("fireplace", at(Vec3::new(x, 0.56, face - 0.11)), Vec3::new(0.7, 0.56, 0.11), yaw);
        rest.push((Vec2::new(a, face - 0.6), Vec2::new(z, face)));
    } else if z - a > 0.95 {
        j.put(Vec3::new((a + z) * 0.5, 0.0, face), street).bookcase(table_of, dice);
        b.block("bookcase", at(Vec3::new((a + z) * 0.5, 0.95, face - 0.14)), Vec3::new(0.45, 0.95, 0.14), yaw);
        rest.push((Vec2::new(a, face - 0.3), Vec2::new(z, face)));
    }
    if h.sideboard {
        let y = b.kit.props["sideboard"].size.y;
        j.put(Vec3::new(-inner + 0.36, y, 3.4 + dice.random_range(-0.4..0.4)), left + dice.random_range(-0.15..0.15)).telly();
    }
    // Down the hall.
    j.put(Vec3::new(-inner, 0.0, 5.4), left).framed(1.6, (0.4, 0.5), taste + 3, tilt(dice));
    j.put(Vec3::new(-inner, 0.0, 6.3), left).framed(1.64, (0.46, 0.36), taste + 1, tilt(dice));

    // The kitchen, along the back wall from beside the back door.
    let from = -inner + 2.45;
    let to = if h.shut { inner - 2.9 } else if h.flats { inner - 3.4 } else { inner - 1.45 };
    let units = (((to - from) / 0.6) as usize).min(6);
    let mut end = from;
    if units >= 3 {
        let fridge = to - from - units as f32 * 0.6 > 0.62 || units > 3;
        let n = if fridge && to - from - units as f32 * 0.6 <= 0.62 { units - 1 } else { units };
        let l = n as f32 * 0.6;
        let mid = from + l * 0.5;
        end = from + l;
        j.put(Vec3::new(mid, 0.0, back), street).kitchen(n, paint, dice);
        b.block("kitchen", at(Vec3::new(mid, 0.45, back - 0.3)), Vec3::new(l * 0.5, 0.45, 0.31), yaw);
        // Two of the cupboards still have something in.
        b.store("Kitchen cupboards", at(Vec3::new(mid, 0.5, back - 0.5)), yaw, (5, 3, LootTable::Kitchen, 0.9), None, loot);
        if fridge {
            j.put(Vec3::new(end + 0.31, 0.0, back), street).fridge(dice);
            b.store("Fridge", at(Vec3::new(end + 0.31, 0.77, back - 0.31)), yaw, (3, 4, LootTable::Fridge, 0.75), Some(Vec3::new(0.3, 0.77, 0.31)), loot);
            end += 0.62;
        }
        rest.push((Vec2::new(from, back - 0.75), Vec2::new(end, back + 0.5)));
        j.put(Vec3::new(mid, 0.0, (h.across + back) * 0.5), 0.0).pendant(h.ceil);
    }
    j.put(Vec3::new(h.hall + 0.5, 0.0, h.across + 0.06), 0.0).clock(1.9);
    if h.flats && units >= 3 {
        let x = from + 0.9;
        j.put(Vec3::new(x, 0.0, h.across + 0.06), 0.0).dresser(paint, dice);
        b.store("Dresser", at(Vec3::new(x, 0.45, h.across + 0.29)), yaw, (4, 3, LootTable::Kitchen, 0.8), Some(Vec3::new(0.6, 0.45, 0.23)), loot);
        rest.push((Vec2::new(x - 0.65, h.across), Vec2::new(x + 0.65, h.across + 0.6)));
        j.put(Vec3::new(x + 2.2, 0.0, h.across + 0.06), 0.0).framed(1.62, (0.7, 0.5), taste + 3, tilt(dice));
    }
    // Nothing dropped where you'd have to walk: from the hall across to the far side, and in front
    // of the shelves there.
    rest.push((Vec2::new(h.hall - 0.5, h.across), Vec2::new(inner, h.across + 1.1)));
    rest.push((Vec2::new(inner - 1.5, h.across), Vec2::new(inner, back)));
    // A table in the middle of it.
    let (tx, tz) = ((from + end) * 0.5, h.across + 1.95);
    let long = 1.25;
    if end - from > 1.7 && (!h.shut || tx + long * 0.5 + 0.7 < inner - 2.8) {
        j.put(Vec3::new(tx, 0.0, tz), dice.random_range(-0.05..0.05)).table(long, table_of, dice);
        b.block("kitchen table", at(Vec3::new(tx, 0.375, tz)), Vec3::new(long * 0.5, 0.375, 0.39), yaw);
        for (x, z, turn) in [(-0.28, 0.5, PI), (0.3, -0.52, 0.0), (long * 0.5 + 0.12, 0.0, -FRAC_PI_2)] {
            match dice.random_range(0..10) {
                0 => {
                    // On its back, on the floor.
                    j.put(Vec3::new(tx + x, 0.2, tz + z * 1.5), turn + dice.random_range(-0.8..0.8));
                    j.frame.rotation *= Quat::from_rotation_x(-FRAC_PI_2);
                    j.frame.translation.y = 0.24;
                    j.chair(table_of);
                }
                1 => {}
                _ => {
                    j.put(Vec3::new(tx + x, 0.0, tz + z), turn + dice.random_range(-0.35..0.35)).chair(table_of);
                }
            }
        }
        rest.push((Vec2::new(tx - 1.0, tz - 0.95), Vec2::new(tx + 1.1, tz + 0.95)));
    }
    // A bed round the corner from it, where there's nothing locked there and no stairs.
    if h.flats && !h.shut {
        let z = back - 1.62;
        j.put(Vec3::new(inner, 0.0, z), right).bed(QUILTS[dice.random_range(0..2)], dice);
        b.block("bed", at(Vec3::new(inner - 1.05, 0.28, z)), Vec3::new(1.03, 0.28, 0.72), yaw);
        b.block("headboard", at(Vec3::new(inner - 0.03, 0.55, z)), Vec3::new(0.03, 0.55, 0.72), yaw);
        b.out.beds.push(at(Vec3::new(inner - 1.0, 0.6, z)));
        let turn = dice.random_range(-0.15..0.15);
        j.put(Vec3::new(inner - 2.55, 0.0, z), turn).rug(taste + 1, 0.8, 1.2, dice);
        j.put(Vec3::new(inner, 0.0, z), right).framed(1.7, (0.6, 0.45), taste + 2, tilt(dice));
        rest.push((Vec2::new(inner - 2.2, z - 0.8), Vec2::new(inner, z + 0.8)));
    }
    deliver(b, j, Transform::from_translation(spot).with_rotation(Quat::from_rotation_y(yaw)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything's the right way out, on its own part of the sheet, and not made of more than it
    /// needs.
    #[test]
    fn made_the_right_way_out() {
        let dice = &mut StdRng::seed_from_u64(7);
        let make: [(&str, usize, Box<dyn Fn(&mut Joiner, &mut StdRng)>); 33] = [
            ("kitchen", 4200, Box::new(|j, d| j.kitchen(5, PAINTS[0], d))),
            ("fridge", 320, Box::new(|j, d| j.fridge(d))),
            ("table", 1300, Box::new(|j, d| j.table(1.2, WOOD, d))),
            ("armchair", 1200, Box::new(|j, d| j.armchair(d))),
            ("dresser", 2800, Box::new(|j, d| j.dresser(PAINTS[1], d))),
            ("chair", 140, Box::new(|j, _| j.chair(PINE))),
            ("office chair", 1200, Box::new(|j, _| {
                j.office_chair(CHARCOAL);
                assert!(j.pos.iter().all(|p| p[0].hypot(p[2]) < OFFICE_CHAIR), "it would catch on the desk as it turns");
            })),
            ("bed", 1600, Box::new(|j, d| j.bed(QUILTS[0], d))),
            ("rug", 400, Box::new(|j, d| j.rug(0, 1.0, 2.0, d))),
            ("bookcase", 1000, Box::new(|j, d| j.bookcase(WOOD, d))),
            ("curtains", 3200, Box::new(|j, d| j.curtains((1.6, 0.9, 2.2), LINEN, true, d))),
            ("fireplace", 1000, Box::new(|j, d| j.fireplace(d))),
            ("telly", 500, Box::new(|j, _| j.telly())),
            ("door", 700, Box::new(|j, _| j.door((0.92, 2.04), PAINTS[1]))),
            ("blackboard", 220, Box::new(|j, _| j.blackboard(3.0))),
            ("map", 100, Box::new(|j, _| j.map())),
            ("notices", 80, Box::new(|j, _| j.notices())),
            ("desk top", 1100, Box::new(|j, d| j.desk_top(0.8, false, d))),
            ("bin", 420, Box::new(|j, d| j.bin(d))),
            ("globe", 900, Box::new(|j, _| j.globe(Vec3::ZERO))),
            ("bedside", 700, Box::new(|j, d| j.bedside(d))),
            ("screen", 1000, Box::new(|j, d| j.screen(d))),
            ("basin", 500, Box::new(|j, _| j.basin())),
            ("toilet", 400, Box::new(|j, _| j.toilet())),
            ("workbench", 2200, Box::new(|j, d| j.workbench(d))),
            ("works lamp", 400, Box::new(|j, _| j.works_lamp(3.0, 0.5))),
            ("counter", 260, Box::new(|j, _| j.counter(3.0, WOOD, PINE))),
            ("desk with a computer on it", 700, Box::new(|j, d| j.desk_top(0.8, true, d))),
            ("computer", 1100, Box::new(|j, d| j.computer(Rig::Office(1.0), d.random()))),
            ("computer on a counter", 900, Box::new(|j, d| j.computer(Rig::Counter(-1.0), d.random()))),
            ("gaming computer", 1500, Box::new(|j, d| j.computer(Rig::Gaming(1.0), d.random()))),
            ("gaming computer the other way", 1500, Box::new(|j, d| j.computer(Rig::Gaming(-1.0), d.random()))),
            ("rack", 1700, Box::new(|j, d| j.computer(Rig::Rack, d.random()))),
        ];
        for (name, most, f) in make {
            let mut j = Joiner::default();
            f(&mut j, dice);
            assert!(j.tris() <= most, "a {name} is {} triangles", j.tris());
            for t in j.idx.chunks(3) {
                let p = [0, 1, 2].map(|i| Vec3::from(j.pos[t[i] as usize]));
                let flat = (p[1] - p[0]).cross(p[2] - p[0]);
                if flat.length() > 1e-6 {
                    let n: Vec3 = t.iter().map(|&i| Vec3::from(j.nrm[i as usize])).sum();
                    assert!(flat.normalize().dot(n.normalize()) > 0.2, "a {name} has a face inside out near {:?}", p[0]);
                }
            }
            assert!(j.uv.iter().all(|u| (0.0..=1.0).contains(&u[0]) && (0.0..=1.0).contains(&u[1])), "a {name} runs off the sheet");
            assert!(j.pos.iter().all(|p| p[1] > -0.03), "a {name} goes through the floor");
        }
    }
}
