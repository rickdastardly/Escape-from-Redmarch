//! Working out. The punch bag, the weights and the pull-up bar you can put up in a base
//! (homestead.rs) train the skills that are about your body. Each repetition has a moment to give
//! it everything: a ring closes on another, and the nearer they are when you press, the more the
//! repetition is worth. Four good sets a day is as much as a body learns from.

use crate::{
    Notify, UiMode,
    audio::{Sfx, SfxKind},
    building::{Piece, Structure},
    deeds::Deed,
    fonts,
    guns::{ARMS, ViewArms},
    health::{Bleed, Body, Part},
    homestead::{BENCH_BAR, PULL_UP, PUNCH},
    player::{Player, PlayerCamera, Vitals},
    settings::{Action, Binds, key_name},
    sky::DayClock,
    skills::Skill,
    weapons::ViewRoot,
};
use bevy::{light::NotShadowCaster, mesh::VertexAttributeValues, prelude::*};

/// The part of a piece that moves when you use it: the bag, or the bar and its weights.
#[derive(Component)]
pub struct Moves;

/// Which parts those are.
pub fn moves(piece: Piece, stuff: crate::carpentry::Stuff) -> bool {
    use crate::carpentry::Stuff;
    match piece {
        Piece::PunchBag => stuff != Stuff::Planks,
        Piece::WeightBench => matches!(stuff, Stuff::Iron | Stuff::Paint),
        _ => false,
    }
}

/// Repetitions in a set.
fn set(piece: Piece) -> u32 {
    if piece == Piece::PunchBag { 20 } else { 10 }
}

/// How long the ring takes to close, and how long after that before the next one starts.
fn beat(piece: Piece, rep: u32) -> (f32, f32) {
    let quick = 1.0 - 0.018 * rep as f32;
    match piece {
        Piece::PunchBag => (0.62 * quick, 0.34),
        Piece::PullUpBar => (1.15 * quick, 1.05),
        _ => (1.3 * quick, 0.95),
    }
}

/// What a press is worth, `off` seconds from the moment the rings meet.
fn worth(off: f32) -> f32 {
    match off.abs() {
        o if o < 0.085 => 1.0,
        o if o < 0.19 => 0.6,
        _ => 0.0,
    }
}
/// Too late for the ring you're on.
const LATE: f32 = 0.19;
/// Sets a day that are worth anything, and what's left of one after that.
const SETS: f32 = 4.0;
const TIRED: f32 = 0.2;

/// What a repetition teaches.
pub fn lesson(piece: Piece, good: f32) -> Vec<(Skill, f32)> {
    match piece {
        Piece::PunchBag => vec![(Skill::Melee, 0.42 * good), (Skill::Endurance, 0.36 * good)],
        Piece::WeightBench => vec![(Skill::Strength, 1.1 * good)],
        _ => vec![(Skill::Strength, 0.6 * good), (Skill::Vitality, 0.6 * good)],
    }
}

#[derive(Resource, Default)]
pub struct Workout {
    now: Option<Now>,
    /// How much of today's work is done, in sets, and which day that is.
    done: (u32, f32),
    /// Held at a moment, to be looked at (devview.rs): how far through a repetition.
    pub pin: Option<f32>,
}

struct Now {
    at: Entity,
    piece: Piece,
    /// Where you were stood, to go back to.
    from: (Vec3, f32),
    rep: u32,
    /// Seconds into this repetition, and when you pressed and what it was worth.
    t: f32,
    pressed: Option<(f32, f32)>,
    sum: f32,
    /// How far in or up you are, eased; and the bag's swing: angle and speed, two ways.
    k: f32,
    swing: (Vec2, Vec2),
    say: &'static str,
    ending: Option<f32>,
}

impl Workout {
    /// Straight into it, wherever you are (devview.rs).
    pub fn begin(&mut self, at: Entity, piece: Piece, from: (Vec3, f32)) {
        self.now = Some(Now { at, piece, from, rep: 0, t: 0.0, pressed: None, sum: 0.0, k: 0.0, swing: default(), say: "", ending: None });
    }
}

