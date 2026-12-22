//! The gun in your hands as a weight on springs. Nothing here is a recorded animation: turning,
//! walking, stopping, landing, firing and walls all push on the same few springs (spring.rs), and
//! where they've got to is where the gun is, on screen and for the bullets.
//!
//! * `swing`: the muzzle trails behind a turn and swings after it.
//! * `sway`: breathing and tired arms.
//! * `climb`, `push`, `roll`: recoil. The butt drives back into your shoulder, the muzzle climbs
//!   round it, and both settle on their own. (The view's own climb is in player.rs.)
//! * `carry`: the gun's weight lagging behind your body, jolted by every step.
//! * `wall`: how far something in front is pushing the barrel back.
//! * `aim`: from the hip to the sights, as fast as the gun's ergonomics allow.

use crate::spring::Spring;
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Rig {
    /// Angles (left, up), radians.
    pub swing: Spring<Vec2>,
    pub sway: Spring<Vec2>,
    pub climb: Spring<Vec2>,
    /// Metres (right, up, back).
    pub push: Spring<Vec3>,
    pub carry: Spring<Vec3>,
    /// Tipping over to the left, radians.
    pub roll: Spring<f32>,
    /// Metres.
    pub wall: Spring<f32>,
    /// 0 at the hip, 1 on the sights.
    pub aim: Spring<f32>,
    aiming: bool,
    stride: i64,
}

/// How far the barrel is drawn straight back, sights still up, before it has to be tipped away.
pub const TUCK: f32 = 0.14;

/// What your body is doing to the gun this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    /// Turned this frame (left, up), radians.
    pub turned: Vec2,
    /// Change of speed this frame as you face it (right, up, back), m/s.
    pub jolt: Vec3,
    /// The stride you're on (counts up), and how hard you're treading, 0 to 1 or so.
    pub stride: i64,
    pub tread: f32,
    /// Where breathing and shaking would have the muzzle.
    pub drift: Vec2,
    /// Metres of barrel with no room for them.
    pub short: f32,
    pub aiming: bool,
}

/// What a gun is like to hold.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    /// Ergonomics as it is this moment, 0 to 100.
    pub ergo: f32,
    pub heft: f32,
    pub handgun: bool,
}

/// Seconds to bring the sights up, for an ergonomics score.
pub fn sights_up(ergo: f32) -> f32 {
    0.52 - 0.0041 * ergo.clamp(0.0, 100.0)
}

/// How ponderous a gun is to swing about: 1 is a full rifle.
pub fn heft(ergo: f32) -> f32 {
    1.6 - 0.0125 * ergo.clamp(0.0, 100.0)
}

impl Rig {
    /// How far a wall has the muzzle tipped out of the way, 0 to 1.
    pub fn tipped(&self) -> f32 {
        ((self.wall.x - TUCK) / 0.22).clamp(0.0, 1.0)
    }

    /// How far back the barrel is drawn, metres.
    pub fn tucked(&self) -> f32 {
        self.wall.x.clamp(0.0, TUCK)
    }

    /// Where the gun points, relative to your eyes.
    pub fn point(&self) -> Vec2 {
        self.swing.x + self.sway.x + self.climb.x
    }

    pub fn step(&mut self, m: &Motion, h: &Hold, dt: f32) {
        let ads = self.aim.x.clamp(0.0, 1.0);
        let slow = h.heft.clamp(0.4, 1.4);
        // Turning: the gun stays behind for a moment, more of it the heavier it is.
        self.swing.x -= m.turned * 0.2 * slow * (1.0 - 0.55 * ads);
        self.swing.x = self.swing.x.clamp_length_max(0.05 * (1.0 - 0.6 * ads));
        self.swing.step(Vec2::ZERO, (1.1 + 0.022 * h.ergo) * (1.0 + 0.3 * ads), 0.62, dt);
        self.carry.shove(Vec3::new(m.turned.x * 0.35, -m.turned.y * 0.3, 0.0) * slow * (1.0 - 0.8 * ads));
        self.roll.shove(m.turned.x * 1.1 * slow * (1.0 - 0.7 * ads));
        // Your body speeding up, stopping and landing.
        self.carry.shove(-m.jolt * Vec3::new(0.055, 0.1, 0.055) * slow * (1.0 - 0.6 * ads));
        self.roll.shove(m.jolt.x * 0.12 * slow * (1.0 - 0.6 * ads));
        // Each foot going down.
        if m.stride != self.stride {
            self.stride = m.stride;
            let side = if m.stride.rem_euclid(2) == 0 { 1.0 } else { -1.0 };
            let k = m.tread * (1.0 - 0.85 * ads);
            self.carry.shove(Vec3::new(0.12 * side, -0.24, 0.05) * k);
            self.roll.shove(0.22 * side * k);
            self.swing.shove(Vec2::new(0.03 * side, -0.05) * m.tread * slow);
        }
        self.carry.step(Vec3::ZERO, 2.3 / slow.sqrt(), 0.5, dt);
        self.carry.x = self.carry.x.clamp_length_max(0.05);
        self.roll.step(0.0, 2.1 / slow.sqrt(), 0.5, dt);
        self.roll.x = self.roll.x.clamp(-0.22, 0.22);
        self.sway.step(m.drift, 1.9, 0.75, dt);
        // Recoil settling.
        self.push.step(Vec3::ZERO, 5.2, 0.55, dt);
        self.climb.step(Vec2::ZERO, if h.handgun { 4.2 } else { 5.4 }, 0.58, dt);
        self.wall.step(m.short.clamp(0.0, 0.5), 4.6, 0.95, dt);
        // Up to the eye, and back down a bit quicker. A clumsy gun rocks as it arrives.
        if m.aiming != self.aiming {
            self.aiming = m.aiming;
            self.swing.knock(Vec2::new(0.25, if m.aiming { -1.0 } else { 0.6 }) * 0.014 * (1.0 - h.ergo / 115.0), 2.0, 0.6);
        }
        let secs = sights_up(h.ergo) * if m.aiming { 1.0 } else { 0.7 };
        // (A spring that doesn't overshoot is nine tenths of the way after 3.89 / its rate.)
        self.aim.step(if m.aiming { 1.0 } else { 0.0 }, 3.89 / (std::f32::consts::TAU * secs), 1.0, dt);
        self.aim.x = self.aim.x.clamp(0.0, 1.0);
    }

