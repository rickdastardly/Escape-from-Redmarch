//! First-person body: movement, stamina, survival stats, interaction and death.

use crate::{
    Interact, Interactable, Looting, Notify, UiMode, WorldRng,
    items::{Inventory, Item, LootBox},
    physics::Colliders,
    sky,
    terrain::Terrain,
    world::{FiberPlant, pick_fiber},
};
use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};
use std::f32::consts::FRAC_PI_2;

pub const RADIUS: f32 = 0.32;
pub const HEIGHT: f32 = 1.8;
pub const STAND_EYE: f32 = 1.62;
const CROUCH_EYE: f32 = 1.05;

#[derive(Component, Default)]
pub struct Player {
    pub vel: Vec3,
    pub grounded: bool,
    pub crouch: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub bob: f32,
    pub moving: f32,
    pub sprinting: bool,
    /// Recoil still to be recovered (radians of pitch).
    pub recoil_pending: f32,
    pub shake: f32,
    pub ads: f32,
}

#[derive(Component)]
pub struct PlayerCamera;

#[derive(Resource)]
pub struct Vitals {
    pub health: f32,
    pub energy: f32,
    pub hydration: f32,
    pub stamina: f32,
    pub hurt: f32,
    pub drink_cd: f32,
}

impl Default for Vitals {
    fn default() -> Self {
        Self { health: 100.0, energy: 85.0, hydration: 80.0, stamina: 100.0, hurt: 0.0, drink_cd: 0.0 }
    }
}

#[derive(Resource, Default)]
pub struct Focus {
    pub target: Option<(Entity, Interact, String)>,
    pub water: bool,
}

#[derive(Resource)]
pub struct SpawnPoint(pub Vec3);

#[derive(Message, Clone, Copy)]
pub struct Damage {
    pub amount: f32,
    pub from: Vec3,
}

#[derive(Message, Clone, Copy)]
pub struct DoorToggle(pub Entity);

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Vitals>()
            .init_resource::<Focus>()
            .insert_resource(SpawnPoint(Vec3::new(0.0, 0.0, 4.0)))
            .add_message::<Damage>()
            .add_message::<DoorToggle>()
            .add_systems(Startup, spawn_player.in_set(crate::StartupSet::Player))
            .add_systems(Update, cursor_lock)
            .add_systems(Update, (look, movement, camera_motion).chain().run_if(crate::in_play))
            .add_systems(Update, (vitals, take_damage, focus, interact).chain())
            .add_systems(Update, respawn);
    }
}

fn spawn_player(mut commands: Commands, terrain: Res<Terrain>, mut spawn: ResMut<SpawnPoint>) {
    let p = Vec3::new(0.0, terrain.height(0.0, 4.0) + 0.1, 4.0);
    spawn.0 = p;
    commands
        .spawn((Name::new("Player"), Player { yaw: 3.0, ..default() }, Transform::from_translation(p), Visibility::default()))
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
        let play = *mode == UiMode::Play;
        c.visible = !play;
        c.grab_mode = if play { CursorGrabMode::Locked } else { CursorGrabMode::None };
    }
}

pub(crate) fn look(settings: Res<crate::settings::Settings>, motion: Res<AccumulatedMouseMotion>, time: Res<Time>, mut q: Query<&mut Player>) {
    let Ok(mut p) = q.single_mut() else { return };
    let sens = 0.0021 * settings.sensitivity * (1.0 - p.ads * 0.45);
    p.yaw -= motion.delta.x * sens;
    p.pitch = (p.pitch - motion.delta.y * sens).clamp(-FRAC_PI_2 + 0.05, FRAC_PI_2 - 0.05);
    // Recoil recovers on its own, but only part of the way, like a real muzzle climb.
    let rec = (p.recoil_pending * 6.0 * time.delta_secs()).min(p.recoil_pending);
    p.pitch -= rec;
    p.recoil_pending -= rec;
}

