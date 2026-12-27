//! Grass, blade by blade, over all the open ground near you, and the odd scanned weed standing
//! up out of it.
//!
//! The ground is cut into 8 m beds. A bed's blades are worked out once, on a worker thread, from
//! its own seed (so it's the same grass when you come back), each with a rank: the further off it
//! is, the fewer ranks still stand, and the wider those are. `shaders/grass.wesl` shrinks a blade
//! into the ground before the bed swaps to a mesh without it, so nothing is ever seen to come or
//! go. It also keeps every blade at least a pixel wide and colours it like the ground it grows
//! from, so a meadow stays calm to look at however far it goes, and moves it in the wind.

use crate::{
    building::{CELL, Piece, Structure},
    player::PlayerCamera,
    region::REGION,
    smooth::Rate,
    terrain::{Terrain, smoothstep},
    world::ok_spot,
};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::{primitives::Aabb, visibility::NoAutoAabb},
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

const BED: f32 = 8.0;
/// How far out grass grows. (The shader has it shrinking away before that.)
const REACH: f32 = 74.0;
/// Tufts to a square metre, and blades to a tuft.
const TUFTS: f32 = 17.0;
const BLADES: u32 = 7;
/// The nearest that each level of a bed is used, in metres.
const LEVELS: [f32; 5] = [0.0, 10.0, 18.0, 32.0, 50.0];
/// Beds being worked out at once.
const HANDS: usize = 6;

/// The share of the blades that stand at `d` metres. (`shaders/grass.wesl` has the same.)
fn standing(d: f32) -> f32 {
    (LEVELS[1] / d.max(LEVELS[1])).powf(1.78)
}

/// How much nearer things are taken to be from each step of the quality ladder.
fn stretch(rung: usize) -> f32 {
    [1.0, 1.0, 1.1, 1.2, 1.35, 1.6, 2.0, 2.6][rung.min(7)]
}

pub type GrassMaterial = ExtendedMaterial<StandardMaterial, Sway>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Sway {
    /// x: what a distance is multiplied by first (`stretch`). y: how far out grass grows.
    #[uniform(100)]
    far: Vec4,
}

const SHADER: &str = "embedded://holdout/shaders/grass.wesl";

impl MaterialExtension for Sway {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn deferred_vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

type Square = (i32, i32);

/// One blade, from the middle of its bed.
#[derive(Clone, Copy)]
struct Blade {
    at: Vec3,
    /// 0 to 1: the lowest stand the furthest off.
    rank: f32,
    height: f32,
    /// Which way it leans, and how much: 0 upright, 1 right over.
    lean: Vec2,
    odd: f32,
}

#[derive(Default)]
struct Bed {
    blades: Option<Arc<Vec<Blade>>>,
    coming: Option<Task<(Arc<Vec<Blade>>, usize, Option<Mesh>)>>,
    shown: Option<(usize, Option<Entity>)>,
    /// Its blades have changed since it was drawn.
    stale: bool,
}

#[derive(Resource)]
pub struct GrassField {
    beds: HashMap<Square, Bed>,
    mat: Handle<GrassMaterial>,
    stretch: f32,
}

/// The scanned weeds that stand up out of the grass here and there.
#[derive(Resource)]
pub struct Weeds {
    clumps: Arc<Vec<Mesh>>,
    mat: Handle<StandardMaterial>,
    shown: HashMap<Square, Option<Entity>>,
    coming: HashMap<Square, Task<Option<(Mesh, Vec3)>>>,
}

impl Weeds {
    pub fn new(clumps: Vec<Mesh>, mat: Handle<StandardMaterial>) -> Self {
        Self { clumps: Arc::new(clumps), mat, shown: HashMap::default(), coming: HashMap::default() }
    }
}

pub struct GrassPlugin;

impl Plugin for GrassPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/grass.wesl");
        app.add_plugins(MaterialPlugin::<GrassMaterial>::default()).add_systems(Startup, sow).add_systems(Update, (grow, weed.run_if(resource_exists::<Weeds>), mow));
    }
}

