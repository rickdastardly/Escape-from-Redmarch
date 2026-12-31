//! First-person body: movement, stance, stamina, survival stats, interaction and death.
//!
//! You move like someone carrying things: speed builds and bleeds away, more slowly the heavier
//! you're loaded. Stand, crouch or go prone, lean round corners, pick a pace with the wheel, and
//! pull yourself over anything up to chest height. How loud you are follows from all of it.

use crate::{
    deeds::Deed,
    health::{Body, Part},
    Interact, Interactable, Looting, Notify, UiMode, WorldRng,
    ground::Ground,
    items::{Inventory, Item, ItemId},
    physics::Colliders,
    sky,
    spring::Spring,
    terrain::Terrain,
    world::{FiberPlant, pick_fiber},
};
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    post_process::effect_stack::Vignette,
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};
use std::f32::consts::FRAC_PI_2;

pub const RADIUS: f32 = 0.32;
pub const HEIGHT: f32 = 1.8;
pub const STAND_EYE: f32 = 1.62;
const CROUCH_EYE: f32 = 1.05;
const PRONE_EYE: f32 = 0.34;
/// How far your head moves to the side at a full lean, and how far it tips.
const LEAN_SIDE: f32 = 0.42;
const LEAN_ROLL: f32 = 0.22;
/// The highest thing you can climb onto or over.
const CLIMB: f32 = 1.4;

/// Pulling yourself up and over something.
#[derive(Clone, Copy)]
pub struct Vault {
    pub from: Vec3,
    /// The height to clear on the way.
    pub over: f32,
    pub to: Vec3,
    pub t: f32,
    pub secs: f32,
}

#[derive(Component)]
pub struct Player {
    pub vel: Vec3,
    pub grounded: bool,
    pub crouch: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub bob: f32,
    pub moving: f32,
    pub sprinting: bool,
    /// What's under your boots (ground.rs).
    pub ground: Ground,
    /// Change of speed this frame as you face it (right, up, back), m/s: throws the gun about.
    pub jolt: Vec3,
    /// How far recoil has the view off where you had it (yaw, pitch, radians), on a spring, and
    /// where the spring is being held while you're still firing.
    pub recoil: Spring<Vec2>,
    pub recoil_hold: Vec2,
    pub shake: f32,
    pub ads: f32,
    /// How much the sight being looked through magnifies.
    pub zoom: f32,
    /// A crouch set with the wheel, which stays: how deep, 0 to 1.
    pub stance: Option<f32>,
    /// The crouch key was down last frame, and the wheel was turned while it was.
    pub crouch_key: (bool, bool),
    /// The same for the silent walking key.
    pub quiet_key: (bool, bool),
    /// Crouched by a single press, for those who'd rather not hold the key.
    pub crouch_on: bool,
    pub crouch_v: f32,
    pub lean_v: f32,
    /// Lying down, 0 to 1, and whether you mean to be.
    pub prone: f32,
    pub prone_v: f32,
    pub want_prone: bool,
    /// Leaning: -1 left to 1 right.
    pub lean: f32,
    /// Walking pace set with the wheel: 0 creeping to 1 brisk.
    pub pace: f32,
    pub vault: Option<Vault>,
    /// How far away you can be heard moving, in metres.
    pub noise: f32,
    /// A sudden racket (breaking a lock, felling a tree): how far off it's heard, fading fast.
    pub clatter: f32,
    /// Holding your breath to steady the sights.
    pub breath: bool,
    /// Eased over to one side to stay there (-1 to 1), and which way it's going now.
    pub eased: f32,
    pub easing: f32,
    /// The wheel's choosing something else (a magazine, a sight's power).
    pub wheel_taken: bool,
    /// How hard the gun you're aiming is to hold up: 1 for a full rifle.
    pub burden: f32,
    /// How well the gun is propped on something: 0 in your arms alone, 1 on a sill or sandbags.
    pub rest: f32,
    /// How hard you're pinned down by rounds passing close: 0 calm, 1 can't think straight.
    pub pinned: f32,
    /// A jolt still to arrive at the camera that nothing will take back: pitch and yaw, radians.
    pub kick: Vec2,
    /// Seconds since the last shot (recovery waits for the burst to end).
    pub since_shot: f32,
    /// How far you turned this frame (yaw, pitch), so the gun can lag behind.
    pub turned: Vec2,
    /// Looking round without turning the gun (yaw, pitch), while the key is held.
    pub glance: Vec2,
    /// What your skills are worth (skills.rs).
    pub knack: crate::skills::Knack,
    /// Keeps it there without the key, for test pictures.
    pub hold_glance: bool,
    /// The gun's direction as the camera sees it: where bullets go.
    pub gun_turn: Quat,
    /// How far the view still is from where your feet are, after a step up or down.
    pub step: f32,
    /// Getting out of a truck: from your feet to where your eyes were at the wheel (less your height),
    /// and seconds since.
    pub climb_out: Option<(Vec3, f32)>,
    /// Where your eyes belong on your shoulders, from your feet: they're elsewhere as you lie down or climb out.
    pub eyes_at: Vec3,
    /// The last landing: how fast you were falling, and how long ago.
    pub landed: (f32, f32),
    /// Your knees giving, metres, and your head tipping as you set off and stop, radians.
    pub knees: Spring<f32>,
    pub tip: Spring<f32>,
    /// Reeling from a blast or a knock on the helmet (daze.rs), 0 to 1.
    pub dazed: f32,
    /// The gun held out blind: round to the side (-1 to 1) and over the top (0 to 1).
    pub blind: Vec2,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            vel: Vec3::ZERO,
            grounded: false,
            crouch: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            bob: 0.0,
            moving: 0.0,
            sprinting: false,
            ground: Ground::Dirt,
            jolt: Vec3::ZERO,
            recoil: default(),
            recoil_hold: Vec2::ZERO,
            shake: 0.0,
            ads: 0.0,
            zoom: 1.0,
            stance: None,
            crouch_key: (false, false),
            quiet_key: (false, false),
            eased: 0.0,
            easing: 0.0,
            wheel_taken: false,
            crouch_on: false,
            crouch_v: 0.0,
            lean_v: 0.0,
            prone: 0.0,
            prone_v: 0.0,
            want_prone: false,
            lean: 0.0,
            pace: 1.0,
            vault: None,
            noise: 0.0,
            clatter: 0.0,
            breath: false,
            burden: 1.0,
            rest: 0.0,
            pinned: 0.0,
            kick: Vec2::ZERO,
            since_shot: 10.0,
            turned: Vec2::ZERO,
            glance: Vec2::ZERO,
            knack: default(),
            hold_glance: false,
            gun_turn: Quat::IDENTITY,
            step: 0.0,
            climb_out: None,
            eyes_at: Vec3::ZERO,
            landed: (0.0, 9.0),
            knees: default(),
            tip: default(),
            dazed: 0.0,
            blind: Vec2::ZERO,
        }
    }
}

impl Player {
    /// Where the gun is drawn. It keeps pointing ahead as you start to look round, then slips down
    /// out of sight: nobody sees the cut ends of the arms.
    pub fn gun_view(&self) -> Transform {
        let far = self.glance.abs().max_element();
        let k = ((far - 0.12) / 0.5).clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        Transform { translation: Vec3::new(0.0, -1.3 * k, 0.12 * k), rotation: Quat::IDENTITY.slerp(self.gun_turn, 1.0 - 0.65 * k), ..default() }
    }

    /// How tall you are in your current stance.
    pub fn height(&self) -> f32 {
        let h = HEIGHT - self.crouch * 0.6;
        h + (0.55 - h) * self.prone
    }

    pub fn eye(&self) -> f32 {
        let e = STAND_EYE + (CROUCH_EYE - STAND_EYE) * self.crouch;
        e + (PRONE_EYE - e) * self.prone
    }

    /// Where a lean puts your head and shoulders, relative to your feet.
    pub fn lean_offset(&self, facing: Quat) -> Vec3 {
        facing * Vec3::X * self.lean * LEAN_SIDE * (1.0 - self.prone * 0.5)
    }

    /// How steady your stance is for shooting: 1 standing, less is better.
    pub fn sway(&self) -> f32 {
        let s = 1.0 - 0.3 * self.crouch;
        (s + (0.4 - s) * self.prone) * (1.0 - 0.7 * self.rest) * (1.0 + 0.9 * self.pinned) * (1.0 + 1.6 * self.dazed)
    }
}

#[derive(Component)]
pub struct PlayerCamera;

