//! The small things your hands do with a gun between the things that matter. Nobody holds a rifle
//! up at the ready for an hour: with nothing going on it comes down and in, you shift your grip,
//! hitch it up on your shoulder, turn it to see that it's shut. A thumb goes to the selector, a
//! hand to the sights, a finger to the lamp. And a bullet that hits you goes through your arms.
//!
//! None of it is ever in your way: aiming, firing or running puts an end to it at once.

use crate::{
    gun_anim::{ramp, sideways, Doing},
    health::Part,
    player::Player,
    weapons::{HandKind, Hands},
    UiMode,
};
use bevy::prelude::*;
use std::{f32::consts::PI, sync::Mutex};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Aside {
    /// A thumb pushing the selector over.
    Mode,
    /// The lamp or the laser, by the front hand.
    Lamp,
    /// Turning the sights up or down.
    Sights,
    /// Letting go with the front hand and taking hold again.
    Grip,
    /// Hitching the butt up into your shoulder.
    Hitch,
    /// Turning the gun over to look at its right side.
    Glance,
}

impl Aside {
    pub const ALL: [Aside; 6] = [Aside::Mode, Aside::Lamp, Aside::Sights, Aside::Grip, Aside::Hitch, Aside::Glance];

    fn secs(self) -> f32 {
        match self {
            Aside::Mode => 0.46,
            Aside::Lamp => 0.38,
            Aside::Sights => 0.85,
            Aside::Grip => 1.15,
            Aside::Hitch => 1.25,
            Aside::Glance => 2.3,
        }
    }

    /// Something you meant to do, and not just fidgeting.
    fn meant(self) -> bool {
        matches!(self, Aside::Mode | Aside::Lamp | Aside::Sights)
    }

    /// What it does to the gun and your hands, `u` of the way through.
    fn small(self, u: f32, pistol: bool) -> Small {
        let hill = |a: f32, b: f32, c: f32, d: f32| ramp(u, a, b) * (1.0 - ramp(u, c, d));
        let mut s = Small::default();
        match self {
            Aside::Mode => {
                // The gun rolls out from under the thumb, and rocks back as it clicks over.
                let (k, click) = (hill(0.0, 0.32, 0.55, 1.0), hill(0.34, 0.46, 0.48, 0.72));
                s.lift = Vec3::new(-0.006, 0.010, 0.006) * k;
                s.tip = Vec3::new(0.045, 0.05, 0.13) * k + Vec3::new(-0.02, 0.0, -0.05) * click;
                s.right = Vec3::new(-0.003, 0.010, -0.004) * k + Vec3::new(0.0, -0.004, -0.007) * click;
                s.right_turn = Quat::from_euler(EulerRot::XYZ, 0.0, 0.06 * k, 0.10 * k - 0.07 * click);
            }
            Aside::Lamp => {
                let k = hill(0.0, 0.40, 0.55, 1.0);
                s.tip = Vec3::new(-0.022, 0.018, 0.035) * k;
                s.left = Vec3::new(0.004, 0.007, -0.016) * k;
            }
            Aside::Sights => {
                // Off the front, back to the side of the sight with your elbow low, and two clicks of it.
                let k = hill(0.0, 0.34, 0.70, 1.0);
                let turn = (u * 17.0).sin() * hill(0.34, 0.40, 0.62, 0.70);
                s.lift = Vec3::new(-0.020, 0.030, -0.030) * k;
                s.tip = Vec3::new(0.12, -0.10, -0.22) * k;
                s.reach = k;
                s.at = if pistol { Vec3::new(-0.020, 0.030, 0.0) } else { Vec3::new(-0.034, 0.040, -0.070) } + Vec3::new(0.0, 0.004, 0.0) * turn;
                s.turn = sideways() * Quat::from_rotation_x(0.16 * turn);
            }
            Aside::Grip => {
                let k = hill(0.0, 0.30, 0.42, 0.72);
                let slide = hill(0.22, 0.46, 0.60, 1.0);
                let by = if pistol { 0.55 } else { 1.0 };
                s.left = (Vec3::new(-0.012, -0.026, 0.004) * k + Vec3::new(0.0, 0.0, 0.020) * slide) * by;
                s.left_turn = Quat::from_euler(EulerRot::XYZ, 0.10 * k * by, 0.0, -0.16 * k * by);
                // The other arm has all of it for a moment.
                s.tip = Vec3::new(-0.030, 0.012, -0.02) * k;
                s.lift = Vec3::new(0.0, -0.006, 0.0) * k;
            }
            Aside::Hitch => {
                let up = hill(0.08, 0.38, 0.46, 0.80);
                let down = hill(0.0, 0.12, 0.14, 0.34) + 0.6 * hill(0.50, 0.70, 0.76, 1.0);
                s.lift = Vec3::new(0.006, 0.019, 0.014) * up + Vec3::new(0.0, -0.009, 0.004) * down;
                s.tip = Vec3::new(-0.045, -0.015, 0.05) * up + Vec3::new(0.02, 0.0, -0.02) * down;
            }
            Aside::Glance => {
                let k = hill(0.0, 0.26, 0.70, 1.0);
                let more = (u * PI).sin();
                s.lift = Vec3::new(-0.030, 0.030, 0.012) * k;
                s.tip = Vec3::new(0.10, 0.18 + 0.05 * more, 0.42 + 0.08 * more) * k;
            }
        }
        s
    }
}

