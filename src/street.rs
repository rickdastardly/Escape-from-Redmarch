//! The high street: a row of abandoned shops, flats and garages either side of a road, a few
//! minutes' walk south of the spawn clearing (down on the mini map) along a dirt track. Scavs hold it, and it's the
//! first place worth looting: shelves, cabinets, cars, bins and a checkpoint with weapon crates.
//!
//! Everything is laid out from the tables below, so the street is the same every game.
//! Buildings are simple shells (walls with door and window openings, slabs, a flat roof) dressed
//! with Poly Haven textures and scanned props. The road runs along X at `ROAD_Z`.

use crate::{
    Interact, Interactable, WorldRng,
    building::box_mesh,
    items::{LootBox, LootTable, roll_loot},
    locks::{Lock, Locked},
    models as m,
    physics::{ColKind, Collider, Colliders, Shape},
    scans::Scans,
    surface as sf,
    terrain::Terrain,
    textures as tx,
    world::{Camps, WorldAssets},
};
use bevy::{mesh::VertexAttributeValues, prelude::*};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::{collections::HashMap, f32::consts::PI};

/// Road centre line, and the street's extent along it. (+Z is south on the mini map; the
/// `north` flag on plots means the +Z side of the road.)
pub const ROAD_Z: f32 = 96.0;
pub const X0: f32 = -60.0;
pub const X1: f32 = 39.0;
pub const ROAD_HALF: f32 = 4.0;
pub const WALK: f32 = 2.5;
/// Where the zebra crossing is.
const ZEBRA_X: f32 = -9.0;
/// Thickness (radius) of the overhead cables.
const WIRE_R: f32 = 0.014;
pub(crate) const DEPTH: f32 = 9.0;
const STOREY: f32 = 3.2;
const WALL: f32 = 0.25;
/// Metres per repeat of the plaster and stucco photos.
const RENDER_TEX: f32 = 3.0;
const SOUTH_FRONT: f32 = ROAD_Z - ROAD_HALF - WALK;
const NORTH_FRONT: f32 = ROAD_Z + ROAD_HALF + WALK;
/// The block, back walls included (plus a metre of yard).
pub const Z0: f32 = SOUTH_FRONT - DEPTH - 1.0;
pub const Z1: f32 = NORTH_FRONT + DEPTH + 1.0;

/// The dirt track from the spawn clearing, arriving through the alley at x = -16.5.
pub const TRACK: [Vec2; 4] = [Vec2::new(1.0, 12.0), Vec2::new(-4.0, 34.0), Vec2::new(-11.0, 58.0), Vec2::new(-16.5, 88.0)];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Shop,
    Pharmacy,
    Flats,
    Garage,
    Cafe,
    /// A cottage (village.rs): a front door, house windows and a front room.
    House,
}

struct Plot {
    x0: f32,
    w: f32,
    north: bool,
    floors: u8,
    brick: bool,
    kind: Kind,
}

const fn p(x0: f32, w: f32, north: bool, floors: u8, brick: bool, kind: Kind) -> Plot {
    Plot { x0, w, north, floors, brick, kind }
}

const PLOTS: [Plot; 14] = [
    // South side, facing the road (and the track's alley between -19 and -14).
    p(-58.0, 12.0, false, 2, true, Kind::Shop),
    p(-44.0, 9.0, false, 1, false, Kind::Pharmacy),
    p(-33.0, 14.0, false, 2, false, Kind::Flats),
    p(-14.0, 9.0, false, 1, true, Kind::Garage),
    p(-3.0, 12.0, false, 2, true, Kind::Shop),
    p(12.0, 11.0, false, 1, false, Kind::Cafe),
    p(25.0, 12.0, false, 2, true, Kind::Flats),
    // North side.
    p(-58.0, 14.0, true, 2, false, Kind::Flats),
    p(-41.0, 10.0, true, 1, true, Kind::Garage),
    p(-29.0, 12.0, true, 2, true, Kind::Shop),
    p(-14.0, 10.0, true, 1, false, Kind::Pharmacy),
    p(-1.0, 14.0, true, 2, false, Kind::Flats),
    p(16.0, 9.0, true, 1, true, Kind::Garage),
    p(27.0, 10.0, true, 2, true, Kind::Cafe),
];

/// Inside the street block (with `margin` metres to spare)?
pub fn in_street(x: f32, z: f32, margin: f32) -> bool {
    x > X0 - margin && x < X1 + margin && z > Z0 - margin && z < Z1 + margin
}

/// Between the kerbs?
pub fn on_road(z: f32) -> bool {
    (z - ROAD_Z).abs() < ROAD_HALF
}

/// 1 on the street's level shelf, fading to 0 over the surrounding slope.
pub fn flatten_weight(x: f32, z: f32) -> f32 {
    let dx = (X0 - 3.0 - x).max(0.0).max(x - X1 - 3.0);
    let dz = (Z0 - 1.0 - z).max(0.0).max(z - Z1 - 1.0);
    let d = dx.hypot(dz);
    let t = ((d - 1.0) / 15.0).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// Distance to the dirt track.
pub fn track_dist(x: f32, z: f32) -> f32 {
    let q = Vec2::new(x, z);
    TRACK
        .windows(2)
        .map(|s| {
            let (a, b) = (s[0], s[1]);
            let t = ((q - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            q.distance(a + (b - a) * t)
        })
        .fold(f32::MAX, f32::min)
}

/// Every building's floor, for the map: its middle, how wide, which way it faces, and how deep.
pub fn footprints() -> Vec<((Vec2, f32, f32), f32)> {
    PLOTS
        .iter()
        .filter(|p| p.w > 0.0)
        .map(|p| {
            let z = if p.north { NORTH_FRONT + DEPTH * 0.5 } else { SOUTH_FRONT - DEPTH * 0.5 };
            ((Vec2::new(p.x0 + p.w * 0.5, z), p.w, 0.0), DEPTH)
        })
        .collect()
}

struct Kit {
    concrete: Handle<StandardMaterial>,
    roof: Handle<StandardMaterial>,
    /// Pinewick's look (see `Look`): brick in seven kinds (material, metres per texture repeat),
    /// slate and tile for pitched roofs, painted fascia boards, window frame paints, roller
    /// shutters, and terracotta for chimney pots.
    bricks: Vec<(Handle<StandardMaterial>, f32)>,
    roofs: Vec<(Handle<StandardMaterial>, f32)>,
    fascias: Vec<Handle<StandardMaterial>>,
    frames: Vec<Handle<StandardMaterial>>,
    rollers: Vec<(Handle<StandardMaterial>, f32)>,
    terracotta: Handle<StandardMaterial>,
    planks: Handle<StandardMaterial>,
    sheet: Handle<StandardMaterial>,
    /// Interior finishes, indexed by `Kind as usize`: painted walls and floors.
    paint: [Handle<StandardMaterial>; 6],
    floors: [(Handle<StandardMaterial>, f32); 6],
    ceiling: Handle<StandardMaterial>,
    /// Dark aluminium for shop window and door frames, and see-through glass.
    frame: Handle<StandardMaterial>,
    glass: Handle<StandardMaterial>,
    skirting: Handle<StandardMaterial>,
    /// Painted shop signs by name (see `tools/make_signs.py`).
    signs: HashMap<&'static str, Handle<StandardMaterial>>,
    /// Facades: painted render in a few colours, white uPVC window frames, the dark of an empty
    /// room behind glass, curtain fabrics, black drainpipes and striped canvas awnings.
    renders: Vec<(Handle<StandardMaterial>, f32)>,
    upvc: Handle<StandardMaterial>,
    dark_room: Handle<StandardMaterial>,
    curtains: Vec<Handle<StandardMaterial>>,
    pipe: Handle<StandardMaterial>,
    awnings: Vec<Handle<StandardMaterial>>,
    /// Painted steel for back doors (green, oxblood, grey-blue, dark grey).
    steel: Vec<Handle<StandardMaterial>>,
    /// Weathering decals (`tools/make_weather.py`): rain streaks under sills and copings, and
    /// dirt rising from the ground. Soft alpha-blended stains laid just off the wall.
    streaks: Handle<StandardMaterial>,
    grime: Handle<StandardMaterial>,
    /// A dark painted plinth (the concrete photo read as speckled up close).
    plinth: Handle<StandardMaterial>,
    /// Indoor ambient light: a soft, warm cube map for the light probe in each room.
    indoor: Handle<Image>,
    /// Box meshes by size and texture scale (in mm, to hash).
    boxes: HashMap<(i32, i32, i32, i32), Handle<Mesh>>,
    props: HashMap<&'static str, (Handle<Mesh>, Handle<StandardMaterial>, Vec3)>,
}

impl Kit {
    fn boxed(&mut self, meshes: &mut Assets<Mesh>, size: Vec3, tex_m: f32) -> Handle<Mesh> {
        let k = |v: f32| (v * 1000.0).round() as i32;
        self.boxes.entry((k(size.x), k(size.y), k(size.z), k(tex_m))).or_insert_with(|| meshes.add(box_mesh(size, tex_m))).clone()
    }
}

/// A scanned prop scaled to `height` metres, standing on y = 0. Returns the mesh and its size.
pub(crate) fn prop(src: &m::ModelSrc, filter: impl Fn(&str) -> bool, height: Option<f32>) -> (Mesh, Vec3) {
    let mut mesh = m::whole(src, filter);
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    if let Some(VertexAttributeValues::Float32x3(ps)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        for v in ps {
            lo = lo.min(Vec3::from(*v));
            hi = hi.max(Vec3::from(*v));
        }
    }
    let mut size = hi - lo;
    if let Some(h) = height {
        let s = h / size.y.max(1e-3);
        mesh = mesh.scaled_by(Vec3::splat(s));
        size *= s;
    }
    (mesh, size)
}

/// Everything placed in the street, with the helpers to add a piece and its collider.
struct Builder<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    colliders: &'a mut Colliders,
    kit: Kit,
}

impl Builder<'_, '_, '_> {
    /// A textured box centred at `c` (world), turned by `yaw`; solid unless `solid` is false.
    fn slab(&mut self, c: Vec3, size: Vec3, yaw: f32, mat: Handle<StandardMaterial>, tex_m: f32, solid: bool) -> Entity {
        let mesh = self.kit.boxed(self.meshes, size, tex_m);
        let e = self.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(c).with_rotation(Quat::from_rotation_y(yaw)))).id();
        if solid {
            self.colliders.add(Collider { entity: e, pos: c, shape: Shape::Box { half: size * 0.5, yaw }, kind: ColKind::Masonry, solid: true });
        }
        e
    }

    /// A see-through pane: no shadow (sunlight comes through), kept out of the ray tracer.
    fn pane(&mut self, c: Vec3, size: Vec3, yaw: f32, solid: bool) {
        let mesh = self.kit.boxed(self.meshes, size, 1.0);
        let e = self
            .commands
            .spawn((Mesh3d(mesh), MeshMaterial3d(self.kit.glass.clone()), Transform::from_translation(c).with_rotation(Quat::from_rotation_y(yaw)), bevy::light::NotShadowCaster))
            .id();
        if solid {
            self.colliders.add(Collider { entity: e, pos: c, shape: Shape::Box { half: size * 0.5, yaw }, kind: ColKind::Masonry, solid: true });
        }
    }

    /// A small prop with no collider and nothing to search (stock on shelves, light fittings).
    fn decor(&mut self, name: &'static str, at: Vec3, rot: Quat, scale: f32) {
        let (mesh, mat, _) = self.kit.props[name].clone();
        self.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(at).with_rotation(rot).with_scale(Vec3::splat(scale))));
    }

    /// A weathering stain: a `w` x `h` quad centred at `c`, facing `rot * +Z`, its texture
    /// repeating every `tile` metres along the wall from `u0` (so neighbours don't match).
    #[allow(clippy::too_many_arguments)]
    fn stain(&mut self, c: Vec3, rot: Quat, w: f32, h: f32, tile: f32, u0: f32, grime: bool) {
        let (u1, hw, hh) = (u0 + w / tile, w * 0.5, h * 0.5);
        let mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-hw, -hh, 0.0], [hw, -hh, 0.0], [hw, hh, 0.0], [-hw, hh, 0.0]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[u0, 1.0], [u1, 1.0], [u1, 0.0], [u0, 0.0]])
            .with_inserted_indices(bevy::mesh::Indices::U32(vec![0, 1, 2, 0, 2, 3]));
        let mat = if grime { self.kit.grime.clone() } else { self.kit.streaks.clone() };
        self.commands.spawn((Mesh3d(self.meshes.add(mesh)), MeshMaterial3d(mat), Transform::from_translation(c).with_rotation(rot), bevy::light::NotShadowCaster));
    }

    /// A scanned prop standing at `at`. `loot` makes it searchable.
    fn place(&mut self, name: &'static str, at: Vec3, yaw: f32, loot: Option<(&str, u8, u8, LootTable, f32)>, rng: &mut StdRng) -> Entity {
        let (mesh, mat, size) = self.kit.props[name].clone();
        let mut e = self.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), Name::new(name)));
        if let Some((label, w, h, table, radius)) = loot {
            e.insert((
                LootBox::filled(label, w, h, roll_loot(table, rng)),
                Interactable { kind: Interact::Loot, label: format!("Search {}", label.to_lowercase()), radius },
            ));
        }
        let id = e.id();
        if !matches!(name, "box" | "cupboard" | "desk" | "drawers" | "low_table" | "sideboard" | "sofa" | "suitcase" | "weapon_crate") {
            self.colliders.paint(id, crate::ground::Ground::Metal);
        }
        self.colliders.add(Collider { entity: id, pos: at + Vec3::Y * size.y * 0.5, shape: Shape::Box { half: size * 0.5, yaw }, kind: ColKind::Prop, solid: true });
        id
    }
}

