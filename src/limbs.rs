//! How scavs move their bodies. The recorded clips (ai.rs, `animate`) give the running, the walking
//! and the way they stand; this goes over the top of them on every frame, in between the clips and
//! the drawing:
//!
//! * **Feet.** With a rifle up they move in every direction without turning, which no clip does. So
//!   the feet step by themselves: one is planted and stays exactly where it is on the ground while
//!   the other swings to where the body will be. Backwards, sideways, turning on the spot, down on
//!   one knee and back up are all the same few lines.
//! * **Body.** Leans into a move, bends to aim up and down, breathes, hunches under fire, folds
//!   when it's hit.
//! * **Gun.** A weight on springs, as yours is (rig.rs): it trails behind a turn, bounces with each
//!   step, kicks with each shot. Both arms are worked out from where it is, so the hands never
//!   leave it, except to change a magazine, dress a wound or throw something.
//!
//! `solve` is all of it, with no engine in sight, so it can be tested and looked at by itself.

use crate::{
    ai::{HeldGun, Scav},
    campworks::Act,
    health::Part,
    items::LootBox,
    physics::Colliders,
    ragdoll::{Blow, Doll},
    spring::Spring,
    terrain::Terrain,
    weapons::HandKind,
};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const N: usize = 23;
const NONE: usize = usize::MAX;
/// The bones this moves, each with its parent's place in the list. Parents come first.
pub const BONES: [(&str, usize); N] = [
    ("Bip01", NONE),
    ("Bip01 Pelvis", 0),
    ("Bip01 Spine", 1),
    ("Bip01 Spine1", 2),
    ("Bip01 Spine2", 3),
    ("Bip01 Neck", 4),
    ("Bip01 Head", 5),
    ("Bip01 L Clavicle", 5),
    ("Bip01 L UpperArm", 7),
    ("Bip01 L Forearm", 8),
    ("Bip01 L Hand", 9),
    ("Bip01 R Clavicle", 5),
    ("Bip01 R UpperArm", 11),
    ("Bip01 R Forearm", 12),
    ("Bip01 R Hand", 13),
    ("Bip01 L Thigh", 2),
    ("Bip01 L Calf", 15),
    ("Bip01 L Foot", 16),
    ("Bip01 L Toe0", 17),
    ("Bip01 R Thigh", 2),
    ("Bip01 R Calf", 19),
    ("Bip01 R Foot", 20),
    ("Bip01 R Toe0", 21),
];
pub const PELVIS: usize = 1;
pub const SPINE1: usize = 3;
pub const SPINE2: usize = 4;
pub const NECK: usize = 5;
pub const HEAD: usize = 6;
/// Upper arms and thighs, left then right. The rest of each limb follows on.
pub const ARM: [usize; 2] = [8, 12];
pub const LEG: [usize; 2] = [15, 19];
/// The skeleton is in centimetres.
const CM: f32 = 0.01;

/// The pelvis standing up, the ankle over a flat foot, and the ball of the foot in front of it.
const HIP: f32 = 0.895;
const ANKLE: f32 = 0.106;
const BALL: Vec2 = Vec2::new(0.136, 0.100);
/// As far as a leg goes without locking the knee.
const REACH: f32 = 0.785;

/// Where the wrist is on a rifle, from its grip, and the ways the fingers point and the palm faces.
/// (Taken from the "aim" clip, which tools/scav_aim_pose.py posed: left hand, right hand.)
const ON_RIFLE: [(Vec3, Vec3, Vec3); 2] = [
    (Vec3::new(-0.0403, 0.0102, -0.2474), Vec3::new(0.7096, 0.1723, -0.6833), Vec3::new(0.0615, 0.9508, 0.3036)),
    (Vec3::new(0.0300, 0.0320, 0.0430), Vec3::new(-0.0223, -0.5913, -0.8061), Vec3::new(-0.9762, -0.1610, 0.1452)),
];
/// And on a pistol, where the left closes round the right.
const ON_PISTOL: [(Vec3, Vec3, Vec3); 2] = [
    (Vec3::new(-0.062, -0.020, 0.040), Vec3::new(0.60, -0.20, -0.77), Vec3::new(0.76, 0.35, 0.50)),
    ON_RIFLE[1],
];

/// Rear sight notch from the head bone, and the grip from there: how the aiming clip holds a rifle.
const NOTCH: Vec3 = Vec3::new(0.05, 0.01, -0.30);
const GRIP: Vec3 = Vec3::new(0.0, -0.117, 0.128);
/// A pistol's grip, from the head bone: arms nearly straight.
const PISTOL: Vec3 = Vec3::new(0.035, 0.015, -0.50);

/// A bone's turn and place.
type Bone = (Quat, Vec3);

/// The bones of one body, in the scav's own space: feet at the origin, facing -Z.
#[derive(Clone)]
pub struct Skeleton {
    /// What the skeleton hangs from.
    pub base: Bone,
    /// Next to its parent, in the file's units.
    pub local: [Bone; N],
    pub at: [Bone; N],
}

impl Skeleton {
    pub fn new(base: Bone, local: [Bone; N]) -> Self {
        let mut s = Self { base, local, at: [(Quat::IDENTITY, Vec3::ZERO); N] };
        s.settle(0);
        s
    }

    /// Work out where every bone from `from` on is.
    fn settle(&mut self, from: usize) {
        for i in from..N {
            let (p, unit) = match BONES[i].1 {
                NONE => (self.base, 1.0),
                p => (self.at[p], CM),
            };
            let (r, t) = self.local[i];
            self.at[i] = (p.0 * r, p.1 + p.0 * (t * unit));
        }
    }

    fn above(&self, i: usize) -> (Bone, f32) {
        match BONES[i].1 {
            NONE => (self.base, 1.0),
            p => (self.at[p], CM),
        }
    }

    pub fn pos(&self, i: usize) -> Vec3 {
        self.at[i].1
    }

    pub fn set_rot(&mut self, i: usize, r: Quat) {
        self.local[i].0 = (self.above(i).0.0.inverse() * r).normalize();
        self.settle(i);
    }

    pub fn set_pos(&mut self, i: usize, p: Vec3) {
        let (up, unit) = self.above(i);
        self.local[i].1 = up.0.inverse() * (p - up.1) / unit;
        self.settle(i);
    }

    /// Turn a bone, and all that hangs on it, about its own head.
    fn turn(&mut self, i: usize, by: Quat) {
        self.set_rot(i, by * self.at[i].0);
    }

    /// Bend a leg or an arm so that its end gets to `to`, or as near as it goes, with the knee or
    /// elbow out towards `pole`. (Every one of these bones lies along its X, and bends about Z
    /// with the joint out along Y.)
    fn reach(&mut self, a: usize, to: Vec3, pole: Vec3) {
        let (h, k, e) = (self.pos(a), self.pos(a + 1), self.pos(a + 2));
        let (l1, l2) = (h.distance(k), k.distance(e));
        if l1.min(l2) < 0.02 {
            return;
        }
        let way = to - h;
        let n = way.normalize_or(Vec3::NEG_Y);
        let d = way.length().clamp((l1 - l2).abs() + 0.02, l1 + l2 - 0.002);
        let along = (l1 * l1 + d * d - l2 * l2) / (2.0 * d);
        let out = (l1 * l1 - along * along).max(0.0).sqrt();
        let p = pole.reject_from_normalized(n).normalize_or(n.any_orthonormal_vector());
        let joint = h + n * along + p * out;
        let x = (joint - h).normalize();
        let y = p.reject_from_normalized(x).normalize_or(p);
        let z = x.cross(y);
        self.set_rot(a, Quat::from_mat3(&Mat3::from_cols(x, y, z)));
        let x = (h + n * d - joint).normalize();
        self.set_rot(a + 1, Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z)));
    }
}

/// A hand with its fingers along `f` and its palm towards `palm`.
fn hand(f: Vec3, palm: Vec3) -> Quat {
    let f = f.normalize();
    let y = palm.reject_from_normalized(f).normalize_or(f.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(f, y, f.cross(y)))
}

/// 0 before `a`, 1 after `b`, easing in between.
fn ramp(x: f32, a: f32, b: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// What they're doing with the gun.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Hold {
    /// A pistol on the thigh, arms free.
    #[default]
    Holster,
    /// In both hands across the body.
    Carry,
    /// In the shoulder.
    Aim,
    /// Off the eye and pointing at the ground ahead, stock still in the shoulder.
    Ready,
    /// Held up over whatever they're behind, with their head down.
    Blind,
    Reload,
    /// Set across a knee, dressing a wound.
    Heal,
    /// In the left hand, while the right throws.
    Throw,
    /// Across the knees or over the shoulder, with the hands on something else.
    Rest(Act),
}

/// What the brain wants of the body this frame.
#[derive(Clone, Copy, Debug)]
pub struct Cue {
    pub dt: f32,
    pub pos: Vec3,
    pub yaw: f32,
    /// The feet do their own stepping, instead of what's in the clip.
    pub step: bool,
    pub crouch: bool,
    /// Flat on their front, and crawling if they're going anywhere.
    pub prone: bool,
    pub hold: Hold,
    pub gun: HandKind,
    /// How a carried gun is held by the clip that's playing: grip from chest, yaw, pitch.
    pub carry: (Vec3, f32, f32),
    /// Up or down to whatever they're aiming at.
    pub pitch: f32,
    /// Where the head is turned when it isn't behind a sight: left, up.
    pub look: Vec2,
    /// Fired since the last frame: how far the gun comes back (metres).
    pub shot: Option<f32>,
    /// Hit since the last frame: which way that pushes (in the world), how hard, and where.
    pub hit: Option<(Vec3, f32, Part)>,
    /// How far through each of these they are, 0 to 1.
    pub reload: f32,
    pub heal: f32,
    pub throw: f32,
    /// Wounded arms and rounds going past: 0 steady, 1 shaking.
    pub shaken: f32,
    pub lame: f32,
    /// Leaning out round something: -1 left, 1 right.
    pub lean: f32,
    /// How far through a pair of steps they are and how many pairs a second they take, if that's
    /// already settled: the left foot lands at 0 and the right at a half.
    pub beat: Option<(f32, f32)>,
    /// How high the hips are, likewise.
    pub hips: Option<f32>,
    /// Climbing over something: how far through it they are, 0 to 1, and where a hand goes on top.
    pub climb: Option<(f32, Vec3)>,
}

