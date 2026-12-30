//! Everything that grows or lies about out in the wild: the trees, the rocks, the ore, the fallen
//! logs and what's on the forest floor.
//!
//! Four kilometres of it would be a hundred thousand trees, so it comes and goes round you. The
//! map is cut into 64 m squares, each planted from its own seed (so it's always the same wood you
//! come back to), and a square is filled in as you get nearer:
//!
//! * to 820 m its trees are pictures of trees, all in one mesh (`shaders/fartree.wesl`);
//! * to 260 m there are rocks, and every trunk stops a bullet;
//! * near you the trees are real ones, tree by tree, just where the pictures leave off;
//! * round your feet are the ferns and the dead branches.

use crate::{
    models::{self as m, Detail, ModelSrc},
    physics::{ColKind, Collider, Colliders, Shape},
    region::{MIDDLE, REGION},
    terrain::{HALF, Terrain},
    trees,
    world::{Camps, Depleted, FiberPlant, NodeKind, ResourceNode, Stump, TreeLook, WorldAssets},
};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::{
        primitives::Aabb,
        visibility::{NoAutoAabb, VisibilityRange},
    },
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future::poll_once},
};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::{f32::consts::TAU, sync::Arc};

const SQUARE: f32 = 64.0;
/// Where the pictures of trees end: the mist has nearly had them by then.
const FAR: f32 = 820.0;
/// Rocks, and trunks you can hide behind.
const SOLID: f32 = 260.0;
/// Where a real tree gives way to its picture.
const SWAP: f32 = 90.0;
/// Ferns and the like.
const FLOOR: f32 = 62.0;
/// Near the camera, the light versions of the scanned rocks and logs would show.
const CLOSE: f32 = 26.0;

type Square = (i32, i32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Fir(u8),
    Rock(u8),
    Ore(u8),
    Log,
    Stump,
    Fibre(u8),
    Fern(u8),
    Branch(u8),
}

/// One thing that grows somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plant {
    pub kind: Kind,
    /// On the ground.
    pub at: Vec3,
    pub yaw: f32,
    pub size: f32,
}

/// Which one of its square's this is.
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub struct Planted {
    square: Square,
    nth: u16,
}

// --- what grows where ---------------------------------------------------------------------------

/// Whether something may stand here, with `room` round it for paths and people.
fn clear(t: &Terrain, camps: &[Vec3], x: f32, z: f32, room: f32) -> bool {
    use crate::{shelter, story, street, village};
    let p = Vec2::new(x, z);
    if t.height(x, z) < t.water_at(x, z) + 0.45 || !REGION.free(p, room) {
        return false;
    }
    if story::PEOPLE.iter().any(|q| p.distance(q.at) < 13.0) {
        return false;
    }
    // (The middle was laid out by hand, and has rules of its own.)
    p.abs().max_element() > MIDDLE + 20.0
        || p.length() > 16.0
            && camps.iter().all(|c| c.xz().distance(p) > 14.0)
            && !street::in_street(x, z, 7.0)
            && street::track_dist(x, z) > room + 1.0
            && !village::in_village(x, z, 6.0)
            && village::path_dist(x, z) > room + 1.0
            && !shelter::near(x, z, 0.35)
}