/// A row of kerb stones `len` metres long, centred on the origin with its top at y = 0 and its face
/// towards +Z: 91 cm blocks with a worn edge, none quite level with the next.
fn kerb_mesh(len: f32, rng: &mut StdRng) -> Mesh {
    const STONE: f32 = 0.915;
    const GAP: f32 = 0.007;
    let (mut pos, mut nrm, mut uv, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut face = |p: [Vec3; 4], tone: f32| {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
        let k = pos.len() as u32;
        for q in p {
            pos.push(q.to_array());
            nrm.push(n.to_array());
            uv.push([q.x, q.z - q.y]);
            col.push([tone, tone, tone, 1.0]);
        }
        idx.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    };
    let count = (len / STONE).round() as usize;
    let pitch = len / count as f32;
    for i in 0..count {
        let (x0, x1) = (-len * 0.5 + i as f32 * pitch + GAP * 0.5, -len * 0.5 + (i + 1) as f32 * pitch - GAP * 0.5);
        // Some have sunk or been knocked by a wheel.
        let hit = rng.random_bool(0.12);
        let (drop, out) = if hit { (rng.random_range(0.008..0.022), rng.random_range(-0.004..0.02)) } else { (rng.random_range(0.0..0.005), rng.random_range(-0.004..0.004)) };
        let tilt = rng.random_range(-0.004..0.004);
        let tone = rng.random_range(0.82..1.08);
        let worn = rng.random_range(0.016..0.034);
        // Back to front across the top, over the worn edge and down the face.
        let section = [Vec2::new(0.0, 0.0), Vec2::new(0.15 - worn, 0.0), Vec2::new(0.15 - worn * 0.3, -worn * 0.3), Vec2::new(0.15, -worn), Vec2::new(0.155, -0.2)];
        let at = |x: f32, s: Vec2| Vec3::new(x, s.y - drop + if x == x0 { tilt } else { -tilt }, s.x + out);
        for s in section.windows(2) {
            face([at(x0, s[0]), at(x0, s[1]), at(x1, s[1]), at(x1, s[0])], tone);
        }
        for (x, flip) in [(x0, false), (x1, true)] {
            let mut end = [at(x, section[0]), at(x, Vec2::new(0.0, -0.2)), at(x, section[4]), at(x, section[2])];
            if flip {
                end.reverse();
            }
            face(end, tone * 0.6);
        }
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(bevy::mesh::Indices::U32(idx))
        .with_generated_tangents()
        .expect("kerbs have UVs")
}

/// Boxes making up a wall of `len` x `height` with rectangular openings (centre x, width,
/// bottom, top), as (centre, size) in the wall's own (x along, y up) frame.
fn wall_pieces(len: f32, height: f32, openings: &[(f32, f32, f32, f32)]) -> Vec<(Vec2, Vec2)> {
    let mut out = Vec::new();
    let mut x = -len * 0.5;
    let mut ops: Vec<_> = openings.to_vec();
    ops.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (cx, w, bot, top) in ops {
        let (a, b) = (cx - w * 0.5, cx + w * 0.5);
        if a > x + 0.01 {
            out.push((Vec2::new((x + a) * 0.5, height * 0.5), Vec2::new(a - x, height)));
        }
        if bot > 0.01 {
            out.push((Vec2::new(cx, bot * 0.5), Vec2::new(w, bot)));
        }
        if top < height - 0.01 {
            out.push((Vec2::new(cx, (top + height) * 0.5), Vec2::new(w, height - top)));
        }
        x = b;
    }
    if x < len * 0.5 - 0.01 {
        out.push((Vec2::new((x + len * 0.5) * 0.5, height * 0.5), Vec2::new(len * 0.5 - x, height)));
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_street(
    mut commands: Commands,
    terrain: Res<Terrain>,
    world: Res<WorldAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut colliders: ResMut<Colliders>,
    mut camps: ResMut<Camps>,
    mut world_rng: ResMut<WorldRng>,
    mut worn: sf::SurfaceKit,
    mut wires: ResMut<Assets<crate::scans::WireMaterial>>,
) {
    let mut rng = StdRng::seed_from_u64(311);
    let y = terrain.street_y;
    // Ground surfaces are matte, with no normal map: fine grit plus sky specular read as grain
    // on the road at a distance. Keep the image clear.
    let matte = |set: &tx::TexSet, b: f32, mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>| {
        let mut m = tx::material(set, images, b);
        m.normal_map_texture = None;
        m.metallic_roughness_texture = None;
        m.perceptual_roughness = 0.95;
        m.reflectance = 0.2;
        mats.add(m)
    };
    let (asphalt, concrete) = (matte(&tx::ASPHALT, 1.0, &mut mats, &mut images), matte(&tx::CONCRETE, 0.85, &mut mats, &mut images));
    // The road, pavements and yards in 4K with relief, worn and wet (surface.rs). Without the 4K
    // textures the road stays as above.
    let (asphalt, asphalt_m) = worn.set(&sf::TARMAC, sf::Wear::ROAD, &mut mats).unwrap_or((asphalt, 6.0));
    worn.mark_road(&asphalt, ROAD_Z, ROAD_HALF, ZEBRA_X);
    let (paving, paving_m) = worn.set(&sf::FLAGS, sf::Wear::FLAGS, &mut mats).unwrap_or((concrete.clone(), 3.5));
    let (kerb, _) = worn.set(&sf::CONCRETE_CAST, sf::Wear::KERB, &mut mats).unwrap_or((concrete.clone(), 2.0));
    let (yard, yard_m) = worn.set(&sf::CONCRETE_YARD, sf::Wear::PAVING, &mut mats).unwrap_or((concrete.clone(), 2.0));
    // Roofs face the sky too, so they're matte for the same reason (with normal maps, slate
    // sparkled like grain from the air).
    let roofs = vec![
        (matte(&tx::SLATE_GREY, 1.0, &mut mats, &mut images), 3.0),
        (matte(&tx::CLAY_TILES, 0.9, &mut mats, &mut images), 2.5),
        (matte(&tx::MOSSY_TILES, 1.0, &mut mats, &mut images), 3.0),
    ];
    let mut mat = |set: &tx::TexSet, b: f32| mats.add(tx::material(set, &mut images, b));
    let (brick, roof, planks, sheet) =
        (mat(&tx::BRICK, 1.0), mat(&tx::BITUMEN, 1.0), mat(&tx::PLANKS, 0.8), mat(&tx::METAL_SHEET, 0.8));
    // Pinewick is a brick town: seven bricks so no two neighbours match (sizes are metres per
    // texture repeat, set so courses come out at a real 75-90 mm), slate and clay on the
    // pitched roofs, and roller shutters. All Poly Haven scans (CC0).
    let mut bricks = vec![
        (brick.clone(), 2.2),
        (mat(&tx::BRICK_LARGE_RED, 0.95), 0.75),
        (mat(&tx::BRICK_RED, 1.0), 0.8),
        (mat(&tx::BRICK_PALE_MORTAR, 0.95), 0.8),
        (mat(&tx::BRICK_DARK, 1.15), 0.7),
        (mat(&tx::BRICK_YELLOW, 0.9), 0.6),
        (mat(&tx::BRICK_PAINTED, 0.85), 1.2),
    ];
    // With the 4K textures in, six scanned bricks with real relief take over from the first six.
    let scanned = [sf::BRICK_MIXED, sf::BRICK_FACTORY, sf::BRICK_WORN, sf::BRICK_ORANGE, sf::BRICK_OLD, sf::BRICK_WHITE];
    for (slot, set) in bricks.iter_mut().zip(&scanned) {
        let finish = if [sf::BRICK_OLD.id, sf::BRICK_WHITE.id].contains(&set.id) { sf::Wear::WALL_CALM } else { sf::Wear::WALL };
        if let Some(b) = worn.set(set, finish, &mut mats) {
            *slot = b;
        }
    }
    let (painted, painted_m) = bricks[6].clone();
    worn.wear(&painted, painted_m, sf::Wear::RENDER, &mut mats);
    let mut mat = |set: &tx::TexSet, b: f32| mats.add(tx::material(set, &mut images, b));
    let rollers = vec![(mat(&tx::SHUTTER_RUSTY, 0.9), 1.9), (mat(&tx::SHUTTER_PAINTED, 0.9), 2.0)];
    let stucco_base = tx::material(&tx::STUCCO, &mut images, 1.0);
    // Painted render in the soft colours of an English high street (the plaster photo carries
    // the texture; the tint is a flat multiply, so no added noise).
    let render_base = tx::material(&tx::PLASTER, &mut images, 1.0);
    let renders: Vec<_> = [
        [1.0, 0.95, 0.84],  // cream
        [0.86, 0.92, 0.84], // pale sage
        [0.96, 0.91, 0.85], // stone
        [0.85, 0.89, 0.94], // pale blue-grey
        [1.0, 1.0, 0.97],   // off-white
        [1.0, 0.89, 0.83],  // buff pink
    ]
    .iter()
    .map(|t| {
        let mut m = render_base.clone();
        m.base_color = Color::LinearRgba(LinearRgba::rgb(t[0] * 0.55, t[1] * 0.55, t[2] * 0.55));
        mats.add(m)
    })
    .collect();
    // Smooth stucco in seaside-town colours, interleaved with the plaster so neighbours differ.
    let stuccos: Vec<_> = [
        [0.98, 0.9, 0.66],  // butter yellow
        [0.72, 0.86, 0.86], // duck-egg blue
        [0.96, 0.8, 0.78],  // pale pink
        [0.93, 0.93, 0.9],  // chalk white
    ]
    .iter()
    .map(|t| {
        let mut m = stucco_base.clone();
        m.base_color = Color::LinearRgba(LinearRgba::rgb(t[0] * 0.62, t[1] * 0.62, t[2] * 0.62));
        mats.add(m)
    })
    .collect();
    let mut renders: Vec<(Handle<StandardMaterial>, f32)> =
        (0..renders.len().max(stuccos.len())).flat_map(|i| [renders.get(i), stuccos.get(i)]).flatten().map(|m| (m.clone(), RENDER_TEX)).collect();
    for (m, metres) in &renders {
        worn.wear(m, *metres, sf::Wear::RENDER, &mut mats);
    }
    // With the 4K textures in, scanned render in every state: sound and painted, blown and patched,
    // mouldy, and fallen off the brick. Two blocks of flats are bare cast concrete.
    let painted = |t: [f32; 3]| (sf::Set4k { tint: t, ..sf::RENDER_SOUND }, sf::Wear::RENDER);
    let scanned: Vec<_> = [
        painted([1.0, 0.93, 0.72]), // cream
        (sf::CONCRETE_CAST, sf::Wear::CONCRETE_WALL),
        (sf::RENDER_BRICK, sf::Wear::RENDER),
        painted([0.62, 0.74, 0.62]), // sage
        painted([0.80, 0.80, 0.74]), // stone
        (sf::CONCRETE_LAYERS, sf::Wear::CONCRETE_WALL),
        (sf::RENDER_OCHRE, sf::Wear::RENDER),
        painted([0.68, 0.75, 0.80]), // faded blue
        (sf::RENDER_MOULD, sf::Wear::RENDER),
        painted([0.98, 0.76, 0.64]), // buff pink
        (sf::RENDER_BARE, sf::Wear::RENDER),
        painted([1.05, 1.05, 1.0]), // chalk
    ]
    .into_iter()
    .filter_map(|(set, finish)| worn.set(&set, finish, &mut mats))
    .collect();
    if !scanned.is_empty() {
        renders = scanned;
    }
    let plinth = {
        let mut m = render_base.clone();
        m.base_color = Color::LinearRgba(LinearRgba::rgb(0.30, 0.285, 0.26));
        m.normal_map_texture = None;
        mats.add(m)
    };
    let flat = |c: Color, rough: f32, mats: &mut Assets<StandardMaterial>| mats.add(StandardMaterial { base_color: c, perceptual_roughness: rough, reflectance: 0.3, ..default() });
    let upvc = flat(Color::srgb(0.80, 0.80, 0.77), 0.55, &mut mats);
    // Painted timber: slate, bottle green, oxblood, navy, cream and teal fascias; frames in
    // white uPVC, cream, black, dark brown and green.
    let fascias = [[0.13, 0.135, 0.14], [0.16, 0.2, 0.19], [0.25, 0.07, 0.06], [0.06, 0.09, 0.17], [0.72, 0.68, 0.56], [0.05, 0.19, 0.19]]
        .into_iter()
        .map(|c| mats.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: 0.55, reflectance: 0.3, ..default() }))
        .collect();
    let frames = vec![
        upvc.clone(),
        flat(Color::srgb(0.78, 0.74, 0.62), 0.5, &mut mats),
        flat(Color::srgb(0.16, 0.16, 0.165), 0.55, &mut mats),
        flat(Color::srgb(0.19, 0.12, 0.08), 0.6, &mut mats),
        flat(Color::srgb(0.1, 0.2, 0.15), 0.5, &mut mats),
    ];
    let terracotta = flat(Color::srgb(0.46, 0.24, 0.16), 0.85, &mut mats);
    let dark_room = flat(Color::srgb(0.035, 0.033, 0.03), 1.0, &mut mats);
    let curtains = [Color::srgb(0.42, 0.36, 0.28), Color::srgb(0.55, 0.5, 0.42), Color::srgb(0.32, 0.12, 0.1), Color::srgb(0.22, 0.27, 0.32), Color::srgb(0.62, 0.6, 0.55)]
        .into_iter()
        .map(|c| flat(c, 0.95, &mut mats))
        .collect();
    let pipe = mats.add(StandardMaterial { base_color: Color::srgb(0.2, 0.205, 0.2), perceptual_roughness: 0.75, reflectance: 0.3, ..default() });
    let steel = [Color::srgb(0.09, 0.15, 0.11), Color::srgb(0.2, 0.06, 0.05), Color::srgb(0.19, 0.23, 0.26), Color::srgb(0.17, 0.17, 0.17)]
        .into_iter()
        .map(|c| mats.add(StandardMaterial { base_color: c, perceptual_roughness: 0.62, reflectance: 0.3, ..default() }))
        .collect();
    // Striped canvas, faded by years of sun: one stripe pair per texture repeat (0.6 m).
    let awnings = [([46, 78, 58], [214, 206, 182]), ([118, 38, 36], [222, 212, 190]), ([38, 52, 82], [220, 218, 208])]
        .into_iter()
        .map(|(a, c)| {
            use bevy::{
                asset::RenderAssetUsages,
                image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
                render::render_resource::{Extent3d, TextureDimension, TextureFormat},
            };
            let mut data = Vec::with_capacity(64 * 4 * 4);
            for _ in 0..4 {
                for x in 0..64 {
                    let c: [u8; 3] = if x < 32 { a } else { c };
                    data.extend_from_slice(&[c[0], c[1], c[2], 255]);
                }
            }
            let mut img = Image::new(Extent3d { width: 64, height: 4, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
            img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() });
            let tex = images.add(img);
            mats.add(StandardMaterial { base_color_texture: Some(tex), perceptual_roughness: 0.92, reflectance: 0.25, double_sided: true, cull_mode: None, ..default() })
        })
        .collect();
    // Interiors: smooth painted plaster and a ceiling, matte with no normal maps (no sparkle),
    // and a floor to suit each business. Tints are per kind, in `Kind` order.
    let interior = |set: &tx::TexSet, b: f32, normals: bool, images: &mut Assets<Image>| {
        let mut m = tx::material(set, images, b);
        if !normals {
            m.normal_map_texture = None;
        }
        m.reflectance = 0.25;
        m
    };
    let paint_base = interior(&tx::PAINTED_PLASTER, 1.0, false, &mut images);
    let tints = [
        Color::srgb(0.93, 0.90, 0.80), // shop: cream
        Color::srgb(0.80, 0.92, 0.88), // pharmacy: pale mint
        Color::srgb(0.88, 0.84, 0.78), // flats: magnolia
        Color::srgb(0.75, 0.76, 0.76), // garage: grey
        Color::srgb(0.95, 0.85, 0.70), // cafe: warm buttermilk
        Color::srgb(0.90, 0.88, 0.76), // cottage: old ivory
    ];
    let paint = tints.map(|t| {
        let mut m = paint_base.clone();
        m.base_color = t;
        mats.add(m)
    });
    let ceiling = {
        let m = interior(&tx::CEILING, 1.3, false, &mut images);
        mats.add(m)
    };
    let mut floor = |set: &tx::TexSet, b: f32, tex_m: f32| {
        let m = interior(set, b, true, &mut images);
        (mats.add(m), tex_m)
    };
    let floors = [
        floor(&tx::SHOP_TILES, 0.9, 2.4),
        floor(&tx::WARM_TILES, 0.95, 2.4),
        floor(&tx::LAMINATE, 0.85, 2.0),
        floor(&tx::GARAGE_FLOOR, 0.8, 3.0),
        floor(&tx::CHECKER_TILES, 0.85, 2.6),
        floor(&tx::LAMINATE, 0.75, 2.0),
    ];
    let frame = mats.add(StandardMaterial { base_color: Color::srgb(0.30, 0.31, 0.32), perceptual_roughness: 0.5, metallic: 0.5, ..default() });
    // Weeds: the lightest grass clumps from the forest scan set.
    let weeds: Vec<Handle<Mesh>> = m::parts(&m::GRASS, |n| n.contains("LOD0"))
        .into_iter()
        .filter(|(n, g)| !n.contains("large") && g.indices().map_or(0, |i| i.len()) < 3000)
        .map(|(_, g)| meshes.add(g))
        .collect();
    let mats_weeds = mats.add(m::material(&m::GRASS.tex, &mut images, Color::LinearRgba(LinearRgba::rgb(2.2, 2.3, 1.6))));
    let mut signs = HashMap::new();
    for (name, png) in SIGN_PNGS {
        use bevy::{
            asset::RenderAssetUsages,
            image::{CompressedImageFormats, ImageSampler, ImageType},
        };
        if let Ok(img) = Image::from_buffer(png, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD) {
            let tex = images.add(img);
            signs.insert(*name, mats.add(StandardMaterial { base_color_texture: Some(tex), perceptual_roughness: 0.75, reflectance: 0.3, ..default() }));
        }
    }
    // Weathering stains: white with the stain in alpha, tinted a sooty grey-brown here.
    let (streaks, grime) = {
        use bevy::{
            asset::RenderAssetUsages,
            image::{CompressedImageFormats, ImageAddressMode, ImageSampler, ImageSamplerDescriptor, ImageType},
        };
        let mut stain = |png: &[u8], c: Color| {
            let sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() });
            let img = Image::from_buffer(png, ImageType::Extension("png"), CompressedImageFormats::NONE, true, sampler, RenderAssetUsages::RENDER_WORLD).expect("weather decal");
            mats.add(StandardMaterial { base_color: c, base_color_texture: Some(images.add(img)), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.15, ..default() })
        };
        (
            stain(include_bytes!("../assets/textures/weather/streaks.png"), Color::srgb(0.17, 0.16, 0.14)),
            stain(include_bytes!("../assets/textures/weather/base.png"), Color::srgb(0.2, 0.18, 0.15)),
        )
    };
    let skirting = mats.add(StandardMaterial { base_color: Color::srgb(0.16, 0.14, 0.12), perceptual_roughness: 0.55, ..default() });
    let indoor = indoor_cubemap(&mut images);
    let glass = mats.add(StandardMaterial {
        base_color: Color::srgba(0.42, 0.50, 0.50, 0.16),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.06,
        reflectance: 0.6,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let scans = Scans::load(&mut worn, &mut mats, &mut meshes, &mut images);
    let ironwork: HashMap<&str, _> = [("manhole", 0.8), ("inspection", 0.7), ("gully", 0.56)]
        .into_iter()
        .map(|(name, size)| {
            // Dulled by the wet, and not mirror-bright metal under a white sky.
            let cover = StandardMaterial { alpha_mode: AlphaMode::Mask(0.5), base_color: Color::srgb(0.36, 0.37, 0.38), metallic: 0.25, ..worn.scan(&format!("textures/street/{name}")) };
            let flat = Plane3d::default().mesh().size(size, size).build().with_generated_tangents().expect("a plane has UVs");
            (name, (meshes.add(flat), mats.add(cover)))
        })
        .collect();
    let mut props = HashMap::new();
    let mut add_prop = |name: &'static str, src: &m::ModelSrc, filter: &dyn Fn(&str) -> bool, h: Option<f32>, tint: Color| {
        let (mesh, size) = prop(src, filter, h);
        props.insert(name, (meshes.add(mesh), mats.add(m::material(&src.tex, &mut images, tint)), size));
    };
    add_prop("barrier", &m::ROAD_BARRIER, &|_| true, None, Color::WHITE);
    add_prop("bin", &m::TRASH_CAN, &|n| n.contains("rust"), None, Color::WHITE);
    add_prop("utility", &m::UTILITY_BOX, &|_| true, None, Color::WHITE);
    add_prop("hydrant", &m::HYDRANT, &|n| n.contains("aged"), None, Color::WHITE);
    add_prop("tyre", &m::TYRE, &|_| true, None, Color::WHITE);
    add_prop("shelves", &m::SHELVES, &|_| true, Some(1.9), Color::WHITE);
    add_prop("drawers", &m::DRAWERS, &|_| true, None, Color::WHITE);
    add_prop("box", &m::CARDBOARD, &|_| true, None, Color::WHITE);
    add_prop("barrel", &m::BARREL, &|_| true, None, Color::WHITE);
    add_prop("shutter", &m::SHUTTER, &|n| !n.contains("graffiti"), None, Color::WHITE);
    add_prop("till", &m::TILL, &|_| true, None, Color::WHITE);
    for (name, node) in [("milk", "long_life_food_milk"), ("tomatoes", "long_life_food_tomatoes"), ("beans", "long_life_food_beans"), ("sardines", "long_life_food_sardines")] {
        add_prop(name, &m::TINNED_FOOD, &move |n| n == node, None, Color::WHITE);
    }
    add_prop("medbox", &m::MED_BOX, &|_| true, None, Color::WHITE);
    add_prop("tube_light", &m::TUBE_LIGHT, &|n| n.ends_with("_d"), None, Color::WHITE);
    add_prop("low_table", &m::LOW_TABLE, &|_| true, None, Color::WHITE);
    add_prop("crate", &m::PLASTIC_CRATE, &|_| true, None, Color::WHITE);
    add_prop("toolbox", &m::TOOLBOX, &|_| true, None, Color::WHITE);
    add_prop("jerrycan", &m::JERRYCAN, &|_| true, None, Color::WHITE);
    add_prop("desk", &m::DESK, &|_| true, None, Color::WHITE);
    add_prop("sofa", &m::SOFA, &|_| true, None, Color::WHITE);
    add_prop("trash_bag", &m::TRASH_BAG, &|_| true, None, Color::WHITE);
    add_prop("rusty_can", &m::RUSTY_CAN, &|_| true, None, Color::WHITE);
    add_prop("aircon", &m::AIRCON, &|n| n == "exterior_aircon_unit", None, Color::WHITE);
    add_prop("wall_lamp", &m::WALL_LAMP, &|_| true, None, Color::WHITE);
    add_prop("cafe_chair", &m::CAFE_CHAIRS, &|n| n.ends_with("_chair_01"), None, Color::WHITE);
    add_prop("cafe_table", &m::CAFE_TABLE, &|n| n.ends_with("_table"), None, Color::WHITE);
    add_prop("tool_chest", &m::TOOL_CHEST, &|_| true, None, Color::WHITE);
    add_prop("safe", &m::SAFE, &|_| true, None, Color::WHITE);
    add_prop("cupboard", &m::CUPBOARD, &|_| true, Some(1.9), Color::WHITE);
    add_prop("sideboard", &m::SIDEBOARD, &|_| true, None, Color::WHITE);
    add_prop("stash", &m::STASH_CRATE, &|_| true, None, Color::WHITE);
    add_prop("suitcase", &m::SUITCASE, &|n| n.starts_with("vintage_suitcase_01"), None, Color::WHITE);
    add_prop("security_light", &m::SECURITY_LIGHT, &|n| n == "security_light", None, Color::WHITE);
    add_prop("gas", &m::GAS_BOTTLE, &|_| true, None, Color::WHITE);
    add_prop("stepladder", &m::STEPLADDER, &|_| true, None, Color::WHITE);
    let mil = {
        let mesh = world.mil_crate.clone();
        (mesh, world.mil_crate_mat.clone(), Vec3::new(1.2, 0.55, 0.62))
    };
    props.insert("weapon_crate", mil);
    let kit = Kit { concrete, roof, bricks, roofs, fascias, frames, rollers, terracotta, planks, sheet, paint, floors, ceiling, frame, glass, skirting, signs, renders, upvc, dark_room, curtains, pipe, awnings, steel, streaks, grime, plinth, indoor, boxes: HashMap::new(), props };
    let mut b = Builder { commands: &mut commands, meshes: &mut meshes, colliders: &mut colliders, kit };
    let len = X1 - X0;
    let mid = (X0 + X1) * 0.5;

    // Road and pavements with kerbs.
    let k = asphalt.clone();
    b.slab(Vec3::new(mid, y - 0.1, ROAD_Z), Vec3::new(len + 8.0, 0.24, ROAD_HALF * 2.0), 0.0, k, asphalt_m, false);
    for s in [-1.0, 1.0] {
        let z = ROAD_Z + s * (ROAD_HALF + WALK * 0.5);
        b.slab(Vec3::new(mid, y + 0.0, z), Vec3::new(len, 0.3, WALK), 0.0, paving.clone(), paving_m, true);
    }
    let top = y + 0.02;
    for s in [-1.0, 1.0] {
        // The kerb's face stands a little proud of the pavement slab behind it.
        let at = Vec3::new(mid, y + 0.156, ROAD_Z + s * (ROAD_HALF + 0.135));
        let mesh = kerb_mesh(len, &mut rng);
        b.commands.spawn((Mesh3d(b.meshes.add(mesh)), MeshMaterial3d(kerb.clone()), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(if s > 0.0 { PI } else { 0.0 }))));
    }
    // Ironwork let into the ground: manholes down the lanes, square covers in the pavement, and a
    // drain in the gutter every so often.
    for (name, spots) in [
        ("manhole", vec![(-41.0, 1.5), (-14.2, -1.9), (9.0, 1.7), (30.5, -1.6)]),
        ("inspection", vec![(-33.0, 5.3), (-5.5, -5.4), (15.5, 5.2)]),
        ("gully", (0..6).flat_map(|i| [(X0 + 8.0 + i as f32 * 17.0, 1.0), (X0 + 15.0 + i as f32 * 17.0, -1.0)]).filter(|g| g.0 < X1).map(|(x, s)| (x, s * (ROAD_HALF - 0.27))).collect()),
    ] {
        let (mesh, mat) = ironwork[name].clone();
        for (i, (x, dz)) in spots.into_iter().enumerate() {
            let h = if name == "inspection" { y + 0.15 } else { top };
            // Drains sit square to the kerb; round covers whichever way they were dropped back.
            let yaw = if name == "manhole" { i as f32 * 1.9 } else if dz > 0.0 { PI } else { 0.0 };
            b.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(x, h + 0.004, ROAD_Z + dz).with_rotation(Quat::from_rotation_y(yaw)), bevy::light::NotShadowCaster));
        }
    }

    // Rubbish: bin bags piled by the bins and in doorways, rusty cans in the gutters.
    for (bx, side) in [(-52.0, -1.0), (-36.5, 1.0), (-25.0, -1.0), (-8.0, 1.0), (8.5, -1.0), (22.0, 1.0), (-16.5, -1.0), (33.0, 1.0)] {
        let base = Vec3::new(bx, y + 0.15, ROAD_Z + side * (ROAD_HALF + WALK - 0.45));
        for i in 0..rng.random_range(2..5) {
            let off = Vec3::new(rng.random_range(-0.9..0.9) + 0.6 * i as f32 - 0.6, 0.0, rng.random_range(-0.25..0.25));
            let yaw = rng.random_range(0.0..6.28);
            b.decor("trash_bag", base + off + Vec3::X * 0.8, Quat::from_rotation_y(yaw), rng.random_range(0.85..1.15));
        }
    }
    for _ in 0..34 {
        let side = if rng.random_bool(0.5) { -1.0 } else { 1.0 };
        let gutter = rng.random_bool(0.6);
        let z = if gutter { ROAD_Z + side * rng.random_range(ROAD_HALF - 0.4..ROAD_HALF - 0.1) } else { ROAD_Z + side * rng.random_range(ROAD_HALF + 0.3..ROAD_HALF + WALK - 0.2) };
        let h = if gutter { top } else { y + 0.15 };
        let at = Vec3::new(rng.random_range(X0 + 1.0..X1 - 1.0), h, z);
        // Most lie on their side.
        let rot = Quat::from_rotation_y(rng.random_range(0.0..6.28)) * if rng.random_bool(0.75) { Quat::from_rotation_z(PI * 0.5) } else { Quat::IDENTITY };
        b.decor("rusty_can", at + if rng.random_bool(0.75) { Vec3::Y * 0.06 } else { Vec3::ZERO }, rot, 1.0);
    }

    // Weeds along the foot of the walls and in the kerb.
    let weed_mat = mats_weeds;
    for _ in 0..110 {
        let side = if rng.random_bool(0.5) { -1.0 } else { 1.0 };
        let (z, h) = if rng.random_bool(0.55) {
            (if side > 0.0 { NORTH_FRONT - 0.15 } else { SOUTH_FRONT + 0.15 }, y + 0.15)
        } else {
            (ROAD_Z + side * (ROAD_HALF + 0.08), top)
        };
        let at = Vec3::new(rng.random_range(X0 + 0.5..X1 - 0.5), h, z);
        let mesh = weeds[rng.random_range(0..weeds.len())].clone();
        b.commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(weed_mat.clone()),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(rng.random_range(0.0..6.28))).with_scale(Vec3::splat(rng.random_range(1.4..2.4))),
            bevy::light::NotShadowCaster,
        ));
    }

    // Back yards: a concrete apron behind each row.
    for z in [SOUTH_FRONT - DEPTH - 0.5, NORTH_FRONT + DEPTH + 0.5] {
        b.slab(Vec3::new(mid, y - 0.12, z), Vec3::new(len, 0.24, 1.0), 0.0, yard.clone(), yard_m, false);
    }

    // Buildings.
    let mut nth = [0usize; 6];
    let (mut bricks, mut renders, mut pitched) = (0, 0, 0);
    for (i, pl) in PLOTS.iter().filter(|p| p.w > 0.0).enumerate() {
        // Each building its own look: walls in turn through the bricks or the renders (so
        // neighbours never match), a pitched roof on three in five, its own fascia and frames.
        let (wall, tex) = if pl.brick {
            bricks += 1;
            b.kit.bricks[(bricks - 1) % b.kit.bricks.len()].clone()
        } else {
            renders += 1;
            b.kit.renders[(renders - 1) % b.kit.renders.len()].clone()
        };
        let look = Look {
            wall,
            tex,
            roof: matches!(i % 5, 0 | 2 | 3).then(|| {
                pitched += 1;
                b.kit.roofs[(pitched - 1) % b.kit.roofs.len()].clone()
            }),
            fascia: b.kit.fascias[(i * 5 + 2) % b.kit.fascias.len()].clone(),
            frame: b.kit.frames[(i * 2 + 1) % b.kit.frames.len()].clone(),
            rollers: i % 3 == 1,
        };
        building(&mut b, pl, street_site(pl), nth[pl.kind as usize], &look, y, &mut rng, &mut world_rng.0);
        nth[pl.kind as usize] += 1;
    }

    // Power poles down the north pavement, every other one with a street lamp (dead: the power's
    // long gone), and the cables still up between them.
    let wire = wires.add(crate::scans::wire_material(WIRE_R));
    let poles: Vec<Vec3> = (0..7).map(|i| Vec3::new(X0 + 5.0 + i as f32 * 14.8, y + 0.15, ROAD_Z + ROAD_HALF + 0.55)).collect();
    for (i, at) in poles.iter().enumerate() {
        // The lamp reaches out over the road (its arm runs along the model's +Z).
        let id = if i % 2 == 0 { "pole_lamp" } else { "pole" };
        scans.stand(b.commands, b.colliders, id, *at, PI, Vec3::new(0.34, 6.6, 0.3));
    }
    for (n, w) in poles.windows(2).enumerate() {
        for (i, (h, z)) in crate::scans::WIRES.iter().enumerate() {
            // One came down years ago.
            if (n * 5 + i) % 11 == 7 {
                continue;
            }
            let off = Vec3::new(0.0, *h, -z);
            let mesh = b.meshes.add(crate::scans::cable(w[0] + off, w[1] + off, 0.38 + 0.05 * ((n * 3 + i * 2) % 4) as f32, WIRE_R));
            b.commands.spawn((Mesh3d(mesh), MeshMaterial3d(wire.clone()), Transform::default(), bevy::light::NotShadowCaster));
        }
    }

    // Abandoned vehicles, all searchable: parked along the kerbs, stopped at the checkpoint, and
    // two burnt out where they stood. (Which, metres along the road, metres off the centre line,
    // turn from nose-east.)
    let cars: &[(&str, f32, f32, f32)] = &[
        ("sedan_a", -48.0, -2.45, 0.05),
        ("pirozhok", -37.5, 2.5, PI - 0.04),
        ("burned_a", -28.5, -1.7, 0.42),
        ("fiat", -21.0, 2.55, 0.03),
        ("sedan_b", -2.5, -2.4, PI - 0.06),
        ("pickup", 5.2, -2.35, 0.05),
        ("van", 11.8, 2.35, 0.02),
        ("bmw", 21.0, 2.5, PI + 0.03),
        ("crashed", 26.5, -1.6, 0.5),
        ("burned_b", 35.8, 2.2, -0.35),
    ];
    for &(id, x, dz, turn) in cars {
        scans.car(b.commands, b.colliders, id, Vec3::new(x, y + 0.02, ROAD_Z + dz), turn - PI * 0.5, Vec3::Y, &mut world_rng.0);
    }
    // More of them out of town: pulled up along the village lanes, and one that never made it up
    // the dirt track. (Which, share of the way along, metres right of the middle, turn from the
    // way the path runs.)
    let mut wrecks: Vec<(&str, Vec2, Vec2, f32)> = vec![];
    let mut leave = |id, path: &[Vec2], t: f32, side: f32, turn: f32| {
        let (at, dir) = crate::village::along(path, t);
        wrecks.push((id, at + Vec2::new(-dir.y, dir.x) * side, dir, turn));
    };
    leave("burned_b", &TRACK, 0.46, 2.6, 0.55);
    if let [ashcombe, thornby] = &crate::village::VILLAGES[..] {
        leave("sedan_b", &ashcombe.lane, 0.3, 1.45, 0.06);
        leave("van", &ashcombe.lane, 0.72, -1.0, PI - 0.05);
        leave("crashed", &ashcombe.track, 0.55, -2.5, 0.7);
        leave("pickup", &thornby.lane, 0.33, -1.45, 0.04);
        leave("fiat", &thornby.lane, 0.68, 1.45, PI + 0.07);
        leave("burned_a", &thornby.track, 0.4, 2.6, -0.6);
    }
    for (id, at, dir, turn) in wrecks {
        let yaw = f32::atan2(-dir.x, -dir.y) - turn;
        let ground = terrain.normal(at.x, at.y);
        scans.car(b.commands, b.colliders, id, Vec3::new(at.x, terrain.height(at.x, at.y), at.y), yaw, ground, &mut world_rng.0);
    }
    // Skips behind the shops.
    for (x, z, turn) in [(-50.0, Z0 - 0.4, 0.06), (3.5, Z0 - 0.5, -0.08), (-24.0, Z1 + 0.5, PI + 0.05)] {
        let at = Vec3::new(x, terrain.height(x, z), z);
        let e = scans.stand(b.commands, b.colliders, "dumpster", at, turn, Vec3::new(1.95, 1.45, 1.15));
        b.commands.entity(e).insert((
            LootBox::filled("Dumpster", 5, 3, roll_loot(LootTable::Scav, &mut world_rng.0)),
            Interactable { kind: Interact::Loot, label: "Search dumpster".into(), radius: 0.9 },
        ));
    }

    // Scav checkpoint at the east end: barriers across the road, weapon crates behind.
    for (dz, yaw) in [(-3.0, 0.1), (-0.9, -0.05), (2.6, 0.08)] {
        b.place("barrier", Vec3::new(X1 - 9.0, y + 0.02, ROAD_Z + dz), PI * 0.5 + yaw, None, &mut rng);
    }
    for (dz, dx) in [(-1.6, 3.0), (1.4, 3.6)] {
        b.place("weapon_crate", Vec3::new(X1 - 9.0 + dx, y + 0.02, ROAD_Z + dz), 0.3 * dz, Some(("Weapon crate", 6, 4, LootTable::Military, 0.9)), &mut world_rng.0);
    }
    b.place("barrel", Vec3::new(X1 - 6.5, y + 0.02, ROAD_Z + 0.2), 0.0, None, &mut rng);
    b.place("stash", Vec3::new(X1 - 5.2, y + 0.02, ROAD_Z - 2.4), 1.4, Some(("Scav stash", 5, 3, LootTable::Stash, 0.9)), &mut world_rng.0);
    // Roadblock at the west end, older and half cleared.
    for (dz, yaw) in [(-2.4, 0.35), (1.8, -0.2)] {
        b.place("barrier", Vec3::new(X0 + 6.0, y + 0.02, ROAD_Z + dz), PI * 0.5 + yaw, None, &mut rng);
    }

    // Kerbside clutter: bins (searchable), hydrants, utility boxes, tyres.
    let walk_y = y + 0.15;
    for (bx, side) in [(-52.0, -1.0), (-36.5, 1.0), (-25.0, -1.0), (-8.0, 1.0), (8.5, -1.0), (22.0, 1.0)] {
        let at = Vec3::new(bx, walk_y, ROAD_Z + side * (ROAD_HALF + WALK - 0.6));
        b.place("bin", at, rng.random_range(-0.4..0.4), Some(("Bin", 3, 2, LootTable::Scav, 0.6)), &mut world_rng.0);
    }
    for (hx, side) in [(-40.0, -1.0), (10.0, 1.0)] {
        b.place("hydrant", Vec3::new(hx, walk_y, ROAD_Z + side * (ROAD_HALF + 0.5)), PI * 0.5 * side, None, &mut rng);
    }
    for (ux, side) in [(-30.5, 1.0), (-1.5, -1.0), (24.5, -1.0)] {
        b.place("utility", Vec3::new(ux, walk_y, ROAD_Z + side * (ROAD_HALF + WALK - 0.35)), if side > 0.0 { PI } else { 0.0 }, None, &mut rng);
    }
    for _ in 0..7 {
        let at = Vec3::new(rng.random_range(X0 + 2.0..X1 - 2.0), y + 0.02, ROAD_Z + rng.random_range(-3.5..3.5));
        if rng.random_bool(0.5) {
            // Dumped tyres lie flat, one to three high (standing ones looked about to roll away).
            let n = rng.random_range(1..4);
            for i in 0..n {
                let rot = Quat::from_rotation_y(rng.random_range(0.0..6.28)) * Quat::from_rotation_x(PI * 0.5);
                let shift = Vec3::new(rng.random_range(-0.06..0.06), 0.0, rng.random_range(-0.06..0.06));
                b.decor("tyre", at + shift + Vec3::Y * (0.08 + 0.16 * i as f32) - rot * Vec3::Y * 0.3, rot, 1.0);
            }
            let e = b.commands.spawn((Transform::from_translation(at), Name::new("tyres"))).id();
            b.colliders.add(Collider { entity: e, pos: at + Vec3::Y * 0.08 * n as f32, shape: Shape::Box { half: Vec3::new(0.3, 0.08 * n as f32, 0.3), yaw: 0.0 }, kind: ColKind::Prop, solid: true });
        } else {
            b.place("box", at, rng.random_range(0.0..6.28), None, &mut rng);
        }
    }

    // Scavs hang out here: two camp points along the road, each with a fire going in an oil drum.
    for (x, dx, dz) in [(-30.0, 2.6, 2.3), (14.0, -2.2, -2.4)] {
        let at = Vec3::new(x + dx, y + 0.02, ROAD_Z + dz);
        b.place("barrel", at, x, None, &mut rng);
        let top = at + Vec3::Y * b.kit.props["barrel"].2.y;
        let e = b.commands.spawn((Name::new("Barrel fire"), Transform::from_translation(top), Visibility::default())).id();
        crate::fire::burn(b.commands, &world.fire, e, top, 0.6);
        camps.0.push(Vec3::new(x, y, ROAD_Z));
    }

    // The villages (village.rs): cottages, a village shop and sometimes a garage facing each
    // other across a lane, built from the same kit and carrying on through its bricks, renders
    // and roofs so no two match. Cottages get a low front-garden wall in their own finish.
    // (Left out while filming trailer footage, which doesn't go there: the renderer here is
    // already near its memory limit.)
    let villages = if crate::trailer::active() { &[][..] } else { &crate::village::VILLAGES[..] };
    let mut i = 0;
    for (v, &vy) in villages.iter().zip(&terrain.village_ys) {
        for c in &v.cottages {
            let kind = match c.kind {
                crate::village::Use::Shop => Kind::Shop,
                crate::village::Use::Garage => Kind::Garage,
                crate::village::Use::Cottage => Kind::House,
            };
            let pl = Plot { x0: 0.0, w: c.w, north: c.north, floors: c.floors, brick: c.brick, kind };
            let (wall, tex) = if c.brick {
                bricks += 1;
                b.kit.bricks[(bricks - 1) % b.kit.bricks.len()].clone()
            } else {
                renders += 1;
                b.kit.renders[(renders - 1) % b.kit.renders.len()].clone()
            };
            pitched += 1;
            let look = Look {
                wall: wall.clone(),
                tex,
                roof: Some(b.kit.roofs[(pitched - 1) % b.kit.roofs.len()].clone()),
                fascia: b.kit.fascias[(i * 3 + 1) % b.kit.fascias.len()].clone(),
                frame: b.kit.frames[(i * 2) % b.kit.frames.len()].clone(),
                rollers: false,
            };
            building(&mut b, &pl, v.site(c), nth[kind as usize], &look, vy, &mut rng, &mut world_rng.0);
            nth[kind as usize] += 1;
            if kind == Kind::House {
                garden_wall(&mut b, v, c, vy, &wall, tex);
            }
            i += 1;
        }
        let spot = v.scav_spot();
        camps.0.push(Vec3::new(spot.x, vy, spot.y));
    }
}