#[derive(Resource)]
pub struct Vitals {
    pub health: f32,
    pub energy: f32,
    pub hydration: f32,
    pub stamina: f32,
    /// Strength left in your arms: aiming, holding your breath and swinging tools use it.
    pub arms: f32,
    /// Seconds before stamina starts to come back.
    pub winded: f32,
    pub hurt: f32,
    pub drink_cd: f32,
}

impl Default for Vitals {
    fn default() -> Self {
        Self { health: 100.0, energy: 85.0, hydration: 80.0, stamina: 100.0, arms: 100.0, winded: 0.0, hurt: 0.0, drink_cd: 0.0 }
    }
}

#[derive(Resource, Default)]
pub struct Focus {
    pub target: Option<(Entity, Interact, String)>,
    pub water: bool,
    /// The spot you're looking at on it.
    pub at: Option<Vec3>,
}

#[derive(Resource)]
pub struct SpawnPoint(pub Vec3);

/// A bullet reaching you, before your armour has its say.
#[derive(Message, Clone, Copy)]
pub struct Damage {
    pub part: Part,
    pub amount: f32,
    pub pen: f32,
    pub from: Vec3,
}

#[derive(Message, Clone, Copy)]
pub struct DoorToggle(pub Entity);

/// This life so far: how long it's lasted, who you put down, and what last hit you.
#[derive(Resource, Default)]
pub struct Outing {
    pub secs: f32,
    pub downed: u32,
    /// Where you were hit, from how far, and when (by `secs`).
    pub hit: Option<(Part, f32, f32)>,
    /// Seconds since you died.
    pub over: f32,
}

impl Outing {
    /// What killed you, in a line.
    pub fn cause(&self, body: &Body) -> String {
        let last = self.hit.filter(|h| self.secs - h.2 < 1.5);
        if let (Some((part, far, _)), true) = (last, body.blood > 0.0) {
            let place = match part {
                Part::Head => "in the head".to_string(),
                p => format!("in the {}", p.label().to_lowercase()),
            };
            return if far < 4.0 { format!("Shot {place} at point-blank range") } else { format!("Shot {place} from {far:.0} m") };
        }
        if body.blood <= 0.0 {
            return match self.hit {
                Some((p, ..)) => format!("Bled to death after being hit in the {}", p.label().to_lowercase()),
                None => "Bled to death".into(),
            };
        }
        "Your body gave out".into()
    }
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Vitals>()
            .init_resource::<Focus>()
            .insert_resource(SpawnPoint(Vec3::new(crate::shelter::WAKE.x, 0.0, crate::shelter::WAKE.y)))
            .add_message::<Damage>()
            .add_message::<DoorToggle>()
            .add_systems(Startup, spawn_player.in_set(crate::StartupSet::Player))
            .add_systems(Update, cursor_lock)
            .init_resource::<Outing>()
            .add_systems(Update, (look, movement.run_if(crate::drive::on_foot), camera_motion).chain().run_if(crate::in_play))
            .add_systems(Update, (tally, collapse, under_fire))
            .add_systems(Update, (vitals, take_damage, focus, interact.run_if(crate::drive::on_foot)).chain())
            .add_systems(Update, respawn);
    }
}

fn spawn_player(mut commands: Commands, terrain: Res<Terrain>, mut spawn: ResMut<SpawnPoint>) {
    // Beside the bunk in the shelter, facing the open door.
    let at = crate::shelter::WAKE;
    let p = Vec3::new(at.x, crate::shelter::floor(&terrain) + 0.05, at.y);
    spawn.0 = p;
    commands
        .spawn((Name::new("Player"), Player { yaw: 3.05, ..default() }, Transform::from_translation(p), Visibility::default()))
        .with_children(|c| {
            c.spawn((Name::new("PlayerCamera"), PlayerCamera, sky::camera_components(), Transform::from_xyz(0.0, STAND_EYE, 0.0)));
        });
}

fn cursor_lock(mode: Res<UiMode>, showcase: Option<Res<crate::showcase::Showcase>>, mut cursor: Query<&mut CursorOptions>, mut was: Local<Option<UiMode>>) {
    if *was == Some(*mode) || showcase.is_some() {
        return;
    }
    *was = Some(*mode);
    for mut c in &mut cursor {
        let play = matches!(*mode, UiMode::Play | UiMode::Workout);
        c.visible = !play;
        c.grab_mode = if play { CursorGrabMode::Locked } else { CursorGrabMode::None };
    }
}

pub(crate) fn look(settings: Res<crate::settings::Settings>, sight: Res<crate::night::Sight>, binds: Res<crate::settings::Binds>, (keys, mouse): (Res<ButtonInput<KeyCode>>, Option<Res<ButtonInput<MouseButton>>>), motion: Res<AccumulatedMouseMotion>, time: Res<Time>, mut q: Query<&mut Player>) {
    let Ok(mut p) = q.single_mut() else { return };
    let sens = 0.0021 * settings.sensitivity * (1.0 - p.ads * 0.45) / p.zoom.powf(0.8) * sight.steadier() * (1.0 - 0.4 * p.dazed);
    let dt = time.delta_secs();
    // At a run you can only turn so sharply, and on your belly you have to shuffle round.
    let nimble = if p.sprinting { 0.72 } else { 1.0 - 0.3 * p.prone };
    let turn = Vec2::new(-motion.delta.x * nimble, -motion.delta.y) * sens;
    let glance = mouse.is_some_and(|m| m.pressed(MouseButton::Middle)) || binds.pressed(&keys, crate::settings::Action::FreeLook);
    if p.hold_glance || glance && p.ads < 0.1 {
        // Only your head turns: as far as a neck goes, and never past straight up or down.
        p.glance.x = (p.glance.x + turn.x).clamp(-1.35, 1.35);
        p.glance.y = (p.glance.y + turn.y).clamp((-FRAC_PI_2 + 0.05 - p.pitch).max(-0.9), (FRAC_PI_2 - 0.05 - p.pitch).min(0.9));
        p.turned = Vec2::ZERO;
    } else {
        p.glance *= (-11.0 * dt).exp();
        if p.glance.length() < 0.002 {
            p.glance = Vec2::ZERO;
        }
        p.yaw += turn.x;
        p.pitch = (p.pitch + turn.y).clamp(-FRAC_PI_2 + 0.05, FRAC_PI_2 - 0.05);
        p.turned = turn;
    }
    p.since_shot += dt;
    // The kick arrives quickly but not instantly.
    let arrive = p.kick * (1.0 - (-28.0 * dt).exp());
    p.kick -= arrive;
    p.pitch = (p.pitch + arrive.y).min(FRAC_PI_2 - 0.05);
    p.yaw += arrive.x;
    // The gun's climb. Pulling down against it takes it off the spring, so the sights don't dive
    // when you stop firing; what's left settles by itself once the burst is over.
    if turn.y < 0.0 && p.recoil.x.y > 0.0 {
        let eaten = (-turn.y).min(p.recoil.x.y);
        p.recoil.x.y -= eaten;
        p.recoil_hold.y = (p.recoil_hold.y - eaten).max(0.0);
    }
    if p.since_shot > 0.14 {
        p.recoil_hold *= (-9.0 * dt).exp();
    }
    let (was, hold) = (p.recoil.x, p.recoil_hold);
    p.recoil.step(hold, 3.2, 0.72, dt);
    let climbed = p.recoil.x - was;
    p.yaw += climbed.x;
    p.pitch = (p.pitch + climbed.y).clamp(-FRAC_PI_2 + 0.05, FRAC_PI_2 - 0.05);
}

/// Partway from looking one way to looking another, as a head does it: round, and up or down, each
/// on its own. (Turned the shortest way instead, the skyline tips right over halfway.)
pub fn look_round(from: Quat, to: Quat, k: f32) -> Quat {
    let (a, b) = (from.to_euler(EulerRot::YXZ), to.to_euler(EulerRot::YXZ));
    let near = |a: f32, b: f32| a + (b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) * k - std::f32::consts::PI * k;
    Quat::from_euler(EulerRot::YXZ, near(a.0, b.0), near(a.1, b.1), near(a.2, b.2))
}

