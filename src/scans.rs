//! Scanned vehicles and street furniture (`assets/vehicles`, built by `tools/build_vehicles.py`):
//! a mesh file each, with its colour, normals and roughness in mipmapped KTX2 so nothing shimmers
//! at a distance. Everything stands on y = 0 with its front towards -Z, at its real size.

use crate::{
    Interact, Interactable,
    items::{LootBox, LootTable, roll_loot_in},
    physics::{ColKind, Collider, Colliders, Shape},
    surface::SurfaceKit,
};
use bevy::{
    asset::embedded_asset,
    light::NotShadowCaster,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
    shader::ShaderRef,
};
use rand::rngs::StdRng;
use std::{collections::HashMap, f32::consts::PI};

/// One kind of wreck.
pub struct Car {
    pub id: &'static str,
    /// What you're told you're searching.
    pub label: &'static str,
    /// Width, height and length of the body for bumping into and hiding behind (open doors and
    /// mirrors don't count), and the height of the bonnet: a car is a low box with a cabin on top.
    /// Vans are one box: their bonnet is as high as the roof.
    body: Vec3,
    bonnet: f32,
    /// Still has windows: a second primitive in the mesh.
    glass: bool,
    pub loot: (u8, u8, LootTable),
}

const fn car(id: &'static str, label: &'static str, body: Vec3, bonnet: f32, glass: bool, loot: (u8, u8, LootTable)) -> Car {
    Car { id, label, body, bonnet, glass, loot }
}

pub const CARS: [Car; 10] = [
    car("sedan_a", "Car", Vec3::new(1.8, 1.45, 4.5), 0.95, false, (5, 3, LootTable::Boot)),
    car("sedan_b", "Car", Vec3::new(1.8, 1.45, 4.5), 0.95, false, (5, 3, LootTable::Boot)),
    car("crashed", "Wrecked car", Vec3::new(1.9, 1.5, 4.2), 0.9, false, (4, 3, LootTable::Boot)),
    car("bmw", "Car", Vec3::new(1.65, 1.28, 4.3), 0.85, true, (5, 3, LootTable::Boot)),
    car("fiat", "Car", Vec3::new(1.62, 1.31, 4.3), 0.88, true, (5, 3, LootTable::Boot)),
    car("pirozhok", "Van", Vec3::new(1.65, 1.7, 4.1), 1.7, false, (6, 4, LootTable::Industrial)),
    car("pickup", "Pickup", Vec3::new(1.95, 1.85, 5.2), 1.15, false, (6, 4, LootTable::Industrial)),
    car("van", "Delivery van", Vec3::new(2.2, 2.7, 5.1), 2.7, false, (7, 5, LootTable::Cargo)),
    car("burned_a", "Burnt-out car", Vec3::new(1.8, 1.3, 4.5), 0.9, false, (4, 2, LootTable::Scav)),
    car("burned_b", "Burnt-out car", Vec3::new(1.8, 1.22, 4.4), 0.85, false, (4, 2, LootTable::Scav)),
];

/// The other scans: mesh file, texture folder.
const FURNITURE: [(&str, &str); 6] =
    [("pole_lamp", "poles"), ("pole", "poles"), ("pole_lamp_braced", "poles"), ("pole_braced", "poles"), ("pole_frame", "poles"), ("dumpster", "dumpster")];

/// Where the wires sit on a power pole: height, and how far out along the crossarm (local Z).
pub const WIRES: [(f32, f32); 6] = [(6.68, -0.94), (6.68, -0.38), (6.68, 0.38), (6.68, 0.94), (6.05, -0.75), (6.05, 0.75)];

/// The scans, ready to put in the world.
#[derive(Resource)]
pub struct Scans {
    models: HashMap<&'static str, (Handle<Mesh>, Handle<StandardMaterial>)>,
    windows: HashMap<&'static str, Handle<Mesh>>,
    glass: Handle<StandardMaterial>,
    /// One wheel, for the car that came without any, facing -X.
    wheel: (Handle<Mesh>, Handle<StandardMaterial>),
    /// The dark under a car: a flat card, one metre square, and its picture.
    under: (Handle<Mesh>, Handle<StandardMaterial>),
}

/// Where no daylight gets in under a car: dark in the middle, gone by the edge.
fn underside() -> Image {
    const N: usize = 64;
    let mut px = Vec::with_capacity(N * N * 4);
    for i in 0..N * N {
        let [u, v] = [i % N, i / N].map(|k| 1.0 - ((k as f32 + 0.5) / N as f32 * 2.0 - 1.0).abs());
        let ramp = |d: f32, over: f32| { let t = (d / over).min(1.0); t * t * (3.0 - 2.0 * t) };
        px.extend([0, 0, 0, (ramp(u, 0.42) * ramp(v, 0.22) * 215.0) as u8]);
    }
    Image::new(Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 }, TextureDimension::D2, px, TextureFormat::Rgba8UnormSrgb, bevy::asset::RenderAssetUsages::default())
}

