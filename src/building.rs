//! Base building: grid-snapped foundations, walls, doorways, windows, floors and doors,
//! plus free-placed deployables (campfire, storage, workbench, sleeping bag).

use crate::{
    Interact, Interactable, Notify, UiMode,
    items::{Inventory, Item, ItemId, LootBox},
    physics::{ColKind, Collider, Colliders, Shape},
    player::{DoorToggle, Player, PlayerCamera},
    terrain::Terrain,
    world::{WorldAssets, spawn_campfire},
};
use bevy::{
    asset::RenderAssetUsages,
    input::mouse::AccumulatedMouseScroll,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;

pub const CELL: f32 = 3.0;
pub const WALL_H: f32 = 2.8;
const WALL_T: f32 = 0.2;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Piece {
    Foundation,
    Wall,
    Doorway,
    Window,
    Floor,
    Door,
    Campfire,
    Storage,
    Workbench,
    SleepingBag,
}

pub const PIECES: [Piece; 10] = [Piece::Foundation, Piece::Wall, Piece::Doorway, Piece::Window, Piece::Floor, Piece::Door, Piece::Campfire, Piece::Storage, Piece::Workbench, Piece::SleepingBag];

impl Piece {
    pub fn name(self) -> &'static str {
        match self {
            Piece::Foundation => "Foundation",
            Piece::Wall => "Wall",
            Piece::Doorway => "Doorway",
            Piece::Window => "Window wall",
            Piece::Floor => "Floor / roof",
            Piece::Door => "Door",
            Piece::Campfire => "Campfire",
            Piece::Storage => "Storage box",
            Piece::Workbench => "Workbench",
            Piece::SleepingBag => "Sleeping bag",
        }
    }
    pub fn cost(self) -> &'static [(ItemId, u16)] {
        use ItemId::*;
        match self {
            // Kept low enough that one tree and one rock make a foundation: building is the
            // heart of the game, not a grind before it.
            Piece::Foundation => &[(Wood, 20), (Stone, 10)],
            Piece::Wall | Piece::Doorway | Piece::Window => &[(Wood, 15)],
            Piece::Floor => &[(Wood, 15)],
            Piece::Door => &[(Wood, 12), (MetalParts, 2)],
            Piece::Campfire => &[(Wood, 8), (Stone, 5)],
            Piece::Storage => &[(Wood, 20)],
            Piece::Workbench => &[(Wood, 30), (Stone, 10), (MetalParts, 4)],
            Piece::SleepingBag => &[(Cloth, 6), (Fiber, 10)],
        }
    }
    fn hp(self) -> f32 {
        match self {
            Piece::Foundation => 1500.0,
            Piece::Wall | Piece::Doorway | Piece::Window => 600.0,
            Piece::Floor => 500.0,
            Piece::Door => 350.0,
            _ => 200.0,
        }
    }
    fn is_edge(self) -> bool {
        matches!(self, Piece::Wall | Piece::Doorway | Piece::Window | Piece::Door)
    }
    fn is_free(self) -> bool {
        matches!(self, Piece::Campfire | Piece::Storage | Piece::Workbench | Piece::SleepingBag)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Slot {
    Cell(i32, i32),
    Edge(i32, i32, u8),
    Roof(i32, i32),
    Door(i32, i32, u8),
    Free,
}

#[derive(Component)]
pub struct Structure {
    pub piece: Piece,
    pub hp: f32,
    pub slot: Slot,
    pub player_built: bool,
    /// Where and how it was placed, so it can be saved and rebuilt.
    pub plan: Plan,
}

#[derive(Component)]
pub struct DoorHinge {
    pub open: bool,
    pub angle: f32,
    pub base_yaw: f32,
}

#[derive(Component)]
pub struct DoorPanel(pub Entity);

#[derive(Component)]
pub struct Ghost;

#[derive(Resource, Default)]
pub struct BaseGrid {
    pub tops: HashMap<(i32, i32), f32>,
    pub slots: HashMap<Slot, Entity>,
}

#[derive(Resource, Default)]
pub struct BaseInfo {
    pub center: Option<Vec3>,
    pub pieces: usize,
}

#[derive(Message, Clone, Copy)]
pub struct StructureDamage {
    pub entity: Entity,
    pub amount: f32,
}

#[derive(Resource, Default)]
pub struct BuildState {
    pub active: bool,
    pub sel: usize,
    pub rot: u8,
    pub ghost: Option<(Entity, Piece)>,
    pub plan: Option<Plan>,
    pub reason: Option<&'static str>,
    /// Why the last click didn't place anything, shown in the build panel for a moment.
    pub fail: Option<(String, f32)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub piece: Piece,
    pub pos: Vec3,
    pub yaw: f32,
    pub depth: f32,
    pub slot: Slot,
}

#[derive(Resource)]
pub struct BuildAssets {
    planks: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
    dark_wood: Handle<StandardMaterial>,
    metal: Handle<StandardMaterial>,
    cloth: Handle<StandardMaterial>,
    ghost_ok: Handle<StandardMaterial>,
    ghost_bad: Handle<StandardMaterial>,
    ghost_short: Handle<StandardMaterial>,
    meshes: HashMap<&'static str, Handle<Mesh>>,
}

pub struct BuildingPlugin;

impl Plugin for BuildingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BaseGrid>()
            .init_resource::<BaseInfo>()
            .init_resource::<BuildState>()
            .add_message::<StructureDamage>()
            .add_systems(Startup, (setup_assets, spawn_cabin).chain().in_set(crate::StartupSet::Late))
            .add_systems(Update, (build_input, plan_placement, update_ghost, place).chain().run_if(crate::in_play))
            .add_systems(Update, (hide_ghost_outside_play, doors, apply_damage, update_base_info));
    }
}