/// What stops you, if anything does.
fn unfit(body: &Body, v: &Vitals) -> Option<&'static str> {
    if body.bleeding() != Bleed::None {
        Some("You're bleeding. See to that first.")
    } else if [Part::LeftArm, Part::RightArm].into_iter().any(|p| body.part(p).broken || body.ruined(p)) {
        Some("Not with that arm")
    } else if v.energy < 15.0 {
        Some("You're too hungry to train")
    } else if v.hydration < 15.0 {
        Some("You're too thirsty to train")
    } else {
        None
    }
}

/// E on one of them (player.rs).
#[derive(Message)]
pub struct Train(pub Entity);

fn start(
    mut asked: MessageReader<Train>,
    pieces: Query<&Structure>,
    me: Query<(&Player, &Transform)>,
    (body, v): (Res<Body>, Res<Vitals>),
    mut mode: ResMut<UiMode>,
    mut w: ResMut<Workout>,
    mut notify: MessageWriter<Notify>,
) {
    for Train(e) in asked.read() {
        let (Ok(s), Ok((p, t))) = (pieces.get(*e), me.single()) else { continue };
        if let Some(why) = unfit(&body, &v) {
            notify.write(Notify(why.into()));
        } else if *mode == UiMode::Play {
            w.begin(*e, s.piece, (t.translation, p.yaw));
            *mode = UiMode::Workout;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn work(
    time: Res<Time>,
    clock: Res<DayClock>,
    (keys, mouse, binds): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>, Res<Binds>),
    pieces: Query<&Structure>,
    mut mode: ResMut<UiMode>,
    mut w: ResMut<Workout>,
    mut me: Query<(&mut Player, &mut Transform)>,
    mut v: ResMut<Vitals>,
    (mut deeds, mut notify, mut sfx): (MessageWriter<Deed>, MessageWriter<Notify>, MessageWriter<Sfx>),
) {
    let w = &mut *w;
    let Some(n) = &mut w.now else { return };
    let Ok((mut p, mut tr)) = me.single_mut() else { return };
    let gone = pieces.get(n.at).is_err();
    if *mode != UiMode::Workout || gone {
        // Killed, or the game's been loaded, or it's been smashed: you're wherever that put you.
        if gone && *mode == UiMode::Workout {
            (tr.translation, p.yaw) = n.from;
            *mode = UiMode::Play;
        }
        w.now = None;
        return;
    }
    let Ok(s) = pieces.get(n.at) else { return };
    // You go with the thing: its space is yours until you stop.
    tr.translation = s.plan.pos;
    tr.rotation = Quat::from_rotation_y(s.plan.yaw);
    (p.yaw, p.pitch, p.vel, p.crouch, p.prone, p.lean) = (s.plan.yaw, 0.0, Vec3::ZERO, 0.0, 0.0, 0.0);
    let dt = time.delta_secs().min(0.1);
    if let Some(pin) = w.pin {
        let (close, rest) = beat(n.piece, 0);
        n.t = pin * (close + rest);
        n.pressed = (n.t > close).then_some((close, 1.0));
        n.k = lift(n.piece, n.t, n.pressed, close);
        return;
    }
    if w.done.0 != clock.day {
        w.done = (clock.day, 0.0);
    }
    let stop = keys.just_pressed(KeyCode::Escape) || v.hurt > 3.9 || [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD].iter().any(|k| keys.just_pressed(*k));
    let of = set(n.piece);
    if stop && n.ending.is_none() {
        n.ending = Some(0.0);
    }
    if let Some(e) = &mut n.ending {
        *e += dt;
        n.k += (0.0 - n.k) * (dt * 5.0).min(1.0);
        if *e > 0.45 {
            let fresh = w.done.1 < SETS;
            if n.rep > 0 {
                let what = match n.sum / n.rep as f32 {
                    q if q > 0.85 => "That's how it's done",
                    q if q > 0.55 => "Good work",
                    _ => "It counts, just about",
                };
                notify.write(Notify(if fresh { format!("{what}: {} of {of}", n.rep) } else { format!("{what}, but you've done enough today to learn much from it") }));
            }
            w.done.1 += n.rep as f32 / of as f32;
            (tr.translation, p.yaw) = n.from;
            tr.rotation = Quat::from_rotation_y(p.yaw);
            p.pitch = 0.0;
            *mode = UiMode::Play;
            w.now = None;
        }
        return;
    }
    let (close, rest) = beat(n.piece, n.rep);
    n.t += dt;
    let press = mouse.just_pressed(MouseButton::Left) || keys.just_pressed(KeyCode::Space) || (n.t > 0.15 && binds.just_pressed(&keys, Action::Interact));
    if n.pressed.is_none() && (press && n.t > close * 0.35 || n.t > close + LATE) {
        let good = if press { worth(n.t - close) } else { 0.0 };
        n.pressed = Some((n.t, good));
        n.sum += good;
        n.say = match good {
            g if g > 0.9 => "PERFECT",
            g if g > 0.0 => "GOOD",
            _ if press && n.t < close => "TOO SOON",
            _ => "TOO LATE",
        };
        let enough = if w.done.1 < SETS { 1.0 } else { TIRED };
        deeds.write(Deed::Trained(n.piece, (0.25 + 0.75 * good) * enough));
        // It costs you.
        let much = if n.piece == Piece::PunchBag { 0.5 } else { 1.0 };
        v.energy = (v.energy - 0.32 * much).max(0.0);
        v.hydration = (v.hydration - 0.42 * much).max(0.0);
        v.stamina = (v.stamina - 5.0 * much).max(8.0);
        let at = Some(tr.translation + Vec3::Y * 1.2);
        if n.piece == Piece::PunchBag {
            sfx.write(Sfx { kind: SfxKind::Thud, at });
            let side = if n.rep % 2 == 0 { 1.0 } else { -1.0 };
            n.swing.1 += Vec2::new(-1.1 * (0.5 + 0.5 * good), 0.35 * side);
        } else {
            sfx.write(Sfx { kind: SfxKind::Swing, at });
        }
    }
    let want = lift(n.piece, n.t, n.pressed, close);
    n.k += (want - n.k) * (dt * if n.piece == Piece::PunchBag { 34.0 } else { 9.0 }).min(1.0);
    swung(&mut n.swing, dt);
    if n.pressed.is_some_and(|(at, _)| n.t > at.max(close) + rest) {
        (n.rep, n.t, n.pressed) = (n.rep + 1, 0.0, None);
        if n.rep >= of {
            n.ending = Some(0.0);
        }
    }
}

/// The bag's a pendulum with a lot of drag.
fn swung((a, va): &mut (Vec2, Vec2), dt: f32) {
    *va += (-*a * 11.0 - *va * 1.5) * dt;
    *a += *va * dt;
}

/// Where that has it, in its frame's space.
fn hanging(swing: Vec2) -> Transform {
    let top = Vec3::Y * 2.35;
    let turn = Quat::from_rotation_x(swing.x * 0.32) * Quat::from_rotation_z(swing.y * 0.3);
    Transform::from_translation(top - turn * top).with_rotation(turn)
}

/// How far the thing is lifted at a moment in the repetition: 0 hanging, or with the bar held up;
/// 1 with your chin over the bar, or with the weight on your chest, or your fist in the bag.
fn lift(piece: Piece, t: f32, pressed: Option<(f32, f32)>, close: f32) -> f32 {
    let ease = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    match (piece, pressed) {
        (Piece::PunchBag, Some((at, _))) => (1.0 - ((t - at - 0.05).max(0.0) / 0.22)).clamp(0.0, 1.0),
        // Drawn back a little before it goes.
        (Piece::PunchBag, None) => -0.22 * ease((t - close * 0.55) / (close * 0.45)),
        (Piece::PullUpBar, None) => 0.0,
        (Piece::PullUpBar, Some((at, good))) => {
            let high = if good > 0.0 { 1.0 } else { 0.55 };
            high * ease((t - at) / 0.42) * (1.0 - ease((t - at - 0.55) / 0.5))
        }
        // The weight comes down as the ring closes, and goes up when you push.
        (_, None) => ease(t / (close * 0.92)),
        (_, Some((at, good))) => 1.0 - ease((t - at) / if good > 0.0 { 0.45 } else { 0.85 }),
    }
}

/// Where your eyes are and which way they look, in the piece's own space.
fn eyes(n: &Now, secs: f32) -> Transform {
    let breath = (secs * 2.1).sin() * 0.004;
    match n.piece {
        Piece::PunchBag => {
            let side = if n.rep % 2 == 0 { 1.0 } else { -1.0 };
            let k = n.k.max(0.0);
            Transform::from_xyz(side * 0.05 - side * 0.09 * k, 1.56 + breath + 0.012 * (secs * 5.0).sin(), 0.86 - 0.07 * k)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, side * 0.10 * k, -0.13, -side * 0.035 * k))
        }
        Piece::PullUpBar => Transform::from_xyz(0.0, PULL_UP - 0.60 + 0.70 * n.k + breath, 0.26 - 0.03 * n.k).with_rotation(Quat::from_rotation_x(0.86 - 1.14 * n.k)),
        // On your back with your head under the bar, looking up at it and a little down your chest.
        // (Your chin goes down after it as it comes to your chest.)
        _ => {
            let (sin, cos) = (0.434 + 0.42 * n.k.clamp(0.0, 1.0)).sin_cos();
            Transform::from_xyz(0.0, 0.66 + breath, -0.46).with_rotation(Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_X, Vec3::new(0.0, sin, -cos), Vec3::new(0.0, -cos, -sin))))
        }
    }
}

