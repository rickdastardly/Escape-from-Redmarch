//! The shelter you wake in: a one-room concrete bunker dug into the clearing, its steel door
//! standing open, the dead generator beside it. Inside: a bunk, a desk with a lantern still going,
//! a shelf of what's left. The way on is out, down the dirt track.

use crate::{
    Interact, Interactable,
    items::{Item, ItemId, LootBox},
    mason::{Kept, Stocked},
    models as m,
    physics::{ColKind, Collider, Colliders, Shape},
    terrain::Terrain,
    textures as tx,
};
use bevy::prelude::*;

/// Middle of the entrance's front wall; the door faces +Z (south, towards the track).
pub const DOOR: Vec2 = Vec2::new(0.0, -2.2);

/// Where you wake: sitting on the edge of the bunk, facing the open door.
pub const WAKE: Vec2 = Vec2::new(-0.35, DOOR.y - 2.55);

/// What its containers go by in a save. (Nothing in `town` has this number.)
pub const SITE: u64 = crate::town::ALWAYS - 1;

/// Inside measurements: the walls' thickness, the width and depth over all.
const WALL: f32 = 0.35;
const W: f32 = 5.2;
const D: f32 = 4.7;

/// Is this point under the shelter, or within `m` metres of its walls?
pub fn near(x: f32, z: f32, m: f32) -> bool {
    (x - DOOR.x).abs() < W * 0.5 + m && (DOOR.y - D - m..DOOR.y + 0.7 + m).contains(&z)
}

/// Is this point inside the shelter?
pub fn inside(x: f32, z: f32) -> bool {
    (x - DOOR.x).abs() < W * 0.5 - WALL && (DOOR.y - D + WALL..DOOR.y).contains(&z)
}

/// Height of its floor: level, just clear of the highest bit of ground under it.
pub fn floor(terrain: &Terrain) -> f32 {
    let mut top = f32::MIN;
    for i in 0..=6 {
        for j in 0..=6 {
            top = top.max(terrain.height(DOOR.x + (i as f32 / 6.0 - 0.5) * W, DOOR.y - j as f32 / 6.0 * D));
        }
    }
    top + 0.05
}

pub struct ShelterPlugin;

impl Plugin for ShelterPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, build.in_set(crate::StartupSet::Late));
    }
}

