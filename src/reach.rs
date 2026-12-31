//! Your left hand going out to the things you use: a door's handle, the lid of a box, a plant, a
//! switch, the water. What you asked for happens when the hand gets there, a fifth of a second
//! after the key. Off a gun it's the hand that was on the gun; otherwise it comes up from your side.

use crate::{Interact, UiMode, gun_anim::LeftArm, player::PlayerCamera, weapons::{HandKind, Hands, ViewModel, ViewRoot}};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::PI;

/// How a hand goes about it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How {
    /// Takes hold, and pushes or pulls: doors.
    Handle,
    /// Lifts a lid or a flap, or a coat.
    Open,
    /// Takes hold low down and pulls up.
    Pick,
    /// One push of a finger or a flick of a switch.
    Press,
    /// A key going in and turning.
    Key,
    /// Down into the water and up.
    Dip,
    /// Flat on top of something, taking your weight as you go over it.
    Brace,
    /// Up to your own forehead, to swing the night goggles down or back up.
    Lower,
    Raise,
}

impl How {
    pub fn of(kind: Interact) -> Option<Self> {
        Some(match kind {
            Interact::Door | Interact::Drive => How::Handle,
            Interact::Loot | Interact::Workbench | Interact::SleepingBag | Interact::Bunk | Interact::Help => How::Open,
            Interact::Fiber | Interact::Take | Interact::Wear | Interact::Farm => How::Pick,
            Interact::Lantern | Interact::Generator | Interact::Floodlight | Interact::Radio | Interact::Errand | Interact::Refuel | Interact::Mend | Interact::Train | Interact::Station => How::Press,
            Interact::RainBarrel => How::Dip,
            Interact::Talk => return None,
        })
    }

    /// Seconds it takes, and how many of them pass before it touches.
    fn secs(self) -> (f32, f32) {
        match self {
            How::Handle => (0.68, 0.21),
            How::Open => (0.60, 0.22),
            How::Pick => (0.78, 0.30),
            How::Press => (0.55, 0.20),
            How::Key => (1.05, 0.60),
            How::Dip => (0.95, 0.42),
            How::Brace => (0.62, 0.13),
            How::Lower | How::Raise => (1.02, GRAB),
        }
    }
}

/// How long a hand takes to get hold of the goggles on your forehead.
pub const GRAB: f32 = 0.24;

struct Act {
    how: How,
    /// The thing, and what it is; nothing for the lake.
    what: Option<(Entity, Interact)>,
    at: Vec3,
    t: f32,
    touched: bool,
    /// Held still, to be looked at.
    pinned: bool,
}

#[derive(Resource, Default)]
pub struct Reach {
    act: Option<Act>,
    /// What the hand got to this frame.
    pub touch: Option<Option<(Entity, Interact)>>,
}

impl Reach {
    pub fn on(&self) -> bool {
        self.act.is_some()
    }

    /// Off goes the hand, to a place in the world.
    pub fn start(&mut self, how: How, what: Option<(Entity, Interact)>, at: Vec3) {
        self.act = Some(Act { how, what, at, t: 0.0, touched: false, pinned: false });
    }

    /// Hold it so far through, for looking at (devview.rs): `word` is one of the ways above.
    pub fn pin(&mut self, word: &str, u: f32, at: Vec3) {
        let all = [How::Handle, How::Open, How::Pick, How::Press, How::Key, How::Dip, How::Brace, How::Lower, How::Raise];
        if let Some(how) = all.into_iter().find(|h| format!("{h:?}").eq_ignore_ascii_case(word)) {
            self.act = Some(Act { how, what: None, at, t: u * how.secs().0, touched: true, pinned: true });
        }
    }

    /// Where the hand is, as you see it: next to your eyes, looking along -Z. With it, how far it
    /// is from its place on a gun (0) to being out on its own (1).
    pub fn hand(&self, eye: &GlobalTransform) -> Option<(Vec3, Quat, f32)> {
        let a = self.act.as_ref()?;
        let to = eye.affine().inverse().transform_point3(a.at);
        Some(pose(a.how, to, a.t))
    }
}

