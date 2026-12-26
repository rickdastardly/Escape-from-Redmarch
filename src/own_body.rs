//! Your own body. Look down and there are your legs, your boots and whatever vest you have on, stepping
//! as you step; and the sun throws your shadow, with the gun in its hands.
//!
//! There are two of them. The one you see has no head and no arms: the arms holding your gun are drawn
//! with the gun. It casts no shadow, because it hasn't the right shape for one. The other is a whole man
//! that only the sun can see. Both are moved by the code that moves scavs (limbs.rs).

use crate::{
    UiMode,
    ai::{ScavAssets, worn_parts},
    gear::{Outfit, on_head, outfit},
    drive::{Driving, Truck},
    gun_anim::Doing,
    items::Inventory,
    limbs::{self, Cue, HEAD, Hold, Motion, N, SPINE2, Skeleton},
    physics::Colliders,
    player::{Player, PlayerCamera},
    sky::Celestial,
    terrain::Terrain,
    weapons::{HandKind, Hands},
};
use bevy::{
    camera::visibility::{NoFrustumCulling, RenderLayers},
    light::NotShadowCaster,
    prelude::*,
};
use std::f32::consts::{PI, TAU};

/// Only lights look at this layer.
const SHADE: usize = 1;
/// Your eyes are this far above your hips, stood up and right down.
const TALL: (f32, f32) = (0.765, 0.66);

pub struct OwnBodyPlugin;

impl Plugin for OwnBodyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (spawn, light_the_shade).in_set(crate::StartupSet::Late))
            .add_systems(Update, (find_bones, put_on))
            .add_systems(PostUpdate, step.before(TransformSystems::Propagate));
    }
}

#[derive(Component)]
pub struct OwnBody {
    /// The one only the sun sees.
    shade: bool,
    bones: Option<([Entity; N], Skeleton)>,
    /// What it has on: vest, pack and helmet.
    worn: Outfit,
}

/// A piece of what it has on.
#[derive(Component)]
struct On;

/// The gun in the shade's hands: no more than its outline.
#[derive(Component)]
struct Outline;

fn spawn(mut commands: Commands, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    for (shade, scene) in [(false, "characters/own_body.glb"), (true, "characters/soldier_05.glb")] {
        commands
            .spawn((Name::new("Own body"), OwnBody { shade, bones: None, worn: Outfit::default() }, Transform::default(), Visibility::Hidden))
            // The models face +Z.
            .with_child((WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(scene))), Transform::from_rotation(Quat::from_rotation_y(PI))));
    }
    // A long gun from its grip: receiver, barrel, magazine and butt.
    let bits = [((0.045, 0.075, 0.34), (0.0, 0.06, -0.08)), ((0.022, 0.03, 0.42), (0.0, 0.07, -0.44)), ((0.03, 0.17, 0.065), (0.0, -0.05, -0.11)), ((0.035, 0.10, 0.25), (0.0, 0.02, 0.20))];
    let mut gun: Option<Mesh> = None;
    for ((x, y, z), (a, b, c)) in bits {
        let bit = Mesh::from(Cuboid::new(x, y, z)).translated_by(Vec3::new(a, b, c));
        match &mut gun {
            Some(g) => _ = g.merge(&bit),
            None => gun = Some(bit),
        }
    }
    commands.spawn((Outline, Mesh3d(meshes.add(gun.unwrap())), MeshMaterial3d(mats.add(Color::BLACK)), Transform::default(), Visibility::Hidden, RenderLayers::layer(SHADE)));
}

/// The sun sees everything the camera does, and the shade as well.
fn light_the_shade(mut commands: Commands, sun: Query<Entity, With<Celestial>>) {
    for e in &sun {
        commands.entity(e).insert(RenderLayers::from_layers(&[0, SHADE]));
    }
}

/// Once a body has loaded: its bones, and who gets to see it.
fn find_bones(mut commands: Commands, mut bodies: Query<(Entity, &mut OwnBody)>, children: Query<&Children>, names: Query<&Name>, places: Query<(Option<&ChildOf>, &Transform)>, skins: Query<(), With<Mesh3d>>) {
    for (e, mut b) in &mut bodies {
        if b.bones.is_some() {
            continue;
        }
        let Some((bones, mut rest)) = limbs::bones_of(e, &children, &names, |b| places.get(b).ok().map(|(p, t)| (p.map(|p| p.parent()), *t))) else { continue };
        rest.arms_down();
        b.bones = Some((bones, rest));
        for m in children.iter_descendants(e).filter(|m| skins.contains(*m)) {
            if b.shade {
                commands.entity(m).insert((RenderLayers::layer(SHADE), NoFrustumCulling));
            } else {
                commands.entity(m).insert((NotShadowCaster, NoFrustumCulling));
            }
        }
    }
}

