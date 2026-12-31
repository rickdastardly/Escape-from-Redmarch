//! Frag and smoke grenades, thrown by you and by scavs.
//!
//! Hold the key to get one ready, let go to throw it; the longer you hold (up to `READY`) the
//! harder the throw, and the right mouse button puts the pin back. They fly, bounce and roll
//! against the same colliders bullets hit. A frag hurts whatever its fragments can reach in a
//! straight line, so a wall or a car saves you. Smoke hides whatever is behind it from everyone.
//!
//! The fireball, dust, smoke and scorch mark are kinds 4 to 6 in `shaders/fire.wesl`.

use crate::{
    Notify, UiMode, WorldRng,
    ai::{Scav, hit_scav},
    audio::{Sfx, SfxKind},
    building::StructureDamage,
    fire::FireMaterial,
    guns::PartArt,
    health::Part,
    items::{Inventory, ItemId},
    physics::{ColKind, Colliders},
    player::{Damage, Player, PlayerCamera},
    settings::{Action, Binds},
    sky::{DayClock, ExposureState},
    terrain::Terrain,
    weapons::{FxAssets, Gunshot, Hands, Surface, spawn_impact},
    world::WorldAssets,
};
use bevy::{camera::visibility::NoAutoAabb, prelude::*};
use rand::Rng;
use std::f32::consts::{PI, TAU};

/// Holding this long gives the hardest throw.
pub const READY: f32 = 0.65;
const FUSE: f32 = 3.6;
/// Fragments are dangerous out to here.
pub const REACH: f32 = 15.0;
const RADIUS: f32 = 0.032;
/// How long a smoke cloud lasts, and how big it gets.
const SMOKE_SECS: f32 = 26.0;
const SMOKE_SIZE: f32 = 4.6;

/// A grenade in the air or on the ground, with its pin out.
#[derive(Component)]
pub struct Live {
    pub kind: ItemId,
    vel: Vec3,
    spin: Vec3,
    fuse: f32,
    by_player: bool,
    show: bool,
    /// Where it left the hand.
    from: Vec3,
}

/// One's gone off (not one that's only for show): where, and where it was thrown from.
#[derive(Message, Clone, Copy)]
pub struct Burst {
    pub at: Vec3,
    pub from: Vec3,
}

impl Live {
    /// You threw it.
    pub fn mine(&self) -> bool {
        self.by_player
    }
}

/// Smoke hanging about. Nobody sees through the middle of it.
#[derive(Component)]
pub struct Cloud {
    age: f32,
}

impl Cloud {
    /// How far out it hides things just now.
    fn radius(&self) -> f32 {
        let grown = 1.0 - (-(self.age - 0.6).max(0.0) * 0.6).exp();
        SMOKE_SIZE * grown * ((SMOKE_SECS - self.age) / 5.0).clamp(0.0, 1.0)
    }
}

/// Whether smoke is in the way between two points.
pub fn smoked<'a>(a: Vec3, b: Vec3, clouds: impl Iterator<Item = (&'a Transform, &'a Cloud)>) -> bool {
    clouds.into_iter().any(|(t, c)| crosses(a, b, t.translation + Vec3::Y * 1.2, c.radius() * 0.72))
}