/// A small thing's share in where the gun and your hands are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Small {
    /// The gun: moved, and turned about X, Y and Z.
    pub lift: Vec3,
    pub tip: Vec3,
    /// The left hand: moved about its own place on the gun, or away to somewhere next to the grip.
    pub left: Vec3,
    pub left_turn: Quat,
    pub reach: f32,
    pub at: Vec3,
    pub turn: Quat,
    /// The right hand on the grip.
    pub right: Vec3,
    pub right_turn: Quat,
}

impl Default for Small {
    fn default() -> Self {
        Self { lift: Vec3::ZERO, tip: Vec3::ZERO, left: Vec3::ZERO, left_turn: Quat::IDENTITY, reach: 0.0, at: Vec3::ZERO, turn: Quat::IDENTITY, right: Vec3::ZERO, right_turn: Quat::IDENTITY }
    }
}

impl Small {
    /// Only so much of it.
    fn of(mut self, k: f32) -> Self {
        for v in [&mut self.lift, &mut self.tip, &mut self.left, &mut self.right] {
            *v *= k;
        }
        self.reach *= k;
        self.left_turn = Quat::IDENTITY.slerp(self.left_turn, k);
        self.right_turn = Quat::IDENTITY.slerp(self.right_turn, k);
        self
    }

    /// The gun's own part in it.
    pub fn held(&self, t: &mut Transform) {
        t.translation += self.lift;
        t.rotation *= Quat::from_euler(EulerRot::XYZ, self.tip.x, self.tip.y, self.tip.z);
    }
}

/// Carried easy: lower, closer in and pointing at the ground ahead.
fn eased(easy: f32, pistol: bool) -> (Vec3, Vec3) {
    let (lift, tip) = if pistol { (Vec3::new(-0.016, -0.014, 0.024), Vec3::new(-0.10, 0.07, 0.04)) } else { (Vec3::new(-0.024, -0.020, 0.014), Vec3::new(-0.085, 0.15, 0.08)) };
    (lift * easy, tip * easy)
}

/// How long nothing has to happen before the gun comes down, seconds.
const CALM: f32 = 5.0;

#[derive(Resource, Default)]
struct Asides {
    now: Option<(Aside, f32)>,
    /// How much of `now` there is to see: it goes quickly when you want the gun.
    share: f32,
    /// How far down the gun is carried, 0 to 1.
    easy: f32,
    /// Seconds without anything happening, and how many more till the next fidget.
    calm: f32,
    wait: f32,
    turns: u32,
    /// What the gun was set to, to notice you changing it.
    was: Option<(HandKind, bool, bool, usize)>,
}

