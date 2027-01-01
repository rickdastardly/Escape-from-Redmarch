//! The high street: a row of abandoned shops, flats and garages either side of a road, a few
//! minutes' walk south of the spawn clearing (down on the mini map) along a dirt track. Scavs hold it, and it's the
//! first place worth looting: shelves, cabinets, cars, bins and a checkpoint with weapon crates.
//!
//! Everything is laid out from the tables below, so the street is the same every game.
//! Buildings are simple shells (walls with door and window openings, slabs, a flat roof) dressed
//! with Poly Haven textures and scanned props. The road runs along X at `ROAD_Z`.

use crate::{
    Interact, Interactable, WorldRng,
    computers::Rig,
    items::{LootBox, LootTable, roll_loot},
    locks::Lock,
    mason::{Builder, Prop},
    models as m,
    physics::Colliders,
    scans::Scans,
    surface as sf,
    terrain::Terrain,
    textures as tx,
    world::{Camps, WorldAssets},
};
use bevy::{mesh::VertexAttributeValues, prelude::*};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::{collections::HashMap, f32::consts::PI, sync::Arc};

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
pub(crate) const WIRE_R: f32 = 0.014;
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Shop,
    Pharmacy,
    Flats,
    Garage,
    Cafe,
    /// A cottage (village.rs): a front door, house windows and a front room.
    House,
}