/// A box whose UVs are in world units, so textures keep their scale on any size of piece.
pub fn box_mesh(size: Vec3, tex_m: f32) -> Mesh {
    let h = size * 0.5;
    let mut pos = Vec::new();
    let mut nrm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    let faces: [(Vec3, Vec3, Vec3, f32, f32); 6] = [
        (Vec3::X, Vec3::NEG_Z, Vec3::Y, size.z, size.y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y, size.z, size.y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z, size.x, size.z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z, size.x, size.z),
        (Vec3::Z, Vec3::X, Vec3::Y, size.x, size.y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y, size.x, size.y),
    ];
    for (n, u, v, w, hh) in faces {
        let c = n * h;
        let hu = u * (w * 0.5);
        let hv = v * (hh * 0.5);
        let base = pos.len() as u32;
        for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            pos.push((c + hu * su + hv * sv).to_array());
            nrm.push(n.to_array());
            uv.push([(su * 0.5 + 0.5) * w / tex_m, (1.0 - (sv * 0.5 + 0.5)) * hh / tex_m]);
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx));
    let _ = m.generate_tangents();
    m
}

fn setup_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let ghost = |c: Color, mats: &mut Assets<StandardMaterial>| mats.add(StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
    let mut m = HashMap::new();
    m.insert("wall", meshes.add(box_mesh(Vec3::new(CELL, WALL_H, WALL_T), 3.0)));
    m.insert("post", meshes.add(box_mesh(Vec3::new(0.9, WALL_H, WALL_T), 3.0)));
    m.insert("lintel", meshes.add(box_mesh(Vec3::new(1.2, 0.6, WALL_T), 3.0)));
    m.insert("sill", meshes.add(box_mesh(Vec3::new(1.2, 1.0, WALL_T), 3.0)));
    m.insert("floor", meshes.add(box_mesh(Vec3::new(CELL, 0.2, CELL), 3.0)));
    m.insert("unit", meshes.add(box_mesh(Vec3::ONE, 1.5)));
    m.insert("door", meshes.add(box_mesh(Vec3::new(1.16, 2.16, 0.07), 1.5)));
    m.insert("crate", meshes.add(box_mesh(Vec3::new(1.0, 0.55, 0.6), 1.5)));
    m.insert("lid", meshes.add(box_mesh(Vec3::new(1.04, 0.06, 0.64), 1.5)));
    m.insert("top", meshes.add(box_mesh(Vec3::new(1.7, 0.08, 0.8), 1.5)));
    m.insert("leg", meshes.add(Cuboid::new(0.08, 0.86, 0.08)));
    m.insert("vise", meshes.add(Cuboid::new(0.14, 0.14, 0.2)));
    m.insert("bag", meshes.add(Capsule3d::new(0.32, 1.4)));
    commands.insert_resource(BuildAssets {
        planks: mats.add(crate::textures::material(&crate::textures::PLANKS, &mut images, 1.0)),
        stone: mats.add(crate::textures::material(&crate::textures::STONE_WALL, &mut images, 1.0)),
        dark_wood: mats.add(StandardMaterial { base_color: Color::srgb(0.22, 0.15, 0.1), perceptual_roughness: 0.8, ..default() }),
        metal: mats.add(StandardMaterial { base_color: Color::srgb(0.1, 0.1, 0.11), metallic: 0.8, perceptual_roughness: 0.5, ..default() }),
        cloth: mats.add(StandardMaterial { base_color: Color::srgb(0.24, 0.27, 0.16), perceptual_roughness: 0.95, ..default() }),
        ghost_ok: ghost(Color::srgba(0.45, 0.85, 0.5, 0.35), &mut mats),
        ghost_bad: ghost(Color::srgba(0.95, 0.3, 0.25, 0.35), &mut mats),
        ghost_short: ghost(Color::srgba(0.95, 0.68, 0.2, 0.33), &mut mats),
        meshes: m,
    });
}