impl Default for Cue {
    fn default() -> Self {
        Self {
            dt: 1.0 / 60.0,
            pos: Vec3::ZERO,
            yaw: 0.0,
            step: false,
            crouch: false,
            prone: false,
            hold: Hold::Carry,
            gun: HandKind::Rifle,
            carry: (Vec3::new(0.12, -0.20, -0.24), 0.74, -0.50),
            pitch: 0.0,
            look: Vec2::ZERO,
            shot: None,
            hit: None,
            reload: 0.0,
            heal: 0.0,
            throw: 0.0,
            shaken: 0.0,
            lame: 0.0,
            lean: 0.0,
            beat: None,
            hips: None,
            climb: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Foot {
    /// The spot on the ground under the ankle, in the world, and which way the toes point.
    at: Vec3,
    yaw: f32,
    /// In the air: where and which way from, how far through the step, and how far through it was
    /// when it started.
    swing: Option<(Vec3, f32, f32, f32)>,
}

/// How one body is moving: everything that carries over from frame to frame.
#[derive(Clone, Debug)]
pub struct Motion {
    feet: [Foot; 2],
    /// How far the feet have taken over from the clip.
    own: f32,
    /// Through the pair of steps, 0 to 1: the left foot lifts at `DUTY`, the right half a turn on.
    phase: f32,
    /// The share of that each foot spends on the ground.
    duty: f32,
    stepping: bool,
    /// Feet that came down this frame.
    landed: u32,
    /// A hammer came down this frame.
    struck: bool,
    was: Option<(Vec3, f32)>,
    vel: Vec3,
    walk: f32,
    /// How far they're going sideways instead of forwards or back, 0 to 1.
    side: f32,
    low: Spring<f32>,
    kneel: f32,
    /// Sat down.
    sit: f32,
    /// Gone to ground: 0 up, 1 flat. And how far through a pair of pulls they are, crawling.
    lie: f32,
    crawl: f32,
    /// The gun: angles (left, up, rolled left) and metres.
    lag: Spring<Vec3>,
    shift: Spring<Vec3>,
    /// The body: folded forward, over to the left, twisted to the left.
    bend: Spring<Vec3>,
    lean: Spring<Vec2>,
    dip: Spring<f32>,
    pitch: f32,
    look: Vec2,
    hold: Hold,
    since: f32,
    from: Bone,
    gun: Bone,
    /// Where the hands were when that changed, and are.
    let_go: [Bone; 2],
    palms: [Bone; 2],
    /// Seconds this change takes: longer to put a gun down than to shift it.
    over: f32,
    /// How much of each arm is worked out from the gun.
    arms: f32,
    clock: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            feet: default(),
            own: 0.0,
            phase: 0.0,
            duty: DUTY,
            stepping: false,
            landed: 0,
            struck: false,
            was: None,
            vel: Vec3::ZERO,
            walk: 0.0,
            side: 0.0,
            low: default(),
            kneel: 0.0,
            sit: 0.0,
            lie: 0.0,
            crawl: 0.0,
            lag: default(),
            shift: default(),
            bend: default(),
            lean: default(),
            dip: default(),
            pitch: 0.0,
            look: Vec2::ZERO,
            hold: Hold::Holster,
            since: 9.0,
            from: (Quat::IDENTITY, Vec3::Y),
            gun: (Quat::IDENTITY, Vec3::Y),
            let_go: [(Quat::IDENTITY, Vec3::Y); 2],
            palms: [(Quat::IDENTITY, Vec3::Y); 2],
            over: CHANGE,
            arms: 0.0,
            clock: 0.0,
        }
    }
}

/// The share of each pair of steps a foot spends on the ground, walking.
const DUTY: f32 = 0.60;
/// As far as the body goes over a foot that's down.
const OVER: f32 = 0.88;
/// Seconds to change how the gun is held.
const CHANGE: f32 = 0.28;
/// Seconds to go to ground, and to get up again.
pub const DROPS: f32 = 0.95;
pub const RISES: f32 = 0.85;

/// Where a foot belongs under the body (right, back) and how far its toes turn out to the left:
/// stood in a fighting stance, walking, and down on the right knee.
const HOMES: [[(Vec2, f32); 3]; 2] = [
    [(Vec2::new(-0.125, -0.15), 0.06), (Vec2::new(-0.085, -0.03), 0.02), (Vec2::new(-0.12, -0.30), 0.05)],
    [(Vec2::new(0.13, 0.15), -0.45), (Vec2::new(0.085, 0.03), -0.08), (Vec2::new(0.13, 0.48), -0.12)],
];

/// How a foot is pitched (heel up is positive) when it leaves the ground and when it lands, walking
/// `k` forwards (1) to backwards (-1).
fn heel(k: f32) -> (f32, f32) {
    if k > 0.0 { (0.12 + 0.45 * k, -0.24 * k) } else { (0.12, 0.32 * -k) }
}

impl Motion {
    /// How far the gun has come up to the shoulder to be aimed.
    pub fn up(&self) -> f32 {
        if self.hold == Hold::Aim { (self.since / CHANGE).min(1.0) } else { 0.0 }
    }

    fn home(&self, i: usize, hips: f32) -> (Vec2, f32) {
        let [stand, walk, kneel] = HOMES[i];
        let k = self.kneel * (1.0 - self.walk);
        let mix = |a: f32, b: f32, c: f32| (a + (b - a) * self.walk) * (1.0 - k) + c * k;
        // (And wider still going sideways, so that one foot never crosses over the other.)
        let wide = 1.0 + (0.3 * self.low.x.clamp(0.0, 1.0) + 1.0 * self.side) * self.walk;
        let xz = Vec2::new(mix(stand.0.x, walk.0.x, kneel.0.x) * wide, mix(stand.0.y, walk.0.y, kneel.0.y));
        let (s, c) = hips.sin_cos();
        (Vec2::new(xz.x * c + xz.y * s, xz.y * c - xz.x * s), mix(stand.1, walk.1, kneel.1) + hips)
    }

    /// Move the feet along. Hands back how hard a foot came down this frame, and which.
    fn tread(&mut self, c: &Cue, hips: f32, ground: &dyn Fn(Vec3) -> f32) -> Option<(usize, f32)> {
        let turn = Quat::from_rotation_y(c.yaw);
        let speed = self.vel.length();
        // Sideways it's a shuffle: short, quick steps.
        let aside = (turn.inverse() * self.vel).x.abs() / speed.max(0.3);
        self.side += (ramp(aside, 0.45, 0.95) - self.side) * (c.dt * 9.0).min(1.0);
        let rate = c.beat.map_or((0.90 + 0.42 * speed) * (1.0 + 0.12 * self.low.x) * (1.0 + 0.65 * self.side * (1.0 - 0.7 * ramp(speed, 2.0, 3.2))), |b| b.1.max(0.2));
        // Longer strides than a leg can keep hold of are running: both feet off the ground in between.
        self.duty = if c.beat.is_some() { (OVER * rate / speed.max(0.1)).clamp(0.28, DUTY) } else { DUTY };
        let duty = self.duty;
        let (stance, air) = (duty / rate, (1.0 - duty) / rate);
        let homes = [0, 1].map(|i| {
            let (xz, yaw) = self.home(i, hips);
            (c.pos + turn * Vec3::new(xz.x, 0.0, xz.y), c.yaw + yaw)
        });
        let going = speed > if self.stepping { 0.12 } else { 0.25 };
        if going && !self.stepping {
            // The one left furthest behind goes first, unless one's already on its way.
            let way = self.vel / speed;
            let behind = |i: usize| (homes[i].0 - self.feet[i].at).dot(way);
            let (i, u) = match (self.feet[0].swing, self.feet[1].swing) {
                (Some(s), _) => (0, s.2),
                (_, Some(s)) => (1, s.2),
                _ => ((behind(1) > behind(0)) as usize, 0.0),
            };
            self.phase = duty + (1.0 - duty) * u - 0.5 * i as f32;
        }
        self.stepping = going;
        let mut landed = None;
        if going {
            // Setting off or changing their mind, a foot can be left a long way behind: hurry.
            let far = (0..2).filter(|i| self.feet[*i].swing.is_none()).map(|i| (homes[i].0 - self.feet[i].at).with_y(0.0).length()).fold(0.0, f32::max);
            self.phase = (self.phase + rate * (1.0 + 1.6 * ramp(far, stance * speed * 0.5 + 0.03, stance * speed * 0.5 + 0.22)) * c.dt).rem_euclid(1.0);
            if let Some((at, _)) = c.beat {
                self.phase = at;
            }
        }
        for i in 0..2 {
            let other = self.feet[1 - i].swing.is_some();
            let (home, yaw) = homes[i];
            let f = &mut self.feet[i];
            let mut u = None;
            if going {
                let p = (self.phase + 0.5 * i as f32).rem_euclid(1.0);
                if p >= duty {
                    u = Some((p - duty) / (1.0 - duty));
                }
            } else if let Some(s) = f.swing {
                u = Some(s.2 + c.dt / 0.27).filter(|u| *u < 1.0);
            } else if !other && ((home - f.at).with_y(0.0).length() > 0.10 || wrap(yaw - f.yaw).abs() > 0.38) {
                // Stood still, but not on the right spot: shuffle over.
                u = Some(0.0);
            }
            let to = |u: f32| home + self.vel * if going { (1.0 - u) * air + stance * 0.5 } else { 0.0 };
            match (u, f.swing) {
                (Some(u), None) => f.swing = Some((f.at, f.yaw, u, u)),
                (Some(u), Some(s)) => f.swing = Some((s.0, s.1, u.max(s.2), s.3)),
                (None, Some(_)) => {
                    f.at = to(1.0);
                    f.at.y = ground(f.at);
                    (f.yaw, f.swing) = (yaw, None);
                    landed = Some((i, 0.35 + 0.35 * speed.min(2.5)));
                }
                (None, None) => {}
            }
            if let Some((from, was, u, began)) = f.swing {
                let k = ramp((u - began) / (1.0 - began).max(1e-3), 0.0, 1.0);
                f.at = from.lerp(to(u), k);
                f.at.y = from.y + (ground(to(u)) - from.y) * k;
                f.yaw = was + wrap(yaw - was) * k;
            }
        }
        landed
    }