/// What you'd climb if you jumped at it now: something solid between knee and chest height just
/// ahead, with room to stand on it or beyond it.
pub fn vault_ahead(colliders: &Colliders, terrain: &Terrain, pos: Vec3, fwd: Vec3) -> Option<Vault> {
    let hit = [0.5, 0.75].into_iter().filter_map(|h| colliders.raycast(pos + Vec3::Y * h, fwd, 0.95)).min_by(|a, b| a.dist.total_cmp(&b.dist))?;
    // Nothing in the way at head height, or it's a wall and not a ledge.
    if colliders.raycast(pos + Vec3::Y * (CLIMB + 0.15), fwd, hit.dist + 0.9).is_some() {
        return None;
    }
    // How high it is: feel downwards for the top just past the edge.
    let mut over = pos.y + 0.5;
    let mut h = CLIMB;
    while h > 0.5 {
        if colliders.raycast(pos + Vec3::Y * h, fwd, hit.dist + 0.12).is_some() {
            over = pos.y + h + 0.06;
            break;
        }
        h -= 0.05;
    }
    // The nearest spot past the edge with room for you: the far side of a fence, or on top.
    let mut d = hit.dist + 0.25;
    while d < hit.dist + 1.5 {
        let mut p = pos + fwd * d;
        let ground = terrain.height(p.x, p.z);
        let top = colliders.floor_under(p.with_y(pos.y), 0.05, CLIMB).unwrap_or(f32::MIN).max(ground);
        p.y = top;
        let rise = top - pos.y;
        if (-1.6..=CLIMB).contains(&rise) && colliders.room_at(p, RADIUS, 1.2) {
            return Some(Vault { from: pos, over: over.max(top), to: p, t: 0.0, secs: 0.42 + 0.3 * (over - pos.y).max(0.0) });
        }
        d += 0.1;
    }
    None
}

/// Going from `pos` to `to` over what's in between, if it's low enough and there's nothing above it.
pub fn vault_to(colliders: &Colliders, pos: Vec3, to: Vec3) -> Option<Vault> {
    let way = (to - pos).with_y(0.0);
    let (far, way) = (way.length(), way.normalize_or_zero());
    let solid = |h: f32| colliders.raycast(pos + Vec3::Y * h, way, far + 0.1).is_some();
    if far < 0.3 || solid(1.25) || solid(1.6) {
        return None;
    }
    let high = (0..18).map(|i| 1.2 - 0.05 * i as f32).find(|h| solid(*h))?;
    Some(Vault { from: pos, over: pos.y + high + 0.06, to, t: 0.0, secs: 0.42 + 0.3 * high + 0.12 * (far - 0.8).max(0.0) })
}

impl Vault {
    /// The top of it, halfway across: somewhere to put a hand.
    pub fn top(&self) -> Vec3 {
        self.from.lerp(self.to, 0.5).with_y(self.over - 0.06)
    }

    /// Where you are `t` seconds in: up first, then across, then down.
    pub fn at(&self) -> Vec3 {
        let k = (self.t / self.secs).clamp(0.0, 1.0);
        let ease = |x: f32| x * x * (3.0 - 2.0 * x);
        let across = ease(((k - 0.25) / 0.75).clamp(0.0, 1.0));
        let flat = self.from.lerp(self.to, across);
        let up = self.from.y + (self.over - self.from.y) * ease((k / 0.55).min(1.0));
        let down = ease(((k - 0.6) / 0.4).clamp(0.0, 1.0));
        flat.with_y(up + (self.to.y - up) * down)
    }
}

/// What you weigh with nothing on you, kg.
const BODY_KG: f32 = 75.0;

/// Your speed over the ground `dt` later, going from `vel` towards `want`. Your legs can only push
/// so hard: the more there is of you, the longer it takes to get going, to stop and to change
/// direction, and boots that slip push less.
pub fn momentum(vel: Vec2, want: Vec2, kg: f32, grip: f32, dt: f32) -> Vec2 {
    /// Newtons through your boots, and watts once you're moving.
    const PUSH: f32 = 950.0;
    const POWER: f32 = 1250.0;
    /// How sharply you settle on the pace you want.
    const SETTLE: f32 = 12.0;
    let off = want - vel;
    let speed = vel.length();
    let along = if speed > 0.2 { vel / speed } else { off.normalize_or_zero() };
    let gain = off.dot(along);
    let across = off - along * gain;
    let push = PUSH / kg * grip;
    let most = if gain > 0.0 { push.min(POWER / (kg * speed.max(0.5))) } else { push.max(5.0) };
    let a = along * (gain * SETTLE).clamp(-most, most) + (across * SETTLE).clamp_length_max((push * 0.9).max(4.5));
    vel + a * dt
}

/// What a slope does to you, walking along `dir` (level, unit length) on ground facing `n`: how
/// fast you go, and how hard it is on your breath.
fn hill(n: Vec3, dir: Vec3) -> (f32, f32) {
    let climb = -(n.x * dir.x + n.z * dir.z) / n.y.max(0.2);
    if climb > 0.0 {
        ((1.0 - 0.7 * climb).max(0.2), 1.0 + 1.4 * climb.min(1.0))
    } else {
        // A gentle way down helps you along; a steep one wants care.
        let down = -climb;
        ((1.0 + 0.25 * down).min(1.06) - 0.5 * (down - 0.5).clamp(0.0, 0.8), 1.0)
    }
}