    /// A shot: the butt into your shoulder, the muzzle up and to one side. `back` is metres and
    /// `up` and `aside` radians, all at their peak. `twist` is -1 to 1.
    pub fn kick(&mut self, back: f32, up: f32, aside: f32, twist: f32, h: &Hold) {
        self.push.knock(Vec3::new(aside * 0.2, back * 0.12, back), 5.2, 0.55);
        self.climb.knock(Vec2::new(aside, up), if h.handgun { 4.2 } else { 5.4 }, 0.58);
        self.roll.knock(twist * up * 0.8, 2.1, 0.5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIFLE: Hold = Hold { ergo: 50.0, heft: 0.975, handgun: false };
    const PISTOL: Hold = Hold { ergo: 86.0, heft: 0.525, handgun: true };

    fn run(r: &mut Rig, h: &Hold, m: Motion, secs: f32) {
        for _ in 0..(secs / 0.01) as usize {
            r.step(&m, h, 0.01);
        }
    }

    #[test]
    fn sights_come_up_in_the_time_the_ergonomics_say() {
        for h in [RIFLE, PISTOL] {
            let mut r = Rig::default();
            run(&mut r, &h, Motion { aiming: true, ..default() }, sights_up(h.ergo));
            assert!((0.86..0.95).contains(&r.aim.x), "{:?} is {} of the way", h, r.aim.x);
            run(&mut r, &h, Motion { aiming: true, ..default() }, 1.0);
            assert!(r.aim.x > 0.999);
        }
        assert!(sights_up(86.0) < 0.6 * sights_up(38.0));
    }

    #[test]
    fn a_turn_leaves_the_muzzle_behind_and_a_heavy_gun_further() {
        let lag = |h: &Hold| {
            let mut r = Rig::default();
            let mut most = 0.0f32;
            for _ in 0..12 {
                r.step(&Motion { turned: Vec2::new(0.02, 0.0), ..default() }, h, 0.016);
                most = most.min(r.swing.x.x);
            }
            most
        };
        assert!(lag(&RIFLE) < lag(&PISTOL) && lag(&PISTOL) < -0.002);
    }

    #[test]
    fn recoil_goes_back_and_up_and_settles() {
        let mut r = Rig::default();
        r.kick(0.022, 0.02, 0.004, 0.3, &RIFLE);
        let (mut back, mut up) = (0.0f32, 0.0f32);
        for _ in 0..10 {
            r.step(&Motion::default(), &RIFLE, 0.01);
            back = back.max(r.push.x.z);
            up = up.max(r.climb.x.y);
        }
        assert!((back - 0.022).abs() < 0.002 && (up - 0.02).abs() < 0.002, "{back} {up}");
        // Mostly back on by the next round at 600 a minute, and still by half a second.
        assert!(r.climb.x.y.abs() < 0.25 * up);
        run(&mut r, &RIFLE, Motion::default(), 0.4);
        assert!(r.climb.x.length() < 1e-3 && r.push.x.length() < 1e-3);
    }

    #[test]
    fn a_wall_draws_the_barrel_back_before_it_tips_it() {
        let mut r = Rig::default();
        run(&mut r, &RIFLE, Motion { short: 0.1, ..default() }, 1.0);
        assert!((r.tucked() - 0.1).abs() < 0.01 && r.tipped() == 0.0);
        run(&mut r, &RIFLE, Motion { short: 0.4, ..default() }, 1.0);
        assert!((r.tucked() - TUCK).abs() < 1e-3 && r.tipped() > 0.95);
        run(&mut r, &RIFLE, Motion::default(), 1.0);
        assert!(r.wall.x.abs() < 1e-3);
    }

    #[test]
    fn nothing_flies_off_however_hard_you_shake_it() {
        let mut r = Rig::default();
        for i in 0..600 {
            let s = if i % 7 < 3 { 1.0 } else { -1.0 };
            let m = Motion { turned: Vec2::splat(0.4 * s), jolt: Vec3::splat(4.0 * s), stride: i, tread: 1.4, ..default() };
            r.step(&m, &RIFLE, if i % 5 == 0 { 0.05 } else { 0.004 });
            assert!(r.point().length() < 0.12 && r.carry.x.length() < 0.051 && r.roll.x.abs() < 0.23);
        }
    }
}