#[allow(clippy::too_many_arguments)]
fn build(mut commands: Commands, terrain: Res<Terrain>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, mut colliders: ResMut<Colliders>) {
    let concrete = mats.add(tx::material(&tx::CONCRETE, &mut images, 0.78));
    let soil = mats.add(tx::material(&tx::FOREST_GROUND, &mut images, 0.9));
    let steel = mats.add(StandardMaterial { base_color: Color::srgb(0.2, 0.22, 0.2), perceptual_roughness: 0.6, metallic: 0.6, ..default() });
    let olive = mats.add(StandardMaterial { base_color: Color::srgb(0.17, 0.2, 0.13), perceptual_roughness: 0.75, metallic: 0.3, ..default() });
    // Ground under the door: the lowest point the walls touch, so nothing floats.
    let ground = [-2.6f32, 0.0, 2.6].iter().map(|dx| terrain.height(DOOR.x + dx, DOOR.y)).fold(f32::MAX, f32::min);
    let base = Vec3::new(DOOR.x, ground - 0.25, DOOR.y);
    let floor_y = floor(&terrain) - base.y;
    let mut slab = |c: Vec3, size: Vec3, mat: &Handle<StandardMaterial>, solid: bool| {
        let e = commands.spawn((Mesh3d(meshes.add(crate::building::box_mesh(size, 2.0))), MeshMaterial3d(mat.clone()), Transform::from_translation(base + c))).id();
        if solid {
            colliders.add(Collider { entity: e, pos: base + c, shape: Shape::Box { half: size * 0.5, yaw: 0.0 }, kind: ColKind::Masonry, solid: true });
        }
        e
    };
    // Head height inside is 2.45 m, and the doorway is cut to clear the floor.
    let (w, h, d, t) = (W, floor_y + 2.45, D, WALL);
    let (door_w, door_h) = (1.15, floor_y + 2.0 - 0.25);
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
    // The floor, and a step down to the ground outside.
    slab(Vec3::new(0.0, floor_y - 0.4, -d * 0.5 + 0.12), Vec3::new(w - 0.1, 0.8, d + 0.1), &concrete, true);
    slab(Vec3::new(0.0, floor_y * 0.5 + 0.1 - 0.3, 0.42), Vec3::new(door_w + 0.3, 0.6, 0.55), &concrete, true);
    // A beam across the ceiling and a duct along the wall, so it isn't a bare box.
    slab(Vec3::new(0.0, h - 0.11, -d * 0.55), Vec3::new(w - 2.0 * t, 0.22, 0.24), &concrete, false);
    // Low wing walls either side of the doorway.
    for s in [-1.0, 1.0] {
        slab(Vec3::new(s * (w * 0.5 + 0.12), 0.75, 1.1), Vec3::new(0.3, 1.5, 2.2), &concrete, true);
    }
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
    let gen_at = Vec2::new(DOOR.x + 4.0, DOOR.y + 1.4);
    let gy = terrain.height(gen_at.x, gen_at.y);
    let g = Vec3::new(gen_at.x, gy, gen_at.y);
    let body = Vec3::new(1.3, 0.85, 0.75);
    let e = commands.spawn((Mesh3d(meshes.add(crate::building::box_mesh(body, 1.0))), MeshMaterial3d(olive.clone()), Transform::from_translation(g + Vec3::Y * (body.y * 0.5 + 0.1)).with_rotation(Quat::from_rotation_y(0.2)))).id();
    colliders.add(Collider { entity: e, pos: g + Vec3::Y * (body.y * 0.5 + 0.1), shape: Shape::Box { half: body * 0.5, yaw: 0.2 }, kind: ColKind::Prop, solid: true });
    commands.spawn((Mesh3d(meshes.add(crate::building::box_mesh(Vec3::new(1.45, 0.1, 0.85), 1.0))), MeshMaterial3d(steel.clone()), Transform::from_translation(g + Vec3::Y * 0.05).with_rotation(Quat::from_rotation_y(0.2))));
    commands.spawn((Mesh3d(meshes.add(Cylinder::new(0.05, 0.6))), MeshMaterial3d(steel), Transform::from_translation(g + Quat::from_rotation_y(0.2) * Vec3::new(0.45, 1.2, -0.2))));

    let room = base + Vec3::new(0.0, floor_y, 0.0);
    furnish(&mut commands, room, h - floor_y, &mut meshes, &mut mats, &mut images, &mut colliders);
}

/// A container in here: it's saved with what's in it, and never filled again.
fn kept(nth: u16) -> (Stocked, Kept) {
    (Stocked { site: SITE, nth }, Kept)
}

