//! What's put down by hand in the middle of the map (the camps and stashes), and cutting down,
//! breaking up and regrowing what land.rs plants.

use crate::{
    Interact, Interactable, Notify, WorldRng,
    items::{LootBox, LootTable, roll_loot},
    physics::{ColKind, Collider, Colliders, Shape},
    procgen::{MeshBuilder, lin},
    models as m,
    terrain::Terrain,
};
use bevy::prelude::*;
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

/// What a tree is made of. Its node only stands there; land.rs draws it when you're near.
#[derive(Component, Clone)]
pub struct TreeLook {
    pub bark: Handle<Mesh>,
    pub needles: Handle<Mesh>,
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
    /// Next to a campfire's.
    pub power: f32,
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
    /// An old field radio, and how high the wooden crate it stands on is.
    pub radio: Handle<Mesh>,
    pub radio_mat: Handle<StandardMaterial>,
    pub wood_crate_top: f32,
    pub stone_mat: Handle<StandardMaterial>,
    /// Boulders and ore: a scanned rock surface under the meshes' vertex colours.
    pub rock_mat: Handle<StandardMaterial>,
    pub log_mat: Handle<StandardMaterial>,
    pub fire: crate::fire::FireParts,
    pub rope_mat: Handle<crate::scans::WireMaterial>,
    pub bedroll_mat: Handle<StandardMaterial>,
    pub pebble: Handle<Mesh>,
    pub log: Handle<Mesh>,
    /// A fallen trunk to sit on, 3 m long.
    pub trunk: Handle<Mesh>,
    pub trunk_mat: Handle<StandardMaterial>,
    pub crate_mat: Handle<StandardMaterial>,
    pub metal_mat: Handle<StandardMaterial>,
    pub cloth_mat: Handle<StandardMaterial>,
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Camps>()
            .add_systems(Startup, (init_assets, populate, crate::land::break_ground, crate::street::spawn_street).chain().in_set(crate::StartupSet::World))
            .add_systems(Update, (regrow_nodes, animate_falling, regrow_fiber, crate::street::interior_light));
    }
}

fn init_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut fires: ResMut<Assets<crate::fire::FireMaterial>>, mut wires: ResMut<Assets<crate::scans::WireMaterial>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let mut rng = StdRng::seed_from_u64(5);
    use m::whole;
    let mut log = MeshBuilder::default();
    log.trunk(Vec3::ZERO, 1.0, 0.5, 0.5, 8, 1, &mut |_, _| lin(0.24, 0.17, 0.11), Vec3::ZERO);
    let _ = &mut rng;
    commands.insert_resource(WorldAssets {
        fire: crate::fire::FireParts::new(&mut meshes, &mut fires),
        rope_mat: wires.add(crate::scans::rope_material(0.004)),
        bedroll_mat: mats.add(StandardMaterial { base_color: Color::srgb(0.30, 0.17, 0.12), perceptual_roughness: 0.95, reflectance: 0.15, ..default() }),
        veg: mats.add(StandardMaterial { perceptual_roughness: 0.85, reflectance: 0.2, double_sided: true, cull_mode: None, ..default() }),
        stump: meshes.add(whole(&m::STUMP, |_| true)),
        stump_mat: mats.add(m::material(&m::STUMP.tex, &mut images, Color::WHITE)),
        bark_mat: mats.add(m::material(&m::FIR_BARK, &mut images, Color::WHITE)),
        needle_mat: mats.add(m::material(&m::FIR_TWIG, &mut images, Color::srgb(0.85, 0.9, 0.85))),
        fire_pit: meshes.add(whole(&m::FIRE_PIT, |_| true)),
        fire_pit_mat: mats.add(m::material(&m::FIRE_PIT.tex, &mut images, Color::WHITE)),
        wood_crate_top: whole(&m::WOOD_CRATE, |_| true).attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).map_or(0.6, |p| p.iter().fold(0.0, |y, v| v[1].max(y))),
        wood_crate: meshes.add(whole(&m::WOOD_CRATE, |_| true)),
        radio: meshes.add(whole(&m::RADIO_SET, |n| n == "vintage_radio_transceiver" || n == "vintage_radio_transceiver_dial")),
        radio_mat: mats.add(m::material(&m::RADIO_SET.tex, &mut images, Color::WHITE)),
        wood_crate_mat: mats.add(m::material(&m::WOOD_CRATE.tex, &mut images, Color::WHITE)),
        mil_crate: meshes.add(whole(&m::MILITARY_CRATE, |n| n.ends_with("_a"))),
        mil_crate_mat: mats.add(m::material(&m::MILITARY_CRATE.tex, &mut images, Color::WHITE)),
        stone_mat: mats.add(crate::textures::detail_material(&crate::textures::ROCK, crate::textures::ROCK_AVERAGE, &mut images, 0.14)),
        rock_mat: mats.add(crate::textures::detail_material(&crate::textures::ROCK, crate::textures::ROCK_AVERAGE, &mut images, 1.0)),
        log_mat: mats.add(StandardMaterial { perceptual_roughness: 0.9, ..default() }),
        pebble: meshes.add(Sphere::new(0.13).mesh().ico(1).unwrap()),
        log: meshes.add(log.build_smooth(0.0)),
        trunk: meshes.add(m::whole_as(&m::DEAD_TRUNK, m::Detail::Far, |_| true)),
        trunk_mat: mats.add(m::material(&m::DEAD_TRUNK.tex, &mut images, Color::WHITE)),
        crate_mat: mats.add(StandardMaterial { base_color: Color::srgb(0.19, 0.22, 0.13), perceptual_roughness: 0.75, ..default() }),
        metal_mat: mats.add(StandardMaterial { base_color: Color::srgb(0.08, 0.08, 0.085), metallic: 0.85, perceptual_roughness: 0.45, ..default() }),
        cloth_mat: mats.add(StandardMaterial { base_color: Color::srgb(0.24, 0.25, 0.18), perceptual_roughness: 0.95, double_sided: true, cull_mode: None, ..default() }),
    });
}

