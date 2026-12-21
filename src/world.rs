//! Populates the map: forest, boulders, ore, undergrowth, loot, scav camps. Also runs
//! resource-node depletion and regrowth.

use crate::{
    Interact, Interactable, Notify, WorldRng,
    items::{LootBox, LootTable, roll_loot},
    physics::{ColKind, Collider, Colliders, Shape},
    procgen::{MeshBuilder, lin},
    terrain::{LAKE, Terrain},
};
use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};
use rand::{Rng, SeedableRng, rngs::StdRng};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodeKind {
    Tree,
    Rock,
    Ore,
}

#[derive(Component)]
pub struct ResourceNode {
    pub kind: NodeKind,
    pub hp: f32,
    pub max: f32,
    pub respawn: f32,
    pub collider: Collider,
}

#[derive(Component)]
pub struct Depleted;

/// A tree's needle cards, drawn by a child entity, so a felled copy can be rebuilt.
#[derive(Component, Clone)]
pub struct TreeLook {
    pub needles: Handle<Mesh>,
}

/// Fade small clutter out with distance; nobody sees a grass tuft 60 m away through the trees.
fn vis_range(end: f32) -> bevy::camera::visibility::VisibilityRange {
    // A zero-width end margin: Bevy fades within the margin with a dither pattern, which reads as grain.
    bevy::camera::visibility::VisibilityRange { start_margin: 0.0..0.0, end_margin: end..end, use_aabb: false }
}

#[derive(Component)]
pub struct Stump(pub Entity);

#[derive(Component)]
pub struct Falling {
    pub t: f32,
    pub axis: Vec3,
    pub start: Quat,
}

#[derive(Component)]
pub struct FiberPlant {
    pub respawn: f32,
}

#[derive(Component)]
pub struct Flame {
    pub light: Option<Entity>,
    pub seed: f32,
}

/// Points of interest the AI uses as homes.
#[derive(Resource, Default)]
pub struct Camps(pub Vec<Vec3>);

#[derive(Resource)]
pub struct WorldAssets {
    pub veg: Handle<StandardMaterial>,
    /// Scanned tree stump, left behind when a tree is felled.
    pub stump: Handle<Mesh>,
    pub stump_mat: Handle<StandardMaterial>,
    pub bark_mat: Handle<StandardMaterial>,
    pub needle_mat: Handle<StandardMaterial>,
    pub fire_pit: Handle<Mesh>,
    pub fire_pit_mat: Handle<StandardMaterial>,
    pub wood_crate: Handle<Mesh>,
    pub wood_crate_mat: Handle<StandardMaterial>,
    pub mil_crate: Handle<Mesh>,
    pub mil_crate_mat: Handle<StandardMaterial>,
    pub stone_mat: Handle<StandardMaterial>,
    /// Boulders and ore: a scanned rock surface under the meshes' vertex colours.
    pub rock_mat: Handle<StandardMaterial>,
    pub log_mat: Handle<StandardMaterial>,
    pub flame_mat: Handle<StandardMaterial>,
    pub flame: Handle<Mesh>,
    pub pebble: Handle<Mesh>,
    pub log: Handle<Mesh>,
    pub crate_mat: Handle<StandardMaterial>,
    pub metal_mat: Handle<StandardMaterial>,
    pub cloth_mat: Handle<StandardMaterial>,
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Camps>()
            .add_systems(Startup, (init_assets, populate, crate::street::spawn_street).chain().in_set(crate::StartupSet::World))
            .add_systems(Update, (regrow_nodes, animate_falling, flicker_flames, regrow_fiber, crate::street::interior_light));
    }
}