/// Where the bar on the bench is: out of its rests, over your chest, and back.
fn bar(n: &Now) -> Vec3 {
    let held = Vec3::new(0.0, 1.19, -0.17).lerp(Vec3::new(0.0, 0.80, -0.06), n.k.clamp(0.0, 1.0));
    // Out of the rests to start with, and into them at the end.
    let out = match (n.ending, n.rep) {
        (Some(e), _) => 1.0 - (e / 0.4).clamp(0.0, 1.0),
        (None, 0) => (n.t / 0.4).clamp(0.0, 1.0),
        _ => 1.0,
    };
    BENCH_BAR.lerp(held, out * out * (3.0 - 2.0 * out))
}

/// Which way what the right hand holds runs, in its file (tools/pose_hands.py), towards the thumb;
/// the left's a mirror image of it.
const GRIP: Vec3 = Vec3::Y;
/// Where the fingers point, once they've been curled round something: what the wrist follows.
const REACH: Vec3 = Vec3::NEG_Z;

/// A right hand (`side` 1) or a left one (-1) at `at`, closed round something that runs along
/// `axis` towards the thumb, with its knuckles going along `reach`.
fn grip(side: f32, at: Vec3, axis: Vec3, reach: Vec3) -> Transform {
    let m = Vec3::new(side, 1.0, 1.0);
    let frame = |a: Vec3, r: Vec3| {
        let a = a.normalize();
        let r = (r - a * r.dot(a)).normalize_or(Vec3::Z);
        Mat3::from_cols(a, r, a.cross(r))
    };
    let turn = Quat::from_mat3(&(frame(axis, reach) * frame(GRIP * m, REACH * m).transpose()));
    Transform::from_translation(at).with_rotation(turn)
}