fn movement(
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<crate::settings::Binds>,
    settings: Res<crate::settings::Settings>,
    time: Res<Time>,
    terrain: Res<Terrain>,
    colliders: Res<Colliders>,
    inv: Res<crate::items::Inventory>,
    mut vitals: ResMut<Vitals>,
    mut q: Query<(&mut Player, &mut Transform)>,
) {
    let Ok((mut p, mut tr)) = q.single_mut() else { return };
    let dt = time.delta_secs().min(0.05);
    let mut wish = Vec3::ZERO;
    if binds.pressed(&keys, crate::settings::Action::Forward) { wish.z -= 1.0; }
    if binds.pressed(&keys, crate::settings::Action::Back) { wish.z += 1.0; }
    if binds.pressed(&keys, crate::settings::Action::Left) { wish.x -= 1.0; }
    if binds.pressed(&keys, crate::settings::Action::Right) { wish.x += 1.0; }
    let crouching = binds.pressed(&keys, crate::settings::Action::Crouch) || (settings.ctrl_crouch && keys.pressed(KeyCode::ControlLeft));
    p.crouch += ((if crouching { 1.0 } else { 0.0 }) - p.crouch) * (dt * 10.0).min(1.0);
    let forward_only = wish.z < 0.0 && wish.x.abs() < 0.5;
    // Load (items::Load): gentle steps from comfortable to overloaded, never rooted to the spot.
    let load = inv.load();
    p.sprinting = binds.pressed(&keys, crate::settings::Action::Sprint) && forward_only && vitals.stamina > 1.0 && p.crouch < 0.3 && p.ads < 0.2 && load.can_sprint();
    let speed = if p.sprinting { 5.9 } else if p.crouch > 0.5 { 1.7 } else if p.ads > 0.5 { 2.3 } else { 3.4 } * load.speed();
    let wish = Quat::from_rotation_y(p.yaw) * wish.normalize_or_zero() * speed;
    let ground_h = terrain.height(tr.translation.x, tr.translation.z);
    let depth = terrain.water_at(tr.translation.x, tr.translation.z) - ground_h;
    let wading = if depth > 0.3 { 0.55 } else { 1.0 };
    let accel = if p.grounded { 12.0 } else { 2.5 };
    let target = wish * wading;
    let horiz = Vec3::new(p.vel.x, 0.0, p.vel.z);
    let new = horiz + (target - horiz) * (accel * dt).min(1.0);
    p.vel.x = new.x;
    p.vel.z = new.z;
    if p.sprinting && new.length() > 1.0 {
        vitals.stamina = (vitals.stamina - 13.0 * load.stamina_drain() * dt).max(0.0);
    }
    if binds.just_pressed(&keys, crate::settings::Action::Jump) && p.grounded && vitals.stamina > 12.0 && p.crouch < 0.5 && load.can_sprint() {
        p.vel.y = 4.6;
        p.grounded = false;
        vitals.stamina -= 12.0;
    }
    p.vel.y -= 18.0 * dt;
    let before = tr.translation;
    let mut pos = tr.translation + p.vel * dt;
    let height = HEIGHT - p.crouch * 0.6;
    colliders.resolve(&mut pos, RADIUS, height);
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
    if pos.y <= floor {
        pos.y = floor;
        p.vel.y = 0.0;
        p.grounded = true;
    } else if pos.y - floor > 0.08 {
        p.grounded = false;
    }
    let moved = (pos - before).with_y(0.0).length() / dt.max(1e-4);
    p.moving = moved;
    if p.grounded {
        p.bob += moved * dt * 1.9;
    }
    tr.translation = pos;
    tr.rotation = Quat::from_rotation_y(p.yaw);
    let _ = depth;
}

pub(crate) fn camera_motion(time: Res<Time>, mut players: Query<&mut Player>, mut cam: Query<&mut Transform, With<PlayerCamera>>) {
    let (Ok(mut p), Ok(mut ct)) = (players.single_mut(), cam.single_mut()) else { return };
    let eye = STAND_EYE + (CROUCH_EYE - STAND_EYE) * p.crouch;
    let amp = (p.moving / 5.0).min(1.0) * (1.0 - p.ads * 0.8);
    let bob_y = (p.bob * 2.0).sin().abs() * 0.045 * amp;
    let bob_x = p.bob.sin() * 0.03 * amp;
    p.shake = (p.shake - time.delta_secs() * 3.0).max(0.0);
    let s = p.shake * p.shake;
    let t = time.elapsed_secs();
    let shake = Vec3::new((t * 53.0).sin(), (t * 61.0).cos(), 0.0) * s * 0.03;
    ct.translation = Vec3::new(bob_x, eye + bob_y, 0.0) + shake;
    ct.rotation = Quat::from_rotation_x(p.pitch) * Quat::from_rotation_z(bob_x * 0.15 + shake.x * 2.0);
}

fn vitals(time: Res<Time>, mode: Res<UiMode>, mut v: ResMut<Vitals>, q: Query<&Player>) {
    if *mode == UiMode::Dead {
        return;
    }
    let dt = time.delta_secs();
    let sprint = q.single().map(|p| p.sprinting).unwrap_or(false);
    v.energy = (v.energy - dt * if sprint { 0.06 } else { 0.03 }).max(0.0);
    v.hydration = (v.hydration - dt * if sprint { 0.1 } else { 0.05 }).max(0.0);
    if !sprint {
        v.stamina = (v.stamina + dt * 9.0).min(100.0);
    }
    if v.energy <= 0.0 || v.hydration <= 0.0 {
        v.health -= dt * 0.4;
    } else if v.energy > 40.0 && v.hydration > 40.0 && v.hurt <= 0.0 {
        v.health = (v.health + dt * 0.15).min(100.0);
    }
    v.hurt = (v.hurt - dt).max(0.0);
    v.drink_cd = (v.drink_cd - dt).max(0.0);
}