/// A low wall round a cottage's front garden: along the lane with a gap at the front door's
/// path, and back to the house at both ends, capped with concrete.
fn garden_wall(b: &mut Builder, v: &crate::village::Village, c: &crate::village::Cottage, y: f32, mat: &Handle<StandardMaterial>, tex: f32) {
    let (front, yaw) = v.site(c);
    let rot = Quat::from_rotation_y(yaw);
    let at = |l: Vec3| Vec3::new(front.x, y, front.y) + rot * l;
    let (h, t) = (0.75, 0.24);
    let len = c.w + 1.0;
    let z = -crate::village::GARDEN + 0.25;
    let door_x = -c.w * 0.5 + 1.5;
    let coping = b.kit.concrete.clone();
    for (cxy, size) in wall_pieces(len, h, &[(door_x, 1.2, 0.0, h)]) {
        b.slab(at(Vec3::new(cxy.x, cxy.y, z)), Vec3::new(size.x, size.y, t), yaw, mat.clone(), tex, true);
        b.slab(at(Vec3::new(cxy.x, h + 0.03, z)), Vec3::new(size.x + 0.04, 0.06, t + 0.08), yaw, coping.clone(), 3.0, false);
    }
    // The side walls run back from the front corners to the house.
    let side_len = -z;
    for s in [-1.0, 1.0] {
        let x = s * (len * 0.5 - t * 0.5);
        b.slab(at(Vec3::new(x, h * 0.5, z * 0.5)), Vec3::new(t, h, side_len), yaw, mat.clone(), tex, true);
        b.slab(at(Vec3::new(x, h + 0.03, z * 0.5)), Vec3::new(t + 0.08, 0.06, side_len), yaw, coping.clone(), 3.0, false);
    }
}