/// Mesh parts of a piece in its local space: (mesh, transform, material).
fn parts(a: &BuildAssets, piece: Piece, depth: f32) -> Vec<(Handle<Mesh>, Transform, Handle<StandardMaterial>)> {
    let mesh = |n: &str| a.meshes[n].clone();
    let at = |x: f32, y: f32, z: f32| Transform::from_xyz(x, y, z);
    match piece {
        Piece::Foundation => vec![(mesh("unit"), Transform::from_xyz(0.0, -depth * 0.5, 0.0).with_scale(Vec3::new(CELL, depth, CELL)), a.stone.clone())],
        Piece::Wall => vec![(mesh("wall"), at(0.0, WALL_H * 0.5, 0.0), a.planks.clone())],
        Piece::Doorway => vec![
            (mesh("post"), at(-1.05, WALL_H * 0.5, 0.0), a.planks.clone()),
            (mesh("post"), at(1.05, WALL_H * 0.5, 0.0), a.planks.clone()),
            (mesh("lintel"), at(0.0, 2.5, 0.0), a.planks.clone()),
        ],
        Piece::Window => vec![
            (mesh("post"), at(-1.05, WALL_H * 0.5, 0.0), a.planks.clone()),
            (mesh("post"), at(1.05, WALL_H * 0.5, 0.0), a.planks.clone()),
            (mesh("lintel"), at(0.0, 2.5, 0.0), a.planks.clone()),
            (mesh("sill"), at(0.0, 0.5, 0.0), a.planks.clone()),
        ],
        Piece::Floor => vec![(mesh("floor"), at(0.0, 0.1, 0.0), a.planks.clone())],
        Piece::Door => vec![(mesh("door"), at(0.0, 1.08, 0.0), a.dark_wood.clone())],
        Piece::Storage => vec![(mesh("crate"), at(0.0, 0.275, 0.0), a.planks.clone()), (mesh("lid"), at(0.0, 0.58, 0.0), a.dark_wood.clone())],
        Piece::Workbench => {
            let mut v = vec![(mesh("top"), at(0.0, 0.9, 0.0), a.planks.clone()), (mesh("vise"), at(0.6, 1.0, 0.2), a.metal.clone())];
            for (x, z) in [(-0.75, -0.32), (0.75, -0.32), (-0.75, 0.32), (0.75, 0.32)] {
                v.push((mesh("leg"), at(x, 0.43, z), a.dark_wood.clone()));
            }
            v
        }
        Piece::SleepingBag => vec![(mesh("bag"), Transform::from_xyz(0.0, 0.14, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)).with_scale(Vec3::new(1.0, 1.0, 0.4)), a.cloth.clone())],
        Piece::Campfire => vec![(mesh("unit"), Transform::from_xyz(0.0, 0.1, 0.0).with_scale(Vec3::new(1.1, 0.2, 1.1)), a.stone.clone())],
    }
}

/// Collision boxes in local space: (centre, half extents).
fn local_boxes(piece: Piece, depth: f32) -> Vec<(Vec3, Vec3)> {
    let ht = WALL_T * 0.5;
    match piece {
        Piece::Foundation => vec![(Vec3::new(0.0, -depth * 0.5, 0.0), Vec3::new(CELL * 0.5, depth * 0.5, CELL * 0.5))],
        Piece::Wall => vec![(Vec3::new(0.0, WALL_H * 0.5, 0.0), Vec3::new(CELL * 0.5, WALL_H * 0.5, ht))],
        Piece::Doorway => vec![
            (Vec3::new(-1.05, WALL_H * 0.5, 0.0), Vec3::new(0.45, WALL_H * 0.5, ht)),
            (Vec3::new(1.05, WALL_H * 0.5, 0.0), Vec3::new(0.45, WALL_H * 0.5, ht)),
            (Vec3::new(0.0, 2.5, 0.0), Vec3::new(0.6, 0.3, ht)),
        ],
        Piece::Window => vec![
            (Vec3::new(-1.05, WALL_H * 0.5, 0.0), Vec3::new(0.45, WALL_H * 0.5, ht)),
            (Vec3::new(1.05, WALL_H * 0.5, 0.0), Vec3::new(0.45, WALL_H * 0.5, ht)),
            (Vec3::new(0.0, 2.5, 0.0), Vec3::new(0.6, 0.3, ht)),
            (Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.6, 0.5, ht)),
        ],
        Piece::Floor => vec![(Vec3::new(0.0, 0.1, 0.0), Vec3::new(CELL * 0.5, 0.1, CELL * 0.5))],
        Piece::Door => vec![(Vec3::new(0.0, 1.08, 0.0), Vec3::new(0.58, 1.08, 0.05))],
        Piece::Storage => vec![(Vec3::new(0.0, 0.3, 0.0), Vec3::new(0.5, 0.3, 0.3))],
        Piece::Workbench => vec![(Vec3::new(0.0, 0.47, 0.0), Vec3::new(0.85, 0.47, 0.4))],
        Piece::Campfire | Piece::SleepingBag => vec![],
    }
}

fn edge_pose(i: i32, j: i32, d: u8) -> (Vec3, f32) {
    if d == 0 {
        (Vec3::new(i as f32 * CELL + CELL * 0.5, 0.0, j as f32 * CELL), 0.0)
    } else {
        (Vec3::new(i as f32 * CELL, 0.0, j as f32 * CELL + CELL * 0.5), FRAC_PI_2)
    }
}

fn edge_cells(i: i32, j: i32, d: u8) -> [(i32, i32); 2] {
    if d == 0 { [(i, j - 1), (i, j)] } else { [(i - 1, j), (i, j)] }
}