fn sow(mut commands: Commands, mut mats: ResMut<Assets<GrassMaterial>>, rate: Res<Rate>) {
    let stretch = stretch(rate.0);
    let mat = mats.add(ExtendedMaterial {
        base: StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 1.0, reflectance: 0.05, cull_mode: None, double_sided: false, ..default() },
        extension: Sway { far: Vec4::new(stretch, REACH, 0.0, 0.0) },
    });
    commands.insert_resource(GrassField { beds: HashMap::default(), mat, stretch });
}

fn hash2(p: Vec2) -> f32 {
    let q = (p * Vec2::new(0.1031, 0.1030) + Vec2::new(0.13, 0.71)).map(|v| v - v.floor());
    let r = q + q.dot(q.yx() + 33.33);
    let v = (r.x + r.y) * r.x * 7.31;
    v - v.floor()
}

/// The same smooth noise as the ground's shader, so the grass knows where that's bald.
fn lumps(p: Vec2) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash2(i).lerp(hash2(i + Vec2::X), u.x);
    let b = hash2(i + Vec2::Y).lerp(hash2(i + Vec2::ONE), u.x);
    a.lerp(b, u.y)
}

/// How thickly grass grows at `p` (0 to 1), and how tall in metres.
fn growth(t: &Terrain, p: Vec2) -> (f32, f32) {
    let (y, up) = (t.height(p.x, p.y), t.normal(p.x, p.y).y);
    let [turf, litter, _, bare] = t.cover(p, y, up);
    // (As `shaders/terrain.wesl` has it: scrapes, weeds round them, and drifts of dead leaves.)
    let l = |k: f32, x: f32, z: f32| lumps(p * k + Vec2::new(x, z));
    let clumps = l(0.9, 0.0, 0.0);
    let scrape = l(0.16, 51.0, 3.0) * 0.5 + l(0.8, 8.0, 44.0) * 0.27 + l(2.9, 33.0, 6.0) * 0.23;
    let bald = smoothstep(0.66, 0.80, scrape);
    let fallen = smoothstep(0.54, 0.74, l(0.21, 71.0, 27.0) * 0.6 + clumps * 0.4);
    let mossy = smoothstep(0.47, 0.66, l(0.29, 63.0, 38.0) * 0.5 + clumps * 0.3 + l(2.3, 4.0, 81.0) * 0.2);
    let thick = turf * (1.0 - bald) * (1.0 - 0.5 * fallen) + litter * mossy * 0.22 + bare * 0.3 * clumps;
    // Long in some stretches, cropped short in others, and it never does well in the shade.
    let long = smoothstep(0.35, 0.75, l(0.07, 12.0, 80.0) * 0.65 + l(0.33, 40.0, 9.0) * 0.35);
    let tall = 0.17 + 0.33 * long;
    (thick.clamp(0.0, 1.0), tall * (1.0 - 0.45 * (litter + bare).min(1.0)) * (0.8 + 0.4 * clumps))
}

/// Metres to the middle of the nearest track or lane, or that to the edge of a road.
fn to_a_path(p: Vec2) -> f32 {
    crate::street::track_dist(p.x, p.y).min(crate::village::path_dist(p.x, p.y)).min(REGION.road_dist(p) + 1.7)
}