/// For looking at one of them held still (devview.rs): which, how far through, and how far the gun's
/// been let down.
pub static HELD: Mutex<Option<(Option<(Aside, f32)>, f32)>> = Mutex::new(None);

pub fn named(name: &str) -> Option<Aside> {
    Aside::ALL.into_iter().find(|a| format!("{a:?}").eq_ignore_ascii_case(name))
}

/// A number from 0 to 1 that nobody could guess, the same every time for the same `n`.
fn chance(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    (x % 10_007) as f32 / 10_007.0
}

fn fidget(time: Res<Time>, mode: Res<UiMode>, mouse: Res<ButtonInput<MouseButton>>, bench: Res<crate::bench::Bench>, players: Query<&Player>, mut hands: ResMut<Hands>, mut a: ResMut<Asides>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let dt = time.delta_secs().min(0.05);
    let Ok(p) = players.single() else { return };
    let h = &mut *hands;
    let gun = h.kind.is_gun();
    let set = (h.kind, h.auto, h.light, h.zero);
    let before = a.was.replace(set);
    if let Some(b) = before.filter(|b| gun && b.0 == h.kind) {
        let did = if b.1 != set.1 { Some(Aside::Mode) } else if b.2 != set.2 { Some(Aside::Lamp) } else if b.3 != set.3 { Some(Aside::Sights) } else { None };
        if let Some(did) = did {
            a.now = Some((did, 0.0));
        }
    }
    let idle = crate::gun_anim::doing(h).0 == Doing::Nothing;
    // Hands free for it, and nothing better to do.
    let free = gun && idle && *mode == UiMode::Play && !bench.open && h.inspect.is_none() && h.raise >= 1.0 && h.busy < 0.1 && h.run < 0.15 && h.blind.length() < 0.05 && !h.jam && h.away.is_none() && p.since_shot > 1.3;
    let calm = free && !h.aiming && h.ads < 0.05 && h.wall < 0.1 && p.pinned < 0.05 && p.dazed < 0.1 && p.grounded && !mouse.pressed(MouseButton::Left);
    a.calm = if calm { a.calm + dt } else { 0.0 };
    // Down slowly, up at once.
    let down = a.calm > CALM && p.prone < 0.2;
    let to = if down { 1.0 } else { 0.0 };
    a.easy += (to - a.easy) * (1.0 - (-dt * if down { 1.7 } else { 15.0 }).exp());
    if a.easy < 0.001 {
        a.easy = 0.0;
    }
    if !calm || a.now.is_some() {
        a.wait = a.wait.max(4.0);
    } else {
        a.wait -= dt;
        if a.wait <= 0.0 && a.calm > 2.5 {
            a.turns += 1;
            let r = chance(a.turns.wrapping_add((time.elapsed_secs() * 60.0) as u32));
            let still = p.moving < 0.4;
            a.now = Some((if r < 0.42 { Aside::Grip } else if r < 0.80 || !still { Aside::Hitch } else { Aside::Glance }, 0.0));
            a.wait = 8.0 + 13.0 * chance(a.turns * 7 + 3);
        }
    }
    let mut small = Small::default();
    if let Some((what, t)) = a.now {
        // The sights are turned with the gun down. With your eye to them, all there is to see is a nudge.
        let wanted = free && if what == Aside::Sights { h.ads < 0.05 && !h.aiming } else if what.meant() { true } else { calm };
        a.share += (wanted as u8 as f32 - a.share) * (1.0 - (-dt * if wanted { 30.0 } else { 16.0 }).exp());
        let next = t + dt;
        let secs = what.secs();
        // A hand or a sling makes a sound, and the gun gives a little as it's taken hold of.
        let passes = |at: f32| t < at * secs && next >= at * secs;
        if wanted {
            let knock = match what {
                Aside::Grip => Some((0.70, Vec3::new(0.01, 0.05, -0.03), 0.16)),
                Aside::Hitch => Some((0.44, Vec3::new(0.0, -0.04, 0.05), -0.18)),
                Aside::Mode => Some((0.44, Vec3::new(0.0, 0.0, -0.012), 0.10)),
                _ => None,
            };
            if let Some((_, shove, roll)) = knock.filter(|k| passes(k.0)) {
                h.rig.carry.shove(shove);
                h.rig.roll.shove(roll);
            }
            if what == Aside::Mode && passes(0.42) || what == Aside::Sights && (passes(0.44) || passes(0.60)) {
                sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Click, at: None });
            }
        }
        small = what.small((next / secs).min(1.0), h.kind.is_handgun()).of(a.share * if what.meant() { 1.0 - 0.75 * h.ads } else { 1.0 });
        a.now = (next < secs && (wanted || a.share > 0.02)).then_some((what, next));
    } else {
        a.share = 0.0;
    }
    let mut easy = a.easy;
    if let Some((what, e)) = *HELD.lock().unwrap() {
        small = what.map_or(Small::default(), |(w, u)| w.small(u, h.kind.is_handgun()));
        easy = e;
    }
    let (lift, tip) = eased(easy, h.kind.is_handgun());
    small.lift += lift;
    small.tip += tip;
    h.small = small;
}