fn init_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let mut rng = StdRng::seed_from_u64(5);
    use crate::models::{self as m, whole};
    let mut log = MeshBuilder::default();
    log.trunk(Vec3::ZERO, 1.0, 0.5, 0.5, 8, 1, &mut |_, _| lin(0.24, 0.17, 0.11), Vec3::ZERO);
    // Campfire flames: three soft flame cards crossed round the fire's axis, glowing and added
    // onto what's behind (a solid cone read as a white spike).
    let flame = {
        let (mut pos, mut uv, mut nrm, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for k in 0..3 {
            let a = k as f32 / 3.0 * std::f32::consts::PI;
            let (s, c) = a.sin_cos();
            let base = pos.len() as u32;
            for (x, y, u, v) in [(-0.3, 0.0, 0.0, 1.0), (0.3, 0.0, 1.0, 1.0), (0.3, 1.0, 1.0, 0.0), (-0.3, 1.0, 0.0, 0.0)] {
                pos.push([x * c, y, x * s]);
                uv.push([u, v]);
                nrm.push([s, 0.0, -c]);
            }
            idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(bevy::mesh::Indices::U32(idx))
    };
    // The flame's shape: a tongue rising from a wide base, hottest low in the middle.
    let flame_tex = {
        let (w, h) = (64u32, 128u32);
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for j in 0..h {
            for i in 0..w {
                let x = ((i as f32 + 0.5) / w as f32 * 2.0 - 1.0).abs();
                let up = 1.0 - (j as f32 + 0.5) / h as f32;
                let width = 0.8 * (up * 6.0).min(1.0).powf(0.4) * (1.0 - up).powf(0.75);
                let edge = 1.0 - ((x - width * 0.3) / (width * 0.7 + 1e-3)).clamp(0.0, 1.0);
                let a = (edge * edge * (1.0 - up).powf(0.6) * (up * 10.0).min(1.0)).clamp(0.0, 1.0);
                px.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
            }
        }
        images.add(Image::new(
            bevy::render::render_resource::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            bevy::render::render_resource::TextureDimension::D2,
            px,
            bevy::render::render_resource::TextureFormat::Rgba8Unorm,
            bevy::asset::RenderAssetUsages::RENDER_WORLD,
        ))
    };
    let _ = &mut rng;
    commands.insert_resource(WorldAssets {
        veg: mats.add(StandardMaterial { perceptual_roughness: 0.85, reflectance: 0.2, double_sided: true, cull_mode: None, ..default() }),
        stump: meshes.add(whole(&m::STUMP, |_| true)),
        stump_mat: mats.add(m::material(&m::STUMP.tex, &mut images, Color::WHITE)),
        bark_mat: mats.add(m::material(&m::FIR_BARK, &mut images, Color::WHITE)),
        needle_mat: mats.add(m::material(&m::FIR_TWIG, &mut images, Color::srgb(0.85, 0.9, 0.85))),
        fire_pit: meshes.add(whole(&m::FIRE_PIT, |_| true)),
        fire_pit_mat: mats.add(m::material(&m::FIRE_PIT.tex, &mut images, Color::WHITE)),
        wood_crate: meshes.add(whole(&m::WOOD_CRATE, |_| true)),
        wood_crate_mat: mats.add(m::material(&m::WOOD_CRATE.tex, &mut images, Color::WHITE)),
        mil_crate: meshes.add(whole(&m::MILITARY_CRATE, |n| n.ends_with("_a"))),
        mil_crate_mat: mats.add(m::material(&m::MILITARY_CRATE.tex, &mut images, Color::WHITE)),
        stone_mat: mats.add(crate::textures::detail_material(&crate::textures::ROCK, &mut images, 0.14)),
        rock_mat: mats.add(crate::textures::detail_material(&crate::textures::ROCK, &mut images, 1.0)),
        log_mat: mats.add(StandardMaterial { perceptual_roughness: 0.9, ..default() }),
        flame_mat: mats.add(StandardMaterial {
            unlit: true,
            base_color: Color::LinearRgba(LinearRgba::rgb(2.4, 0.95, 0.26)),
            base_color_texture: Some(flame_tex),
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        flame: meshes.add(flame),
        pebble: meshes.add(Sphere::new(0.13).mesh().ico(1).unwrap()),
        log: meshes.add(log.build_smooth(0.0)),
        crate_mat: mats.add(StandardMaterial { base_color: Color::srgb(0.19, 0.22, 0.13), perceptual_roughness: 0.75, ..default() }),
        metal_mat: mats.add(StandardMaterial { base_color: Color::srgb(0.08, 0.08, 0.085), metallic: 0.85, perceptual_roughness: 0.45, ..default() }),
        cloth_mat: mats.add(StandardMaterial { base_color: Color::srgb(0.24, 0.25, 0.18), perceptual_roughness: 0.95, double_sided: true, cull_mode: None, ..default() }),
    });
}

pub fn ok_spot(t: &Terrain, x: f32, z: f32, max_slope: f32) -> bool {
    t.in_play_area(x, z) && t.height(x, z) > t.water_at(x, z) + 0.4 && t.normal(x, z).y > max_slope && !crate::street::in_street(x, z, 2.5) && crate::street::track_dist(x, z) > 1.6 && !crate::village::in_cottage(x, z, crate::street::DEPTH) && crate::village::path_dist(x, z) > 2.6
}

#[allow(clippy::too_many_arguments)]
fn populate(
    mut commands: Commands,
    terrain: Res<Terrain>,
    assets: Res<WorldAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut colliders: ResMut<Colliders>,
    mut camps: ResMut<Camps>,
    mut world_rng: ResMut<WorldRng>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut rng = StdRng::seed_from_u64(42);
    use crate::models as m;
    let firs: Vec<(Handle<Mesh>, Handle<Mesh>)> = (0..10)
        .map(|_| {
            let h = rng.random_range(12.0..24.0);
            let t = crate::trees::fir(&mut rng, h);
            (meshes.add(t.bark), meshes.add(t.needles))
        })
        .collect();
    // Scanned mossy rocks, normalised to about 1 m radius so the old collider sizes still fit.
    let rocks: Vec<Handle<Mesh>> = m::parts(&m::ROCK_MOSS_1, |_| true)
        .into_iter()
        .chain(m::parts(&m::ROCK_MOSS_2, |_| true))
        .map(|(_, mesh)| meshes.add(normalise_rock(mesh)))
        .collect();
    let grass_parts = m::parts(&m::GRASS, |n| n.contains("LOD0"));
    // Light clumps only (some scans are 4,000+ triangles), for the streamed grass field.
    let grass: Vec<Mesh> = grass_parts.iter().filter(|(n, g)| !n.contains("large") && g.indices().map_or(0, |i| i.len()) < 4500).map(|(_, g)| g.clone()).collect();
    let tall_grass: Vec<Handle<Mesh>> = grass_parts.iter().filter(|(n, _)| n.contains("large") || n.contains("tall")).map(|(_, g)| meshes.add(g.clone())).collect();
    let ferns: Vec<Handle<Mesh>> = m::parts(&m::FERN, |_| true).into_iter().map(|(_, f)| meshes.add(f)).collect();
    let branches: Vec<Handle<Mesh>> = m::parts(&m::BRANCHES, |_| true).into_iter().map(|(_, b)| meshes.add(b)).collect();
    let dead_log = meshes.add(m::whole(&m::DEAD_TRUNK, |_| true));
    let mut mats_for = |src: &m::ModelSrc, tint: Color| mats.add(m::material(&src.tex, &mut images, tint));
    let rock_mat = mats_for(&m::ROCK_MOSS_1, Color::WHITE);
    let rock2_mat = mats_for(&m::ROCK_MOSS_2, Color::WHITE);
    // Ore: the same rocks, rust-stained.
    let ore_mat = mats_for(&m::ROCK_MOSS_2, Color::srgb(1.0, 0.62, 0.45));
    let grass_mat = mats_for(&m::GRASS, Color::LinearRgba(LinearRgba::rgb(2.6, 2.7, 2.0)));
    let fern_mat = mats_for(&m::FERN, Color::WHITE);
    let branch_mat = mats_for(&m::BRANCHES, Color::WHITE);
    let log_mat = mats_for(&m::DEAD_TRUNK, Color::WHITE);
    let n_set1 = 6;

    // Scav camps first so the forest leaves them clearings.
    let camp_spots = [Vec2::new(-95.0, 70.0), Vec2::new(112.0, 92.0), Vec2::new(-70.0, -112.0)];
    for c in camp_spots {
        camps.0.push(Vec3::new(c.x, terrain.height(c.x, c.y), c.y));
    }
    let clear = |x: f32, z: f32| {
        Vec2::new(x, z).length() > 16.0
            && camp_spots.iter().all(|c| c.distance(Vec2::new(x, z)) > 14.0)
            && crate::story::PEOPLE.iter().all(|p| Vec2::new(x, z).distance(p.at) > 13.0)
            && Vec2::new(x, z).distance(LAKE) > 34.0
            && !crate::street::in_street(x, z, 7.0)
            && crate::street::track_dist(x, z) > 3.5
            && !crate::village::in_village(x, z, 6.0)
            && crate::village::path_dist(x, z) > 3.5
    };

    // Forest. HOLDOUT_LITE thins the world for quick test renders in a software renderer.
    let lite = std::env::var("HOLDOUT_LITE").is_ok();
    let mut placed = 0;
    for _ in 0..16000 {
        if placed > if lite { 300 } else { 2600 } {
            break;
        }
        let x = rng.random_range(-190.0..190.0);
        let z = rng.random_range(-190.0..190.0);
        let f = terrain.forest(x, z);
        if rng.random::<f32>() > f * 0.95 + 0.04 || !clear(x, z) || !ok_spot(&terrain, x, z, 0.72) {
            continue;
        }
        let (bark, needles) = firs[rng.random_range(0..firs.len())].clone();
        let s = rng.random_range(0.8..1.2);
        let y = terrain.height(x, z) - 0.15;
        let e = commands.spawn((
            Mesh3d(bark),
            MeshMaterial3d(assets.bark_mat.clone()),
            Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(rng.random_range(0.0..6.28))).with_scale(Vec3::splat(s)),
            TreeLook { needles: needles.clone() },
            children![(Mesh3d(needles), MeshMaterial3d(assets.needle_mat.clone()), Transform::IDENTITY)],
        )).id();
        let col = Collider { entity: e, pos: Vec3::new(x, y, z), shape: Shape::Cyl { r: 0.36 * s, h: 14.0 * s }, kind: ColKind::Tree, solid: true };
        colliders.add(col);
        commands.entity(e).insert(ResourceNode { kind: NodeKind::Tree, hp: 100.0, max: 100.0, respawn: 0.0, collider: col });
        placed += 1;
    }

    // Boulders and ore.
    for i in 0..420 {
        let ore = i % 6 == 0;
        let x = rng.random_range(-188.0..188.0);
        let z = rng.random_range(-188.0..188.0);
        if !clear(x, z) || !ok_spot(&terrain, x, z, 0.6) {
            continue;
        }
        if ore && Vec2::new(x, z).length() < 50.0 {
            continue;
        }
        let s = if ore { rng.random_range(0.9..1.4) } else { rng.random_range(0.5..2.6) };
        let k = rng.random_range(0..rocks.len());
        let mat = if ore { ore_mat.clone() } else if k < n_set1 { rock_mat.clone() } else { rock2_mat.clone() };
        let y = terrain.height(x, z) - 0.1 * s;
        let e = commands.spawn((
            Mesh3d(rocks[k].clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(rng.random_range(0.0..6.28))).with_scale(Vec3::splat(s)),
        )).id();
        let col = Collider { entity: e, pos: Vec3::new(x, y - 0.3, z), shape: Shape::Cyl { r: 1.05 * s, h: 0.95 * s + 0.3 }, kind: if ore { ColKind::Ore } else { ColKind::Rock }, solid: true };
        colliders.add(col);
        let hp = if ore { 120.0 } else { 80.0 + 40.0 * s };
        commands.entity(e).insert(ResourceNode { kind: if ore { NodeKind::Ore } else { NodeKind::Rock }, hp, max: hp, respawn: 0.0, collider: col });
    }

    // Fallen logs.
    for _ in 0..70 {
        let x = rng.random_range(-185.0..185.0);
        let z = rng.random_range(-185.0..185.0);
        if terrain.forest(x, z) < 0.4 || !clear(x, z) || !ok_spot(&terrain, x, z, 0.85) {
            continue;
        }
        // The scanned trunk is 3 m long and 0.3 m thick.
        let k = rng.random_range(1.3..2.6);
        let (len, r) = (3.05 * k, 0.15 * k);
        let yaw = rng.random_range(0.0..6.28);
        let y = terrain.height(x, z) - 0.04 * k;
        let e = commands.spawn((
            Mesh3d(dead_log.clone()),
            MeshMaterial3d(log_mat.clone()),
            Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(k)),
            vis_range(160.0),
        )).id();
        colliders.add(Collider { entity: e, pos: Vec3::new(x, y, z), shape: Shape::Box { half: Vec3::new(len * 0.5, r, r), yaw }, kind: ColKind::Prop, solid: true });
    }

    // Undergrowth: ferns under the trees, grass tufts in the open, dead branches on the floor.
    for _ in 0..if lite { 2000 } else { 40000 } {
        let x = rng.random_range(-190.0..190.0);
        let z = rng.random_range(-190.0..190.0);
        if !ok_spot(&terrain, x, z, 0.8) {
            continue;
        }
        let f = terrain.forest(x, z);
        let roll = rng.random::<f32>();
        let (mesh, mat, s, range) = if roll < f * 0.22 {
            (ferns[rng.random_range(0..ferns.len())].clone(), fern_mat.clone(), rng.random_range(1.1..2.0), 85.0)
        } else if roll < f * 0.22 + f * 0.04 {
            (branches[rng.random_range(0..branches.len())].clone(), branch_mat.clone(), rng.random_range(1.0..1.8), 55.0)
        } else {
            continue;
        };
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_xyz(x, terrain.height(x, z) - 0.03, z).with_rotation(Quat::from_rotation_y(rng.random_range(0.0..6.28))).with_scale(Vec3::splat(s)),
            NotShadowCaster,
            vis_range(range),
        ));
    }
    commands.insert_resource(crate::grass::GrassField::new(grass, grass_mat.clone()));

    // Old stumps.
    for _ in 0..90 {
        let x = rng.random_range(-185.0..185.0);
        let z = rng.random_range(-185.0..185.0);
        if terrain.forest(x, z) < 0.3 || !clear(x, z) || !ok_spot(&terrain, x, z, 0.7) {
            continue;
        }
        let s = rng.random_range(0.4..0.7);
        commands.spawn((
            Mesh3d(assets.stump.clone()),
            MeshMaterial3d(assets.stump_mat.clone()),
            Transform::from_xyz(x, terrain.height(x, z) - 0.06, z).with_rotation(Quat::from_rotation_y(rng.random_range(0.0..6.28))).with_scale(Vec3::splat(s)),
            vis_range(130.0),
        ));
    }

    // Harvestable fibre plants, more common near water and in meadows.
    for _ in 0..1600 {
        let x = rng.random_range(-185.0..185.0);
        let z = rng.random_range(-185.0..185.0);
        let near_lake = Vec2::new(x, z).distance(LAKE) < 55.0;
        if !ok_spot(&terrain, x, z, 0.85) || (!near_lake && rng.random::<f32>() < 0.8) {
            continue;
        }
        commands.spawn((
            Mesh3d(tall_grass[rng.random_range(0..tall_grass.len())].clone()),
            MeshMaterial3d(grass_mat.clone()),
            Transform::from_xyz(x, terrain.height(x, z) - 0.05, z).with_rotation(Quat::from_rotation_y(rng.random_range(0.0..6.28))).with_scale(Vec3::splat(rng.random_range(4.0..5.5))),
            vis_range(95.0),
            NotShadowCaster,
            FiberPlant { respawn: 0.0 },
            Interactable { kind: Interact::Fiber, label: "Gather plant fiber".into(), radius: 0.7 },
        ));
    }

    // Scav camps: tent, fire, crates.
    for (i, c) in camp_spots.iter().enumerate() {
        let base = Vec3::new(c.x, terrain.height(c.x, c.y), c.y);
        spawn_campfire(&mut commands, &assets, base + Vec3::new(0.0, 0.0, 0.0), true);
        spawn_tent(&mut commands, &assets, &mut meshes, &terrain, base + Vec3::new(-4.5, 0.0, 2.5), 0.4 + i as f32);
        for k in 0..2 {
            let p = base + Vec3::new(3.0 + k as f32 * 1.4, 0.0, -2.5 + k as f32 * 0.6);
            spawn_crate(&mut commands, &assets, &mut meshes, &mut colliders, &terrain, p, LootTable::Military, &mut world_rng.0);
        }
    }
    // Civilian stashes scattered around.
    let mut stashes = 0;
    while stashes < 18 {
        let x = rng.random_range(-175.0..175.0);
        let z = rng.random_range(-175.0..175.0);
        if !clear(x, z) || !ok_spot(&terrain, x, z, 0.85) {
            continue;
        }
        let table = if rng.random::<f32>() < 0.2 { LootTable::Military } else { LootTable::Civilian };
        spawn_crate(&mut commands, &assets, &mut meshes, &mut colliders, &terrain, Vec3::new(x, 0.0, z), table, &mut world_rng.0);
        stashes += 1;
    }
    // A starter stash right by the spawn so the first minutes have something to find.
    spawn_crate(&mut commands, &assets, &mut meshes, &mut colliders, &terrain, Vec3::new(6.0, 0.0, -9.0), LootTable::Civilian, &mut world_rng.0);
}