/// Both hands, right first, in the piece's space.
fn hands(n: &Now) -> [Transform; 2] {
    let eye = eyes(n, 0.0);
    [1.0f32, -1.0].map(|side| match n.piece {
        Piece::PunchBag => {
            let turn = (n.rep % 2 == 0) == (side > 0.0);
            let k = if turn { n.k } else { 0.0 };
            // Up by your chin, then straight out into the leather, turning palm down as it goes.
            let guard = eye.transform_point(Vec3::new(side * 0.125, -0.15, -0.33 + if side < 0.0 { -0.05 } else { 0.0 }));
            let hit = Vec3::new(side * 0.03, PUNCH.y + 0.06, 0.245);
            let at = if k >= 0.0 { guard.lerp(hit, k) } else { guard + Vec3::new(side * 0.03, -0.015, 0.2) * -k };
            let k = k.max(0.0);
            let axis = Vec3::new(-side * (0.35 + 0.65 * k), 0.9 * (1.0 - k) + 0.05, 0.15 * (1.0 - k));
            grip(side, at, axis, Vec3::new(-side * (0.18 + 0.10 * k), 0.35 + 0.05 * k, -1.0))
        }
        // Over the bar, thumbs in.
        Piece::PullUpBar => grip(side, Vec3::new(side * 0.30, PULL_UP, 0.0), Vec3::NEG_X * side, Vec3::new(0.0, 1.0, -0.25 + 0.75 * n.k)),
        // On your back, so your right is the piece's left.
        _ => grip(side, bar(n) - Vec3::X * side * 0.31, Vec3::X * side, Vec3::new(0.0, 1.0, 0.18)),
    })
}

