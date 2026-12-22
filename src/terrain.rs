//! Heightfield terrain with a lake, raised edges and a detail-textured PBR ground material.

use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use noise::{Fbm, MultiFractal, NoiseFn, Perlin};

pub const HALF: f32 = 200.0;
const STEP: f32 = 2.0;
pub const LAKE: Vec2 = Vec2::new(62.0, -48.0);
const LAKE_R: f32 = 30.0;
/// How far the water surface reaches from the lake's centre.
const WATER_R: f32 = LAKE_R * 1.4;

#[derive(Resource, Clone)]
pub struct Terrain {
    pub n: usize,
    pub heights: Vec<f32>,
    pub water: f32,
    /// Ground level of the high street (see street.rs), flattened at generation.
    pub street_y: f32,
    /// Ground level of each village's shelf, in `village::VILLAGES` order.
    pub village_ys: Vec<f32>,
    forest: Fbm<Perlin>,
}

/// The one map: everything is placed on this ground.
pub const SEED: u32 = 1987;

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Terrain {
    pub fn generate(seed: u32) -> Self {
        let base = Fbm::<Perlin>::new(seed).set_octaves(5).set_frequency(0.0055);
        let detail = Fbm::<Perlin>::new(seed + 1).set_octaves(3).set_frequency(0.03);
        let forest = Fbm::<Perlin>::new(seed + 2).set_octaves(3).set_frequency(0.012);
        let n = (HALF * 2.0 / STEP) as usize + 1;
        let mut heights = vec![0.0; n * n];
        // The high street sits on a level shelf at the average height of the ground under it.
        let raw = |x: f32, z: f32| base.get([x as f64, z as f64]) as f32 * 16.0 + detail.get([x as f64, z as f64]) as f32 * 2.2;
        let mut street_y = 0.0;
        let mut samples = 0.0;
        let (sx, sz) = (crate::street::X1 - crate::street::X0, crate::street::Z1 - crate::street::Z0);
        for a in 0..12 {
            for b in 0..5 {
                street_y += raw(crate::street::X0 + sx * (a as f32 + 0.5) / 12.0, crate::street::Z0 + sz * (b as f32 + 0.5) / 5.0);
                samples += 1.0;
            }
        }
        let street_y = street_y / samples;
        // Each village's shelf: the average of the ground across it.
        let village_ys: Vec<f32> = crate::village::VILLAGES
            .iter()
            .map(|v| {
                let (mut sum, mut k) = (0.0, 0.0);
                let reach = (v.r / 4.5).ceil() as i32;
                for a in -reach..=reach {
                    for b in -reach..=reach {
                        let q = v.centre + Vec2::new(a as f32, b as f32) * 4.5;
                        if q.distance(v.centre) <= v.r - 3.0 {
                            sum += raw(q.x, q.y);
                            k += 1.0;
                        }
                    }
                }
                sum / k
            })
            .collect();
        for j in 0..n {
            for i in 0..n {
                let x = -HALF + i as f32 * STEP;
                let z = -HALF + j as f32 * STEP;
                let mut h = base.get([x as f64, z as f64]) as f32 * 16.0 + detail.get([x as f64, z as f64]) as f32 * 2.2;
                let edge = smoothstep(140.0, 196.0, x.abs().max(z.abs()));
                h += edge * edge * 38.0;
                // Keep the spawn clearing gentle.
                let spawn = 1.0 - smoothstep(10.0, 34.0, Vec2::new(x, z).length());
                h = h * (1.0 - spawn * 0.7) + spawn * 0.7 * 1.5;
                let ld = Vec2::new(x, z).distance(LAKE) / LAKE_R;
                h -= 8.0 * (1.0 - smoothstep(0.55, 1.5, ld));
                let s = crate::street::flatten_weight(x, z);
                h = h * (1.0 - s) + street_y * s;
                for (v, vy) in crate::village::VILLAGES.iter().zip(&village_ys) {
                    let w = v.weight(x, z);
                    h = h * (1.0 - w) + vy * w;
                }
                heights[j * n + i] = h;
            }
        }
        let mut t = Terrain { n, heights, water: 0.0, street_y, village_ys, forest };
        // Water sits just below the lowest point of the shoreline so the lake never spills.
        let mut rim = f32::MAX;
        for k in 0..64 {
            let a = k as f32 / 64.0 * std::f32::consts::TAU;
            rim = rim.min(t.height(LAKE.x + a.cos() * LAKE_R * 1.15, LAKE.y + a.sin() * LAKE_R * 1.15));
        }
        t.water = (rim - 0.6).min(t.height(LAKE.x, LAKE.y) + 4.0);
        t
    }

    /// Water surface height at (x, z), or far below the world away from the lake. The water
    /// plane only covers the lake basin, so low ground elsewhere (like the spawn clearing) is dry.
    /// Level ground at height 0, for tests.
    #[cfg(test)]
    pub fn flat() -> Self {
        let mut t = Self::generate(1);
        t.heights.fill(0.0);
        t.water = -50.0;
        t
    }

    pub fn water_at(&self, x: f32, z: f32) -> f32 {
        if Vec2::new(x, z).distance(LAKE) < WATER_R { self.water } else { f32::MIN / 2.0 }
    }

    pub fn height(&self, x: f32, z: f32) -> f32 {
        let fx = ((x + HALF) / STEP).clamp(0.0, (self.n - 1) as f32 - 0.001);
        let fz = ((z + HALF) / STEP).clamp(0.0, (self.n - 1) as f32 - 0.001);
        let (i, j) = (fx as usize, fz as usize);
        let (tx, tz) = (fx - i as f32, fz - j as f32);
        let h = |i: usize, j: usize| self.heights[j * self.n + i];
        let a = h(i, j) * (1.0 - tx) + h(i + 1, j) * tx;
        let b = h(i, j + 1) * (1.0 - tx) + h(i + 1, j + 1) * tx;
        a * (1.0 - tz) + b * tz
    }

    pub fn normal(&self, x: f32, z: f32) -> Vec3 {
        let e = 1.0;
        Vec3::new(self.height(x - e, z) - self.height(x + e, z), 2.0 * e, self.height(x, z - e) - self.height(x, z + e)).normalize()
    }

    /// 0 = open meadow, 1 = dense forest.
    pub fn forest(&self, x: f32, z: f32) -> f32 {
        let v = self.forest.get([x as f64, z as f64]) as f32;
        smoothstep(-0.15, 0.35, v)
    }

    pub fn in_play_area(&self, x: f32, z: f32) -> bool {
        x.abs() < HALF - 12.0 && z.abs() < HALF - 12.0
    }

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Vec3)> {
        let mut t = 0.0;
        let mut prev = t;
        let step = 0.5;
        while t < max {
            let p = o + d * t;
            if p.y < self.height(p.x, p.z) {
                // Refine between prev and t.
                let (mut a, mut b) = (prev, t);
                for _ in 0..10 {
                    let m = (a + b) * 0.5;
                    let q = o + d * m;
                    if q.y < self.height(q.x, q.z) { b = m } else { a = m }
                }
                let q = o + d * b;
                return Some((b, self.normal(q.x, q.z)));
            }
            prev = t;
            t += step * (1.0 + t * 0.02);
        }
        None
    }
}