    /// Where an ankle is, how far its heel is up, and how much the toes stay flat on the ground.
    fn ankle(&self, i: usize, ahead: f32) -> (Vec3, f32, f32) {
        let f = &self.feet[i];
        let (off, on) = heel(ahead);
        let (off, on) = (off * self.walk, on * self.walk);
        let p = (self.phase + 0.5 * i as f32).rem_euclid(1.0) / self.duty;
        let (mut pitch, mut lift, flat) = match f.swing {
            Some((from, _, u, _)) => {
                let far = from.with_y(0.0).distance(f.at.with_y(0.0));
                (off + (on - off) * ramp(u, 0.2, 0.95), (PI * u).sin() * (0.045 + 0.05 * self.walk).min(0.03 + far), 1.0 - ramp(u, 0.0, 0.3))
            }
            None if self.stepping => (on * (1.0 - ramp(p, 0.0, 0.25)) + off * ramp(p, 0.58, 1.0), 0.0, 1.0),
            None => (0.0, 0.0, 1.0),
        };
        if i == 1 {
            // The knee that's down has its heel right up.
            let k = self.kneel * (1.0 - self.walk);
            pitch += (1.05 - pitch) * k;
            lift *= 1.0 - 0.5 * k;
        }
        let toes = Quat::from_rotation_y(f.yaw) * Vec3::NEG_Z;
        let (s, c) = pitch.max(0.0).sin_cos();
        // Up on the ball of the foot, which stays put.
        let on_ball = Vec2::new(-BALL.x * c + BALL.y * s, BALL.y * c + BALL.x * s) + Vec2::new(BALL.x, ANKLE - BALL.y);
        (f.at + toes * on_ball.x + Vec3::Y * (on_ball.y + lift + 0.05 * (-pitch).max(0.0)), pitch, flat)
    }
}

/// How high the hips are sat on a log, and how far behind the feet.
const SEAT: (f32, f32) = (0.455, 0.46);

/// A gun turned so that its muzzle points along `f` and its top is towards `up`.
fn laid(f: Vec3, up: Vec3) -> Quat {
    let z = -f.normalize();
    let x = up.cross(z).normalize_or(Vec3::X);
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
}

/// Seconds between one blow of a hammer and the next, how many there are before a breather, and how
/// long it is till they start again.
const BLOW: f32 = 0.68;
const BLOWS: f32 = 5.0;
const NAIL: f32 = 4.8;

/// How far up a hammer is, `t` seconds in: 0 on the nail.
fn lift(t: f32) -> f32 {
    let c = t.rem_euclid(NAIL);
    let p = (c / BLOW).fract();
    if c > BLOW * BLOWS { 0.22 * ramp(c, BLOW * BLOWS, BLOW * BLOWS + 0.5) * (1.0 - ramp(c, NAIL - 0.3, NAIL)) } else { ramp(p, 0.10, 0.62) * (1.0 - ((p - 0.66) / 0.20).clamp(0.0, 1.0).powi(2)) }
}

/// How many times it's come down by then.
fn blows(t: f32) -> i32 {
    let c = t.rem_euclid(NAIL);
    ((t / NAIL).floor() * BLOWS + (c / BLOW + 1.0 - 0.86).floor().min(BLOWS)) as i32
}

/// Where a hammer's held, down on one knee: which way the shaft goes and the fingers point, and the
/// middle of the grip.
fn hammer(t: f32) -> (Vec3, Vec3, Vec3) {
    let up = lift(t);
    let (s, c) = (0.10 + 1.15 * up).sin_cos();
    let (shaft, fingers) = (Vec3::new(0.0, s, -c), Vec3::new(0.0, -c, -s));
    let nail = Vec3::new(0.05, 0.56, -0.64);
    (shaft, fingers, (nail - Vec3::new(0.0, 0.10, -0.995) * HAMMER).lerp(Vec3::new(0.17, 0.86, -0.36), up))
}

/// From the grip to the head.
const HAMMER: f32 = 0.24;

/// Where a hand is while its owner passes the time: which way it's turned, and the wrist.
/// `on_gun` is where it'd be holding the gun.
fn idle_hand(act: Act, i: usize, t: f32, sk: &Skeleton, on_gun: Bone, handgun: bool) -> Bone {
    let s = if i == 0 { -1.0 } else { 1.0 };
    // Now and again, for a few seconds at a time.
    let spell = |every: f32, late: f32| ramp((t * TAU / every + late).sin(), 0.35, 0.75);
    match act {
        Act::Sit => {
            // One on the gun, one on the knee; and out to the fire when it's cold.
            let knee = sk.pos(LEG[i] + 1);
            let on_knee = (hand(Vec3::new(-0.25 * s, -0.42, -0.87), Vec3::new(0.0, -0.9, 0.42)), knee + Vec3::new(0.01 * s, 0.075, 0.075));
            let still = if i == 1 && !handgun { on_gun } else { on_knee };
            let out = spell(17.0, 0.4) * if i == 1 && !handgun { 0.0 } else { 1.0 };
            let warm = (hand(Vec3::new(-0.1 * s, 0.62, -0.78), Vec3::new(0.0, -0.78, -0.62)), knee + Vec3::new(-0.05 * s, 0.17 + 0.012 * (t * 1.3).sin(), -0.12));
            (still.0.slerp(warm.0, out), still.1.lerp(warm.1, out))
        }
        Act::Warm => {
            // Palms to it, and then rubbed together.
            let rub = spell(9.0, 0.0);
            let to_and_fro = (t * 13.0).sin() * 0.022 * s * rub;
            let open = (hand(Vec3::new(-0.15 * s, 0.66, -0.74), Vec3::new(0.0, -0.74, -0.66)), Vec3::new(0.15 * s, 1.08 + 0.01 * (t * 1.1 + s).sin(), -0.36));
            let shut = (hand(Vec3::new(-0.28 * s, 0.50, -0.82), Vec3::new(-s, -0.05, 0.0)), Vec3::new(0.052 * s, 1.10 + to_and_fro * 0.5, -0.27 - to_and_fro));
            (open.0.slerp(shut.0, rub), open.1.lerp(shut.1, rub))
        }
        Act::Build if i == 1 => {
            let (_, f, grip) = hammer(t);
            (hand(f, Vec3::NEG_X), grip - f * 0.085)
        }
        // The other has the nail, or what it's going into.
        Act::Build => (hand(Vec3::new(0.62, -0.42, -0.66), Vec3::new(0.25, -0.88, 0.20)), Vec3::new(-0.13, 0.60, -0.50)),
        Act::Cook if i == 1 => {
            // Round and round, and a rest.
            let (go, a) = (1.0 - spell(14.0, 2.0), t * 4.2);
            (hand(Vec3::new(-0.35, -0.42, -0.84), Vec3::new(-0.90, 0.30, 0.10)), Vec3::new(0.10 + 0.055 * a.cos() * go, 1.13, -0.40 + 0.055 * a.sin() * go))
        }
        Act::Cook => (hand(Vec3::new(0.30, -0.45, -0.84), Vec3::new(0.15, -0.85, 0.45)), Vec3::new(-0.22, 1.00, -0.32)),
        _ => {
            // At something small on the bench: one hand holds it, the other does the work.
            let (go, a) = (spell(6.0, 1.0), t * 7.0);
            let busy = if i == 1 { Vec3::new(0.030 * a.sin(), 0.012 * (a * 0.5).cos(), 0.024 * (a * 0.73).cos()) * go } else { Vec3::new(0.0, 0.0, 0.012 * (t * 0.9).sin()) };
            (hand(Vec3::new(-0.55 * s, -0.30, -0.78), Vec3::new(-0.45 * s, -0.80, 0.30)), Vec3::new(0.135 * s, 1.04, -0.36) + busy)
        }
    }
}

/// Move a body, from what its clip has it doing (`sk`) to what `c` asks. Hands back where the gun's
/// grip is and how it's turned, in the scav's space.
pub fn solve(m: &mut Motion, sk: &mut Skeleton, c: &Cue, ground: &dyn Fn(Vec3) -> f32) -> Bone {
    let dt = c.dt.clamp(0.0, 0.05);
    let ease = |x: f32, to: f32, rate: f32| x + (to - x) * (1.0 - (-rate * dt).exp());
    m.clock += dt;
    let t = m.clock;
    let turn = Quat::from_rotation_y(c.yaw);
    let own = |p: Vec3| turn.inverse() * (p - c.pos);

    // ---- How they're moving ----
    let (was, yaw_was) = m.was.unwrap_or((c.pos, c.yaw));
    m.was = Some((c.pos, c.yaw));
    let turned = wrap(c.yaw - yaw_was);
    let mut now = if dt > 0.0 { (c.pos - was).with_y(0.0) / dt } else { m.vel };
    if now.length() > 9.0 || turned.abs() > 1.5 {
        // Put somewhere else: stand there.
        now = Vec3::ZERO;
        m.vel = Vec3::ZERO;
        m.own = 0.0;
        m.stepping = false;
    }
    let before = m.vel;
    m.vel = m.vel.lerp(now, 1.0 - (-14.0 * dt).exp());
    let push = if dt > 0.0 { turn.inverse() * (m.vel - before) } else { Vec3::ZERO };
    let v = turn.inverse() * m.vel;
    let speed = v.length();
    m.walk = ease(m.walk, ((speed - 0.12) / 0.6).clamp(0.0, 1.0), 9.0);
    let ahead = if speed > 0.05 { -v.z / speed } else { 0.0 };
    // Which way the feet are going, next to which way they face. Going back, the hips turn as if
    // for the way they came.
    let off = if speed > 0.25 { (-v.x).atan2(-v.z) } else { 0.0 };
    let off = if off.abs() > 1.75 { wrap(off + PI) } else { off };

    let first = m.own == 0.0;
    m.own = (m.own + if c.step { dt } else { -dt } / 0.22).clamp(0.0, 1.0);
    let w = ramp(m.own, 0.0, 1.0);
    let rest = if let Hold::Rest(act) = c.hold { Some(act) } else { None };
    m.lie = (m.lie + if c.prone { dt / DROPS } else { -dt / RISES }).clamp(0.0, 1.0);
    // Down on a knee first, then forward on to the elbows.
    let prone = ramp(m.lie, 0.18, 1.0);
    // Going over something: up on one hand, legs drawn up and through.
    let climb = c.climb.map_or(0.0, |(k, _)| k);
    let over = ramp(climb, 0.02, 0.36) * (1.0 - ramp(climb, 0.70, 1.0));
    let crouch = c.crouch || rest == Some(Act::Build) || m.lie > 0.0;
    m.low.step(if crouch && c.step { 1.0 } else { 0.0 }, 1.25, 0.95, dt);
    let down = crouch && c.step && speed < 0.3;
    m.kneel = (m.kneel + if down { dt / 0.42 } else { -dt / 0.24 }).clamp(0.0, 1.0);
    let kneel = ramp(m.kneel, 0.0, 1.0) * (1.0 - m.walk);
    let low = m.low.x.clamp(0.0, 1.1);
    m.struck = rest == Some(Act::Build) && m.since > 1.0 && blows(t) != blows(t - dt);
    m.sit = (m.sit + if rest == Some(Act::Sit) { dt / 1.05 } else { -dt / 0.55 }).clamp(0.0, 1.0);
    // Back over the log first, and then down on to it.
    let (back, sat) = (ramp(m.sit, 0.0, 0.75), ramp(m.sit, 0.12, 1.0));

    // ---- Knocks ----
    if let Some((dir, hard, part)) = c.hit {
        let d = turn.inverse() * dir.with_y(0.0).normalize_or_zero();
        let up = if part.is_leg() { 0.35 } else { 1.0 };
        // Pushed back: folds over it. Pushed on: arches.
        m.bend.knock(Vec3::new(if part == Part::Head { -0.5 } else { 0.42 } * d.z.signum() * d.z.abs().max(0.4), -0.40 * d.x, if c.dt > 0.0 { (t * 91.0).sin().signum() * 0.35 } else { 0.0 }) * hard * up, 2.2, 0.5);
        m.lag.knock(Vec3::new(0.30 * (t * 57.0).sin(), -0.45, 0.35 * (t * 73.0).cos()) * hard, 2.2, 0.5);
        m.shift.knock(Vec3::new(0.03 * d.x, -0.05, 0.05 * d.z.max(0.0)) * hard, 2.4, 0.5);
        m.dip.knock(if part.is_leg() { 0.17 } else { 0.06 } * hard, 1.8, 0.7);
    }
    if let Some(back) = c.shot {
        m.shift.knock(Vec3::new(0.0, 0.004, back), 5.0, 0.55);
        m.lag.knock(Vec3::new(0.012 * (t * 131.0).sin(), back * 1.15, 0.03 * (t * 83.0).sin()), 4.4, 0.5);
        m.bend.knock(Vec3::new(-back * 0.9, 0.0, -back * 1.1), 3.2, 0.7);
    }
    m.lag.x -= Vec3::new(turned * 0.35, 0.0, -turned * 0.25);
    m.lag.x = m.lag.x.clamp(Vec3::splat(-0.6), Vec3::splat(0.6));
    m.shift.shove(-push * Vec3::new(0.10, 0.0, 0.08));
    // Into the way they're going, and hard into a change of it.
    m.lean.step(Vec2::new(v.x, -v.z) * 0.038 * w + Vec2::new(push.x, -push.z) * if dt > 0.0 { 0.0034 / dt } else { 0.0 }, 1.7, 0.8, dt);

    // ---- Feet ----
    let clip = LEG.map(|l| (sk.at[l + 2], sk.at[l + 3].0, sk.at[l].0 * Vec3::Y));
    if first || m.own == 0.0 {
        // Following the clip, so that they can take over from wherever it has them.
        for (i, ((r, p), _, _)) in clip.iter().enumerate() {
            let toes = *r * Vec3::Y;
            let at = c.pos + turn * p.with_y(0.0);
            m.feet[i] = Foot { at: at.with_y(ground(at)), yaw: c.yaw + (-toes.x).atan2(-toes.z), swing: None };
        }
        m.stepping = false;
    }
    let hips = off * 0.48 * m.walk;
    let hips = hips.clamp(-0.8, 0.6);
    m.landed = 0;
    // Lying down: how the ground runs under them, and where that puts their hips and their feet.
    let under = |x: f32, z: f32| ground(c.pos + turn * Vec3::new(x, 0.0, z)) - c.pos.y;
    m.crawl = (m.crawl + speed * dt / 0.95).fract();
    let crawls = ramp(speed, 0.05, 0.30) * prone;
    let pull = [0.0, PI].map(|o| 0.5 + 0.5 * (TAU * m.crawl + o).sin());
    let rises = if prone > 0.0 { ((under(0.0, -0.50) - under(0.0, 1.0)) / 1.5).atan().clamp(-0.5, 0.5) } else { 0.0 };
    let stretched = [0, 1].map(|i| {
        let side = if i == 0 { -1.0 } else { 1.0 };
        let (x, z) = (side * (0.17 + 0.16 * pull[i] * crawls), 1.04 - 0.30 * pull[i] * crawls);
        Vec3::new(x, if prone > 0.0 { under(x, z) } else { 0.0 } + 0.070, z)
    });
    let tucked = [0, 1].map(|i| {
        // The right leg first, then the left from behind.
        let go = ramp(climb, 0.22, 0.80);
        if i == 0 { Vec3::new(-0.13, 0.13 + 0.05 * (PI * go).sin(), 0.36 - 0.44 * go) } else { Vec3::new(0.15, 0.17, 0.02 - 0.44 * go) }
    });
    if climb > 0.36 {
        for i in 0..2 {
            let (at, yaw) = m.home(i, hips);
            // (Under them as they come down.)
            m.feet[i] = Foot { at: c.pos + turn * Vec3::new(at.x, 0.0, at.y), yaw: c.yaw + yaw, swing: None };
        }
        m.stepping = false;
    } else if m.lie >= 1.0 {
        // (Where they'll be wanted, getting up.)
        for i in 0..2 {
            let (at, yaw) = m.home(i, hips);
            let at = c.pos + turn * Vec3::new(at.x, 0.0, at.y);
            m.feet[i] = Foot { at: at.with_y(ground(at)), yaw: c.yaw + yaw, swing: None };
        }
        m.stepping = false;
    } else if w > 0.0 && c.climb.is_none() {
        if let Some((i, hard)) = m.tread(c, hips, ground) {
            m.landed = 1;
            let side = if i == 0 { -1.0 } else { 1.0 };
            m.shift.shove(Vec3::new(0.05 * side, -0.20, 0.02) * hard);
            m.lag.shove(Vec3::new(0.06 * side, -0.16, -0.22 * side) * hard);
            m.dip.shove(0.10 * hard + if c.lame > 0.1 && i == 1 { 0.45 * c.lame } else { 0.0 });
        }
    }

    // ---- Hips ----
    let (pr, pp) = sk.at[PELVIS];
    let ankles = [0, 1].map(|i| m.ankle(i, ahead));
    let mid = own((m.feet[0].at + m.feet[1].at) * 0.5);
    let swing = (TAU * (m.phase - 0.8)).cos() * m.walk;
    let mut hip = Vec3::new(
        mid.x.clamp(-0.10, 0.10) * 0.45 + 0.018 * swing,
        c.hips.unwrap_or(HIP - 0.050 - low * (0.22 + 0.17 * kneel)) - 0.030 * m.walk * (1.0 - low) - 0.013 * (2.0 * TAU * (m.phase - 0.05)).cos() * m.walk - m.dip.x,
        mid.z.clamp(-0.12, 0.16) * 0.45 + 0.03 * (1.0 - m.walk),
    );
    m.dip.step(0.0, 1.8, 0.7, dt);
    hip.z += SEAT.1 * back;
    hip.y += (SEAT.0 - hip.y) * sat;
    // The clips turn the hips too, while they're running one way and still coming round to face it.
    let round = hips * w + (off.clamp(-0.9, 0.9) * m.walk) * (1.0 - w);
    let feet_yaw = wrap((m.feet[0].yaw + m.feet[1].yaw) * 0.5 - c.yaw) * 0.5 * (1.0 - m.walk) * w;
    let hips_to = Quat::from_rotation_y(round + feet_yaw) * Quat::from_rotation_x(-(0.09 + 0.12 * low * (1.0 - kneel)) * w) * Quat::from_rotation_z(0.03 * swing * w);
    let laid_down = Quat::from_rotation_y(0.10 * (pull[0] - pull[1]) * crawls) * Quat::from_rotation_x(rises - FRAC_PI_2 + 0.10) * Quat::from_rotation_y(0.12 * (pull[1] - pull[0]) * crawls);
    sk.set_rot(PELVIS, (hips_to * pr).slerp(laid_down * pr, prone));
    // Low enough for both feet to reach the ground, uphill and down.
    if w > 0.0 {
        sk.set_pos(PELVIS, hip);
        let mut drop = 0.0f32;
        for i in 0..2 {
            let (h, a) = (sk.pos(LEG[i]), own(ankles[i].0));
            let flat = (h - a).with_y(0.0).length().min(REACH * 0.97);
            drop = drop.max(h.y - a.y - (REACH * REACH - flat * flat).sqrt());
        }
        hip.y -= drop * (1.0 - prone) * (1.0 - over);
        hip = hip.lerp(Vec3::new(-0.04, 0.46, 0.10), over);
        hip = hip.lerp(Vec3::new(0.0, under(0.0, 0.28) + 0.128, 0.28), prone);
        sk.set_pos(PELVIS, pp.lerp(hip, w));
    }

    // ---- Legs ----
    if w > 0.0 {
        for i in 0..2 {
            let l = LEG[i];
            let (ankle, pitch, flat) = ankles[i];
            let yaw = m.feet[i].yaw - c.yaw;
            let toes = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
            let ((r, p), toe, pole) = clip[i];
            let out = Vec3::X * if i == 0 { -0.16 } else { 0.16 };
            sk.reach(l, p.lerp(own(ankle).lerp(tucked[i], over), w), pole.lerp(toes + out + Vec3::Y * 0.7 * over, w));
            // Bones of a flat foot: X straight down, Y along the toes. The toe's: X on, Y up.
            let tip = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch);
            let foot = tip * Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Y, Vec3::NEG_Z, Vec3::X));
            let bent = pitch.max(0.0).min(1.1) * flat;
            let toe_to = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-(pitch - bent)) * Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Z, Vec3::Y, Vec3::X));
            sk.set_rot(l + 2, r.slerp(foot, w));
            sk.set_rot(l + 3, toe.slerp(toe_to, w));
            if prone > 0.0 {
                // Out behind them, toes turned out and the insides of the boots on the ground. Crawling, a
                // knee comes up to the side and pushes.
                let side = if i == 0 { -1.0 } else { 1.0 };
                let bent = pull[i] * crawls;
                sk.reach(l, own(ankle).lerp(stretched[i], prone), (toes + out).lerp(Vec3::new(side, -0.5 + 0.4 * bent, -0.6 * bent), prone));
                let on = Vec3::new(0.80 * side, -0.10, 0.60).normalize();
                let sole = Vec3::new(-0.60 * side, 0.0, 0.80);
                let sole = (sole - on * sole.dot(on)).normalize();
                sk.set_rot(l + 2, foot.slerp(Quat::from_mat3(&Mat3::from_cols(sole, on, sole.cross(on))), prone));
                sk.set_rot(l + 3, toe_to.slerp(Quat::from_mat3(&Mat3::from_cols(on, -sole, on.cross(-sole))), prone));
            }
        }
    }

    // ---- Back and head ----
    let up = matches!(c.hold, Hold::Aim);
    m.pitch = ease(m.pitch, if up { c.pitch.clamp(-0.9, 0.9) } else { 0.0 }, 9.0);
    m.look = m.look.lerp(if up { Vec2::ZERO } else { c.look }, 1.0 - (-6.0 * dt).exp());
    m.bend.step(Vec3::ZERO, 2.2, 0.5, dt);
    m.bend.x = m.bend.x.clamp(Vec3::splat(-0.7), Vec3::splat(0.7));
    let head0 = sk.at[HEAD].0;
    let chest0 = sk.at[SPINE2];
    let wound = ramp(c.throw, 0.0, 0.40) * (1.0 - ramp(c.throw, 0.45, 0.62));
    let thrown = ramp(c.throw, 0.45, 0.62) * (1.0 - ramp(c.throw, 0.72, 1.0));
    let mut fold = (0.24 + 0.08 * low + 0.16 * c.shaken.min(1.0)) * w + m.bend.x.x + m.lean.x.y;
    fold += match c.hold {
        Hold::Heal => 0.28,
        Hold::Blind => 0.20,
        Hold::Reload => 0.10,
        Hold::Throw => -0.22 * wound + 0.34 * thrown,
        Hold::Rest(Act::Sit) => 0.10 + 0.05 * (t * 0.21).sin(),
        Hold::Rest(Act::Warm) => -0.10 + 0.04 * (t * 0.33).sin(),
        Hold::Rest(Act::Build) => 0.24 - 0.05 * lift(t),
        Hold::Rest(_) => 0.06 + 0.03 * (t * 0.4).sin(),
        _ => 0.0,
    };
    // (Getting up or down, the shoulders go forward to keep the feet under you.)
    fold += 0.55 * (PI * sat).sin() + 0.52 * over;
    let breath = 0.012 * (t * 1.75).sin() * (1.0 + 1.5 * m.walk + c.shaken);
    let tip = m.pitch * 0.55 - fold + breath;
    // Up on their elbows.
    let propped = 0.46 - 0.20 * crawls + 0.35 * m.pitch + 0.5 * m.bend.x.x.min(0.0) + breath;
    let tip = tip + (propped - tip) * prone;
    let side = (m.bend.x.y - m.lean.x.x - 0.26 * c.lean * w + 0.30 * over) * (1.0 - 0.7 * prone);
    let twist = m.bend.x.z - round - feet_yaw - 0.45 * wound + 0.40 * thrown;
    for (b, k) in [(SPINE1, 0.45), (SPINE2, 0.55)] {
        sk.turn(b, Quat::from_rotation_y(twist * k) * Quat::from_rotation_z(side * k) * Quat::from_rotation_x(tip * k));
    }
    // Eyes on it, whatever the rest is doing. (The hips turning is not to turn the head.)
    let gaze = match c.hold {
        Hold::Heal => Vec2::new(-0.15, -0.50),
        Hold::Blind => Vec2::new(0.18, -0.55),
        Hold::Reload => Vec2::new(0.10, -0.32) * ramp(c.reload, 0.05, 0.2) * (1.0 - ramp(c.reload, 0.7, 0.9)),
        // Into the fire, mostly.
        Hold::Rest(Act::Sit) => Vec2::new(0.5 * m.look.x, -0.30 + 0.12 * (t * 0.27).sin()),
        Hold::Rest(Act::Warm) => Vec2::new(0.6 * m.look.x, -0.34),
        Hold::Rest(Act::Build) => Vec2::new(0.0, -0.42),
        Hold::Rest(_) => Vec2::new(0.25 * m.look.x * ramp((t * 0.19).sin(), 0.5, 0.9), -0.52 + 0.35 * ramp((t * 0.19).sin(), 0.5, 0.9)),
        _ => m.look,
    };
    let nod = (0.10 * m.bend.x.x - 0.5 * m.bend.x.x).clamp(-0.4, 0.4);
    let face = Quat::from_rotation_y(gaze.x) * Quat::from_rotation_x(m.pitch + gaze.y + nod) * Quat::from_rotation_z(side * 0.5) * head0;
    let by = face * sk.at[HEAD].0.inverse();
    let by = if by.w < 0.0 { -by } else { by };
    sk.turn(NECK, Quat::IDENTITY.slerp(by, 0.5));
    sk.turn(HEAD, face * sk.at[HEAD].0.inverse());

    // ---- The gun ----
    let shaky = 0.005 + 0.007 * m.walk * w + 0.022 * c.shaken.min(1.0);
    let drift = Vec3::new((t * 1.13).sin() + 0.5 * (t * 2.71 + 1.0).sin(), (t * 1.57 + 0.7).sin() + 0.4 * (t * 3.3).sin(), 0.6 * (t * 0.9).sin()) * shaky;
    m.lag.step(drift, 2.1, 0.55, dt);
    m.shift.step(Vec3::Y * 0.004 * (t * 1.75).sin(), 2.6, 0.5, dt);
    let (chest, head) = (sk.at[SPINE2], sk.pos(HEAD));
    let moved = chest.0 * chest0.0.inverse();
    let about = |yaw: f32, pitch: f32, roll: f32| Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
    let sway = about(m.lag.x.x, m.lag.x.y, m.lag.x.z);
    let handgun = c.gun.is_handgun();
    let (rot, pos) = match c.hold {
        Hold::Holster => (moved * Quat::from_rotation_x(-1.45), sk.pos(PELVIS) + Vec3::new(0.19, -0.10, 0.03)),
        Hold::Carry => {
            let (off, yaw, pitch) = c.carry;
            (moved * sway * about(yaw, pitch, 0.0), chest.1 + moved * off)
        }
        Hold::Aim => {
            // (Going sideways, the gun tips a little the way they're going.)
            let rot = sway * Quat::from_rotation_x(m.pitch) * Quat::from_rotation_z(-0.028 * v.x.clamp(-3.3, 3.3) * w);
            (rot, if handgun { head + rot * PISTOL } else { head + Quat::from_rotation_x(m.pitch) * NOTCH + rot * GRIP })
        }
        // Up again in no time.
        Hold::Ready => (sway * about(0.16, -0.58, 0.10), chest.1 + if handgun { Vec3::new(0.03, -0.17, -0.34) } else { Vec3::new(0.12, -0.13, -0.25) }),
        // Up past the head, at arm's length and none too steady.
        Hold::Blind => (sway * sway * about(-0.05, -0.12, 0.12), sk.pos(HEAD) + Vec3::new(0.10, if handgun { 0.30 } else { 0.27 }, if handgun { -0.30 } else { -0.10 })),
        Hold::Reload => {
            // Brought in and canted, so that the left hand can get at the magazine.
            let at = if handgun { Vec3::new(0.06, -0.06, -0.33) } else { Vec3::new(0.13, -0.17, -0.24) };
            (sway * about(0.22, 0.42, 0.38), chest.1 + at)
        }
        Hold::Heal => (sway * about(0.75, -0.55, 0.2), chest.1 + Vec3::new(0.17, -0.33, -0.24)),
        // On the thigh whatever they're at.
        Hold::Rest(_) if handgun => (moved * Quat::from_rotation_x(-1.45), sk.pos(PELVIS) + Vec3::new(0.19, -0.10, 0.03)),
        // Flat across the knees, muzzle to the left.
        Hold::Rest(Act::Sit) => {
            let f = Vec3::new(-0.97, 0.03, -0.16).normalize();
            (laid(f, Vec3::new(0.0, 0.10, 1.0)), sk.pos(PELVIS) + Vec3::new(0.13, 0.155, -0.27))
        }
        // Down on a knee it goes muzzle up, out of the dirt.
        Hold::Rest(Act::Build) => (moved * laid(Vec3::new(-0.42, 0.90, 0.05), Vec3::new(0.9, 0.42, 0.0)), chest.1 + moved * Vec3::new(0.17, -0.30, 0.20)),
        // On its sling, muzzle down, flat against the back.
        Hold::Rest(_) => (moved * laid(Vec3::new(-0.42, -0.90, 0.05), Vec3::new(0.9, -0.42, 0.0)), chest.1 + moved * Vec3::new(0.13, 0.03, 0.185)),
        Hold::Throw => (sway * about(-0.25, 0.75, 0.0), chest.1 + Quat::from_rotation_y(twist * 0.5) * Vec3::new(-0.02, -0.28, -0.20)),
    };
    // On the ground there's no room for any of that but aiming: it's all done out in front of the face.
    let (rot, pos) = if prone > 0.0 && c.hold != Hold::Aim {
        let ahead = chest.1 + Vec3::new(0.0, 0.0, -0.30);
        let drag = 0.10 * (pull[0] - pull[1]) * crawls;
        let (r, p) = match c.hold {
            Hold::Reload => (sway * about(0.30, 0.10, 0.75), ahead + Vec3::new(0.09, 0.03, 0.0)),
            Hold::Heal => (sway * about(1.2, 0.0, 1.35), ahead + Vec3::new(0.16, -0.10, -0.10)),
            _ => (sway * about(0.95 + drag, 0.04, 0.35), ahead + Vec3::new(0.13, -0.05, -0.02 + drag)),
        };
        (rot.slerp(r, prone), pos.lerp(p, prone))
    } else {
        (rot, pos)
    };
    let pos = if prone > 0.0 { pos.with_y(pos.y.max(under(pos.x, pos.z) + 0.115 * prone)) } else { pos };
    let pos = pos + if matches!(c.hold, Hold::Holster | Hold::Rest(_)) { Vec3::ZERO } else { m.shift.x * (1.0 - 0.6 * prone) };
    if c.hold != m.hold {
        let slow = matches!(c.hold, Hold::Rest(_)) || (matches!(m.hold, Hold::Rest(_)) && c.hold == Hold::Carry);
        m.over = if slow { 0.75 } else if matches!(m.hold, Hold::Rest(_)) { 0.42 } else { CHANGE };
        m.let_go = m.palms;
        (m.from, m.hold, m.since) = (m.gun, c.hold, 0.0);
    }
    m.since += dt;
    let u = ramp(m.since / m.over, 0.0, 1.0);
    // Round the right side of them, to and from the back.
    let round = Vec3::X * 0.62 * u * (1.0 - u) * 4.0 * ((m.from.1.z - pos.z).abs() / 0.5).min(1.0);
    m.gun = (m.from.0.slerp(rot, u), m.from.1.lerp(pos, u) + if m.over > CHANGE { round * 0.5 } else { Vec3::ZERO });
    let mut gun = m.gun;
    if c.hold == Hold::Aim {
        // Never further out than the left arm goes: in tighter to the shoulder.
        let guard = gun.1 + gun.0 * if handgun { ON_PISTOL } else { ON_RIFLE }[0].0 - sk.pos(ARM[0]);
        gun.1 += gun.0 * Vec3::Z * (guard.length() - 0.545).clamp(0.0, 0.12) * 1.25;
    }

    // ---- Arms ----
    m.arms = (m.arms + if c.hold == Hold::Holster { -dt } else { dt } / 0.22).clamp(0.0, 1.0);
    let k = ramp(m.arms, 0.0, 1.0);
    if k > 0.0 {
        let grips = if handgun { ON_PISTOL } else { ON_RIFLE };
        let works = (c.hold == Hold::Reload).then(|| crate::gun_anim::by_hand(c.gun, c.reload)).flatten();
        // Your guns and theirs aren't held at quite the same spot.
        let apart = match c.gun {
            HandKind::Rifle => crate::arsenal::RIFLE_GRIP - Vec3::Z * crate::guns::AK_NOTCH_Z + crate::guns::AK_GRIP_OFFSET,
            HandKind::Pistol => Vec3::new(0.0, 0.0455, 0.009),
            _ => Vec3::ZERO,
        };
        for i in 0..2 {
            let (at, f, palm) = grips[i];
            let mut to = (gun.0 * hand(f, palm), gun.1 + gun.0 * at);
            match (i, c.hold) {
                (1, Hold::Reload) => {
                    // Off the grip and on to the bolt.
                    if let Some(p) = &works {
                        to = (gun.0 * p.right_turn * hand(f, palm), to.1 + gun.0 * p.right);
                    }
                }
                (0, Hold::Reload) => {
                    if let Some(p) = &works {
                        // The palm goes where yours would, and the wrist follows it.
                        let r = gun.0 * p.turn * hand(f, palm);
                        let wrist = gun.1 + gun.0 * (apart + p.at) - r * Vec3::X * 0.075;
                        to = (to.0.slerp(r, p.reach), to.1.lerp(wrist, p.reach));
                    }
                }
                (0, Hold::Heal) => {
                    // Winding a dressing on above the other elbow.
                    let round = c.heal * 26.0;
                    let on = ramp(c.heal, 0.03, 0.14) * (1.0 - ramp(c.heal, 0.88, 1.0));
                    let arm = sk.pos(ARM[1]).lerp(sk.pos(ARM[1] + 1), 0.6);
                    let at = arm + Vec3::new(-0.085, 0.045 * round.sin(), -0.06 + 0.055 * round.cos());
                    to = (to.0.slerp(hand(Vec3::new(0.85, 0.15, 0.25), Vec3::new(0.25, -0.35, 0.9)), on), to.1.lerp(at, on));
                }
                (1, Hold::Throw) => {
                    // Off the gun, back past the ear, over and through.
                    let shoulder = sk.pos(ARM[1]);
                    let back = shoulder + Vec3::new(0.20, 0.17, 0.24);
                    let over = shoulder + Vec3::new(0.02, 0.30, -0.40);
                    let through = shoulder + Vec3::new(-0.22, -0.20, -0.42);
                    let (a, b, d) = (ramp(c.throw, 0.03, 0.36), ramp(c.throw, 0.43, 0.56), ramp(c.throw, 0.56, 0.74));
                    let at = back.lerp(over, b).lerp(through, d);
                    let r = hand(Vec3::new(-0.1, 0.85, 0.45), Vec3::new(-0.35, 0.0, -0.9)).slerp(hand(Vec3::new(-0.1, 0.1, -1.0), Vec3::new(0.0, -1.0, 0.0)), b);
                    let on = a * (1.0 - ramp(c.throw, 0.80, 1.0));
                    to = (to.0.slerp(r, on), to.1.lerp(at, on));
                }
                (_, Hold::Rest(act)) => to = idle_hand(act, i, t, sk, to, handgun),
                _ => {}
            }
            if let Some((k, top)) = c.climb.filter(|_| i == 0) {
                // Flat on the top of it, taking the weight.
                let on = ramp(k, 0.03, 0.26) * (1.0 - ramp(k, 0.56, 0.82));
                to = (to.0.slerp(hand(Vec3::new(0.15, -0.20, -0.97), Vec3::NEG_Y), on), to.1.lerp(own(top) + Vec3::new(-0.20, 0.035, 0.06), on));
            }
            if m.over > CHANGE && u < 1.0 {
                let b = m.let_go[i];
                to = (b.0.slerp(to.0, u), b.1.lerp(to.1, u));
            }
            m.palms[i] = to;
            let a = ARM[i];
            let (r, p) = sk.at[a + 2];
            let pole = sk.at[a].0 * Vec3::Y;
            let out = if i == 0 { -1.0 } else { 1.0 };
            let elbow = Vec3::new(0.75 * out, -1.0, 0.15).lerp(Vec3::new(0.95 * out, -1.0, -0.10), prone);
            sk.reach(a, p.lerp(to.1, k), pole.lerp(elbow, k));
            sk.set_rot(a + 2, r.slerp(to.0, k));
        }
    }
    gun
}