fn crosses(a: Vec3, b: Vec3, centre: Vec3, r: f32) -> bool {
    let ab = b - a;
    let k = ((centre - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * k).distance(centre) < r
}

/// Ask for a grenade to be thrown.
#[derive(Message, Clone, Copy)]
pub struct Throw {
    pub kind: ItemId,
    pub from: Vec3,
    pub vel: Vec3,
    pub by_player: bool,
    /// Seconds until it goes off, if not the usual.
    pub fuse: Option<f32>,
    /// A friend's (coop.rs), or anybody's in a raid online: to see and hear. What it does is for their
    /// game to say, or the server's.
    pub show: bool,
}

/// The speed and direction that lands a throw on `to`, lobbed at about 40 degrees.
pub fn lob(from: Vec3, to: Vec3) -> Vec3 {
    let flat = (to - from).with_y(0.0);
    let (d, h) = (flat.length().max(0.5), to.y - from.y);
    let (s, c) = 0.70f32.sin_cos();
    // d = v c t, h = v s t - g t^2 / 2.
    let v2 = 9.81 * d * d / (2.0 * c * c * (d * s / c - h).max(0.3));
    let v = v2.sqrt().min(20.0);
    flat.normalize_or_zero() * v * c + Vec3::Y * v * s
}

/// A drifting, growing puff: the shader fades it over the material's lifetime.
#[derive(Component)]
pub(crate) struct Puff {
    pub vel: Vec3,
    pub slow: f32,
    pub size: (f32, f32),
    pub grow: f32,
    pub age: f32,
    pub life: f32,
}

/// Holding one ready: which, for how long, and the key that's down.
#[derive(Resource, Default)]
pub struct Arm {
    pub held: Option<(ItemId, f32, KeyCode)>,
    /// Whether the last one was thrown, not put away.
    pub threw: bool,
}

/// The systems that throw them and move them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct GrenadeSet;

#[derive(Component)]
struct Warning;
#[derive(Component)]
struct WarningText;

pub struct GrenadePlugin;

impl Plugin for GrenadePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Arm>()
            .add_message::<Throw>()
            .add_message::<Burst>()
            .add_systems(Startup, warning_ui.in_set(crate::StartupSet::Late))
            .add_systems(Update, (throw_yours, spawn_thrown, fly, clouds, puffs, warn).chain().in_set(GrenadeSet));
    }
}

/// Keys just for grenades. Neither is bound to begin with: most go on a number (quick.rs).
const KEYS: [(Action, ItemId); 2] = [(Action::Grenade, ItemId::FragGrenade), (Action::Smoke, ItemId::SmokeGrenade)];

#[allow(clippy::too_many_arguments)]
fn throw_yours(
    time: Res<Time>,
    mode: Res<UiMode>,
    (keys, mouse, binds): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>, Res<Binds>),
    (build, quick, hand): (Res<crate::building::BuildState>, Res<crate::quick::Quick>, Res<crate::throw_hand::ThrowHand>),
    mut arm: ResMut<Arm>,
    mut inv: ResMut<Inventory>,
    mut hands: ResMut<Hands>,
    body: Res<crate::health::Body>,
    (players, raids): (Query<&Player>, Res<crate::raid::Raids>),
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
    mut out: MessageWriter<Throw>,
    (mut notify, mut sfx, mut deeds): (MessageWriter<Notify>, MessageWriter<Sfx>, MessageWriter<crate::deeds::Deed>),
) {
    // (Nobody lets one off in a hideout.)
    if *mode != UiMode::Play || build.active || raids.at_home() {
        (arm.held, arm.threw) = (None, false);
        hands.throwing = false;
        return;
    }
    let (Ok(p), Ok(c)) = (players.single(), cam.single()) else { return };
    if arm.held.is_none() {
        let numbers = crate::quick::KEYS.into_iter().zip(quick.0).filter_map(|(a, id)| Some((a, id?))).filter(|(_, id)| KEYS.iter().any(|k| k.1 == *id));
        for (a, id) in KEYS.into_iter().chain(numbers) {
            if binds.just_pressed(&keys, a) {
                if inv.count(id) == 0 {
                    notify.write(Notify(format!("No {}s", id.def().name.to_lowercase())));
                } else {
                    arm.held = Some((id, 0.0, binds.key(a)));
                    hands.leave_off();
                    sfx.write(Sfx { kind: SfxKind::Pin, at: None });
                }
            }
        }
    }
    if let Some((id, t, key)) = arm.held {
        if mouse.just_pressed(MouseButton::Right) || p.sprinting && t > 0.4 {
            (arm.held, arm.threw) = (None, false);
        } else if keys.pressed(key) || t < 0.25 {
            // (However quick the tap, it takes a moment to get the pin out.)
            arm.held = Some((id, t + time.delta_secs(), key));
        } else {
            (arm.held, arm.threw) = (None, false);
            if inv.take(id, 1) == 1 {
                arm.threw = true;
                let power = if p.knack.top.throw { 1.0 } else { (t / READY).min(1.0) } / body.clumsy() * p.knack.throw;
                let f = c.forward().as_vec3();
                let from = c.translation() + f * 0.35 + c.right() * 0.18;
                out.write(Throw { kind: id, from, vel: f * (7.5 + 9.5 * power) + Vec3::Y * (1.6 + 1.6 * power) + p.vel * 0.8, by_player: true, fuse: None, show: raids.inside });
                sfx.write(Sfx { kind: SfxKind::Swing, at: None });
                deeds.write(crate::deeds::Deed::Threw);
            }
        }
    }
    hands.throwing = arm.held.is_some() || hand.busy();
}

