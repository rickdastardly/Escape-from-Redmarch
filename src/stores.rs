//! What shops sell, and what's become of it. Tins, cartons and bottles on the shelves, a few of a
//! kind side by side as somebody once put them, with gaps where they've been taken; the tickets
//! along the shelves' edges; posters; and what got dropped on the way out. All of it is cut from one
//! sheet (`tools/make_stores.py`), so that a shop's whole stock is drawn at once.

use crate::{household::{Cut, Joiner}, mason::Builder};
use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trade {
    Grocer,
    Chemist,
    Motor,
    Home,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ware {
    /// By its place on the sheet.
    Carton(usize),
    Tin(usize),
    Bottle(usize),
}
use Ware::*;

/// How wide, high and deep each carton is (cm), in the order they're on the sheet.
const CARTONS: [(f32, f32, f32); 32] = [
    (19.0, 28.0, 7.0), (15.0, 22.0, 8.0), (13.0, 11.0, 8.0), (20.0, 9.0, 7.0), (13.0, 20.0, 8.0), (9.0, 27.0, 4.0), (13.0, 18.0, 8.0), (20.0, 26.0, 9.0),
    (14.0, 8.0, 9.0), (12.0, 7.0, 7.0), (19.0, 9.0, 5.0), (12.0, 19.0, 7.0), (11.0, 6.0, 4.0), (11.0, 6.0, 4.0), (10.0, 7.0, 3.0), (8.0, 12.0, 6.0),
    (12.0, 8.0, 5.0), (6.0, 14.0, 6.0), (19.0, 5.0, 5.0), (12.0, 16.0, 9.0), (10.0, 7.0, 4.0), (22.0, 9.0, 12.0), (10.0, 12.0, 10.0), (25.0, 12.0, 20.0),
    (10.0, 10.0, 6.0), (7.0, 9.0, 6.0), (18.0, 9.0, 13.0), (11.0, 11.0, 11.0), (14.0, 8.0, 8.0), (13.0, 13.0, 13.0), (26.0, 12.0, 16.0), (12.0, 7.0, 8.0),
];
/// How wide across and how high the tins are (cm).
const TINS: [(f32, f32); 16] = [
    (7.5, 11.0), (7.5, 11.0), (10.0, 12.0), (7.5, 11.0), (8.5, 5.0), (7.5, 11.0), (7.5, 11.0), (7.5, 8.0),
    (7.5, 11.0), (9.5, 14.0), (10.0, 9.0), (11.0, 13.0), (17.0, 19.0), (17.0, 19.0), (6.6, 20.0), (6.6, 20.0),
];
/// How wide across the bottles are and how high, what they're made of and what the cap is.
const BOTTLES: [(f32, f32, usize, usize); 16] = [
    (6.0, 16.0, 2, 1), (7.0, 18.0, 2, 1), (6.5, 11.0, 1, 1), (5.5, 13.0, 2, 1), (6.5, 20.0, 1, 5), (7.0, 17.0, 1, 1), (12.5, 27.0, 5, 6), (12.5, 27.0, 3, 5),
    (6.5, 16.0, 7, 5), (9.0, 26.0, 1, 6), (8.0, 25.0, 3, 7), (6.0, 21.0, 6, 1), (8.5, 30.0, 0, 6), (6.5, 24.0, 2, 5), (6.2, 23.0, 2, 7), (7.5, 12.0, 7, 1),
];

const fn plain(n: usize) -> Cut {
    Cut(128.0 * n as f32, 1920.0, 128.0, 128.0, 0.6)
}
const LID: usize = 0;
const BOARD: usize = 4;

impl Trade {
    /// Going by the bigger things that share its shelves.
    pub fn of(goods: &[&str]) -> Self {
        let has = |n| goods.contains(&n);
        match () {
            _ if has("sardines") => Trade::Grocer,
            _ if has("jerrycan") || has("toolbox") => Trade::Motor,
            _ if has("beans") => Trade::Home,
            _ if has("medbox") && !has("box") || goods.first() == Some(&"medbox") => Trade::Chemist,
            _ => Trade::Home,
        }
    }

    fn sells(self) -> Vec<Ware> {
        let some = |c: &[usize], t: &[usize], b: &[usize]| c.iter().map(|n| Carton(*n)).chain(t.iter().map(|n| Tin(*n))).chain(b.iter().map(|n| Bottle(*n))).collect();
        match self {
            Trade::Grocer => some(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9], &[9, 10, 11, 12, 13, 14, 15]),
            Trade::Chemist => some(&[12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 12, 13], &[], &[0, 1, 2, 3, 4, 5]),
            Trade::Motor => some(&[22, 23, 24, 25, 26, 27, 28, 29, 30, 31], &[10, 11, 12, 13, 14, 15], &[6, 7, 8, 6]),
            Trade::Home => some(&[0, 1, 2, 4, 7, 9, 11, 16], &[0, 1, 3, 5, 8, 9], &[5, 9, 11, 13]),
        }
    }

    /// The posters they'd put up.
    fn posters(self) -> &'static [usize] {
        match self {
            Trade::Grocer => &[0, 1, 6, 7],
            Trade::Chemist => &[2, 3],
            Trade::Motor => &[4, 5],
            Trade::Home => &[],
        }
    }
}

