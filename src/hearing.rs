//! What reaches your ears: how a sound fades and dulls with distance, and what a wall, a hill or
//! a room does to it on the way.
//!
//! Everything in the way is counted in brick walls. `between` adds up what the straight line goes
//! through, then tries the ways round (over the top, past either side), because sound bends: a
//! shot from behind a low wall is only softened, one from deep in a shop is a thump. `Path` turns
//! that and the distance into a loudness and a low-pass cutoff for `clips::Knobs`.

use crate::{
    clips::OPEN,
    physics::{ColKind, Collider, Colliders},
    terrain::Terrain,
};
use bevy::prelude::*;

/// Metres a second.
pub const SPEED_OF_SOUND: f32 = 343.0;

/// How a sound arrives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Path {
    pub gain: f32,
    /// What's left of the top end, Hz.
    pub cutoff: f32,
}

/// The sound of something at `at`, heard from `ear`. `near` is the distance at which it has lost
/// half its loudness (6 dB): a footstep's a few metres, a rifle's sixteen or so.
pub fn path(at: Vec3, ear: Vec3, near: f32, walls: f32) -> Path {
    let d = at.distance(ear);
    let m = muffle(walls);
    Path { gain: fade(d, near) * m.gain, cutoff: air(d).min(m.cutoff) }
}

/// Loudness by distance: halving with each doubling once well past `near`.
pub fn fade(d: f32, near: f32) -> f32 {
    near / (near + d.max(0.0))
}

/// What a stretch of air leaves of the top end: a shot across the valley is all boom.
pub fn air(d: f32) -> f32 {
    (OPEN * (-d / 210.0).exp()).max(900.0)
}

/// What `walls` brick walls do: one takes it down 8 dB and leaves 1.4 kHz and below, a second
/// another 6 dB, down to 550 Hz.
pub fn muffle(walls: f32) -> Path {
    let w = walls.max(0.0);
    let (cutoff, db) = if w <= 1.0 { (OPEN * (1_400.0 / OPEN).powf(w), -8.0 * w) } else { (1_400.0 * (550.0f32 / 1_400.0).powf(w - 1.0), -8.0 - 6.0 * (w - 1.0)) };
    Path { gain: 10f32.powf(db.max(-26.0) / 20.0), cutoff: cutoff.max(260.0) }
}

/// How much of a brick wall one thing in the way is worth, where it's `thick` metres through.
fn worth(c: &Collider, thick: f32) -> f32 {
    match c.kind {
        ColKind::Masonry | ColKind::Rampart => 0.55 + 0.45 * (thick / 0.25).min(2.0),
        ColKind::Structure => 0.35 + 0.3 * (thick / 0.15).min(1.5),
        ColKind::Rock | ColKind::Ore => (thick / 0.8).min(1.5),
        // A crate's nothing; a van is something.
        ColKind::Prop => (thick / 1.8).min(0.6),
        ColKind::Tree => 0.05,
    }
}

/// What the straight line from `a` to `b` goes through, or as much as `enough` if it's more than
/// that: past there it makes no odds.
fn straight(a: Vec3, b: Vec3, enough: f32, terrain: &Terrain, colliders: &Colliders) -> f32 {
    let (mut walls, mut trees) = (0.0, 0.0);
    colliders.crossings(a, b, |c, thick| {
        let w = worth(c, thick);
        if c.kind == ColKind::Tree { trees += w } else { walls += w }
        walls < enough
    });
    if walls >= enough {
        return enough;
    }
    // A shoulder of the hill.
    let n = (a.distance(b) / 8.0).ceil().clamp(1.0, 32.0) as i32;
    let deep = (1..n).map(|i| a.lerp(b, i as f32 / n as f32)).map(|p| terrain.height(p.x, p.z) - p.y).fold(0.0, f32::max);
    walls + f32::min(trees, 0.35) + (deep * 0.5).min(1.2)
}

/// More walls than this and there's nothing left to take away (`muffle`'s floor).
const DEAF: f32 = 4.0;

/// How much stands between a sound and an ear, in brick walls.
pub fn between(at: Vec3, ear: Vec3, terrain: &Terrain, colliders: &Colliders) -> f32 {
    let direct = straight(at, ear, DEAF, terrain, colliders);
    let d = at.distance(ear);
    if direct < 0.15 || d < 0.5 {
        return direct;
    }
    // The ways round it: over the top, and past either side, bending near one end or the other.
    let along = (ear - at) / d;
    let side = Vec3::new(-along.z, 0.0, along.x).normalize_or(Vec3::X);
    let mut best = direct;
    for (up, out) in [(2.6, 0.0), (5.5, 0.0), (0.4, 3.0), (0.4, -3.0), (0.6, 6.5), (0.6, -6.5)] {
        for near in [at + along * (d * 0.5).min(5.0), ear - along * (d * 0.5).min(5.0)] {
            let p = near + Vec3::Y * up + side * out;
            let longer = at.distance(p) + p.distance(ear) - d;
            // Bending costs more the sharper it is, and the top end goes first.
            let bend = 0.22 + 0.5 * (1.0 - (-longer / 1.6).exp());
            if bend >= best {
                continue;
            }
            // Only worth finishing while it could still come out better.
            let first = bend + straight(at, p, best - bend, terrain, colliders);
            if first < best {
                best = best.min(first + straight(p, ear, best - first, terrain, colliders));
            }
        }
        if d < 10.0 && best < 0.3 {
            break;
        }
    }
    best
}