/// Shop signs, made by `tools/make_signs.py` (1536 x 128, 12:1).
const SIGN_PNGS: &[(&str, &[u8])] = &[
    ("market", include_bytes!("../assets/signs/market.png")),
    ("groceries", include_bytes!("../assets/signs/groceries.png")),
    ("pharmacy", include_bytes!("../assets/signs/pharmacy.png")),
    ("chemist", include_bytes!("../assets/signs/chemist.png")),
    ("cafe", include_bytes!("../assets/signs/cafe.png")),
    ("coffee", include_bytes!("../assets/signs/coffee.png")),
    ("auto", include_bytes!("../assets/signs/auto.png")),
    ("tyres", include_bytes!("../assets/signs/tyres.png")),
    ("garage", include_bytes!("../assets/signs/garage.png")),
];

/// Which sign the `nth` building of a kind gets.
fn sign_for(kind: Kind, nth: usize) -> Option<&'static str> {
    let list: &[&str] = match kind {
        Kind::Shop => &["market", "groceries"],
        Kind::Pharmacy => &["pharmacy", "chemist"],
        Kind::Cafe => &["cafe", "coffee"],
        Kind::Garage => &["auto", "tyres", "garage"],
        Kind::Flats | Kind::House => &[],
    };
    (!list.is_empty()).then(|| list[nth % list.len()])
}

/// Marks the light probe that lights a room: the sky's light reaches inside only through the
/// door and windows, so rooms get a dimmer, warmer ambient than the open street.
#[derive(Component)]
pub struct InteriorLight;