impl Ware {
    /// Metres.
    fn size(self) -> Vec3 {
        match self {
            Carton(n) => Vec3::from(CARTONS[n]) * 0.01,
            Tin(n) => Vec3::new(TINS[n].0, TINS[n].1, TINS[n].0) * 0.01,
            Bottle(n) => Vec3::new(BOTTLES[n].0, BOTTLES[n].1, BOTTLES[n].0) * 0.01,
        }
    }

    /// Standing on `at`, or lying there if `turn` says so. (There's no back to it, and no bottom.)
    fn make(self, j: &mut Joiner, at: Vec3, turn: Quat) {
        let was = j.frame;
        j.frame = was * Transform::from_translation(at).with_rotation(turn);
        let s = self.size();
        match self {
            Carton(n) => {
                let (x, y) = ((n % 8) as f32 * 256.0, (n / 8) as f32 * 256.0);
                let part = |a: f32, b: f32, c: f32, d: f32| Rect::new(x + a, y + b, x + c, y + d);
                let (h, m) = (s * 0.5, Vec3::Y * s.y * 0.5);
                j.face(m + Vec3::Z * h.z, Vec3::X * h.x, Vec3::Y * h.y, part(3.0, 3.0, 173.0, 253.0), false);
                j.face(m + Vec3::X * h.x, Vec3::NEG_Z * h.z, Vec3::Y * h.y, part(179.0, 3.0, 253.0, 253.0), false);
                j.face(m + Vec3::NEG_X * h.x, Vec3::Z * h.z, Vec3::Y * h.y, part(179.0, 3.0, 253.0, 253.0), false);
                j.face(m + Vec3::Y * h.y, Vec3::X * h.x, Vec3::NEG_Z * h.z, part(184.0, 4.0, 250.0, 8.0), false);
            }
            Tin(n) => {
                let of = Cut((n % 8) as f32 * 256.0, 1024.0 + (n / 8) as f32 * 128.0, 256.0, 128.0, 0.25);
                let r = s.x * 0.5;
                j.round(Vec3::ZERO, &[(r, 0.0), (r, s.y)], 10, of);
                j.round(Vec3::ZERO, &[(r, s.y), (r * 0.93, s.y), (0.0, s.y - 0.003)], 10, plain(LID));
            }
            Bottle(n) => {
                let (_, _, glass, cap) = BOTTLES[n];
                let of = Cut((n % 8) as f32 * 256.0, 1280.0 + (n / 8) as f32 * 128.0, 256.0, 128.0, 0.25);
                let (r, h) = (s.x * 0.5, s.y);
                let neck = (r * 0.42).max(0.011);
                j.round(Vec3::ZERO, &[(r * 0.94, 0.0), (r, h * 0.03), (r, h * 0.14)], 10, plain(glass));
                j.round(Vec3::ZERO, &[(r, h * 0.14), (r, h * 0.62)], 10, of);
                j.round(Vec3::ZERO, &[(r, h * 0.62), (r * 0.9, h * 0.70), (neck, h * 0.82), (neck, h * 0.90)], 10, plain(glass));
                j.round(Vec3::ZERO, &[(neck * 1.15, h * 0.88), (neck * 1.15, h), (0.0, h)], 8, plain(cap));
            }
        }
        j.frame = was;
    }