/// A good bed of embers and flame lights up a clearing; 2,500 lm only lit the fire pit itself.
pub const CAMPFIRE_LUMENS: f32 = 9_000.0;

pub fn spawn_campfire(commands: &mut Commands, assets: &WorldAssets, base: Vec3, lit: bool) -> Entity {
    let root = commands.spawn((Transform::from_translation(base), Visibility::default(), Name::new("Campfire"))).id();
    commands.entity(root).with_children(|p| {
        p.spawn((Mesh3d(assets.fire_pit.clone()), MeshMaterial3d(assets.fire_pit_mat.clone()), Transform::from_xyz(0.0, -0.08, 0.0).with_scale(Vec3::splat(0.85))));
        for i in 0..3 {
            let a = i as f32 / 3.0 * std::f32::consts::TAU;
            p.spawn((
                Mesh3d(assets.log.clone()),
                MeshMaterial3d(assets.bark_mat.clone()),
                Transform::from_xyz(a.cos() * 0.25, 0.12, a.sin() * 0.25)
                    .with_rotation(Quat::from_rotation_y(-a) * Quat::from_rotation_z(1.25))
                    .with_scale(Vec3::new(0.16, 0.75, 0.16)),
            ));
        }
    });
    if lit {
        let light = commands.spawn((
            PointLight { color: Color::srgb(1.0, 0.62, 0.3), intensity: CAMPFIRE_LUMENS, range: 28.0, shadow_maps_enabled: false, ..default() },
            crate::rtx::FireLight,
            Transform::from_translation(base + Vec3::Y * 0.7),
        )).id();
        commands.entity(root).with_children(|p| {
            p.spawn((
                Mesh3d(assets.flame.clone()),
                MeshMaterial3d(assets.flame_mat.clone()),
                Transform::from_xyz(0.0, 0.1, 0.0),
                NotShadowCaster,
                NotShadowReceiver,
                Flame { light: Some(light), seed: base.x * 0.37 },
            ));
            p.spawn((
                Mesh3d(assets.flame.clone()),
                MeshMaterial3d(assets.flame_mat.clone()),
                Transform::from_xyz(0.08, 0.08, -0.05).with_scale(Vec3::splat(0.6)),
                NotShadowCaster,
                NotShadowReceiver,
                Flame { light: None, seed: base.z * 0.71 },
            ));
        });
    }
    root
}