/// Everything that grows in a bed, lowest rank first.
fn plant(t: &Terrain, s: Square) -> Vec<Blade> {
    let mut rng = StdRng::seed_from_u64(((s.0 as i64 & 0xffff) << 16 | (s.1 as i64 & 0xffff)) as u64 ^ 0x6a09_e667);
    let from = Vec2::new(s.0 as f32, s.1 as f32) * BED;
    let mid = middle(t, s);
    let mut out = Vec::new();
    for _ in 0..(TUFTS * BED * BED) as u32 {
        let p = from + Vec2::new(rng.random_range(0.0..BED), rng.random_range(0.0..BED));
        let (roll, seed) = (rng.random::<f32>(), rng.random::<u64>());
        let (thick, tall) = growth(t, p);
        if roll > thick || !ok_spot(t, p.x, p.y, 0.72) {
            continue;
        }
        // It's trodden short where people walk.
        let tall = tall * (0.45 + 0.55 * smoothstep(1.6, 4.0, to_a_path(p)));
        let mut rng = StdRng::seed_from_u64(seed);
        for _ in 0..BLADES {
            let way = Vec2::from_angle(rng.random_range(0.0..TAU));
            let off = rng.random::<f32>().sqrt() * 0.11;
            let q = p + way * off;
            // The outside of a tuft falls outward.
            let lean = way * (0.15 + off * 3.5 + rng.random_range(0.0..0.35)).min(0.95);
            out.push(Blade { at: Vec3::new(q.x, t.height(q.x, q.y) - 0.015, q.y) - mid, rank: rng.random(), height: tall * rng.random_range(0.55..1.2), lean, odd: rng.random() });
        }
    }
    out.sort_by(|a, b| a.rank.total_cmp(&b.rank));
    out
}

fn middle(t: &Terrain, s: Square) -> Vec3 {
    let c = (Vec2::new(s.0 as f32, s.1 as f32) + 0.5) * BED;
    Vec3::new(c.x, t.height(c.x, c.y), c.y)
}

/// The blades that stand at a level, as one mesh: bent ones close up, spikes further off.
fn mesh(blades: &[Blade], level: usize) -> Option<Mesh> {
    let upto = blades.partition_point(|b| b.rank <= standing(LEVELS[level]));
    let blades = &blades[..upto];
    if blades.is_empty() {
        return None;
    }
    let rows: &[f32] = [&[0.0, 0.4, 0.75][..], &[0.0, 0.5]][..].get(level).copied().unwrap_or(&[0.0]);
    let each = rows.len() * 2 + 1;
    let many = blades.len() * each;
    let (mut pos, mut lean, mut uv, mut more) = (Vec::with_capacity(many), Vec::with_capacity(many), Vec::with_capacity(many), Vec::with_capacity(many));
    let mut idx = Vec::with_capacity(blades.len() * (each - 2) * 3);
    for b in blades {
        let base = pos.len() as u32;
        // (Which way and how far it leans, as a direction.)
        let n = [b.lean.x, (1.0 - b.lean.length_squared()).max(0.0).sqrt(), b.lean.y];
        // (Rank and oddness share a number.)
        let id = (b.rank * 4095.0).round() * 4096.0 + (b.odd * 4095.0).round();
        let mut put = |side: f32, t: f32| {
            pos.push(b.at.to_array());
            lean.push(n);
            uv.push([side, t]);
            more.push([b.height, id]);
        };
        for t in rows {
            put(-1.0, *t);
            put(1.0, *t);
        }
        put(0.0, 1.0);
        for r in 0..rows.len() as u32 - 1 {
            let a = base + r * 2;
            idx.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
        let a = base + (rows.len() as u32 - 1) * 2;
        idx.extend([a, a + 1, a + 2]);
    }
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, lean)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, more)
            .with_inserted_indices(Indices::U32(idx)),
    )
}

fn away(s: Square, p: Vec2) -> f32 {
    let lo = Vec2::new(s.0 as f32, s.1 as f32) * BED;
    (lo - p).max(p - lo - BED).max(Vec2::ZERO).length()
}