    /// Lying where it fell, turned `way` round.
    fn dropped(self, j: &mut Joiner, at: Vec3, way: f32) {
        let s = self.size();
        let way = Quat::from_rotation_y(way);
        match self {
            // On its back, with its front to be read.
            Carton(_) => self.make(j, at + Vec3::Y * s.z * 0.5 + way * Vec3::Z * s.y * 0.5, way * Quat::from_rotation_x(-FRAC_PI_2)),
            _ => self.make(j, at + Vec3::Y * s.x * 0.5, way * Quat::from_rotation_x(FRAC_PI_2)),
        }
    }
}

fn dice(at: Vec3, salt: u64) -> StdRng {
    StdRng::seed_from_u64((at.x.to_bits() as u64) << 32 ^ at.z.to_bits() as u64 ^ (at.y.to_bits() as u64) << 7 ^ salt)
}

/// One board of a shelving unit, `w` across and `deep`, its top at `y`, with `gap` clear over it.
fn board(j: &mut Joiner, y: f32, (w, deep, gap): (f32, f32, f32), sells: &[Ware], left: f64, dice: &mut StdRng) {
    let (end, front) = (w * 0.5 - 0.02, deep * 0.5 - 0.012);
    let mut x = -end;
    let mut misses = 0;
    while x < end - 0.05 && misses < 8 {
        let it = sells[dice.random_range(0..sells.len())];
        let s = it.size();
        if s.y > gap - 0.03 || x + s.x > end {
            misses += 1;
            continue;
        }
        // The small ones go one on another; the rest one behind another.
        let high = if s.y < 0.095 { ((gap * 0.62 / s.y) as i32).clamp(1, 4) } else { 1 };
        let back = if s.z < 0.12 { 2 } else { 1 };
        for _ in 0..dice.random_range(2..6) {
            if x + s.x > end {
                break;
            }
            let c = x + s.x * 0.5;
            x += s.x + dice.random_range(0.002..0.014);
            if !dice.random_bool(left) {
                continue;
            }
            if high == 1 && dice.random_bool(0.05) {
                // Knocked over.
                if !matches!(it, Carton(_)) && s.y < deep - 0.04 {
                    it.make(j, Vec3::new(c, y + s.x * 0.5, front - s.y - 0.02), Quat::from_rotation_y(dice.random_range(-0.2..0.2)) * Quat::from_rotation_x(FRAC_PI_2));
                }
                continue;
            }
            // Whoever took the front one left the one behind.
            for row in if dice.random_bool(0.82) { 0 } else { 1 }..back {
                let pile = if high > 1 { dice.random_range(1..=high) } else { 1 };
                for k in 0..pile {
                    let turn = if dice.random_bool(0.85) { dice.random_range(-0.06..0.06) } else { dice.random_range(-0.5..0.5) };
                    it.make(j, Vec3::new(c, y + k as f32 * (s.y + 0.0005), front - s.z * 0.5 - row as f32 * (s.z + 0.012) - dice.random_range(0.0..0.012)), Quat::from_rotation_y(turn));
                }
            }
        }
        x += dice.random_range(0.0..0.03);
    }
}

/// Which boards of the shelving at `pos` have goods on them; the others have bigger things.
pub fn boards<const N: usize>(pos: Vec3) -> [bool; N] {
    let mut d = dice(pos, 0x5e1f);
    std::array::from_fn(|_| d.random_bool(0.74))
}