// ---------------------------------------------------------------------------------------------
// In the game

/// On a scav: its bones, what they hang from, and how it's moving.
#[derive(Component)]
pub struct Limbs {
    bones: [Entity; N],
    base: Bone,
    pub motion: Motion,
    /// Shots and hits already felt, and how long since the last shot.
    felt: (u32, u32),
    since: f32,
    /// Nothing on the gun is out of its place.
    still: bool,
    /// The hammer they're given the first time they need one.
    tool: Option<Entity>,
    /// How they had themselves while they were still up, and how long they've been going down.
    last: [Bone; N],
    gone: f32,
    /// They've been seen moving, so `last` is how they really are.
    seen: bool,
    /// Falling, or lying where they fell.
    doll: Option<Box<Fallen>>,
}

/// Somebody who's gone down (ragdoll.rs), how they were as it happened, and what's round them.
struct Fallen {
    doll: Doll,
    first: Skeleton,
    root: Vec3,
    turn: Quat,
    about: Vec<crate::physics::Collider>,
    /// Seconds until what's round them is looked at again.
    due: f32,
}

/// How long it takes a body to give up what it was doing and fall.
const LETS_GO: f32 = 0.26;

/// What a hammer's made of: its handle and its head, along the way it points.
#[derive(Resource)]
struct Hammer([(Handle<Mesh>, Handle<StandardMaterial>, Transform); 3]);