/// Spawn a finished piece. Used by the player, by world generation, and by the showcase.
#[allow(clippy::too_many_arguments)]
pub fn spawn_piece(
    commands: &mut Commands,
    a: &BuildAssets,
    world: &WorldAssets,
    colliders: &mut Colliders,
    grid: &mut BaseGrid,
    plan: Plan,
    player_built: bool,
    loot: Option<LootBox>,
) -> Entity {
    let Plan { piece, pos, yaw, depth, slot } = plan;
    let rot = Quat::from_rotation_y(yaw);
    let e = if piece == Piece::Campfire {
        let e = spawn_campfire(commands, world, pos, true);
        commands.entity(e).insert(Structure { piece, hp: piece.hp(), slot, player_built, plan });
        e
    } else if piece == Piece::Door {
        // The hinge sits at the left edge of the doorway opening.
        let hinge = pos + rot * Vec3::new(-0.6, 0.0, 0.0);
        let e = commands
            .spawn((Name::new("Door"), Transform::from_translation(hinge).with_rotation(rot), Visibility::default(), Structure { piece, hp: piece.hp(), slot, player_built, plan }, DoorHinge { open: false, angle: 0.0, base_yaw: yaw }))
            .id();
        let mut leaf = None;
        commands.entity(e).with_children(|p| {
            leaf = Some(p.spawn((Mesh3d(a.meshes["door"].clone()), MeshMaterial3d(a.dark_wood.clone()), Transform::from_xyz(0.59, 1.08, 0.0), DoorPanel(e), Interactable { kind: Interact::Door, label: "Open / close door".into(), radius: 0.55 })).id());
            p.spawn((Mesh3d(world.pebble.clone()), MeshMaterial3d(a.metal.clone()), Transform::from_xyz(1.05, 1.05, 0.06).with_scale(Vec3::splat(0.25))));
        });
        e
    } else {
        let mut ec = commands.spawn((Name::new(piece.name()), Transform::from_translation(pos).with_rotation(rot), Visibility::default(), Structure { piece, hp: piece.hp(), slot, player_built, plan }));
        ec.with_children(|p| {
            for (mesh, tr, mat) in parts(a, piece, depth) {
                p.spawn((Mesh3d(mesh), MeshMaterial3d(mat), tr));
            }
        });
        match piece {
            Piece::Storage => {
                ec.insert((loot.unwrap_or_else(|| LootBox::open("Storage box", 6, 5, vec![])), Interactable { kind: Interact::Loot, label: "Open storage box".into(), radius: 0.7 }));
            }
            Piece::Workbench => {
                ec.insert(Interactable { kind: Interact::Workbench, label: "Use workbench".into(), radius: 0.8 });
            }
            Piece::SleepingBag => {
                ec.insert(Interactable { kind: Interact::SleepingBag, label: "Set respawn point".into(), radius: 0.7 });
            }
            _ => {}
        }
        ec.id()
    };
    for (c, half) in local_boxes(piece, depth) {
        let center = if piece == Piece::Door { pos + rot * c } else { pos + rot * c };
        colliders.add(Collider { entity: e, pos: center, shape: Shape::Box { half, yaw }, kind: ColKind::Structure, solid: true });
    }
    if slot != Slot::Free {
        grid.slots.insert(slot, e);
    }
    if let Slot::Cell(i, j) = slot {
        grid.tops.insert((i, j), pos.y);
    }
    e
}

/// An abandoned cabin near spawn: shows off the building system and holds a workbench.
#[allow(clippy::too_many_arguments)]
fn spawn_cabin(mut commands: Commands, a: Res<BuildAssets>, world: Res<WorldAssets>, terrain: Res<Terrain>, mut colliders: ResMut<Colliders>, mut grid: ResMut<BaseGrid>, mut rng: ResMut<crate::WorldRng>) {
    let (ci, cj) = (8, 19);
    let mut top: f32 = f32::MIN;
    let mut low: f32 = f32::MAX;
    for i in ci..ci + 2 {
        for j in cj..cj + 2 {
            for (x, z) in [(0.0, 0.0), (CELL, 0.0), (0.0, CELL), (CELL, CELL)] {
                let h = terrain.height(i as f32 * CELL + x, j as f32 * CELL + z);
                top = top.max(h);
                low = low.min(h);
            }
        }
    }
    top += 0.3;
    for i in ci..ci + 2 {
        for j in cj..cj + 2 {
            let pos = Vec3::new(i as f32 * CELL + CELL * 0.5, top, j as f32 * CELL + CELL * 0.5);
            spawn_piece(&mut commands, &a, &world, &mut colliders, &mut grid, Plan { piece: Piece::Foundation, pos, yaw: 0.0, depth: top - low + 0.6, slot: Slot::Cell(i, j) }, false, None);
            spawn_piece(&mut commands, &a, &world, &mut colliders, &mut grid, Plan { piece: Piece::Floor, pos: pos + Vec3::Y * WALL_H, yaw: 0.0, depth: 0.2, slot: Slot::Roof(i, j) }, false, None);
        }
    }
    let edges = [(ci, cj, 0, Piece::Doorway), (ci + 1, cj, 0, Piece::Window), (ci, cj + 2, 0, Piece::Wall), (ci + 1, cj + 2, 0, Piece::Window), (ci, cj, 1, Piece::Wall), (ci, cj + 1, 1, Piece::Window), (ci + 2, cj, 1, Piece::Wall), (ci + 2, cj + 1, 1, Piece::Wall)];
    for (i, j, d, piece) in edges {
        let (p, yaw) = edge_pose(i, j, d);
        spawn_piece(&mut commands, &a, &world, &mut colliders, &mut grid, Plan { piece, pos: p.with_y(top), yaw, depth: 0.0, slot: Slot::Edge(i, j, d) }, false, None);
    }
    let (dp, dyaw) = edge_pose(ci, cj, 0);
    spawn_piece(&mut commands, &a, &world, &mut colliders, &mut grid, Plan { piece: Piece::Door, pos: dp.with_y(top), yaw: dyaw, depth: 0.0, slot: Slot::Door(ci, cj, 0) }, false, None);
    let inside = Vec3::new((ci + 1) as f32 * CELL, top, (cj + 1) as f32 * CELL);
    spawn_piece(&mut commands, &a, &world, &mut colliders, &mut grid, Plan { piece: Piece::Workbench, pos: inside + Vec3::new(0.9, 0.0, 1.9), yaw: 0.0, depth: 0.0, slot: Slot::Free }, false, None);
    let loot = LootBox::filled("Storage box", 6, 5, crate::items::roll_loot(crate::items::LootTable::Civilian, &mut rng.0));
    spawn_piece(&mut commands, &a, &world, &mut colliders, &mut grid, Plan { piece: Piece::Storage, pos: inside + Vec3::new(-1.6, 0.0, 1.8), yaw: 0.0, depth: 0.0, slot: Slot::Free }, false, Some(loot));
}