/// The room itself; `o` is the floor just inside the middle of the doorway, the back wall at -Z.
fn furnish(commands: &mut Commands, o: Vec3, head: f32, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, colliders: &mut Colliders) {
    let (x0, x1, z1) = (-W * 0.5 + WALL, W * 0.5 - WALL, -D + WALL);
    let frame = mats.add(StandardMaterial { base_color: Color::srgb(0.13, 0.15, 0.13), perceptual_roughness: 0.55, metallic: 0.5, ..default() });
    let ticking = mats.add(StandardMaterial { base_color: Color::srgb(0.40, 0.38, 0.32), perceptual_roughness: 0.95, reflectance: 0.2, ..default() });
    let blanket = mats.add(StandardMaterial { base_color: Color::srgb(0.17, 0.19, 0.13), perceptual_roughness: 1.0, reflectance: 0.15, ..default() });
    let mut put = |c: Vec3, size: Vec3, mat: &Handle<StandardMaterial>| {
        commands.spawn((Mesh3d(meshes.add(crate::building::box_mesh(size, 1.0))), MeshMaterial3d(mat.clone()), Transform::from_translation(o + c))).id()
    };
    // A steel bunk along the left wall, both beds made.
    let (bx, bz, bl, bw) = (x0 + 0.46, z1 + 1.06, 1.98, 0.82);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        put(Vec3::new(bx + sx * (bw * 0.5 - 0.02), 0.84, bz + sz * (bl * 0.5 - 0.02)), Vec3::new(0.045, 1.68, 0.045), &frame);
    }
    let mut soft = Vec::new();
    for y in [0.40, 1.28] {
        for s in [-1.0, 1.0] {
            put(Vec3::new(bx + s * (bw * 0.5 - 0.02), y, bz), Vec3::new(0.035, 0.07, bl), &frame);
            put(Vec3::new(bx, y, bz + s * (bl * 0.5 - 0.02)), Vec3::new(bw, 0.05, 0.035), &frame);
        }
        for (mat, c, half) in [
            (&ticking, Vec3::new(bx, y + 0.085, bz), Vec3::new(bw * 0.5 - 0.05, 0.065, bl * 0.5 - 0.05)),
            (&ticking, Vec3::new(bx, y + 0.19, bz - bl * 0.5 + 0.24), Vec3::new(0.27, 0.055, 0.17)),
            (&blanket, Vec3::new(bx + 0.012, y + 0.112, bz + 0.26), Vec3::new(bw * 0.5 - 0.022, 0.062, bl * 0.5 - 0.29)),
        ] {
            soft.push((mat.clone(), c, half));
        }
    }
    for (mat, c, half) in soft {
        commands.spawn((Mesh3d(meshes.add(cushion(half))), MeshMaterial3d(mat), Transform::from_translation(o + c)));
    }
    let solid = |colliders: &mut Colliders, e: Entity, c: Vec3, size: Vec3, yaw: f32| {
        colliders.add(Collider { entity: e, pos: o + c, shape: Shape::Box { half: size * 0.5, yaw }, kind: ColKind::Prop, solid: true });
    };
    let sleep = Interactable { kind: Interact::Bunk, label: "Sleep here".into(), radius: 0.9 };
    let bed = commands.spawn((Name::new("Bunk"), Transform::from_translation(o + Vec3::new(bx, 0.6, bz)), sleep)).id();
    solid(colliders, bed, Vec3::new(bx, 0.28, bz), Vec3::new(bw, 0.56, bl), 0.0);

    let mut prop = |src: &m::ModelSrc, all: &dyn Fn(&str) -> bool, height: Option<f32>, tint: Color| {
        let (mesh, size) = crate::street::prop(src, all, height);
        (meshes.add(mesh), mats.add(m::material(&src.tex, images, tint)), size)
    };
    let any = |_: &str| true;
    use std::f32::consts::{FRAC_PI_2, PI};
    // Shelves against the back wall with what's left on them.
    let (mesh, mat, size) = prop(&m::SHELVES, &any, Some(1.9), Color::WHITE);
    let at = Vec3::new(x1 - 0.62, 0.0, z1 + size.z * 0.5 + 0.03);
    let supplies = vec![Item::new(ItemId::Water, 1), Item::new(ItemId::CannedStew, 1), Item::new(ItemId::Crackers, 1), Item::new(ItemId::Bandage, 2), Item::new(ItemId::Tourniquet, 1)];
    let e = commands
        .spawn((
            Name::new("Shelter shelves"),
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_translation(o + at),
            LootBox::open("Shelves", 5, 4, supplies),
            Interactable { kind: Interact::Loot, label: "Look through the shelves".into(), radius: 0.9 },
            kept(0),
        ))
        .id();
    solid(colliders, e, at + Vec3::Y * size.y * 0.5, size, 0.0);
    let mut stand = |src: &m::ModelSrc, all: &dyn Fn(&str) -> bool, height: Option<f32>, c: Vec3, yaw: f32, block: bool| {
        let (mesh, mat, size) = prop(src, all, height, Color::WHITE);
        let e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(o + c).with_rotation(Quat::from_rotation_y(yaw)))).id();
        if block {
            solid(colliders, e, c + Vec3::Y * size.y * 0.5, size, yaw);
        }
        (e, size)
    };
    for (node, dx, y, dz, turn) in [("long_life_food_beans", -0.30, 1.004, 0.02, 0.4), ("long_life_food_beans", -0.21, 1.004, -0.05, 2.1), ("long_life_food_tomatoes", 0.26, 1.004, 0.0, 1.0), ("long_life_food_sardines", 0.02, 1.004, 0.06, 0.2)] {
        stand(&m::TINNED_FOOD, &|n| n == node, None, at + Vec3::new(dx, y, dz), turn, false);
    }
    stand(&m::MED_BOX, &any, None, at + Vec3::new(-0.16, 1.453, 0.0), 0.1, false);
    stand(&m::CARDBOARD, &any, None, at + Vec3::new(0.1, 0.105, 0.0), 0.06, false);
    stand(&m::JERRYCAN, &any, None, at + Vec3::new(0.24, 0.554, 0.0), FRAC_PI_2, false);
    // The desk on the right-hand wall: a toolbox, and the lantern.
    let desk = Vec3::new(x1 - 0.42, 0.0, -1.55);
    let (drawers, size) = stand(&m::DESK, &any, None, desk, -FRAC_PI_2, true);
    let top = size.y;
    let (toolbox, _) = stand(&m::TOOLBOX, &any, None, desk + Vec3::new(0.05, top, -0.42), 0.3 - FRAC_PI_2, false);
    stand(&m::RUSTY_CAN, &any, None, desk + Vec3::new(-0.12, top, 0.05), 0.8, false);
    let (chest, _) = stand(&m::STASH_CRATE, &any, None, Vec3::new(x0 + 0.46, 0.0, z1 + 2.62), FRAC_PI_2, true);
    let (case, _) = stand(&m::SUITCASE, &|n| n.starts_with("vintage_suitcase_01"), None, Vec3::new(-0.32, 0.0, z1 + 0.32), 0.25 + PI, false);
    // Strip lights, dead without the generator.
    stand(&m::TUBE_LIGHT, &|n| n.ends_with("_d"), None, Vec3::new(0.0, head - 0.10, -1.2), 0.0, false);
    // All of it opens, and keeps what you leave in it.
    for (nth, e, name, (w, h), radius, items) in [
        (1, chest, "Crate", (8, 6), 0.75, vec![Item::new(ItemId::Ammo9, 24), Item::new(ItemId::Cloth, 3)]),
        (2, case, "Suitcase", (4, 3), 0.42, vec![Item::new(ItemId::Cloth, 2), Item::new(ItemId::Cash, 60)]),
        (3, toolbox, "Toolbox", (3, 2), 0.32, vec![Item::new(ItemId::MetalParts, 2)]),
        (4, drawers, "Desk", (4, 2), 0.7, vec![Item::new(ItemId::Bandage, 1)]),
    ] {
        commands.entity(e).insert((LootBox::open(name, w, h, items), Interactable { kind: Interact::Loot, label: format!("Open {}", name.to_lowercase()), radius }, kept(nth)));
    }
    lantern(commands, o + desk + Vec3::new(0.02, top, 0.42), meshes, mats);
    // The room's own ambient light: a dim, warm grey, not the open sky's.
    let cube = crate::street::indoor_cubemap(images);
    commands.spawn((
        Name::new("Room light"),
        crate::street::InteriorLight,
        bevy::light::LightProbe { falloff: Vec3::new(0.06, 0.06, 0.1) },
        EnvironmentMapLight { diffuse_map: cube.clone(), specular_map: cube, intensity: 9000.0, ..default() },
        Transform::from_translation(o + Vec3::new(0.0, head * 0.5, (z1 - WALL * 0.5) * 0.5)).with_scale(Vec3::new(W - 2.0 * WALL, head + 0.4, D - 1.5 * WALL)),
    ));
}