fn forge(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let mut mat = |c: Color, metallic: f32, perceptual_roughness: f32| mats.add(StandardMaterial { base_color: c, metallic, perceptual_roughness, ..default() });
    let (ash, steel) = (mat(Color::srgb(0.46, 0.33, 0.20), 0.0, 0.7), mat(Color::srgb(0.30, 0.30, 0.31), 0.8, 0.42));
    // (It points along -z, and strikes with what's below.)
    let shaft = Transform::from_xyz(0.0, 0.0, -HAMMER * 0.5 + 0.02).with_rotation(Quat::from_rotation_x(FRAC_PI_2)).with_scale(Vec3::new(1.0, 1.0, 1.25));
    commands.insert_resource(Hammer([
        (meshes.add(Capsule3d::new(0.0125, HAMMER + 0.10).mesh().longitudes(12).latitudes(6).build()), ash, shaft),
        (meshes.add(Cylinder::new(0.0155, 0.052).mesh().resolution(16).build()), steel.clone(), Transform::from_xyz(0.0, -0.022, -HAMMER)),
        (meshes.add(Cuboid::new(0.016, 0.066, 0.026)), steel, Transform::from_xyz(0.0, 0.030, -HAMMER - 0.004).with_rotation(Quat::from_rotation_x(0.35))),
    ]));
}

impl Limbs {
    /// They fall by themselves, and no clip's wanted for it.
    pub fn falls(&self) -> bool {
        self.seen
    }

    /// Find the bones of a body that has just loaded. `up` is each entity's parent.
    pub fn find(scav: Entity, names: impl Iterator<Item = (Entity, String)>, place: impl Fn(Entity) -> Option<(Option<Entity>, Transform)>) -> Option<Self> {
        let mut bones = [Entity::PLACEHOLDER; N];
        for (e, name) in names {
            if let Some(i) = BONES.iter().position(|b| b.0 == name) {
                bones[i] = e;
            }
        }
        if bones.contains(&Entity::PLACEHOLDER) {
            return None;
        }
        // Everything between the scav and the first bone stays where it is.
        let (mut at, mut e) = (Transform::IDENTITY, place(bones[0])?.0?);
        while e != scav {
            let (up, t) = place(e)?;
            at = t * at;
            e = up?;
        }
        let motion = Motion { clock: scav.index_u32() as f32 * 7.31 % 60.0, ..default() };
        Some(Self { bones, base: (at.rotation, at.translation), motion, felt: (0, 0), since: 9.0, still: true, tool: None, last: [(Quat::IDENTITY, Vec3::ZERO); N], gone: LETS_GO, seen: false, doll: None })
    }
}

