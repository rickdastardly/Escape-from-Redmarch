//! Terrain material: eight scanned ground layers (Poly Haven, CC0) blended per pixel by
//! `shaders/terrain.wesl`, with the dirt tracks and lanes drawn in from a map of where they run.
//! Wide-area weights ride in the terrain mesh's vertex colours.
//!
//! The layers are packed into three KTX2 texture arrays by `tools/tex_pipeline ground`, which
//! also lists them. They ship with the game in `assets/textures/ground`.

use crate::{
    surface::SurfaceKit,
    terrain::{HALF, smoothstep},
};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
    shader::ShaderRef,
};

pub type TerrainMaterial = ExtendedMaterial<StandardMaterial, TerrainLayers>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct TerrainLayers {
    /// Colour, with height in alpha.
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    pub colour: Handle<Image>,
    #[texture(102, dimension = "2d_array")]
    pub normal: Handle<Image>,
    /// Occlusion and roughness.
    #[texture(103, dimension = "2d_array")]
    pub surface: Handle<Image>,
    #[texture(104, filterable = false)]
    pub paths: Handle<Image>,
    /// x: metres from the middle of the map to its edge.
    #[uniform(105)]
    pub map: Vec4,
}

impl MaterialExtension for TerrainLayers {
    fn fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/terrain.wesl".into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/terrain.wesl".into()
    }
}

pub struct TerrainMaterialPlugin;

impl Plugin for TerrainMaterialPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/terrain.wesl");
        app.add_plugins(MaterialPlugin::<TerrainMaterial>::default());
    }
}

pub fn terrain_material(surfaces: &mut SurfaceKit, images: &mut Assets<Image>) -> TerrainMaterial {
    ExtendedMaterial {
        base: StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.15, ..default() },
        extension: TerrainLayers {
            colour: surfaces.tiling("textures/ground/colour.ktx2", true),
            normal: surfaces.tiling("textures/ground/normal.ktx2", false),
            surface: surfaces.tiling("textures/ground/surface.ktx2", false),
            paths: images.add(path_map(&paths())),
            map: Vec4::new(HALF, 0.0, 0.0, 0.0),
        },
    }
}

/// A path's middle line. It starts as a stony village lane for the first `lane` metres, then turns
/// to dirt.
struct Path {
    points: Vec<Vec2>,
    lane: f32,
}

impl Path {
    /// 1 on the lane, 0 on the dirt track, changing over a few metres.
    fn stony(&self, along: f32) -> f32 {
        if self.lane == 0.0 { 0.0 } else { 1.0 - smoothstep(self.lane - 7.0, self.lane + 5.0, along) }
    }
}

fn paths() -> Vec<Path> {
    let mut all = vec![Path { points: rounded(&crate::street::TRACK), lane: 0.0 }];
    for v in crate::village::VILLAGES.iter() {
        // One path from the far end of the lane out along the track, so the ruts run on.
        let mut points = v.lane.clone();
        if v.track[0].distance(points[0]) < v.track[0].distance(points[points.len() - 1]) {
            points.reverse();
        }
        let lane = points.windows(2).map(|s| s[0].distance(s[1])).sum();
        let joined = v.track[0].distance(points[points.len() - 1]) < 0.5;
        points.extend(v.track.iter().skip(joined as usize));
        all.push(Path { points: rounded(&points), lane });
    }
    all
}

/// Take the corners off a line by cutting each one three times over (Chaikin).
fn rounded(line: &[Vec2]) -> Vec<Vec2> {
    let mut l = line.to_vec();
    for _ in 0..3 {
        let mut next = vec![l[0]];
        for s in l.windows(2) {
            // Long stretches only bend near their ends.
            let cut = 0.25f32.min(4.0 / s[0].distance(s[1]).max(0.01));
            next.extend([s[0].lerp(s[1], cut), s[1].lerp(s[0], cut)]);
        }
        next.push(l[l.len() - 1]);
        l = next;
    }
    l
}

const MAP: usize = 1024;
/// How far from a path the map knows about it, in metres.
const REACH: f32 = 7.0;