#[allow(clippy::too_many_arguments)]
fn movement(
    keys: Res<ButtonInput<KeyCode>>,
    (binds, settings): (Res<crate::settings::Binds>, Res<crate::settings::Settings>),
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    terrain: Res<Terrain>,
    colliders: Res<Colliders>,
    inv: Res<crate::items::Inventory>,
    (focus, build, medic): (Res<Focus>, Res<crate::building::BuildState>, Res<crate::health::Medic>),
    mut body: ResMut<Body>,
    mut vitals: ResMut<Vitals>,
    mut q: Query<(&mut Player, &mut Transform)>,
    mut notify: MessageWriter<Notify>,
) {
    use crate::settings::Action;
    let Ok((mut p, mut tr)) = q.single_mut() else { return };
    let dt = time.delta_secs().min(0.05);
    tr.rotation = Quat::from_rotation_y(p.yaw);
    // Mid-climb: carried along until it's done.
    if let Some(mut v) = p.vault {
        v.t += dt;
        tr.translation = v.at();
        p.vel = Vec3::ZERO;
        p.moving = 0.0;
        p.sprinting = false;
        p.lean += (0.0 - p.lean) * (dt * 10.0).min(1.0);
        (p.lean_v, p.jolt) = (0.0, Vec3::ZERO);
        p.vault = (v.t < v.secs).then_some(v);
        if p.vault.is_none() {
            tr.translation = v.to;
            p.grounded = true;
            p.shake = p.shake.max(0.25);
        }
        return;
    }
    let held = |a: Action| binds.pressed(&keys, a);
    let mut wish = Vec3::ZERO;
    // (Out over what you're behind with Alt+W, you're not walking into it.)
    let over = p.blind != Vec2::ZERO && held(Action::BlindFire) && binds.key(Action::BlindFire) == binds.key(Action::Forward);
    if held(Action::Forward) && !over { wish.z -= 1.0; }
    if held(Action::Back) { wish.z += 1.0; }
    if held(Action::Left) { wish.x -= 1.0; }
    if held(Action::Right) { wish.x += 1.0; }
    // Bit by bit to one side, and you stay there. (Reaching for Alt as you strafe doesn't start it.)
    for (a, s) in [(Action::EaseLeft, -1.0), (Action::EaseRight, 1.0)] {
        if binds.just_pressed(&keys, a) {
            p.easing = s;
        } else if p.easing == s && !held(a) {
            p.easing = 0.0;
        }
    }
    if p.easing != 0.0 {
        let on = if p.easing < 0.0 { (Action::EaseLeft, Action::Left) } else { (Action::EaseRight, Action::Right) };
        if binds.key(on.0) == binds.key(on.1) {
            wish.x -= p.easing;
        }
        p.eased = (p.eased + p.easing * dt * 1.1).clamp(-1.0, 1.0);
    }

    // Stance. Crouch gets you up off your belly; so does trying to jump or sprint.
    let mut crouching = held(Action::Crouch) || (settings.ctrl_crouch && keys.pressed(KeyCode::ControlLeft));
    if settings.toggle_crouch {
        if binds.just_pressed(&keys, Action::Crouch) || settings.ctrl_crouch && keys.just_pressed(KeyCode::ControlLeft) {
            // (From your belly, the key only gets you up to a crouch.)
            p.crouch_on = !p.crouch_on || p.want_prone;
            if !p.crouch_on {
                p.stance = None;
            }
        } else if binds.just_pressed(&keys, Action::Jump) || (p.ads < 0.2 && held(Action::Sprint) && wish.z < 0.0) {
            p.crouch_on = false;
        }
        crouching = p.crouch_on;
    }
    if !build.active && binds.just_pressed(&keys, Action::Prone) && p.grounded {
        p.want_prone = !p.want_prone;
    }
    let up = binds.just_pressed(&keys, Action::Jump) || binds.just_pressed(&keys, Action::Crouch) || (p.ads < 0.2 && held(Action::Sprint) && wish.z < 0.0);
    let was_prone = p.want_prone;
    if p.want_prone && up {
        p.want_prone = false;
    }
    // Under something too low to kneel beneath, you stay down.
    let down = p.want_prone || p.prone > 0.5 && !colliders.room_at(tr.translation, RADIUS * 0.9, 1.15);
    // (All of you goes, so it's slow to start and it doesn't stop dead: slower still with a lot on
    // your back, and getting up is harder than getting down.)
    let mut belly = Spring { x: p.prone, v: p.prone_v };
    belly.step(if down { 1.0 } else { 0.0 }, if down { 1.55 } else { 1.30 } - 0.45 * (inv.load().kg / 70.0).clamp(0.0, 1.0), 1.0, dt);
    (p.prone, p.prone_v) = if !down && belly.x < 0.004 { (0.0, 0.0) } else { (belly.x.min(1.0), belly.v) };
    // Hold crouch to go all the way down. Turn the wheel while you hold it and you stop at that
    // height, and stay there when you let go; another tap stands you up. (With a toggle, the wheel
    // still wants the key held.)
    let on_key = held(Action::Crouch) || settings.ctrl_crouch && keys.pressed(KeyCode::ControlLeft);
    let wheel = if build.active || medic.pick.is_some() || p.wheel_taken { 0.0 } else { scroll.delta.y };
    let (was_held, turned) = p.crouch_key;
    if crouching {
        p.crouch_key = (true, was_held && turned || wheel != 0.0 && on_key);
        if wheel != 0.0 && on_key {
            p.stance = Some((p.stance.unwrap_or(1.0) - wheel.signum() * 0.15).clamp(0.0, 1.0));
        }
    } else {
        if was_held && !turned || p.stance.is_some_and(|s| s < 0.05) || up {
            p.stance = None;
        }
        p.crouch_key = (false, false);
    }
    let load = inv.load();
    let bulk = (load.kg / 70.0).clamp(0.0, 1.0);
    let kg = BODY_KG + load.kg;
    let mut low = if p.prone > 0.5 { 1.0 } else { p.stance.unwrap_or(if crouching { 1.0 } else { 0.0 }) };
    // Only as far up as there's room under something low.
    while low < p.crouch - 0.01 && low < 1.0 && !colliders.room_at(tr.translation, RADIUS * 0.9, HEIGHT - 0.05 - low * 0.6) {
        low += 0.1;
    }
    let mut knees = Spring { x: p.crouch, v: p.crouch_v };
    knees.step(low.min(1.0), 2.7 - 1.1 * bulk, 1.0, dt);
    let rose = p.crouch - knees.x;
    (p.crouch, p.crouch_v) = (knees.x.clamp(0.0, 1.0), knees.v);
    if p.crouch < 0.004 && low == 0.0 {
        p.crouch = 0.0;
    }
    // Getting up with all that on is work.
    if rose > 0.0 && p.prone < 0.5 {
        vitals.stamina = (vitals.stamina - rose * 2.5 * kg / 85.0).max(0.0);
    }

    // How fast, and so how quietly, you walk: turn the wheel, or tap the key for silent or loud.
    let (was_down, set) = p.quiet_key;
    if held(Action::Quiet) {
        p.quiet_key = (true, was_down && set || wheel != 0.0);
        if wheel != 0.0 {
            p.pace = (p.pace + wheel.signum() * 0.2).clamp(0.0, 1.0);
        }
    } else {
        if was_down && !set {
            p.pace = if p.pace > 0.3 { 0.0 } else { 1.0 };
        }
        p.quiet_key = (false, false);
        // The wheel by itself is how fast you walk.
        if wheel != 0.0 && !on_key {
            p.pace = (p.pace + wheel.signum() * 0.1).clamp(0.0, 1.0);
        }
    }

    // Lean, as far as there's room. E leans right only when it has nothing to open or talk to.
    let e_busy = binds.key(Action::LeanRight) == binds.key(Action::Interact) && p.ads < 0.4 && (focus.target.is_some() || focus.water);
    let mut lean = 0.0;
    if held(Action::LeanLeft) { lean -= 1.0; }
    if held(Action::LeanRight) && !e_busy { lean += 1.0; }
    if lean != 0.0 || p.sprinting || build.active || p.vault.is_some() {
        p.eased = 0.0;
    }
    lean = if lean == 0.0 { p.eased } else { lean };
    // (With the gun held out by itself, your head stays where it is.)
    if p.sprinting || build.active || p.blind != Vec2::ZERO {
        lean = 0.0;
    }
    if lean != 0.0 {
        let side = tr.rotation * Vec3::X * lean;
        let eye = tr.translation + Vec3::Y * p.eye();
        if let Some(h) = colliders.raycast(eye, side, LEAN_SIDE + 0.18) {
            lean *= ((h.dist - 0.18) / LEAN_SIDE).clamp(0.0, 1.0);
        }
    }
    // Your head goes over like the weight it is, and comes back the same way.
    let mut head = Spring { x: p.lean, v: p.lean_v };
    head.step(lean, 1.9 - 0.4 * bulk, 0.82, dt);
    (p.lean, p.lean_v) = (head.x.clamp(-1.0, 1.0), head.v);

    // Load (items::Load): gentle steps from comfortable to overloaded, never rooted to the spot.
    let busy = medic.job.is_some();
    let forward_only = wish.z < 0.0 && wish.x.abs() < 0.5;
    let can_run = forward_only && p.crouch < 0.3 && p.prone < 0.2 && p.ads < 0.2 && load.can_sprint() && !body.limping();
    // Once out of breath you need a moment before you can run again.
    let breath = vitals.stamina > if p.sprinting { 0.5 } else { 12.0 };
    p.sprinting = held(Action::Sprint) && can_run && breath && !busy;
    // (How long it takes to get there is up to `momentum`.)
    let speed = if p.sprinting {
        6.0
    } else if p.prone > 0.5 {
        0.75
    } else {
        // The lower you go, the slower.
        let tall = if p.ads > 0.5 { 1.3 + 1.0 * p.pace } else { 1.4 + 2.1 * p.pace };
        tall + ((1.0 + 0.9 * p.pace) - tall) * p.crouch
    };
    let speed = speed * load.speed() * body.speed() * if busy && !p.knack.top.walk { 0.55 } else { 1.0 };
    // Sideways and backwards are slower than forwards.
    let dir = wish.normalize_or_zero();
    let speed = speed * if dir.z > 0.1 { 0.75 } else if dir.x.abs() > 0.9 { 0.88 } else { 1.0 };
    let ground_h = terrain.height(tr.translation.x, tr.translation.z);
    let depth = terrain.water_at(tr.translation.x, tr.translation.z) - ground_h;
    let wading = if depth > 0.3 { 0.55 } else { 1.0 };
    let heading = Quat::from_rotation_y(p.yaw) * dir;
    // Hills, when it's the ground you're on and not a floor or a roof.
    let on_ground = p.grounded && tr.translation.y - ground_h < 0.12;
    let (hill_speed, effort) = if on_ground { hill(terrain.normal(tr.translation.x, tr.translation.z), heading) } else { (1.0, 1.0) };
    // What's under your boots.
    if p.grounded {
        if let Some(f) = crate::ground::under(tr.translation, &terrain, &colliders) {
            p.ground = f.kind;
        }
    }
    let target = heading * speed * wading * hill_speed * p.ground.going();
    let horiz = p.vel.xz();
    let new = if p.grounded { momentum(horiz, target.xz(), kg, p.ground.grip(), dt) } else { horiz + (target.xz() - horiz) * (1.6 * dt) };
    (p.vel.x, p.vel.z) = (new.x, new.y);
    let gone = new - horiz;
    p.jolt = tr.rotation.inverse() * Vec3::new(gone.x, 0.0, gone.y);
    // Moving yourself costs more the more of you there is.
    let mass = (kg / 85.0).sqrt();
    if p.sprinting && new.length() > 1.0 {
        vitals.stamina = (vitals.stamina - 10.5 * mass * effort * p.knack.tire * load.stamina_drain() * dt / body.wind().max(1.0)).max(0.0);
        vitals.winded = 1.1;
    } else if load.strain() > 1.0 && p.grounded && new.length() > 1.2 && vitals.stamina > 20.0 {
        // Overloaded, even a walk wears you down.
        vitals.stamina -= 1.6 * (load.strain() - 1.0).min(1.5) * new.length() * effort * p.knack.tire * dt;
        vitals.winded = vitals.winded.max(0.4);
    }
    // Jump, or climb what's in front of you.
    if binds.just_pressed(&keys, Action::Jump) && p.grounded && !was_prone && p.prone < 0.2 && !build.active && !busy {
        let fwd = tr.rotation * Vec3::NEG_Z;
        let climb = if wish.z < 0.0 && !body.limping() { vault_ahead(&colliders, &terrain, tr.translation, fwd) } else { None };
        if let Some(v) = climb.filter(|_| vitals.stamina > 8.0) {
            vitals.stamina = (vitals.stamina - 8.0 * mass).max(0.0);
            // (Hauling yourself over is mostly arms.)
            vitals.arms = (vitals.arms - 14.0 * mass).max(0.0);
            vitals.winded = 0.8;
            p.vault = Some(Vault { secs: v.secs * (1.0 + 0.5 * bulk), ..v });
            return;
        }
        if body.limping() {
            notify.write(Notify("You can't jump on that leg".into()));
        } else if vitals.stamina > 12.0 && p.crouch < 0.4 && load.can_sprint() {
            p.vel.y = 4.6 - 0.5 * bulk;
            p.grounded = false;
            vitals.stamina = (vitals.stamina - 11.0 * mass).max(0.0);
            vitals.arms = (vitals.arms - 4.0 * mass).max(0.0);
            vitals.winded = 1.0;
        }
    }
    p.vel.y -= 18.0 * dt;
    let before = tr.translation;
    let mut pos = tr.translation + p.vel * dt;
    colliders.resolve(&mut pos, RADIUS, p.height().max(0.9));
    // Deep water and the map edge are walls.
    let depth_new = terrain.water_at(pos.x, pos.z) - terrain.height(pos.x, pos.z);
    if depth_new > 1.35 || !terrain.in_play_area(pos.x, pos.z) {
        pos.x = before.x;
        pos.z = before.z;
    }
    let mut floor = terrain.height(pos.x, pos.z);
    if let Some(top) = colliders.floor_under(pos, RADIUS, 0.55) {
        floor = floor.max(top);
    }
    // On your feet, a step up or down is just walking: your view follows it over a few frames.
    let walking = p.grounded && p.vel.y <= 0.0;
    if walking && (pos.y <= floor || pos.y - floor <= 0.3) {
        let up = floor - before.y;
        if up.abs() > 0.05 {
            p.step = (p.step - up).clamp(-0.5, 0.5);
        }
        pos.y = pos.y.min(floor);
    }
    if pos.y <= floor {
        pos.y = floor;
        let fell = -p.vel.y;
        if !p.grounded && fell > 5.0 {
            p.shake = p.shake.max((fell - 4.0) * 0.12).min(1.2);
        }
        // Landing takes the run out of you: no hopping along to go faster.
        if !p.grounded && fell > 3.0 {
            let keep = if fell > 6.5 { 0.25 } else { 0.55 };
            p.vel.x *= keep;
            p.vel.z *= keep;
        }
        if !p.grounded && fell > 1.2 {
            // Heavier, your knees give further.
            p.landed = (fell, 0.0);
            p.knees.knock((0.017 * fell * mass).min(0.24), 1.9, 0.68);
            p.jolt.y += fell;
        }
        if body.fall(fell) {
            vitals.hurt = 4.0;
            notify.write(Notify("You landed badly".into()));
        }
        p.vel.y = 0.0;
        p.grounded = true;
    } else if pos.y - floor > 0.08 {
        p.grounded = false;
    }
    let moved = (pos - before).with_y(0.0).length() / dt.max(1e-4);
    p.moving = moved;
    if p.grounded {
        // Longer strides the faster you go: two and a half steps a second at a jog.
        p.bob += moved * dt * std::f32::consts::PI / (0.5 + 0.25 * moved);
    }
    // How far off you'd be heard.
    p.noise = if moved < 0.4 || !p.grounded {
        0.0
    } else if p.sprinting {
        32.0
    } else if p.prone > 0.5 {
        2.5
    } else {
        (3.0 + 13.0 * p.pace * p.pace) * (1.0 - 0.55 * p.crouch)
    } * (1.0 + 0.4 * bulk) * p.ground.loud() * p.knack.noise;
    if p.knack.top.silent && p.crouch > 0.6 && !p.sprinting {
        p.noise = 0.0;
    }
    // Panting gives you away too.
    p.noise = p.noise.max(p.clatter).max(9.0 * (1.0 - vitals.stamina / 25.0).max(0.0));
    p.clatter = (p.clatter - dt * 55.0).max(0.0);
    tr.translation = pos;
}