/// A tiny cube map for indoor ambient light: one soft warm grey, so it needs no filtering for
/// diffuse light or reflections.
pub(crate) fn indoor_cubemap(images: &mut Assets<Image>) -> Handle<Image> {
    use bevy::{
        asset::RenderAssetUsages,
        render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
    };
    // One warm grey on every face: diffuse light that's the same from all sides (the same
    // whichever way the cube map's faces are oriented).
    let c = [0.72, 0.68, 0.62];
    let faces = [c; 6];
    let n = 8u32;
    let mut data = Vec::with_capacity((n * n * 6 * 4) as usize);
    for f in faces {
        for _ in 0..n * n {
            data.extend(f.iter().map(|c| (c * 255.0) as u8));
            data.push(255);
        }
    }
    let mut img = Image::new(Extent3d { width: n, height: n, depth_or_array_layers: 6 }, TextureDimension::D2, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    images.add(img)
}

/// Indoor ambient follows the daylight outside (and goes dark at night).
pub fn interior_light(exposure: Res<crate::sky::ExposureState>, clock: Res<crate::sky::DayClock>, mut probes: Query<&mut EnvironmentMapLight, With<InteriorLight>>) {
    let lux = if clock.is_night() { 0.0 } else { exposure.daylight };
    // Roughly half the open sky's ambient: dimmer than the street, still readable without a torch.
    let level = lux * 0.075 + 2.0;
    for mut p in &mut probes {
        if (p.intensity - level).abs() > 0.5 {
            p.intensity = level;
        }
    }
}

/// Heights of the shelf boards in the scaled steel shelving unit (1.9 m tall, 0.97 x 0.45 m).
const SHELF_LEVELS: [f32; 5] = [0.101, 0.55, 1.0, 1.449, 1.898];
const SHELF_W: f32 = 0.97;

/// Goods sitting on one shelving unit standing at `pos` (world), turned by `yaw`. Shelves are
/// part-ransacked: some boards are bare, and there are gaps where things were taken.
fn stock(b: &mut Builder, pos: Vec3, yaw: f32, goods: &[&'static str], fill: f64, rng: &mut StdRng) {
    let rot = Quat::from_rotation_y(yaw);
    for (i, level) in SHELF_LEVELS.iter().enumerate() {
        if !rng.random_bool(fill) {
            continue;
        }
        let top = i == SHELF_LEVELS.len() - 1;
        let mut x = -SHELF_W * 0.5 + 0.04;
        let mut tries = 0;
        while tries < 12 {
            tries += 1;
            let name = goods[rng.random_range(0..goods.len())];
            let size = b.kit.props[name].2;
            if !top && size.y > 0.42 {
                continue;
            }
            let (along, across) = if size.z > 0.42 { (size.z, size.x) } else { (size.x, size.z) };
            if x + along > SHELF_W * 0.5 - 0.03 {
                break;
            }
            if rng.random_bool(0.78) {
                let turn = if size.z > 0.42 { PI * 0.5 } else { 0.0 } + if rng.random_bool(0.5) { 0.0 } else { PI } + rng.random_range(-0.12..0.12);
                let slack = ((0.42 - across) * 0.5).max(0.0);
                let l = Vec3::new(x + along * 0.5, level + 0.004, rng.random_range(-slack..=slack));
                b.decor(name, pos + rot * l, rot * Quat::from_rotation_y(turn), 1.0);
            }
            x += along + rng.random_range(0.015..0.05);
        }
    }
}

/// One building on a plot: shell, openings, roof, sign, its interior finish and its furniture.
/// How one building looks: its wall finish (and metres per texture repeat), a pitched roof's
/// covering if it has one (flat behind a parapet otherwise), the fascia paint over the shop,
/// the window frame paint, and whether its shop windows have roller shutters.
struct Look {
    wall: Handle<StandardMaterial>,
    tex: f32,
    roof: Option<(Handle<StandardMaterial>, f32)>,
    fascia: Handle<StandardMaterial>,
    frame: Handle<StandardMaterial>,
    rollers: bool,
}

/// The centre of a street plot's front wall and its facing (see `building`).
fn street_site(pl: &Plot) -> (Vec2, f32) {
    let (front_z, yaw) = if pl.north { (NORTH_FRONT, 0.0) } else { (SOUTH_FRONT, PI) };
    (Vec2::new(pl.x0 + pl.w * 0.5, front_z), yaw)
}

/// `site`: the centre of the front wall (x, z) and the yaw that turns the building's local +Z
/// into it from the front.
#[allow(clippy::too_many_arguments)]
fn building(b: &mut Builder, pl: &Plot, site: (Vec2, f32), nth: usize, look: &Look, y: f32, rng: &mut StdRng, loot_rng: &mut StdRng) {
    let floor = y + 0.18;
    let (front, yaw) = site;
    let origin = Vec3::new(front.x, floor, front.y);
    let rot = Quat::from_rotation_y(yaw);
    // Local frame: x along the street, z into the building (0 = street face), y up from the floor.
    let at = |l: Vec3| origin + rot * l;
    let w = pl.w;
    let height = STOREY * pl.floors as f32;
    let wall_mat = look.wall.clone();
    let tex = look.tex;
    // This building's window frames (the kit's uPVC stands in for them while it's built).
    let upvc = std::mem::replace(&mut b.kit.upvc, look.frame.clone());
    let c = b.kit.concrete.clone();
    let k = pl.kind as usize;

    // Floor slab (its top is the shop floor) and ceiling / roof.
    let (floor_mat, floor_tex) = b.kit.floors[k].clone();
    let shop = b.slab(at(Vec3::new(0.0, -0.25, DEPTH * 0.5)), Vec3::new(w, 0.5, DEPTH), yaw, floor_mat, floor_tex, true);
    use crate::ground::Ground;
    b.colliders.paint(shop, [Ground::Tile, Ground::Tile, Ground::Wood, Ground::Concrete, Ground::Tile, Ground::Wood][k]);
    for f in 1..pl.floors {
        b.slab(at(Vec3::new(0.0, STOREY * f as f32, DEPTH * 0.5)), Vec3::new(w - 0.1, 0.25, DEPTH - 0.1), yaw, c.clone(), 3.0, true);
    }
    let r = b.kit.roof.clone();
    b.slab(at(Vec3::new(0.0, height + 0.1, DEPTH * 0.5)), Vec3::new(w, 0.25, DEPTH), yaw, r, 4.0, true);
    // Roofline: a parapet of varied height in the wall's own finish, a stone coping on top, and a
    // moulded cornice under it (two stepped bands), so neighbours don't line up like boxes.
    let par_h = rng.random_range(0.35..1.1_f32);
    if let Some((roof_mat, roof_tex)) = &look.roof {
        pitched_roof(b, &at, rot, w, height, &wall_mat, tex, roof_mat.clone(), *roof_tex, rng);
    } else {
        b.slab(at(Vec3::new(0.0, height + 0.2 + par_h * 0.5, -0.0)), Vec3::new(w, par_h, 0.3), yaw, wall_mat.clone(), tex, false);
        b.slab(at(Vec3::new(0.0, height + 0.24 + par_h, -0.04)), Vec3::new(w + 0.12, 0.08, 0.42), yaw, c.clone(), 3.0, false);
    }
    b.slab(at(Vec3::new(0.0, height + 0.08, -0.1)), Vec3::new(w + 0.1, 0.16, 0.2), yaw, c.clone(), 3.0, false);
    b.slab(at(Vec3::new(0.0, height - 0.06, -0.05)), Vec3::new(w + 0.04, 0.12, 0.1), yaw, c.clone(), 3.0, false);
    if pl.floors > 1 {
        // String course between the floors.
        b.slab(at(Vec3::new(0.0, STOREY, -0.06)), Vec3::new(w + 0.04, 0.18, 0.12), yaw, c.clone(), 3.0, false);
    }
    // Pilasters framing the front.
    for s in [-1.0, 1.0] {
        b.slab(at(Vec3::new(s * (w * 0.5 - 0.16), STOREY * 0.5 - 0.05, -0.05)), Vec3::new(0.32, STOREY - 0.1, 0.1), yaw, wall_mat.clone(), tex, false);
    }

    // Street front: a door and shop windows, or a wide garage mouth.
    let mut ground: Vec<(f32, f32, f32, f32)> = Vec::new();
    let door_x;
    match pl.kind {
        Kind::Garage => {
            door_x = 0.0;
            ground.push((0.0, 3.4, 0.0, 2.7));
            ground.push((w * 0.5 - 1.2, 0.9, 0.0, 2.2));
        }
        Kind::House => {
            // A front door to one side and house windows: sill at 0.9 m, glazed.
            door_x = -w * 0.5 + 1.5;
            ground.push((door_x, 1.0, 0.0, 2.15));
            let mut x = door_x + 2.2;
            while x < w * 0.5 - 0.9 {
                ground.push((x, 1.25, 0.9, 2.15));
                x += 2.5;
            }
        }
        _ => {
            door_x = if pl.kind == Kind::Flats { -w * 0.5 + 1.6 } else { 0.0 };
            ground.push((door_x, 1.2, 0.0, 2.3));
            let mut x = -w * 0.5 + 1.4;
            while x < w * 0.5 - 1.2 {
                if (x - door_x).abs() > 1.9 {
                    ground.push((x, 1.7, 0.85, 2.4));
                    x += 2.9;
                } else {
                    x += 0.6;
                }
            }
        }
    }
    let ground_h = STOREY;
    for (cxy, size) in wall_pieces(w, ground_h, &ground) {
        b.slab(at(Vec3::new(cxy.x, cxy.y, WALL * 0.5)), Vec3::new(size.x, size.y, WALL), yaw, wall_mat.clone(), tex, true);
    }
    // Frames, glass and doors in the openings.
    let frame = b.kit.frame.clone();
    for &(cx, ow, bot, top) in &ground {
        if ow > 3.0 {
            continue; // the garage mouth stays open
        }
        let mid = WALL * 0.5;
        let hgt = top - bot;
        for s in [-1.0, 1.0] {
            b.slab(at(Vec3::new(cx + s * (ow * 0.5 - 0.035), bot + hgt * 0.5, mid)), Vec3::new(0.07, hgt, 0.12), yaw, frame.clone(), 1.0, false);
        }
        b.slab(at(Vec3::new(cx, top - 0.04, mid)), Vec3::new(ow, 0.08, 0.12), yaw, frame.clone(), 1.0, false);
        if bot > 0.0 {
            // Shop window: sill, mullion, and glass in about half of them.
            b.slab(at(Vec3::new(cx, bot + 0.03, mid - 0.04)), Vec3::new(ow + 0.1, 0.06, 0.3), yaw, frame.clone(), 1.0, false);
            if ow > 1.4 {
                b.slab(at(Vec3::new(cx, bot + hgt * 0.5, mid)), Vec3::new(0.05, hgt, 0.08), yaw, frame.clone(), 1.0, false);
            }
            if pl.kind == Kind::House || rng.random_bool(0.5) {
                b.pane(at(Vec3::new(cx, bot + hgt * 0.5, mid)), Vec3::new(ow - 0.1, hgt - 0.1, 0.012), yaw, true);
            }
        } else {
            // Door leaf standing open into the room: aluminium stiles and rails round a glass panel.
            let lw = ow - 0.1;
            let open = rng.random_range(1.35..1.75_f32);
            let d = Vec3::new(open.cos(), 0.0, open.sin());
            let hinge = Vec3::new(cx - ow * 0.5 + 0.06, 0.0, WALL + 0.03);
            let leaf_yaw = yaw + (-d.z).atan2(d.x);
            let pt = |u: f32, v: f32| at(hinge + d * u + Vec3::Y * v);
            let dh = top - 0.05;
            if pl.kind == Kind::House {
                // A painted front door, left standing open.
                b.slab(pt(lw * 0.5, dh * 0.5), Vec3::new(lw, dh, 0.05), leaf_yaw, look.fascia.clone(), 1.0, true);
                continue;
            }
            for u in [0.04, lw - 0.04] {
                b.slab(pt(u, dh * 0.5), Vec3::new(0.08, dh, 0.05), leaf_yaw, frame.clone(), 1.0, true);
            }
            b.slab(pt(lw * 0.5, dh - 0.06), Vec3::new(lw, 0.12, 0.05), leaf_yaw, frame.clone(), 1.0, false);
            b.slab(pt(lw * 0.5, 0.16), Vec3::new(lw, 0.32, 0.05), leaf_yaw, frame.clone(), 1.0, false);
            if rng.random_bool(0.7) {
                b.pane(pt(lw * 0.5, (0.32 + dh - 0.12) * 0.5), Vec3::new(lw - 0.16, dh - 0.44, 0.012), leaf_yaw, false);
            }
        }
    }
    // Upper floors: real window openings (see `upper_windows`).
    if pl.floors > 1 {
        let mut xs = Vec::new();
        let mut x = -w * 0.5 + 1.5;
        while x < w * 0.5 - 1.0 {
            xs.push(x);
            x += 2.6;
        }
        upper_windows(b, &at, yaw, rot * Quat::from_rotation_y(PI), pl, w, &wall_mat, tex, &xs, (1.2, 0.9, 1.45), 0.6, rng);
    }

    // A black cast-iron drainpipe down one end of the front, with a hopper head and brackets.
    {
        // On the face of a corner pilaster, clear of the windows.
        let px = if rng.random_bool(0.5) { -w * 0.5 + 0.16 } else { w * 0.5 - 0.16 };
        drainpipe(b, &at, yaw, px, -0.1, 0.05, height + 0.1, 0.045, true);
    }
    // A closed shutter in one shop window.
    if matches!(pl.kind, Kind::Shop | Kind::Cafe) {
        if let Some(&(sx, _, _, _)) = ground.iter().find(|o| o.2 > 0.0) {
            let sh = b.kit.props["shutter"].clone();
            let e = b.commands.spawn((Mesh3d(sh.0), MeshMaterial3d(sh.1), Transform::from_translation(at(Vec3::new(sx, 0.0, -0.32))).with_rotation(rot * Quat::from_rotation_y(PI)).with_scale(Vec3::new(1.6, 1.05, 1.0)))).id();
            b.colliders.add(Collider { entity: e, pos: at(Vec3::new(sx, 1.25, WALL * 0.5)), shape: Shape::Box { half: Vec3::new(0.85, 1.25, 0.2), yaw }, kind: ColKind::Masonry, solid: true });
        }
    }
    // Roller shutters pulled down over the shop windows, some all the way, some stuck half way
    // (not the first window, which may have its closed shutter, and never the door).
    if look.rollers && pl.kind != Kind::Garage {
        let (roller, rtex) = b.kit.rollers[nth % b.kit.rollers.len()].clone();
        for &(cx, ow, bot, top) in ground.iter().filter(|o| o.2 > 0.0).skip(1) {
            let drop = if rng.random_bool(0.5) { top + 0.05 } else { (top - bot) * rng.random_range(0.35..0.75) };
            let (y1, y0) = (top + 0.02, (top + 0.02 - drop).max(0.0));
            b.slab(at(Vec3::new(cx, (y0 + y1) * 0.5, -0.03)), Vec3::new(ow + 0.12, y1 - y0, 0.03), yaw, roller.clone(), rtex, y0 < bot + 0.1);
            b.slab(at(Vec3::new(cx, top + 0.11, -0.1)), Vec3::new(ow + 0.18, 0.2, 0.2), yaw, b.kit.frame.clone(), 1.0, false);
        }
    }
    // Sign board over the door.
    let sign = look.fascia.clone();
    if !matches!(pl.kind, Kind::Flats | Kind::House) {
        let sw = (w * 0.6).min(6.0);
        b.slab(at(Vec3::new(door_x, ground_h - 0.35, -0.08)), Vec3::new(sw, 0.5, 0.08), yaw, sign, 1.0, false);
        // A moulded cornice capping the fascia.
        b.slab(at(Vec3::new(door_x, ground_h - 0.06, -0.11)), Vec3::new(sw + 0.3, 0.09, 0.2), yaw, c.clone(), 3.0, false);
        // The painted lettering on the board's street face.
        if let Some(mat) = sign_for(pl.kind, nth).and_then(|n| b.kit.signs.get(n).cloned()) {
            let qh = ((sw - 0.12) / 12.0).min(0.42);
            let mesh = b.meshes.add(Rectangle::new(qh * 12.0, qh));
            b.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(at(Vec3::new(door_x, ground_h - 0.35, -0.122))).with_rotation(rot * Quat::from_rotation_y(PI)), bevy::light::NotShadowCaster));
        }
    }
    // A caged wall lamp beside the door.
    if pl.kind != Kind::Garage {
        let lx = door_x + 0.85;
        b.decor("wall_lamp", at(Vec3::new(lx, 2.0, -0.07)), rot * Quat::from_rotation_y(PI), 1.0);
    }
    // A striped canvas awning over cafe fronts and some shops, rolled out and left.
    if pl.kind == Kind::Cafe || (pl.kind == Kind::Shop && nth % 2 == 0) {
        let aw = (w - 1.2).min(9.0);
        let (proj, drop) = (1.35_f32, 0.45_f32);
        let a_top = ground_h - 0.64;
        let slope = (drop / proj).atan();
        let len = (proj * proj + drop * drop).sqrt();
        let mat = b.kit.awnings[(nth + pl.kind as usize) % b.kit.awnings.len()].clone();
        let tilt = rot * Quat::from_rotation_x(-slope);
        let m1 = b.kit.boxed(b.meshes, Vec3::new(aw, 0.02, len), 0.6);
        b.commands.spawn((Mesh3d(m1), MeshMaterial3d(mat.clone()), Transform::from_translation(at(Vec3::new(0.0, a_top - drop * 0.5, -proj * 0.5))).with_rotation(tilt)));
        let m2 = b.kit.boxed(b.meshes, Vec3::new(aw, 0.24, 0.02), 0.6);
        b.commands.spawn((Mesh3d(m2), MeshMaterial3d(mat), Transform::from_translation(at(Vec3::new(0.0, a_top - drop - 0.11, -proj))).with_rotation(rot)));
        // Folding arms, just under the canvas and following its slope.
        let arm = b.kit.boxed(b.meshes, Vec3::new(0.03, 0.03, len), 1.0);
        for s in [-1.0, 1.0] {
            let c = at(Vec3::new(s * (aw * 0.5 - 0.1), a_top - drop * 0.5, -proj * 0.5)) - tilt * Vec3::Y * 0.03;
            b.commands.spawn((Mesh3d(arm.clone()), MeshMaterial3d(b.kit.frame.clone()), Transform::from_translation(c).with_rotation(tilt)));
        }
    }
    // Cafe tables left out on the pavement, chairs pushed back or knocked askew.
    if pl.kind == Kind::Cafe {
        let mut x = -w * 0.5 + 1.6;
        while x < w * 0.5 - 1.2 {
            if (x - door_x).abs() > 1.4 {
                let t = Vec3::new(x, 0.0, -1.2);
                let ty = rng.random_range(-0.3..0.3_f32);
                b.decor("cafe_table", at(t), rot * Quat::from_rotation_y(ty), 1.0);
                for s in [-1.0, 1.0_f32] {
                    let askew = if rng.random_bool(0.3) { rng.random_range(-1.2..1.2) } else { rng.random_range(-0.2..0.2) };
                    b.decor("cafe_chair", at(t + Vec3::new(s * rng.random_range(0.55..0.8), 0.0, rng.random_range(-0.15..0.15))), rot * Quat::from_rotation_y(s * PI * 0.5 + askew), 1.0);
                }
                let e = b.commands.spawn((Transform::from_translation(at(t)), Name::new("cafe table"))).id();
                b.colliders.add(Collider { entity: e, pos: at(t + Vec3::Y * 0.37), shape: Shape::Box { half: Vec3::new(0.35, 0.37, 0.35), yaw }, kind: ColKind::Prop, solid: true });
            }
            x += 2.6;
        }
    }
    // Back wall with a back door, side walls full height. The back face has its own frame
    // (`back_at`: x along the wall as `wall_pieces` sees it, z into the building), and its
    // upper floors get windows like the front, smaller and evenly spaced.
    let back_door = w * 0.5 - 1.6;
    let back_open = [(back_door, 1.1, 0.0, 2.2)];
    let back_at = |l: Vec3| at(Vec3::new(-l.x, l.y, DEPTH - l.z));
    for (cxy, size) in wall_pieces(w, STOREY, &back_open) {
        b.slab(back_at(Vec3::new(cxy.x, cxy.y, WALL * 0.5)), Vec3::new(size.x, size.y, WALL), yaw, wall_mat.clone(), tex, true);
    }
    let mut back_wins = Vec::new();
    if pl.floors > 1 {
        let n = ((w - 2.6) / 3.1).floor() as i32 + 1;
        back_wins = (0..n).map(|i| (i as f32 - (n - 1) as f32 * 0.5) * 3.1).collect();
        upper_windows(b, &back_at, yaw, rot, pl, w, &wall_mat, tex, &back_wins, (0.95, 1.0, 1.25), 0.45, rng);
    }
    side_walls(b, pl, &at, yaw, w, height, &wall_mat, tex, rng);
    back_dressing(b, pl, &at, &back_at, yaw, rot, w, height, back_door, &back_wins, &wall_mat, tex, rng, loot_rng);
    // Garages get a corrugated lean-to roof over the mouth.
    if pl.kind == Kind::Garage {
        // It starts just under the sign and falls away from it, on a pair of iron brackets.
        let (proj, drop) = (1.3_f32, 0.24_f32);
        let len = (proj * proj + drop * drop).sqrt();
        let tilt = rot * Quat::from_rotation_x(-(drop / proj).atan());
        let c = at(Vec3::new(0.0, ground_h - 0.63 - drop * 0.5, -proj * 0.5));
        let roof = b.kit.boxed(b.meshes, Vec3::new(4.4, 0.04, len), 1.5);
        b.commands.spawn((Mesh3d(roof), MeshMaterial3d(b.kit.sheet.clone()), Transform::from_translation(c).with_rotation(tilt)));
        let arm = b.kit.boxed(b.meshes, Vec3::new(0.05, 0.05, len - 0.1), 1.0);
        for s in [-1.0, 1.0] {
            b.commands.spawn((Mesh3d(arm.clone()), MeshMaterial3d(b.kit.frame.clone()), Transform::from_translation(c + rot * Vec3::X * s * 2.05 - tilt * Vec3::Y * 0.045).with_rotation(tilt)));
        }
    }

    // Interior finish on the ground floor (the boarded-up floors above are out of reach):
    // painted plaster over the inside of every wall, and a ceiling.
    let ceil = if pl.floors > 1 { STOREY - 0.14 } else { STOREY - 0.05 };
    let paint = b.kit.paint[k].clone();
    let skin = 0.02;
    for (cxy, size) in wall_pieces(w, ceil, &ground) {
        b.slab(at(Vec3::new(cxy.x, cxy.y, WALL + skin * 0.5)), Vec3::new(size.x, size.y, skin), yaw, paint.clone(), 2.5, false);
    }
    for (cxy, size) in wall_pieces(w, ceil, &back_open) {
        b.slab(at(Vec3::new(-cxy.x, cxy.y, DEPTH - WALL - skin * 0.5)), Vec3::new(size.x, size.y, skin), yaw, paint.clone(), 2.5, false);
    }
    for s in [-1.0, 1.0] {
        b.slab(at(Vec3::new(s * (w * 0.5 - WALL - skin * 0.5), ceil * 0.5, DEPTH * 0.5)), Vec3::new(skin, ceil, DEPTH - 2.0 * WALL), yaw, paint.clone(), 2.5, false);
    }
    let ceiling = b.kit.ceiling.clone();
    b.slab(at(Vec3::new(0.0, ceil + skin * 0.5, DEPTH * 0.5)), Vec3::new(w - 2.0 * WALL, skin, DEPTH - 2.0 * WALL), yaw, ceiling, 2.0, false);
    // Skirting boards along the bottom of the walls (broken by the doors).
    let skirt = b.kit.skirting.clone();
    let sk_h = 0.12;
    let doors: Vec<_> = ground.iter().copied().filter(|o| o.2 == 0.0).collect();
    for (cxy, size) in wall_pieces(w, sk_h, &doors) {
        b.slab(at(Vec3::new(cxy.x, cxy.y, WALL + skin + 0.01)), Vec3::new(size.x, size.y, 0.02), yaw, skirt.clone(), 1.0, false);
    }
    for (cxy, size) in wall_pieces(w, sk_h, &back_open) {
        b.slab(at(Vec3::new(-cxy.x, cxy.y, DEPTH - WALL - skin - 0.01)), Vec3::new(size.x, size.y, 0.02), yaw, skirt.clone(), 1.0, false);
    }
    for s in [-1.0, 1.0] {
        b.slab(at(Vec3::new(s * (w * 0.5 - WALL - skin - 0.01), sk_h * 0.5, DEPTH * 0.5)), Vec3::new(0.02, sk_h, DEPTH - 2.0 * WALL), yaw, skirt.clone(), 1.0, false);
    }
    // The room's own ambient light (see `InteriorLight`), a little inside the walls.
    b.commands.spawn((
        Name::new("Room light"),
        InteriorLight,
        bevy::light::LightProbe { falloff: Vec3::new(0.06, 0.06, 0.1) },
        EnvironmentMapLight { diffuse_map: b.kit.indoor.clone(), specular_map: b.kit.indoor.clone(), intensity: 9000.0, ..default() },
        Transform::from_translation(at(Vec3::new(0.0, ceil * 0.5, DEPTH * 0.5))).with_rotation(rot).with_scale(Vec3::new(w - 2.0 * WALL, ceil + 0.4, DEPTH - 2.0 * WALL)),
    ));
    // Strip lights on the ceiling (dead: the power's long gone).
    let rows = if pl.kind == Kind::House {
        Vec::new()
    } else if w > 11.0 {
        [-w * 0.25, w * 0.25].to_vec()
    } else {
        [0.0].to_vec()
    };
    for lx in rows {
        for lz in [DEPTH * 0.33, DEPTH * 0.66] {
            b.decor("tube_light", at(Vec3::new(lx, ceil - 0.04, lz)), rot * Quat::from_rotation_y(PI * 0.5), 1.3);
        }
    }

    furnish(b, pl, &at, yaw, door_x, -back_door, rng, loot_rng);
    b.kit.upvc = upvc;
}