/// Grow what's come within reach, swap beds over as you get nearer or further, and drop the rest.
fn grow(
    mut commands: Commands,
    field: Option<ResMut<GrassField>>,
    terrain: Res<Terrain>,
    rate: Res<Rate>,
    mut mats: ResMut<Assets<GrassMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
) {
    let (Some(mut field), Ok(cam)) = (field, cam.single()) else { return };
    let field = &mut *field;
    let p = cam.translation().xz();
    let k = stretch(rate.0);
    if k != field.stretch {
        field.stretch = k;
        if let Some(mut m) = mats.get_mut(&field.mat) {
            m.extension.far.x = k;
        }
    }
    // Which level a bed wants. (A little early, since it takes a moment to come.)
    let level = |d: f32| LEVELS.iter().rposition(|l| (d - 2.0).max(0.0) * k >= *l).unwrap_or(0);
    let reach = REACH / k;
    let mut busy = 0;
    let mut wanted: Vec<(f32, Square, usize)> = Vec::new();
    field.beds.retain(|s, b| {
        let d = away(*s, p);
        if d > reach + BED {
            if let Some((_, Some(e))) = b.shown {
                commands.entity(e).despawn();
            }
            return false;
        }
        if let Some(task) = &mut b.coming {
            let Some((blades, level, mesh)) = block_on(poll_once(task)) else {
                busy += 1;
                return true;
            };
            b.coming = None;
            if let Some((_, Some(e))) = b.shown {
                commands.entity(e).despawn();
            }
            let e = mesh.map(|m| {
                let (lo, hi) = blades.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), b| (l.min(b.at), h.max(b.at)));
                let space = Aabb::from_min_max(lo - Vec3::new(0.6, 0.1, 0.6), hi + Vec3::new(0.6, 0.7, 0.6));
                commands.spawn((Name::new("Grass"), Mesh3d(meshes.add(m)), MeshMaterial3d(field.mat.clone()), Transform::from_translation(middle(&terrain, *s)), space, NoAutoAabb, NotShadowCaster)).id()
            });
            b.shown = Some((level, e));
            b.blades = Some(blades);
        }
        let want = level(d);
        // (Not back to a coarser one until you're well past the line.)
        if b.stale || b.shown.is_none_or(|(have, _)| want < have || level((d - 3.0).max(0.0)) > have) {
            wanted.push((d, *s, want));
        }
        true
    });
    let c = (p / BED).floor().as_ivec2();
    let n = (reach / BED).ceil() as i32;
    for s in (-n..=n).flat_map(|j| (-n..=n).map(move |i| (c.x + i, c.y + j))) {
        let d = away(s, p);
        if d < reach && !field.beds.contains_key(&s) {
            wanted.push((d, s, level(d)));
        }
    }
    if busy >= HANDS || wanted.is_empty() {
        return;
    }
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, s, level) in wanted.into_iter().take(HANDS - busy) {
        let b = field.beds.entry(s).or_default();
        let (known, terrain) = (b.blades.clone(), terrain.clone());
        b.stale = false;
        b.coming = Some(AsyncComputeTaskPool::get().spawn(async move {
            let blades = known.unwrap_or_else(|| Arc::new(plant(&terrain, s)));
            let m = mesh(&blades, level);
            (blades, level, m)
        }));
    }
}

/// No grass comes up through a floor you've laid.
fn mow(field: Option<ResMut<GrassField>>, new: Query<&Structure, Added<Structure>>, mut weeds: Option<ResMut<Weeds>>, mut commands: Commands, mut floors: Local<Vec<Vec2>>) {
    let Some(mut field) = field else { return };
    for s in &new {
        if s.piece == Piece::Foundation {
            floors.push(s.plan.pos.xz());
        }
    }
    let field = &mut *field;
    floors.retain(|f| {
        let half = CELL * 0.5 + 0.1;
        let (lo, hi) = (((*f - half) / BED).floor().as_ivec2(), ((*f + half) / BED).floor().as_ivec2());
        let mut later = false;
        for s in (lo.x..=hi.x).flat_map(|i| (lo.y..=hi.y).map(move |j| (i, j))) {
            // (One that isn't here, or is on its way, is seen to once it is.)
            let Some(b) = field.beds.get_mut(&s).filter(|b| b.coming.is_none()) else {
                later = true;
                continue;
            };
            let mid = (Vec2::new(s.0 as f32, s.1 as f32) + 0.5) * BED;
            if let Some(blades) = &b.blades {
                let left: Vec<Blade> = blades.iter().filter(|b| (b.at.xz() + mid - *f).abs().max_element() > half).copied().collect();
                // (Already mown, while its neighbour wasn't there yet: left alone, or the two of them
                // take turns to come up again for as long as you stand there.)
                if left.len() == blades.len() {
                    continue;
                }
                b.blades = Some(Arc::new(left));
                // (What's there stays until the mown one is ready, or the whole bed blinks out.)
                b.stale = true;
            }
        }
        later
    });
    // (The weeds are few: any near a floor go.)
    if let Some(w) = &mut weeds {
        for f in floors.iter().copied().chain(new.iter().filter(|s| s.piece == Piece::Foundation).map(|s| s.plan.pos.xz())) {
            let s = ((f.x / PATCH).floor() as i32, (f.y / PATCH).floor() as i32);
            if let Some(Some(e)) = w.shown.insert(s, None) {
                commands.entity(e).despawn();
            }
        }
    }
}