pub fn spawn_tent(commands: &mut Commands, assets: &WorldAssets, meshes: &mut Assets<Mesh>, terrain: &Terrain, at: Vec3, yaw: f32) {
    let mut mb = MeshBuilder::default();
    let c = [1.0, 1.0, 1.0, 1.0];
    let (w, h, l) = (1.4, 1.5, 2.6);
    let a = mb.vert(Vec3::new(-w, 0.0, -l), c);
    let b = mb.vert(Vec3::new(0.0, h, -l), c);
    let d = mb.vert(Vec3::new(w, 0.0, -l), c);
    let a2 = mb.vert(Vec3::new(-w, 0.0, l), c);
    let b2 = mb.vert(Vec3::new(0.0, h, l), c);
    let d2 = mb.vert(Vec3::new(w, 0.0, l), c);
    mb.quad(a, a2, b2, b);
    mb.quad(b, b2, d2, d);
    mb.tri(a, b, d);
    let y = terrain.height(at.x, at.z);
    commands.spawn((
        Mesh3d(meshes.add(mb.build_flat())),
        MeshMaterial3d(assets.cloth_mat.clone()),
        Transform::from_xyz(at.x, y, at.z).with_rotation(Quat::from_rotation_y(yaw)),
    ));
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_crate(commands: &mut Commands, assets: &WorldAssets, meshes: &mut Assets<Mesh>, colliders: &mut Colliders, terrain: &Terrain, at: Vec3, table: LootTable, rng: &mut StdRng) {
    let y = terrain.height(at.x, at.z);
    let yaw = rng.random_range(0.0..6.28);
    let (name, w, h, size) = match table {
        LootTable::Military => ("Weapon crate", 6, 4, Vec3::new(1.2, 0.55, 0.62)),
        _ => ("Supply crate", 4, 3, Vec3::new(0.82, 0.35, 0.42)),
    };
    let e = commands.spawn((
        Transform::from_xyz(at.x, y, at.z).with_rotation(Quat::from_rotation_y(yaw)),
        Visibility::default(),
        LootBox::filled(name, w, h, roll_loot(table, rng)),
        Interactable { kind: Interact::Loot, label: format!("Search {}", name.to_lowercase()), radius: 0.9 },
        Name::new(name),
    )).id();
    // Scanned crates: an old ammo crate scaled up for weapons, a plain wooden box for supplies.
    let (mesh, mat, scale) = match table {
        LootTable::Military => (assets.mil_crate.clone(), assets.mil_crate_mat.clone(), Vec3::new(1.5, 1.75, 1.4)),
        _ => (assets.wood_crate.clone(), assets.wood_crate_mat.clone(), Vec3::ONE),
    };
    commands.entity(e).with_children(|p| {
        p.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_scale(scale)));
    });
    let _ = meshes;
    colliders.add(Collider { entity: e, pos: Vec3::new(at.x, y + size.y * 0.5, at.z), shape: Shape::Box { half: size * 0.5, yaw }, kind: ColKind::Prop, solid: true });
}