/// A battery lantern: a frosted glass that glows, a base, a cap and a wire handle.
fn lantern(commands: &mut Commands, at: Vec3, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) {
    let body = mats.add(StandardMaterial { base_color: Color::srgb(0.14, 0.17, 0.12), perceptual_roughness: 0.5, metallic: 0.2, ..default() });
    // Unlit, so it's the same picture of a lit lamp by day and by night.
    let glow = mats.add(StandardMaterial { base_color: Color::LinearRgba(LinearRgba::rgb(2.6, 1.75, 0.85)), unlit: true, ..default() });
    for (r, h, y, mat) in [(0.058, 0.045, 0.0225, &body), (0.046, 0.11, 0.10, &glow), (0.055, 0.03, 0.17, &body), (0.03, 0.02, 0.195, &body)] {
        commands.spawn((Mesh3d(meshes.add(Cylinder::new(r, h))), MeshMaterial3d(mat.clone()), Transform::from_translation(at + Vec3::Y * y)));
    }
    commands.spawn((Mesh3d(meshes.add(Torus::new(0.052, 0.057))), MeshMaterial3d(body), Transform::from_translation(at + Vec3::Y * 0.205).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))));
    commands.spawn((crate::building::Lamplight { lit: true, walls: true }, PointLight { color: Color::srgb(1.0, 0.78, 0.48), intensity: 0.0, range: 9.0, radius: 0.05, shadow_maps_enabled: false, ..default() }, Transform::from_translation(at + Vec3::new(-0.08, 0.24, 0.0))));
}