pub(crate) struct Plot {
    pub x0: f32,
    pub w: f32,
    pub north: bool,
    pub floors: u8,
    pub brick: bool,
    pub kind: Kind,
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

pub struct Kit {
    pub concrete: Handle<StandardMaterial>,
    pub roof: Handle<StandardMaterial>,
    /// Pinewick's look (see `Look`): brick in seven kinds (material, metres per texture repeat),
    /// slate and tile for pitched roofs, painted fascia boards, window frame paints, roller
    /// shutters, and terracotta for chimney pots.
    pub bricks: Vec<(Handle<StandardMaterial>, f32)>,
    pub roofs: Vec<(Handle<StandardMaterial>, f32)>,
    pub fascias: Vec<Handle<StandardMaterial>>,
    pub frames: Vec<Handle<StandardMaterial>>,
    pub rollers: Vec<(Handle<StandardMaterial>, f32)>,
    pub terracotta: Handle<StandardMaterial>,
    pub planks: Handle<StandardMaterial>,
    pub sheet: Handle<StandardMaterial>,
    /// Interior finishes, indexed by `Kind as usize`: painted walls and floors.
    pub paint: [Handle<StandardMaterial>; 6],
    pub floors: [(Handle<StandardMaterial>, f32); 6],
    pub ceiling: Handle<StandardMaterial>,
    /// The kind made of panels, which shops have: 2.4 m to a repeat.
    pub panels: Handle<StandardMaterial>,
    /// Dark aluminium for shop window and door frames, and see-through glass.
    pub frame: Handle<StandardMaterial>,
    pub glass: Handle<StandardMaterial>,
    /// The same from across town: the sky in it, and no seeing through.
    pub glazed: Handle<StandardMaterial>,
    /// Church windows, in six colours.
    pub stained: Vec<Handle<StandardMaterial>>,
    pub skirting: Handle<StandardMaterial>,
    /// Painted shop signs by name (see `tools/make_signs.py`).
    pub signs: HashMap<&'static str, Handle<StandardMaterial>>,
    /// Facades: painted render in a few colours, white uPVC window frames, the dark of an empty
    /// room behind glass, curtain fabrics, black drainpipes and striped canvas awnings.
    pub renders: Vec<(Handle<StandardMaterial>, f32)>,
    pub upvc: Handle<StandardMaterial>,
    pub dark_room: Handle<StandardMaterial>,
    pub curtains: Vec<Handle<StandardMaterial>>,
    /// What's on the washing lines, washed thin and faded.
    pub linen: Vec<Handle<StandardMaterial>>,
    /// What sandbags are sewn from, half a metre to the repeat.
    pub sacking: Handle<StandardMaterial>,
    pub pipe: Handle<StandardMaterial>,
    pub awnings: Vec<Handle<StandardMaterial>>,
    /// Painted steel for back doors (green, oxblood, grey-blue, grey).
    pub steel: Vec<Handle<StandardMaterial>>,
    /// Weathering decals (`tools/make_weather.py`): rain streaks under sills and copings, and
    /// dirt rising from the ground. Soft alpha-blended stains laid just off the wall.
    pub streaks: Handle<StandardMaterial>,
    pub grime: Handle<StandardMaterial>,
    /// Posters and graffiti (`tools/make_notices.py`).
    pub notices: Handle<StandardMaterial>,
    /// What lies about on the ground (`tools/make_litter.py`).
    pub litter: Handle<StandardMaterial>,
    /// What's painted on the doors of marked rooms (`tools/make_stag.py`).
    pub stag: Handle<StandardMaterial>,
    /// A candle's flame: the same by day and by night.
    pub flame: Handle<StandardMaterial>,
    /// A dark painted plinth (the concrete photo read as speckled up close).
    pub plinth: Handle<StandardMaterial>,
    /// Indoor ambient light: a soft, warm cube map for the light probe in each room.
    pub indoor: Handle<Image>,
    /// Everything scanned, by name.
    pub props: HashMap<&'static str, Prop>,
    /// The ground of a street: paving flags, kerbstones and yards (material, metres per repeat).
    pub paving: (Handle<StandardMaterial>, f32),
    pub kerb: Handle<StandardMaterial>,
    pub yard: (Handle<StandardMaterial>, f32),
    /// Manholes and drains, and the weeds that come up between the stones.
    pub ironwork: HashMap<&'static str, (Handle<Mesh>, Handle<StandardMaterial>)>,
    pub weeds: Vec<Mesh>,
    pub weed_mat: Handle<StandardMaterial>,
    /// Weathered timber, stone for churches, bark, white road paint, white plastic, and cables.
    pub boards: Handle<StandardMaterial>,
    /// What sheds are clad in: corrugated sheet in a few colours, and weatherboard.
    pub sheets: Vec<(Handle<StandardMaterial>, f32)>,
    pub cladding: Vec<(Handle<StandardMaterial>, f32)>,
    pub stone: Vec<(Handle<StandardMaterial>, f32)>,
    pub bark: Handle<StandardMaterial>,
    /// Scanned boulders about 2 m across: as they are, and light ones for far off.
    pub rocks: [Vec<Mesh>; 2],
    pub rock: Handle<StandardMaterial>,
    pub chalk: Handle<StandardMaterial>,
    pub trim: Handle<StandardMaterial>,
    pub wire: Handle<crate::scans::WireMaterial>,
    /// What's sold in markets: red, orange, green, earth, pale, sacking, brown glass, a lit bulb,
    /// brass, leather and slate.
    pub wares: Vec<Handle<StandardMaterial>>,
    /// Everything there is in a home, on one sheet (`household.rs`), and wallpapers, a metre to
    /// the repeat.
    pub things: Handle<StandardMaterial>,
    /// Everything shops sell (`stores.rs`).
    pub stores: Handle<StandardMaterial>,
    /// And every computer (`computers.rs`).
    pub computers: Handle<StandardMaterial>,
    pub papers: Vec<Handle<StandardMaterial>>,
}

/// The kit, for whatever goes up after the start.
#[derive(Resource, Clone)]
pub struct Masonry(pub Arc<Kit>);

/// A scanned prop scaled to `height` metres, standing on y = 0. Returns the mesh and its size.
pub(crate) fn prop(src: &m::ModelSrc, filter: impl Fn(&str) -> bool, height: Option<f32>) -> (Mesh, Vec3) {
    prop_as(src, m::Detail::Close, filter, height)
}

fn prop_as(src: &m::ModelSrc, detail: m::Detail, filter: impl Fn(&str) -> bool, height: Option<f32>) -> (Mesh, Vec3) {
    let mut mesh = m::whole_as(src, detail, filter);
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

/// A row of kerb stones `len` metres long, centred on the origin with its top at y = 0 and its face
/// towards +Z: 91 cm blocks with a worn edge, none quite level with the next.
pub(crate) fn kerb_mesh(len: f32, rng: &mut StdRng) -> Mesh {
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
pub(crate) fn wall_pieces(len: f32, height: f32, openings: &[(f32, f32, f32, f32)]) -> Vec<(Vec2, Vec2)> {
    let mut out = Vec::new();
    let mut x = -len * 0.5;
    let mut ops: Vec<_> = openings.to_vec();
    ops.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.total_cmp(&b.2)));
    // Openings one above the other share a column of wall.
    for column in ops.chunk_by(|a, b| (a.0 - b.0).abs() < 0.01) {
        let (cx, w, ..) = column[0];
        let (a, b) = (cx - w * 0.5, cx + w * 0.5);
        if a > x + 0.01 {
            out.push((Vec2::new((x + a) * 0.5, height * 0.5), Vec2::new(a - x, height)));
        }
        let mut y = 0.0;
        for &(.., bot, top) in column {
            if bot > y + 0.01 {
                out.push((Vec2::new(cx, (y + bot) * 0.5), Vec2::new(w, bot - y)));
            }
            y = top;
        }
        if y < height - 0.01 {
            out.push((Vec2::new(cx, (y + height) * 0.5), Vec2::new(w, height - y)));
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
    let numbers = std::cell::Cell::new(0u64);
    // Which building a cupboard's in, for the save.
    let numbered = || {
        numbers.set(numbers.get() + 1);
        numbers.get()
    };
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
    worn.wear(&concrete, 3.0, sf::Wear::CONCRETE_WALL, &mut mats);
    // Roofs face the sky too, so they're matte for the same reason, and their relief is only there
    // from close by (from the air, slate sparkled like grain).
    let roofs: Vec<_> = [(&tx::SLATE_GREY, 1.0, 3.0), (&tx::CLAY_TILES, 0.9, 2.5), (&tx::MOSSY_TILES, 1.0, 3.0)]
        .into_iter()
        .map(|(set, b, metres)| {
            let slates = mats.add(StandardMaterial { metallic_roughness_texture: None, perceptual_roughness: 0.95, reflectance: 0.2, ..tx::material(set, &mut images, b) });
            worn.roofing(&slates, metres, &mut mats);
            (slates, metres)
        })
        .collect();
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
    worn.wear(&roof, 4.0, sf::Wear::CONCRETE_WALL, &mut mats);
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
    // (Limewash nobody has touched up, and half of it on the pavement.)
    const FALLING: [f32; 3] = [0.90, 0.86, 0.77];
    let scanned: Vec<_> = [
        painted([1.0, 0.93, 0.72]), // cream
        (sf::CONCRETE_CAST, sf::Wear::CONCRETE_WALL),
        painted(FALLING),
        painted([0.62, 0.74, 0.62]), // sage
        painted([0.80, 0.80, 0.74]), // stone
        (sf::CONCRETE_LAYERS, sf::Wear::CONCRETE_WALL),
        (sf::RENDER_OCHRE, sf::Wear::RENDER_CALM),
        painted([0.68, 0.75, 0.80]), // faded blue
        (sf::RENDER_MOULD, sf::Wear::RENDER_CALM),
        painted([0.98, 0.76, 0.64]), // buff pink
        (sf::RENDER_BARE, sf::Wear::RENDER),
        painted([1.05, 1.05, 1.0]), // chalk
    ]
    .into_iter()
    .filter_map(|(set, finish)| {
        let wall = worn.set(&set, finish, &mut mats)?;
        if set.tint == FALLING {
            worn.broken(&wall.0, 0.075);
        }
        Some(wall)
    })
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
    worn.wear(&plinth, RENDER_TEX, sf::Wear::RENDER, &mut mats);
    let flat = |c: Color, rough: f32, mats: &mut Assets<StandardMaterial>| mats.add(StandardMaterial { base_color: c, perceptual_roughness: rough, reflectance: 0.3, ..default() });
    let upvc = flat(Color::srgb(0.80, 0.80, 0.77), 0.55, &mut mats);
    // Painted timber: slate, bottle green, oxblood, navy, cream and teal fascias; frames in
    // white uPVC, cream, black, dark brown and green.
    let fascias: Vec<_> = [[0.13, 0.135, 0.14], [0.16, 0.2, 0.19], [0.25, 0.07, 0.06], [0.06, 0.09, 0.17], [0.72, 0.68, 0.56], [0.05, 0.19, 0.19]]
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
    let weave = tx::material(&tx::CANVAS, &mut images, 1.0);
    let linen = [[0.70, 0.69, 0.65], [0.62, 0.60, 0.53], [0.27, 0.33, 0.43], [0.45, 0.23, 0.20], [0.35, 0.38, 0.30], [0.60, 0.47, 0.26]]
        .into_iter()
        .map(|c| mats.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), base_color_texture: None, metallic_roughness_texture: None, perceptual_roughness: 0.93, metallic: 0.0, reflectance: 0.2, ..weave.clone() }))
        .collect();
    let rocks = [crate::models::Detail::Close, crate::models::Detail::Far]
        .map(|d| crate::models::parts_as(&crate::models::ROCK_MOSS_2, d, |_| true).into_iter().map(|(_, m)| crate::world::normalise_rock(m)).collect());
    let rock = mats.add(crate::models::material(&crate::models::ROCK_MOSS_2.tex, &mut images, Color::WHITE));
    let sacking = mats.add(tx::material(&tx::HESSIAN, &mut images, 1.15));
    let pipe = mats.add(StandardMaterial { base_color: Color::srgb(0.2, 0.205, 0.2), perceptual_roughness: 0.75, reflectance: 0.3, ..default() });
    let steel: Vec<_> = [Color::srgb(0.09, 0.15, 0.11), Color::srgb(0.2, 0.06, 0.05), Color::srgb(0.19, 0.23, 0.26), Color::srgb(0.27, 0.28, 0.27)]
        .into_iter()
        .map(|c| mats.add(StandardMaterial { base_color: c, perceptual_roughness: 0.62, reflectance: 0.3, ..default() }))
        .collect();
    // Striped canvas, faded by years of sun: one stripe pair per texture repeat (0.6 m).
    let awnings = [([46, 78, 58], [214, 206, 182]), ([118, 38, 36], [222, 212, 190]), ([38, 52, 82], [220, 218, 208]), ([92, 30, 58], [206, 160, 78]), ([62, 116, 122], [226, 224, 214])]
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
        // Whitewash, forty years ago.
        let mut m = interior(&tx::STUCCO, 1.0, false, &mut images);
        m.base_color = Color::srgb(0.80, 0.78, 0.71);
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
    let weeds: Vec<Mesh> = m::parts(&m::GRASS, |n| n.contains("LOD0"))
        .into_iter()
        .filter(|(n, g)| !n.contains("large") && g.indices().map_or(0, |i| i.len()) < 3000)
        .map(|(_, g)| g)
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
    let wire = wires.add(crate::scans::wire_material(WIRE_R));
    let boards = mats.add(tx::material(&tx::PLANKS, &mut images, 0.55));
    let mut kinds = |sets: &[sf::Set4k], or: (Handle<StandardMaterial>, f32)| -> Vec<_> {
        let all: Vec<_> = sets.iter().filter_map(|s| worn.set(s, sf::Wear::SHEET, &mut mats)).collect();
        if all.is_empty() { vec![or] } else { all }
    };
    let sheets = kinds(&[sf::SHEET_GREY, sf::SHEET_GREEN, sf::SHEET_RED], (sheet.clone(), 2.2));
    let cladding = kinds(&[sf::BOARDS_GREY, sf::BOARDS_LAPPED, sf::BOARDS_BROWN], (boards.clone(), 2.4));
    let mut stone: Vec<_> = [&sf::STONE_RUBBLE, &sf::STONE_ASHLAR, &sf::STONE_ROUGH].into_iter().filter_map(|set| worn.set(set, sf::Wear::WALL, &mut mats)).collect();
    if stone.is_empty() {
        stone.push((concrete.clone(), 3.0));
    }
    // (Numbers 7, 8 and 9 in town.rs.)
    bricks.extend(stone.iter().cloned());
    let chalk = flat(Color::srgb(0.62, 0.62, 0.59), 0.85, &mut mats);
    let trim = flat(Color::srgb(0.74, 0.74, 0.71), 0.6, &mut mats);
    let skirting = mats.add(StandardMaterial { base_color: Color::srgb(0.16, 0.14, 0.12), perceptual_roughness: 0.55, ..default() });
    let indoor = indoor_cubemap(&mut images);
    let sheet_of = |png: &[u8], images: &mut Assets<Image>| {
        let png = image::load_from_memory(png).expect("a picture").into_rgba8();
        images.add(crate::procgen::image_with_mips(png.width(), png.pixels().map(|p| p.0).collect(), true))
    };
    let glass = mats.add(StandardMaterial {
        base_color_texture: Some(sheet_of(include_bytes!("../assets/textures/weather/glass.png"), &mut images)),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.06,
        reflectance: 0.6,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let glazed = mats.add(StandardMaterial { base_color: Color::srgb(0.09, 0.11, 0.13), perceptual_roughness: 0.12, reflectance: 0.7, ..default() });
    let notices = {
        let sheet = sheet_of(include_bytes!("../assets/textures/weather/notices.png"), &mut images);
        mats.add(StandardMaterial { base_color: Color::srgb(0.86, 0.86, 0.86), base_color_texture: Some(sheet), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.92, reflectance: 0.2, ..default() })
    };
    let litter = {
        let sheet = sheet_of(include_bytes!("../assets/textures/weather/litter.png"), &mut images);
        mats.add(StandardMaterial { base_color: Color::srgb(0.82, 0.81, 0.79), base_color_texture: Some(sheet), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.94, reflectance: 0.2, ..default() })
    };
    let stag = {
        let sheet = sheet_of(include_bytes!("../assets/textures/weather/stag.png"), &mut images);
        mats.add(StandardMaterial { base_color_texture: Some(sheet), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.55, reflectance: 0.35, ..default() })
    };
    let things = {
        let shine = image::load_from_memory(include_bytes!("../assets/textures/home/shine.png")).expect("a picture").into_rgba8();
        let shine = images.add(crate::procgen::image_with_mips(shine.width(), shine.pixels().map(|p| p.0).collect(), false));
        mats.add(StandardMaterial {
            base_color_texture: Some(sheet_of(include_bytes!("../assets/textures/home/things.png"), &mut images)),
            metallic_roughness_texture: Some(shine),
            perceptual_roughness: 1.0,
            metallic: 1.0,
            reflectance: 0.35,
            ..default()
        })
    };
    let stores = {
        let sheet = sheet_of(include_bytes!("../assets/textures/home/stores.png"), &mut images);
        mats.add(StandardMaterial { base_color_texture: Some(sheet), perceptual_roughness: 0.62, reflectance: 0.3, ..default() })
    };
    let computers = {
        let shine = image::load_from_memory(include_bytes!("../assets/textures/home/computers_shine.png")).expect("a picture").into_rgba8();
        let shine = images.add(crate::procgen::image_with_mips(shine.width(), shine.pixels().map(|p| p.0).collect(), false));
        mats.add(StandardMaterial {
            base_color_texture: Some(sheet_of(include_bytes!("../assets/textures/home/computers.png"), &mut images)),
            metallic_roughness_texture: Some(shine),
            emissive_texture: Some(sheet_of(include_bytes!("../assets/textures/home/computers_glow.png"), &mut images)),
            emissive: LinearRgba::gray(0.55),
            perceptual_roughness: 1.0,
            metallic: 1.0,
            reflectance: 0.4,
            ..default()
        })
    };
    let papers = [&include_bytes!("../assets/textures/home/paper0.png")[..], include_bytes!("../assets/textures/home/paper1.png"), include_bytes!("../assets/textures/home/paper2.png")]
        .map(|png| mats.add(StandardMaterial { base_color_texture: Some(sheet_of(png, &mut images)), perceptual_roughness: 0.92, reflectance: 0.2, ..default() }))
        .to_vec();
    // Panels in a grid, for shops: four of them to a repeat.
    let panels = mats.add(StandardMaterial { base_color_texture: Some(sheet_of(include_bytes!("../assets/textures/home/panels.png"), &mut images)), perceptual_roughness: 0.92, reflectance: 0.2, ..default() });
    for m in frames.iter().skip(1).chain(&fascias).chain([&skirting, &trim]) {
        worn.painted(m, false, &mut mats);
    }
    for m in steel.iter().chain([&pipe, &frame]) {
        worn.painted(m, true, &mut mats);
    }
    for m in paint.iter().chain([&ceiling, &panels]) {
        worn.indoors(m, 2.5, false, &mut mats);
    }
    for m in &papers {
        worn.indoors(m, 1.0, true, &mut mats);
    }
    let flame = mats.add(StandardMaterial { base_color: Color::LinearRgba(LinearRgba::rgb(5.0, 2.9, 1.0)), unlit: true, ..default() });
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
        let ((close, size), (far, _)) = (prop(src, filter, h), prop_as(src, m::Detail::Far, filter, h));
        props.insert(name, Prop { close: meshes.add(close), far: meshes.add(far), mat: mats.add(m::material(&src.tex, &mut images, tint)), size });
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
        let far = meshes.add(m::whole_as(&m::MILITARY_CRATE, m::Detail::Far, |n| n.ends_with("_a")));
        Prop { close: world.mil_crate.clone(), far, mat: world.mil_crate_mat.clone(), size: Vec3::new(1.2, 0.55, 0.62) }
    };
    props.insert("weapon_crate", mil);
    let mut wares: Vec<_> = [([0.42, 0.045, 0.03], 0.42), ([0.66, 0.26, 0.05], 0.6), ([0.27, 0.36, 0.17], 0.75), ([0.36, 0.25, 0.14], 0.85), ([0.76, 0.71, 0.58], 0.65), ([0.46, 0.38, 0.25], 0.98), ([0.16, 0.075, 0.025], 0.12)]
        .into_iter()
        .map(|(c, rough)| flat(Color::srgb(c[0], c[1], c[2]), rough, &mut mats))
        .collect();
    wares.push(mats.add(StandardMaterial { base_color: Color::srgb(1.0, 0.86, 0.6), emissive: LinearRgba::rgb(9.0, 5.2, 2.0), ..default() }));
    wares.push(mats.add(StandardMaterial { base_color: Color::srgb(0.62, 0.45, 0.2), metallic: 0.85, perceptual_roughness: 0.38, ..default() }));
    wares.push(flat(Color::srgb(0.17, 0.09, 0.05), 0.55, &mut mats));
    wares.push(flat(Color::srgb(0.07, 0.075, 0.08), 0.7, &mut mats));
    // Dug earth, and the leaves of what's grown in it: cabbage, potato and bean, and onion.
    wares.push({
        let mut m = interior(&tx::FOREST_GROUND, 1.0, true, &mut images);
        m.base_color = Color::linear_rgb(0.40, 0.30, 0.24);
        mats.add(m)
    });
    for c in [[0.20, 0.28, 0.20], [0.16, 0.235, 0.085], [0.24, 0.31, 0.15]] {
        wares.push(mats.add(StandardMaterial { base_color: Color::srgb_from_array(c), perceptual_roughness: 0.75, reflectance: 0.2, cull_mode: None, double_sided: true, ..default() }));
    }
    // The map on a planning table.
    wares.push(mats.add(StandardMaterial { base_color_texture: Some(sheet_of(include_bytes!("../assets/textures/weather/map.png"), &mut images)), perceptual_roughness: 0.9, reflectance: 0.2, ..default() }));
    let kit = Kit { concrete, roof, bricks, roofs, fascias, frames, rollers, terracotta, planks, sheet, paint, floors, ceiling, panels, frame, glass, glazed, stained: crate::landmarks::stained(&mut mats), skirting, signs, renders, upvc, dark_room, curtains, linen, sacking, pipe, awnings, steel, streaks, grime, notices, litter, stag, flame, plinth, indoor, props, paving: (paving, paving_m), kerb, yard: (yard, yard_m), ironwork, weeds, weed_mat: mats_weeds, boards, sheets, cladding, stone, bark: world.bark_mat.clone(), rocks, rock, chalk, trim, wire: wire.clone(), wares, things, stores, computers, papers };
    let mut b = Builder::new(&kit, Vec3::new((X0 + X1) * 0.5, y, ROAD_Z), false);
    let len = X1 - X0;
    let mid = (X0 + X1) * 0.5;

    // Road and pavements with kerbs.
    let k = asphalt.clone();
    b.slab(Vec3::new(mid, y - 0.1, ROAD_Z), Vec3::new(len + 8.0, 0.24, ROAD_HALF * 2.0), 0.0, k, asphalt_m, false);
    for s in [-1.0, 1.0] {
        let z = ROAD_Z + s * (ROAD_HALF + WALK * 0.5);
        b.slab(Vec3::new(mid, y + 0.0, z), Vec3::new(len, 0.3, WALK), 0.0, kit.paving.0.clone(), kit.paving.1, true);
    }
    let top = y + 0.02;
    for s in [-1.0, 1.0] {
        // The kerb's face stands a little proud of the pavement slab behind it.
        let at = Vec3::new(mid, y + 0.156, ROAD_Z + s * (ROAD_HALF + 0.135));
        let mesh = kerb_mesh(len, &mut rng);
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(kit.kerb.clone()), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(if s > 0.0 { PI } else { 0.0 }))));
    }
    // Ironwork let into the ground: manholes down the lanes, square covers in the pavement, and a
    // drain in the gutter every so often.
    for (name, spots) in [
        ("manhole", vec![(-41.0, 1.5), (-14.2, -1.9), (9.0, 1.7), (30.5, -1.6)]),
        ("inspection", vec![(-33.0, 5.3), (-5.5, -5.4), (15.5, 5.2)]),
        ("gully", (0..6).flat_map(|i| [(X0 + 8.0 + i as f32 * 17.0, 1.0), (X0 + 15.0 + i as f32 * 17.0, -1.0)]).filter(|g| g.0 < X1).map(|(x, s)| (x, s * (ROAD_HALF - 0.27))).collect()),
    ] {
        let (mesh, mat) = kit.ironwork[name].clone();
        for (i, (x, dz)) in spots.into_iter().enumerate() {
            let h = if name == "inspection" { y + 0.15 } else { top };
            // Drains sit square to the kerb; round covers whichever way they were dropped back.
            let yaw = if name == "manhole" { i as f32 * 1.9 } else if dz > 0.0 { PI } else { 0.0 };
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(x, h + 0.004, ROAD_Z + dz).with_rotation(Quat::from_rotation_y(yaw)), bevy::light::NotShadowCaster));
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
    for _ in 0..110 {
        let side = if rng.random_bool(0.5) { -1.0 } else { 1.0 };
        let (z, h) = if rng.random_bool(0.55) {
            (if side > 0.0 { NORTH_FRONT - 0.15 } else { SOUTH_FRONT + 0.15 }, y + 0.15)
        } else {
            (ROAD_Z + side * (ROAD_HALF + 0.08), top)
        };
        let at = Vec3::new(rng.random_range(X0 + 0.5..X1 - 0.5), h, z);
        let weed = &kit.weeds[rng.random_range(0..kit.weeds.len())];
        b.piece(weed, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(rng.random_range(0.0..6.28))).with_scale(Vec3::splat(rng.random_range(1.4..2.4))), kit.weed_mat.clone(), false);
    }

    b.unswept(|x, up, z| Vec3::new(mid + x, y + up, ROAD_Z + z), 0.0, len, ROAD_HALF, WALK);

    // Back yards: a concrete apron behind each row.
    for z in [SOUTH_FRONT - DEPTH - 0.5, NORTH_FRONT + DEPTH + 0.5] {
        b.slab(Vec3::new(mid, y - 0.12, z), Vec3::new(len, 0.24, 1.0), 0.0, kit.yard.0.clone(), kit.yard.1, false);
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
        let site = street_site(pl);
        let mut h = Builder::new(&kit, Vec3::new(site.0.x, y, site.0.y), false);
        building(&mut h, pl, site, nth[pl.kind as usize], &look, y, &mut rng, &mut world_rng.0);
        h.out.raise(&mut commands, &mut meshes, &mut colliders, &kit, Some(numbered()), &|_, _, _, _| None);
        nth[pl.kind as usize] += 1;
    }

    // Power poles down the north pavement, every other one with a street lamp (dead: the power's
    // long gone), and the cables still up between them.
    let poles: Vec<Vec3> = (0..7).map(|i| Vec3::new(X0 + 5.0 + i as f32 * 14.8, y + 0.15, ROAD_Z + ROAD_HALF + 0.55)).collect();
    for (i, at) in poles.iter().enumerate() {
        // The lamp reaches out over the road (its arm runs along the model's +Z).
        let id = if i % 2 == 0 { "pole_lamp" } else { "pole" };
        scans.stand(&mut commands, &mut colliders, id, *at, PI, Vec3::new(0.34, 6.6, 0.3));
    }
    for (n, w) in poles.windows(2).enumerate() {
        for (i, (h, z)) in crate::scans::WIRES.iter().enumerate() {
            // One came down years ago.
            if (n * 5 + i) % 11 == 7 {
                continue;
            }
            let off = Vec3::new(0.0, *h, -z);
            let mesh = meshes.add(crate::scans::cable(w[0] + off, w[1] + off, 0.38 + 0.05 * ((n * 3 + i * 2) % 4) as f32, WIRE_R));
            commands.spawn((Mesh3d(mesh), MeshMaterial3d(wire.clone()), Transform::default(), bevy::light::NotShadowCaster));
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
        let (e, b) = scans.car(&mut commands, &mut colliders, id, Vec3::new(x, y + 0.02, ROAD_Z + dz), turn - PI * 0.5, Vec3::Y, 0, &mut world_rng.0);
        commands.entity(e).insert((b, crate::mason::Stocked { site: numbered(), nth: 0 }, crate::mason::Refills(crate::items::LootTable::Boot)));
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
        let (e, b) = scans.car(&mut commands, &mut colliders, id, Vec3::new(at.x, terrain.height(at.x, at.y), at.y), yaw, ground, crate::region::REGION.land_at(at), &mut world_rng.0);
        commands.entity(e).insert((b, crate::mason::Stocked { site: numbered(), nth: 0 }, crate::mason::Refills(crate::items::LootTable::Boot)));
    }
    // Skips behind the shops.
    for (x, z, turn) in [(-50.0, Z0 - 0.4, 0.06), (3.5, Z0 - 0.5, -0.08), (-24.0, Z1 + 0.5, PI + 0.05)] {
        let at = Vec3::new(x, terrain.height(x, z), z);
        let e = scans.stand(&mut commands, &mut colliders, "dumpster", at, turn, Vec3::new(1.95, 1.45, 1.15));
        commands.entity(e).insert((
            LootBox::filled("Dumpster", 5, 3, roll_loot(LootTable::Bin, &mut world_rng.0)),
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
        b.place("bin", at, rng.random_range(-0.4..0.4), Some(("Bin", 3, 2, LootTable::Bin, 0.6)), &mut world_rng.0);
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
            b.block("tyres", at + Vec3::Y * 0.08 * n as f32, Vec3::new(0.3, 0.08 * n as f32, 0.3), 0.0);
        } else {
            b.place("box", at, rng.random_range(0.0..6.28), None, &mut rng);
        }
    }

    // Scavs hang out here: two camp points along the road, each with a fire going in an oil drum.
    for (x, dx, dz) in [(-30.0, 2.6, 2.3), (14.0, -2.2, -2.4)] {
        let at = Vec3::new(x + dx, y + 0.02, ROAD_Z + dz);
        b.place("barrel", at, x, None, &mut rng);
        let top = at + Vec3::Y * b.kit.props["barrel"].size.y;
        let e = commands.spawn((Name::new("Barrel fire"), Transform::from_translation(top), Visibility::default())).id();
        crate::fire::burn(&mut commands, &world.fire, e, top, 0.6);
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
            let site = v.site(c);
            let mut h = Builder::new(&kit, Vec3::new(site.0.x, vy, site.0.y), false);
            building(&mut h, &pl, site, nth[kind as usize], &look, vy, &mut rng, &mut world_rng.0);
            nth[kind as usize] += 1;
            if kind == Kind::House {
                garden_wall(&mut h, site, c.w, vy, &wall, tex);
            }
            h.out.raise(&mut commands, &mut meshes, &mut colliders, &kit, Some(numbered()), &|_, _, _, _| None);
            i += 1;
        }
        let spot = v.scav_spot();
        camps.0.push(Vec3::new(spot.x, vy, spot.y));
    }
    b.out.raise(&mut commands, &mut meshes, &mut colliders, &kit, Some(numbered()), &|_, _, _, _| None);
    crate::pitches::build(&kit, &mut commands, &mut meshes, &mut colliders, &terrain);
    commands.insert_resource(Masonry(Arc::new(kit)));
    commands.insert_resource(scans);
}