impl Scans {
    pub fn load(kit: &mut SurfaceKit, mats: &mut Assets<StandardMaterial>, meshes: &mut Assets<Mesh>, images: &mut Assets<Image>) -> Self {
        let mut textures: HashMap<&str, Handle<StandardMaterial>> = HashMap::new();
        let mut models = HashMap::new();
        for (id, tex) in CARS.iter().map(|c| (c.id, c.id)).chain(FURNITURE) {
            let mat = textures.entry(tex).or_insert_with(|| {
                let mut m = kit.scan(&format!("vehicles/{tex}"));
                // Scorched steel is scale and ash, not a mirror for the sky.
                if tex.starts_with("burned") {
                    (m.metallic, m.base_color) = (0.22, Color::srgb(0.80, 0.66, 0.56));
                }
                mats.add(m)
            }).clone();
            models.insert(id, (kit.mesh(&format!("vehicles/{id}.glb"), 0), mat));
        }
        let windows = CARS.iter().filter(|c| c.glass).map(|c| (c.id, kit.mesh(&format!("vehicles/{}.glb", c.id), 1))).collect();
        let wheel = (kit.mesh("vehicles/sedan_wheel.glb", 0), models["sedan_a"].1.clone());
        // Dusty car windows: you can just make out the seats.
        let glass = mats.add(StandardMaterial {
            base_color: Color::srgba(0.13, 0.14, 0.135, 0.72),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.28,
            reflectance: 0.5,
            double_sided: true,
            cull_mode: None,
            ..default()
        });
        let shade = mats.add(StandardMaterial {
            base_color_texture: Some(images.add(underside())),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            fog_enabled: false,
            depth_bias: 40.0,
            ..default()
        });
        let under = (meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(0.5))), shade);
        Self { models, windows, glass, wheel, under }
    }

    /// Leave a car at `at` on ground sloping as `ground` (its up), nose towards `yaw` (0 is -Z).
    #[allow(clippy::too_many_arguments)]
    pub fn car(&self, commands: &mut Commands, colliders: &mut Colliders, id: &str, at: Vec3, yaw: f32, ground: Vec3, land: usize, rng: &mut StdRng) -> (Entity, LootBox) {
        let c = CARS.iter().find(|c| c.id == id).unwrap_or(&CARS[0]);
        let (mesh, mat) = self.models[c.id].clone();
        let rot = Quat::from_rotation_arc(Vec3::Y, ground.normalize()) * Quat::from_rotation_y(yaw);
        let (w, h, table) = c.loot;
        let mut e = commands.spawn((
            Name::new("car"),
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_translation(at).with_rotation(rot),
            Interactable { kind: Interact::Loot, label: format!("Search {}", c.label.to_lowercase()), radius: 1.3 },
        ));
        if let Some(h) = crate::salvage::Hulk::of(c.id) {
            e.insert(h);
        }
        if let Some(w) = self.windows.get(c.id) {
            e.with_child((Mesh3d(w.clone()), MeshMaterial3d(self.glass.clone()), Transform::default(), NotShadowCaster));
        }
        if c.id == "sedan_b" {
            // On soft tyres, each stopped at its own angle, with the front ones turned a little.
            for (i, (x, z)) in [(-0.745, 1.42), (0.745, 1.42), (-0.745, -1.14), (0.745, -1.14)].into_iter().enumerate() {
                let steer = if z > 0.0 { 0.22 } else { 0.0 } + if x > 0.0 { std::f32::consts::PI } else { 0.0 };
                let turn = Quat::from_rotation_y(steer) * Quat::from_rotation_x(1.7 * i as f32);
                e.with_child((Mesh3d(self.wheel.0.clone()), MeshMaterial3d(self.wheel.1.clone()), Transform::from_xyz(x, 0.27, z).with_rotation(turn)));
            }
        }
        // It hides the sky a puddle would mirror under there, too.
        let card = Transform::from_xyz(0.0, 0.004, 0.0).with_scale(Vec3::new(c.body.x + 0.42, 1.0, c.body.z + 0.25));
        e.with_child((Mesh3d(self.under.0.clone()), MeshMaterial3d(self.under.1.clone()), card, NotShadowCaster, bevy::light::NotShadowReceiver));
        let entity = e.id();
        colliders.paint(entity, crate::ground::Ground::Metal);
        let mut block = |size: Vec3, bottom: f32| {
            let pos = at + Vec3::Y * (bottom + size.y * 0.5);
            colliders.add(Collider { entity, pos, shape: Shape::Box { half: size * 0.5, yaw }, kind: ColKind::Prop, solid: true });
        };
        block(Vec3::new(c.body.x, c.bonnet, c.body.z), 0.0);
        if c.bonnet < c.body.y {
            block(Vec3::new(c.body.x * 0.86, c.body.y - c.bonnet, c.body.z * 0.48), c.bonnet);
        }
        (entity, LootBox::filled(c.label, w, h, roll_loot_in(table, Some(land), rng)))
    }

    /// A pole or a skip: `block` is its solid part, standing at `at`.
    pub fn stand(&self, commands: &mut Commands, colliders: &mut Colliders, id: &'static str, at: Vec3, yaw: f32, block: Vec3) -> Entity {
        let (mesh, mat) = self.models[id].clone();
        let entity = commands.spawn((Name::new(id), Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)))).id();
        colliders.paint(entity, crate::ground::Ground::Metal);
        colliders.add(Collider { entity, pos: at + Vec3::Y * block.y * 0.5, shape: Shape::Box { half: block * 0.5, yaw }, kind: ColKind::Prop, solid: true });
        entity
    }
}