fn spawn_thrown(mut commands: Commands, mut thrown: MessageReader<Throw>, art: Res<PartArt>, mut rng: ResMut<WorldRng>) {
    for t in thrown.read() {
        let spin = Vec3::new(rng.0.random_range(-9.0..-4.0), rng.0.random_range(-3.0..3.0), rng.0.random_range(-6.0..6.0));
        commands
            .spawn((Live { kind: t.kind, vel: t.vel, spin, fuse: t.fuse.unwrap_or(if t.kind == ItemId::SmokeGrenade { 2.2 } else { FUSE }), by_player: t.by_player, show: t.show, from: t.from }, Transform::from_translation(t.from), Visibility::default()))
            .with_children(|g| {
                for (mesh, mat) in art.pieces(&format!("{:?}", t.kind)) {
                    g.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone())));
                }
            });
    }
}

/// One step of a throw: gravity, then whatever it runs into. Returns what it hit, how hard.
fn step(pos: &mut Vec3, vel: &mut Vec3, dt: f32, colliders: &Colliders, terrain: &Terrain) -> Option<(Surface, f32)> {
    vel.y -= 9.81 * dt;
    let len = vel.length() * dt;
    let mut hit = None;
    let dir = vel.normalize_or_zero();
    if let Some(h) = colliders.raycast(*pos, dir, len + RADIUS).filter(|_| len > 1e-5) {
        *pos = h.point + h.normal * RADIUS;
        let surface = match h.kind {
            Some(ColKind::Tree | ColKind::Structure) => Surface::Wood,
            _ => Surface::Stone,
        };
        hit = Some((h.normal, surface, 0.36));
    } else {
        *pos += *vel * dt;
        let ground = terrain.height(pos.x, pos.z) + RADIUS;
        if pos.y < ground {
            pos.y = ground;
            let paved = crate::street::in_street(pos.x, pos.z, 0.0);
            hit = Some((terrain.normal(pos.x, pos.z), if paved { Surface::Stone } else { Surface::Dirt }, if paved { 0.36 } else { 0.18 }));
        }
    }
    let (n, surface, bounce) = hit?;
    let into = -vel.dot(n);
    let along = *vel + n * into;
    // Slower along a rough surface too; it rolls to a stop rather than sliding for ever.
    let keep = if into > 1.0 { 0.72 } else { 1.0 - (2.6 * dt).min(1.0) };
    *vel = along * keep + n * into.max(0.0) * if into > 0.6 { bounce } else { 0.0 };
    Some((surface, into))
}