/// A low wall round a cottage's front garden: along the lane with a gap at the front door's
/// path, and back to the house at both ends, capped with concrete.
pub(crate) fn garden_wall(b: &mut Builder, (front, yaw): (Vec2, f32), w: f32, y: f32, mat: &Handle<StandardMaterial>, tex: f32) {
    let rot = Quat::from_rotation_y(yaw);
    let at = |l: Vec3| Vec3::new(front.x, y, front.y) + rot * l;
    let (h, t) = (0.75, 0.24);
    let len = w + 1.0;
    let z = -crate::village::GARDEN + 0.25;
    let door_x = -w * 0.5 + 1.5;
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

/// How far out from the front of a shop its closed shutter's slats are (see `building`).
const SHUTTER_FACE: f32 = -0.43;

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
    ("stall_scrap", include_bytes!("../assets/signs/stall_scrap.png")),
    ("stall_food", include_bytes!("../assets/signs/stall_food.png")),
    ("stall_guns", include_bytes!("../assets/signs/stall_guns.png")),
    ("stall_medicine", include_bytes!("../assets/signs/stall_medicine.png")),
    ("stall_curios", include_bytes!("../assets/signs/stall_curios.png")),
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
pub(crate) const SHELF_LEVELS: [f32; 5] = [0.101, 0.55, 1.0, 1.449, 1.898];
pub(crate) const SHELF_W: f32 = 0.97;

/// Goods sitting on one shelving unit standing at `pos` (world), turned by `yaw`. Shelves are
/// part-ransacked: some boards are bare, and there are gaps where things were taken.
pub(crate) fn stock(b: &mut Builder, pos: Vec3, yaw: f32, goods: &[&'static str], fill: f64, rng: &mut StdRng) {
    let rot = Quat::from_rotation_y(yaw);
    // Most boards have goods on them, and the rest something bigger.
    let mine: [bool; SHELF_LEVELS.len()] = crate::stores::boards(pos);
    crate::stores::fill(b, pos, yaw, &SHELF_LEVELS, &mine, (SHELF_W, 0.45), crate::stores::Trade::of(goods), fill.max(0.6));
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
            let size = b.kit.props[name].size;
            if !top && size.y > 0.42 {
                continue;
            }
            let (along, across) = if size.z > 0.42 { (size.z, size.x) } else { (size.x, size.z) };
            if x + along > SHELF_W * 0.5 - 0.03 {
                break;
            }
            // (The dice are thrown either way, so that nothing else has moved.)
            if rng.random_bool(0.78) {
                let turn = if size.z > 0.42 { PI * 0.5 } else { 0.0 } + if rng.random_bool(0.5) { 0.0 } else { PI } + rng.random_range(-0.12..0.12);
                let slack = ((0.42 - across) * 0.5).max(0.0);
                let l = Vec3::new(x + along * 0.5, level + 0.004, rng.random_range(-slack..=slack));
                if !mine[i] {
                    b.decor(name, pos + rot * l, rot * Quat::from_rotation_y(turn), 1.0);
                }
            }
            x += along + rng.random_range(0.015..0.05);
        }
    }
}