/// Everything in a square, big things first.
fn plant(t: &Terrain, camps: &[Vec3], s: Square, thin: bool) -> Vec<Plant> {
    let mut rng = StdRng::seed_from_u64(((s.0 as i64 & 0xffff) << 16 | (s.1 as i64 & 0xffff)) as u64 ^ 0x51_7cc1_b727);
    let corner = Vec2::new(s.0 as f32, s.1 as f32) * SQUARE;
    let mut out: Vec<Plant> = Vec::new();
    let spot = |rng: &mut StdRng| corner + Vec2::new(rng.random_range(0.0..SQUARE), rng.random_range(0.0..SQUARE));
    let steep = |p: Vec2| t.normal(p.x, p.y).y;
    let on = |p: Vec2, sunk: f32| Vec3::new(p.x, t.height(p.x, p.y) - sunk, p.y);
    let inside = |p: Vec2| t.in_play_area(p.x, p.y);

    for _ in 0..195 {
        let p = spot(&mut rng);
        let (roll, which, yaw, size) = (rng.random::<f32>(), rng.random_range(0..trees::FIRS) as u8, rng.random_range(0.0..TAU), rng.random_range(0.8..1.2));
        if roll > t.forest(p.x, p.y) * 0.95 + 0.025 || steep(p) < 0.68 || !clear(t, camps, p.x, p.y, 2.5) || out.iter().any(|o| o.at.xz().distance(p) < 2.3) {
            continue;
        }
        out.push(Plant { kind: Kind::Fir(which), at: on(p, 0.15), yaw, size });
    }
    // Boulders gather on the hillsides. One in six of them has iron in it.
    for i in 0..13 {
        let p = spot(&mut rng);
        let (which, yaw, roll, luck) = (rng.random_range(0..13u8), rng.random_range(0.0..TAU), rng.random::<f32>(), rng.random::<f32>());
        let up = steep(p);
        if up < 0.55 || luck > 0.55 + (1.0 - up) * 3.0 || !clear(t, camps, p.x, p.y, 2.5) {
            continue;
        }
        let ore = i % 6 == 0 && p.length() > 50.0;
        let size = if ore { 0.9 + roll * 0.5 } else { 0.5 + roll * roll * 2.3 };
        out.push(Plant { kind: if ore { Kind::Ore(which) } else { Kind::Rock(which) }, at: on(p, 0.1 * size), yaw, size });
    }
    for i in 0..5 {
        let p = spot(&mut rng);
        let (yaw, roll) = (rng.random_range(0.0..TAU), rng.random::<f32>());
        if t.forest(p.x, p.y) < 0.35 || steep(p) < 0.84 || !clear(t, camps, p.x, p.y, 3.0) {
            continue;
        }
        if i < 2 {
            let size = 1.3 + roll * 1.3;
            out.push(Plant { kind: Kind::Log, at: on(p, 0.04 * size), yaw, size });
        } else {
            out.push(Plant { kind: Kind::Stump, at: on(p, 0.06), yaw, size: 0.4 + roll * 0.3 });
        }
    }
    // Tall grass worth cutting: by the water, and here and there in the open.
    for _ in 0..46 {
        let p = spot(&mut rng);
        let (which, yaw, size, roll) = (rng.random_range(0..6u8), rng.random_range(0.0..TAU), rng.random_range(4.0..5.5), rng.random::<f32>());
        let wet = t.height(p.x, p.y) - t.water_at(p.x, p.y) < 3.5;
        if !wet && roll < 0.8 || steep(p) < 0.85 || !clear(t, camps, p.x, p.y, 1.0) {
            continue;
        }
        out.push(Plant { kind: Kind::Fibre(which), at: on(p, 0.05), yaw, size });
    }
    for _ in 0..if thin { 90 } else { 1100 } {
        let p = spot(&mut rng);
        let (roll, which, yaw, more) = (rng.random::<f32>(), rng.random_range(0..12u8), rng.random_range(0.0..TAU), rng.random::<f32>());
        let f = t.forest(p.x, p.y);
        if roll > f * 0.26 || steep(p) < 0.8 || !clear(t, camps, p.x, p.y, 0.6) {
            continue;
        }
        let kind = if roll < f * 0.22 { Kind::Fern(which) } else { Kind::Branch(which) };
        let size = if roll < f * 0.22 { 1.1 + more * 0.9 } else { 1.0 + more * 0.8 };
        out.push(Plant { kind, at: on(p, 0.03), yaw, size });
    }
    // Seams of iron: two to five rocks of it together, in about half the squares, where there's
    // room. (With dice of their own, so that nothing else has moved.)
    let mut dice = StdRng::seed_from_u64(((s.0 as i64 & 0xffff) << 16 | (s.1 as i64 & 0xffff)) as u64 ^ 0x1f_e0_0e);
    if dice.random::<f32>() < 0.55 {
        let middle = spot(&mut dice);
        let many = dice.random_range(2..=5);
        for _ in 0..many * 3 {
            let p = middle + Vec2::from_angle(dice.random_range(0.0..TAU)) * dice.random_range(0.0..8.5);
            let (which, yaw, size) = (dice.random_range(0..13u8), dice.random_range(0.0..TAU), dice.random_range(0.75..1.5f32));
            let rocks = out.iter().filter(|o| matches!(o.kind, Kind::Ore(_))).count();
            let crowded = |o: &Plant| match o.kind {
                Kind::Fir(_) => o.at.xz().distance(p) < 1.9 + size,
                Kind::Rock(_) | Kind::Ore(_) => o.at.xz().distance(p) < 1.2 * (size + o.size),
                Kind::Log | Kind::Stump => o.at.xz().distance(p) < 2.2,
                _ => false,
            };
            if rocks >= many + 3 || p.length() < 24.0 || !inside(p) || steep(p) < 0.6 || !clear(t, camps, p.x, p.y, 3.0) || out.iter().any(crowded) {
                continue;
            }
            out.push(Plant { kind: Kind::Ore(which), at: on(p, 0.12 * size), yaw, size });
        }
    }
    out.retain(|p| inside(p.at.xz()));
    out
}

// --- drawing it ---------------------------------------------------------------------------------

pub type FarTrees = ExtendedMaterial<StandardMaterial, Fold>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Fold {
    /// x: how near you a tree is a real one, and its picture folds away. y: how far it leans in the
    /// wind (sway.rs).
    #[uniform(100)]
    near: Vec4,
}