/// The goods on a shelving unit standing at `pos`, looking along `yaw`: `levels` are its boards'
/// heights, `mine` the ones with goods on them, `left` how much hasn't been taken.
pub fn fill(b: &mut Builder, pos: Vec3, yaw: f32, levels: &[f32], mine: &[bool], (w, deep): (f32, f32), trade: Trade, left: f64) {
    if b.shell {
        return;
    }
    let mut d = dice(pos, 0x60d5);
    let sells = trade.sells();
    let mut j = Joiner::default();
    for (i, y) in levels.iter().enumerate() {
        let gap = levels.get(i + 1).map_or(0.4, |n| n - y - 0.03);
        // Some boards were picked clean.
        let left = match d.random_range(0..10) {
            0 | 1 => 0.12,
            2..=4 => left * 0.6,
            _ => left,
        };
        if mine.get(i) == Some(&true) {
            board(&mut j, y + 0.003, (w, deep, gap), &sells, left, &mut d);
        }
        if trade != Trade::Home {
            j.face(Vec3::new(0.0, y - 0.012, deep * 0.5 + 0.011), Vec3::X * (w * 0.5 - 0.005), Vec3::Y * 0.018, Rect::new(1030.0, 1926.0, 2042.0, 2042.0), false);
        }
    }
    hand_over(b, j, Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)));
}

/// What's on the floor of a room, from `lo` to `hi` in its own metres, that nobody's picked up. `rest`
/// is what stands there already.
pub fn strewn(b: &mut Builder, at: &dyn Fn(Vec3) -> Vec3, yaw: f32, (lo, hi): (Vec2, Vec2), rest: &[(Vec2, Vec2)], trade: Trade) {
    // Paper, packets, tins, glass, plaster and grit (tools/make_litter.py).
    const BITS: [usize; 14] = [13, 13, 14, 14, 15, 6, 5, 7, 12, 10, 11, 6, 15, 13];
    if b.shell {
        return;
    }
    let mut d = dice(at(Vec3::ZERO), 0x57e4);
    let size = hi - lo;
    let taken = |p: Vec2, r: f32| rest.iter().any(|(a, b)| p.x + r > a.x && p.x - r < b.x && p.y + r > a.y && p.y - r < b.y);
    let area = size.x * size.y;
    for n in 0..(area / 3.4) as usize {
        let p = lo + size * Vec2::new(d.random(), d.random());
        let across = d.random_range(0.6..1.25);
        // (It lies under things quite happily, but not through a wall.)
        let p = p.clamp(lo + across * 0.5, (hi - across * 0.5).max(lo + across * 0.5));
        b.litter(at(Vec3::new(p.x, 0.004 + 0.0011 * (n % 7) as f32, p.y)), yaw + d.random_range(0..4) as f32 * FRAC_PI_2, across, BITS[d.random_range(0..BITS.len())], false);
    }
    // And along the foot of the walls, where it all ends up.
    for (from, along, len, turn) in [(lo, Vec2::X, size.x, 0.0), (Vec2::new(hi.x, lo.y), Vec2::Y, size.y, -FRAC_PI_2), (hi, Vec2::NEG_X, size.x, PI), (Vec2::new(lo.x, hi.y), Vec2::NEG_Y, size.y, FRAC_PI_2)] {
        let mut s = d.random_range(0.2..1.2);
        while s < len - 1.3 {
            let across = d.random_range(0.8..1.3);
            let inward = Vec2::new(-along.y, along.x);
            let p = from + along * (s + across * 0.5) + inward * across * 0.25;
            b.litter(at(Vec3::new(p.x, 0.012, p.y)), yaw + turn + PI, across, [5, 6, 7, 6][d.random_range(0..4)], false);
            s += across + d.random_range(0.6..2.4);
        }
    }
    let mut j = Joiner::default();
    let sells = trade.sells();
    let many = match trade {
        Trade::Home => 3,
        _ => (area / 5.0) as usize,
    };
    for _ in 0..many {
        let p = lo + 0.25 + (size - 0.5) * Vec2::new(d.random(), d.random());
        let it = sells[d.random_range(0..sells.len())];
        if taken(p, 0.12) {
            continue;
        }
        // Things fall in twos and threes.
        for k in 0..d.random_range(1..4) {
            let q = p + Vec2::from_angle(d.random_range(0.0..TAU)) * 0.2 * k as f32;
            if !taken(q, 0.1) && q.cmpgt(lo + 0.2).all() && q.cmplt(hi - 0.2).all() {
                it.dropped(&mut j, Vec3::new(q.x, 0.002, q.y), d.random_range(0.0..TAU));
            }
        }
    }
    // Empty cartons, trodden flat.
    for _ in 0..if trade == Trade::Home { 1 } else { 1 + (area / 22.0) as usize } {
        let p = lo + 0.5 + (size - 1.0) * Vec2::new(d.random(), d.random());
        if !taken(p, 0.3) {
            let way = Quat::from_rotation_y(d.random_range(0.0..TAU));
            let half = Vec2::new(d.random_range(0.2..0.34), d.random_range(0.16..0.26));
            j.face(Vec3::new(p.x, 0.015, p.y), way * Vec3::X * half.x, way * Quat::from_rotation_x(-0.02) * Vec3::NEG_Z * half.y, plain(BOARD).all(), false);
            j.face(Vec3::new(p.x, 0.034, p.y) + way * Vec3::X * half.x * 1.35, way * Quat::from_rotation_z(0.10) * Vec3::X * half.x * 0.35, way * Vec3::NEG_Z * half.y, plain(BOARD).all(), false);
        }
    }
    hand_over(b, j, Transform::from_translation(at(Vec3::ZERO)).with_rotation(Quat::from_rotation_y(yaw)));
}