/// Seconds from the wheel to standing beside the door.
const OUT: f32 = 0.62;

/// How far your head still is from where it'll be, `u` of the way out: across, under the door frame, and up.
fn climbing(from: Vec3, u: f32) -> Vec3 {
    let u = u.clamp(0.0, 1.0);
    let k = u * u * (3.0 - 2.0 * u);
    from * (1.0 - k) - Vec3::Y * 0.13 * (u * std::f32::consts::PI).sin().powi(2)
}

pub(crate) fn camera_motion(time: Res<Time>, body: Res<Body>, mut players: Query<&mut Player>, mut cam: Query<&mut Transform, With<PlayerCamera>>) {
    let (Ok(mut p), Ok(mut ct)) = (players.single_mut(), cam.single_mut()) else { return };
    let eye = p.eye();
    let amp = (p.moving / 5.0).min(1.0) * (1.0 - p.ads * 0.8);
    p.step *= (-time.delta_secs() * 11.0).exp();
    // A bad leg dips on every other step.
    let limp = if body.limping() { (0.5 + 0.5 * p.bob.sin()) * 0.06 * (p.moving / 2.0).min(1.0) } else { 0.0 };
    // Once a step: lowest as a foot comes down, highest as you pass over it.
    let bob_y = (0.5 - 0.5 * (p.bob * 2.0).cos()) * 0.036 * amp - limp;
    let bob_x = p.bob.sin() * 0.03 * amp;
    p.shake = (p.shake - time.delta_secs() * 3.0).max(0.0);
    let s = p.shake * p.shake;
    let t = time.elapsed_secs();
    let shake = Vec3::new((t * 53.0).sin(), (t * 61.0).cos(), 0.0) * s * 0.03;
    // Climbing: the view dips as you haul yourself up.
    let heave = p.vault.map_or(0.0, |v| (v.t / v.secs * std::f32::consts::PI).sin());
    let lean = p.lean * (1.0 - p.prone * 0.5);
    // Landing: your knees give, then straighten. Setting off and stopping tip your head.
    let dt = time.delta_secs().min(0.05);
    p.landed.1 += dt;
    p.knees.step(0.0, 1.9, 0.68, dt);
    let shove = p.jolt.z * 0.028 * (1.0 - 0.6 * p.ads);
    p.tip.shove(shove);
    p.tip.step(0.0, 1.5, 0.6, dt);
    let (knees, tip) = (p.knees.x, p.tip.x.clamp(-0.03, 0.03));
    // Your weight goes over a little with a sidestep.
    let side = (Quat::from_rotation_y(-p.yaw) * p.vel).x / 3.5 * (1.0 - 0.7 * p.ads) * (1.0 - p.prone);
    let mut out = Vec3::ZERO;
    if let Some((from, t)) = p.climb_out {
        out = Quat::from_rotation_y(-p.yaw) * climbing(from, t / OUT);
        p.climb_out = (t < OUT).then_some((from, t + dt));
    }
    p.eyes_at = Vec3::new(bob_x + lean * LEAN_SIDE, eye + p.step + bob_y - lean.abs() * 0.05 - heave * 0.16 - knees - p.blind.y * 0.08 * (1.0 - p.prone), 0.0) + shake;
    ct.translation = p.eyes_at + out;
    let roll = Quat::from_rotation_z(bob_x * 0.15 + shake.x * 2.0 - lean * LEAN_ROLL + heave * 0.05 - side.clamp(-1.0, 1.0) * 0.009);
    // Dazed, your head goes its own way.
    let swim = crate::daze::swim(t, p.dazed);
    let (roll, tip) = (roll * Quat::from_rotation_z(swim.z), tip + swim.y);
    let ahead = Quat::from_rotation_x(p.pitch - heave * 0.12 + tip) * roll;
    ct.rotation = Quat::from_rotation_y(p.glance.x + swim.x) * Quat::from_rotation_x(p.pitch + p.glance.y - heave * 0.12 + tip) * roll;
    // The gun stays pointing where the body does.
    p.gun_turn = ct.rotation.inverse() * ahead;
}