#[allow(clippy::too_many_arguments)]
fn fly(
    mut commands: Commands,
    time: Res<Time>,
    (colliders, terrain, clock, exposure): (Res<Colliders>, Res<Terrain>, Res<DayClock>, Res<ExposureState>),
    mut live: Query<(Entity, &mut Live, &mut Transform), (Without<Scav>, Without<Player>)>,
    mut scavs: Query<(&Transform, &mut Scav), Without<Player>>,
    mut players: Query<(&mut Player, &Transform)>,
    (fx, world, mut mats, mode): (Res<FxAssets>, Res<WorldAssets>, ResMut<Assets<FireMaterial>>, Res<UiMode>),
    mut rng: ResMut<WorldRng>,
    (mut hurt, mut breaks, mut shots, mut sfx, mut bursts): (MessageWriter<Damage>, MessageWriter<StructureDamage>, MessageWriter<Gunshot>, MessageWriter<Sfx>, MessageWriter<Burst>),
) {
    let rng = &mut rng.0;
    for (e, mut g, mut tr) in &mut live {
        let mut left = time.delta_secs().min(0.25);
        while left > 0.0 {
            let dt = left.min(1.0 / 90.0);
            left -= dt;
            let (mut pos, mut vel) = (tr.translation, g.vel);
            if let Some((surface, into)) = step(&mut pos, &mut vel, dt, &colliders, &terrain) {
                if into > 1.2 {
                    sfx.write(Sfx { kind: SfxKind::Hit(surface), at: Some(pos) });
                    g.spin *= 0.6;
                } else {
                    g.spin *= 1.0 - (4.0 * dt).min(1.0);
                }
            }
            (tr.translation, g.vel) = (pos, vel);
            tr.rotation = Quat::from_scaled_axis(g.spin * dt) * tr.rotation;
        }
        g.fuse -= time.delta_secs();
        if g.fuse > 0.0 {
            continue;
        }
        let at = tr.translation + Vec3::Y * 0.12;
        let now = time.elapsed_secs_wrapped();
        if g.kind == ItemId::SmokeGrenade {
            // It stays there, spewing.
            g.fuse = f32::MAX;
            commands.spawn((Cloud { age: 0.0 }, Transform::from_translation(at), Visibility::default()));
            smoke_cloud(&mut commands, &world, &mut mats, at, now, daylight(&clock), rng);
            sfx.write(Sfx { kind: SfxKind::Hiss, at: Some(at) });
            commands.entity(e).remove::<Live>().insert(crate::weapons::ShortLight(SMOKE_SECS + 30.0));
            continue;
        }
        commands.entity(e).despawn();
        if !g.show {
            bursts.write(Burst { at, from: g.from });
        }
        // Whoever the fragments can see gets them.
        for (st, mut s) in &mut scavs {
            if s.dead || g.show || g.by_player && s.side == crate::factions::Side::Yours {
                continue;
            }
            let harm = blast(at, st.translation, if s.crouch { 1.15 } else { 1.75 }, &colliders);
            if harm > 0.0 {
                s.suppress = 1.6;
                for (part, dmg) in fragments(harm, rng) {
                    if g.by_player && !s.dead {
                        s.struck = (s.struck.0 + 1, 10.0);
                    }
                    hit_scav(&mut s, part, dmg, 16.0, at, rng);
                    s.by_player = g.by_player;
                    s.blast = true;
                }
            }
        }
        if let Ok((mut p, pt)) = players.single_mut() {
            let d = pt.translation.distance(at);
            let harm = if g.show { 0.0 } else { blast(at, pt.translation, p.height(), &colliders) };
            for (part, dmg) in fragments(harm, rng) {
                hurt.write(Damage { part, amount: dmg, pen: 16.0, from: at });
            }
            p.shake = p.shake.max((1.25 - d / 32.0).max(0.0));
            if *mode == UiMode::Play {
                p.dazed = p.dazed.max(crate::daze::by_blast(d, harm > 0.0) * p.knack.shaken.max(0.5));
            }
        }
        for c in colliders.near(at.xz(), 4.0) {
            if !g.show && matches!(c.kind, ColKind::Structure | ColKind::Rampart) {
                breaks.write(StructureDamage { entity: c.entity, amount: 320.0 * (1.0 - c.pos.distance(at) / 6.0).max(0.1) });
            }
        }
        shots.write(Gunshot { pos: at, by_player: g.by_player, crack: None, loud: 170.0, gun: None });
        crate::trailer::log_shot("blast");
        sfx.write(Sfx { kind: SfxKind::Blast, at: Some(at) });
        explosion(&mut commands, &fx, &world, &mut mats, at, now, daylight(&clock), exposure.ev100, &terrain, &colliders, rng);
    }
}

/// How bright smoke looks by day and by night.
fn daylight(clock: &DayClock) -> f32 {
    0.006 + 0.36 * (clock.sun_height() * 2.2 + 0.25).clamp(0.0, 1.0)
}

/// Damage to someone standing at `feet`: how close, and how much of them the blast can see.
pub(crate) fn blast(at: Vec3, feet: Vec3, tall: f32, colliders: &Colliders) -> f32 {
    let d = (feet + Vec3::Y * tall * 0.5).distance(at);
    if d > REACH {
        return 0.0;
    }
    let seen = [0.15, 0.55, 0.9].iter().filter(|k| {
        let to = feet + Vec3::Y * tall * **k - at;
        colliders.raycast(at, to.normalize_or_zero(), (to.length() - 0.25).max(0.0)).is_none()
    });
    let seen = seen.count() as f32 / 3.0;
    // The blast itself comes round corners a little, right up close.
    let shock = 60.0 * (1.0 - d / 3.0).max(0.0);
    230.0 * (1.0 - d / REACH).powf(2.4) * seen + shock
}