/// A pitched roof over a building `w` wide whose walls stop at `height` (local frame as in
/// `building`): two slopes meeting at a ridge along the street, overhanging the front and back,
/// gable ends in the wall finish, ridge tiles and a chimney stack with pots on one gable.
#[allow(clippy::too_many_arguments)]
fn pitched_roof(b: &mut Builder, at: &dyn Fn(Vec3) -> Vec3, rot: Quat, w: f32, height: f32, wall_mat: &Handle<StandardMaterial>, tex: f32, roof: Handle<StandardMaterial>, roof_tex: f32, rng: &mut StdRng) {
    let pitch = rng.random_range(0.52..0.7_f32); // 30-40 degrees
    let eave = height + 0.24;
    let half = DEPTH * 0.5;
    let rise = half * pitch.tan();
    let over = 0.35; // past the front and back walls
    let run = half + over;
    let len = run / pitch.cos();
    let t = 0.07;
    let mesh = b.kit.boxed(b.meshes, Vec3::new(w + 0.02, t, len), roof_tex);
    for (z_mid, tilt) in [(half - run * 0.5, Quat::from_rotation_x(-pitch) * Quat::from_rotation_y(PI)), (half + run * 0.5, Quat::from_rotation_x(pitch))] {
        // Centre of the slope, raised by half its thickness along its own normal.
        let y_mid = eave + rise - (run * 0.5) * pitch.tan();
        let n = rot * tilt * Vec3::Y;
        b.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(roof.clone()), Transform::from_translation(at(Vec3::new(0.0, y_mid, z_mid)) + n * (t * 0.5)).with_rotation(rot * tilt)));
    }
    // Ridge tiles.
    let ridge = b.kit.boxed(b.meshes, Vec3::new(w + 0.04, 0.14, 0.26), roof_tex);
    b.commands.spawn((Mesh3d(ridge), MeshMaterial3d(roof), Transform::from_translation(at(Vec3::new(0.0, eave + rise + 0.07, half))).with_rotation(rot)));
    // Gable ends: triangles of wall from the eaves to the ridge, on both sides.
    let gable = b.meshes.add(gable_mesh(DEPTH, rise + 0.02, WALL, tex));
    for s in [-1.0, 1.0] {
        b.commands.spawn((Mesh3d(gable.clone()), MeshMaterial3d(wall_mat.clone()), Transform::from_translation(at(Vec3::new(s * (w * 0.5 - WALL * 0.5), eave - 0.02, half))).with_rotation(rot)));
    }
    // A chimney stack astride the ridge at one gable, with two or three pots.
    let s = if rng.random_bool(0.5) { -1.0 } else { 1.0 };
    let (cw, cd, ch) = (0.62, rng.random_range(0.9..1.3_f32), rng.random_range(1.0..1.6_f32));
    let cx = s * (w * 0.5 - cw * 0.5 - 0.05);
    let base = eave + rise - 0.6;
    let stack = b.kit.boxed(b.meshes, Vec3::new(cw, ch + 0.6, cd), tex);
    b.commands.spawn((Mesh3d(stack), MeshMaterial3d(wall_mat.clone()), Transform::from_translation(at(Vec3::new(cx, base + (ch + 0.6) * 0.5, half))).with_rotation(rot)));
    let cap = b.kit.boxed(b.meshes, Vec3::new(cw + 0.1, 0.08, cd + 0.1), 3.0);
    b.commands.spawn((Mesh3d(cap), MeshMaterial3d(b.kit.concrete.clone()), Transform::from_translation(at(Vec3::new(cx, base + ch + 0.64, half))).with_rotation(rot)));
    let pots = rng.random_range(2..=3);
    let pot = b.meshes.add(Cylinder::new(0.09, 0.42));
    for i in 0..pots {
        let pz = half + (i as f32 - (pots - 1) as f32 * 0.5) * (cd / pots as f32);
        b.commands.spawn((Mesh3d(pot.clone()), MeshMaterial3d(b.kit.terracotta.clone()), Transform::from_translation(at(Vec3::new(cx, base + ch + 0.89, pz)))));
    }
}

/// A gable: a wall triangle `depth` wide at its base and `rise` tall, `thick` through, with its
/// base centred on the origin (x through the wall, z along the base). Planar-mapped like the
/// walls, `tex` metres per repeat; the sloping edges sit under the roof.
fn gable_mesh(depth: f32, rise: f32, thick: f32, tex: f32) -> Mesh {
    let (h, t) = (depth * 0.5, thick * 0.5);
    let mut pos = Vec::new();
    let mut nrm = Vec::new();
    let mut uv = Vec::new();
    for s in [-1.0_f32, 1.0] {
        let tri = [Vec3::new(s * t, 0.0, -h), Vec3::new(s * t, 0.0, h), Vec3::new(s * t, rise, 0.0)];
        let order: [usize; 3] = if s > 0.0 { [0, 2, 1] } else { [0, 1, 2] };
        for i in order {
            let p = tri[i];
            pos.push(p.to_array());
            nrm.push([s, 0.0, 0.0]);
            uv.push([(p.z + h) / tex, (rise - p.y) / tex]);
        }
    }
    let mut m = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    let _ = m.generate_tangents();
    m
}

/// Upper-floor windows in one face of a building (the street front or the back): the wall with
/// openings cut, stone sills and lintels, frames set back in the reveal, and behind the glass
/// curtains, an empty dark room, or boards (the floors above are out of reach, so no rooms are
/// built behind). An air-conditioning unit or two on brackets between them. `face` maps the
/// face's own frame (x along, y up from the floor, z into the building) to the world, and `out`
/// turns a model's +Z out of the face. `xs` are window centres, `(width, sill, height)` their size.
#[allow(clippy::too_many_arguments)]
fn upper_windows(b: &mut Builder, face: &dyn Fn(Vec3) -> Vec3, yaw: f32, out: Quat, pl: &Plot, w: f32, wall_mat: &Handle<StandardMaterial>, tex: f32, xs: &[f32], (win_w, sill, win_h): (f32, f32, f32), aircon: f64, rng: &mut StdRng) {
    let at = face;
    let height = STOREY * pl.floors as f32;
    let c = b.kit.concrete.clone();
    {
        let up = height - STOREY;
        let mut wins = Vec::new();
        for f in 1..pl.floors {
            for &x in xs {
                let bot = sill + (f - 1) as f32 * STOREY;
                wins.push((x, win_w, bot, bot + win_h));
            }
        }
        for (cxy, size) in wall_pieces(w, up, &wins) {
            b.slab(at(Vec3::new(cxy.x, STOREY + cxy.y, WALL * 0.5)), Vec3::new(size.x, size.y, WALL), yaw, wall_mat.clone(), tex, true);
        }
        let frame_mat = if matches!(pl.kind, Kind::Flats | Kind::House) || rng.random_bool(0.5) { b.kit.upvc.clone() } else { b.kit.frame.clone() };
        let curtain = b.kit.curtains[rng.random_range(0..b.kit.curtains.len())].clone();
        let planks = b.kit.planks.clone();
        let dark = b.kit.dark_room.clone();
        for &(cx, ow, bot, top) in &wins {
            let (y0, hgt) = (STOREY + bot, top - bot);
            let mid = y0 + hgt * 0.5;
            // Sill (proud, with a drip edge) and lintel.
            b.slab(at(Vec3::new(cx, y0 - 0.04, -0.06)), Vec3::new(ow + 0.24, 0.08, 0.2), yaw, c.clone(), 3.0, false);
            b.slab(at(Vec3::new(cx, y0 + hgt + 0.09, -0.015)), Vec3::new(ow + 0.3, 0.18, 0.05), yaw, c.clone(), 3.0, false);
            // Rain run off the sill has stained the wall beneath (down to the band below).
            let sh = rng.random_range(0.5..1.0_f32).min(sill - 0.2);
            if sh > 0.2 {
                b.stain(at(Vec3::new(cx, y0 - 0.08 - sh * 0.5, -0.006)), out, ow + 0.18, sh, 1.3, rng.random(), false);
            }
            // Blackness of the room behind everything.
            b.slab(at(Vec3::new(cx, mid, WALL + 0.45)), Vec3::new(ow + 0.4, hgt + 0.4, 0.02), yaw, dark.clone(), 1.0, false);
            let roll: f32 = rng.random();
            if roll < 0.3 {
                // Boarded up from outside.
                b.slab(at(Vec3::new(cx, mid, -0.035)), Vec3::new(ow + 0.12, hgt + 0.1, 0.05), yaw, planks.clone(), 1.5, false);
                continue;
            }
            // Frame set back in the reveal: jambs, head, bottom rail and a transom.
            let fz = 0.09;
            for s in [-1.0, 1.0] {
                b.slab(at(Vec3::new(cx + s * (ow * 0.5 - 0.03), mid, fz)), Vec3::new(0.06, hgt, 0.07), yaw, frame_mat.clone(), 1.0, false);
            }
            b.slab(at(Vec3::new(cx, y0 + hgt - 0.03, fz)), Vec3::new(ow, 0.06, 0.07), yaw, frame_mat.clone(), 1.0, false);
            b.slab(at(Vec3::new(cx, y0 + 0.03, fz)), Vec3::new(ow, 0.06, 0.07), yaw, frame_mat.clone(), 1.0, false);
            b.slab(at(Vec3::new(cx, y0 + hgt * 0.68, fz)), Vec3::new(ow, 0.05, 0.07), yaw, frame_mat.clone(), 1.0, false);
            b.slab(at(Vec3::new(cx, y0 + hgt * 0.34, fz)), Vec3::new(0.05, hgt * 0.68, 0.07), yaw, frame_mat.clone(), 1.0, false);
            if roll > 0.12 + 0.3 {
                b.pane(at(Vec3::new(cx, mid, fz)), Vec3::new(ow - 0.08, hgt - 0.08, 0.012), yaw, false);
            }
            if roll < 0.75 {
                // Curtains, drawn to a different gap in each window.
                let gap = rng.random_range(0.0..0.5_f32) * ow;
                let pw = (ow + 0.2 - gap) * 0.5;
                for s in [-1.0, 1.0] {
                    b.slab(at(Vec3::new(cx + s * (gap * 0.5 + pw * 0.5), mid + 0.05, WALL + 0.06)), Vec3::new(pw, hgt + 0.15, 0.03), yaw, curtain.clone(), 1.0, false);
                }
            }
        }
        // Grime washed down from the roof band, heavier in places.
        let bh = rng.random_range(0.6..1.0_f32);
        b.stain(at(Vec3::new(0.0, height - 0.12 - bh * 0.5, -0.006)), out, w - 0.06, bh, 1.7, rng.random(), false);
        // A rusting air-conditioning unit or two on brackets between the windows.
        if wins.len() > 1 && rng.random_bool(aircon) {
            let i = rng.random_range(0..wins.len() - 1);
            let x = (wins[i].0 + wins[i + 1].0) * 0.5;
            {
                b.decor("aircon", at(Vec3::new(x, STOREY + 0.75, -0.3)), out, 1.0);
                for s in [-1.0, 1.0] {
                    b.slab(at(Vec3::new(x + s * 0.3, STOREY + 0.73, -0.24)), Vec3::new(0.04, 0.04, 0.48), yaw, b.kit.frame.clone(), 1.0, false);
                }
            }
        }
    }
}