const SHADER: &str = "embedded://holdout/shaders/fartree.wesl";

impl MaterialExtension for Fold {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn deferred_vertex_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// A mesh up close, and a light one for further off.
struct Pair {
    close: Handle<Mesh>,
    far: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
}

struct Kit {
    firs: Vec<TreeLook>,
    sizes: Vec<Vec2>,
    pictures: Handle<FarTrees>,
    rocks: Vec<Pair>,
    ores: Vec<Pair>,
    log: Pair,
    stump: Pair,
    fibre: Vec<Handle<Mesh>>,
    fibre_mat: Handle<StandardMaterial>,
    ferns: Vec<Pair>,
    branches: Vec<Pair>,
}

impl Kit {
    fn new(world: &WorldAssets, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, far: &mut Assets<FarTrees>, swap: f32) -> Self {
        let (firs, sizes) = trees::firs().into_iter().map(|(t, size)| (TreeLook { girth: std::sync::Arc::new(trees::Girth::of(&t.bark)), bark: meshes.add(t.bark), needles: meshes.add(t.needles) }, size)).unzip();
        let mut set = |src: &ModelSrc, tint: Color, shape: fn(Mesh) -> Mesh| {
            let mat = mats.add(m::material(&src.tex, images, tint));
            let both = m::parts_as(src, Detail::Close, |_| true).into_iter().zip(m::parts_as(src, Detail::Far, |_| true));
            both.map(|((_, c), (_, f))| Pair { close: meshes.add(shape(c)), far: meshes.add(shape(f)), mat: mat.clone() }).collect::<Vec<_>>()
        };
        let boulder = crate::world::normalise_rock;
        let rocks: Vec<Pair> = [&m::ROCK_MOSS_1, &m::ROCK_MOSS_2].into_iter().flat_map(|s| set(s, Color::WHITE, boulder)).collect();
        let ores: Vec<Pair> = set(&m::IRON_ORE, Color::WHITE, boulder);
        let (ferns, branches) = (set(&m::FERN, Color::WHITE, |m| m), set(&m::BRANCHES, Color::WHITE, |m| m));
        let log_mat = mats.add(m::material(&m::DEAD_TRUNK.tex, images, Color::WHITE));
        let mut whole = |src: &ModelSrc, mat: Handle<StandardMaterial>| Pair { close: meshes.add(m::whole(src, |_| true)), far: meshes.add(m::whole_as(src, Detail::Far, |_| true)), mat };
        let (log, stump) = (whole(&m::DEAD_TRUNK, log_mat), whole(&m::STUMP, world.stump_mat.clone()));
        let fibre = m::parts(&m::GRASS, |n| n.contains("LOD0") && (n.contains("large") || n.contains("tall"))).into_iter().map(|(_, g)| meshes.add(g)).collect();
        Self {
            firs,
            sizes,
            pictures: far.add(ExtendedMaterial { base: m::material(&m::FAR_FIRS, images, Color::WHITE), extension: Fold { near: Vec4::new(swap, crate::sway::TOP, 0.0, 0.0) } }),
            rocks,
            ores,
            log,
            stump,
            fibre,
            fibre_mat: mats.add(m::material(&m::GRASS.tex, images, Color::LinearRgba(LinearRgba::rgb(2.6, 2.7, 2.0)))),
            ferns,
            branches,
        }
    }
}

/// How far a thing is drawn. (No margins: Bevy fades within them with a dither pattern, which is
/// grain by another name.)
fn dressed(p: &Pair, swap: f32, end: f32, shade: bool) -> crate::dress::Dressed {
    crate::dress::Dressed::new(p.close.clone(), p.far.clone(), p.mat.clone(), swap, end, shade)
}

fn seen(from: f32, to: f32) -> VisibilityRange {
    VisibilityRange { start_margin: from..from, end_margin: to..to, use_aabb: false }
}

/// The pictures of a square's trees, and how much space they take up. `gone` are felled.
fn pictures(plants: &[Plant], sizes: &[Vec2], corner: Vec3, gone: impl Fn(usize) -> bool) -> Option<(Mesh, Aabb)> {
    let (mut pos, mut uv, mut off, mut idx) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 2]>::new(), Vec::<[f32; 2]>::new(), Vec::<u32>::new());
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for (n, p) in plants.iter().enumerate() {
        let Kind::Fir(k) = p.kind else { continue };
        if gone(n) {
            continue;
        }
        let size = sizes[k as usize] * p.size;
        let foot = p.at - corner;
        let [u0, v0, u1, v1] = trees::far_uv(k as usize);
        // Turned the other way round, it's another tree.
        let (l, r) = if p.yaw > TAU * 0.5 { (u1, u0) } else { (u0, u1) };
        let first = pos.len() as u32;
        for (x, y, t) in [(-size.x, 0.0, [l, v1]), (size.x, 0.0, [r, v1]), (size.x, size.y, [r, v0]), (-size.x, size.y, [l, v0])] {
            pos.push(foot.to_array());
            uv.push(t);
            off.push([x, y]);
        }
        idx.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        let wide = Vec3::new(size.x, 0.0, size.x);
        lo = lo.min(foot - wide);
        hi = hi.max(foot + wide.with_y(size.y));
    }
    if pos.is_empty() {
        return None;
    }
    let n = pos.len();
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0f32]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0, 0.0, 0.0, 1.0f32]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, off)
        .with_inserted_indices(Indices::U32(idx));
    Some((mesh, Aabb::from_min_max(lo, hi)))
}