fn build_input(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, binds: Res<crate::settings::Binds>, scroll: Res<AccumulatedMouseScroll>, mut st: ResMut<BuildState>) {
    if binds.just_pressed(&keys, crate::settings::Action::BuildMode) {
        // The build panel explains the controls, so no notification here.
        st.active = !st.active;
        st.fail = None;
    }
    if let Some((_, t)) = st.fail.as_mut() {
        *t -= time.delta_secs();
        if *t <= 0.0 {
            st.fail = None;
        }
    }
    if !st.active {
        return;
    }
    let n = PIECES.len() as i32;
    let mut d = 0;
    if scroll.delta.y > 0.0 || keys.just_pressed(KeyCode::BracketRight) { d = 1; }
    if scroll.delta.y < 0.0 || keys.just_pressed(KeyCode::BracketLeft) { d = -1; }
    st.sel = ((st.sel as i32 + d).rem_euclid(n)) as usize;
    if binds.just_pressed(&keys, crate::settings::Action::BuildRotate) {
        st.rot = (st.rot + 1) % 4;
    }
}

#[allow(clippy::too_many_arguments)]
fn plan_placement(
    mut st: ResMut<BuildState>,
    terrain: Res<Terrain>,
    colliders: Res<Colliders>,
    grid: Res<BaseGrid>,
    structures: Query<&Structure>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
    player: Query<(&Transform, &Player)>,
) {
    st.plan = None;
    st.reason = None;
    if !st.active {
        return;
    }
    let (Ok(ct), Ok((ptr, pl))) = (cam.single(), player.single()) else { return };
    let piece = PIECES[st.sel];
    let (o, d) = (ct.translation(), ct.forward().as_vec3());
    let reach = 7.0;
    let wall = colliders.raycast(o, d, reach);
    let ground = terrain.raycast(o, d, reach);
    let hit = match (wall.as_ref(), ground) {
        (Some(w), Some((g, _))) => Some(if w.dist < g { o + d * w.dist } else { o + d * g }),
        (Some(w), None) => Some(o + d * w.dist),
        (None, Some((g, _))) => Some(o + d * g),
        (None, None) => None,
    };
    let Some(p) = hit else {
        st.reason = Some("Look at the ground");
        return;
    };
    let yaw_q = (pl.yaw / FRAC_PI_2).round() * FRAC_PI_2 + st.rot as f32 * FRAC_PI_2;
    let plan = match piece {
        Piece::Foundation => {
            let (i, j) = ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32);
            let (x0, z0) = (i as f32 * CELL, j as f32 * CELL);
            let hs: Vec<f32> = [(0.0, 0.0), (CELL, 0.0), (0.0, CELL), (CELL, CELL), (CELL * 0.5, CELL * 0.5)].iter().map(|(x, z)| terrain.height(x0 + x, z0 + z)).collect();
            let hi = hs.iter().cloned().fold(f32::MIN, f32::max);
            let lo = hs.iter().cloned().fold(f32::MAX, f32::min);
            let mut top = hi + 0.25;
            for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                if let Some(&t) = grid.tops.get(&(i + di, j + dj)) {
                    if (t - top).abs() < 1.6 && t >= hi + 0.05 {
                        top = t;
                    }
                }
            }
            let center = Vec3::new(x0 + CELL * 0.5, top, z0 + CELL * 0.5);
            let blocked = colliders.near(center.xz(), CELL).iter().any(|c| matches!(c.kind, ColKind::Tree | ColKind::Rock | ColKind::Ore | ColKind::Prop) && (c.pos.x - center.x).abs() < CELL * 0.5 + 0.3 && (c.pos.z - center.z).abs() < CELL * 0.5 + 0.3);
            let inside = (ptr.translation.x - center.x).abs() < CELL * 0.5 + 0.3 && (ptr.translation.z - center.z).abs() < CELL * 0.5 + 0.3 && ptr.translation.y < top - 0.4;
            if grid.slots.contains_key(&Slot::Cell(i, j)) {
                st.reason = Some("Already built here");
            } else if blocked {
                st.reason = Some("Something is in the way");
            } else if top - lo > 3.4 {
                st.reason = Some("Too steep");
            } else if inside {
                st.reason = Some("You're standing there");
            }
            Plan { piece, pos: center, yaw: 0.0, depth: top - lo + 0.6, slot: Slot::Cell(i, j) }
        }
        Piece::Wall | Piece::Doorway | Piece::Window | Piece::Door => {
            let (fx, fz) = (p.x / CELL, p.z / CELL);
            let (i, j) = (fx.floor() as i32, fz.floor() as i32);
            let (u, v) = (fx - i as f32, fz - j as f32);
            let options = [(v, (i, j, 0u8)), (1.0 - v, (i, j + 1, 0)), (u, (i, j, 1)), (1.0 - u, (i + 1, j, 1))];
            let (_, (ei, ej, ed)) = options.iter().cloned().fold((f32::MAX, (0, 0, 0)), |b, o| if o.0 < b.0 { o } else { b });
            let (pos, yaw) = edge_pose(ei, ej, ed);
            let base = edge_cells(ei, ej, ed).iter().filter_map(|c| grid.tops.get(c)).cloned().fold(None, |m: Option<f32>, t| Some(m.map_or(t, |m| m.max(t))));
            if piece == Piece::Door {
                let frame = grid.slots.get(&Slot::Edge(ei, ej, ed)).and_then(|e| structures.get(*e).ok()).map(|s| s.piece);
                if frame != Some(Piece::Doorway) {
                    st.reason = Some("Doors go in a doorway");
                } else if grid.slots.contains_key(&Slot::Door(ei, ej, ed)) {
                    st.reason = Some("Already has a door");
                }
                Plan { piece, pos: pos.with_y(base.unwrap_or(p.y)), yaw, depth: 0.0, slot: Slot::Door(ei, ej, ed) }
            } else {
                if base.is_none() {
                    st.reason = Some("Walls need a foundation");
                } else if grid.slots.contains_key(&Slot::Edge(ei, ej, ed)) {
                    st.reason = Some("Already built here");
                }
                Plan { piece, pos: pos.with_y(base.unwrap_or(p.y)), yaw, depth: 0.0, slot: Slot::Edge(ei, ej, ed) }
            }
        }
        Piece::Floor => {
            let (i, j) = ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32);
            let top = grid.tops.get(&(i, j)).cloned();
            if top.is_none() {
                st.reason = Some("Floors sit above a foundation");
            } else if grid.slots.contains_key(&Slot::Roof(i, j)) {
                st.reason = Some("Already built here");
            }
            Plan { piece, pos: Vec3::new(i as f32 * CELL + CELL * 0.5, top.unwrap_or(p.y) + WALL_H, j as f32 * CELL + CELL * 0.5), yaw: 0.0, depth: 0.2, slot: Slot::Roof(i, j) }
        }
        _ => {
            let y = colliders.floor_under(p + Vec3::Y * 0.3, 0.2, 0.5).unwrap_or(terrain.height(p.x, p.z)).max(terrain.height(p.x, p.z));
            let pos = Vec3::new(p.x, y, p.z);
            let crowded = colliders.near(pos.xz(), 1.5).iter().any(|c| match c.shape {
                Shape::Cyl { r, .. } => c.pos.xz().distance(pos.xz()) < r + 0.6,
                Shape::Box { .. } => c.kind != ColKind::Structure && c.pos.xz().distance(pos.xz()) < 1.0,
            });
            if crowded {
                st.reason = Some("Not enough room");
            } else if terrain.normal(p.x, p.z).y < 0.8 && y <= terrain.height(p.x, p.z) + 0.01 {
                st.reason = Some("Too steep");
            }
            Plan { piece, pos, yaw: yaw_q + std::f32::consts::PI, depth: 0.0, slot: Slot::Free }
        }
    };
    st.plan = Some(plan);
}