/// Which side it's on, and its two shapes: closed round a bar, and made into a fist (tools/make_fist.py).
#[derive(Component)]
struct Fist(f32, [Handle<Mesh>; 2]);

/// A mesh seen in a mirror.
fn mirrored(m: &Mesh) -> Mesh {
    let mut m = m.clone();
    for a in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL] {
        if let Some(VertexAttributeValues::Float32x3(v)) = m.attribute_mut(a) {
            v.iter_mut().for_each(|p| p[0] = -p[0]);
        }
    }
    if let Some(VertexAttributeValues::Float32x4(v)) = m.attribute_mut(Mesh::ATTRIBUTE_TANGENT) {
        v.iter_mut().for_each(|t| (t[0], t[3]) = (-t[0], -t[3]));
    }
    let _ = m.invert_winding();
    m
}

/// Makes the two fists once the arms have loaded.
fn furnish(mut commands: Commands, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>, sleeves: Query<&MeshMaterial3d<StandardMaterial>, With<ViewArms>>, mut right: Local<Option<[Handle<Mesh>; 2]>>, made: Query<(), With<Fist>>) {
    if !made.is_empty() {
        return;
    }
    let right = right.get_or_insert_with(|| ["aid_thin", "fist"].map(|n| server.load(GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(format!("{ARMS}/{n}.glb")))));
    let (Some(sleeve), Some(open), Some(shut)) = (sleeves.iter().next(), meshes.get(&right[0]).map(mirrored), meshes.get(&right[1]).map(mirrored)) else { return };
    let left = [open, shut].map(|m| meshes.add(m));
    for (side, both) in [(1.0, right.clone()), (-1.0, left)] {
        commands.spawn((Fist(side, both.clone()), Mesh3d(both[0].clone()), sleeve.clone(), NotShadowCaster, Transform::default(), Visibility::Hidden));
    }
}

/// Seconds it takes to get into place, and out of it again.
const GET_ON: f32 = 0.55;