/// How much of you each part is, in `Part::ALL` order, for pieces that land anywhere.
fn bulk(p: Part) -> f32 {
    match p {
        Part::Head => 0.06,
        Part::Chest => 0.26,
        Part::Belly => 0.16,
        Part::LeftArm | Part::RightArm => 0.09,
        Part::LeftLeg | Part::RightLeg => 0.17,
    }
}

/// Splits it into pieces that land here and there, most often on the biggest parts.
pub(crate) fn fragments(total: f32, rng: &mut impl Rng) -> Vec<(Part, f32)> {
    if total < 3.0 {
        return Vec::new();
    }
    let n = ((total / 22.0).ceil() as usize).min(7);
    (0..n)
        .map(|_| {
            let mut r = rng.random::<f32>();
            let part = Part::ALL.into_iter().find(|p| {
                r -= bulk(*p);
                r < 0.0
            });
            (part.unwrap_or(Part::Chest), total / n as f32 * rng.random_range(0.7..1.3))
        })
        .collect()
}

pub(crate) fn card(commands: &mut Commands, world: &WorldAssets, mat: Handle<FireMaterial>, at: Vec3, rot: Quat, puff: Puff) {
    commands.spawn((
        Mesh3d(world.fire.card.clone()),
        MeshMaterial3d(mat),
        Transform { translation: at, rotation: rot, scale: Vec3::splat(puff.size.0) },
        crate::fire::reach(4.0),
        NoAutoAabb,
        bevy::light::NotShadowCaster,
        bevy::light::NotShadowReceiver,
        puff,
    ));
}

/// A flash, a ball of flame that's gone in a moment, dirt thrown up, dust that hangs, and a
/// black mark.
#[allow(clippy::too_many_arguments)]
fn explosion(commands: &mut Commands, fx: &FxAssets, world: &WorldAssets, mats: &mut Assets<FireMaterial>, at: Vec3, now: f32, day: f32, ev100: f32, terrain: &Terrain, colliders: &Colliders, rng: &mut impl Rng) {
    commands.spawn((
        PointLight { color: Color::srgb(1.0, 0.72, 0.42), intensity: (900.0 * 2f32.powf(ev100)).max(20_000.0), range: 45.0, shadow_maps_enabled: false, ..default() },
        Transform::from_translation(at + Vec3::Y * 0.8),
        crate::weapons::ShortLight(0.13),
    ));
    let ball = mats.add(FireMaterial::burst(4.0, rng.random_range(0.0..40.0), Vec2::splat(3.4), Vec4::new(day * 0.16, day * 0.15, day * 0.14, 0.85), now, 0.9));
    card(commands, world, ball, at - Vec3::Y * 0.9, Quat::IDENTITY, Puff { vel: Vec3::Y * 0.6, slow: 1.0, size: (1.0, 1.25), grow: 4.0, age: 0.0, life: 0.95 });
    // Dust: a few big soft puffs thrown outwards that slow, rise and thin.
    let paved = crate::street::in_street(at.x, at.z, 0.0);
    let tint = if paved { Vec3::new(0.62, 0.60, 0.57) } else { Vec3::new(0.50, 0.42, 0.33) } * day;
    let dust = mats.add(FireMaterial::burst(5.0, 3.0, Vec2::splat(1.0), tint.extend(0.55), now, 6.5));
    for i in 0..9 {
        let a = i as f32 / 9.0 * TAU + rng.random_range(-0.3..0.3);
        let v = Vec3::new(a.cos(), rng.random_range(0.25..0.9), a.sin()) * rng.random_range(2.0..4.6);
        card(commands, world, dust.clone(), at + v * 0.08, Quat::IDENTITY, Puff { vel: v, slow: 2.4, size: (0.7, rng.random_range(2.4..4.0)), grow: 0.8, age: 0.0, life: 6.5 });
    }
    // The mark, lying on whatever's under it.
    let down = colliders.raycast(at + Vec3::Y * 0.1, Vec3::NEG_Y, 0.8);
    let (ground, normal) = down.map_or_else(|| (Vec3::new(at.x, terrain.height(at.x, at.z), at.z), terrain.normal(at.x, at.z)), |h| (h.point, h.normal));
    let mark = mats.add(FireMaterial::burst(6.0, rng.random_range(0.0..40.0), Vec2::splat(2.6), Vec4::new(0.0, 0.0, 0.0, 0.7), now, 90.0));
    card(commands, world, mark, ground + normal * 0.02, Quat::from_rotation_arc(Vec3::Y, normal), Puff { vel: Vec3::ZERO, slow: 0.0, size: (1.0, 1.0), grow: 1.0, age: 0.0, life: 90.0 });
    let surface = if paved { Surface::Stone } else { Surface::Dirt };
    for _ in 0..5 {
        spawn_impact(commands, fx, at, Vec3::Y, surface, rng);
    }
}