/// The bones of a body that has loaded under `e`, and how they came.
pub fn bones_of(e: Entity, children: &Query<&Children>, names: &Query<&Name>, place: impl Fn(Entity) -> Option<(Option<Entity>, Transform)>) -> Option<([Entity; N], Skeleton)> {
    let bones = children.iter_descendants(e).filter_map(|b| Some((b, names.get(b).ok()?.to_string())));
    let l = Limbs::find(e, bones, &place)?;
    let local = l.bones.map(|b| place(b).map_or((Quat::IDENTITY, Vec3::ZERO), |(_, t)| (t.rotation, t.translation)));
    Some((l.bones, Skeleton::new(l.base, local)))
}

/// Somebody at the wheel of a pickup, for filming it from outside. Goes on what holds the body, which
/// is a child of the truck; then their bones, once they've been found, and how those came.
#[derive(Component, Default)]
pub struct AtTheWheel(Option<([Entity; N], Skeleton)>);

/// On the other side of the cab, with nothing to hold on to.
#[derive(Component)]
pub struct Beside;

impl Skeleton {
    /// Bend and shift the back so that the neck comes to `to`.
    pub fn crane(&mut self, to: Vec3) {
        let (a, b) = (self.pos(NECK) - self.pos(SPINE1), to - self.pos(SPINE1));
        self.turn(SPINE1, Quat::from_rotation_arc(a.normalize_or(Vec3::Y), b.normalize_or(Vec3::Y)));
        self.set_pos(SPINE1, self.pos(SPINE1) + to - self.pos(NECK));
    }

    /// Arms by the sides.
    pub fn arms_down(&mut self) {
        for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
            let a = ARM[i];
            let to = self.pos(a) + Vec3::new(0.07 * side, -0.52, -0.05);
            self.reach(a, to, Vec3::new(0.3 * side, 0.0, 1.0));
            self.set_rot(a + 2, hand(Vec3::new(0.0, -1.0, -0.1), Vec3::new(-side, 0.0, 0.0)));
        }
    }

    /// Sat with the eyes here and the hands there, `out` being the way out of the wheel.
    pub fn sit(&mut self, eye: Vec3, rim: [Vec3; 2], out: Vec3) {
        let feet = LEG.map(|l| self.at[l + 2].0);
        // Slumped back a little, so that the knees come to the front of the bench.
        self.turn(PELVIS, Quat::from_rotation_x(0.32));
        let by = eye + Vec3::Z * 0.08 - skull(self);
        self.set_pos(PELVIS, self.pos(PELVIS) + by);
        for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
            let (leg, arm) = (LEG[i], ARM[i]);
            self.reach(leg, eye + Vec3::new(0.12 * side, -1.00, -0.82), Vec3::new(0.15 * side, 1.0, -0.4));
            self.set_rot(leg + 2, feet[i]);
            self.reach(arm, rim[i] + out * 0.07 - Vec3::Y * 0.04, Vec3::new(0.7 * side, -1.0, 0.3));
            self.set_rot(arm + 2, hand(Vec3::new(-0.3 * side, 0.7, -0.6), -out));
        }
    }
}

fn sit_at_wheels(
    mut commands: Commands,
    mut drivers: Query<(Entity, &mut AtTheWheel, &ChildOf, Has<Beside>)>,
    trucks: Query<&crate::drive::Truck>,
    (children, names): (Query<&Children>, Query<&Name>),
    mut places: Query<(Option<&ChildOf>, &mut Transform)>,
) {
    for (e, mut d, up, beside) in &mut drivers {
        let Ok(t) = trucks.get(up.parent()) else { continue };
        if d.0.is_none() {
            d.0 = bones_of(e, &children, &names, |b| places.get(b).ok().map(|(p, t)| (p.map(|p| p.parent()), *t)));
            // (They're somewhere else entirely until they've been sat down.)
            commands.entity(e).insert(if d.0.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        }
        let Some((bones, rest)) = &d.0 else { continue };
        let mut sk = rest.clone();
        let (rim, out) = t.rim();
        if beside {
            sk.sit(crate::drive::EYE * Vec3::new(-1.0, 1.0, 1.0), crate::drive::LAP, Vec3::Y);
        } else {
            sk.sit(crate::drive::EYE, rim, out);
        }
        for (b, (r, p)) in bones.iter().zip(sk.local) {
            if let Ok((_, mut t)) = places.get_mut(*b) {
                (t.rotation, t.translation) = (r, p);
            }
        }
    }
}

pub struct LimbsPlugin;

impl Plugin for LimbsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, forge);
        app.add_systems(PostUpdate, sit_at_wheels.before(TransformSystems::Propagate));
        app.add_systems(PostUpdate, move_bodies.after(bevy::app::AnimationSystems).before(TransformSystems::Propagate));
    }
}

/// How far a gun comes back into the shoulder.
fn shove(kind: HandKind) -> f32 {
    match kind.like() {
        HandKind::Mr133 | HandKind::Saiga12 => 0.075,
        k if k.is_handgun() => 0.040,
        HandKind::Vss => 0.022,
        _ => 0.030,
    }
}

/// The middle of the head: the bone's at the bottom of it.
pub fn skull(sk: &Skeleton) -> Vec3 {
    sk.pos(HEAD) + (sk.pos(HEAD) - sk.pos(NECK)).normalize_or(Vec3::Y).lerp(Vec3::Y, 0.5) * 0.09
}