fn update_ghost(mut commands: Commands, mut st: ResMut<BuildState>, a: Res<BuildAssets>, inv: Res<Inventory>, mut q: Query<(&mut Transform, &mut Visibility), With<Ghost>>, children: Query<&Children>, mut mats: Query<&mut MeshMaterial3d<StandardMaterial>>) {
    let want = st.plan.map(|p| p.piece);
    if st.ghost.map(|g| g.1) != want {
        if let Some((e, _)) = st.ghost.take() {
            commands.entity(e).despawn();
        }
        if let Some(plan) = st.plan {
            let e = commands.spawn((Ghost, Transform::from_translation(plan.pos), Visibility::default())).id();
            let piece = if plan.piece.is_free() || plan.piece == Piece::Door { plan.piece } else { plan.piece };
            commands.entity(e).with_children(|p| {
                for (mesh, mut tr, _) in parts(&a, piece, 1.0) {
                    if piece == Piece::Door {
                        tr.translation.x += 0.0;
                    }
                    p.spawn((Mesh3d(mesh), MeshMaterial3d(a.ghost_ok.clone()), tr, NotShadowCaster, NotShadowReceiver));
                }
            });
            st.ghost = Some((e, plan.piece));
        }
        return;
    }
    let (Some((e, _)), Some(plan)) = (st.ghost, st.plan) else { return };
    let mat = if st.reason.is_some() {
        &a.ghost_bad
    } else if !inv.has_all(plan.piece.cost()) {
        &a.ghost_short
    } else {
        &a.ghost_ok
    };
    if let Ok((mut t, mut vis)) = q.get_mut(e) {
        *vis = Visibility::Inherited;
        t.translation = plan.pos;
        t.rotation = Quat::from_rotation_y(plan.yaw);
        // Foundations stretch down to the ground.
        t.scale = Vec3::ONE;
    }
    if let Ok(ch) = children.get(e) {
        for c in ch.iter() {
            if let Ok(mut m) = mats.get_mut(c) {
                if m.0 != *mat {
                    m.0 = mat.clone();
                }
            }
        }
        if plan.piece == Piece::Foundation {
            for c in ch.iter() {
                commands.entity(c).insert(Transform::from_xyz(0.0, -plan.depth * 0.5, 0.0).with_scale(Vec3::new(CELL, plan.depth, CELL)));
            }
        }
    }
}