/// The vest you have on, and for the shade your pack and helmet too.
fn put_on(mut commands: Commands, inv: Res<Inventory>, a: Option<Res<ScavAssets>>, server: Res<AssetServer>, gltfs: Res<Assets<Gltf>>, meshes: Res<Assets<bevy::gltf::GltfMesh>>, mut bodies: Query<&mut OwnBody>, children: Query<&Children>, on: Query<(), With<On>>) {
    let Some(g) = a.as_ref().and_then(|a| a.worn(&gltfs)) else { return };
    for mut b in &mut bodies {
        let mut now = outfit(&inv);
        if !b.shade {
            // All you see of it yourself is what's on your chest.
            now = [now[0], None, None, now[3], None, None, None];
        }
        let Some((bones, _)) = b.bones.as_ref().filter(|_| b.worn != now) else { continue };
        let (chest, head) = (bones[SPINE2], bones[HEAD]);
        for old in children.iter_descendants(chest).filter(|c| on.contains(*c)) {
            commands.entity(old).despawn();
        }
        for id in now.into_iter().flatten() {
            let bone = if on_head(id) { head } else { chest };
            for (mesh, mat) in worn_parts(id, g, &meshes, &server) {
                let mut e = commands.spawn((On, Mesh3d(mesh), MeshMaterial3d(mat), Transform::default(), ChildOf(bone), NoFrustumCulling));
                if b.shade {
                    e.insert(RenderLayers::layer(SHADE));
                } else {
                    e.insert(NotShadowCaster);
                }
            }
        }
        b.worn = now;
    }
}