/// Puffs that spread from the can and then hang there, drifting a little.
fn smoke_cloud(commands: &mut Commands, world: &WorldAssets, mats: &mut Assets<FireMaterial>, at: Vec3, now: f32, day: f32, rng: &mut impl Rng) {
    let shades: Vec<_> = (0..4)
        .map(|i| {
            let k = day * (1.35 + 0.12 * i as f32);
            mats.add(FireMaterial::burst(5.0, i as f32 * 11.0, Vec2::splat(1.0), Vec4::new(k * 0.99, k, k * 1.02, 0.92), now, SMOKE_SECS))
        })
        .collect();
    for i in 0..22 {
        let a = i as f32 * 2.399;
        let r = SMOKE_SIZE * 0.86 * ((i as f32 + 0.5) / 22.0).sqrt();
        let to = Vec3::new(a.cos() * r, rng.random_range(-0.5..1.5) * (1.0 - r / SMOKE_SIZE * 0.6), a.sin() * r);
        // Slowing at this rate, it ends up at `to`.
        let slow = 0.6;
        card(commands, world, shades[i % 4].clone(), at - Vec3::Y * 0.4, Quat::IDENTITY, Puff { vel: to * slow, slow, size: (0.4, rng.random_range(3.0..4.2)), grow: 0.55, age: 0.0, life: SMOKE_SECS });
    }
}

fn puffs(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Puff, &mut Transform, &MeshMaterial3d<FireMaterial>)>, mut mats: ResMut<Assets<FireMaterial>>) {
    let dt = time.delta_secs();
    let mut spent = Vec::new();
    for (e, mut p, mut tr, m) in &mut q {
        p.age += dt;
        let slow = p.slow;
        tr.translation += p.vel * dt;
        p.vel *= (-slow * dt).exp();
        tr.scale = Vec3::splat(p.size.1 + (p.size.0 - p.size.1) * (-p.grow * p.age).exp());
        if p.age > p.life {
            commands.entity(e).despawn();
            spent.push(m.0.id());
        }
    }
    for id in spent {
        mats.remove(id);
    }
}

fn clouds(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Cloud)>) {
    for (e, mut c) in &mut q {
        c.age += time.delta_secs();
        if c.age > SMOKE_SECS {
            commands.entity(e).despawn();
        }
    }
}

fn warning_ui(mut commands: Commands) {
    // A marker that swings round the middle of the screen to where the grenade is.
    commands
        .spawn((Warning, Node { position_type: PositionType::Absolute, left: percent(50), top: percent(50), width: px(0), height: px(0), ..default() }, UiTransform::default(), Visibility::Hidden, Pickable::IGNORE, GlobalZIndex(6)))
        .with_children(|w| {
            let red = Color::srgb(0.95, 0.42, 0.26);
            w.spawn((Node { position_type: PositionType::Absolute, left: px(-17), top: px(-176), width: px(34), height: px(4), border_radius: BorderRadius::all(px(2)), ..default() }, BackgroundColor(red)));
            w.spawn((Node { position_type: PositionType::Absolute, left: px(-5), top: px(-190), width: px(10), height: px(10), border_radius: BorderRadius::all(px(2)), ..default() }, UiTransform::from_rotation(Rot2::radians(PI / 4.0)), BackgroundColor(red)));
        });
    commands.spawn((
        WarningText,
        Text::new("GRENADE"),
        crate::fonts::title(20.0),
        bevy::text::LetterSpacing::Px(3.0),
        TextColor(Color::srgb(0.95, 0.42, 0.26)),
        crate::hud::shadow(),
        Node { position_type: PositionType::Absolute, left: percent(50), top: percent(50), margin: UiRect::new(px(-44), px(0), px(96), px(0)), ..default() },
        Visibility::Hidden,
        GlobalZIndex(6),
    ));
}