/// Keeps count of this life. A new one starts when you get up again.
fn tally(time: Res<Time>, mode: Res<UiMode>, mut o: ResMut<Outing>, scavs: Query<(Entity, &crate::ai::Scav)>, mut seen: Local<bevy::platform::collections::HashSet<Entity>>) {
    match *mode {
        UiMode::Menu => return,
        UiMode::Dead => {
            o.over += time.delta_secs();
            return;
        }
        _ => {}
    }
    if o.over > 0.0 {
        *o = Outing::default();
    }
    o.secs += time.delta_secs();
    for (e, s) in &scavs {
        if s.dead && seen.insert(e) && s.by_player {
            o.downed += 1;
        }
    }
}

/// You go down: the view drops to the ground and rolls onto its side.
fn collapse(mode: Res<UiMode>, o: Res<Outing>, players: Query<&Player>, mut cam: Query<&mut Transform, With<PlayerCamera>>, mut from: Local<Option<Transform>>) {
    if *mode != UiMode::Dead {
        *from = None;
        return;
    }
    let (Ok(p), Ok(mut ct)) = (players.single(), cam.single_mut()) else { return };
    let start = *from.get_or_insert(*ct);
    // Falling speeds up, then stops with a small bounce.
    let t = (o.over / 0.85).min(1.0);
    let bounce = ((o.over - 0.85).max(0.0) * 14.0).sin() * (-(o.over - 0.85).max(0.0) * 7.0).exp() * 0.05;
    let k = t * t;
    let side = if p.lean < 0.0 { 1.0 } else { -1.0 };
    let down = Quat::from_rotation_x(p.pitch.clamp(-0.2, 0.25)) * Quat::from_rotation_z(side * 1.22);
    ct.translation = start.translation.lerp(Vec3::new(-side * 0.35, 0.2, 0.0), k) + Vec3::Y * bounce.abs();
    ct.rotation = start.rotation.slerp(down, k);
}

/// Rounds snapping past your head shake your aim and narrow your view until they stop. Getting low
/// or behind something settles you sooner.
fn under_fire(
    time: Res<Time>,
    mode: Res<UiMode>,
    mut shots: MessageReader<crate::weapons::Gunshot>,
    mut players: Query<&mut Player>,
    mut cam: Query<(&GlobalTransform, &mut Vignette), With<PlayerCamera>>,
    mut base: Local<Option<f32>>,
) {
    let (Ok(mut p), Ok((eye, mut dark))) = (players.single_mut(), cam.single_mut()) else { return };
    let base = *base.get_or_insert(dark.intensity);
    let mut close = 0.0f32;
    for near in shots.read().filter_map(|s| s.crack) {
        close += pinning(near.distance(eye.translation())) * p.knack.shaken;
    }
    if close > 0.0 {
        p.pinned = (p.pinned + close).min(1.0);
        p.shake = p.shake.max(0.3 + 0.35 * close.min(1.0));
    }
    let low = p.crouch.max(p.prone).max(p.rest);
    p.pinned = if *mode == UiMode::Dead { 0.0 } else { (p.pinned - time.delta_secs() * (0.28 + 0.30 * low)).max(0.0) };
    let want = base + 0.62 * p.pinned * p.pinned.sqrt() + 0.4 * p.dazed;
    if (dark.intensity - want).abs() > 1e-4 {
        dark.intensity = want;
    }
}

/// How much one round passing this many metres from your head adds.
fn pinning(off: f32) -> f32 {
    0.34 * (1.0 - off / 2.5).clamp(0.0, 1.0)
}

fn vitals(time: Res<Time>, mode: Res<UiMode>, mut v: ResMut<Vitals>, mut body: ResMut<Body>, q: Query<&Player>) {
    // Nothing runs down on the title screens or once you're dead.
    if matches!(*mode, UiMode::Dead | UiMode::Menu) {
        return;
    }
    let dt = time.delta_secs();
    let (sprint, breath, ads, steady) = q.single().map(|p| (p.sprinting, p.breath, p.ads, p.sway() * p.burden)).unwrap_or((false, false, 0.0, 1.0));
    let top = q.single().map(|p| p.knack.top).unwrap_or_default();
    v.winded = (v.winded - dt).max(0.0);
    if !sprint && v.winded <= 0.0 {
        v.stamina = (v.stamina + dt * 10.0 * body.wind() * if top.wind { 1.33 } else { 1.0 }).min(100.0);
    }
    // Holding a rifle up wears your arms out slowly, holding your breath quickly.
    v.arms = if breath {
        v.arms - dt * if top.breath { 7.5 } else { 15.0 }
    } else if ads > 0.5 {
        v.arms - dt * 1.8 * steady
    } else if v.winded <= 0.0 {
        v.arms + dt * 16.0 * body.wind()
    } else {
        v.arms
    }
    .clamp(0.0, 100.0);
    crate::health::passing(dt, &mut body, &mut v, sprint);
    v.hurt = (v.hurt - dt).max(0.0);
    v.drink_cd = (v.drink_cd - dt).max(0.0);
}

#[allow(clippy::too_many_arguments)]
fn take_damage(
    mut msgs: MessageReader<Damage>,
    (mut v, mut body): (ResMut<Vitals>, ResMut<Body>),
    mut mode: ResMut<UiMode>,
    mut inv: ResMut<Inventory>,
    mut q: Query<(&mut Player, &Transform)>,
    mut looting: ResMut<Looting>,
    (mut rng, mut outing): (ResMut<WorldRng>, ResMut<Outing>),
    (mut notify, mut sfx, mut deeds): (MessageWriter<Notify>, MessageWriter<crate::audio::Sfx>, MessageWriter<Deed>),
    (driving, mut trucks): (Option<Res<crate::drive::Driving>>, Query<&mut crate::drive::Truck>),
) {
    let Ok((mut p, tr)) = q.single_mut() else { return };
    // Filming the trailer: scavs shoot at the camera, which mustn't flinch or die.
    if crate::trailer::active() {
        msgs.clear();
        return;
    }
    for d in msgs.read() {
        if *mode == UiMode::Dead {
            continue;
        }
        // In a truck, what would have hit you low down hits the door.
        if let Some(mut t) = driving.as_ref().and_then(|w| w.truck).filter(|_| crate::drive::shields(d.part)).and_then(|e| trucks.get_mut(e).ok()) {
            t.hp = (t.hp - d.amount * 0.12).max(0.0);
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Clang, at: Some(tr.translation + Vec3::Y * 0.7) });
            p.shake = p.shake.max(0.25);
            continue;
        }
        // Plates stop what they can, where they cover you.
        let luck = rand::Rng::random::<f32>(&mut rng.0);
        outing.hit = Some((d.part, d.from.distance(tr.translation), outing.secs));
        let (dmg, through, plate) = crate::ballistics::through_armour(&mut inv, d.part, d.amount, d.pen, luck, p.knack.plate);
        if through || !p.knack.top.no_bruise {
            crate::health::shot(&mut body, d.part, dmg, through, &mut rng);
        }
        if d.part == Part::Head && !through {
            p.dazed = p.dazed.max(crate::daze::by_helmet(d.amount) * p.knack.shaken.max(0.5));
        }
        deeds.write(if through { Deed::Hurt(dmg) } else { Deed::Stopped });
        v.health = body.overall();
        v.hurt = 4.0;
        if let Some(c) = plate {
            if !through {
                notify.write(Notify(format!("Your {} stopped it ({:.0}% left)", if d.part == Part::Head { "helmet" } else { "armour" }, c * 100.0)));
            }
        }
        sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Hurt, at: None });
        p.shake = (p.shake + d.amount / 30.0).min(1.2);
        // Getting shot flinches your aim.
        p.kick += Vec2::new(d.amount / 1500.0 * if d.part == Part::LeftArm { 1.0 } else { -1.0 }, (d.amount / 700.0) * if d.from.y > tr.translation.y { 1.0 } else { -1.0 });
    }
    if body.dead() && !matches!(*mode, UiMode::Dead | UiMode::Menu) {
        v.health = 0.0;
        *mode = UiMode::Dead;
        looting.0 = None;
        // What you had stays on you till you get up again somewhere else (`respawn`).
    }
}

fn respawn(
    keys: Res<ButtonInput<KeyCode>>,
    mut mode: ResMut<UiMode>,
    (mut v, mut body): (ResMut<Vitals>, ResMut<Body>),
    mut inv: ResMut<Inventory>,
    spawn: Res<SpawnPoint>,
    level: Res<crate::level::Level>,
    mut q: Query<(&mut Player, &mut Transform)>,
    (mut commands, mut notify): (Commands, MessageWriter<Notify>),
) {
    if *mode != UiMode::Dead || !keys.just_pressed(KeyCode::Space) {
        return;
    }
    *v = Vitals::default();
    *body = Body::default();
    // A name people know gets you a better kit (level.rs).
    let mut kit = crate::level::kit(level.level());
    if let Ok((mut p, mut tr)) = q.single_mut() {
        crate::drops::fall(&mut commands, &mut inv, tr.translation);
        std::mem::swap(&mut kit.pouch, &mut inv.pouch);
        *inv = kit;
        notify.write(Notify("Your gear is where you fell, marked with a skull on your map. It stays there till you fetch it.".into()));
        tr.translation = spawn.0 + Vec3::Y * 0.2;
        *p = Player { yaw: p.yaw, pace: p.pace, knack: p.knack, ..default() };
    }
    *mode = UiMode::Play;
}