/// What the body's doing, from what you are.
fn cue(p: &Player, pos: Vec3, hands: &Hands, inv: &Inventory, dt: f32, was: &mut f32) -> Cue {
    let gun = hands.kind;
    let armed = !matches!(gun, HandKind::Empty | HandKind::Hatchet | HandKind::Pickaxe);
    let (what, far) = crate::gun_anim::doing(hands);
    let hold = match gun {
        HandKind::Empty => Hold::Holster,
        _ if !armed => Hold::Carry,
        _ if what != Doing::Nothing => Hold::Reload,
        _ if hands.run > 0.4 => Hold::Carry,
        _ if hands.ads > 0.3 || p.since_shot < 1.5 => Hold::Aim,
        _ => Hold::Carry,
    };
    let steps = p.bob / TAU;
    let rate = ((steps - *was) / dt.max(1e-3)).clamp(0.0, 4.0);
    *was = steps;
    let heavy = inv.weight() > 45.0;
    Cue {
        dt,
        pos,
        yaw: p.yaw,
        step: true,
        crouch: p.crouch > 0.75,
        hold,
        gun: if armed { gun } else { HandKind::Rifle },
        // Low ready, as you hold it when you aren't aiming.
        carry: if gun.is_handgun() { (Vec3::new(0.03, -0.22, -0.36), 0.10, -0.35) } else if hands.run > 0.4 { (Vec3::new(0.12, -0.20, -0.24), 0.74, -0.50) } else { (Vec3::new(0.11, -0.14, -0.27), 0.10, -0.22) },
        pitch: p.pitch,
        look: Vec2::new(p.glance.x, p.pitch + p.glance.y).clamp(Vec2::splat(-1.1), Vec2::splat(1.1)),
        reload: far,
        lean: p.lean,
        lame: if heavy { 0.1 } else { 0.0 },
        beat: Some((steps.rem_euclid(1.0), rate)),
        hips: Some(p.eye() - TALL.0 + (TALL.0 - TALL.1) * p.crouch),
        ..default()
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn step(
    time: Res<Time>,
    mode: Res<UiMode>,
    (terrain, colliders): (Res<Terrain>, Res<Colliders>),
    (hands, inv): (Res<Hands>, Res<Inventory>),
    (driving, trucks): (Res<Driving>, Query<(&Truck, &Transform), (Without<Player>, Without<PlayerCamera>, Without<OwnBody>, Without<Outline>)>),
    players: Query<(&Player, &Transform), (Without<PlayerCamera>, Without<OwnBody>, Without<Outline>)>,
    cams: Query<&Transform, (With<PlayerCamera>, Without<OwnBody>, Without<Outline>)>,
    mut bodies: Query<(&OwnBody, &mut Transform, &mut Visibility), Without<Outline>>,
    mut gun: Query<(&mut Transform, &mut Visibility), With<Outline>>,
    mut places: Query<&mut Transform, (Without<OwnBody>, Without<Outline>, Without<Player>, Without<PlayerCamera>, Without<Truck>)>,
    mut m: Local<Motion>,
    mut was: Local<f32>,
) {
    let (Ok((p, at)), Ok(cam)) = (players.single(), cams.single()) else { return };
    let show = |v: &mut Mut<Visibility>, on: bool| _ = v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    let Ok((mut gun_at, mut gun_vis)) = gun.single_mut() else { return };
    // Not if the camera's off somewhere by itself, or you're flat on the ground or dead.
    let here = Vec3::new(p.lean * 0.42, p.eye() + p.step, 0.0);
    let own_eyes = cam.translation.distance(here) < 0.45;
    let up = *mode != UiMode::Dead && p.prone < 0.35;

    if let Some((t, truck)) = driving.truck.and_then(|t| trucks.get(t).ok()) {
        // Sat at the wheel.
        for (b, mut tr, mut vis) in &mut bodies {
            show(&mut vis, !b.shade && b.bones.is_some() && *mode != UiMode::Dead);
            let Some((bones, rest)) = b.bones.as_ref().filter(|_| !b.shade) else { continue };
            *tr = *truck;
            let mut sk = rest.clone();
            let (rim, out) = t.rim();
            if driving.ride {
                sk.sit(crate::drive::EYE * Vec3::new(-1.0, 1.0, 1.0) + Vec3::Z * 0.10, crate::drive::LAP, Vec3::Y);
            } else {
                sk.sit(crate::drive::EYE + Vec3::Z * 0.10, rim, out);
            }
            write(&sk, bones, &mut places);
        }
        show(&mut gun_vis, false);
        return;
    }

    // Your eyes are in front of your neck, so the rest of you is a little further back.
    let turn = Quat::from_rotation_y(p.yaw);
    let down = (-p.pitch / 1.3).clamp(0.0, 1.0);
    let back = 0.12 + 0.12 * down;
    let pos = at.translation + turn * Vec3::Z * back;
    let c = cue(p, pos, &hands, &inv, time.delta_secs(), &mut was);
    let ground = |q: Vec3| {
        if !p.grounded {
            return pos.y;
        }
        let y = terrain.height(q.x, q.z);
        colliders.floor_under(Vec3::new(q.x, pos.y, q.z), 0.10, 0.45).map_or(y, |f| f.max(y)).clamp(pos.y - 0.40, pos.y + 0.40)
    };
    // One set of steps for the two of them.
    let mut solved: Option<(Skeleton, Vec3, Quat)> = None;
    for (b, mut tr, mut vis) in &mut bodies {
        show(&mut vis, b.bones.is_some() && up && (b.shade || own_eyes && *mode != UiMode::Menu));
        let Some((bones, rest)) = &b.bones else { continue };
        *tr = Transform::from_translation(pos).with_rotation(turn);
        let (sk, ..) = solved.get_or_insert_with(|| {
            let mut sk = rest.clone();
            let g = limbs::solve(&mut m, &mut sk, &c, &ground);
            (sk, pos + turn * g.1, turn * g.0)
        });
        let mut sk = sk.clone();
        if !b.shade {
            sk.crane(cam.translation + Vec3::new(0.0, -0.19 - 0.05 * down, 0.02 + 0.10 * down));
        }
        write(&sk, bones, &mut places);
    }
    if let Some((_, at, turned)) = solved {
        *gun_at = Transform { translation: at, rotation: turned, scale: if hands.kind.is_handgun() { Vec3::splat(0.35) } else { Vec3::ONE } };
    }
    show(&mut gun_vis, up && solved_gun(&hands));
}

fn solved_gun(h: &Hands) -> bool {
    h.kind != HandKind::Empty
}

fn write(sk: &Skeleton, bones: &[Entity; N], places: &mut Query<&mut Transform, (Without<OwnBody>, Without<Outline>, Without<Player>, Without<PlayerCamera>, Without<Truck>)>) {
    for (b, (r, p)) in bones.iter().zip(sk.local) {
        if let Ok(mut t) = places.get_mut(*b) {
            (t.rotation, t.translation) = (r, p);
        }
    }
}