/// For each spot on the map: metres right of the nearest path (negative is left), metres along it,
/// and its direction, whose length is 1 for dirt up to 2 for stony.
fn path_map(paths: &[Path]) -> Image {
    let metres = HALF * 2.0 / MAP as f32;
    let mut texels = vec![[99.0f32, 0.0, 1.0, 0.0]; MAP * MAP];
    let mut start = 0.0;
    for path in paths {
        let mut walked = 0.0;
        for s in path.points.windows(2) {
            let (a, b) = (s[0], s[1]);
            let length = a.distance(b);
            if length < 1e-3 {
                continue;
            }
            let dir = (b - a) / length;
            let texel = |v: f32| ((v + HALF) / metres).clamp(0.0, MAP as f32 - 1.0) as usize;
            let (lo, hi) = (a.min(b) - REACH, a.max(b) + REACH);
            for y in texel(lo.y)..=texel(hi.y) {
                for x in texel(lo.x)..=texel(hi.x) {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * metres - HALF;
                    let along = (q - a).dot(dir);
                    let d = q.distance(a + dir * along.clamp(0.0, length));
                    let t = &mut texels[y * MAP + x];
                    if d < REACH && d < t[0].abs() {
                        let side = if (q - a).dot(Vec2::new(-dir.y, dir.x)) < 0.0 { -1.0 } else { 1.0 };
                        let along = walked + along.clamp(0.0, length);
                        let v = dir * (1.0 + path.stony(along));
                        *t = [d * side, start + along, v.x, v.y];
                    }
                }
            }
            walked += length;
        }
        // Keep one path's distances clear of the next one's.
        start += walked + 50.0;
    }
    let bytes = texels.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    Image::new(Extent3d { width: MAP as u32, height: MAP as u32, depth_or_array_layers: 1 }, TextureDimension::D2, bytes, TextureFormat::Rgba32Float, RenderAssetUsages::RENDER_WORLD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_map_knows_both_sides_and_the_way_along() {
        let img = path_map(&[Path { points: vec![Vec2::new(-50.0, 10.0), Vec2::new(50.0, 10.0)], lane: 80.0 }]);
        let at = |x: f32, z: f32| {
            let i = |v: f32| ((v + HALF) / (HALF * 2.0) * MAP as f32) as usize;
            let k = (i(z) * MAP + i(x)) * 16;
            let d = img.data.as_ref().unwrap();
            [0, 4, 8, 12].map(|o| f32::from_le_bytes(d[k + o..k + o + 4].try_into().unwrap()))
        };
        // Facing east, south (+z) is on the right.
        let (south, north) = (at(0.0, 12.0), at(0.0, 8.0));
        assert!((south[0] - 2.0).abs() < 0.3 && (north[0] + 2.0).abs() < 0.3, "{south:?} {north:?}");
        assert!((south[1] - 50.0).abs() < 0.4);
        assert_eq!([south[2], south[3]], [2.0, 0.0]);
        // Past the end of the lane it's a dirt track.
        assert_eq!(at(45.0, 11.0)[2], 1.0);
        assert_eq!(at(0.0, 40.0)[0], 99.0);
    }

    #[test]
    fn rounding_a_corner_stays_close_to_the_line() {
        let line = [Vec2::ZERO, Vec2::new(30.0, 0.0), Vec2::new(55.0, 12.0)];
        for p in rounded(&line) {
            let near = line.windows(2).map(|s| {
                let t = ((p - s[0]).dot(s[1] - s[0]) / s[0].distance_squared(s[1])).clamp(0.0, 1.0);
                p.distance(s[0].lerp(s[1], t))
            });
            assert!(near.fold(f32::MAX, f32::min) < 1.2);
        }
    }

    /// The track and lanes are where everything else (trees, cottages, the mini map) thinks.
    #[test]
    fn every_path_is_drawn_where_the_world_says() {
        for p in paths() {
            for q in &p.points {
                let d = crate::street::track_dist(q.x, q.y).min(crate::village::path_dist(q.x, q.y));
                assert!(d < 1.2, "{q:?} is {d} m off");
            }
        }
    }
}