#[derive(Component)]
pub struct Water;

pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::terrain_mat::TerrainMaterialPlugin).insert_resource(Terrain::generate(SEED)).add_systems(Startup, spawn_terrain);
    }
}

fn spawn_terrain(
    mut commands: Commands,
    terrain: Res<Terrain>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut tmats: ResMut<Assets<crate::terrain_mat::TerrainMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut surfaces: crate::surface::SurfaceKit,
) {
    let n = terrain.n;
    let mut pos = Vec::with_capacity(n * n);
    let mut nrm = Vec::with_capacity(n * n);
    let mut uv = Vec::with_capacity(n * n);
    let mut col = Vec::with_capacity(n * n);
    let patch = Fbm::<Perlin>::new(77).set_octaves(4).set_frequency(0.05);
    // Vertex colours carry layer weights for the terrain shader: r meadow, g woodland litter,
    // b rock, a bare earth (see terrain_mat.rs).
    let mix = |a: [f32; 4], b: [f32; 4], t: f32| [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * t);
    let (grass_w, needles_w, rock_w, mud_w) = ([1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]);
    for j in 0..n {
        for i in 0..n {
            let x = -HALF + i as f32 * STEP;
            let z = -HALF + j as f32 * STEP;
            let y = terrain.heights[j * n + i];
            let nn = terrain.normal(x, z);
            pos.push([x, y, z]);
            nrm.push(nn.to_array());
            uv.push([x / 3.0, z / 3.0]);
            let p = patch.get([x as f64, z as f64]) as f32;
            // Grass in the open, forest floor only well under the trees.
            let mut c = mix(grass_w, needles_w, smoothstep(0.35, 0.9, terrain.forest(x, z) + p * 0.2));
            c = mix(c, mud_w, smoothstep(0.55, 0.85, p) * 0.4);
            c = mix(c, rock_w, smoothstep(0.86, 0.72, nn.y));
            // Mud on the lake shore. (Low ground elsewhere is just low.)
            let shore = 1.0 - smoothstep(WATER_R, WATER_R + 12.0, LAKE.distance(Vec2::new(x, z)));
            c = mix(c, mud_w, (1.0 - smoothstep(terrain.water + 0.2, terrain.water + 1.8, y)) * shore);
            // Trampled ground round the street, and worn ground by the cottages. (The shader draws
            // the tracks and lanes.)
            c = mix(c, mud_w, crate::street::flatten_weight(x, z) * 0.62);
            c = mix(c, mud_w, crate::village::flatten_weight(x, z) * 0.38);
            col.push(c);
        }
    }
    let mut idx = Vec::with_capacity((n - 1) * (n - 1) * 6);
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let a = (j * n + i) as u32;
            let b = a + 1;
            let c = a + n as u32;
            let d = c + 1;
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx));
    let _ = mesh.generate_tangents();
    let mesh = meshes.add(mesh);
    commands.spawn((
        Name::new("Terrain"),
        Mesh3d(mesh.clone()),
        MeshMaterial3d(tmats.add(crate::terrain_mat::terrain_material(&mut surfaces, &mut images))),
        Transform::default(),
    ));
    // Solari only ray traces StandardMaterial, so the ray tracer gets a hidden twin of the
    // ground with the single forest-floor texture (rtx.rs tags it like any other mesh).
    if cfg!(feature = "rtx") {
        let ground = crate::textures::detail_material(&crate::textures::FOREST_GROUND, &mut images, 0.6);
        commands.spawn((Name::new("Terrain (ray tracing)"), Mesh3d(mesh), MeshMaterial3d(mats.add(ground)), Transform::default(), Visibility::Hidden));
    }

    commands.spawn((
        Name::new("Lake"),
        Water,
        // A disc just past the shoreline. (It used to be a square whose corner reached the low
        // ground by the shelter and showed up there as a stray patch of water.)
        Mesh3d(meshes.add(Circle::new(WATER_R).mesh().resolution(96))),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color: Color::srgba(0.03, 0.05, 0.045, 0.88),
            perceptual_roughness: 0.04,
            reflectance: 0.6,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })),
        Transform::from_xyz(LAKE.x, terrain.water, LAKE.y).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        NotShadowCaster,
    ));
}
