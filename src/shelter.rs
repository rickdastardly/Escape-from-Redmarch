//! The shelter you wake in: a concrete bunker entrance dug into the clearing, its steel door
//! standing open, the dead generator beside it. The stairs go down into the dark; the way on is
//! out, down the dirt track.

use crate::{
    physics::{ColKind, Collider, Colliders, Shape},
    terrain::Terrain,
    textures as tx,
};
use bevy::prelude::*;

/// Middle of the entrance's front wall; the door faces +Z (south, towards the track).
pub const DOOR: Vec2 = Vec2::new(0.0, -2.2);

pub struct ShelterPlugin;

impl Plugin for ShelterPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, build.in_set(crate::StartupSet::Late));
    }
}

fn build(mut commands: Commands, terrain: Res<Terrain>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, mut colliders: ResMut<Colliders>) {
    let concrete = mats.add(tx::material(&tx::CONCRETE, &mut images, 0.78));
    let soil = mats.add(tx::material(&tx::FOREST_GROUND, &mut images, 0.9));
    let steel = mats.add(StandardMaterial { base_color: Color::srgb(0.2, 0.22, 0.2), perceptual_roughness: 0.6, metallic: 0.6, ..default() });
    let olive = mats.add(StandardMaterial { base_color: Color::srgb(0.17, 0.2, 0.13), perceptual_roughness: 0.75, metallic: 0.3, ..default() });
    let dark = mats.add(StandardMaterial { base_color: Color::BLACK, perceptual_roughness: 1.0, reflectance: 0.0, unlit: true, ..default() });
    // Ground under the door: the lowest point the walls touch, so nothing floats.
    let ground = [-2.3f32, 0.0, 2.3].iter().map(|dx| terrain.height(DOOR.x + dx, DOOR.y)).fold(f32::MAX, f32::min);
    let base = Vec3::new(DOOR.x, ground - 0.25, DOOR.y);
    let mut slab = |c: Vec3, size: Vec3, mat: &Handle<StandardMaterial>, solid: bool| {
        let e = commands.spawn((Mesh3d(meshes.add(crate::building::box_mesh(size, 2.0))), MeshMaterial3d(mat.clone()), Transform::from_translation(base + c))).id();
        if solid {
            colliders.add(Collider { entity: e, pos: base + c, shape: Shape::Box { half: size * 0.5, yaw: 0.0 }, kind: ColKind::Structure, solid: true });
        }
        e
    };
    let (w, h, d, t) = (4.4, 2.9, 4.2, 0.35);
    let (door_w, door_h) = (1.15, 2.2);
    // Front wall around the door, sides, back, and a slab roof under a cap of earth.
    let side_w = (w - door_w) * 0.5;
    slab(Vec3::new(-(door_w + side_w) * 0.5, h * 0.5, 0.0), Vec3::new(side_w, h, t), &concrete, true);
    slab(Vec3::new((door_w + side_w) * 0.5, h * 0.5, 0.0), Vec3::new(side_w, h, t), &concrete, true);
    slab(Vec3::new(0.0, (h + door_h + 0.25) * 0.5, 0.0), Vec3::new(door_w, h - door_h - 0.25, t), &concrete, true);
    slab(Vec3::new(-w * 0.5 + t * 0.5, h * 0.5, -d * 0.5), Vec3::new(t, h, d), &concrete, true);
    slab(Vec3::new(w * 0.5 - t * 0.5, h * 0.5, -d * 0.5), Vec3::new(t, h, d), &concrete, true);
    slab(Vec3::new(0.0, h * 0.5, -d + t * 0.5), Vec3::new(w, h, t), &concrete, true);
    slab(Vec3::new(0.0, h + 0.12, -d * 0.5 + 0.1), Vec3::new(w + 0.3, 0.24, d + 0.5), &concrete, true);
    slab(Vec3::new(0.0, h + 0.5, -d * 0.5 - 0.2), Vec3::new(w + 1.4, 0.55, d + 1.0), &soil, false);
    slab(Vec3::new(0.0, h + 0.85, -d * 0.5 - 0.4), Vec3::new(w - 0.6, 0.3, d - 0.6), &soil, false);
    // Low wing walls either side of the doorway.
    for s in [-1.0, 1.0] {
        slab(Vec3::new(s * (w * 0.5 + 0.12), 0.75, 1.1), Vec3::new(0.3, 1.5, 2.2), &concrete, true);
    }
    // Darkness inside the doorway: the stairs go down out of the light.
    slab(Vec3::new(0.0, (door_h + 0.25) * 0.5, -0.35), Vec3::new(door_w, door_h + 0.25, 0.05), &dark, false);
    // The steel door, swung open against the left wing wall.
    let hinge = base + Vec3::new(-door_w * 0.5, 0.25, t * 0.5);
    let leaf = Vec3::new(1.1, door_h - 0.05, 0.07);
    let rot = Quat::from_rotation_y(-1.75);
    let c = hinge + rot * Vec3::new(leaf.x * 0.5, leaf.y * 0.5, 0.0);
    let e = commands.spawn((Mesh3d(meshes.add(crate::building::box_mesh(leaf, 1.0))), MeshMaterial3d(steel.clone()), Transform::from_translation(c).with_rotation(rot))).id();
    colliders.add(Collider { entity: e, pos: c, shape: Shape::Box { half: leaf * 0.5, yaw: -1.75 }, kind: ColKind::Structure, solid: true });
    // A handwheel on the door.
    commands.spawn((
        Mesh3d(meshes.add(Torus::new(0.13, 0.17))),
        MeshMaterial3d(steel.clone()),
        Transform::from_translation(hinge + rot * Vec3::new(0.8, 1.05, 0.06)).with_rotation(rot * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
    ));
    // The dead generator, right of the door.
    let gen_at = Vec2::new(DOOR.x + 3.6, DOOR.y + 1.4);
    let gy = terrain.height(gen_at.x, gen_at.y);
    let g = Vec3::new(gen_at.x, gy, gen_at.y);
    let body = Vec3::new(1.3, 0.85, 0.75);
    let e = commands.spawn((Mesh3d(meshes.add(crate::building::box_mesh(body, 1.0))), MeshMaterial3d(olive.clone()), Transform::from_translation(g + Vec3::Y * (body.y * 0.5 + 0.1)).with_rotation(Quat::from_rotation_y(0.2)))).id();
    colliders.add(Collider { entity: e, pos: g + Vec3::Y * (body.y * 0.5 + 0.1), shape: Shape::Box { half: body * 0.5, yaw: 0.2 }, kind: ColKind::Prop, solid: true });
    commands.spawn((Mesh3d(meshes.add(crate::building::box_mesh(Vec3::new(1.45, 0.1, 0.85), 1.0))), MeshMaterial3d(steel.clone()), Transform::from_translation(g + Vec3::Y * 0.05).with_rotation(Quat::from_rotation_y(0.2))));
    commands.spawn((Mesh3d(meshes.add(Cylinder::new(0.05, 0.6))), MeshMaterial3d(steel), Transform::from_translation(g + Quat::from_rotation_y(0.2) * Vec3::new(0.45, 1.2, -0.2))));
}