fn regrow_nodes(
    mut commands: Commands,
    time: Res<Time>,
    mut colliders: ResMut<Colliders>,
    mut nodes: Query<(Entity, &mut ResourceNode, &mut Visibility), With<Depleted>>,
    stumps: Query<(Entity, &Stump)>,
    player: Query<&Transform, With<crate::player::Player>>,
) {
    let ppos = player.single().map(|t| t.translation).unwrap_or(Vec3::splat(9999.0));
    for (e, mut node, mut vis) in &mut nodes {
        node.respawn -= time.delta_secs();
        if node.respawn > 0.0 || ppos.xz().distance(node.collider.pos.xz()) < 25.0 {
            continue;
        }
        node.hp = node.max;
        *vis = Visibility::Inherited;
        colliders.add(node.collider);
        commands.entity(e).remove::<Depleted>();
        for (s, stump) in &stumps {
            if stump.0 == e {
                commands.entity(s).despawn();
            }
        }
    }
}

fn animate_falling(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Falling, &mut Transform)>) {
    for (e, mut f, mut t) in &mut q {
        f.t += time.delta_secs();
        let k = (f.t / 2.2).min(1.0);
        let angle = k * k * 1.45;
        t.rotation = Quat::from_axis_angle(f.axis, angle) * f.start;
        if f.t > 4.0 {
            t.translation.y -= time.delta_secs() * 1.5;
        }
        if f.t > 6.0 {
            commands.entity(e).despawn();
        }
    }
}