/// One building on a plot: shell, openings, roof, sign, its interior finish and its furniture.
/// How one building looks: its wall finish (and metres per texture repeat), a pitched roof's
/// covering if it has one (flat behind a parapet otherwise), the fascia paint over the shop,
/// the window frame paint, and whether its shop windows have roller shutters.
pub(crate) struct Look {
    pub wall: Handle<StandardMaterial>,
    pub tex: f32,
    pub roof: Option<(Handle<StandardMaterial>, f32)>,
    pub fascia: Handle<StandardMaterial>,
    pub frame: Handle<StandardMaterial>,
    pub rollers: bool,
}

/// The centre of a street plot's front wall and its facing (see `building`).
fn street_site(pl: &Plot) -> (Vec2, f32) {
    let (front_z, yaw) = if pl.north { (NORTH_FRONT, 0.0) } else { (SOUTH_FRONT, PI) };
    (Vec2::new(pl.x0 + pl.w * 0.5, front_z), yaw)
}

/// `site`: the centre of the front wall (x, z) and the yaw that turns the building's local +Z
/// into it from the front.
#[allow(clippy::too_many_arguments)]
pub(crate) fn building(b: &mut Builder, pl: &Plot, site: (Vec2, f32), nth: usize, look: &Look, y: f32, rng: &mut StdRng, loot_rng: &mut StdRng) {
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
    // This building's window frames.
    b.trim = look.frame.clone();
    b.top = Some(height + 0.18);
    let c = b.kit.concrete.clone();
    let k = pl.kind as usize;

    // Floor slab (its top is the shop floor) and ceiling / roof.
    let (floor_mat, floor_tex) = b.kit.floors[k].clone();
    b.slab(at(Vec3::new(0.0, -0.25, DEPTH * 0.5)), Vec3::new(w, 0.5, DEPTH), yaw, floor_mat, floor_tex, true);
    use crate::ground::Ground;
    b.floor([Ground::Tile, Ground::Tile, Ground::Wood, Ground::Concrete, Ground::Tile, Ground::Wood][k]);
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
                // Four panels, a rail across it, and a knob.
                for (u, v, pw, ph) in [(0.28, 0.72, 0.3, 0.42), (0.72, 0.72, 0.3, 0.42), (0.28, 0.24, 0.3, 0.3), (0.72, 0.24, 0.3, 0.3)] {
                    let (pw, ph) = (lw * pw, dh * ph);
                    for (du, dv, sx, sy) in [(0.0, ph * 0.5, pw, 0.022), (0.0, -ph * 0.5, pw, 0.022), (pw * 0.5, 0.0, 0.022, ph), (-pw * 0.5, 0.0, 0.022, ph)] {
                        b.slab(pt(lw * u + du, dh * v + dv), Vec3::new(sx, sy, 0.068), leaf_yaw, look.fascia.clone(), 1.0, false);
                    }
                }
                let brass = b.kit.wares[8].clone();
                b.slab(pt(lw - 0.07, dh * 0.47), Vec3::new(0.045, 0.045, 0.17), leaf_yaw, brass.clone(), 1.0, false);
                b.slab(pt(lw * 0.5, dh * 0.47), Vec3::new(0.24, 0.05, 0.06), leaf_yaw, brass, 1.0, false);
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
            b.decor_as("shutter", Transform::from_translation(at(Vec3::new(sx, 0.0, -0.32))).with_rotation(rot * Quat::from_rotation_y(PI)).with_scale(Vec3::new(1.6, 1.05, 1.0)));
            b.solid(at(Vec3::new(sx, 1.25, WALL * 0.5)), Vec3::new(0.85, 1.25, 0.2), yaw);
            // Nobody's cleaned it since, and somebody's written on it.
            let face = rot * Quat::from_rotation_y(PI);
            b.stain(at(Vec3::new(sx, 1.25, SHUTTER_FACE)), face, 1.5, 2.2, 1.7, rng.random(), true);
            b.stain(at(Vec3::new(sx, 1.35, SHUTTER_FACE - 0.004)), face, 1.5, 2.0, 1.1, rng.random(), false);
            if rng.random_bool(0.6) {
                b.notice(at(Vec3::new(sx, 1.2, SHUTTER_FACE - 0.008)), face, Vec2::new(1.44, 0.9), 16 + rng.random_range(0..16));
            }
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
            b.piece(&Rectangle::new(qh * 12.0, qh).into(), Transform::from_translation(at(Vec3::new(door_x, ground_h - 0.35, -0.122))).with_rotation(rot * Quat::from_rotation_y(PI)), mat, false);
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
        b.board(Transform::from_translation(at(Vec3::new(0.0, a_top - drop * 0.5, -proj * 0.5))).with_rotation(tilt), Vec3::new(aw, 0.02, len), mat.clone(), 0.6);
        b.board(Transform::from_translation(at(Vec3::new(0.0, a_top - drop - 0.11, -proj))).with_rotation(rot), Vec3::new(aw, 0.24, 0.02), mat, 0.6);
        // Folding arms, just under the canvas and following its slope.
        for s in [-1.0, 1.0] {
            let c = at(Vec3::new(s * (aw * 0.5 - 0.1), a_top - drop * 0.5, -proj * 0.5)) - tilt * Vec3::Y * 0.03;
            b.board(Transform::from_translation(c).with_rotation(tilt), Vec3::new(0.03, 0.03, len), b.kit.frame.clone(), 1.0);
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
                b.block("cafe table", at(t + Vec3::Y * 0.37), Vec3::new(0.35, 0.37, 0.35), yaw);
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
        b.board(Transform::from_translation(c).with_rotation(tilt), Vec3::new(4.4, 0.04, len), b.kit.sheet.clone(), 1.5);
        for s in [-1.0, 1.0] {
            b.board(Transform::from_translation(c + rot * Vec3::X * s * 2.05 - tilt * Vec3::Y * 0.045).with_rotation(tilt), Vec3::new(0.05, 0.05, len - 0.1), b.kit.frame.clone(), 1.0);
        }
    }

    finery(b, pl, &at, yaw, nth, look, height, door_x, &ground);
    if b.shell {
        // From across town a window is only dark.
        let dark = b.kit.dark_room.clone();
        b.slab(at(Vec3::new(0.0, STOREY * 0.5, DEPTH * 0.5)), Vec3::new(w - 2.0 * WALL - 0.1, STOREY - 0.3, DEPTH - 2.0 * WALL - 0.1), yaw, dark, 1.0, false);
        return;
    }

    // Interior finish on the ground floor (the boarded-up floors above are out of reach):
    // painted plaster over the inside of every wall, and a ceiling.
    let ceil = if pl.floors > 1 { STOREY - 0.14 } else { STOREY - 0.05 };
    let paint = b.kit.paint[k].clone();
    let skin = 0.02;
    // Homes have paper on the walls of the front room, and paint in the kitchen.
    let home = matches!(pl.kind, Kind::Flats | Kind::House);
    let (paper, paper_m) = if home { (b.kit.papers[nth % b.kit.papers.len()].clone(), 1.0) } else { (paint.clone(), 2.5) };
    for (cxy, size) in wall_pieces(w, ceil, &ground) {
        b.slab(at(Vec3::new(cxy.x, cxy.y, WALL + skin * 0.5)), Vec3::new(size.x, size.y, skin), yaw, paper.clone(), paper_m, false);
    }
    for (cxy, size) in wall_pieces(w, ceil, &back_open) {
        b.slab(at(Vec3::new(-cxy.x, cxy.y, DEPTH - WALL - skin * 0.5)), Vec3::new(size.x, size.y, skin), yaw, paint.clone(), 2.5, false);
    }
    for s in [-1.0, 1.0] {
        let x = s * (w * 0.5 - WALL - skin * 0.5);
        if home {
            // (All the way down the hall.)
            let to = if s < 0.0 { DEPTH - WALL } else { ACROSS };
            b.slab(at(Vec3::new(x, ceil * 0.5, (WALL + to) * 0.5)), Vec3::new(skin, ceil, to - WALL), yaw, paper.clone(), paper_m, false);
            if s > 0.0 {
                b.slab(at(Vec3::new(x, ceil * 0.5, (to + DEPTH - WALL) * 0.5)), Vec3::new(skin, ceil, DEPTH - WALL - to), yaw, paint.clone(), 2.5, false);
            }
        } else {
            b.slab(at(Vec3::new(x, ceil * 0.5, DEPTH * 0.5)), Vec3::new(skin, ceil, DEPTH - 2.0 * WALL), yaw, paint.clone(), 2.5, false);
        }
    }
    let (ceiling, ceiling_m) = if matches!(pl.kind, Kind::Shop | Kind::Pharmacy | Kind::Cafe) { (b.kit.panels.clone(), 2.4) } else { (b.kit.ceiling.clone(), 2.0) };
    b.slab(at(Vec3::new(0.0, ceil + skin * 0.5, DEPTH * 0.5)), Vec3::new(w - 2.0 * WALL, skin, DEPTH - 2.0 * WALL), yaw, ceiling, ceiling_m, false);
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
    b.room(Transform::from_translation(at(Vec3::new(0.0, ceil * 0.5, DEPTH * 0.5))).with_rotation(rot).with_scale(Vec3::new(w - 2.0 * WALL, ceil + 0.4, DEPTH - 2.0 * WALL)));
    // Strip lights on the ceiling (dead: the power's long gone).
    let rows = if home {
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

    if home {
        dividing_wall(b, &at, yaw, w * 0.5 - WALL - skin, ceil, (&paper, &paint));
    }
    furnish(b, pl, &at, yaw, door_x, -back_door, &ground, ceil, rng, loot_rng);
}

/// How far back the wall is between a home's front room and its kitchen, and how much of the width
/// is left open beside it for the hall.
const ACROSS: f32 = 4.55;
const HALL: f32 = 2.65;

/// That wall, papered on one side and painted on the other.
fn dividing_wall(b: &mut Builder, at: &dyn Fn(Vec3) -> Vec3, yaw: f32, inner: f32, h: f32, (paper, paint): (&Handle<StandardMaterial>, &Handle<StandardMaterial>)) {
    let (x0, l) = (-inner + HALL, inner * 2.0 - HALL);
    let x = x0 + l * 0.5;
    b.slab(at(Vec3::new(x, h * 0.5, ACROSS - 0.03)), Vec3::new(l, h, 0.06), yaw, paper.clone(), 1.0, false);
    b.slab(at(Vec3::new(x, h * 0.5, ACROSS + 0.03)), Vec3::new(l, h, 0.06), yaw, paint.clone(), 2.5, false);
    b.solid(at(Vec3::new(x, h * 0.5, ACROSS)), Vec3::new(l * 0.5, h * 0.5, 0.06), yaw);
    let skirt = b.kit.skirting.clone();
    b.slab(at(Vec3::new(x, 0.06, ACROSS)), Vec3::new(l, 0.12, 0.16), yaw, skirt, 1.0, false);
    // Its end is cased in wood.
    let trim = b.trim.clone();
    b.slab(at(Vec3::new(x0, h * 0.5, ACROSS)), Vec3::new(0.04, h, 0.18), yaw, trim, 1.0, false);
}

/// What sets one front apart from the next: timber round the shop windows, cornerstones, blocks
/// under the cornice, what people have put on a flat roof, and what's been pasted and sprayed on
/// the walls since. None of it is solid or worth searching, and it has dice of its own, so the
/// rest of the building comes out the same with it or without.
#[allow(clippy::too_many_arguments)]
fn finery(b: &mut Builder, pl: &Plot, at: &dyn Fn(Vec3) -> Vec3, yaw: f32, nth: usize, look: &Look, height: f32, door_x: f32, ground: &[(f32, f32, f32, f32)]) {
    let w = pl.w;
    let spot = at(Vec3::ZERO);
    let rng = &mut StdRng::seed_from_u64((spot.x.to_bits() as u64) << 32 ^ spot.z.to_bits() as u64 ^ nth as u64);
    let rot = Quat::from_rotation_y(yaw);
    let stone = b.kit.concrete.clone();
    if look.roof.is_none() {
        rooftop(b, at, yaw, w, height, look, rng);
    }
    if b.shell {
        return;
    }

    let shop = matches!(pl.kind, Kind::Shop | Kind::Pharmacy | Kind::Cafe);
    if shop {
        // A painted timber front: a panelled riser under each window, and a surround.
        let wood = look.fascia.clone();
        for &(cx, ow, bot, top) in ground.iter().filter(|o| o.2 > 0.0) {
            b.slab(at(Vec3::new(cx, bot * 0.5, -0.025)), Vec3::new(ow + 0.28, bot, 0.05), yaw, wood.clone(), 1.0, false);
            for s in [-1.0, 1.0] {
                b.slab(at(Vec3::new(cx + s * ow * 0.26, bot * 0.5, -0.058)), Vec3::new(ow * 0.44, bot - 0.3, 0.018), yaw, wood.clone(), 1.0, false);
                b.slab(at(Vec3::new(cx + s * (ow * 0.5 + 0.075), (bot + top) * 0.5 + 0.04, -0.04)), Vec3::new(0.15, top - bot + 0.08, 0.08), yaw, wood.clone(), 1.0, false);
            }
            b.slab(at(Vec3::new(cx, top + 0.06, -0.045)), Vec3::new(ow + 0.3, 0.12, 0.09), yaw, wood.clone(), 1.0, false);
        }
    }
    match nth % 5 {
        0 | 3 if pl.floors > 1 => {
            // Cornerstones, long and short by turns.
            let from = STOREY + 0.12;
            let n = ((height - 0.15 - from) / 0.40) as usize;
            for i in 0..n {
                let (long, y) = (if i % 2 == 0 { 0.46 } else { 0.28 }, from + 0.40 * (i as f32 + 0.5));
                for s in [-1.0, 1.0] {
                    b.slab(at(Vec3::new(s * (w * 0.5 - long * 0.5 + 0.02), y, -0.012)), Vec3::new(long, 0.37, 0.05), yaw, stone.clone(), 3.0, false);
                }
            }
        }
        1 | 4 => {
            // Blocks under the cornice.
            let n = (w / 0.42) as usize;
            for i in 0..n {
                let x = ((i as f32 + 0.5) / n as f32 - 0.5) * (w - 0.1);
                b.slab(at(Vec3::new(x, height - 0.19, -0.065)), Vec3::new(0.14, 0.14, 0.13), yaw, stone.clone(), 3.0, false);
            }
        }
        _ => {}
    }

    // Posters on what wall there is between the doors and windows, at the height of your eyes.
    let out = rot * Quat::from_rotation_y(PI);
    let mut taken: Vec<(f32, f32)> = ground.iter().map(|o| (o.0 - o.1 * 0.5 - 0.22, o.0 + o.1 * 0.5 + 0.22)).collect();
    // (And the lamp by the door.)
    taken.extend([(-w * 0.5, -w * 0.5 + 0.36), (w * 0.5 - 0.36, w * 0.5), (door_x + 0.65, door_x + 1.05)]);
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut free = Vec::new();
    let mut from = -w * 0.5;
    for (a, z) in taken {
        if a - from > 0.56 {
            free.push((from, a));
        }
        from = from.max(z);
    }
    for (a, z) in free {
        if !rng.random_bool(0.42) {
            continue;
        }
        let n = (((z - a) / 0.58) as usize).min(rng.random_range(1..4));
        let mid = rng.random_range(a + n as f32 * 0.28..=(z - n as f32 * 0.28).max(a + n as f32 * 0.28 + 0.001));
        let what = rng.random_range(0..16);
        for i in 0..n {
            // Often the same one over and over, as bill stickers do.
            let which = if rng.random_bool(0.45) { what } else { rng.random_range(0..16) };
            let c = Vec3::new(mid + (i as f32 - (n - 1) as f32 * 0.5) * 0.56, 1.52 + rng.random_range(-0.09..0.09), -0.012);
            b.notice(at(c), out * Quat::from_rotation_z(rng.random_range(-0.05..0.05)), Vec2::new(0.52, 0.78), which);
        }
    }
    // Paint: on shutters that are right down, and on the back and the ends.
    let mut spray = |b: &mut Builder, c: Vec3, face: Quat, wide: f32| {
        b.notice(at(c), face, Vec2::new(wide, wide * 0.625), rng.random_range(16..32));
    };
    let dice = nth.wrapping_mul(2_654_435_761) >> 7;
    if dice % 4 == 0 {
        spray(b, Vec3::new(-w * 0.12, 1.75, DEPTH + 0.012), rot, 2.6);
    }
    for (i, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        if (dice >> (3 + i * 2)) % 3 == 0 {
            spray(b, Vec3::new(s * (w * 0.5 + 0.045), 1.75, DEPTH * 0.42), Quat::from_rotation_y(yaw + s * PI * 0.5), 2.9);
        }
    }
}

/// A flat roof is where the tank, the vents and the way up go, and everybody's aerials.
fn rooftop(b: &mut Builder, at: &dyn Fn(Vec3) -> Vec3, yaw: f32, w: f32, height: f32, look: &Look, rng: &mut StdRng) {
    let (y, rot) = (height + 0.22, Quat::from_rotation_y(yaw));
    let (stone, iron) = (b.kit.concrete.clone(), b.kit.frame.clone());
    let side = if rng.random_bool(0.5) { 1.0 } else { -1.0 };
    let hut = w > 7.0 && height > STOREY * 1.5 && rng.random_bool(0.75);
    if hut {
        // The head of the stairs.
        let c = Vec3::new(side * (w * 0.5 - 1.9), y + 1.1, DEPTH * 0.62);
        b.slab(at(c), Vec3::new(2.3, 2.2, 2.8), yaw, look.wall.clone(), look.tex, false);
        b.slab(at(c + Vec3::Y * 1.15), Vec3::new(2.6, 0.12, 3.1), yaw, stone.clone(), 3.0, false);
        let door = b.kit.steel[rng.random_range(0..b.kit.steel.len())].clone();
        b.slab(at(c + Vec3::new(-side * 1.16, -0.12, 0.3)), Vec3::new(0.06, 1.95, 0.9), yaw, door, 1.0, false);
    }
    if rng.random_bool(0.45) {
        // A water tank on a stand.
        let c = Vec3::new(-side * w * 0.24, y, DEPTH * 0.6);
        let tank: Mesh = Cylinder::new(0.72, 1.25).mesh().resolution(18).into();
        for (dx, dz) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
            b.slab(at(c + Vec3::new(dx, 0.3, dz)), Vec3::new(0.09, 0.6, 0.09), yaw, iron.clone(), 1.0, false);
        }
        b.slab(at(c + Vec3::Y * 0.62), Vec3::new(1.4, 0.08, 1.4), yaw, iron.clone(), 1.0, false);
        b.piece(&tank, Transform::from_translation(at(c + Vec3::Y * 1.29)), b.kit.sheet.clone(), true);
        let lid: Mesh = Cylinder::new(0.76, 0.07).mesh().resolution(18).into();
        b.piece(&lid, Transform::from_translation(at(c + Vec3::Y * 1.94)), iron.clone(), true);
    }
    // Vents, each with its cap.
    for _ in 0..rng.random_range(1..4) {
        let c = Vec3::new(rng.random_range(-0.38..0.38) * w, y, rng.random_range(1.4..DEPTH * 0.42));
        let (s, h) = (rng.random_range(0.35..0.7f32), rng.random_range(0.4..0.8f32));
        b.slab(at(c + Vec3::Y * h * 0.5), Vec3::new(s, h, s), yaw, iron.clone(), 1.0, false);
        b.slab(at(c + Vec3::Y * (h + 0.05)), Vec3::new(s + 0.16, 0.05, s + 0.16), yaw, stone.clone(), 3.0, false);
    }
    if !b.shell {
        for _ in 0..rng.random_range(1..4) {
            let foot = Vec3::new(rng.random_range(-0.42..0.42) * w, y, rng.random_range(1.0..DEPTH - 1.0));
            aerial(b, at(foot), rot * Quat::from_rotation_y(rng.random_range(-0.5..0.5)), rng.random_range(1.5..2.6), rng.random_range(-0.06..0.06));
        }
    }
}

