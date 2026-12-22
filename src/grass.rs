//! Grass: scanned Poly Haven clumps (`grass_medium_01`) scattered over the open ground.
//!
//! A whole map of grass is millions of vertices, so the field is streamed instead: the ground is
//! cut into 16 m chunks, each chunk's clumps are merged into one mesh (one draw call), and only
//! chunks near the camera exist. Each chunk is seeded from its coordinates, so the same grass
//! grows back in the same places when you return.

use crate::{
    player::PlayerCamera,
    terrain::{LAKE, Terrain},
    world::ok_spot,
};
use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, prelude::*};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::collections::HashMap;

const CHUNK: f32 = 16.0;
/// Chunks within this many metres of the camera are kept.
const RADIUS: f32 = 60.0;
const CLUMPS_PER_CHUNK: u32 = 380;
/// Extra tries along the edges of tracks and lanes.
const VERGE_CLUMPS: u32 = 260;

#[derive(Resource)]
pub struct GrassField {
    clumps: Vec<Mesh>,
    mat: Handle<StandardMaterial>,
    loaded: HashMap<(i32, i32), Entity>,
}

impl GrassField {
    pub fn new(clumps: Vec<Mesh>, mat: Handle<StandardMaterial>) -> Self {
        Self { clumps, mat, loaded: HashMap::new() }
    }
}

pub struct GrassPlugin;

impl Plugin for GrassPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, stream_grass.run_if(resource_exists::<GrassField>));
    }
}

fn stream_grass(
    mut commands: Commands,
    mut field: ResMut<GrassField>,
    terrain: Res<Terrain>,
    mut meshes: ResMut<Assets<Mesh>>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
) {
    let Ok(cam) = cam.single() else { return };
    let p = cam.translation();
    let (ci, cj) = ((p.x / CHUNK).floor() as i32, (p.z / CHUNK).floor() as i32);
    let reach = (RADIUS / CHUNK).ceil() as i32 + 1;
    let centre_of = |i: i32, j: i32| Vec2::new((i as f32 + 0.5) * CHUNK, (j as f32 + 0.5) * CHUNK);

    // Drop chunks that are well out of range.
    field.loaded.retain(|&(i, j), e| {
        let keep = centre_of(i, j).distance(p.xz()) < RADIUS + CHUNK * 1.5;
        if !keep {
            commands.entity(*e).despawn();
        }
        keep
    });
    // Build the nearest missing chunks, a few per frame so a teleport doesn't stall.
    let mut wanted: Vec<(f32, i32, i32)> = Vec::new();
    for j in cj - reach..=cj + reach {
        for i in ci - reach..=ci + reach {
            let d = centre_of(i, j).distance(p.xz());
            if d < RADIUS + CHUNK * 0.75 && !field.loaded.contains_key(&(i, j)) {
                wanted.push((d, i, j));
            }
        }
    }
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    for &(_, i, j) in wanted.iter().take(4) {
        let e = match build_chunk(&field.clumps, &terrain, i, j) {
            Some((mesh, centre)) => commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(field.mat.clone()), Transform::from_translation(centre), NotShadowCaster)).id(),
            None => commands.spawn(Transform::default()).id(),
        };
        field.loaded.insert((i, j), e);
    }
}

fn build_chunk(clumps: &[Mesh], terrain: &Terrain, i: i32, j: i32) -> Option<(Mesh, Vec3)> {
    if clumps.is_empty() {
        return None;
    }
    let mut rng = StdRng::seed_from_u64(((i as i64 & 0xffff) << 16 | (j as i64 & 0xffff)) as u64 ^ 0x9e37_79b9);
    let (x0, z0) = (i as f32 * CHUNK, j as f32 * CHUNK);
    let (cx, cz) = (x0 + CHUNK * 0.5, z0 + CHUNK * 0.5);
    let centre = Vec3::new(cx, terrain.height(cx, cz), cz);
    let mut merged: Option<Mesh> = None;
    let on_a_path = |x: f32, z: f32| crate::street::track_dist(x, z).min(crate::village::path_dist(x, z));
    // Only chunks a path runs through need the extra tries for its verges.
    let verges = if on_a_path(cx, cz) < CHUNK { VERGE_CLUMPS } else { 0 };
    for k in 0..CLUMPS_PER_CHUNK + verges {
        let x = x0 + rng.random_range(0.0..CHUNK);
        let z = z0 + rng.random_range(0.0..CHUNK);
        // Thick in clearings and where a path lets the light in, sparse under the trees, none on
        // the beach.
        let verge = k >= CLUMPS_PER_CHUNK;
        if verge && !(1.7..3.4).contains(&on_a_path(x, z)) {
            continue;
        }
        let f = terrain.forest(x, z);
        if (!verge && rng.random::<f32>() < f * 1.15) || !ok_spot(terrain, x, z, 0.75) || Vec2::new(x, z).distance(LAKE) < 30.0 {
            continue;
        }
        let t = Transform::from_xyz(x - centre.x, terrain.height(x, z) - 0.03 - centre.y, z - centre.z)
            .with_rotation(Quat::from_rotation_y(rng.random_range(0.0..6.28)))
            .with_scale(Vec3::splat(rng.random_range(2.2..3.8)));
        let clump = clumps[rng.random_range(0..clumps.len())].clone().transformed_by(t);
        match merged.as_mut() {
            Some(m) => {
                let _ = m.merge(&clump);
            }
            None => merged = Some(clump),
        }
    }
    // The CPU copy is not needed once the GPU has it.
    merged.map(|mut m| {
        m.asset_usage = RenderAssetUsages::RENDER_WORLD;
        (m, centre)
    })
}