// --- putting it out and taking it in ------------------------------------------------------------

/// The three rings that are more than a picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ring {
    Solid,
    Near,
    Floor,
}

/// How far through a ring's things a square has got, and what it put out.
#[derive(Default)]
struct Laid {
    upto: usize,
    things: Vec<Entity>,
}

#[derive(Default)]
struct Patch {
    plants: Option<Arc<Vec<Plant>>>,
    coming: Option<Task<Vec<Plant>>>,
    /// Its trees from far off, and whether that's out of date.
    far: Option<Entity>,
    stale: bool,
    rings: [Laid; 3],
    /// Trees that are standing (or were), by their number.
    nodes: HashMap<u16, Entity>,
}

/// The wild round you.
#[derive(Resource)]
pub struct Land {
    kit: Kit,
    patches: HashMap<Square, Patch>,
    /// What's been cut down, broken up or picked, and when it's grown back (in game seconds).
    taken: HashMap<Planted, f32>,
    camps: Arc<Vec<Vec3>>,
    swap: f32,
    thin: bool,
    /// Taken just now, and by whom isn't said: for telling friends (share.rs).
    pub news: Vec<(Planted, f32)>,
    /// Every square in sight has its trees, as far as it goes.
    pub resting: bool,
    /// How much further than usual to have the trunks and rocks standing (see `Town::wide`).
    #[cfg_attr(not(feature = "referee"), allow(dead_code))]
    pub wide: f32,
    /// Everything's to be put out again as it was before anybody touched it.
    again: bool,
}

impl Land {
    /// What's been cut down, broken up and picked, and how long until each is back.
    pub fn save(&self, now: f32) -> Vec<(Planted, f32)> {
        self.taken.iter().map(|(p, t)| (*p, (t - now).round())).filter(|(_, t)| *t > 0.0).collect()
    }

    pub fn load(&mut self, all: Vec<(Planted, f32)>, now: f32) {
        self.taken = all.into_iter().map(|(p, t)| (p, now + t)).collect();
        for q in self.patches.values_mut() {
            q.stale = true;
        }
    }

    /// As if nobody had ever been there.
    pub fn afresh(&mut self) {
        self.taken.clear();
        self.again = true;
    }

    /// Whichever's standing there, if it's near enough to be.
    pub fn standing(&self, p: Planted) -> Option<Entity> {
        self.patches.get(&p.square)?.nodes.get(&p.nth).copied()
    }

    /// A friend's had it. Gives back whatever's standing there, to be taken down.
    pub fn had(&mut self, p: Planted, left: f32, now: f32) -> Option<Entity> {
        self.taken.insert(p, now + left);
        let q = self.patches.get_mut(&p.square)?;
        q.stale = true;
        q.nodes.get(&p.nth).copied()
    }