/// A television aerial on a pole `tall` metres high, a little out of true.
fn aerial(b: &mut Builder, foot: Vec3, rot: Quat, tall: f32, lean: f32) {
    let rot = rot * Quat::from_rotation_z(lean);
    let iron = b.kit.pipe.clone();
    let mut bar = |c: Vec3, size: Vec3| b.board(Transform::from_translation(foot + rot * c).with_rotation(rot), size, iron.clone(), 1.0);
    bar(Vec3::Y * tall * 0.5, Vec3::new(0.035, tall, 0.035));
    bar(Vec3::new(0.0, tall - 0.12, 0.25), Vec3::new(0.022, 0.022, 1.1));
    for i in 0..6 {
        let long = 0.62 - i as f32 * 0.055;
        bar(Vec3::new(0.0, tall - 0.10, -0.24 + i as f32 * 0.19), Vec3::new(long, 0.012, 0.012));
    }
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
    for (z_mid, tilt) in [(half - run * 0.5, Quat::from_rotation_x(-pitch) * Quat::from_rotation_y(PI)), (half + run * 0.5, Quat::from_rotation_x(pitch))] {
        // Centre of the slope, raised by half its thickness along its own normal.
        let y_mid = eave + rise - (run * 0.5) * pitch.tan();
        let n = rot * tilt * Vec3::Y;
        b.board(Transform::from_translation(at(Vec3::new(0.0, y_mid, z_mid)) + n * (t * 0.5)).with_rotation(rot * tilt), Vec3::new(w + 0.02, t, len), roof.clone(), roof_tex);
    }
    // Ridge tiles.
    b.board(Transform::from_translation(at(Vec3::new(0.0, eave + rise + 0.07, half))).with_rotation(rot), Vec3::new(w + 0.04, 0.14, 0.26), roof, roof_tex);
    // Gable ends: triangles of wall from the eaves to the ridge, on both sides.
    let gable = gable_mesh(DEPTH, rise + 0.02, WALL, tex);
    for s in [-1.0, 1.0] {
        b.piece(&gable, Transform::from_translation(at(Vec3::new(s * (w * 0.5 - WALL * 0.5), eave - 0.02, half))).with_rotation(rot), wall_mat.clone(), true);
    }
    // A chimney stack astride the ridge at one gable, with two or three pots.
    let s = if rng.random_bool(0.5) { -1.0 } else { 1.0 };
    let (cw, cd, ch) = (0.62, rng.random_range(0.9..1.3_f32), rng.random_range(1.0..1.6_f32));
    let cx = s * (w * 0.5 - cw * 0.5 - 0.05);
    let base = eave + rise - 0.6;
    b.board(Transform::from_translation(at(Vec3::new(cx, base + (ch + 0.6) * 0.5, half))).with_rotation(rot), Vec3::new(cw, ch + 0.6, cd), wall_mat.clone(), tex);
    b.board(Transform::from_translation(at(Vec3::new(cx, base + ch + 0.64, half))).with_rotation(rot), Vec3::new(cw + 0.1, 0.08, cd + 0.1), b.kit.concrete.clone(), 3.0);
    let pots = rng.random_range(2..=3);
    let pot: Mesh = Cylinder::new(0.09, 0.42).mesh().resolution(12).into();
    for i in 0..pots {
        let pz = half + (i as f32 - (pots - 1) as f32 * 0.5) * (cd / pots as f32);
        b.piece(&pot, Transform::from_translation(at(Vec3::new(cx, base + ch + 0.89, pz))), b.kit.terracotta.clone(), true);
    }
    // An aerial strapped to the stack, and lead where the roof meets it.
    let mark = at(Vec3::ZERO);
    let own = &mut StdRng::seed_from_u64((mark.x.to_bits() as u64) << 32 ^ mark.z.to_bits() as u64);
    if !b.shell && own.random_bool(0.6) {
        aerial(b, at(Vec3::new(cx - s * (cw * 0.5 + 0.04), base + ch * 0.4, half)), rot * Quat::from_rotation_y(own.random_range(-0.6..0.6)), ch + own.random_range(0.9..1.6), own.random_range(-0.08..0.08));
    }
    b.board(Transform::from_translation(at(Vec3::new(cx, eave + rise + 0.03, half))).with_rotation(rot), Vec3::new(cw + 0.16, 0.06, cd + 0.34), b.kit.pipe.clone(), 1.0);
    // Windows let into the slates.
    for (z_dir, tilt) in [(-1.0, Quat::from_rotation_x(-pitch) * Quat::from_rotation_y(PI)), (1.0, Quat::from_rotation_x(pitch))] {
        for x in [-w * 0.2, w * 0.2] {
            if (x - cx).abs() < 1.4 || !own.random_bool(0.3) {
                continue;
            }
            let out = half * 0.5;
            let c = at(Vec3::new(x, eave + rise - out * pitch.tan(), half + z_dir * out));
            let lie = rot * tilt;
            b.board(Transform::from_translation(c + lie * Vec3::Y * (t + 0.02)).with_rotation(lie), Vec3::new(0.86, 0.09, 1.16), b.kit.frame.clone(), 1.0);
            b.board(Transform::from_translation(c + lie * Vec3::Y * (t + 0.06)).with_rotation(lie), Vec3::new(0.70, 0.03, 1.0), b.kit.glazed.clone(), 1.0);
        }
    }
}