/// Your view goes from where you stood to the thing and back, in place of being there all at once.
fn step_up(
    time: Res<Time>,
    (w, mode): (Res<Workout>, Res<UiMode>),
    me: Query<&Transform, (With<Player>, Without<PlayerCamera>)>,
    mut cam: Query<&mut Transform, With<PlayerCamera>>,
    // Whether you were on one last frame, where your eyes were then, and what they're coming from, for how long.
    mut was: Local<(bool, Transform, Option<(Transform, f32)>)>,
) {
    let (Ok(me), Ok(mut ct)) = (me.single(), cam.single_mut()) else { return };
    let on = w.now.is_some();
    if on != was.0 {
        was.2 = matches!(*mode, UiMode::Play | UiMode::Workout).then_some((was.1, 0.0));
        was.0 = on;
    }
    if w.pin.is_some() || !matches!(*mode, UiMode::Play | UiMode::Workout) {
        was.2 = None;
    }
    let there = *me * *ct;
    let Some((from, t)) = was.2 else {
        was.1 = there;
        return;
    };
    let u = (t / GET_ON).min(1.0);
    let k = u * u * (3.0 - 2.0 * u);
    let now = Transform { translation: from.translation.lerp(there.translation, k), rotation: crate::player::look_round(from.rotation, there.rotation, k), ..there };
    was.1 = now;
    was.2 = (u < 1.0).then_some((from, t + time.delta_secs()));
    let back = me.rotation.inverse();
    (ct.translation, ct.rotation) = (back * (now.translation - me.translation), back * now.rotation);
}

/// Your eyes, your hands and the thing itself.
#[allow(clippy::type_complexity)]
fn show(
    time: Res<Time>,
    w: Res<Workout>,
    pieces: Query<(&Structure, Option<&Children>)>,
    mut cam: Query<&mut Transform, (With<PlayerCamera>, Without<Fist>, Without<Moves>)>,
    mut fists: Query<(&Fist, &mut Transform, &mut Visibility, &mut Mesh3d), Without<Moves>>,
    mut parts: Query<&mut Transform, With<Moves>>,
    mut gun: Query<&mut Visibility, (With<ViewRoot>, Without<Fist>)>,
    mut hold: ResMut<crate::weapons::Hands>,
    // What you were last on, and the swing it was left with.
    mut last: Local<Option<(Entity, (Vec2, Vec2))>>,
    // Seconds since you got on, or off.
    mut under: Local<f32>,
) {
    let on = w.now.is_some();
    for mut v in &mut gun {
        v.set_if_neq(if on { Visibility::Hidden } else { Visibility::Inherited });
    }
    let Some(n) = &w.now else {
        let dt = time.delta_secs().min(0.05);
        // Your hands go down out of sight as you turn away.
        *under = under.min(0.0) - dt;
        for (_, mut t, mut v, _) in &mut fists {
            if *v != Visibility::Hidden {
                t.translation.y += *under * 9.0 * dt;
                if *under < -0.35 {
                    *v = Visibility::Hidden;
                }
            }
        }
        // A bag goes on swinging until it's done; then everything's where it belongs.
        if let Some((e, swing)) = &mut *last {
            swung(swing, dt);
            let still = swing.0.length() < 0.004 && swing.1.length() < 0.01;
            let to = if still { Transform::default() } else { hanging(swing.0) };
            for c in pieces.get(*e).ok().and_then(|p| p.1).into_iter().flatten() {
                if let Ok(mut t) = parts.get_mut(*c) {
                    *t = to;
                }
            }
            if still {
                *last = None;
            }
        }
        return;
    };
    // (On to another before the last has come to rest.)
    if let Some((e, _)) = last.filter(|l| l.0 != n.at) {
        for c in pieces.get(e).ok().and_then(|p| p.1).into_iter().flatten() {
            if let Ok(mut t) = parts.get_mut(*c) {
                *t = Transform::default();
            }
        }
    }
    *last = Some((n.at, n.swing));
    hold.busy = 1.0;
    let Ok((s, children)) = pieces.get(n.at) else { return };
    let eye = eyes(n, time.elapsed_secs());
    *under = if w.pin.is_some() { 1.0 } else { under.max(0.0) + time.delta_secs() };
    if let Ok(mut ct) = cam.single_mut() {
        *ct = eye;
    }
    // They come up once you're nearly in place.
    let up = ((*under - GET_ON * 0.45) / 0.3).clamp(0.0, 1.0);
    let place = Transform::from_translation(s.plan.pos).with_rotation(Quat::from_rotation_y(s.plan.yaw));
    let both = hands(n);
    for (f, mut t, mut v, mut mesh) in &mut fists {
        let shape = &f.1[(n.piece == Piece::PunchBag) as usize];
        if mesh.0 != *shape {
            mesh.0 = shape.clone();
        }
        *t = place * both[(f.0 < 0.0) as usize];
        t.translation.y -= 0.42 * (1.0 - up) * (1.0 - up);
        v.set_if_neq(if up > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
    for c in children.into_iter().flatten() {
        let Ok(mut t) = parts.get_mut(*c) else { continue };
        *t = if n.piece == Piece::PunchBag {
            hanging(n.swing.0)
        } else {
            Transform::from_translation(bar(n) - BENCH_BAR)
        };
    }
}

// --- the rings ----------------------------------------------------------------------------------

#[derive(Component)]
struct Panel;
#[derive(Component, Clone, Copy, PartialEq)]
enum Bit {
    Goal,
    Ring,
    Say,
    Count,
    Name,
    Keys,
}

const RING: f32 = 74.0;

fn setup(mut commands: Commands) {
    let middle = |size: f32| Node { position_type: PositionType::Absolute, left: percent(50), top: percent(50), width: px(size), height: px(size), margin: UiRect { left: px(-size * 0.5), top: px(-size * 0.5), ..default() }, border: UiRect::all(px(3)), border_radius: BorderRadius::MAX, ..default() };
    commands
        .spawn((Panel, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, Pickable::IGNORE, Visibility::Hidden, GlobalZIndex(6)))
        .with_children(|p| {
            p.spawn((Node { position_type: PositionType::Absolute, left: percent(50), bottom: percent(21), ..default() }, Pickable::IGNORE)).with_children(|p| {
                p.spawn((Bit::Goal, middle(RING), BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.45)), BorderColor::all(Color::srgb(0.93, 0.76, 0.36))));
                p.spawn((Bit::Ring, middle(RING), BorderColor::all(Color::WHITE)));
            });
            p.spawn(Node { position_type: PositionType::Absolute, width: percent(100), bottom: percent(6), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(3), ..default() }).with_children(|p| {
                p.spawn((Bit::Say, Text::new(""), fonts::with(&fonts::TITLE_MEDIUM, 20.0), TextColor(Color::WHITE)));
                p.spawn((Bit::Count, Text::new(""), fonts::with(&fonts::TITLE_MEDIUM, 26.0), TextColor(Color::srgb(0.93, 0.92, 0.88))));
                p.spawn((Bit::Name, Text::new(""), fonts::regular(14.0), TextColor(Color::srgb(0.72, 0.70, 0.64))));
                p.spawn((Bit::Keys, Text::new(""), fonts::regular(13.0), TextColor(Color::srgb(0.55, 0.54, 0.5))));
            });
        });
}