fn hide_ghost_outside_play(mode: Res<UiMode>, mut st: ResMut<BuildState>, mut commands: Commands) {
    if (*mode != UiMode::Play || !st.active) && st.ghost.is_some() {
        if let Some((e, _)) = st.ghost.take() {
            commands.entity(e).despawn();
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place(
    binds: Res<crate::settings::Binds>,
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut st: ResMut<BuildState>,
    a: Res<BuildAssets>,
    world: Res<WorldAssets>,
    mut inv: ResMut<Inventory>,
    mut colliders: ResMut<Colliders>,
    mut grid: ResMut<BaseGrid>,
    structures: Query<(&Structure, &GlobalTransform)>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
    mut notify: MessageWriter<Notify>,
    mut sfx: MessageWriter<crate::audio::Sfx>,
    mut built: MessageWriter<crate::story::Built>,
) {
    if !st.active {
        return;
    }
    if binds.just_pressed(&keys, crate::settings::Action::Demolish) {
        let Ok(ct) = cam.single() else { return };
        if let Some(h) = colliders.raycast(ct.translation(), ct.forward().as_vec3(), 5.0) {
            if let Some(e) = h.entity {
                if let Ok((s, _)) = structures.get(e) {
                    if s.player_built {
                        for (id, n) in s.piece.cost() {
                            inv.add(Item::new(*id, n / 2));
                        }
                        destroy(&mut commands, &mut colliders, &mut grid, e, s);
                        notify.write(Notify(format!("{} demolished, half refunded", s.piece.name())));
                    } else {
                        notify.write(Notify("You can only demolish your own structures".into()));
                    }
                }
            }
        }
        return;
    }
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(plan) = st.plan else {
        st.fail = Some(("Look at the ground within reach".into(), 2.5));
        return;
    };
    if let Some(r) = st.reason {
        st.fail = Some((r.into(), 2.5));
        return;
    }
    let cost = plan.piece.cost();
    if !inv.has_all(cost) {
        let missing: Vec<String> = cost.iter().filter(|(id, n)| inv.count(*id) < *n as u32).map(|(id, n)| format!("{} more {}", *n as u32 - inv.count(*id), id.def().name.to_lowercase())).collect();
        st.fail = Some((format!("Not enough materials: need {}", missing.join(" and ")), 3.0));
        sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::DryFire, at: None });
        return;
    }
    st.fail = None;
    for (id, n) in cost {
        inv.take(*id, *n as u32);
    }
    let at = plan.pos;
    built.write(crate::story::Built(plan.piece));
    spawn_piece(&mut commands, &a, &world, &mut colliders, &mut grid, plan, true, None);
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Build, at: Some(at) });
}

pub fn destroy(commands: &mut Commands, colliders: &mut Colliders, grid: &mut BaseGrid, e: Entity, s: &Structure) {
    colliders.remove_entity(e);
    grid.slots.remove(&s.slot);
    if let Slot::Cell(i, j) = s.slot {
        grid.tops.remove(&(i, j));
    }
    commands.entity(e).despawn();
}