/// The side walls, full height. Upstairs, each gets two small windows (boarded or glazed, with a
/// sill and lintel), and on taller buildings a string course and a band under the roof carry
/// round the sides and back, so the ends of a row don't read as blank boxes.
#[allow(clippy::too_many_arguments)]
fn side_walls(b: &mut Builder, pl: &Plot, at: &dyn Fn(Vec3) -> Vec3, yaw: f32, w: f32, height: f32, wall_mat: &Handle<StandardMaterial>, tex: f32, rng: &mut StdRng) {
    let c = b.kit.concrete.clone();
    let len = DEPTH - 0.02;
    for s in [-1.0, 1.0] {
        let x = s * (w * 0.5 - WALL * 0.5);
        // Weathering on the side face: grime down from the top and dirt splashed up from the ground.
        {
            let side_rot = Quat::from_rotation_y(yaw + s * PI * 0.5);
            let top = if pl.floors > 1 { height - 0.12 } else { height - 0.03 };
            let bh = rng.random_range(0.6..1.1_f32);
            b.stain(at(Vec3::new(s * (w * 0.5 + 0.006), top - bh * 0.5, DEPTH * 0.5)), side_rot, DEPTH - 0.04, bh, 1.7, rng.random(), false);
            b.stain(at(Vec3::new(s * (w * 0.5 + 0.036), -0.18 + 0.45, DEPTH * 0.5)), side_rot, DEPTH + 0.06, 0.9, 1.9, rng.random(), true);
        }
        if pl.floors == 1 {
            b.slab(at(Vec3::new(x, height * 0.5, DEPTH * 0.5)), Vec3::new(WALL, height, len), yaw, wall_mat.clone(), tex, true);
            continue;
        }
        b.slab(at(Vec3::new(x, STOREY * 0.5, DEPTH * 0.5)), Vec3::new(WALL, STOREY, len), yaw, wall_mat.clone(), tex, true);
        // Openings along the wall, measured from its middle (t = 0 at the wall's mid-depth).
        let (ow, sill, wh) = (0.8, 1.0, 1.15);
        let mut wins = Vec::new();
        for f in 1..pl.floors {
            for t in [-DEPTH * 0.2, DEPTH * 0.22] {
                let bot = sill + (f - 1) as f32 * STOREY;
                wins.push((t, ow, bot, bot + wh));
            }
        }
        for (cxy, size) in wall_pieces(len, height - STOREY, &wins) {
            b.slab(at(Vec3::new(x, STOREY + cxy.y, DEPTH * 0.5 + cxy.x)), Vec3::new(WALL, size.y, size.x), yaw, wall_mat.clone(), tex, true);
        }
        let face = s * w * 0.5;
        let side_rot = Quat::from_rotation_y(yaw + s * PI * 0.5);
        for &(t, ow, bot, top) in &wins {
            let (y0, h) = (STOREY + bot, top - bot);
            let z = DEPTH * 0.5 + t;
            let sh = rng.random_range(0.5..0.8_f32);
            b.stain(at(Vec3::new(face + s * 0.006, y0 - 0.08 - sh * 0.5, z)), side_rot, ow + 0.18, sh, 1.3, rng.random(), false);
            b.slab(at(Vec3::new(face + s * 0.06, y0 - 0.04, z)), Vec3::new(0.2, 0.08, ow + 0.24), yaw, c.clone(), 3.0, false);
            b.slab(at(Vec3::new(face + s * 0.015, top + STOREY + 0.09, z)), Vec3::new(0.05, 0.18, ow + 0.3), yaw, c.clone(), 3.0, false);
            b.slab(at(Vec3::new(face - s * (WALL + 0.4), y0 + h * 0.5, z)), Vec3::new(0.02, h + 0.4, ow + 0.4), yaw, b.kit.dark_room.clone(), 1.0, false);
            if rng.random_bool(0.45) {
                b.slab(at(Vec3::new(face + s * 0.03, y0 + h * 0.5, z)), Vec3::new(0.05, h + 0.1, ow + 0.12), yaw, b.kit.planks.clone(), 1.5, false);
                continue;
            }
            let fx = face - s * 0.09;
            let fr = b.kit.upvc.clone();
            for e in [-1.0, 1.0] {
                b.slab(at(Vec3::new(fx, y0 + h * 0.5, z + e * (ow * 0.5 - 0.03))), Vec3::new(0.07, h, 0.06), yaw, fr.clone(), 1.0, false);
                b.slab(at(Vec3::new(fx, y0 + h * 0.5 + e * (h * 0.5 - 0.03), z)), Vec3::new(0.07, 0.06, ow), yaw, fr.clone(), 1.0, false);
            }
            b.slab(at(Vec3::new(fx, y0 + h * 0.7, z)), Vec3::new(0.07, 0.05, ow), yaw, fr, 1.0, false);
            if rng.random_bool(0.6) {
                b.pane(at(Vec3::new(fx, y0 + h * 0.5, z)), Vec3::new(0.012, h - 0.08, ow - 0.08), yaw, false);
            }
        }
        // String course and the band under the roof, ending flush with the back's own.
        b.slab(at(Vec3::new(face + s * 0.06, STOREY, DEPTH * 0.5)), Vec3::new(0.12, 0.18, DEPTH), yaw, c.clone(), 3.0, false);
        b.slab(at(Vec3::new(face + s * 0.05, height - 0.06, DEPTH * 0.5)), Vec3::new(0.1, 0.12, DEPTH), yaw, c.clone(), 3.0, false);
    }
    if pl.floors > 1 {
        b.slab(at(Vec3::new(0.0, STOREY, DEPTH + 0.06)), Vec3::new(w + 0.24, 0.18, 0.12), yaw, c.clone(), 3.0, false);
        b.slab(at(Vec3::new(0.0, height - 0.06, DEPTH + 0.05)), Vec3::new(w + 0.2, 0.12, 0.1), yaw, c, 3.0, false);
    }
}

/// A black cast-iron pipe down a face to `bottom`, from `top`, with brackets every 1.5 m and a
/// hopper head if `hopper`. `face_z` is where the face's surface is (negative = proud of z = 0).
#[allow(clippy::too_many_arguments)]
fn drainpipe(b: &mut Builder, face: &dyn Fn(Vec3) -> Vec3, yaw: f32, px: f32, face_z: f32, bottom: f32, top: f32, r: f32, hopper: bool) {
    let mesh = b.meshes.add(Cylinder::new(r, top - bottom));
    b.commands.spawn((Mesh3d(mesh), MeshMaterial3d(b.kit.pipe.clone()), Transform::from_translation(face(Vec3::new(px, (bottom + top) * 0.5, face_z - r - 0.015)))));
    if hopper {
        b.slab(face(Vec3::new(px, top + 0.1, face_z - 0.08)), Vec3::new(0.24, 0.22, 0.18), yaw, b.kit.pipe.clone(), 1.0, false);
    }
    let mut yb = bottom + 0.6;
    while yb < top - 0.3 {
        b.slab(face(Vec3::new(px, yb, face_z - 0.03)), Vec3::new(r * 2.0 + 0.04, 0.035, 0.06), yaw, b.kit.pipe.clone(), 1.0, false);
        yb += 1.5;
    }
}

/// The back and sides of a building: a plinth, a low parapet with coping, a painted steel back
/// door swung open with a step, canopy and security light, drainpipes (and a soil stack on flats
/// and cafes), a cafe's kitchen extract duct, an air-conditioning unit, and what piles up out the
/// back of each kind of place: a searchable bin and bin bags, crates, gas bottles, tyres.
#[allow(clippy::too_many_arguments)]
fn back_dressing(b: &mut Builder, pl: &Plot, at: &dyn Fn(Vec3) -> Vec3, back_at: &dyn Fn(Vec3) -> Vec3, yaw: f32, rot: Quat, w: f32, height: f32, door: f32, wins: &[f32], wall_mat: &Handle<StandardMaterial>, tex: f32, rng: &mut StdRng, loot_rng: &mut StdRng) {
    let c = b.kit.concrete.clone();
    // The yard behind is at street level, a step below the shop floor.
    let ground = -0.18;
    // A painted plinth round the back and sides, sunk well into the ground so no slope shows a gap.
    let pl_mat = b.kit.plinth.clone();
    b.slab(back_at(Vec3::new(0.0, -0.325, -0.015)), Vec3::new(w + 0.06, 1.35, 0.03), yaw, pl_mat.clone(), 3.0, false);
    for s in [-1.0, 1.0] {
        b.slab(at(Vec3::new(s * (w * 0.5 + 0.015), -0.325, DEPTH * 0.5)), Vec3::new(0.03, 1.35, DEPTH + 0.06), yaw, pl_mat.clone(), 3.0, false);
    }
    // Weathering on the back face: grime down from the top, dirt at the foot (not across the door).
    {
        let top = if pl.floors > 1 { height - 0.12 } else { height - 0.03 };
        let bh = rng.random_range(0.6..1.1_f32);
        b.stain(back_at(Vec3::new(0.0, top - bh * 0.5, -0.006)), rot, w - 0.04, bh, 1.7, rng.random(), false);
        for (a, z) in [(-w * 0.5 - 0.03, door - 0.56), (door + 0.56, w * 0.5 + 0.03)] {
            if z - a > 0.1 {
                b.stain(back_at(Vec3::new((a + z) * 0.5, ground + 0.45, -0.036)), rot, z - a, 0.9, 1.9, rng.random(), true);
            }
        }
    }
    // A low parapet with stone coping round the back and sides of the roof.
    let top = height + 0.2;
    b.slab(at(Vec3::new(0.0, top + 0.15, DEPTH - 0.15)), Vec3::new(w, 0.3, 0.3), yaw, wall_mat.clone(), tex, false);
    b.slab(at(Vec3::new(0.0, top + 0.33, DEPTH - 0.13)), Vec3::new(w + 0.08, 0.06, 0.4), yaw, c.clone(), 3.0, false);
    for s in [-1.0, 1.0] {
        let (z0, z1) = (0.2, DEPTH - 0.3);
        b.slab(at(Vec3::new(s * (w * 0.5 - 0.15), top + 0.15, (z0 + z1) * 0.5)), Vec3::new(0.3, 0.3, z1 - z0), yaw, wall_mat.clone(), tex, false);
        let z1 = DEPTH - 0.33;
        b.slab(at(Vec3::new(s * (w * 0.5 - 0.13), top + 0.33, (z0 + z1) * 0.5)), Vec3::new(0.4, 0.06, z1 - z0), yaw, c.clone(), 3.0, false);
    }

    // The back door: a frame in the reveal, and a painted steel leaf swung out towards the
    // corner, a step, a concrete canopy and a security light over it.
    let frame = b.kit.frame.clone();
    let (ow, dh) = (1.1_f32, 2.2_f32);
    for s in [-1.0, 1.0] {
        b.slab(back_at(Vec3::new(door + s * (ow * 0.5 - 0.035), dh * 0.5, WALL * 0.5)), Vec3::new(0.07, dh, WALL + 0.02), yaw, frame.clone(), 1.0, false);
    }
    b.slab(back_at(Vec3::new(door, dh - 0.035, WALL * 0.5)), Vec3::new(ow, 0.07, WALL + 0.02), yaw, frame.clone(), 1.0, false);
    {
        let steel = b.kit.steel[rng.random_range(0..b.kit.steel.len())].clone();
        let lw = ow - 0.12;
        // 0 = shut; it opens outwards, so PI would lie flat against the wall.
        let th = rng.random_range(1.75..2.7_f32);
        let d = Vec3::new(-th.cos(), 0.0, -th.sin());
        let hinge = Vec3::new(door + ow * 0.5 - 0.07, 0.0, -0.03);
        let lh = dh - 0.09;
        b.slab(back_at(hinge + d * (lw * 0.5) + Vec3::Y * (0.02 + lh * 0.5)), Vec3::new(lw, lh, 0.05), yaw - th, steel, 1.0, true);
        // Kick plate and push bar on the outer face.
        let n = Vec3::new(-d.z, 0.0, d.x);
        let n = if n.z > 0.0 { -n } else { n };
        b.slab(back_at(hinge + d * (lw * 0.5) + n * 0.03 + Vec3::Y * 0.17), Vec3::new(lw - 0.08, 0.25, 0.008), yaw - th, frame.clone(), 1.0, false);
        b.slab(back_at(hinge + d * (lw * 0.5) + n * 0.045 + Vec3::Y * 1.0), Vec3::new(lw - 0.2, 0.04, 0.03), yaw - th, frame.clone(), 1.0, false);
    }
    b.slab(back_at(Vec3::new(door, ground * 0.5, -0.32)), Vec3::new(1.5, -ground, 0.64), yaw, c.clone(), 3.0, true);
    b.slab(back_at(Vec3::new(door, dh + 0.3, -0.36)), Vec3::new(1.6, 0.08, 0.72), yaw, c.clone(), 3.0, false);
    b.decor("security_light", back_at(Vec3::new(door, dh + 0.78, -0.03)), rot, 1.0);

    // Rainwater down the far corner, and a soil stack between the windows of flats and cafes.
    drainpipe(b, back_at, yaw, -(w * 0.5 - 0.2), 0.0, ground, height + 0.1, 0.045, true);
    if matches!(pl.kind, Kind::Flats | Kind::Cafe | Kind::House) {
        let sx = if wins.len() > 1 { (wins[0] + wins[1]) * 0.5 } else { -w * 0.25 };
        drainpipe(b, back_at, yaw, sx, 0.0, ground, height + 0.75, 0.055, false);
    }
    if pl.kind == Kind::Cafe {
        // Kitchen extract: a fan box through the wall and a galvanised duct up past the roof.
        let ex = door - 1.6;
        b.slab(back_at(Vec3::new(ex, 2.0, -0.17)), Vec3::new(0.5, 0.5, 0.34), yaw, frame.clone(), 1.0, false);
        let len = height + 0.9 - 2.25;
        b.slab(back_at(Vec3::new(ex, 2.25 + len * 0.5, -0.2)), Vec3::new(0.3, len, 0.3), yaw, frame.clone(), 1.0, false);
        b.slab(back_at(Vec3::new(ex, height + 0.98, -0.2)), Vec3::new(0.46, 0.06, 0.46), yaw, frame.clone(), 1.0, false);
        let mut yb = 2.9;
        while yb < height + 0.3 {
            b.slab(back_at(Vec3::new(ex, yb, -0.2)), Vec3::new(0.34, 0.05, 0.34), yaw, frame.clone(), 1.0, false);
            yb += 1.4;
        }
    } else if matches!(pl.kind, Kind::Shop | Kind::Pharmacy) {
        let ax = door - 2.3;
        b.decor("aircon", back_at(Vec3::new(ax, 2.35, -0.3)), rot, 1.0);
        for s in [-1.0, 1.0] {
            b.slab(back_at(Vec3::new(ax + s * 0.3, 2.33, -0.24)), Vec3::new(0.04, 0.04, 0.48), yaw, frame.clone(), 1.0, false);
        }
    }

    // The yard: what collects by the back door. World positions at yard level.
    let yard = |u: f32, out: f32| back_at(Vec3::new(u, ground, -out));
    let (lo, hi) = (-w * 0.5 + 0.9, door - 1.4);
    let mut u = lo;
    // A wheelie-bin stand: a searchable bin with bags piled round it.
    {
        let bu = rng.random_range(lo..(lo + 1.5).min(hi));
        b.place("bin", yard(bu, 0.55), yaw + rng.random_range(-0.3..0.3), Some(("Bin", 3, 2, LootTable::Scav, 0.6)), loot_rng);
        let bags = rng.random_range(2..5);
        for i in 0..bags {
            let off = Vec3::new(rng.random_range(-0.2..0.2), 0.0, rng.random_range(-0.2..0.2));
            b.decor("trash_bag", yard(bu + 0.75 + 0.45 * i as f32, rng.random_range(0.4..0.9)) + off, Quat::from_rotation_y(rng.random_range(0.0..6.28)), rng.random_range(0.85..1.15));
        }
        u = u.max(bu + 0.75 + 0.45 * (bags - 1) as f32 + 0.65);
    }
    match pl.kind {
        Kind::Cafe => {
            // Gas bottles chained to the wall by the door, and empty crates.
            for (i, gu) in [door - 1.0, door - 1.45].into_iter().enumerate() {
                if i == 0 || rng.random_bool(0.7) {
                    b.place("gas", yard(gu, 0.28), rng.random_range(0.0..6.28), None, loot_rng);
                }
            }
            if u < door - 2.1 {
                crate_stack(b, yard(u, 0.5), yaw, rng);
            }
        }
        Kind::Shop | Kind::Pharmacy => {
            if u < hi {
                crate_stack(b, yard(u, 0.45), yaw, rng);
            }
            if u + 0.9 < hi {
                b.place("box", yard(u + 0.9, 0.5), yaw + rng.random_range(-0.5..0.5), None, loot_rng);
            }
        }
        Kind::Garage => {
            // Old tyres in a heap, a drum, a jerrycan and a stepladder left out.
            let t = yard(u.min(door - 2.5), 0.65);
            let n = rng.random_range(2..5);
            for i in 0..n {
                let r = Quat::from_rotation_y(rng.random_range(0.0..6.28)) * Quat::from_rotation_x(PI * 0.5);
                let shift = Vec3::new(rng.random_range(-0.06..0.06), 0.0, rng.random_range(-0.06..0.06));
                b.decor("tyre", t + shift + Vec3::Y * (0.08 + 0.16 * i as f32) - r * Vec3::Y * 0.3, r, 1.0);
            }
            let e = b.commands.spawn((Transform::from_translation(t), Name::new("tyres"))).id();
            b.colliders.add(Collider { entity: e, pos: t + Vec3::Y * 0.08 * n as f32, shape: Shape::Box { half: Vec3::new(0.3, 0.08 * n as f32, 0.3), yaw: 0.0 }, kind: ColKind::Prop, solid: true });
            b.place("barrel", yard(door - 1.15, 0.45), rng.random_range(0.0..6.28), None, loot_rng);
            b.place("jerrycan", yard(door - 1.75, 0.3), yaw + rng.random_range(-0.4..0.4), None, loot_rng);
            // The stepladder stands open between the bins and the tyres, where there's room.
            let lu = u.min(door - 2.5) + 1.0;
            if lu + 0.55 < door - 2.1 && rng.random_bool(0.8) {
                b.place("stepladder", yard(lu, 0.6), yaw + rng.random_range(-0.25..0.25), None, loot_rng);
            }
        }
        Kind::Flats | Kind::House => {
            if rng.random_bool(0.6) {
                b.place("gas", yard(door - 1.0, 0.28), rng.random_range(0.0..6.28), None, loot_rng);
            }
            if u < hi {
                b.place("box", yard(u, 0.5), yaw + rng.random_range(-0.5..0.5), None, loot_rng);
            }
        }
    }
}