fn rings(w: Res<Workout>, binds: Res<Binds>, mut panel: Query<&mut Visibility, With<Panel>>, mut bits: Query<(&Bit, Option<&mut Node>, Option<&mut Text>, Option<&mut TextColor>, Option<&mut BorderColor>)>) {
    let now = w.now.as_ref().filter(|n| n.ending.is_none());
    for mut v in &mut panel {
        v.set_if_neq(if now.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    }
    let Some(n) = now else { return };
    let (close, _) = beat(n.piece, n.rep);
    let left = (1.0 - n.t / close).max(-0.12);
    let size = RING * (1.0 + 1.7 * left);
    let hit = n.pressed.map(|p| p.1);
    let tint = match hit {
        Some(g) if g > 0.9 => Color::srgb(0.55, 0.92, 0.55),
        Some(g) if g > 0.0 => Color::srgb(0.93, 0.80, 0.42),
        Some(_) => Color::srgb(0.95, 0.42, 0.34),
        None => Color::WHITE,
    };
    for (bit, node, text, colour, border) in &mut bits {
        match bit {
            Bit::Ring => {
                if let Some(mut node) = node
                    && hit.is_none()
                {
                    (node.width, node.height) = (px(size), px(size));
                    (node.margin.left, node.margin.top) = (px(-size * 0.5), px(-size * 0.5));
                }
                if let Some(mut b) = border {
                    *b = BorderColor::all(tint);
                }
            }
            Bit::Goal => {}
            _ => {
                let want = match bit {
                    Bit::Say => n.say.to_string(),
                    Bit::Count => format!("{} / {}", n.rep, set(n.piece)),
                    Bit::Name if w.done.1 >= SETS => "You've done enough today. Muscles grow while you rest.".into(),
                    Bit::Name => match n.piece {
                        Piece::PunchBag => "Punch bag: melee and endurance",
                        Piece::WeightBench => "Weights: strength",
                        _ => "Pull-ups: strength and vitality",
                    }
                    .into(),
                    _ => format!("Click or {} when the rings meet     Esc  stop", key_name(binds.key(Action::Interact))),
                };
                if let Some(mut t) = text
                    && t.0 != want
                {
                    t.0 = want;
                }
                if let (Bit::Say, Some(mut c)) = (bit, colour) {
                    c.0 = tint.with_alpha(if hit.is_some() { 1.0 } else { 0.0 });
                }
            }
        }
    }
}

pub struct GymPlugin;

impl Plugin for GymPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Workout>()
            .add_message::<Train>()
            .add_systems(Startup, setup)
            .add_systems(Update, (furnish, start.after(crate::player::interact), work, show, rings).chain())
            .add_systems(PostUpdate, step_up.before(TransformSystems::Propagate));
    }
}