fn flicker_flames(time: Res<Time>, mut flames: Query<(&Flame, &mut Transform)>, mut lights: Query<&mut PointLight>) {
    let t = time.elapsed_secs();
    for (f, mut tr) in &mut flames {
        let k = 1.0 + (t * 9.0 + f.seed).sin() * 0.12 + (t * 23.0 + f.seed * 3.0).sin() * 0.07;
        tr.scale = Vec3::new(1.0 / k.sqrt(), k, 1.0 / k.sqrt()) * if f.light.is_some() { 1.0 } else { 0.6 };
        if let Some(l) = f.light.and_then(|e| lights.get_mut(e).ok()) {
            let mut l = l;
            l.intensity = CAMPFIRE_LUMENS * (0.85 + 0.15 * k);
        }
    }
}

fn regrow_fiber(time: Res<Time>, mut q: Query<(&mut FiberPlant, &mut Visibility)>) {
    for (mut f, mut vis) in &mut q {
        if f.respawn > 0.0 {
            f.respawn -= time.delta_secs();
            if f.respawn <= 0.0 {
                *vis = Visibility::Inherited;
            }
        }
    }
}

/// Called by the weapons system when a tool lands on a node. Returns what was gathered.
pub fn harvest_hit(
    commands: &mut Commands,
    colliders: &mut Colliders,
    e: Entity,
    node: &mut ResourceNode,
    tr: &Transform,
    mesh: &Mesh3d,
    look: Option<&TreeLook>,
    from: Vec3,
    tool: crate::items::ItemId,
    assets: &WorldAssets,
    rng: &mut StdRng,
) -> Result<Vec<(crate::items::ItemId, u16)>, &'static str> {
    use crate::items::ItemId::*;
    let (dmg, yields): (f32, Vec<(crate::items::ItemId, u16)>) = match (node.kind, tool) {
        (NodeKind::Tree, Hatchet) => (20.0, vec![(Wood, rng.random_range(5..9))]),
        (NodeKind::Tree, Pickaxe) => (8.0, vec![(Wood, rng.random_range(1..3))]),
        (NodeKind::Rock, Pickaxe) => (20.0, vec![(Stone, rng.random_range(5..9))]),
        (NodeKind::Ore, Pickaxe) => (20.0, vec![(IronOre, rng.random_range(2..4)), (Stone, 1)]),
        (NodeKind::Rock | NodeKind::Ore, Hatchet) => return Err("You need a pickaxe for rock"),
        _ => return Err(""),
    };
    node.hp -= dmg;
    if node.hp <= 0.0 {
        node.respawn = 300.0;
        colliders.remove_entity(e);
        commands.entity(e).insert((Depleted, Visibility::Hidden));
        if node.kind == NodeKind::Tree {
            let away = (tr.translation - from).with_y(0.0).normalize_or(Vec3::X);
            let axis = Vec3::Y.cross(away).normalize_or(Vec3::Z);
            let falling = commands.spawn((Mesh3d(mesh.0.clone()), MeshMaterial3d(assets.bark_mat.clone()), *tr, Falling { t: 0.0, axis, start: tr.rotation })).id();
            if let Some(look) = look {
                commands.entity(falling).with_child((Mesh3d(look.needles.clone()), MeshMaterial3d(assets.needle_mat.clone()), Transform::IDENTITY));
            }
            commands.spawn((
                Mesh3d(assets.stump.clone()),
                MeshMaterial3d(assets.stump_mat.clone()),
                Transform::from_translation(tr.translation + Vec3::Y * 0.08).with_rotation(tr.rotation).with_scale(Vec3::splat(0.5 * tr.scale.x)),
                Stump(e),
            ));
        }
    }
    Ok(yields)
}

/// Pick a fibre plant: returns the amount gathered.
pub fn pick_fiber(plant: &mut FiberPlant, vis: &mut Visibility, rng: &mut StdRng, notify: &mut MessageWriter<Notify>) -> u16 {
    if plant.respawn > 0.0 {
        return 0;
    }
    plant.respawn = 240.0;
    *vis = Visibility::Hidden;
    let n = rng.random_range(3..6);
    notify.write(Notify(format!("+{n} plant fiber")));
    n
}

/// Scale a scanned rock so its footprint is about 2 m across (the size the colliders expect)
/// and drop it so a little of it is buried.
fn normalise_rock(mesh: Mesh) -> Mesh {
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return mesh };
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for v in p {
        lo = lo.min(Vec3::from(*v));
        hi = hi.max(Vec3::from(*v));
    }
    let half = ((hi.x - lo.x).max(hi.z - lo.z) * 0.5).max(0.01);
    let k = 1.05 / half;
    let centre = Vec3::new((lo.x + hi.x) * 0.5, lo.y + (hi.y - lo.y) * 0.12, (lo.z + hi.z) * 0.5);
    mesh.translated_by(-centre).scaled_by(Vec3::splat(k))
}