/// Shows where a frag close by is, once it's down or nearly.
fn warn(mode: Res<UiMode>, live: Query<(&Live, &Transform)>, players: Query<(&Player, &Transform)>, mut marks: Query<(&mut Visibility, Option<&mut UiTransform>), Or<(With<Warning>, With<WarningText>)>>) {
    let near = players.single().ok().filter(|_| *mode == UiMode::Play).and_then(|(p, pt)| {
        let (d, to) = live.iter().filter(|(l, _)| l.kind == ItemId::FragGrenade).map(|(_, t)| (t.translation.distance(pt.translation), t.translation - pt.translation)).min_by(|a, b| a.0.total_cmp(&b.0))?;
        // Yaw 0 looks down -Z, and turns left as it grows.
        (d < 11.0).then(|| p.yaw + p.glance.x - (-to.x).atan2(-to.z))
    });
    for (mut v, spin) in &mut marks {
        v.set_if_neq(if near.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let (Some(mut s), Some(a)) = (spin, near) {
            s.rotation = Rot2::radians(a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lob_lands_where_it_is_meant_to() {
        for (d, h) in [(10.0, 0.0), (22.0, 1.0), (15.0, -2.0)] {
            let (from, to) = (Vec3::new(1.0, 1.6, 2.0), Vec3::new(1.0 + d, 1.6 + h, 2.0));
            let mut v = lob(from, to);
            let mut p = from;
            let mut top = p.y;
            while p.y > to.y || v.y > 0.0 {
                v.y -= 9.81 * 0.002;
                p += v * 0.002;
                top = top.max(p.y);
            }
            assert!(p.distance(to) < 0.5, "{d} m: landed {} m off", p.distance(to));
            assert!(top > from.y + 1.0, "it goes up and over");
        }
    }

    #[test]
    fn walls_and_distance_save_you() {
        let mut open = Colliders::default();
        let hurt = |d: f32, c: &Colliders| blast(Vec3::new(0.0, 0.15, 0.0), Vec3::new(d, 0.0, 0.0), 1.75, c);
        assert!(hurt(2.0, &open) > 130.0, "close is deadly: {}", hurt(2.0, &open));
        assert!((8.0..60.0).contains(&hurt(8.0, &open)), "8 m wounds: {}", hurt(8.0, &open));
        assert_eq!(hurt(16.0, &open), 0.0);
        open.add(crate::physics::Collider {
            entity: Entity::PLACEHOLDER,
            pos: Vec3::new(3.0, 1.0, 0.0),
            shape: crate::physics::Shape::Box { half: Vec3::new(0.15, 1.5, 3.0), yaw: 0.0 },
            kind: ColKind::Masonry,
            solid: true,
        });
        assert_eq!(hurt(6.0, &open), 0.0, "behind a wall you're safe");
    }

    #[test]
    fn fragments_seldom_find_your_head() {
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(5);
        assert!((Part::ALL.into_iter().map(bulk).sum::<f32>() - 1.0).abs() < 0.001);
        let hits: Vec<Part> = (0..2000).flat_map(|_| fragments(40.0, &mut rng)).map(|f| f.0).collect();
        let head = hits.iter().filter(|p| **p == Part::Head).count() as f32 / hits.len() as f32;
        assert!((0.03..0.1).contains(&head), "{head}");
    }

    #[test]
    fn smoke_hides_only_what_is_behind_it() {
        let (a, b) = (Vec3::new(0.0, 1.6, 0.0), Vec3::new(20.0, 1.6, 0.0));
        assert!(crosses(a, b, Vec3::new(10.0, 1.2, 1.0), 3.0));
        assert!(!crosses(a, b, Vec3::new(10.0, 1.2, 6.0), 3.0));
        assert!(!crosses(a, b, Vec3::new(30.0, 1.2, 0.0), 3.0));
        assert_eq!(Cloud { age: 0.2 }.radius(), 0.0, "it takes a moment to build");
        assert!(Cloud { age: 8.0 }.radius() > 4.0);
        assert!(Cloud { age: SMOKE_SECS - 0.5 }.radius() < 1.0, "and thins at the end");
    }
}