/// What E does at one.
pub fn label(piece: Piece) -> &'static str {
    match piece {
        Piece::PunchBag => "Work the bag (melee, endurance)",
        Piece::WeightBench => "Lift weights (strength)",
        _ => "Do pull-ups (strength, vitality)",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(piece: Piece, k: f32) -> Now {
        Now { at: Entity::PLACEHOLDER, piece, from: (Vec3::ZERO, 0.0), rep: 1, t: 1.0, pressed: None, sum: 0.0, k, swing: default(), say: "", ending: None }
    }

    #[test]
    fn timing_is_worth_something() {
        assert_eq!(worth(0.0), 1.0);
        assert!(worth(0.12) > 0.0 && worth(0.12) < 1.0 && worth(-0.3) == 0.0);
        let sum = |g: f32| lesson(Piece::WeightBench, g).iter().map(|l| l.1).sum::<f32>();
        assert!(sum(1.0) > sum(0.25) * 3.0);
    }

    /// Your hands stay where you can reach, and go where they should.
    #[test]
    fn hands_are_within_arms_length_and_on_the_bar() {
        for piece in [Piece::PunchBag, Piece::WeightBench, Piece::PullUpBar] {
            for i in 0..=10 {
                let n = at(piece, i as f32 / 10.0);
                let eye = eyes(&n, 0.0);
                for h in hands(&n) {
                    let d = h.translation.distance(eye.translation);
                    assert!((0.1..0.8).contains(&d), "{piece:?} at {i}: {d} m off");
                }
            }
        }
        // Your knuckles are over the bar and your thumbs point at each other.
        let [r, l] = hands(&at(Piece::PullUpBar, 0.0));
        assert!((r.rotation * GRIP).x < -0.9 && (l.rotation * GRIP).x > 0.9);
        assert!((r.rotation * REACH).y > 0.9);
    }

    #[test]
    fn a_pull_up_goes_up_and_comes_down() {
        assert!(lift(Piece::PullUpBar, 1.2, Some((1.15, 1.0)), 1.15) < 0.1);
        assert!(lift(Piece::PullUpBar, 1.6, Some((1.15, 1.0)), 1.15) > 0.95);
        assert!(lift(Piece::PullUpBar, 2.4, Some((1.15, 1.0)), 1.15) < 0.05);
        assert!(lift(Piece::WeightBench, 1.3, None, 1.3) > 0.95 && lift(Piece::WeightBench, 1.8, Some((1.3, 1.0)), 1.3) < 0.05);
    }
}