/// A gable: a wall triangle `depth` wide at its base and `rise` tall, `thick` through, with its
/// base centred on the origin (x through the wall, z along the base). Planar-mapped like the
/// walls, `tex` metres per repeat; the sloping edges sit under the roof.
pub(crate) fn gable_mesh(depth: f32, rise: f32, thick: f32, tex: f32) -> Mesh {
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
        let frame_mat = if matches!(pl.kind, Kind::Flats | Kind::House) || rng.random_bool(0.5) { b.trim.clone() } else { b.kit.frame.clone() };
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
            let fr = b.trim.clone();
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
    if b.shell {
        return;
    }
    let mesh: Mesh = Cylinder::new(r, top - bottom).mesh().resolution(12).into();
    b.piece(&mesh, Transform::from_translation(face(Vec3::new(px, (bottom + top) * 0.5, face_z - r - 0.015))), b.kit.pipe.clone(), true);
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
        b.place("bin", yard(bu, 0.55), yaw + rng.random_range(-0.3..0.3), Some(("Bin", 3, 2, LootTable::Bin, 0.6)), loot_rng);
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
            b.block("tyres", t + Vec3::Y * 0.08 * n as f32, Vec3::new(0.3, 0.08 * n as f32, 0.3), 0.0);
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
pub(crate) fn crate_stack(b: &mut Builder, at: Vec3, yaw: f32, rng: &mut StdRng) {
    let s = b.kit.props["crate"].size;
    let h = s.y;
    let n = rng.random_range(2..4);
    for i in 0..n {
        b.decor("crate", at + Vec3::Y * (h * i as f32 + 0.002), Quat::from_rotation_y(yaw + rng.random_range(-0.15..0.15)), 1.0);
    }
    b.block("crates", at + Vec3::Y * h * n as f32 * 0.5, Vec3::new(s.x * 0.5, h * n as f32 * 0.5, s.z * 0.5), yaw);
}

/// How big the locked room at the back of a house is.
const ROOM_W: f32 = 2.7;
const ROOM_D: f32 = 2.75;

/// Whether a home has a room somebody locked, and whether it's a marked one. Decided by where it
/// stands, with dice of its own, so it's the same house every time.
fn locked_room(pl: &Plot, at: Vec3) -> Option<bool> {
    if !matches!(pl.kind, Kind::Flats | Kind::House) || pl.w < 7.0 {
        return None;
    }
    let mut dice = StdRng::seed_from_u64(at.x.to_bits() as u64 ^ (at.z.to_bits() as u64) << 32 ^ 0x10cc);
    match dice.random_range(0..1000) {
        0..24 => Some(true),
        24..120 => Some(false),
        _ => None,
    }
}

/// A partition across the back corner on side `s`, a door in it that takes a key, and what they
/// thought was worth the lock.
fn back_room(b: &mut Builder, at: &dyn Fn(Vec3) -> Vec3, yaw: f32, (s, inner, back): (f32, f32, f32), (marked, kind): (bool, Kind), rng: &mut StdRng, loot: &mut StdRng) {
    let (z0, x0) = (back - ROOM_D, inner - ROOM_W);
    let mid = s * (inner - ROOM_W * 0.5);
    let h = STOREY - 0.1;
    let paint = b.kit.paint[kind as usize].clone();
    let skirt = b.kit.skirting.clone();
    let frame = b.kit.frame.clone();
    for (c, size) in wall_pieces(ROOM_W + 0.1, h, &[(0.0, 1.0, 0.0, 2.1)]) {
        b.slab(at(Vec3::new(mid + c.x, c.y, z0)), Vec3::new(size.x, size.y, 0.12), yaw, paint.clone(), 2.5, true);
        if c.y < h * 0.6 {
            b.slab(at(Vec3::new(mid + c.x, 0.06, z0)), Vec3::new(size.x, 0.12, 0.15), yaw, skirt.clone(), 1.0, false);
        }
    }
    b.slab(at(Vec3::new(s * x0, h * 0.5, z0 + ROOM_D * 0.5 + 0.05)), Vec3::new(0.12, h, ROOM_D + 0.1), yaw, paint, 2.5, true);
    b.slab(at(Vec3::new(s * x0, 0.06, z0 + ROOM_D * 0.5 + 0.05)), Vec3::new(0.15, 0.12, ROOM_D + 0.1), yaw, skirt, 1.0, false);
    for e in [-1.0f32, 1.0] {
        b.slab(at(Vec3::new(mid + e * 0.52, 1.05, z0)), Vec3::new(0.06, 2.1, 0.16), yaw, frame.clone(), 1.0, false);
    }
    b.slab(at(Vec3::new(mid, 2.12, z0)), Vec3::new(1.1, 0.06, 0.16), yaw, frame, 1.0, false);
    let land = b.land;
    let (key, leaf, thick) = if marked {
        (crate::goods::MARKED[land % crate::goods::MARKED.len()], b.kit.steel[3].clone(), 0.08)
    } else {
        (crate::goods::FLATS[land % crate::goods::FLATS.len()], b.kit.boards.clone(), 0.05)
    };
    b.door(at(Vec3::new(mid, 0.01, z0 + 0.02)), yaw, Vec3::new(0.98, 2.06, thick), 1.0, leaf, key);
    // Down the wall furthest from the hinge, and along the back.
    let (to_street, wall_x) = (yaw + PI, if s > 0.0 { yaw - PI * 0.5 } else { yaw + PI * 0.5 });
    let far = |d: f32, z: f32| at(Vec3::new(s * (inner - d), 0.0, back - z));
    if marked {
        b.emblem(at(Vec3::new(mid, 1.75, back - 0.03)), Quat::from_rotation_y(to_street), 1.2);
        b.place("weapon_crate", at(Vec3::new(mid, 0.0, back - 0.5)), to_street, Some(("Marked chest", 8, 6, LootTable::Marked, 0.95)), loot);
        b.place("safe", far(0.32, 1.35), wall_x, Some(("Safe", 4, 3, LootTable::Safe, 0.6)), loot);
        b.place("stash", at(Vec3::new(s * (x0 + 0.5), 0.0, back - 1.5)), wall_x + PI, Some(("Gun crate", 6, 4, LootTable::Military, 0.9)), loot);
        for i in 0..9 {
            let a = PI * (0.08 + 0.84 * i as f32 / 8.0);
            let tall = 0.08 + 0.1 * ((i * 5) % 4) as f32 / 3.0;
            b.candle(at(Vec3::new(mid + a.cos() * 0.95, 0.0, back - 0.55 - a.sin() * 0.55)), 0.022 + 0.004 * (i % 3) as f32, tall);
        }
    } else {
        b.place("cupboard", at(Vec3::new(mid - s * 0.55, 0.0, back - 0.34)), to_street, Some(("Locked wardrobe", 5, 4, LootTable::Locked, 0.9)), loot);
        b.place("drawers", at(Vec3::new(mid + s * 0.72, 0.0, back - 0.3)), to_street, Some(("Chest of drawers", 4, 3, LootTable::Bedroom, 0.75)), loot);
        if rng.random_bool(0.45) {
            let i = b.place("safe", far(0.32, 1.45), wall_x, Some(("Safe", 4, 3, LootTable::Safe, 0.6)), loot);
            b.lock(i, Lock::Safe);
        } else {
            b.place("suitcase", far(0.5, 1.5), wall_x + 0.3, Some(("Packed case", 4, 3, LootTable::Suitcase, 0.55)), loot);
        }
    }
}

/// Furniture, fittings and stock for one ground floor, by kind of business. `at` maps the
/// building's local frame to the world; `back_door_x` is the back door's local x.
#[allow(clippy::too_many_arguments)]
fn furnish(b: &mut Builder, pl: &Plot, at: &dyn Fn(Vec3) -> Vec3, yaw: f32, door_x: f32, back_door_x: f32, front: &[(f32, f32, f32, f32)], ceil: f32, rng: &mut StdRng, loot_rng: &mut StdRng) {
    use crate::household::{COUNTER, Home, Joiner, PAINTS, PINE, TILE, WOOD, deliver, fit_out};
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

    let counter = |b: &mut Builder, c: Vec3, turn: f32, l: f32, panels, top| {
        let mut j = Joiner::default();
        j.put(c, turn).counter(l, panels, top);
        deliver(b, j, Transform::from_translation(at(Vec3::ZERO)).with_rotation(Quat::from_rotation_y(yaw)));
        b.block("counter", at(c + Vec3::Y * COUNTER * 0.5), Vec3::new(l * 0.5, COUNTER * 0.5, 0.31), yaw + turn);
    };

    let shut = locked_room(pl, at(Vec3::ZERO));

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
        Kind::Cafe => Some(("Kitchen cupboard", LootTable::Kitchen)),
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
                b.lock(e, Lock::Cabinet);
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
            counter(b, Vec3::new(cx, 0.0, 2.3), -PI * 0.5, 2.0, if pl.w > 10.5 { PAINTS[1] } else { WOOD }, PINE);
            b.place("till", at(Vec3::new(cx + 0.02, COUNTER, 2.0)), face_nx, Some(("Till", 3, 2, LootTable::Till, 0.7)), loot_rng);
            b.loose(at(Vec3::new(cx, COUNTER, 2.85)), face_nx, LootTable::OnCounter);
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
                b.lock(e, Lock::Safe);
                taken.push((lo, hi));
            }
        }
        Kind::Pharmacy | Kind::Cafe => {
            // Counter across the room in front of the back shelving, with a gap by the back door.
            let cz = back - 2.0;
            let cx = if back_door_x < 0.0 { 0.6 } else { -0.6 };
            let (panels, top) = if pl.kind == Kind::Cafe { (TILE, WOOD) } else { (PAINTS[0], WOOD) };
            counter(b, Vec3::new(cx, 0.0, cz), PI, 2.8, panels, top);
            b.place("till", at(Vec3::new(cx - 0.3, COUNTER, cz)), face_street, Some(("Till", 3, 2, LootTable::Till, 0.7)), loot_rng);
            b.loose(at(Vec3::new(cx + 0.6, COUNTER, cz)), face_street, if pl.kind == Kind::Pharmacy { LootTable::OnBedside } else { LootTable::OnTable });
            taken.push((Vec2::new(cx - 1.5, cz - 0.6), Vec2::new(cx + 1.5, DEPTH)));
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
                    b.on_top("low_table", at(Vec3::new(s * (inner - 1.35), 0.0, z)), yaw, LootTable::OnTable);
                }
                taken.push((Vec2::new(s * inner - 2.0, 0.6), Vec2::new(s * inner + 2.0, 5.4)));
            }
        }
        Kind::Flats | Kind::House => {
            // A front room: sofa and table, a desk and a cabinet worth searching, moving boxes.
            let s = if back_door_x < 0.0 { 1.0 } else { -1.0 };
            b.place("sofa", at(Vec3::new(s * (inner - 0.4), 0.0, 3.2)), if s > 0.0 { face_nx } else { face_px }, None, loot_rng);
            b.place("low_table", at(Vec3::new(s * (inner - 1.4), 0.0, 3.2)), yaw + PI * 0.5, None, loot_rng);
            b.on_top("low_table", at(Vec3::new(s * (inner - 1.4), 0.0, 3.2)), yaw, LootTable::OnTable);
            taken.push((Vec2::new(s * inner - 2.0, 2.2), Vec2::new(s * inner + 2.0, 4.2)));
            // Against the wall between here and the kitchen.
            let desk = b.kit.props["desk"].size;
            let dx = -inner + HALL + 0.15 + desk.x * 0.5;
            b.place("desk", at(Vec3::new(dx, 0.0, ACROSS - 0.1 - desk.z * 0.5)), face_street, Some(("Desk", 4, 2, LootTable::Desk, 0.9)), loot_rng);
            let top = Vec3::new(dx, desk.y, ACROSS - 0.1 - desk.z * 0.5);
            // Some of them had a computer on it, and some of those were for more than letters.
            let p = at(top);
            let home = at(Vec3::ZERO);
            let dice = &mut StdRng::seed_from_u64((home.x.to_bits() as u64) << 32 | home.z.to_bits() as u64);
            let side = if dice.random_bool(0.5) { 1.0 } else { -1.0 };
            let rig = match dice.random_range(0..10) {
                0..=2 => Some(Rig::Gaming(side)),
                3 | 4 => Some(Rig::Office(side)),
                _ => None,
            };
            if let Some(rig) = rig {
                let mut j = Joiner::default();
                j.rig(Vec3::ZERO, rig);
                crate::household::deliver(b, j, Transform::from_translation(p).with_rotation(Quat::from_rotation_y(face_street)));
            }
            // (What's left out is over to the side then, clear of the keys.)
            b.loose(at(top + if rig.is_some() { Vec3::new(side * 0.5, 0.0, -0.3) } else { Vec3::X * 0.3 }), face_street, LootTable::OnDesk);
            taken.push((Vec2::new(dx - desk.x * 0.5, ACROSS - 0.9), Vec2::new(dx + desk.x * 0.5, ACROSS + 0.1)));
            taken.push((Vec2::new(-inner + HALL - 0.1, ACROSS - 0.1), Vec2::new(inner, ACROSS + 0.1)));
            if let Some(marked) = shut {
                // Somebody's locked the room at the back.
                back_room(b, at, yaw, (s, inner, back), (marked, pl.kind), rng, loot_rng);
                taken.push((Vec2::new((s * inner).min(s * (inner - ROOM_W - 0.2)), back - ROOM_D - 1.0), Vec2::new((s * inner).max(s * (inner - ROOM_W - 0.2)), DEPTH)));
            }
            if shut.is_none() {
                let cx = s * (inner - 0.7);
                b.place("drawers", at(Vec3::new(cx, 0.0, back - 0.3)), face_street, Some(("Cabinet", 4, 3, LootTable::Desk, 0.75)), loot_rng);
                taken.push((Vec2::new(cx - 0.65, back - 0.6), Vec2::new(cx + 0.65, DEPTH)));
                let pos = at(Vec3::new(s * (inner - 0.25), 0.0, 5.6));
                let f = if s > 0.0 { face_nx } else { face_px };
                b.place("shelves", pos, f, shelf_loot, loot_rng);
                stock(b, pos, f, goods, 0.6, rng);
                taken.push((Vec2::new(s * inner - 0.6, 5.0), Vec2::new(s * inner + 0.6, 6.2)));
            }
            // A long sideboard down the other wall: clothes, bags, the family silver.
            let (sx, sz) = (-s * (inner - 0.36), 3.4);
            let (lo, hi) = (Vec2::new(sx - 0.4, sz - 1.25), Vec2::new(sx + 0.4, sz + 1.25));
            let sideboard = free(&taken, lo, hi);
            if sideboard {
                b.place("sideboard", at(Vec3::new(sx, 0.0, sz)), if s > 0.0 { face_px } else { face_nx }, Some(("Sideboard", 5, 3, LootTable::Wardrobe, 1.3)), loot_rng);
                taken.push((lo, hi));
            }
            let home = Home { inner, back, ceil, across: ACROSS, hall: -inner + HALL, shut: shut.is_some(), flats: pl.kind == Kind::Flats, front, wall: WALL + 0.02, sideboard, desk: dx + desk.x * 0.5 };
            fit_out(b, at, yaw, &home, &mut taken, loot_rng);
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
            b.place("toolbox", at(Vec3::new(tx_, 0.0, 2.4)), yaw + rng.random_range(-0.5..0.5), Some(("Toolbox", 3, 2, LootTable::Tools, 0.6)), loot_rng);
            for dz in [3.1, 3.5] {
                let turn = yaw + rng.random_range(-0.3..0.3);
                b.place("jerrycan", at(Vec3::new(tx_ + 0.1, 0.0, dz)), turn, Some(("Jerrycan", 2, 2, LootTable::Fuel, 0.35)), loot_rng);
            }
            taken.push((Vec2::new(tx_ - 0.5, 2.0), Vec2::new(tx_ + 0.5, 3.8)));
            if rng.random_bool(0.6) {
                let e = b.place("weapon_crate", at(Vec3::new(-s * (inner - 1.2), 0.0, 5.0)), yaw + 0.2, Some(("Weapon crate", 6, 4, LootTable::Military, 0.9)), loot_rng);
                b.lock(e, Lock::Crate);
            } else {
                // Somebody's stash, shoved in the corner.
                b.place("stash", at(Vec3::new(-s * (inner - 0.9), 0.0, 5.0)), yaw + 0.15, Some(("Scav stash", 5, 3, LootTable::Stash, 0.9)), loot_rng);
            }
            taken.push((Vec2::new(-s * inner - 1.0, 4.4), Vec2::new(-s * inner + 1.0, 5.6)));
            // A workbench against the back wall, if that's clear.
            let mid = s * 0.5;
            let (lo, hi) = (Vec2::new(mid - 0.95, back - 0.75), Vec2::new(mid + 0.95, back));
            if free(&taken, lo, hi) {
                let mut j = Joiner::default();
                j.put(Vec3::new(mid, 0.0, back + 0.03), PI).workbench(&mut StdRng::seed_from_u64(rng.random()));
                deliver(b, j, Transform::from_translation(at(Vec3::ZERO)).with_rotation(Quat::from_rotation_y(yaw)));
                b.block("workbench", at(Vec3::new(mid, 0.44, back - 0.3)), Vec3::new(0.9, 0.44, 0.33), yaw);
                taken.push((lo, hi));
            }
            // A rolling tool chest too.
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

    // And what nobody's swept up since.
    use crate::stores::Trade;
    let trade = Trade::of(goods);
    let (lo, hi) = (Vec2::new(-inner, WALL + 0.04), Vec2::new(inner, back));
    crate::stores::strewn(b, at, yaw, (lo, hi), &taken, trade);
    if !matches!(pl.kind, Kind::Flats | Kind::House) {
        // (Over the shelves, where there's wall to spare. In its own metres +z is into the building.)
        let (y, side) = (ceil - 0.42, w * 0.5 - WALL - 0.024);
        let walls: Vec<(Vec3, f32)> = [1.6, 3.9, 6.3].into_iter().flat_map(|z| [(Vec3::new(side, y, z), -PI * 0.5), (Vec3::new(-side, y, z + 0.7), PI * 0.5)]).chain([(Vec3::new(-inner * 0.5, y, DEPTH - WALL - 0.024), PI), (Vec3::new(inner * 0.5, y, DEPTH - WALL - 0.024), PI)]).collect();
        crate::stores::posters(b, at, yaw, &walls, trade);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A sheet has to be square, and a power of two across, for its smaller copies to be made.
    #[test]
    fn every_sheet_is_square() {
        for dir in ["assets/textures/weather", "assets/textures/home"] {
            for f in std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "png") && !p.ends_with("base.png")) {
                let (w, h) = image::image_dimensions(&f).unwrap();
                assert!(w == h && w.is_power_of_two(), "{} is {w} by {h}", f.display());
            }
        }
    }

    #[test]
    fn windows_one_above_another_are_all_holes() {
        let ops = [(0.0, 1.0, 1.0, 2.0), (0.0, 1.0, 4.0, 5.0), (0.0, 1.0, 7.0, 8.0), (3.0, 1.2, 0.0, 2.2)];
        let parts = wall_pieces(10.0, 9.0, &ops);
        let covered = |p: Vec2| parts.iter().filter(|(c, s)| ((p - *c).abs() - *s * 0.5).max_element() < 0.0).count();
        for (cx, _, bot, top) in ops {
            assert_eq!(covered(Vec2::new(cx, (bot + top) * 0.5)), 0);
        }
        for p in [Vec2::new(0.0, 0.5), Vec2::new(0.0, 3.0), Vec2::new(0.0, 6.0), Vec2::new(0.0, 8.5), Vec2::new(1.5, 4.0), Vec2::new(3.0, 6.0), Vec2::new(4.6, 1.0)] {
            assert_eq!(covered(p), 1, "{p:?}");
        }
    }

    /// A kit with nothing to see in it, but everything the size it is.
    pub fn plain_kit() -> Kit {
        let h = Handle::<StandardMaterial>::default;
        let mut props = HashMap::new();
        let mut add = |name: &'static str, src: &m::ModelSrc, tall: Option<f32>| {
            let size = prop_as(src, m::Detail::Far, |_| true, tall).1;
            props.insert(name, Prop { close: Handle::default(), far: Handle::default(), mat: h(), size });
        };
        for (name, src) in [("drawers", &m::DRAWERS), ("box", &m::CARDBOARD), ("barrel", &m::BARREL), ("shutter", &m::SHUTTER), ("till", &m::TILL), ("medbox", &m::MED_BOX), ("low_table", &m::LOW_TABLE), ("crate", &m::PLASTIC_CRATE)] {
            add(name, src, None);
        }
        for (name, src) in [("toolbox", &m::TOOLBOX), ("jerrycan", &m::JERRYCAN), ("desk", &m::DESK), ("sofa", &m::SOFA), ("safe", &m::SAFE), ("sideboard", &m::SIDEBOARD), ("stash", &m::STASH_CRATE), ("tool_chest", &m::TOOL_CHEST)] {
            add(name, src, None);
        }
        for name in ["milk", "tomatoes", "beans", "sardines", "suitcase", "weapon_crate", "bin", "tyre", "stepladder", "gas", "utility", "tube_light", "aircon", "wall_lamp", "cafe_chair", "cafe_table", "trash_bag", "rusty_can", "security_light"] {
            add(name, &m::CARDBOARD, Some(0.4));
        }
        add("shelves", &m::SHELVES, Some(1.9));
        add("cupboard", &m::CUPBOARD, Some(1.9));
        Kit { concrete: Handle::default(), roof: Handle::default(), bricks: vec![(h(), 1.0); 12], roofs: vec![(h(), 1.0); 12], fascias: vec![h(); 16], frames: vec![h(); 16], rollers: vec![(h(), 1.0); 12], terracotta: Handle::default(), planks: Handle::default(), sheet: Handle::default(), paint: std::array::from_fn(|_| h()), floors: std::array::from_fn(|_| (h(), 1.0)), ceiling: Handle::default(), panels: Handle::default(), frame: Handle::default(), glass: Handle::default(), glazed: Handle::default(), stained: vec![h(); 16], skirting: Handle::default(), signs: HashMap::new(), renders: vec![(h(), 1.0); 12], upvc: Handle::default(), dark_room: Handle::default(), curtains: vec![h(); 16], linen: vec![h(); 16], sacking: Handle::default(), pipe: Handle::default(), awnings: vec![h(); 16], steel: vec![h(); 16], streaks: Handle::default(), grime: Handle::default(), notices: Handle::default(), litter: Handle::default(), stag: Handle::default(), flame: Handle::default(), plinth: Handle::default(), indoor: Handle::default(), props, paving: (h(), 1.0), kerb: Handle::default(), yard: (h(), 1.0), ironwork: HashMap::new(), weeds: vec![Mesh::from(Cuboid::default())], weed_mat: Handle::default(), boards: Handle::default(), sheets: vec![(h(), 1.0); 12], cladding: vec![(h(), 1.0); 12], stone: vec![(h(), 1.0); 12], bark: Handle::default(), rocks: [vec![], vec![]], rock: Handle::default(), chalk: Handle::default(), trim: Handle::default(), wire: Handle::default(), wares: vec![h(); 16], computers: Handle::default(), things: Handle::default(), stores: Handle::default(), papers: vec![h(); 16] }
    }

    /// In at the front door of every kind of home, down the hall and out at the back, and within
    /// reach of everything there is to search on the way.
    #[test]
    fn homes_can_be_walked_through() {
        const STEP: f32 = 0.1;
        let kit = plain_kit();
        let look = Look { wall: Handle::default(), tex: 1.0, roof: None, fascia: Handle::default(), frame: Handle::default(), rollers: false };
        let (mut shut, mut searched) = (0, 0);
        for n in 0..90 {
            let flats = n % 2 == 0;
            let w = if flats { 12.0 + (n % 7) as f32 * 0.5 } else { 7.2 + (n % 9) as f32 * 0.29 };
            let pl = Plot { x0: 0.0, w, north: true, floors: 2, brick: true, kind: if flats { Kind::Flats } else { Kind::House } };
            let site = Vec2::new(n as f32 * 31.7, n as f32 * -17.3);
            let mut b = Builder::new(&kit, Vec3::new(site.x, 0.0, site.y), false);
            let (mut rng, mut loot) = (StdRng::seed_from_u64(n), StdRng::seed_from_u64(n + 500));
            building(&mut b, &pl, (site, 0.0), n as usize, &look, 0.0, &mut rng, &mut loot);
            shut += locked_room(&pl, Vec3::new(site.x, 0.18, site.y)).is_some() as u32;
            // What's in the way of somebody's knees, body or head.
            let solid: Vec<_> = b.out.blocks().filter(|(c, half, _)| c.y - half.y < 1.75 && c.y + half.y > 0.18 + 0.36).collect();
            let hits = |p: Vec2| {
                solid.iter().any(|(c, half, yaw)| {
                    let d = Quat::from_rotation_y(-yaw) * Vec3::new(site.x + p.x - c.x, 0.0, site.y + p.y - c.z);
                    let out = (d.xz().abs() - half.xz()).max(Vec2::ZERO);
                    out.length() < 0.32
                })
            };
            let (cols, rows) = ((w / STEP) as i32, (DEPTH + 2.0) as i32 * 10);
            let spot = |i: i32, j: i32| Vec2::new((i as f32 + 0.5) * STEP - w * 0.5, j as f32 * STEP - 1.0);
            let door_x = -w * 0.5 + if flats { 1.6 } else { 1.5 };
            let start = (((door_x + w * 0.5) / STEP) as i32, 6);
            let mut been = std::collections::HashSet::from([start]);
            let mut next = vec![start];
            while let Some((i, j)) = next.pop() {
                for q in [(i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)] {
                    // (Not round the outside.)
                    let p = spot(q.0, q.1);
                    if q.0 >= 0 && q.0 < cols && q.1 >= 0 && q.1 < rows && (p.y > 0.0 || (p.x - door_x).abs() < 0.8) && (p.y < DEPTH || (p.x + w * 0.5 - 1.6).abs() < 0.8) && !been.contains(&q) && !hits(p) {
                        been.insert(q);
                        next.push(q);
                    }
                }
            }
            assert!(been.iter().any(|q| spot(q.0, q.1).y > DEPTH + 0.3), "no way out at the back of number {n}, {w} m wide");
            let locked = locked_room(&pl, Vec3::new(site.x, 0.18, site.y)).is_some();
            for (label, at) in b.out.searchable() {
                let p = Vec2::new(at.x - site.x, at.z - site.y);
                let behind = locked && p.x > w * 0.5 - WALL - ROOM_W - 0.1 && p.y > DEPTH - WALL - ROOM_D - 0.1;
                if p.y > DEPTH || behind {
                    continue;
                }
                searched += 1;
                let near = been.iter().map(|q| spot(q.0, q.1).distance(p)).fold(f32::MAX, f32::min);
                assert!(near < 1.25, "the {label} in number {n} ({w} m wide) is {near} m from anywhere you can stand");
            }
            if locked {
                let door = Vec2::new(w * 0.5 - WALL - 0.05 - ROOM_W * 0.5, DEPTH - WALL - 0.05 - ROOM_D - 0.5);
                assert!(been.iter().any(|q| spot(q.0, q.1).distance(door) < 0.15), "the locked door in number {n} is blocked");
            }
        }
        assert!(shut > 2 && searched > 400, "{shut} {searched}");
    }
}