    /// What's still to come near `p`, for the log.
    pub fn missing(&self, p: Vec2) -> String {
        let c = (p / SQUARE).floor().as_ivec2();
        let mut out = String::new();
        for (i, j) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (c.x + i, c.y + j))).filter(|s| away(*s, p) <= FLOOR) {
            use std::fmt::Write;
            match self.patches.get(&(i, j)) {
                None => _ = write!(out, "({i},{j}) not begun; "),
                Some(q) => match &q.plants {
                    None => _ = write!(out, "({i},{j}) no plan, coming: {}; ", q.coming.is_some()),
                    Some(l) if q.rings.iter().any(|r| r.upto < l.len()) => _ = write!(out, "({i},{j}) {:?} of {}; ", q.rings.each_ref().map(|r| r.upto), l.len()),
                    _ => {}
                },
            }
        }
        out
    }

    /// Whether the trunks and rocks round `p` are there to be bumped into, whatever else is still to come.
    pub fn firm(&self, p: Vec2) -> bool {
        let c = (p / SQUARE).floor().as_ivec2();
        let s = (c.x, c.y);
        !on_the_map(s) || self.patches.get(&s).is_some_and(|q| q.plants.as_ref().is_some_and(|l| q.rings[Ring::Solid as usize].upto >= l.len()))
    }

    /// The same for everywhere this close to `p`, for whoever has to know all of it (raid.rs).
    #[cfg_attr(not(feature = "referee"), allow(dead_code))]
    pub fn firm_within(&self, p: Vec2, r: f32) -> bool {
        let (c, n) = ((p / SQUARE).floor().as_ivec2(), (r / SQUARE).ceil() as i32);
        (-n..=n).flat_map(|i| (-n..=n).map(move |j| (c.x + i, c.y + j))).filter(|s| away(*s, p) < r).all(|s| self.firm((Vec2::new(s.0 as f32, s.1 as f32) + 0.5) * SQUARE))
    }

    /// Whether everything near `p` is standing.
    pub fn ready(&self, p: Vec2) -> bool {
        let c = (p / SQUARE).floor().as_ivec2();
        (-1..=1).all(|i| {
            (-1..=1).all(|j| {
                let s = (c.x + i, c.y + j);
                // (A little short of the edge, where the camera and your feet may not agree.)
                away(s, p) > FLOOR - 4.0 || !on_the_map(s) || self.patches.get(&s).is_some_and(|q| q.plants.as_ref().is_some_and(|l| q.rings.iter().all(|r| r.upto >= l.len())))
            })
        })
    }
}

/// How far `p` is from the edge of a square, 0 inside it.
fn away(s: Square, p: Vec2) -> f32 {
    let lo = Vec2::new(s.0 as f32, s.1 as f32) * SQUARE;
    (lo - p).max(p - lo - SQUARE).max(Vec2::ZERO).length()
}

fn on_the_map(s: Square) -> bool {
    let edge = (HALF / SQUARE) as i32;
    (-edge..edge).contains(&s.0) && (-edge..edge).contains(&s.1)
}

pub struct LandPlugin;

impl Plugin for LandPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/fartree.wesl");
        app.add_plugins(MaterialPlugin::<FarTrees>::default()).add_systems(Update, (remember, tend).chain().run_if(resource_exists::<Land>));
    }
}

pub fn break_ground(mut commands: Commands, world: Res<WorldAssets>, camps: Res<Camps>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, mut far: ResMut<Assets<FarTrees>>, (mut blowing, mut sways): (ResMut<crate::sway::Blowing>, ResMut<Assets<crate::sway::SwayMaterial>>)) {
    // HOLDOUT_LITE thins the world for quick test renders in a software renderer.
    let thin = std::env::var("HOLDOUT_LITE").is_ok() && !crate::trailer::active();
    let swap = if thin { 55.0 } else { SWAP };
    // (Filming on a slow machine can have the simpler trees begin nearer.)
    let swap = std::env::var("HOLDOUT_SWAP").ok().and_then(|v| v.parse().ok()).unwrap_or(swap);
    let kit = Kit::new(&world, &mut meshes, &mut mats, &mut images, &mut far, swap);
    for p in &kit.ferns {
        blowing.add(&p.mat, crate::sway::Sway::FERN, &mats, &mut sways);
    }
    blowing.add(&kit.fibre_mat, crate::sway::Sway::FERN, &mats, &mut sways);
    commands.insert_resource(Land { kit, patches: HashMap::default(), taken: HashMap::default(), camps: Arc::new(camps.0.clone()), swap, thin, news: Vec::new(), resting: false, wide: 0.0, again: false });
}

/// Keep note of what's been taken, so it's still gone if you walk off and come back.
fn remember(time: Res<Time>, mut land: ResMut<Land>, cut: Query<(&Planted, &ResourceNode), Added<Depleted>>, picked: Query<(&Planted, &FiberPlant), Changed<FiberPlant>>, mut back: RemovedComponents<Depleted>, nodes: Query<&Planted>, stumps: Query<(Entity, &Stump)>, mut commands: Commands, mut due: Local<f32>, kept: Res<crate::save::Kept>) {
    let now = time.elapsed_secs();
    let note = |land: &mut Land, p: Planted, left: f32| {
        // (A raid's over long before anything grows back.)
        let left = if kept.online { 1e6 } else { left };
        land.news.push((p, left));
        if land.taken.insert(p, now + left).is_none()
            && let Some(q) = land.patches.get_mut(&p.square)
        {
            q.stale = true;
        }
    };
    for (p, n) in &cut {
        note(&mut land, *p, n.respawn);
    }
    for (p, f) in &picked {
        if f.respawn > 0.0 && !land.taken.contains_key(p) {
            note(&mut land, *p, f.respawn);
        }
    }
    let land = &mut *land;
    let mut grown: Vec<Planted> = back.read().filter_map(|e| nodes.get(e).ok().copied()).collect();
    // What nobody was there to see grow back.
    *due -= time.delta_secs();
    if *due <= 0.0 {
        *due = 5.0;
        for (e, s) in &stumps {
            if !nodes.contains(s.0) {
                commands.entity(e).despawn();
            }
        }
        let (patches, taken) = (&land.patches, &land.taken);
        grown.extend(taken.iter().filter(|(p, t)| **t < now && !patches.get(&p.square).is_some_and(|q| q.nodes.contains_key(&p.nth))).map(|(p, _)| *p));
    }
    for p in grown {
        land.taken.remove(&p);
        if let Some(q) = land.patches.get_mut(&p.square) {
            q.stale = true;
        }
    }
}

