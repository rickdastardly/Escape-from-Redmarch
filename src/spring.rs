//! Damped springs. Everything on you that has weight (the gun, your knees, your head as you lean)
//! hangs on one of these instead of a fixed animation: shove it and it swings, overshoots and
//! settles, the same whatever the frame rate, because each step is worked out exactly.

use std::{
    f32::consts::TAU,
    ops::{Add, Mul, Sub},
};

/// Something sprung: where it is, and how fast it's moving.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring<T> {
    pub x: T,
    pub v: T,
}

impl<T: Copy + Add<Output = T> + Sub<Output = T> + Mul<f32, Output = T>> Spring<T> {
    #[cfg(test)]
    pub fn at(x: T) -> Self {
        Self { x, v: x - x }
    }

    /// `dt` seconds on, pulled towards `to`. `hz` is how quickly it would swing left to itself;
    /// `damping` is 1 to arrive without overshooting, less to bounce.
    pub fn step(&mut self, to: T, hz: f32, damping: f32, dt: f32) {
        let [a, b, c, d] = carry(hz * TAU, damping, dt);
        let off = self.x - to;
        self.x = to + off * a + self.v * b;
        self.v = off * c + self.v * d;
    }

    /// A knock: a change of speed.
    pub fn shove(&mut self, v: T) {
        self.v = self.v + v;
    }

    /// A knock that carries it about `far` before it turns back, on a spring this stiff.
    pub fn knock(&mut self, far: T, hz: f32, damping: f32) {
        self.shove(far * (1.0 / reach(hz * TAU, damping)));
    }
}

/// What a door did in the last moment.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Swung {
    Still,
    Moving,
    /// It just met its frame.
    Shut,
}

impl Spring<f32> {
    /// A door on its hinges, open by `x`: it takes a moment to get going, carries a little past
    /// where it stops, and shuts against its frame with a knock instead of creeping up to it.
    pub fn swing(&mut self, to: f32, hz: f32, dt: f32) -> Swung {
        let open = to > 0.0;
        if (open && (self.x - to).abs() < 0.002 && self.v.abs() < 0.01) || (!open && self.x <= 0.0 && self.v.abs() < 0.05) {
            let still = self.x == to.max(0.0) && self.v == 0.0;
            (self.x, self.v) = (to.max(0.0), 0.0);
            return if still { Swung::Still } else { Swung::Moving };
        }
        // (Pushed as if to go a little way into the frame.)
        self.step(if open { to } else { -0.16 }, hz, if open { 0.80 } else { 1.0 }, dt);
        if self.x > 0.0 {
            return Swung::Moving;
        }
        let hard = self.v < -0.25;
        (self.x, self.v) = (0.0, if hard { self.v * -0.10 } else { 0.0 });
        if hard { Swung::Shut } else { Swung::Moving }
    }
}

/// What takes (offset, speed) `dt` seconds on: offset' = a*offset + b*speed, speed' = c*offset + d*speed.
fn carry(w: f32, z: f32, dt: f32) -> [f32; 4] {
    if z < 0.999 {
        let wd = w * (1.0 - z * z).sqrt();
        let e = (-z * w * dt).exp();
        let (s, c) = (wd * dt).sin_cos();
        let k = z * w / wd;
        [e * (c + k * s), e * s / wd, -e * s * w * w / wd, e * (c - k * s)]
    } else {
        let e = (-w * dt).exp();
        [e * (1.0 + w * dt), e * dt, -e * w * w * dt, e * (1.0 - w * dt)]
    }
}

/// How far a knock of speed 1 carries it from rest.
fn reach(w: f32, z: f32) -> f32 {
    let t = if z < 0.999 {
        let k = (1.0 - z * z).sqrt();
        (k / z.max(1e-3)).atan() / (w * k)
    } else {
        1.0 / w
    };
    carry(w, z, t)[1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::*;

    #[test]
    fn a_spring_goes_the_same_way_at_any_frame_rate() {
        for z in [0.3, 0.7, 1.0] {
            let run = |fps: f32| {
                let mut s = Spring { x: 1.0f32, v: -3.0 };
                for _ in 0..(fps as usize) {
                    s.step(0.2, 1.3, z, 1.0 / fps);
                }
                s
            };
            let (slow, fast) = (run(20.0), run(240.0));
            assert!((slow.x - fast.x).abs() < 1e-3 && (slow.v - fast.v).abs() < 1e-2, "{slow:?} {fast:?}");
        }
    }

    #[test]
    fn a_damped_spring_settles_and_a_bouncy_one_overshoots() {
        let (mut stiff, mut loose) = (Spring::at(0.0f32), Spring::at(0.0f32));
        let (mut most_stiff, mut most_loose) = (0.0f32, 0.0f32);
        for _ in 0..400 {
            stiff.step(1.0, 2.0, 1.0, 0.01);
            loose.step(1.0, 2.0, 0.4, 0.01);
            most_stiff = most_stiff.max(stiff.x);
            most_loose = most_loose.max(loose.x);
        }
        assert!(most_stiff <= 1.0001 && most_loose > 1.15);
        assert!((stiff.x - 1.0).abs() < 1e-3 && (loose.x - 1.0).abs() < 1e-2);
    }

    #[test]
    fn doors_open_shut_and_stop() {
        for fps in [30.0f32, 60.0, 240.0] {
            let (mut d, mut last, mut shuts) = (Spring::at(0.0f32), 0.0, 0);
            for (to, secs) in [(1.6, 1.6), (0.0, 1.6)] {
                for i in 0..(secs * fps) as usize {
                    shuts += (d.swing(to, 0.95, 1.0 / fps) == Swung::Shut) as u32;
                    assert!((d.x - last).abs() < 6.0 / fps && (0.0..1.66).contains(&d.x), "{fps}: from {last} to {}", d.x);
                    if i == 0 {
                        assert!((d.x - last).abs() < 0.05, "it starts from rest");
                    }
                    last = d.x;
                }
                assert!(d.swing(to, 0.95, 1.0 / fps) == Swung::Still && d.x == to, "{fps}: still going at {d:?}");
            }
            assert_eq!(shuts, 1);
        }
    }

    #[test]
    fn a_knock_goes_as_far_as_asked() {
        for z in [0.35, 0.6, 1.0] {
            let mut s = Spring::at(Vec2::ZERO);
            s.knock(Vec2::new(0.05, -0.02), 5.0, z);
            let mut most = 0.0f32;
            for _ in 0..500 {
                s.step(Vec2::ZERO, 5.0, z, 0.001);
                most = most.max(s.x.x);
            }
            assert!((most - 0.05).abs() < 1e-3, "{z}: {most}");
        }
    }
}