#[allow(clippy::too_many_arguments)]
fn take_damage(
    mut commands: Commands,
    mut msgs: MessageReader<Damage>,
    mut v: ResMut<Vitals>,
    mut mode: ResMut<UiMode>,
    mut inv: ResMut<Inventory>,
    mut q: Query<(&mut Player, &Transform)>,
    mut looting: ResMut<Looting>,
    mut notify: MessageWriter<Notify>,
    mut sfx: MessageWriter<crate::audio::Sfx>,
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
        // A worn armour rig stops part of every hit.
        let armour = inv.rig.as_ref().map_or(0.0, |(it, _)| it.id.armour());
        v.health -= d.amount * (1.0 - armour);
        v.hurt = 4.0;
        sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Hurt, at: None });
        p.shake = (p.shake + d.amount / 25.0).min(1.2);
        // Getting shot flinches your aim.
        p.pitch += (d.amount / 600.0) * if d.from.y > tr.translation.y { 1.0 } else { -1.0 };
    }
    if v.health <= 0.0 && *mode != UiMode::Dead {
        v.health = 0.0;
        *mode = UiMode::Dead;
        looting.0 = None;
        let items = inv.drain_all();
        let mut body = LootBox::open("Your body", 8, 8, Vec::new());
        for it in items {
            let _ = body.grid.insert(it);
        }
        commands.spawn((
            Name::new("Your body"),
            Transform::from_translation(tr.translation),
            Visibility::default(),
            body,
            Interactable { kind: Interact::Loot, label: "Recover your gear".into(), radius: 1.0 },
        ));
        notify.write(Notify("You were killed. Your gear is on your body.".into()));
    }
}

fn respawn(
    keys: Res<ButtonInput<KeyCode>>,
    mut mode: ResMut<UiMode>,
    mut v: ResMut<Vitals>,
    mut inv: ResMut<Inventory>,
    spawn: Res<SpawnPoint>,
    mut q: Query<(&mut Player, &mut Transform)>,
) {
    if *mode != UiMode::Dead || !keys.just_pressed(KeyCode::Space) {
        return;
    }
    *v = Vitals::default();
    *inv = Inventory::starter();
    if let Ok((mut p, mut tr)) = q.single_mut() {
        tr.translation = spawn.0 + Vec3::Y * 0.2;
        p.vel = Vec3::ZERO;
        p.pitch = 0.0;
    }
    *mode = UiMode::Play;
}

fn focus(
    mode: Res<UiMode>,
    terrain: Res<Terrain>,
    colliders: Res<Colliders>,
    mut focus: ResMut<Focus>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
    things: Query<(Entity, &GlobalTransform, &Interactable, Option<&Visibility>)>,
) {
    focus.target = None;
    focus.water = false;
    if *mode != UiMode::Play {
        return;
    }
    let Ok(ct) = cam.single() else { return };
    let o = ct.translation();
    let d = ct.forward().as_vec3();
    let reach = 2.6;
    let mut best: Option<(f32, Entity, Interact, String)> = None;
    for (e, gt, it, vis) in &things {
        if matches!(vis, Some(Visibility::Hidden)) {
            continue;
        }
        let c = gt.translation() + Vec3::Y * it.radius * 0.6;
        if c.distance(o) > reach + it.radius {
            continue;
        }
        if let Some(t) = crate::physics::ray_sphere(o, d, c, it.radius) {
            if t < reach && best.as_ref().is_none_or(|b| t < b.0) {
                best = Some((t, e, it.kind, it.label.clone()));
            }
        }
    }
    let wall = colliders.raycast(o, d, reach);
    if let Some((t, e, kind, label)) = best {
        let blocked = wall.as_ref().is_some_and(|w| w.dist + 0.25 < t && w.entity != Some(e));
        if !blocked {
            focus.target = Some((e, kind, label));
            return;
        }
    }
    if let Some((t, _)) = terrain.raycast(o, d, 3.2) {
        let p = o + d * t;
        if p.y < terrain.water_at(p.x, p.z) + 0.05 && wall.is_none_or(|w| w.dist > t) {
            focus.water = true;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn interact(
    binds: Res<crate::settings::Binds>,
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<Focus>,
    mut mode: ResMut<UiMode>,
    mut looting: ResMut<Looting>,
    mut inv: ResMut<Inventory>,
    mut v: ResMut<Vitals>,
    mut rng: ResMut<WorldRng>,
    mut spawn: ResMut<SpawnPoint>,
    mut fibers: Query<(&mut FiberPlant, &mut Visibility)>,
    transforms: Query<&GlobalTransform>,
    mut notify: MessageWriter<Notify>,
    mut doors: MessageWriter<DoorToggle>,
    mut talk: MessageWriter<crate::story::TalkTo>,
) {
    if *mode != UiMode::Play || !binds.just_pressed(&keys, crate::settings::Action::Interact) {
        return;
    }
    if let Some((e, kind, _)) = &focus.target {
        match kind {
            Interact::Loot => {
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
            Interact::Talk => {
                talk.write(crate::story::TalkTo(*e));
            }
            Interact::SleepingBag => {
                if let Ok(gt) = transforms.get(*e) {
                    spawn.0 = gt.translation() + Vec3::Y * 0.3;
                    notify.write(Notify("Respawn point set".into()));
                }
            }
        }
    } else if focus.water && v.drink_cd <= 0.0 {
        v.hydration = (v.hydration + 15.0).min(100.0);
        v.drink_cd = 1.0;
        notify.write(Notify("You drink from the lake (+15 hydration)".into()));
    }
}