/// Two or three plastic crates stacked, each a little askew.
fn crate_stack(b: &mut Builder, at: Vec3, yaw: f32, rng: &mut StdRng) {
    let h = b.kit.props["crate"].2.y;
    let n = rng.random_range(2..4);
    for i in 0..n {
        b.decor("crate", at + Vec3::Y * (h * i as f32 + 0.002), Quat::from_rotation_y(yaw + rng.random_range(-0.15..0.15)), 1.0);
    }
    let e = b.commands.spawn((Transform::from_translation(at), Name::new("crates"))).id();
    let s = b.kit.props["crate"].2;
    b.colliders.add(Collider { entity: e, pos: at + Vec3::Y * h * n as f32 * 0.5, shape: Shape::Box { half: Vec3::new(s.x * 0.5, h * n as f32 * 0.5, s.z * 0.5), yaw }, kind: ColKind::Prop, solid: true });
}

/// Furniture, fittings and stock for one ground floor, by kind of business. `at` maps the
/// building's local frame to the world; `back_door_x` is the back door's local x.
#[allow(clippy::too_many_arguments)]
fn furnish(b: &mut Builder, pl: &Plot, at: &dyn Fn(Vec3) -> Vec3, yaw: f32, door_x: f32, back_door_x: f32, rng: &mut StdRng, loot_rng: &mut StdRng) {
    let w = pl.w;
    let inner = w * 0.5 - WALL - 0.05;
    let back = DEPTH - WALL - 0.05;
    // Footprints already used (local x/z min, max), so floor clutter doesn't land inside things.
    let mut taken: Vec<(Vec2, Vec2)> = vec![
        // Keep the way in from both doors clear.
        (Vec2::new(door_x - 0.9, 0.0), Vec2::new(door_x + 0.9, 2.4)),
        (Vec2::new(back_door_x - 0.8, back - 1.8), Vec2::new(back_door_x + 0.8, DEPTH)),
    ];
    let free = |taken: &[(Vec2, Vec2)], lo: Vec2, hi: Vec2| !taken.iter().any(|(a, b)| lo.x < b.x && a.x < hi.x && lo.y < b.y && a.y < hi.y);
    // Facing: props look down their +z, so `face(-z)` turns one to look back towards the street.
    let face_street = yaw + PI;
    let face_px = yaw + PI * 0.5;
    let face_nx = yaw - PI * 0.5;

    let table = match pl.kind {
        Kind::Pharmacy => LootTable::Medical,
        Kind::Garage => LootTable::Industrial,
        Kind::Flats | Kind::House => LootTable::Desk,
        _ => LootTable::Civilian,
    };
    let goods: &[&'static str] = match pl.kind {
        Kind::Shop => &["milk", "tomatoes", "beans", "sardines", "beans", "tomatoes", "box", "crate"],
        Kind::Pharmacy => &["medbox", "medbox", "milk", "crate"],
        Kind::Cafe => &["milk", "tomatoes", "beans", "sardines", "milk"],
        Kind::Garage => &["toolbox", "jerrycan", "crate", "box"],
        Kind::Flats => &["box", "crate", "medbox"],
        Kind::House => &["box", "medbox", "beans", "tomatoes"],
    };
    let shelf_table = match pl.kind {
        Kind::Shop | Kind::Cafe => LootTable::Groceries,
        Kind::Pharmacy => LootTable::Medical,
        _ => LootTable::Civilian,
    };
    let shelf_loot = Some(("Shelves", 4, 3, shelf_table, 0.75));
    // Pharmacies keep the good stuff in a locked cabinet behind the counter, cafes their stock
    // in a kitchen cupboard: either takes the first place along the back wall.
    let mut cupboard = match pl.kind {
        Kind::Pharmacy => Some(("Medicine cabinet", LootTable::MedCabinet)),
        Kind::Cafe => Some(("Kitchen cupboard", LootTable::Groceries)),
        _ => None,
    };

    // A run of shelving along the back wall (behind a counter, for pharmacies and cafes).
    let mut x = -inner + SHELF_W * 0.5 + 0.05;
    while x < inner - SHELF_W * 0.5 {
        if (x - back_door_x).abs() < 1.2 {
            x += 0.4;
            continue;
        }
        if matches!(pl.kind, Kind::Flats | Kind::House) {
            // Flats and cottages: a cabinet and a desk instead.
            break;
        }
        let z = back - 0.25;
        if let Some((label, t)) = cupboard.take() {
            let cw = 1.2;
            let cx_ = x - SHELF_W * 0.5 + cw * 0.5;
            let e = b.place("cupboard", at(Vec3::new(cx_, 0.0, back - 0.34)), face_street, Some((label, 5, 3, t, 0.9)), loot_rng);
            if pl.kind == Kind::Pharmacy {
                b.commands.entity(e).insert(Locked::new(Lock::Cabinet));
            }
            taken.push((Vec2::new(cx_ - cw * 0.5, back - 0.8), Vec2::new(cx_ + cw * 0.5, DEPTH)));
            x += cw + 0.05;
            continue;
        }
        let pos = at(Vec3::new(x, 0.0, z));
        b.place("shelves", pos, face_street, shelf_loot, loot_rng);
        stock(b, pos, face_street, goods, 0.7, rng);
        taken.push((Vec2::new(x - SHELF_W * 0.5, z - 0.3), Vec2::new(x + SHELF_W * 0.5, DEPTH)));
        x += SHELF_W + 0.03;
    }

    match pl.kind {
        Kind::Shop => {
            // Counter by the door with the till on it, aisles of shelving down the middle,
            // and wall shelving on the far side.
            let cx = inner - 0.75;
            b.place("desk", at(Vec3::new(cx, 0.0, 2.3)), face_px, None, loot_rng);
            b.place("till", at(Vec3::new(cx + 0.1, 0.79, 2.0)), face_nx, Some(("Till", 3, 2, LootTable::Till, 0.7)), loot_rng);
            taken.push((Vec2::new(cx - 0.55, 1.2), Vec2::new(inner + 0.3, 3.4)));
            let aisles: Vec<f32> = if w >= 11.0 { vec![-inner + 2.2, 0.35] } else { vec![-0.6] };
            for ax in aisles {
                let mut z = 3.3;
                while z < back - 1.6 {
                    for s in [-1.0, 1.0] {
                        let pos = at(Vec3::new(ax + s * 0.23, 0.0, z));
                        let f = if s > 0.0 { face_px } else { face_nx };
                        b.place("shelves", pos, f, shelf_loot, loot_rng);
                        stock(b, pos, f, goods, 0.65, rng);
                    }
                    z += SHELF_W + 0.02;
                }
                taken.push((Vec2::new(ax - 0.55, 2.8), Vec2::new(ax + 0.55, z)));
            }
            let mut z = 1.0;
            while z < back - 1.5 {
                let pos = at(Vec3::new(-inner + 0.25, 0.0, z + SHELF_W * 0.5));
                b.place("shelves", pos, face_px, shelf_loot, loot_rng);
                stock(b, pos, face_px, goods, 0.65, rng);
                z += SHELF_W + 0.03;
            }
            taken.push((Vec2::new(-inner - 0.2, 0.0), Vec2::new(-inner + 0.6, back)));
            // The takings go in an iron safe against the wall, just past the counter.
            let (lo, hi) = (Vec2::new(inner - 0.8, 3.65), Vec2::new(inner, 4.35));
            if free(&taken, lo, hi) {
                let e = b.place("safe", at(Vec3::new(inner - 0.4, 0.0, 4.0)), face_nx, Some(("Safe", 4, 3, LootTable::Safe, 0.6)), loot_rng);
                b.commands.entity(e).insert(Locked::new(Lock::Safe));
                taken.push((lo, hi));
            }
        }
        Kind::Pharmacy | Kind::Cafe => {
            // Counter across the room in front of the back shelving, with a gap by the back door.
            let cz = back - 2.0;
            let cx = if back_door_x < 0.0 { 0.6 } else { -0.6 };
            b.place("desk", at(Vec3::new(cx, 0.0, cz)), face_street, None, loot_rng);
            b.place("till", at(Vec3::new(cx - 0.3, 0.79, cz)), face_street, Some(("Till", 3, 2, LootTable::Till, 0.7)), loot_rng);
            taken.push((Vec2::new(cx - 1.1, cz - 0.6), Vec2::new(cx + 1.1, DEPTH)));
            if pl.kind == Kind::Pharmacy {
                // Display shelving down both side walls.
                for s in [-1.0, 1.0] {
                    let mut z = 1.0;
                    while z < cz - 1.4 {
                        let pos = at(Vec3::new(s * (inner - 0.25), 0.0, z + SHELF_W * 0.5));
                        let f = if s > 0.0 { face_nx } else { face_px };
                        b.place("shelves", pos, f, shelf_loot, loot_rng);
                        stock(b, pos, f, goods, 0.6, rng);
                        z += SHELF_W + 0.03;
                    }
                    taken.push((Vec2::new(s * inner - 0.6, 0.0), Vec2::new(s * inner + 0.6, cz - 0.3)));
                }
            } else {
                // Cafe: sofas and low tables down one side.
                let s = if back_door_x < 0.0 { 1.0 } else { -1.0 };
                for z in [1.9, 4.4] {
                    b.place("sofa", at(Vec3::new(s * (inner - 0.4), 0.0, z)), if s > 0.0 { face_nx } else { face_px }, None, loot_rng);
                    b.place("low_table", at(Vec3::new(s * (inner - 1.35), 0.0, z)), yaw + PI * 0.5, None, loot_rng);
                }
                taken.push((Vec2::new(s * inner - 2.0, 0.6), Vec2::new(s * inner + 2.0, 5.4)));
            }
        }
        Kind::Flats | Kind::House => {
            // A front room: sofa and table, a desk and a cabinet worth searching, moving boxes.
            let s = if back_door_x < 0.0 { 1.0 } else { -1.0 };
            b.place("sofa", at(Vec3::new(s * (inner - 0.4), 0.0, 3.2)), if s > 0.0 { face_nx } else { face_px }, None, loot_rng);
            b.place("low_table", at(Vec3::new(s * (inner - 1.4), 0.0, 3.2)), yaw + PI * 0.5, None, loot_rng);
            taken.push((Vec2::new(s * inner - 2.0, 2.2), Vec2::new(s * inner + 2.0, 4.2)));
            let dx = -s * (inner - 1.8);
            b.place("desk", at(Vec3::new(dx, 0.0, back - 0.5)), face_street, Some(("Desk", 4, 2, LootTable::Desk, 0.9)), loot_rng);
            taken.push((Vec2::new(dx - 1.1, back - 1.1), Vec2::new(dx + 1.1, DEPTH)));
            let cx = s * (inner - 0.7);
            b.place("drawers", at(Vec3::new(cx, 0.0, back - 0.3)), face_street, Some(("Cabinet", 4, 3, LootTable::Desk, 0.75)), loot_rng);
            taken.push((Vec2::new(cx - 0.65, back - 0.6), Vec2::new(cx + 0.65, DEPTH)));
            let pos = at(Vec3::new(s * (inner - 0.25), 0.0, 5.6));
            let f = if s > 0.0 { face_nx } else { face_px };
            b.place("shelves", pos, f, shelf_loot, loot_rng);
            stock(b, pos, f, goods, 0.6, rng);
            taken.push((Vec2::new(s * inner - 0.6, 5.0), Vec2::new(s * inner + 0.6, 6.2)));
            // A long sideboard down the other wall: clothes, bags, the family silver.
            let (sx, sz) = (-s * (inner - 0.36), 3.4);
            let (lo, hi) = (Vec2::new(sx - 0.4, sz - 1.25), Vec2::new(sx + 0.4, sz + 1.25));
            if free(&taken, lo, hi) {
                b.place("sideboard", at(Vec3::new(sx, 0.0, sz)), if s > 0.0 { face_px } else { face_nx }, Some(("Sideboard", 5, 3, LootTable::Wardrobe, 1.3)), loot_rng);
                taken.push((lo, hi));
            }
        }
        Kind::Garage => {
            // Barrels down one side, a toolbox and jerrycans on the floor, a crate of guns now and then.
            let s = if rng.random_bool(0.5) { -1.0 } else { 1.0 };
            let mut z = 1.8;
            while z < back - 1.6 {
                b.place("barrel", at(Vec3::new(s * (inner - 0.4), 0.0, z)), yaw + rng.random_range(0.0..6.28), None, rng);
                z += 1.1;
            }
            taken.push((Vec2::new(s * inner - 0.9, 1.2), Vec2::new(s * inner + 0.9, back - 1.0)));
            let tx_ = -s * (inner - 0.8);
            b.place("toolbox", at(Vec3::new(tx_, 0.0, 2.4)), yaw + rng.random_range(-0.5..0.5), Some(("Toolbox", 3, 2, LootTable::Industrial, 0.6)), loot_rng);
            for dz in [3.1, 3.5] {
                let turn = yaw + rng.random_range(-0.3..0.3);
                b.place("jerrycan", at(Vec3::new(tx_ + 0.1, 0.0, dz)), turn, Some(("Jerrycan", 2, 2, LootTable::Fuel, 0.35)), loot_rng);
            }
            taken.push((Vec2::new(tx_ - 0.5, 2.0), Vec2::new(tx_ + 0.5, 3.8)));
            if rng.random_bool(0.6) {
                let e = b.place("weapon_crate", at(Vec3::new(-s * (inner - 1.2), 0.0, 5.0)), yaw + 0.2, Some(("Weapon crate", 6, 4, LootTable::Military, 0.9)), loot_rng);
                b.commands.entity(e).insert(Locked::new(Lock::Crate));
            } else {
                // Somebody's stash, shoved in the corner.
                b.place("stash", at(Vec3::new(-s * (inner - 0.9), 0.0, 5.0)), yaw + 0.15, Some(("Scav stash", 5, 3, LootTable::Stash, 0.9)), loot_rng);
            }
            taken.push((Vec2::new(-s * inner - 1.0, 4.4), Vec2::new(-s * inner + 1.0, 5.6)));
            // A rolling tool chest against the back wall.
            let cx_ = -s * (inner - 1.4);
            let (lo, hi) = (Vec2::new(cx_ - 0.45, back - 0.6), Vec2::new(cx_ + 0.45, back));
            if free(&taken, lo, hi) {
                b.place("tool_chest", at(Vec3::new(cx_, 0.0, back - 0.22)), face_street, Some(("Tool chest", 4, 3, LootTable::Tools, 0.7)), loot_rng);
                taken.push((lo, hi));
            }
        }
    }

    // Clutter on the floor: cardboard and plastic crates, some worth a look.
    let n = if pl.kind == Kind::Pharmacy { 1 } else { rng.random_range(2..5) };
    let mut placed = 0;
    for _ in 0..30 {
        if placed >= n {
            break;
        }
        let l = Vec2::new(rng.random_range(-inner + 0.5..inner - 0.5), rng.random_range(1.0..back - 0.5));
        let (lo, hi) = (l - Vec2::splat(0.4), l + Vec2::splat(0.4));
        if !free(&taken, lo, hi) {
            continue;
        }
        taken.push((lo, hi));
        if matches!(pl.kind, Kind::Flats | Kind::House) && placed == 0 {
            // A suitcase left behind when they fled.
            b.place("suitcase", at(Vec3::new(l.x, 0.0, l.y)), rng.random_range(0.0..6.28), Some(("Suitcase", 4, 3, LootTable::Suitcase, 0.55)), loot_rng);
            placed += 1;
            continue;
        }
        let name = if rng.random_bool(0.6) { "box" } else { "crate" };
        let loot = if rng.random_bool(0.4) { Some(("Box", 3, 2, if matches!(pl.kind, Kind::Flats | Kind::House) { LootTable::Civilian } else { table }, 0.5)) } else { None };
        b.place(name, at(Vec3::new(l.x, 0.0, l.y)), rng.random_range(0.0..6.28), loot, loot_rng);
        placed += 1;
    }
}