// --- the weeds ----------------------------------------------------------------------------------

const PATCH: f32 = 16.0;
const NEAR: f32 = 38.0;
/// How many places in a patch are tried, and how many more where a path runs through.
const TRIES: u32 = 26;
const VERGE: u32 = 80;

fn weed(mut commands: Commands, mut weeds: ResMut<Weeds>, terrain: Res<Terrain>, rate: Res<Rate>, mut meshes: ResMut<Assets<Mesh>>, cam: Query<&GlobalTransform, With<PlayerCamera>>) {
    let Ok(cam) = cam.single() else { return };
    let p = cam.translation().xz();
    let w = &mut *weeds;
    let near = NEAR / stretch(rate.0);
    let away = |s: Square| {
        let lo = Vec2::new(s.0 as f32, s.1 as f32) * PATCH;
        (lo - p).max(p - lo - PATCH).max(Vec2::ZERO).length()
    };
    w.shown.retain(|s, e| {
        let keep = away(*s) < near + PATCH;
        if !keep && let Some(e) = e {
            commands.entity(*e).despawn();
        }
        keep
    });
    let mat = &w.mat;
    let shown = &mut w.shown;
    w.coming.retain(|s, task| {
        let Some(got) = block_on(poll_once(task)) else { return true };
        shown.insert(*s, got.map(|(m, at)| commands.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mat.clone()), Transform::from_translation(at), NotShadowCaster)).id()));
        false
    });
    if w.coming.len() >= 3 {
        return;
    }
    let c = (p / PATCH).floor().as_ivec2();
    let n = (near / PATCH).ceil() as i32;
    let next = (-n..=n).flat_map(|j| (-n..=n).map(move |i| (c.x + i, c.y + j))).filter(|s| away(*s) < near && !w.shown.contains_key(s) && !w.coming.contains_key(s)).min_by(|a, b| away(*a).total_cmp(&away(*b)));
    if let Some(s) = next {
        let (clumps, terrain) = (w.clumps.clone(), terrain.clone());
        w.coming.insert(s, AsyncComputeTaskPool::get().spawn(async move { patch(&clumps, &terrain, s) }));
    }
}