/// Fill in the squares round the camera, and clear away those you've left behind.
fn tend(mut commands: Commands, time: Res<Time>, terrain: Res<Terrain>, world: Res<WorldAssets>, mut land: ResMut<Land>, mut colliders: ResMut<Colliders>, mut meshes: ResMut<Assets<Mesh>>, cam: Query<&GlobalTransform, With<crate::player::PlayerCamera>>) {
    let Ok(cam) = cam.single() else { return };
    let p = cam.translation().xz();
    let now = time.elapsed_secs();
    let hurry = !land.ready(p);
    let again = std::mem::take(&mut land.again);
    let Land { kit, patches, taken, camps, swap, thin, resting, wide, .. } = &mut *land;
    *resting &= !again;
    let far = FAR.max(SOLID + *wide + 24.0);
    let reach = |r: usize| [SOLID + *wide, *swap + 8.0, FLOOR][r];

    patches.retain(|s, q| {
        let d = away(*s, p);
        // (The leaves before the trunks they hang on, which would take them down too.)
        for (r, laid) in q.rings.iter_mut().enumerate().rev() {
            if (again || d > reach(r) + 24.0) && laid.upto > 0 {
                for e in laid.things.drain(..) {
                    colliders.remove_entity(e);
                    commands.entity(e).despawn();
                }
                laid.upto = 0;
                if r == Ring::Solid as usize {
                    q.nodes.clear();
                }
            }
        }
        let keep = d < far + SQUARE;
        q.stale |= again;
        if !keep && let Some(e) = q.far {
            commands.entity(e).despawn();
        }
        keep
    });

    // Plans on the way, and the ones to send for.
    let mut busy = 0;
    for (s, q) in patches.iter_mut() {
        if let Some(task) = &mut q.coming {
            match block_on(poll_once(task)) {
                Some(list) => {
                    q.plants = Some(Arc::new(list));
                    q.coming = None;
                    q.stale = true;
                }
                None => busy += 1,
            }
        }
        if q.stale
            && let Some(plants) = &q.plants
        {
            q.stale = false;
            if let Some(e) = q.far.take() {
                commands.entity(e).despawn();
            }
            let corner = Vec3::new(s.0 as f32 * SQUARE, 0.0, s.1 as f32 * SQUARE);
            let gone = |n: usize| taken.contains_key(&Planted { square: *s, nth: n as u16 });
            if let Some((mesh, space)) = pictures(plants, &kit.sizes, corner, gone) {
                q.far = Some(commands.spawn((Name::new("Woods"), Mesh3d(meshes.add(mesh)), MeshMaterial3d(kit.pictures.clone()), Transform::from_translation(corner), space, NoAutoAabb, NotShadowCaster)).id());
            }
        }
    }
    const HANDS: usize = 8;
    *resting = busy == 0;
    if busy < HANDS {
        let c = (p / SQUARE).floor().as_ivec2();
        let n = (far / SQUARE).ceil() as i32;
        let mut wanted: Vec<(f32, Square)> = (-n..=n).flat_map(|j| (-n..=n).map(move |i| (c.x + i, c.y + j))).filter(|s| on_the_map(*s) && !patches.contains_key(s)).map(|s| (away(s, p), s)).filter(|(d, _)| *d < far).collect();
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        *resting &= wanted.is_empty();
        for (_, s) in wanted.into_iter().take(HANDS - busy) {
            let (terrain, camps, thin) = (terrain.clone(), camps.clone(), *thin);
            let coming = AsyncComputeTaskPool::get().spawn(async move { plant(&terrain, &camps, s, thin) });
            patches.insert(s, Patch { coming: Some(coming), ..default() });
        }
    }

    // Put things out, nearest first, and only so many at a time.
    let mut left = if hurry { 6000 } else { 90 };
    let mut order: Vec<(f32, usize, Square)> = Vec::new();
    for (s, q) in patches.iter() {
        let (d, Some(l)) = (away(*s, p), &q.plants) else { continue };
        order.extend((0..3).filter(|&r| d < reach(r) && q.rings[r].upto < l.len() && (r != Ring::Near as usize || q.rings[0].upto >= l.len())).map(|r| (d, r, *s)));
    }
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    for (_, r, s) in order {
        let q = patches.get_mut(&s).unwrap();
        let plants = q.plants.clone().unwrap();
        while q.rings[r].upto < plants.len() && left > 0 {
            let nth = q.rings[r].upto;
            q.rings[r].upto += 1;
            let id = Planted { square: s, nth: nth as u16 };
            let wait = taken.get(&id).map(|t| t - now).filter(|t| *t > 0.0);
            if let Some(e) = put(&mut commands, kit, &world, &mut colliders, &plants[nth], id, r, q.nodes.get(&id.nth).copied(), wait, *swap) {
                if r == Ring::Solid as usize {
                    q.nodes.insert(id.nth, e);
                }
                q.rings[r].things.push(e);
                left -= 1;
            }
        }
        if left == 0 {
            *resting = false;
            break;
        }
    }
}