fn doors(
    time: Res<Time>,
    mut msgs: MessageReader<DoorToggle>,
    panels: Query<&DoorPanel>,
    mut hinges: Query<(Entity, &mut DoorHinge, &mut Transform)>,
    mut colliders: ResMut<Colliders>,
) {
    for m in msgs.read() {
        let root = panels.get(m.0).map(|p| p.0).unwrap_or(m.0);
        if let Ok((e, mut h, _)) = hinges.get_mut(root) {
            h.open = !h.open;
            colliders.set_solid(e, !h.open);
        }
    }
    for (_, mut h, mut t) in &mut hinges {
        let target = if h.open { 1.6 } else { 0.0 };
        h.angle += (target - h.angle) * (time.delta_secs() * 6.0).min(1.0);
        t.rotation = Quat::from_rotation_y(h.base_yaw + h.angle);
    }
}

fn apply_damage(mut commands: Commands, mut msgs: MessageReader<StructureDamage>, mut q: Query<&mut Structure>, mut colliders: ResMut<Colliders>, mut grid: ResMut<BaseGrid>, mut notify: MessageWriter<Notify>) {
    for m in msgs.read() {
        if let Ok(mut s) = q.get_mut(m.entity) {
            s.hp -= m.amount;
            if s.hp <= 0.0 {
                if s.player_built {
                    notify.write(Notify(format!("Your {} was destroyed", s.piece.name().to_lowercase())));
                }
                destroy(&mut commands, &mut colliders, &mut grid, m.entity, &s);
            }
        }
    }
}

fn update_base_info(mut info: ResMut<BaseInfo>, q: Query<(&Structure, &GlobalTransform)>) {
    let mut sum = Vec3::ZERO;
    let mut n = 0;
    for (s, t) in &q {
        if s.player_built {
            sum += t.translation();
            n += 1;
        }
    }
    info.pieces = n;
    info.center = (n > 0).then(|| sum / n as f32);
}

/// Lay out a small walled base on a `w` x `h` block of cells starting at (i0, j0).
/// Used by the showcase; handy as a prefab for future points of interest.
#[allow(clippy::too_many_arguments)]
pub fn spawn_prefab_base(commands: &mut Commands, a: &BuildAssets, world: &WorldAssets, colliders: &mut Colliders, grid: &mut BaseGrid, terrain: &Terrain, i0: i32, j0: i32, w: i32, h: i32, player_built: bool) -> Vec3 {
    let mut top = f32::MIN;
    let mut low = f32::MAX;
    for i in i0..=i0 + w {
        for j in j0..=j0 + h {
            let y = terrain.height(i as f32 * CELL, j as f32 * CELL);
            top = top.max(y);
            low = low.min(y);
        }
    }
    top += 0.3;
    for i in i0..i0 + w {
        for j in j0..j0 + h {
            let pos = Vec3::new(i as f32 * CELL + CELL * 0.5, top, j as f32 * CELL + CELL * 0.5);
            spawn_piece(commands, a, world, colliders, grid, Plan { piece: Piece::Foundation, pos, yaw: 0.0, depth: top - low + 0.6, slot: Slot::Cell(i, j) }, player_built, None);
            if i < i0 + w - 1 {
                spawn_piece(commands, a, world, colliders, grid, Plan { piece: Piece::Floor, pos: pos + Vec3::Y * WALL_H, yaw: 0.0, depth: 0.2, slot: Slot::Roof(i, j) }, player_built, None);
            }
        }
    }
    let mut edges = Vec::new();
    for i in i0..i0 + w {
        edges.push((i, j0, 0u8));
        edges.push((i, j0 + h, 0u8));
    }
    for j in j0..j0 + h {
        edges.push((i0, j, 1u8));
        edges.push((i0 + w, j, 1u8));
    }
    for (k, (i, j, d)) in edges.iter().enumerate() {
        let piece = if k == 2 { Piece::Doorway } else if k % 3 == 1 { Piece::Window } else { Piece::Wall };
        let (p, yaw) = edge_pose(*i, *j, *d);
        spawn_piece(commands, a, world, colliders, grid, Plan { piece, pos: p.with_y(top), yaw, depth: 0.0, slot: Slot::Edge(*i, *j, *d) }, player_built, None);
        if piece == Piece::Doorway {
            spawn_piece(commands, a, world, colliders, grid, Plan { piece: Piece::Door, pos: p.with_y(top), yaw, depth: 0.0, slot: Slot::Door(*i, *j, *d) }, player_built, None);
        }
    }
    let c = Vec3::new((i0 as f32 + w as f32 * 0.5) * CELL, top, (j0 as f32 + h as f32 * 0.5) * CELL);
    spawn_piece(commands, a, world, colliders, grid, Plan { piece: Piece::Workbench, pos: c + Vec3::new(-1.5, 0.0, -1.6), yaw: 0.0, depth: 0.0, slot: Slot::Free }, player_built, None);
    spawn_piece(commands, a, world, colliders, grid, Plan { piece: Piece::Storage, pos: c + Vec3::new(1.4, 0.0, -1.7), yaw: 0.0, depth: 0.0, slot: Slot::Free }, player_built, None);
    spawn_piece(commands, a, world, colliders, grid, Plan { piece: Piece::SleepingBag, pos: c + Vec3::new(1.5, 0.0, 1.0), yaw: 0.0, depth: 0.0, slot: Slot::Free }, player_built, None);
    c
}