pub(crate) fn focus(
    mode: Res<UiMode>,
    terrain: Res<Terrain>,
    colliders: Res<Colliders>,
    mut focus: ResMut<Focus>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
    things: Query<(Entity, &GlobalTransform, &Interactable, Option<&Visibility>)>,
    driving: Option<Res<crate::drive::Driving>>,
) {
    focus.target = None;
    focus.water = false;
    focus.at = None;
    if *mode != UiMode::Play || !crate::drive::on_foot(driving) {
        return;
    }
    let Ok(ct) = cam.single() else { return };
    let o = ct.translation();
    let d = ct.forward().as_vec3();
    let reach = 2.6;
    let mut best: Option<(f32, Entity, Interact, String)> = None;
    let mut wide = 0.0;
    for (e, gt, it, vis) in &things {
        if matches!(vis, Some(Visibility::Hidden)) {
            continue;
        }
        let c = gt.translation() + Vec3::Y * it.radius * 0.6;
        if c.distance(o) > reach + it.radius {
            continue;
        }
        // (Standing right up against something big, you're inside its reach already.)
        let inside = (c.distance(o) < it.radius && d.dot(c - o) > 0.0).then_some(0.0);
        if let Some(t) = inside.or_else(|| crate::physics::ray_sphere(o, d, c, it.radius)) {
            // Not through a wall: some part of it has to be in the same room as you are.
            let near = if it.kind == Interact::Door { 0.5 } else { 0.2 };
            let seen = || [c, gt.translation() + Vec3::Y * 0.1, c + Vec3::Y * it.radius * 0.5].into_iter().any(|p| colliders.within_reach(o, p, near, e));
            // (Something small on a desk comes before the desk, if you're looking at it.)
            let first = best.as_ref().is_none_or(|b| if it.radius < wide * 0.7 { true } else { it.radius * 0.7 <= wide && t < b.0 });
            if t < reach && first && seen() {
                wide = it.radius;
                best = Some((t, e, it.kind, it.label.clone()));
            }
        }
    }
    let wall = colliders.raycast(o, d, reach);
    // What you're looking straight at counts wherever on it you look: a door is taller than the
    // reach of its handle. (But not before something small that's lying on it.)
    if let Some(w) = &wall
        && let Some((e, _, it, _)) = w.entity.and_then(|e| things.get(e).ok()).filter(|q| !matches!(q.3, Some(Visibility::Hidden)))
        && (best.is_none() || wide >= it.radius * 0.7)
    {
        best = Some((w.dist, e, it.kind, it.label.clone()));
    }
    if let Some((t, e, kind, label)) = best {
        let blocked = wall.as_ref().is_some_and(|w| w.dist + 0.25 < t && w.entity != Some(e));
        if !blocked {
            focus.target = Some((e, kind, label));
            focus.at = Some(o + d * wall.map_or(t + 0.1, |w| w.dist.min(t + 0.4)));
            return;
        }
    }
    if let Some((t, _)) = terrain.raycast(o, d, 3.2) {
        let p = o + d * t;
        if p.y < terrain.water_at(p.x, p.z) + 0.05 && wall.is_none_or(|w| w.dist > t) {
            focus.water = true;
            focus.at = Some(p);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn interact(
    binds: Res<crate::settings::Binds>,
    keys: Res<ButtonInput<KeyCode>>,
    (focus, hands): (Res<Focus>, Res<crate::weapons::Hands>),
    mut mode: ResMut<UiMode>,
    mut looting: ResMut<Looting>,
    mut inv: ResMut<Inventory>,
    mut v: ResMut<Vitals>,
    mut rng: ResMut<WorldRng>,
    mut spawn: ResMut<SpawnPoint>,
    mut fibers: Query<(&mut FiberPlant, &mut Visibility)>,
    transforms: Query<&GlobalTransform>,
    (mut notify, mut reach): (MessageWriter<Notify>, ResMut<crate::reach::Reach>),
    (mut talk, mut deeds, mut errand): (MessageWriter<crate::story::TalkTo>, MessageWriter<Deed>, MessageWriter<crate::errands::Begin>),
    (mut structures, mut locks, mut rooms): (Query<&mut crate::building::Structure>, Query<&mut crate::locks::Locked>, Query<&mut crate::locks::RoomDoor>),
    (mut truck, mut train, mut doors, mut station): (MessageWriter<crate::drive::Use>, MessageWriter<crate::gym::Train>, MessageWriter<DoorToggle>, MessageWriter<crate::raid::lair::Touched>),
    (mut commands, fed, held, mut medic): (Commands, crate::homestead::IsFed, Query<&crate::share::InUse>, ResMut<crate::health::Medic>),
) {
    if *mode != UiMode::Play {
        return;
    }
    let asked = binds.just_pressed(&keys, crate::settings::Action::Interact);
    // Down the sights, the key is for leaning, if they share one.
    let leaning = hands.ads > 0.4 && binds.key(crate::settings::Action::Interact) == binds.key(crate::settings::Action::LeanRight);
    if asked && !leaning && !reach.on() {
        use crate::reach::How;
        let near = |e: Entity| transforms.get(e).map(|t| t.translation());
        match &focus.target {
            Some((e, kind, _)) => match (How::of(*kind), near(*e)) {
                (Some(how), Ok(at)) => {
                    let shut = locks.get(*e).is_ok_and(|l| !l.unlocked);
                    if let Some(l) = locks.get(*e).ok().filter(|l| shut && crate::locks::opener(&inv, l.lock).is_none()) {
                        notify.write(Notify(l.hint()));
                        return;
                    }
                    reach.start(if shut { How::Key } else { how }, Some((*e, *kind)), focus.at.unwrap_or(at));
                }
                // Somebody to talk to.
                _ => {
                    talk.write(crate::story::TalkTo(*e));
                }
            },
            None if focus.water => reach.start(How::Dip, None, focus.at.unwrap_or_default()),
            None => {}
        }
        return;
    }
    // The hand's got there.
    let Some(touched) = reach.touch.take() else { return };
    if let Some((e, kind)) = &touched {
        if let Some(who) = crate::share::taken(*kind, *e, &held) {
            notify.write(Notify(format!("{who} is going through that")));
            return;
        }
        match kind {
            Interact::Loot => {
                let room = rooms.get_mut(*e).ok();
                if let Ok(mut l) = locks.get_mut(*e)
                    && !l.unlocked
                {
                    if crate::locks::opener(&inv, l.lock) == Some(ItemId::BoltCutters) {
                        let blunt = rand::random_bool(crate::locks::BLUNTS);
                        if blunt {
                            inv.take(ItemId::BoltCutters, 1);
                        }
                        notify.write(Notify(if blunt { "The padlock gives, and so do the bolt cutters".into() } else { "The padlock drops off".to_string() }));
                    } else {
                        notify.write(Notify(format!("The {} turns", l.lock.key().def().name.to_lowercase())));
                    }
                    l.unlocked = true;
                    deeds.write(Deed::Unlocked);
                }
                if let Some(mut d) = room {
                    d.open = !d.open;
                    return;
                }
                looting.0 = Some(*e);
                *mode = UiMode::Inventory;
            }
            Interact::Workbench => {
                looting.0 = None;
                *mode = UiMode::Inventory;
            }
            Interact::Fiber => {
                if let Ok((mut plant, mut vis)) = fibers.get_mut(*e) {
                    let n = pick_fiber(&mut plant, &mut vis, &mut rng.0, &mut notify);
                    if n > 0 && inv.add(Item::new(crate::items::ItemId::Fiber, n)).is_some() {
                        notify.write(Notify("Inventory full".into()));
                    }
                }
            }
            Interact::Door => {
                doors.write(DoorToggle(*e));
            }
            Interact::Talk | Interact::Help => {}
            Interact::Errand => {
                errand.write(crate::errands::Begin(*e));
            }
            Interact::Drive | Interact::Refuel | Interact::Mend | Interact::Take | Interact::Wear => {
                truck.write(crate::drive::Use(*e, *kind));
            }
            Interact::Farm => {
                if let Ok(mut s) = structures.get_mut(*e) {
                    let fed = fed.get(*e).unwrap_or(false);
                    notify.write(Notify(crate::homestead::tend(&mut commands, *e, &mut s, fed, &mut inv, &mut rng.0).into()));
                }
            }
            Interact::Station => {
                station.write(crate::raid::lair::Touched(*e));
            }
            Interact::Train => {
                train.write(crate::gym::Train(*e));
            }
            Interact::Lantern => {
                if let Ok(mut s) = structures.get_mut(*e) {
                    s.fill = if s.fill > 0.5 { 0.0 } else { 1.0 };
                }
            }
            Interact::Generator => {
                let Ok(mut s) = structures.get_mut(*e) else { return };
                use crate::power::Turn;
                // (A can takes a while to empty: `power::poured` has the rest of it.)
                if let Some(uid) = crate::power::takes_a_can(&s, &inv) {
                    medic.work = Some((ItemId::FuelCan, uid, *e));
                    return;
                }
                notify.write(Notify(
                    match crate::power::use_generator(&mut s, &mut inv) {
                        Turn::Poured => "You pour a jerrycan into the tank",
                        Turn::Started => "The engine catches. The lights and the radio have power.",
                        Turn::Stopped => "The engine dies away",
                        Turn::Dry => "The tank's empty. Jerrycans turn up in garages.",
                    }
                    .into(),
                ));
            }
            Interact::Floodlight => {
                if let Ok(mut s) = structures.get_mut(*e) {
                    s.on = !s.on;
                }
            }
            Interact::Radio => {
                notify.write(Notify("Nothing but static, for now. If scavs plan a raid, you'll hear it here by eight in the evening.".into()));
            }
            Interact::RainBarrel => {
                let Ok(mut s) = structures.get_mut(*e) else { return };
                if s.fill < 1.0 {
                    notify.write(Notify("Nothing in it yet. It fills a bottle about every three minutes.".into()));
                } else if inv.count(ItemId::EmptyBottle) > 0 {
                    s.fill -= 1.0;
                    inv.take(ItemId::EmptyBottle, 1);
                    inv.add(Item::new(ItemId::Water, 1));
                    notify.write(Notify("Bottle filled with rainwater".into()));
                } else if v.hydration > 97.0 {
                    notify.write(Notify("You're not thirsty. Bring an empty bottle to take some with you.".into()));
                } else {
                    s.fill -= 1.0;
                    v.hydration = (v.hydration + 30.0).min(100.0);
                    notify.write(Notify("You drink your fill (+30 hydration)".into()));
                }
            }
            // (rest.rs has you lie down.)
            Interact::Bunk => {}
            Interact::SleepingBag => {
                // (On a bag that's yours already, rest.rs has you lie down.)
                if let Some(at) = transforms.get(*e).ok().map(|t| t.translation()).filter(|t| !crate::rest::is_yours(&spawn, *t)) {
                    spawn.0 = at + Vec3::Y * 0.3;
                    notify.write(Notify("This is your bed now. You'll wake up here if you're killed.".into()));
                }
            }
        }
    } else if inv.count(ItemId::EmptyBottle) > 0 {
        inv.take(ItemId::EmptyBottle, 1);
        inv.add(Item::new(ItemId::LakeWater, 1));
        notify.write(Notify("Bottle filled. Boil it at a fire before you drink it.".into()));
    } else if v.drink_cd <= 0.0 {
        v.hydration = (v.hydration + 15.0).min(100.0);
        v.drink_cd = 1.0;
        notify.write(Notify("You drink from the lake (+15 hydration)".into()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_round_keeps_the_skyline_level() {
        let from = Quat::from_euler(EulerRot::YXZ, 3.0, -0.3, 0.0);
        let to = Quat::from_euler(EulerRot::YXZ, -0.4, 1.1, 0.0);
        for i in 0..=20 {
            let k = i as f32 / 20.0;
            let q = look_round(from, to, k);
            assert!((q * Vec3::X).y.abs() < 1e-3, "tipped over at {k}");
        }
        assert!(look_round(from, to, 0.0).angle_between(from) < 1e-3 && look_round(from, to, 1.0).angle_between(to) < 1e-3);
    }
    use crate::physics::{ColKind, Collider, Shape};

    #[test]
    fn you_climb_out_without_a_jump() {
        let from = Vec3::new(1.55, 0.3, 0.1);
        assert!(climbing(from, 0.0).distance(from) < 1e-4 && climbing(from, 1.0).length() < 1e-4);
        assert!((0..60).all(|k| climbing(from, k as f32 / 60.0).distance(climbing(from, (k + 1) as f32 / 60.0)) < 0.05));
    }

    fn wall(c: &mut Colliders, z: f32, half: Vec3) {
        c.add(Collider { entity: Entity::from_raw_u32(c.near(Vec2::ZERO, 50.0).len() as u32 + 1).unwrap(), pos: Vec3::new(0.0, half.y, z), shape: Shape::Box { half, yaw: 0.0 }, kind: ColKind::Prop, solid: true });
    }

    #[test]
    fn hills_slow_you_going_up_and_never_stop_you() {
        // Ground rising one in two towards -Z.
        let n = Vec3::new(0.0, 1.0, 0.5).normalize();
        let (up, puff) = hill(n, Vec3::NEG_Z);
        let (down, easy) = hill(n, Vec3::Z);
        let (across, _) = hill(n, Vec3::X);
        assert!(up < 0.7 && puff > 1.5, "{up} {puff}");
        assert!((1.0..1.1).contains(&down) && easy == 1.0 && (across - 1.0).abs() < 1e-4);
        let cliff = Vec3::new(0.0, 0.2, 1.0).normalize();
        assert!(hill(cliff, Vec3::NEG_Z).0 >= 0.2 && hill(cliff, Vec3::Z).0 > 0.4);
        assert_eq!(hill(Vec3::Y, Vec3::X), (1.0, 1.0));
    }

    #[test]
    fn a_burst_past_your_head_pins_you_and_one_wide_round_does_not() {
        assert!(pinning(2.4) < 0.05);
        assert!(pinning(0.4) * 4.0 > 1.0);
        let calm = Player::default();
        let pinned = Player { pinned: 1.0, ..default() };
        assert!(pinned.sway() > calm.sway() * 1.5);
        // Lying down behind something is still steadier than standing about.
        assert!(Player { pinned: 1.0, prone: 1.0, ..default() }.sway() < calm.sway());
    }

    #[test]
    fn climbing_goes_over_fences_onto_crates_and_not_up_walls() {
        let t = Terrain::flat();
        let feet = Vec3::ZERO;
        // A thin waist-high fence: over it, landing on the far side.
        let mut c = Colliders::default();
        wall(&mut c, -0.8, Vec3::new(2.0, 0.5, 0.08));
        let v = vault_ahead(&c, &t, feet, Vec3::NEG_Z).expect("a fence can be climbed");
        assert!(v.to.z < -1.1 && v.to.y.abs() < 0.01, "{:?}", v.to);
        assert!(v.over > 1.0);
        // Partway across you're above the top of it.
        let mid = Vault { t: v.secs * 0.6, ..v }.at();
        assert!(mid.y > 0.95, "{mid}");
        assert!(Vault { t: v.secs, ..v }.at().distance(v.to) < 1e-3);
        // A deep crate: up on top.
        let mut c = Colliders::default();
        wall(&mut c, -2.0, Vec3::new(2.0, 0.6, 1.4));
        let v = vault_ahead(&c, &t, feet, Vec3::NEG_Z).expect("a crate can be climbed");
        assert!((v.to.y - 1.2).abs() < 0.01);
        // A wall over head height, or nothing at all: no.
        let mut c = Colliders::default();
        wall(&mut c, -0.8, Vec3::new(2.0, 1.3, 0.1));
        assert!(vault_ahead(&c, &t, feet, Vec3::NEG_Z).is_none());
        assert!(vault_ahead(&Colliders::default(), &t, feet, Vec3::NEG_Z).is_none());
    }

    #[test]
    fn stances_get_lower_and_steadier() {
        let stand = Player::default();
        let crouch = Player { crouch: 1.0, ..default() };
        let prone = Player { crouch: 1.0, prone: 1.0, ..default() };
        assert!(stand.height() > crouch.height() && crouch.height() > prone.height());
        assert!(stand.eye() > crouch.eye() && crouch.eye() > prone.eye());
        assert!(stand.sway() > crouch.sway() && crouch.sway() > prone.sway());
        let lean = Player { lean: 1.0, ..default() };
        assert!(lean.lean_offset(Quat::IDENTITY).x > 0.3);
    }
}