/// Put out one ring's share of a plant, if it has any.
#[allow(clippy::too_many_arguments)]
fn put(commands: &mut Commands, kit: &Kit, world: &WorldAssets, colliders: &mut Colliders, p: &Plant, id: Planted, ring: usize, node: Option<Entity>, wait: Option<f32>, swap: f32) -> Option<Entity> {
    let at = Transform::from_translation(p.at).with_rotation(Quat::from_rotation_y(p.yaw)).with_scale(Vec3::splat(p.size));
    let s = p.size;
    let show = if wait.is_some() { Visibility::Hidden } else { Visibility::Inherited };
    let pair = |c: &mut ChildSpawnerCommands, pair: &Pair, to: f32| {
        c.spawn((Mesh3d(pair.close.clone()), MeshMaterial3d(pair.mat.clone()), Transform::IDENTITY, seen(0.0, CLOSE)));
        c.spawn((crate::FarCopy, Mesh3d(pair.far.clone()), MeshMaterial3d(pair.mat.clone()), Transform::IDENTITY, seen(CLOSE, to)));
    };
    // Something to cut or break: gone for now if it's been had.
    let mut solid = |commands: &mut Commands, kind: NodeKind, hp: f32, pos: Vec3, shape: Shape, made: ColKind| {
        let e = commands.spawn((at, id)).id();
        // Nine thousand trunks have nothing to show until you're near, and asking each of them
        // every frame whether it can be seen adds up.
        if kind != NodeKind::Tree || wait.is_some() {
            commands.entity(e).insert(show);
        }
        let col = Collider { entity: e, pos, shape, kind: made, solid: true };
        commands.entity(e).insert(ResourceNode { kind, hp: if wait.is_some() { 0.0 } else { hp }, max: hp, respawn: wait.unwrap_or(0.0), collider: col });
        if wait.is_some() {
            commands.entity(e).insert(Depleted);
            if kind == NodeKind::Tree {
                commands.spawn((Mesh3d(world.stump.clone()), MeshMaterial3d(world.stump_mat.clone()), Transform::from_translation(p.at + Vec3::Y * 0.08).with_rotation(at.rotation).with_scale(Vec3::splat(0.5 * s)), Stump(e)));
            }
        } else {
            colliders.add(col);
        }
        e
    };
    const SOLID: usize = Ring::Solid as usize;
    const NEAR: usize = Ring::Near as usize;
    const FLOOR: usize = Ring::Floor as usize;
    Some(match (ring, p.kind) {
        (SOLID, Kind::Fir(k)) => {
            let e = solid(commands, NodeKind::Tree, 100.0, p.at, Shape::Cyl { r: kit.firs[k as usize].girth.most() * s, h: 14.0 * s }, ColKind::Tree);
            commands.entity(e).insert(kit.firs[k as usize].clone());
            e
        }
        (SOLID, Kind::Rock(k) | Kind::Ore(k)) => {
            let ore = matches!(p.kind, Kind::Ore(_));
            let (kind, made, hp) = if ore { (NodeKind::Ore, ColKind::Ore, 120.0) } else { (NodeKind::Rock, ColKind::Rock, 80.0 + 40.0 * s) };
            let e = solid(commands, kind, hp, p.at - Vec3::Y * 0.3, Shape::Cyl { r: 1.05 * s, h: 0.95 * s + 0.3 }, made);
            let set = if ore { &kit.ores } else { &kit.rocks };
            let look = &set[k as usize % set.len()];
            commands.entity(e).with_children(|c| pair(c, look, 90.0 + 90.0 * s));
            e
        }
        (SOLID, Kind::Log) => {
            // The scanned trunk is 3 m long and 0.3 m thick.
            let e = commands.spawn((at, dressed(&kit.log, CLOSE, 150.0, true))).id();
            colliders.add(Collider { entity: e, pos: p.at, shape: Shape::Box { half: Vec3::new(3.05 * s * 0.5, 0.15 * s, 0.15 * s), yaw: p.yaw }, kind: ColKind::Prop, solid: true });
            e
        }
        // The tree itself: its trunk has been standing there since the last ring.
        (NEAR, Kind::Fir(k)) => {
            let look = &kit.firs[k as usize];
            let e = commands
                .spawn((
                    Transform::IDENTITY,
                    Visibility::default(),
                    children![
                        (Mesh3d(look.bark.clone()), MeshMaterial3d(world.bark_sway.clone()), Transform::IDENTITY, seen(0.0, swap)),
                        (Mesh3d(look.needles.clone()), MeshMaterial3d(world.needle_sway.clone()), Transform::IDENTITY, seen(0.0, swap))
                    ],
                ))
                .id();
            commands.entity(node?).insert_if_new(Visibility::default()).add_child(e);
            e
        }
        (NEAR, Kind::Stump) => commands.spawn((at, dressed(&kit.stump, CLOSE, 110.0, true))).id(),
        (NEAR, Kind::Fibre(k)) => commands
            .spawn((
                Mesh3d(kit.fibre[k as usize % kit.fibre.len()].clone()),
                MeshMaterial3d(kit.fibre_mat.clone()),
                at,
                show,
                seen(0.0, 95.0),
                NotShadowCaster,
                id,
                FiberPlant { respawn: wait.unwrap_or(0.0) },
                crate::Interactable { kind: crate::Interact::Fiber, label: "Gather plant fiber".into(), radius: 0.7 },
            ))
            .id(),
        (FLOOR, Kind::Fern(k)) => {
            // (Two of the scans have three times the leaves of the others.)
            let look = &kit.ferns[k as usize % kit.ferns.len()];
            commands.spawn((at, dressed(look, 18.0, 66.0, false))).id()
        }
        (FLOOR, Kind::Branch(k)) => {
            let look = &kit.branches[k as usize % kit.branches.len()];
            commands.spawn((at, dressed(look, 9.0, 45.0, false))).id()
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_always_grows_the_same_and_keeps_off_the_roads() {
        let t = Terrain::generate(crate::terrain::SEED);
        let camps = [Vec3::new(-95.0, 0.0, 70.0)];
        let mut trees = 0;
        for s in [(0, 0), (-1, -2), (2, 1), (12, 10), (-20, 7), (9, -14), (15, 22), (-25, -25)] {
            let a = plant(&t, &camps, s, false);
            assert_eq!(a, plant(&t, &camps, s, false));
            for p in &a {
                assert_eq!(((p.at.x / SQUARE).floor() as i32, (p.at.z / SQUARE).floor() as i32), s);
                assert!(REGION.free(p.at.xz(), 0.5) && p.at.y > t.water_at(p.at.x, p.at.z));
            }
            trees += a.iter().filter(|p| matches!(p.kind, Kind::Fir(_))).count();
            println!("N={s:?}: {} things", a.len());
        }
        assert!(trees > 100, "{trees}");
    }

    /// Iron enough for a pickaxe's worth of an afternoon, a walk from where you wake up.
    #[test]
    fn theres_iron_near_the_start() {
        let t = Terrain::generate(crate::terrain::SEED);
        let r = (180.0 / SQUARE).ceil() as i32;
        let mut ore: Vec<Vec2> = (-r..r).flat_map(|x| (-r..r).map(move |z| (x, z))).flat_map(|s| plant(&t, &[], s, false)).filter(|p| matches!(p.kind, Kind::Ore(_))).map(|p| p.at.xz()).filter(|p| p.length() < 180.0).collect();
        ore.sort_by(|a, b| a.length().total_cmp(&b.length()));
        println!("ore: {ore:?}");
        assert!(ore.len() >= 12, "only {} rocks of it", ore.len());
        assert!(ore.iter().any(|a| ore.iter().filter(|b| a.distance(**b) < 14.0).count() >= 3), "no seams");
    }

    #[test]
    fn a_felled_tree_leaves_the_picture() {
        let p = |x: f32| Plant { kind: Kind::Fir(0), at: Vec3::new(x, 2.0, 1.0), yaw: 0.0, size: 1.0 };
        let list = [p(1.0), p(9.0)];
        let sizes = [Vec2::new(3.0, 15.0)];
        let (all, space) = pictures(&list, &sizes, Vec3::ZERO, |_| false).unwrap();
        assert_eq!(all.count_vertices(), 8);
        assert!(space.max().y >= 17.0 && space.min().x <= -2.0);
        assert_eq!(pictures(&list, &sizes, Vec3::ZERO, |n| n == 1).unwrap().0.count_vertices(), 4);
        assert!(pictures(&list, &sizes, Vec3::ZERO, |_| true).is_none());
    }
}