/// A soft slab: a box with its edges and corners well rounded, and a slight dome to the top.
pub fn cushion(half: Vec3) -> Mesh {
    const N: usize = 12;
    let r = half.y.min(half.x).min(half.z) * 0.9;
    let (mut pos, mut nrm, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // Six faces of a cube, each point pulled on to the rounded box.
    for (n, u, v) in [(Vec3::Y, Vec3::X, Vec3::NEG_Z), (Vec3::NEG_Y, Vec3::X, Vec3::Z), (Vec3::X, Vec3::NEG_Z, Vec3::Y), (Vec3::NEG_X, Vec3::Z, Vec3::Y), (Vec3::Z, Vec3::X, Vec3::Y), (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y)] {
        let first = pos.len() as u32;
        for j in 0..=N {
            for i in 0..=N {
                // More points near the edges, where it curves.
                let warp = |k: usize| (std::f32::consts::FRAC_PI_2 * (k as f32 / N as f32 * 2.0 - 1.0)).sin();
                let p = (n + u * warp(i) + v * warp(j)) * half;
                let core = p.clamp(-(half - Vec3::splat(r)), half - Vec3::splat(r));
                let out = (p - core).normalize_or(n);
                let mut q = core + out * r;
                if q.y > 0.0 {
                    let k = (1.0 - (q.x / half.x).powi(2)) * (1.0 - (q.z / half.z).powi(2));
                    q.y += half.y * 0.18 * k.max(0.0);
                }
                pos.push(q.to_array());
                nrm.push(out.to_array());
                uv.push([q.dot(u), q.dot(v)]);
            }
        }
        let w = N as u32 + 1;
        for j in 0..N as u32 {
            for i in 0..N as u32 {
                let a = first + j * w + i;
                idx.extend([a, a + 1, a + w + 1, a, a + w + 1, a + w]);
            }
        }
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(bevy::mesh::Indices::U32(idx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn you_wake_indoors_and_clear_of_the_bunk() {
        assert!(inside(WAKE.x, WAKE.y));
        assert!(!inside(0.0, 4.0));
        // The bunk's near edge, and a player's half width.
        let edge = DOOR.x - W * 0.5 + WALL + 0.46 + 0.41;
        assert!(WAKE.x - 0.35 > edge, "standing in the bunk");
    }

    #[test]
    fn cushions_face_outwards() {
        let m = cushion(Vec3::new(0.4, 0.08, 0.9));
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let Some(bevy::mesh::Indices::U32(i)) = m.indices() else { panic!() };
        for t in i.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|k| Vec3::from(p[k as usize]));
            let n = (b - a).cross(c - a);
            assert!(n.length() < 1e-9 || n.dot(a + b + c) > -1e-6, "inside out at {a}");
        }
    }
}