/// 0 before `a`, 1 after `b`, easing in between.
fn ramp(x: f32, a: f32, b: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where a hand waits, out of sight by your side.
const SIDE: Vec3 = Vec3::new(-0.24, -0.46, -0.16);

/// Which way the forearm runs back from the hand. The hand rolls about it.
const FOREARM: Vec3 = Vec3::new(-0.36, -0.36, 0.86);

fn pose(how: How, to: Vec3, t: f32) -> (Vec3, Quat, f32) {
    let (secs, touch) = how.secs();
    if matches!(how, How::Lower | How::Raise) {
        return brow(how == How::Lower, t, secs);
    }
    // An arm's length towards it, and never behind you or off to the right.
    let way = Vec3::new(to.x.clamp(-0.5, 0.35), to.y, to.z.min(-0.25));
    // (Any further and the end of your sleeve comes into sight.)
    let far = way.length().min(0.52);
    let way = way.normalize();
    let spot = Vec3::new(way.x * far - 0.02, (way.y * far).max(-0.36), way.z * far);
    let out = ramp(t, 0.0, touch) * (1.0 - ramp(t, touch + (secs - touch) * 0.35, secs));
    let after = t - touch;
    // What it does once it's there.
    let k = |a: f32, b: f32| ramp(after, a, b);
    let (shift, turn) = match how {
        How::Handle => (Vec3::new(0.05, -0.01, -0.10) * k(0.0, 0.22), Vec3::new(0.0, 0.0, -0.5) * k(-0.08, 0.05)),
        How::Open => (Vec3::new(0.0, 0.07, 0.05) * k(0.0, 0.20), Vec3::new(0.45, 0.0, 0.0) * k(0.0, 0.18)),
        How::Pick => (Vec3::new(0.0, 0.10, 0.12) * k(0.05, 0.22), Vec3::new(0.3, 0.0, 0.0) * k(0.05, 0.2)),
        How::Press => (Vec3::new(0.0, 0.0, -0.035) * (k(-0.05, 0.03) - k(0.03, 0.12)), Vec3::ZERO),
        How::Key => (Vec3::ZERO, Vec3::new(0.0, 0.0, 1.1) * k(-0.25, -0.02)),
        How::Brace | How::Lower | How::Raise => (Vec3::ZERO, Vec3::new(0.25, 0.0, 0.0) * k(0.0, 0.3)),
        How::Dip => (Vec3::new(0.0, -0.05, 0.02) * (k(-0.1, 0.05) - k(0.1, 0.3)), Vec3::new(-0.3, 0.0, 0.5) * k(-0.1, 0.1)),
    };
    // Palm down on a handle, up under a lid or in the water, and to the side with a key.
    let roll = match how {
        How::Handle | How::Pick | How::Brace | How::Lower | How::Raise => 2.6,
        How::Press => 2.2,
        How::Open | How::Key => 1.2,
        How::Dip => 0.2,
    };
    // (A key and a handle turn with the wrist, about the forearm: swinging the elbow round instead
    // would bring the sleeve up in front of your eyes.)
    let held = Quat::from_axis_angle(FOREARM.normalize(), roll + turn.z) * Quat::from_euler(EulerRot::XYZ, turn.x, turn.y, 0.0);
    (spot + shift, held, out)
}

/// The hand on the goggles: up past the side of your face to the edge of what you can see, down
/// or up with them as they swing, and away.
fn brow(down: bool, t: f32, secs: f32) -> (Vec3, Quat, f32) {
    let out = ramp(t, 0.0, GRAB) * (1.0 - ramp(t, GRAB + 0.34, secs));
    let along = ramp(t, GRAB, GRAB + 0.34);
    let low = if down { along } else { 1.0 - along };
    let at = Vec3::new(-0.085, 0.115, -0.25).lerp(Vec3::new(-0.085, 0.015, -0.27), low);
    let arm = Vec3::new(-0.50, -0.84, 0.20).normalize();
    let turn = Quat::from_axis_angle(arm, 1.2 + PI) * Quat::from_rotation_arc(FOREARM.normalize(), arm);
    (at, Quat::from_rotation_x(0.35 * low) * turn, out)
}

/// The hand that comes up when there isn't one on a gun.
#[derive(Component)]
pub struct FreeHand;

pub struct ReachPlugin;

impl Plugin for ReachPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Reach>().add_systems(Update, (advance.before(crate::player::interact), furnish, show.after(crate::gun_anim::animate).after(crate::weapons::animate_view_model)));
    }
}

fn advance(time: Res<Time>, mode: Res<UiMode>, players: Query<&crate::player::Player>, mut r: ResMut<Reach>) {
    let r = &mut *r;
    r.touch = None;
    // Setting off over something: a hand goes to the top of it, a little to the left.
    if let Some(v) = players.single().ok().and_then(|p| p.vault).filter(|v| v.t < 0.1 && r.act.is_none()) {
        let way = (v.to - v.from).with_y(0.0).normalize_or_zero();
        r.start(How::Brace, None, (v.from + way * 0.5 + way.cross(Vec3::NEG_Y) * 0.16).with_y(v.over - 0.02));
    }
    let Some(a) = r.act.as_mut().filter(|a| !a.pinned) else { return };
    // (With a box open, the hand stays in it.)
    let (secs, touch) = a.how.secs();
    if *mode == UiMode::Play || !a.touched {
        a.t += time.delta_secs();
    }
    if !a.touched && a.t >= touch {
        a.touched = true;
        if *mode == UiMode::Play && !matches!(a.how, How::Brace | How::Lower | How::Raise) {
            r.touch = Some(a.what);
        }
    }
    if a.t >= secs || *mode == UiMode::Dead {
        r.act = None;
    }
}

