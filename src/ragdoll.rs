//! How a body falls once there's nobody in it. No recorded clip: eighteen points with weight, held
//! apart by the bones between them, that drop, fold, hit whatever's there and come to rest. It
//! starts from exactly how they were standing and moving, with the push of the round that did it, so
//! nobody goes down the same way twice, and they lie along a kerb, down a bank or against a wall
//! as a body would.
//!
//! `Doll::step` is all of it, with no engine in sight. limbs.rs starts one, runs it and puts the
//! bones where it says until it's still.

use crate::{
    health::Part,
    limbs::{ARM, HEAD, LEG, NECK, PELVIS, SPINE1, SPINE2, Skeleton, skull},
    physics::{Collider, Colliders, Shape},
    terrain::Terrain,
};
use bevy::prelude::*;

/// Left and right hip, left and right shoulder, neck and head; then for each side the knee, ankle
/// and ball of the foot; then the elbow, wrist and fingertips.
const POINTS: usize = 18;
const HIP: [usize; 2] = [0, 1];
const SHOULDER: [usize; 2] = [2, 3];
const NAPE: usize = 4;
const SKULL: usize = 5;
const KNEE: [usize; 2] = [6, 9];
const ELBOW: [usize; 2] = [12, 15];
/// How thick each is, metres.
const THICK: [f32; POINTS] = [0.115, 0.115, 0.10, 0.10, 0.09, 0.105, 0.065, 0.055, 0.035, 0.065, 0.055, 0.035, 0.055, 0.05, 0.035, 0.055, 0.05, 0.035];
/// How heavy each is, kilos.
const HEAVY: [f32; POINTS] = [13.0, 13.0, 13.0, 13.0, 5.0, 5.5, 5.5, 3.0, 1.0, 5.5, 3.0, 1.0, 2.0, 1.2, 0.5, 2.0, 1.2, 0.5];

const STEP: f32 = 1.0 / 120.0;
const TURNS: usize = 8;
/// Nobody's still falling after this long.
const LONGEST: f32 = 6.0;

#[derive(Clone, Copy, Debug)]
struct Bone {
    a: usize,
    b: usize,
    /// How far apart they're kept: at least and at most.
    least: f32,
    most: f32,
}

#[derive(Clone, Debug)]
pub struct Doll {
    at: [Vec3; POINTS],
    was: [Vec3; POINTS],
    /// The way they stood when they were hit, which the bones are turned from.
    stood: [Vec3; POINTS],
    bones: Vec<Bone>,
    /// Time not yet stepped through, how long it's been going, and how long it's hardly moved.
    owed: f32,
    age: f32,
    still: f32,
}