/// Posters high on a shop's walls, over the shelves: `walls` are places against one and the way
/// each looks, in the room's own metres.
pub fn posters(b: &mut Builder, at: &dyn Fn(Vec3) -> Vec3, yaw: f32, walls: &[(Vec3, f32)], trade: Trade) {
    let mine = trade.posters();
    if b.shell || mine.is_empty() {
        return;
    }
    let mut d = dice(at(Vec3::ZERO), 0x9057);
    let mut j = Joiner::default();
    for (n, (p, looks)) in walls.iter().enumerate() {
        if d.random_bool(0.25) {
            continue;
        }
        let which = mine[(n + d.random_range(0..2)) % mine.len()] as f32 * 256.0;
        let turn = Quat::from_rotation_y(*looks) * Quat::from_rotation_z(d.random_range(-0.03..0.03));
        j.face(*p, turn * Vec3::X * 0.22, turn * Vec3::Y * 0.33, Rect::new(which + 3.0, 1539.0, which + 253.0, 1917.0), false);
    }
    hand_over(b, j, Transform::from_translation(at(Vec3::ZERO)).with_rotation(Quat::from_rotation_y(yaw)));
}

fn hand_over(b: &mut Builder, j: Joiner, base: Transform) {
    if j.tris() > 0 {
        let mat = b.kit.stores.clone();
        b.piece(&j.mesh(), base, mat, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shop_sells_what_it_says_over_the_door() {
        assert_eq!(Trade::of(&["milk", "tomatoes", "beans", "sardines", "box"]), Trade::Grocer);
        assert_eq!(Trade::of(&["medbox", "medbox", "milk", "crate"]), Trade::Chemist);
        assert_eq!(Trade::of(&["toolbox", "jerrycan", "crate", "box"]), Trade::Motor);
        assert_eq!(Trade::of(&["box", "medbox", "beans", "tomatoes"]), Trade::Home);
    }

    #[test]
    fn a_board_holds_what_fits_and_not_too_much() {
        for trade in [Trade::Grocer, Trade::Chemist, Trade::Motor, Trade::Home] {
            for n in 0..40 {
                let mut j = Joiner::default();
                board(&mut j, 1.0, (0.97, 0.45, 0.42), &trade.sells(), 0.8, &mut StdRng::seed_from_u64(n));
                assert!((20..4000).contains(&j.tris()), "{trade:?}: {}", j.tris());
                let m = j.mesh();
                for p in m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap() {
                    assert!(p[0].abs() < 0.56 && p[1] > 0.99 && p[1] < 1.42 && p[2].abs() < 0.26, "{trade:?} {p:?}");
                }
            }
        }
    }
}