/// How shut in a spot is: 0 under the sky, 1 in a room with walls all round.
pub fn indoors(at: Vec3, colliders: &Colliders) -> f32 {
    let at = at + Vec3::Y * 0.1;
    let shut = |k: Option<ColKind>| !matches!(k, Some(ColKind::Tree | ColKind::Prop));
    let roof = [Vec3::ZERO, Vec3::X * 0.8, Vec3::NEG_X * 0.8].iter().filter(|o| colliders.raycast(at + **o, Vec3::Y, 7.0).is_some_and(|h| shut(h.kind))).count();
    if roof == 0 {
        return 0.0;
    }
    let walls = (0..8).filter(|i| colliders.raycast(at, Quat::from_rotation_y(*i as f32 * std::f32::consts::FRAC_PI_4) * Vec3::Z, 11.0).is_some_and(|h| shut(h.kind))).count();
    (roof as f32 / 3.0) * ((walls as f32 - 1.0) / 6.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::Shape;

    fn wall(c: &mut Colliders, n: u32, pos: Vec3, half: Vec3, kind: ColKind) {
        c.add(Collider { entity: Entity::from_raw_u32(n).unwrap(), pos, shape: Shape::Box { half, yaw: 0.0 }, kind, solid: true });
    }

    #[test]
    fn it_fades_and_dulls_with_distance() {
        let db = |g: f32| 20.0 * g.log10();
        assert!((db(fade(16.0, 16.0)) + 6.0).abs() < 0.1);
        // Six dB for each doubling, far enough out.
        assert!((db(fade(400.0, 16.0)) - db(fade(200.0, 16.0)) + 6.0).abs() < 0.4);
        assert!(air(0.0) > 18_000.0 && air(300.0) < 5_000.0 && air(2_000.0) >= 900.0);
        assert!(muffle(0.0).gain > 0.99 && muffle(1.0).cutoff < 1_500.0 && muffle(2.0).cutoff < 600.0);
        let g: Vec<f32> = (0..30).map(|i| muffle(i as f32 * 0.2).gain).collect();
        assert!(g.windows(2).all(|w| w[1] <= w[0]));
    }

    #[test]
    fn a_wall_muffles_less_when_there_is_a_way_round() {
        let t = Terrain::flat();
        let y = t.height(0.0, 0.0) + 1.6;
        let (at, ear) = (Vec3::new(0.0, y, -8.0), Vec3::new(0.0, y, 8.0));
        let mut open = Colliders::default();
        assert!(between(at, ear, &t, &open) < 0.01);
        wall(&mut open, 1, Vec3::new(0.0, y, 0.0), Vec3::new(1.5, 1.6, 0.15), ColKind::Masonry);
        let short = between(at, ear, &t, &open);
        let mut long = Colliders::default();
        wall(&mut long, 1, Vec3::new(0.0, y, 0.0), Vec3::new(40.0, 12.0, 0.15), ColKind::Masonry);
        let tall = between(at, ear, &t, &long);
        assert!(short > 0.15 && short < 0.75, "round a short wall: {short}");
        assert!(tall > 0.9, "through a long one: {tall}");
        assert_eq!(between(at, ear, &t, &long), between(ear, at, &t, &long));
        // A tree's hardly there.
        let mut tree = Colliders::default();
        tree.add(Collider { entity: Entity::from_raw_u32(3).unwrap(), pos: Vec3::new(0.0, y - 1.6, 0.0), shape: Shape::Cyl { r: 0.3, h: 9.0 }, kind: ColKind::Tree, solid: true });
        assert!(between(at, ear, &t, &tree) < 0.1);
    }

    /// A shot fired in a room, heard from outside it: all bass, and quieter than one in the open.
    #[test]
    fn a_room_shuts_sound_in() {
        let t = Terrain::flat();
        let y = t.height(0.0, 0.0);
        let mut c = Colliders::default();
        for (n, (x, z, hx, hz)) in [(0.0, -4.0, 4.0, 0.12), (0.0, 4.0, 4.0, 0.12), (-4.0, 0.0, 0.12, 4.0), (4.0, 0.0, 0.12, 4.0)].into_iter().enumerate() {
            wall(&mut c, n as u32 + 1, Vec3::new(x, y + 1.5, z), Vec3::new(hx, 1.5, hz), ColKind::Masonry);
        }
        wall(&mut c, 9, Vec3::new(0.0, y + 3.1, 0.0), Vec3::new(4.0, 0.1, 4.0), ColKind::Masonry);
        let (inside, outside) = (Vec3::new(0.5, y + 1.6, 0.3), Vec3::new(14.0, y + 1.6, 0.0));
        assert!(indoors(inside, &c) > 0.9 && indoors(outside, &c) < 0.01);
        let walls = between(inside, outside, &t, &c);
        assert!(walls > 0.7, "{walls} walls");
        let (shut, open) = (path(inside, outside, 16.0, walls), path(inside, outside, 16.0, 0.0));
        assert!(shut.cutoff < open.cutoff * 0.2 && shut.gain < open.gain * 0.6, "{shut:?} against {open:?}");
        // And no bother to anyone in there with it.
        assert!(between(inside, Vec3::new(-2.0, y + 1.6, -2.0), &t, &c) < 0.01);
    }
}