/// The weeds of one patch in one mesh, and where its middle is.
fn patch(clumps: &[Mesh], terrain: &Terrain, s: Square) -> Option<(Mesh, Vec3)> {
    if clumps.is_empty() {
        return None;
    }
    let mut rng = StdRng::seed_from_u64(((s.0 as i64 & 0xffff) << 16 | (s.1 as i64 & 0xffff)) as u64 ^ 0x9e37_79b9);
    let from = Vec2::new(s.0 as f32, s.1 as f32) * PATCH;
    let c = from + PATCH * 0.5;
    let centre = Vec3::new(c.x, terrain.height(c.x, c.y), c.y);
    let mut merged: Option<Mesh> = None;
    // Only patches a path runs through need the extra tries for its verges.
    let verges = if to_a_path(c) < PATCH { VERGE } else { 0 };
    for k in 0..TRIES + verges {
        let p = from + Vec2::new(rng.random_range(0.0..PATCH), rng.random_range(0.0..PATCH));
        let (roll, yaw, size, which) = (rng.random::<f32>(), rng.random_range(0.0..TAU), rng.random_range(2.0..3.6), rng.random_range(0..clumps.len()));
        // Thickest where a path lets the light in, sparse under the trees, none on the beach.
        let verge = k >= TRIES;
        if verge && !(1.7..3.4).contains(&to_a_path(p)) || !verge && roll < terrain.forest(p.x, p.y) * 1.15 || !ok_spot(terrain, p.x, p.y, 0.75) {
            continue;
        }
        let t = Transform::from_translation(Vec3::new(p.x, terrain.height(p.x, p.y) - 0.03, p.y) - centre).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(size));
        let clump = clumps[which].clone().transformed_by(t);
        match merged.as_mut() {
            Some(m) => _ = m.merge(&clump),
            None => merged = Some(clump),
        }
    }
    // The CPU copy is not needed once the GPU has it.
    merged.map(|mut m| {
        m.asset_usage = RenderAssetUsages::RENDER_WORLD;
        (m, centre)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a meadow asks of the graphics card, and the worker threads.
    #[test]
    fn a_meadow_is_thick_but_not_too_much_to_draw() {
        let t = Terrain::generate(crate::terrain::SEED);
        // The most open 160 m there is, near enough.
        let (mut best, mut at) = (0.0, Vec2::ZERO);
        for k in 0..400 {
            let p = Vec2::new(hash2(Vec2::new(k as f32, 3.0)), hash2(Vec2::new(7.0, k as f32))) * 3000.0 - 1500.0;
            let open = (0..64).map(|i| growth(&t, p + Vec2::new((i % 8) as f32 - 3.5, (i / 8) as f32 - 3.5) * 18.0).0).sum::<f32>() / 64.0;
            if open > best {
                (best, at) = (open, p);
            }
        }
        let c = (at / BED).floor().as_ivec2();
        let start = std::time::Instant::now();
        let (mut points, mut triangles, mut beds, mut first) = (0, 0, 0, 0);
        for s in (-10..=10).flat_map(|j| (-10..=10).map(move |i| (c.x + i, c.y + j))) {
            let d = away(s, at);
            if d > REACH {
                continue;
            }
            let level = LEVELS.iter().rposition(|l| (d - 2.0).max(0.0) >= *l).unwrap();
            let blades = plant(&t, s);
            beds += 1;
            if level == 0 {
                first = first.max(blades.len());
            }
            if let Some(m) = mesh(&blades, level) {
                points += m.count_vertices();
                triangles += m.indices().unwrap().len() / 3;
            }
        }
        // The scanned weeds in among it.
        let clumps = crate::world::weed_clumps();
        let c = (at / PATCH).floor().as_ivec2();
        let near = (-4..=4).flat_map(|j| (-4..=4).map(move |i| (c.x + i, c.y + j))).filter(|s| {
            let lo = Vec2::new(s.0 as f32, s.1 as f32) * PATCH;
            (lo - at).max(at - lo - PATCH).max(Vec2::ZERO).length() < NEAR
        });
        let weeds: usize = near.filter_map(|s| patch(&clumps, &t, s)).map(|(m, _)| m.indices().unwrap().len() / 3).sum();
        println!("the weeds are {weeds} triangles, {} a clump", clumps.iter().map(|m| m.indices().unwrap().len() / 3).sum::<usize>() / clumps.len());
        println!("at {at:.0}, {:.0}% open: {beds} beds, {triangles} triangles, {points} points ({} MB), {first} blades in the nearest; {:.1} ms a bed", best * 100.0, points * 40 >> 20, start.elapsed().as_secs_f32() * 1000.0 / beds as f32);
        assert!(best > 0.6 && first as f32 / (BED * BED) > 30.0);
        assert!(triangles < 1_050_000 && points < 1_900_000 && weeds < 500_000);
    }
}