/// Overhead cables, which `shaders/wire.wesl` never lets get thinner than a pixel.
pub type WireMaterial = ExtendedMaterial<StandardMaterial, Wire>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Wire {
    /// x: the cable's radius in metres.
    #[uniform(100)]
    radius: Vec4,
}

impl MaterialExtension for Wire {
    fn vertex_shader() -> ShaderRef {
        "embedded://holdout/shaders/wire.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/wire.wesl".into()
    }
}

pub fn wire_material(radius: f32) -> WireMaterial {
    wire(radius, Color::srgb(0.09, 0.09, 0.09))
}

/// Pale hemp rope.
pub fn rope_material(radius: f32) -> WireMaterial {
    wire(radius, Color::srgb(0.52, 0.47, 0.36))
}

fn wire(radius: f32, colour: Color) -> WireMaterial {
    ExtendedMaterial {
        base: StandardMaterial { base_color: colour, perceptual_roughness: 0.9, reflectance: 0.2, alpha_mode: AlphaMode::Blend, ..default() },
        extension: Wire { radius: Vec4::new(radius, 0.0, 0.0, 0.0) },
    }
}

pub struct ScansPlugin;

impl Plugin for ScansPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/wire.wesl");
        app.add_plugins(MaterialPlugin::<WireMaterial>::default());
    }
}

/// A slack cable from `a` to `b`, `sag` metres down in the middle, `r` metres thick (radius).
pub fn cable(a: Vec3, b: Vec3, sag: f32, r: f32) -> Mesh {
    const SIDES: usize = 5;
    const STEPS: usize = 14;
    let side = (b - a).cross(Vec3::Y).normalize_or(Vec3::X);
    let (mut pos, mut nrm, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let p = a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
        for k in 0..SIDES {
            let (s, c) = (k as f32 / SIDES as f32 * 2.0 * PI).sin_cos();
            let n = side * c + Vec3::Y * s;
            pos.push((p + n * r).to_array());
            nrm.push(n.to_array());
            uv.push([t, k as f32 / SIDES as f32]);
            if i < STEPS {
                let (a, b) = ((i * SIDES + k) as u32, (i * SIDES + (k + 1) % SIDES) as u32);
                idx.extend([a, a + SIDES as u32, b, b, a + SIDES as u32, b + SIDES as u32]);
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
    fn cables_sag_and_face_outwards() {
        let m = cable(Vec3::new(0.0, 6.0, 0.0), Vec3::new(14.0, 6.0, 0.0), 0.5, 0.015);
        let ps: Vec<[f32; 3]> = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
        let low = ps.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!((low - 5.485).abs() < 0.01, "lowest point {low}");
        // Every triangle faces the same way as its corners' normals.
        let ns = m.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
        let idx: Vec<usize> = m.indices().unwrap().iter().collect();
        for t in idx.chunks(3) {
            let [a, b, c] = [ps[t[0]], ps[t[1]], ps[t[2]]].map(Vec3::from);
            assert!((b - a).cross(c - a).dot(Vec3::from(ns[t[0]])) > 0.0);
        }
    }

    #[test]
    fn every_scan_is_on_disk() {
        let dir = crate::surface::assets_dir().join("vehicles");
        // The packed pictures are too big for the repository, so a fresh copy of it hasn't any.
        let packed = CARS.iter().any(|c| dir.join(c.id).exists());
        for (mesh, tex) in CARS.iter().map(|c| (c.id, c.id)).chain(FURNITURE) {
            assert!(dir.join(format!("{mesh}.glb")).exists(), "{mesh}.glb");
            for m in ["albedo", "normal", "orm"].iter().filter(|_| packed) {
                assert!(dir.join(tex).join(format!("{m}.ktx2")).exists(), "{tex}/{m}.ktx2");
            }
        }
    }
}