fn furnish(mut commands: Commands, root: Query<Entity, With<ViewRoot>>, lefts: Query<(&LeftArm, &Mesh3d, &MeshMaterial3d<StandardMaterial>)>, made: Query<(), With<FreeHand>>) {
    let (Ok(root), Some((left, hand, sleeve)), true) = (root.single(), lefts.iter().find(|l| l.0.kind == HandKind::Ak74m && !l.0.fist), made.is_empty()) else { return };
    let straight = Quat::from_rotation_arc(left.forearm, FOREARM.normalize());
    commands.spawn((FreeHand, Transform::default(), Visibility::Hidden, ChildOf(root))).with_child((hand.clone(), sleeve.clone(), Transform::from_translation(straight * -left.anchor).with_rotation(straight), NotShadowCaster));
}

/// Puts the hand where it should be: the free one, or the one that was on the gun, on top of what
/// gun_anim.rs has it doing.
#[allow(clippy::type_complexity)]
fn show(
    reach: Res<Reach>,
    hands: Res<Hands>,
    mode: Res<UiMode>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
    root: Query<&Transform, (With<ViewRoot>, Without<FreeHand>, Without<LeftArm>, Without<ViewModel>)>,
    mut free: Query<(&mut Transform, &mut Visibility), With<FreeHand>>,
    mut arms: Query<(&LeftArm, &mut Transform, &ChildOf), Without<FreeHand>>,
    mut guns: Query<&mut Transform, (With<ViewModel>, Without<FreeHand>, Without<LeftArm>)>,
    parents: Query<&ChildOf>,
) {
    let (Ok((mut t, mut v)), Ok(eye), Ok(root)) = (free.single_mut(), cam.single(), root.single()) else { return };
    let pose = reach.hand(eye).filter(|_| *mode == UiMode::Play);
    let on_gun = on_gun(&hands);
    v.set_if_neq(if pose.is_some() && !on_gun { Visibility::Inherited } else { Visibility::Hidden });
    let Some((at, turn, out)) = pose else { return };
    let dip = Vec3::NEG_Y * 0.05 * (out * PI).sin();
    if !on_gun {
        *t = Transform { translation: SIDE.lerp(at, out) + dip, rotation: Quat::from_rotation_x(0.6 * (1.0 - out)) * turn, ..default() };
        return;
    }
    for (arm, mut t, up) in arms.iter_mut().filter(|a| a.0.kind == hands.kind && a.0.fist == hands.fist.is_some()) {
        let Some(vm) = std::iter::once(up.parent()).chain(parents.iter_ancestors(up.parent())).find(|e| guns.contains(*e)) else { continue };
        let Ok(mut gun) = guns.get_mut(vm) else { continue };
        // One hand's enough to hold it, though the muzzle sags.
        gun.translation += Vec3::new(0.02, -0.035, 0.03) * out;
        gun.rotation *= Quat::from_euler(EulerRot::XYZ, -0.12 * out, 0.0, -0.10 * out);
        let to_gun = (*root * *gun).compute_affine().inverse();
        let there = to_gun.transform_point3(at);
        // (Each gun has its own way of being held: the arm's straightened to the one `pose` knows.)
        let turned = Quat::from_mat3a(&to_gun.matrix3).normalize() * turn * Quat::from_rotation_arc(arm.forearm, FOREARM.normalize());
        let held = t.transform_point(arm.anchor);
        let rotation = t.rotation.slerp(turned, out);
        *t = Transform { translation: held.lerp(there, out) + dip - rotation * arm.anchor, rotation, ..default() };
    }
}

/// Whether there's a left hand on a gun to do it with.
pub fn on_gun(h: &Hands) -> bool {
    h.kind.is_gun() && h.busy < 0.3 && h.raise > 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_goes_out_smoothly_and_comes_back() {
        for how in [How::Handle, How::Open, How::Pick, How::Press, How::Key, How::Dip, How::Brace, How::Lower, How::Raise] {
            let (secs, touch) = how.secs();
            assert!(touch < 0.65 && touch < secs * 0.7, "{how:?} keeps you waiting");
            for to in [Vec3::new(0.0, 0.0, -1.5), Vec3::new(0.3, -1.4, -0.4), Vec3::new(-0.6, 0.3, 0.5)] {
                let at = |i: i32| {
                    let (p, _, out) = pose(how, to, secs * i as f32 / 200.0);
                    SIDE.lerp(p, out)
                };
                for i in 0..200 {
                    assert!(at(i).distance(at(i + 1)) < 0.03, "{how:?} jumps at {i}");
                    assert!(at(i).is_finite());
                }
                assert!(at(0).distance(SIDE) < 1e-3 && at(200).distance(SIDE) < 1e-3);
                assert!(pose(how, to, touch).2 > 0.99, "{how:?} isn't there when it touches");
            }
        }
    }
}