pub fn ok_spot(t: &Terrain, x: f32, z: f32, max_slope: f32) -> bool {
    t.in_play_area(x, z) && crate::region::REGION.free(Vec2::new(x, z), 0.8) && t.height(x, z) > t.water_at(x, z) + 0.4 && t.normal(x, z).y > max_slope && !crate::street::in_street(x, z, 2.5) && !crate::shelter::near(x, z, 0.35) && crate::street::track_dist(x, z) > 1.6 && !crate::village::in_cottage(x, z, crate::street::DEPTH) && crate::village::path_dist(x, z) > 2.6
}

/// The scanned weeds that stand up out of the grass (grass.rs). Light ones only: some of the scans
/// are over 4,000 triangles.
pub fn weed_clumps() -> Vec<Mesh> {
    m::parts(&m::GRASS, |n| n.contains("LOD0")).into_iter().filter(|(n, g)| !n.contains("large") && g.indices().map_or(0, |i| i.len()) < 4500).map(|(_, g)| g).collect()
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
    let grass = weed_clumps();
    let grass_mat = mats.add(m::material(&m::GRASS.tex, &mut images, Color::LinearRgba(LinearRgba::rgb(2.6, 2.7, 2.0))));
    commands.insert_resource(crate::grass::Weeds::new(grass, grass_mat));

    // Scav camps first so the forest leaves them clearings.
    let camp_spots = [Vec2::new(-95.0, 70.0), Vec2::new(112.0, 92.0), Vec2::new(-70.0, -112.0)];
    for c in camp_spots {
        camps.0.push(Vec3::new(c.x, terrain.height(c.x, c.y), c.y));
    }
    let clear = |x: f32, z: f32| {
        Vec2::new(x, z).length() > 16.0
            && camp_spots.iter().all(|c| c.distance(Vec2::new(x, z)) > 14.0)
            && crate::story::PEOPLE.iter().all(|p| Vec2::new(x, z).distance(p.at) > 13.0)
            && !crate::street::in_street(x, z, 7.0)
            && crate::street::track_dist(x, z) > 3.5
            && !crate::village::in_village(x, z, 6.0)
            && crate::village::path_dist(x, z) > 3.5
    };

    // Scav camps: tent, fire, crates.
    for (i, c) in camp_spots.iter().enumerate() {
        let base = Vec3::new(c.x, terrain.height(c.x, c.y), c.y);
        spawn_campfire(&mut commands, &assets, base + Vec3::new(0.0, 0.0, 0.0), true);
        // Its door towards the fire, give or take.
        crate::camp::spawn_tent(&mut commands, &assets, &mut meshes, &terrain, base + Vec3::new(-4.5, 0.0, 2.5), -1.07 + (i as f32 * 2.4).sin() * 0.35);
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
        crate::fire::burn(commands, &assets.fire, root, base, 1.0);
    }
    root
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
            if let Some(look) = look {
                commands.spawn((*tr, Visibility::default(), Falling { t: 0.0, axis, start: tr.rotation })).with_children(|c| {
                    c.spawn((Mesh3d(look.bark.clone()), MeshMaterial3d(assets.bark_mat.clone()), Transform::IDENTITY));
                    c.spawn((Mesh3d(look.needles.clone()), MeshMaterial3d(assets.needle_mat.clone()), Transform::IDENTITY));
                });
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
pub fn normalise_rock(mesh: Mesh) -> Mesh {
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