/// Which way a body faces and lies, from its two hips and two shoulders: x to the right, y up the back.
fn frame(left: Vec3, right: Vec3, up: Vec3) -> Quat {
    let x = (right - left).normalize_or(Vec3::X);
    let y = up.reject_from_normalized(x).normalize_or(x.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

fn points(sk: &Skeleton) -> [Vec3; POINTS] {
    let mut p = [Vec3::ZERO; POINTS];
    for i in 0..2 {
        p[HIP[i]] = sk.pos(LEG[i]);
        p[SHOULDER[i]] = sk.pos(ARM[i]);
        for k in 0..3 {
            p[KNEE[i] + k] = sk.pos(LEG[i] + 1 + k);
        }
        p[ELBOW[i]] = sk.pos(ARM[i] + 1);
        p[ELBOW[i] + 1] = sk.pos(ARM[i] + 2);
        // The fingers, along the hand.
        p[ELBOW[i] + 2] = sk.pos(ARM[i] + 2) + sk.at[ARM[i] + 2].0 * Vec3::X * 0.13;
    }
    p[NAPE] = sk.pos(NECK);
    p[SKULL] = skull(sk);
    p
}

/// What did it: which way it was going, how hard (0 to 1), and where it went in.
#[derive(Clone, Copy, Debug)]
pub struct Blow {
    pub way: Vec3,
    pub hard: f32,
    pub part: Part,
}

impl Doll {
    /// From the way they are (`sk`, in their own space), where they are, and how fast they were going.
    pub fn new(sk: &Skeleton, root: Vec3, turn: Quat, going: Vec3, blow: Blow, seed: f32) -> Self {
        let stood = points(sk).map(|p| root + turn * p);
        let mut bones = Vec::new();
        let mut tie = |a: usize, b: usize, least: f32, most: f32| {
            let d = stood[a].distance(stood[b]).max(0.02);
            bones.push(Bone { a, b, least: d * least, most: d * most });
        };
        // The trunk gives a little, as a back does.
        tie(HIP[0], HIP[1], 1.0, 1.0);
        tie(SHOULDER[0], SHOULDER[1], 1.0, 1.0);
        for i in 0..2 {
            tie(HIP[i], SHOULDER[i], 0.90, 1.03);
            tie(HIP[i], SHOULDER[1 - i], 0.90, 1.03);
            tie(HIP[i], NAPE, 0.90, 1.03);
            tie(SHOULDER[i], NAPE, 1.0, 1.0);
            // The head lolls, but not through the chest or right round.
            tie(SHOULDER[i], SKULL, 0.72, 1.22);
            tie(HIP[i], SKULL, 0.80, 1.06);
        }
        tie(NAPE, SKULL, 1.0, 1.0);
        for i in 0..2 {
            let (h, k) = (HIP[i], KNEE[i]);
            for (a, b) in [(h, k), (k, k + 1), (k + 1, k + 2)] {
                tie(a, b, 1.0, 1.0);
            }
            let (s, e) = (SHOULDER[i], ELBOW[i]);
            for (a, b) in [(s, e), (e, e + 1), (e + 1, e + 2)] {
                tie(a, b, 1.0, 1.0);
            }
        }
        // Joints only go so far: a heel doesn't pass through the seat, nor a foot fold up the shin.
        let far = |a: usize, b: usize, c: usize| stood[a].distance(stood[b]) + stood[b].distance(stood[c]);
        for i in 0..2 {
            let (h, k, s, e) = (HIP[i], KNEE[i], SHOULDER[i], ELBOW[i]);
            for (a, b, c, least, most) in [(h, k, k + 1, 0.42, 0.995), (k, k + 1, k + 2, 0.80, 0.97), (s, e, e + 1, 0.36, 0.995), (e, e + 1, e + 2, 0.75, 1.0)] {
                let l = far(a, b, c);
                bones.push(Bone { a, b: c, least: l * least, most: l * most });
            }
            // Knees don't pass through each other, nor up into the ribs.
            let up = far(h, k, k + 1);
            bones.push(Bone { a: SHOULDER[i], b: k, least: up * 0.36, most: 9.0 });
        }
        bones.push(Bone { a: KNEE[0], b: KNEE[1], least: 0.13, most: 0.95 });
        bones.push(Bone { a: KNEE[0] + 1, b: KNEE[1] + 1, least: 0.10, most: 1.25 });
        // Whoever was sitting had joints further round than that already.
        for b in &mut bones {
            let d = stood[b.a].distance(stood[b.b]);
            (b.least, b.most) = (b.least.min(d), b.most.max(d));
        }

        let hit: &[(usize, f32)] = match blow.part {
            Part::Head => &[(SKULL, 1.0), (NAPE, 0.5)],
            Part::Belly => &[(HIP[0], 0.55), (HIP[1], 0.55), (SHOULDER[0], 0.2), (SHOULDER[1], 0.2)],
            Part::LeftArm => &[(SHOULDER[0], 0.9), (ELBOW[0], 1.0)],
            Part::RightArm => &[(SHOULDER[1], 0.9), (ELBOW[1], 1.0)],
            Part::LeftLeg => &[(KNEE[0], 1.0), (HIP[0], 0.4)],
            Part::RightLeg => &[(KNEE[1], 1.0), (HIP[1], 0.4)],
            _ => &[(SHOULDER[0], 0.75), (SHOULDER[1], 0.6), (NAPE, 0.7)],
        };
        let way = blow.way.normalize_or_zero();
        let odd = |k: f32| (seed * k).sin();
        let side = Vec3::new(-way.z, 0.0, way.x);
        // A round has nothing like the push of a car, whatever the films say: what it does is let go
        // of the strings.
        let shove = way * (0.7 + 1.5 * blow.hard) + side * 0.35 * odd(12.9);
        let was = std::array::from_fn(|i| {
            let mut v = going * if [SKULL, NAPE].contains(&i) { 1.05 } else if i >= KNEE[0] && i < ELBOW[0] { 0.75 } else { 1.0 };
            if let Some((_, k)) = hit.iter().find(|h| h.0 == i) {
                v += shove * *k;
            }
            // One leg goes before the other, and the knees go forwards.
            if i == KNEE[(odd(7.7) > 0.0) as usize] {
                v += turn * Vec3::new(0.2 * odd(3.1), 0.0, -1.1);
            } else if KNEE.contains(&i) {
                v += turn * Vec3::new(0.2 * odd(5.3), 0.0, -0.7);
            }
            stood[i] - v * STEP
        });
        Self { at: stood, was, stood, bones, owed: 0.0, age: 0.0, still: 0.0 }
    }

    /// It's come to rest.
    pub fn done(&self) -> bool {
        self.still > 0.4 || self.age > LONGEST
    }

    /// The middle of it.
    pub fn middle(&self) -> Vec3 {
        (self.at[HIP[0]] + self.at[HIP[1]] + self.at[SHOULDER[0]] + self.at[SHOULDER[1]]) * 0.25
    }

    /// Let it fall for `dt`. `touch` moves a ball out of whatever it's in.
    pub fn step(&mut self, dt: f32, touch: &dyn Fn(Vec3, f32) -> Vec3) {
        self.owed = (self.owed + dt).min(0.1);
        while self.owed >= STEP && !self.done() {
            self.owed -= STEP;
            self.age += STEP;
            self.once(touch);
        }
    }

    fn once(&mut self, touch: &dyn Fn(Vec3, f32) -> Vec3) {
        let mut moved = 0.0f32;
        for i in 0..POINTS {
            // Muscles don't go slack all at once, and a body isn't a bag of sticks: it's thick with itself.
            let v = ((self.at[i] - self.was[i]) * 0.992).clamp_length_max(9.0 * STEP);
            self.was[i] = self.at[i];
            self.at[i] += v + Vec3::NEG_Y * 9.81 * STEP * STEP;
        }
        for _ in 0..TURNS {
            for b in &self.bones {
                let d = self.at[b.b] - self.at[b.a];
                let l = d.length().max(1e-4);
                let want = l.clamp(b.least, b.most);
                if want != l {
                    let (wa, wb) = (1.0 / HEAVY[b.a], 1.0 / HEAVY[b.b]);
                    let by = d * ((l - want) / l / (wa + wb));
                    self.at[b.a] += by * wa;
                    self.at[b.b] -= by * wb;
                }
            }
            self.bend();
            for i in 0..POINTS {
                let out = touch(self.at[i], THICK[i]);
                let push = out - self.at[i];
                if push.length_squared() > 1e-10 {
                    self.at[i] = out;
                    // Cloth on the ground grips: what's left of the way it was sliding goes quickly.
                    let n = push.normalize();
                    let slid = (self.at[i] - self.was[i]).reject_from_normalized(n);
                    // (And holds altogether once it's all but stopped.)
                    self.was[i] += slid * if slid.length() < 0.12 * STEP { 1.0 } else { 0.28 };
                    let into = (self.at[i] - self.was[i]).dot(n);
                    if into > 0.0 {
                        // And nothing bounces.
                        self.was[i] += n * into;
                    }
                }
            }
        }
        for i in 0..POINTS {
            moved = moved.max(self.at[i].distance(self.was[i]));
        }
        if moved < 0.07 * STEP && self.age > 0.5 { self.still += STEP } else { self.still = 0.0 }
    }

    /// Which way the hips and the shoulders face.
    fn facing(p: &[Vec3; POINTS]) -> [Quat; 2] {
        let up = (p[SHOULDER[0]] + p[SHOULDER[1]] - p[HIP[0]] - p[HIP[1]]).normalize_or(Vec3::Y);
        [frame(p[HIP[0]], p[HIP[1]], up), frame(p[SHOULDER[0]], p[SHOULDER[1]], up)]
    }

    /// Knees bend back and elbows bend forwards, and not the other way.
    fn bend(&mut self) {
        let [hips, chest] = Self::facing(&self.at);
        for i in 0..2 {
            for (a, j, front) in [(HIP[i], KNEE[i], hips * Vec3::NEG_Z), (SHOULDER[i], ELBOW[i], chest * Vec3::new(if i == 0 { -0.5 } else { 0.5 }, -0.3, 0.8))] {
                let (top, end) = (self.at[a], self.at[j + 1]);
                let line = (end - top).normalize_or(Vec3::NEG_Y);
                let out = (self.at[j] - top).reject_from_normalized(line);
                let front = front.reject_from_normalized(line);
                let wrong = -out.dot(front.normalize_or_zero());
                // (Along its own length a limb can turn: only a joint well the wrong way is put right.)
                if wrong > 0.015 && front.length_squared() > 0.1 {
                    let by = front.normalize() * ((wrong - 0.015) * 0.1).min(0.0025);
                    self.at[j] += by;
                    self.at[a] -= by * 0.15;
                    self.at[j + 1] -= by * 0.25;
                }
            }
        }
    }

    /// Put the bones of somebody at `root`, facing `turn`, the way this lies. `first` is how they stood
    /// (as `sk` was for `new`, but with the root where it was then).
    pub fn pose(&self, first: &Skeleton, root0: Vec3, turn0: Quat, root: Vec3, turn: Quat) -> Skeleton {
        let mut sk = first.clone();
        let back = turn.inverse();
        // Everything's worked out in the world, then brought into their own space.
        let (hips0, chest0) = { let f = Self::facing(&self.stood); (f[0], f[1]) };
        let (hips1, chest1) = { let f = Self::facing(&self.at); (f[0], f[1]) };
        let (hips, chest) = (hips1 * hips0.inverse(), chest1 * chest0.inverse());
        let world0 = |i: usize| turn0 * first.at[i].0;
        let mid = |p: &[Vec3; POINTS]| (p[HIP[0]] + p[HIP[1]]) * 0.5;
        let seat = mid(&self.at) + hips * (root0 + turn0 * first.pos(PELVIS) - mid(&self.stood));
        sk.set_rot(PELVIS, back * hips * world0(PELVIS));
        sk.set_pos(PELVIS, back * (seat - root));
        for (i, k) in [(PELVIS + 1, 0.3), (SPINE1, 0.65), (SPINE2, 1.0)] {
            sk.set_rot(i, back * hips.slerp(chest, k) * world0(i));
        }
        // From one point to the next, turned as little as will do from how the bone before it is.
        let along = |a: usize, b: usize, from: Quat| {
            let was = from * (self.stood[b] - self.stood[a]);
            Quat::from_rotation_arc(was.normalize_or(Vec3::Y), (self.at[b] - self.at[a]).normalize_or(Vec3::Y)) * from
        };
        let head = along(NAPE, SKULL, chest);
        sk.set_rot(NECK, back * chest.slerp(head, 0.5) * world0(NECK));
        sk.set_rot(HEAD, back * head * world0(HEAD));
        for i in 0..2 {
            // (The collar bone comes just before each arm.)
            sk.set_rot(ARM[i] - 1, back * chest * world0(ARM[i] - 1));
            let mut q = chest;
            for (k, (a, b)) in [(SHOULDER[i], ELBOW[i]), (ELBOW[i], ELBOW[i] + 1), (ELBOW[i] + 1, ELBOW[i] + 2)].into_iter().enumerate() {
                q = along(a, b, q);
                sk.set_rot(ARM[i] + k, back * q * world0(ARM[i] + k));
            }
            let mut q = hips;
            for (k, (a, b)) in [(HIP[i], KNEE[i]), (KNEE[i], KNEE[i] + 1), (KNEE[i] + 1, KNEE[i] + 2)].into_iter().enumerate() {
                q = along(a, b, q);
                sk.set_rot(LEG[i] + k, back * q * world0(LEG[i] + k));
            }
            sk.set_rot(LEG[i] + 3, back * q * world0(LEG[i] + 3));
        }
        sk
    }
}

/// Move a ball out of the ground, floors, walls and furniture round it.
pub fn out_of(p: Vec3, r: f32, terrain: &Terrain, near: &[Collider]) -> Vec3 {
    let mut p = p;
    for c in near.iter().filter(|c| c.solid) {
        match c.shape {
            Shape::Cyl { r: wide, h } => {
                let o = p.xz() - c.pos.xz();
                let d = o.length();
                if d >= wide + r || p.y > c.pos.y + h + r || p.y < c.pos.y - r {
                    continue;
                }
                let over = c.pos.y + h + r - p.y;
                if over < wide + r - d && d < wide {
                    p.y += over;
                } else {
                    let to = c.pos.xz() + o.normalize_or(Vec2::X) * (wide + r);
                    (p.x, p.z) = (to.x, to.y);
                }
            }
            Shape::Box { half, yaw } => {
                let q = Quat::from_rotation_y(yaw);
                let l = q.inverse() * (p - c.pos);
                let nearest = l.clamp(-half, half);
                let gap = l - nearest;
                let d2 = gap.length_squared();
                if d2 >= r * r {
                    continue;
                }
                let to = if d2 > 1e-8 {
                    nearest + gap * (r / d2.sqrt())
                } else {
                    // Right inside it: out by the shortest way, and up before down.
                    let mut best = (half.y - l.y, Vec3::new(l.x, half.y + r, l.z));
                    for (d, to) in [(half.x - l.x.abs(), Vec3::new((half.x + r).copysign(l.x), l.y, l.z)), (half.z - l.z.abs(), Vec3::new(l.x, l.y, (half.z + r).copysign(l.z)))] {
                        if d < best.0 {
                            best = (d, to);
                        }
                    }
                    best.1
                };
                p = c.pos + q * to;
            }
        }
    }
    let up = terrain.height(p.x, p.z) + r - p.y;
    if up > 0.0 {
        // Out along the slope's own way up, so that they roll and slide down a bank.
        let n = terrain.normal(p.x, p.z);
        p += n * up * n.y;
    }
    p
}

/// What a body here could land on.
pub fn about(at: Vec3, colliders: &Colliders) -> Vec<Collider> {
    colliders.near(at.xz(), 2.6).into_iter().filter(|c| c.solid).collect()
}