/// A bullet that hits you knocks the gun about: an arm worst of all, and to the side it's on.
fn struck(mut hits: MessageReader<crate::player::Damage>, mut hands: ResMut<Hands>) {
    for d in hits.read() {
        let k = (d.amount / 45.0).clamp(0.15, 1.3);
        let (side, arm) = match d.part {
            Part::LeftArm => (1.0, 1.8),
            Part::RightArm => (-1.0, 1.8),
            Part::LeftLeg | Part::RightLeg => (0.4, 0.6),
            _ => (if d.amount as i32 % 2 == 0 { 0.6 } else { -0.6 }, 1.0),
        };
        hands.rig.carry.shove(Vec3::new(0.22 * side, -0.42, 0.34) * k * arm);
        hands.rig.roll.shove(1.5 * side * k * arm);
        hands.rig.swing.shove(Vec2::new(-0.22 * side, -0.30) * k * arm);
    }
}

pub struct AsidesPlugin;

impl Plugin for AsidesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Asides>().add_systems(Update, (struck, fidget).chain().after(crate::weapons::aim_and_fire).before(crate::weapons::animate_view_model));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They start from nothing, end in nothing, and nothing jumps on the way.
    #[test]
    fn small_things_begin_and_end_where_the_gun_is_held() {
        for a in Aside::ALL {
            for pistol in [false, true] {
                let at = |i: i32| a.small(i as f32 / 500.0, pistol);
                for s in [at(0), at(500)] {
                    assert!(s.lift.length() < 1e-3 && s.tip.length() < 1e-3 && s.left.length() < 1e-3 && s.right.length() < 1e-3 && s.reach < 1e-3, "{a:?} leaves {s:?}");
                }
                let step = a.secs() / 500.0;
                for i in 0..500 {
                    let (x, y) = (at(i), at(i + 1));
                    // (Metres and radians a second.)
                    assert!((y.lift - x.lift).length() < 0.6 * step, "{a:?}: the gun jumps at {i}");
                    assert!((y.tip - x.tip).length() < 4.0 * step, "{a:?}: the gun spins at {i}");
                    assert!((y.left - x.left).length() < 0.5 * step && (y.reach - x.reach).abs() < 12.0 * step, "{a:?}: the hand jumps at {i}");
                }
            }
        }
    }

    #[test]
    fn half_of_one_is_half_of_it() {
        let s = Aside::Glance.small(0.5, false);
        let h = s.of(0.5);
        assert!((h.tip * 2.0 - s.tip).length() < 1e-5 && s.of(0.0) == Small { turn: s.turn, at: s.at, ..default() });
    }
}