/// Somebody dead falls, or goes on lying there. Says where their middle has got to.
fn go_down(l: &mut Limbs, s: &Scav, root: &Transform, who: Entity, terrain: &Terrain, colliders: &Colliders, bones: &mut Query<(&mut Transform, Option<&mut Visibility>), Without<Scav>>, dt: f32) -> Option<Vec3> {
    let turn = Quat::from_rotation_y(s.yaw);
    let (base, last) = (l.base, l.last);
    let f = l.doll.get_or_insert_with(|| {
        let first = Skeleton::new(base, last);
        let (from, hard, part) = s.blow();
        let way = (root.translation + Vec3::Y * 1.2 - from).normalize_or_zero();
        let blow = Blow { way, hard, part };
        let doll = Doll::new(&first, root.translation, turn, s.moving(), blow, who.index_u32() as f32 * 1.37 + s.yaw);
        Box::new(Fallen { doll, first, root: root.translation, turn, about: Vec::new(), due: 0.0 })
    });
    if f.doll.done() {
        return None;
    }
    f.due -= dt;
    if f.due <= 0.0 {
        f.due = 0.2;
        f.about = crate::ragdoll::about(f.doll.middle(), colliders);
    }
    let about = &f.about;
    f.doll.step(dt, &|p, r| crate::ragdoll::out_of(p, r, terrain, about));
    // The spot you search them at goes with them.
    let mid = f.doll.middle();
    let floor = terrain.height(mid.x, mid.z);
    let floor = colliders.floor_under(Vec3::new(mid.x, mid.y + 0.2, mid.z), 0.2, 0.1).map_or(floor, |y| y.max(floor));
    let at = Vec3::new(mid.x, floor.min(mid.y), mid.z);
    let sk = f.doll.pose(&f.first, f.root, f.turn, at, turn);
    for (e, (r, t)) in l.bones.iter().zip(sk.local).skip(1) {
        if let Ok((mut b, _)) = bones.get_mut(*e) {
            (b.rotation, b.translation) = (r, t);
        }
    }
    Some(at)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn move_bodies(
    mut commands: Commands,
    kit: Res<Hammer>,
    time: Res<Time>,
    terrain: Res<Terrain>,
    colliders: Res<Colliders>,
    mut scavs: Query<(Entity, &mut Transform, &mut Scav, &mut HeldGun, Option<&mut Limbs>, Option<&crate::ai::ScavRig>, Option<&LootBox>)>,
    mut others: Query<(&mut Transform, Option<&mut Visibility>), Without<Scav>>,
    (children, parts): (Query<&Children>, Query<&crate::gun_anim::TheirPart>),
) {
    let dt = time.delta_secs();
    for (who, mut root, mut s, mut held, limbs, rig, body) in &mut scavs {
        if s.dead {
            held.fall(&root, &s, body, &terrain, &mut others, dt);
            if let Some(mut l) = limbs {
                if l.seen {
                    if let Some(at) = go_down(&mut l, &s, &root, who, &terrain, &colliders, &mut others, dt) {
                        *root = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(s.yaw));
                    }
                    continue;
                }
            // They go down from however they were standing, not from the way the clip begins.
                if l.gone >= LETS_GO {
                    continue;
                }
                l.gone += dt;
                let k = crate::terrain::smoothstep(0.0, LETS_GO, l.gone);
                let l = &*l;
                for (e, was) in l.bones.iter().zip(&l.last).skip(1) {
                    if let Ok((mut t, _)) = others.get_mut(*e) {
                        (t.rotation, t.translation) = (was.0.slerp(t.rotation, k), was.1.lerp(t.translation, k));
                    }
                }
            }
            continue;
        }
        let (Some(mut l), Some(rig)) = (limbs, rig) else { continue };
        let l = &mut *l;
        let mut local = [(Quat::IDENTITY, Vec3::ZERO); N];
        let all = local.iter_mut().zip(&l.bones).all(|(b, e)| others.get(*e).map(|(t, _)| *b = (t.rotation, t.translation)).is_ok());
        if !all {
            // The body's been swapped for another: its bones are looked up again (ai.rs).
            continue;
        }
        let mut sk = Skeleton::new(l.base, local);
        let kind = HandKind::from_item(s.weapon);
        let c = s.cue(rig.clip(), dt, root.translation, l.felt);
        l.felt = (s.shots, s.hits);
        let c = Cue { shot: c.shot.map(|_| shove(kind)), ..c };
        let ground = |p: Vec3| {
            let y = terrain.height(p.x, p.z);
            colliders.floor_under(Vec3::new(p.x, root.translation.y, p.z), 0.12, 0.5).map_or(y, |f| f.max(y)).clamp(root.translation.y - 0.45, root.translation.y + 0.45)
        };
        let gun = solve(&mut l.motion, &mut sk, &c, &ground);
        for (i, e) in l.bones.iter().enumerate().skip(1) {
            if let Ok((mut t, _)) = others.get_mut(*e) {
                (t.rotation, t.translation) = sk.local[i];
            }
        }
        (l.last, l.gone, l.seen) = (sk.local, 0.0, true);
        let turn = Quat::from_rotation_y(s.yaw);
        let at = Transform { translation: root.translation + turn * gun.1, rotation: turn * gun.0, ..default() };
        s.muzzle = Some(at.transform_point(crate::ai::muzzle(s.weapon, &s.mods)));
        s.hand = root.translation + turn * sk.pos(ARM[1] + 2);
        s.skull = turn * skull(&sk);
        s.tail = if l.motion.lie > 0.4 { turn * ((sk.pos(LEG[0] + 2) + sk.pos(LEG[1] + 2)) * 0.5).with_y(-0.12) } else { Vec3::ZERO };
        s.up = l.motion.up();
        if l.motion.landed > 0 {
            // A footstep to hear (audio.rs), as each foot comes down.
            s.walk = ((s.walk / 2.4).floor() + 1.0) * 2.4 + 0.01;
        }
        if l.motion.struck {
            s.taps += 1;
        }
        let building = l.motion.hold == Hold::Rest(Act::Build) && l.motion.since > 0.3;
        match l.tool.and_then(|t| others.get_mut(t).ok()) {
            Some((mut t, v)) => {
                if let Some(mut v) = v {
                    v.set_if_neq(if building { Visibility::Inherited } else { Visibility::Hidden });
                }
                if building {
                    let (r, wrist) = sk.at[ARM[1] + 2];
                    // Along the thumb, out of the bottom of the fist.
                    let (f, shaft) = (r * Vec3::X, r * Vec3::Z);
                    let at = Transform { translation: root.translation + turn * (wrist + f * 0.085 + r * Vec3::Y * 0.022), rotation: turn * laid(shaft, -f), ..default() };
                    *t = Transform::from_matrix(root.to_matrix().inverse() * at.to_matrix());
                }
            }
            None if building && l.tool.is_none() => {
                l.tool = Some(commands.spawn((Transform::default(), Visibility::Hidden, ChildOf(who))).with_children(|p| for (mesh, mat, at) in &kit.0 {
                    p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), *at));
                }).id());
            }
            None => {}
        }
        held.was = gun;
        if let Ok((mut t, v)) = others.get_mut(held.gun) {
            *t = at;
            if let Some(mut v) = v {
                v.set_if_neq(if s.sat { Visibility::Hidden } else { Visibility::Inherited });
            }
        }
        // The bolt flies back with each shot, and the magazine goes with the hand that has it.
        l.since = if c.shot.is_some() { 0.0 } else { l.since + dt };
        let works = if c.hold == Hold::Reload { crate::gun_anim::by_hand(kind, c.reload) } else { None };
        let cycling = l.since < if kind.pump() { 0.7 } else if kind.bolt() { 1.0 } else { 0.12 };
        if works.is_none() && !cycling && l.still {
            continue;
        }
        l.still = works.is_none() && !cycling;
        for e in children.iter_descendants(held.gun) {
            if let (Ok(part), Ok((mut t, _))) = (parts.get(e), others.get_mut(e)) {
                *t = crate::gun_anim::their_part(kind, part.0, works.as_ref(), l.since);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// The clips' bones next to their parents, from tools/scav_poses.py: name, frames, then a line
    /// of turns and places for each.
    fn clips() -> Vec<(String, Vec<[Bone; N]>)> {
        let text = include_str!("../tests/scav_poses.txt");
        let mut out: Vec<(String, Vec<[Bone; N]>)> = Vec::new();
        for line in text.lines() {
            if let Some(name) = line.strip_prefix('#') {
                out.push((name.trim().into(), Vec::new()));
                continue;
            }
            let v: Vec<f32> = line.split_whitespace().map(|x| x.parse().unwrap()).collect();
            let mut f = [(Quat::IDENTITY, Vec3::ZERO); N];
            for (b, x) in f.iter_mut().zip(v.chunks_exact(7)) {
                *b = (Quat::from_xyzw(x[0], x[1], x[2], x[3]).normalize(), Vec3::new(x[4], x[5], x[6]));
            }
            out.last_mut().unwrap().1.push(f);
        }
        out
    }

    fn body(clip: &[[Bone; N]], t: f32) -> Skeleton {
        let i = (t * 24.0) as usize % clip.len();
        Skeleton::new((Quat::from_rotation_y(PI), Vec3::ZERO), clip[i])
    }

    /// One thing to do for a while.
    struct Bit {
        secs: f32,
        clip: &'static str,
        /// Right and forward, m/s, and turning left, rad/s.
        go: Vec2,
        spin: f32,
        cue: Cue,
        fire: f32,
        hit: Option<(Vec3, f32, Part)>,
        /// Climb over something this high instead of going anywhere.
        over: f32,
    }

    fn bit(secs: f32, go: Vec2) -> Bit {
        Bit { secs, clip: "aim", go, spin: 0.0, cue: Cue { step: true, hold: Hold::Aim, ..default() }, fire: 0.0, hit: None, over: 0.0 }
    }

    /// Play them one after another, and look at every frame.
    fn play(bits: &[Bit], fps: f32, mut see: impl FnMut(&Cue, &Motion, &Skeleton, Bone, Bone)) {
        let clips = clips();
        let mut m = Motion::default();
        let (mut pos, mut yaw, mut t, mut last) = (Vec3::ZERO, 0.0f32, 0.0f32, None::<[Bone; N]>);
        for b in bits {
            let clip = &clips.iter().find(|c| c.0 == b.clip).unwrap_or_else(|| panic!("no {}", b.clip)).1;
            let n = (b.secs * fps) as usize;
            let v = crate::player::Vault { from: pos, over: pos.y + b.over + 0.06, to: pos + Quat::from_rotation_y(yaw) * Vec3::NEG_Z * 0.95, t: 0.0, secs: b.secs };
            for i in 0..n {
                let dt = 1.0 / fps;
                let u = i as f32 / n as f32;
                yaw += b.spin * dt;
                pos += Quat::from_rotation_y(yaw) * Vec3::new(b.go.x, 0.0, -b.go.y) * dt;
                let v = crate::player::Vault { t: u * b.secs, ..v };
                if b.over > 0.0 {
                    pos = if i + 1 == n { v.to } else { v.at() };
                }
                t += dt;
                let mut sk = body(clip, t);
                // The game blends from clip to clip.
                let since = i as f32 * dt / 0.25;
                if let Some(l) = last.filter(|_| since < 1.0) {
                    for (a, b) in sk.local.iter_mut().zip(&l) {
                        *a = (b.0.slerp(a.0, since), b.1.lerp(a.1, since));
                    }
                    sk.settle(0);
                }
                let raw = sk.local;
                let shot = (b.fire > 0.0 && (i as f32 * dt / b.fire).fract() < dt / b.fire).then_some(0.03);
                let c = Cue { dt, pos, yaw, shot, hit: b.hit.filter(|_| i == 0), reload: u, heal: u, throw: u, climb: (b.over > 0.0).then(|| (u, v.top())), ..b.cue };
                let at = sk.pos(PELVIS);
                let gun = solve(&mut m, &mut sk, &c, &|_| 0.0);
                see(&c, &m, &sk, gun, (Quat::IDENTITY, at));
                if i + 1 == n {
                    last = Some(raw);
                }
            }
        }
    }

    fn drill() -> Vec<Bit> {
        let aim = Cue { step: true, hold: Hold::Aim, ..default() };
        vec![
            bit(0.8, Vec2::ZERO),
            bit(1.6, Vec2::new(-1.9, 0.0)),
            bit(1.6, Vec2::new(1.9, 0.0)),
            bit(1.5, Vec2::new(0.0, -1.7)),
            bit(1.5, Vec2::new(0.0, 1.8)),
            Bit { fire: 0.1, ..bit(0.6, Vec2::ZERO) },
            Bit { spin: 1.4, ..bit(1.4, Vec2::ZERO) },
            Bit { cue: Cue { crouch: true, ..aim }, fire: 0.35, ..bit(1.6, Vec2::ZERO) },
            Bit { cue: Cue { crouch: true, hold: Hold::Reload, ..aim }, ..bit(3.2, Vec2::ZERO) },
            bit(0.6, Vec2::new(3.1, 0.3)),
            bit(0.7, Vec2::new(-2.7, 0.0)),
            bit(0.5, Vec2::ZERO),
            bit(1.0, Vec2::new(-1.6, 2.4)),
            Bit { cue: Cue { hold: Hold::Ready, ..aim }, ..bit(0.9, Vec2::ZERO) },
            Bit { cue: Cue { crouch: true, hold: Hold::Ready, ..aim }, ..bit(0.9, Vec2::ZERO) },
            Bit { cue: Cue { crouch: true, hold: Hold::Blind, ..aim }, fire: 0.1, ..bit(1.6, Vec2::ZERO) },
            Bit { cue: Cue { crouch: true, hold: Hold::Heal, ..aim }, ..bit(3.0, Vec2::ZERO) },
            Bit { cue: Cue { crouch: true, ..aim }, ..bit(1.2, Vec2::new(-1.4, 0.5)) },
            Bit { hit: Some((Vec3::Z, 1.0, Part::Chest)), ..bit(1.2, Vec2::ZERO) },
            Bit { cue: Cue { hold: Hold::Throw, ..aim }, ..bit(1.0, Vec2::ZERO) },
            Bit { cue: Cue { pitch: 0.4, ..aim }, ..bit(0.8, Vec2::ZERO) },
            Bit { clip: "carry_run", cue: Cue { step: false, hold: Hold::Carry, carry: (Vec3::new(0.13, -0.17, -0.25), 0.95, 0.35), ..aim }, ..bit(1.5, Vec2::new(0.0, 4.2)) },
            bit(1.2, Vec2::new(0.8, 1.2)),
        ]
    }

    /// Shot standing, running, kneeling and on a bank: they go down, stay in one piece, end up lying on
    /// the ground and not in it, and stop.
    #[test]
    fn the_dead_fall_down() {
        let clips = clips();
        let mut out = std::env::var("FALLS").ok().map(|p| std::fs::File::create(p).unwrap());
        let kneel = {
            let mut last = None;
            play(&[Bit { cue: Cue { crouch: true, step: true, hold: Hold::Aim, ..default() }, ..bit(1.2, Vec2::ZERO) }], 60.0, |_, _, sk, _, _| last = Some(sk.clone()));
            last.unwrap()
        };
        let clip = |name: &str, t: f32| body(&clips.iter().find(|c| c.0 == name).unwrap().1, t);
        let still = Vec3::ZERO;
        let cases = [
            ("front", clip("aim", 0.1), still, Vec3::Z, Part::Chest, 0.0),
            ("back", clip("aim", 0.1), still, Vec3::NEG_Z, Part::Chest, 0.0),
            ("head", clip("aim", 0.3), still, Vec3::Z, Part::Head, 0.0),
            ("run", clip("carry_run", 0.2), Vec3::new(0.0, 0.0, -4.2), Vec3::X, Part::Chest, 0.0),
            ("kneel", kneel, still, Vec3::new(0.6, 0.0, 0.8), Part::RightArm, 0.0),
            ("bank", clip("aim", 0.2), still, Vec3::X, Part::LeftLeg, 0.45),
        ];
        for (name, first, going, way, part, slope) in cases {
            for seed in 0..5 {
                let ground = |x: f32| -x * slope;
                let n = Vec3::new(slope, 1.0, 0.0).normalize();
                let touch = |p: Vec3, r: f32| {
                    let up = ground(p.x) + r - p.y;
                    if up > 0.0 { p + n * up * n.y } else { p }
                };
                let mut doll = Doll::new(&first, Vec3::ZERO, Quat::IDENTITY, going, Blow { way, hard: 0.6, part }, seed as f32 * 3.7 + 1.0);
                // The first picture's just how they stood.
                let sk = doll.pose(&first, Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, Quat::IDENTITY);
                for i in 0..N {
                    assert!(sk.pos(i).distance(first.pos(i)) < 0.02 && sk.at[i].0.angle_between(first.at[i].0) < 0.05, "{name}: {} starts {:?}, was {:?}", BONES[i].0, sk.at[i], first.at[i]);
                }
                let (mut was, mut secs) = (sk, 0.0f32);
                while !doll.done() {
                    doll.step(1.0 / 60.0, &touch);
                    secs += 1.0 / 60.0;
                    let sk = doll.pose(&first, Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, Quat::IDENTITY);
                    for i in 0..N {
                        let p = sk.pos(i);
                        assert!(p.is_finite() && p.distance(was.pos(i)) < 0.22, "{name} {seed}, {secs:.2}: {} jumps from {} to {p}", BONES[i].0, was.pos(i));
                        assert!(p.y > ground(p.x) - 0.06, "{name} {seed}, {secs:.2}: {} is under the ground at {p}", BONES[i].0);
                    }
                    if let Some(f) = out.as_mut().filter(|_| seed < 2 && (secs * 60.0).round() as i32 % 6 == 0) {
                        let at: Vec<String> = (0..N).map(|i| sk.pos(i)).chain([skull(&sk)]).map(|p| format!("{:.3} {:.3} {:.3}", p.x, p.y, p.z)).collect();
                        writeln!(f, "{name}{seed} {secs:.2} {}", at.join(" ")).unwrap();
                    }
                    was = sk;
                }
                let high = |i: usize| was.pos(i).y - ground(was.pos(i).x);
                println!("{name} {seed}: {secs:.2} s, hips {:.2}, chest {:.2}, head {:.2}", high(PELVIS), high(SPINE2), high(HEAD));
                assert!(secs < if slope > 0.0 { 6.1 } else { 4.0 }, "{name} {seed} is still going after {secs}");
                assert!(high(PELVIS) < 0.32 && high(SPINE2) < 0.42 && high(HEAD) < 0.45, "{name} {seed} ends up propped");
            }
        }
    }

    /// A foot on the ground stays where it is; bodies don't jump; hands stay on the gun; knees
    /// don't lock; nothing goes under the floor.
    #[test]
    fn feet_stay_planted_and_nothing_jumps() {
        for fps in [24.0, 60.0] {
            let mut was: Option<([Vec3; N], [Option<Vec3>; 2], Vec3)> = None;
            let mut worst = (0.0f32, 0.0f32);
            let mut tall = (f32::MAX, 0.0f32);
            play(&drill(), fps, |c, m, sk, gun, _| {
                let turn = Quat::from_rotation_y(c.yaw);
                let world: [Vec3; N] = std::array::from_fn(|i| c.pos + turn * sk.pos(i));
                let planted = [0, 1].map(|i| (m.own >= 1.0 && m.feet[i].swing.is_none() && c.step).then(|| world[LEG[i] + 3]));
                if c.hold == Hold::Aim && m.arms >= 1.0 {
                    let up = skull(sk).y;
                    tall = (tall.0.min(up), tall.1.max(up));
                }
                for p in world {
                    assert!(p.is_finite() && p.y > -0.06, "a bone at {p} in {:?}", c.hold);
                }
                if let Some((before, feet, _)) = was {
                    for i in 0..2 {
                        if let (Some(a), Some(b)) = (feet[i], planted[i]) {
                            worst.0 = worst.0.max(a.with_y(0.0).distance(b.with_y(0.0)));
                        }
                    }
                    for i in 0..N {
                        let v = before[i].distance(world[i]) * fps;
                        // (Toes really are that quick in the recorded run.)
                        let clip = i >= LEG[0] && m.own < 1.0;
                        assert!(v < if clip { 24.0 } else { 17.0 }, "bone {i} jumps at {v:.1} m/s in {:?}", c.hold);
                        worst.1 = worst.1.max(v);
                    }
                }
                if !matches!(c.hold, Hold::Throw | Hold::Holster) && m.arms >= 1.0 {
                    let grip = gun.1 + gun.0 * ON_RIFLE[1].0;
                    let off = sk.pos(ARM[1] + 2).distance(grip);
                    // (In a reload it leaves the grip to work the bolt.)
                    let near = if c.hold == Hold::Reload { 0.25 } else { 0.03 };
                    assert!(off < near, "the right hand is {off:.3} m off the gun in {:?}", c.hold);
                }
                if matches!(c.hold, Hold::Aim) && m.arms >= 1.0 && m.since > CHANGE {
                    let guard = gun.1 + gun.0 * ON_RIFLE[0].0;
                    let off = sk.pos(ARM[0] + 2).distance(guard);
                    assert!(off < 0.05, "the left hand is {off:.3} m off the gun");
                }
                was = Some((world, planted, gun.1));
            });
            println!("{fps} fps: a planted foot slips at most {:.4} m a frame, and nothing moves faster than {:.1} m/s", worst.0, worst.1);
            println!("the middle of the head is {:.2} m up on one knee and {:.2} m standing", tall.0, tall.1);
            assert!((0.95..1.35).contains(&tall.0) && (1.5..1.75).contains(&tall.1), "{tall:?}");
            assert!(worst.0 < 0.02, "a planted foot slides {:.3} m", worst.0);
        }
    }

    /// Everything they pass the time with, one after another.
    fn at_ease() -> Vec<Bit> {
        let rest = |act| Cue { step: true, hold: Hold::Rest(act), ..default() };
        let still = |secs, cue| Bit { cue, ..bit(secs, Vec2::ZERO) };
        let bits = [bit(1.0, Vec2::ZERO), still(12.0, rest(Act::Sit)), bit(1.5, Vec2::ZERO), still(9.0, rest(Act::Warm)), still(9.0, rest(Act::Work)), still(9.0, rest(Act::Cook)), still(9.0, rest(Act::Build)), bit(1.0, Vec2::ZERO)];
        bits.into()
    }

    /// Down on to a log and up again without a jolt; feet out in front, hands somewhere sensible.
    #[test]
    fn they_sit_down_and_find_something_to_do() {
        let (mut was, mut seat, mut quick): (Option<[Vec3; N]>, f32, f32) = (None, 0.0, 0.0);
        play(&at_ease(), 60.0, |c, m, sk, _, _| {
            let now: [Vec3; N] = std::array::from_fn(|i| sk.pos(i));
            if let Some(b) = was {
                quick = (0..N).map(|i| b[i].distance(now[i]) * 60.0).fold(quick, f32::max);
            }
            was = Some(now);
            if m.sit >= 1.0 {
                seat = seat.max((sk.pos(PELVIS).y - SEAT.0).abs());
                for l in LEG {
                    assert!(now[l + 1].y > 0.36 && now[l + 1].z < now[PELVIS].z - 0.2, "a knee at {}", now[l + 1]);
                    assert!(now[l + 2].y < 0.2, "a foot at {}", now[l + 2]);
                }
            }
            if matches!(c.hold, Hold::Rest(_)) && m.since > 1.5 {
                for a in ARM {
                    let h = now[a + 2];
                    assert!((0.3..1.35).contains(&h.y) && h.z < now[PELVIS].z, "a hand at {h} in {:?}", c.hold);
                }
            }
        });
        assert!(seat < 0.06, "the seat is {seat:.2} m out");
        // That's the hands, snatching the gun back round for a fight.
        assert!(quick < 6.5, "something moves at {quick:.1} m/s");
    }

    /// To ground, shooting, reloading, crawling each way, and up again.
    fn over_the_wall() -> Vec<Bit> {
        let run = Cue { step: false, hold: Hold::Carry, carry: (Vec3::new(0.13, -0.17, -0.25), 0.95, 0.35), ..default() };
        let go = Cue { step: true, hold: Hold::Ready, ..default() };
        let mut all = vec![];
        for high in [0.6, 0.9, 1.15] {
            all.extend([
                Bit { clip: "carry_run", cue: run, ..bit(0.7, Vec2::new(0.0, 3.4)) },
                Bit { clip: "carry_run", cue: go, over: high, ..bit(1.35 * (0.42 + 0.3 * high), Vec2::ZERO) },
                Bit { clip: "carry_run", cue: run, ..bit(0.7, Vec2::new(0.0, 3.4)) },
                bit(0.6, Vec2::ZERO),
                Bit { cue: go, over: high, ..bit(1.35 * (0.42 + 0.3 * high), Vec2::ZERO) },
                bit(0.8, Vec2::ZERO),
            ]);
        }
        all
    }

    /// Over walls up to chest height, from a run and from a standstill: a hand on top, no foot through
    /// it, and nothing jumps.
    #[test]
    fn they_climb_over_walls() {
        let (mut was, mut quick, mut held): (Option<[Vec3; N]>, _, f32) = (None, (0.0f32, 0, 0.0f32), 9.0);
        play(&over_the_wall(), 60.0, |c, _, sk, _, _| {
            let turn = Quat::from_rotation_y(c.yaw);
            let now: [Vec3; N] = std::array::from_fn(|i| c.pos + turn * sk.pos(i));
            if let Some(b) = was {
                for i in 0..N {
                    let v = b[i].distance(now[i]) * 60.0;
                    if v > quick.0 && c.climb.is_some() {
                        quick = (v, i, c.climb.map_or(-1.0, |k| k.0));
                    }
                }
            }
            was = Some(now);
            assert!(now.iter().all(|p| p.is_finite() && p.y > -0.08), "{now:?}");
            let Some((k, top)) = c.climb else { return };
            for l in LEG {
                // Over the middle of it, that's where the wall is.
                let toe = now[l + 2];
                if (toe - top).with_y(0.0).length() < 0.14 {
                    assert!(toe.y > top.y + 0.02, "a foot goes through the wall at {k:.2}: {toe} under {top}");
                }
            }
            if (0.34..0.52).contains(&k) {
                held = held.min(1.0 / now[ARM[0] + 2].distance(top).max(0.01));
            }
        });
        println!("nothing moves faster than {:.1} m/s ({} at {:.2}), the hand is never more than {:.2} m from where it goes", quick.0, BONES[quick.1].0, quick.2, 1.0 / held);
        assert!(quick.0 < 13.0 && 1.0 / held < 0.45, "{quick:?} {held}");
    }

    fn on_their_front() -> Vec<Bit> {
        let lie = Cue { step: true, prone: true, crouch: true, hold: Hold::Aim, ..default() };
        vec![
            bit(0.8, Vec2::ZERO),
            Bit { cue: lie, ..bit(1.6, Vec2::ZERO) },
            Bit { cue: lie, fire: 0.1, ..bit(0.8, Vec2::ZERO) },
            Bit { cue: Cue { pitch: 0.3, ..lie }, spin: 0.6, ..bit(1.0, Vec2::ZERO) },
            Bit { cue: Cue { hold: Hold::Reload, ..lie }, ..bit(3.2, Vec2::ZERO) },
            Bit { cue: lie, ..bit(1.6, Vec2::new(0.0, 0.6)) },
            Bit { cue: Cue { hold: Hold::Carry, ..lie }, ..bit(2.0, Vec2::new(0.0, 0.6)) },
            Bit { cue: Cue { hold: Hold::Ready, ..lie }, ..bit(1.0, Vec2::ZERO) },
            Bit { cue: Cue { hold: Hold::Heal, ..lie }, ..bit(2.5, Vec2::ZERO) },
            Bit { cue: lie, ..bit(0.6, Vec2::ZERO) },
            bit(1.6, Vec2::ZERO),
        ]
    }

    /// Down flat with their head up and their gun clear of the ground, and up again without a jolt.
    #[test]
    fn they_lie_down_to_shoot() {
        let (mut was, mut quick, mut clear): (Option<[Vec3; N]>, _, f32) = (None, (0.0f32, 0), 9.0);
        play(&on_their_front(), 60.0, |c, m, sk, gun, _| {
            let now: [Vec3; N] = std::array::from_fn(|i| sk.pos(i));
            if let Some(b) = was {
                for i in 0..N {
                    let v = b[i].distance(now[i]) * 60.0;
                    if v > quick.0 {
                        quick = (v, i);
                    }
                }
            }
            was = Some(now);
            assert!(now.iter().all(|p| p.is_finite() && p.y > -0.06), "under the ground in {:?} at {:.2}: {now:?}", c.hold, m.lie);
            if m.lie >= 1.0 && m.since > 0.4 {
                let head = skull(sk);
                assert!((0.28..0.62).contains(&head.y) && head.z < -0.25, "a head at {head} in {:?}", c.hold);
                assert!(now[PELVIS].y < 0.2 && LEG.iter().all(|l| now[l + 2].y < 0.2 && now[l + 2].z > 0.6), "{now:?}");
                clear = clear.min(gun.1.y);
                let grip = gun.1 + gun.0 * ON_RIFLE[1].0;
                let off = now[ARM[1] + 2].distance(grip);
                assert!(off < if c.hold == Hold::Reload { 0.25 } else { 0.05 }, "the right hand is {off:.3} m off the gun in {:?}", c.hold);
                if c.hold == Hold::Aim {
                    assert!((gun.0 * Vec3::NEG_Z).y > -0.15, "aiming at the ground");
                }
            }
        });
        println!("nothing moves faster than {:.1} m/s ({}), and the grip is never lower than {clear:.2} m", quick.0, BONES[quick.1].0);
        assert!(quick.0 < 8.5 && clear > 0.10, "{quick:?} {clear}");
    }

    /// They really do step: both feet leave the ground in turn, in every direction.
    #[test]
    fn they_step_whichever_way_they_go() {
        for go in [Vec2::new(1.9, 0.0), Vec2::new(-1.9, 0.0), Vec2::new(0.0, -1.5), Vec2::new(0.0, 1.5), Vec2::new(1.2, 1.2)] {
            let (mut steps, mut up) = ([0; 2], [false; 2]);
            play(&[bit(3.0, go)], 60.0, |_, m, _, _, _| {
                for i in 0..2 {
                    let now = m.feet[i].swing.is_some();
                    steps[i] += (now && !up[i]) as i32;
                    up[i] = now;
                }
                assert!(m.feet.iter().any(|f| f.swing.is_none()), "both feet off the ground");
            });
            assert!(steps.iter().all(|s| (3..=10).contains(s)) && (steps[0] - steps[1]).abs() <= 1, "{go}: {steps:?}");
        }
    }

    /// `HOLDOUT_MOVES=<file>` writes the drill out bone by bone, for tools/scav_preview.py to draw.
    #[test]
    fn it_writes_the_drill() {
        let Ok(path) = std::env::var("HOLDOUT_MOVES") else { return };
        let mut f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
        let which = if std::env::var("HOLDOUT_AT_EASE").is_ok() { at_ease() } else if std::env::var("HOLDOUT_LYING").is_ok() { on_their_front() } else if std::env::var("HOLDOUT_CLIMBING").is_ok() { over_the_wall() } else { drill() };
        play(&which, 24.0, |c, _, sk, gun, _| {
            let turn = Quat::from_rotation_y(c.yaw);
            let mut row = vec![format!("{:?}", c.hold)];
            for (r, p) in sk.at.iter().copied().chain([gun]) {
                let (r, p) = (turn * r, c.pos + turn * p);
                row.extend([r.x, r.y, r.z, r.w, p.x, p.y, p.z].map(|v| format!("{v:.5}")));
            }
            writeln!(f, "{}", row.join(" ")).unwrap();
        });
    }
}
