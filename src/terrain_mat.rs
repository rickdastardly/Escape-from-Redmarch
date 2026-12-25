//! Terrain material: eight scanned ground layers (Poly Haven, CC0) blended per pixel by
//! `shaders/terrain.wesl`, with the dirt tracks and lanes drawn in from a map of where they run.
//! Wide-area weights ride in the terrain mesh's vertex colours.
//!
//! The layers are packed into three KTX2 texture arrays by `tools/tex_pipeline ground`, which
//! also lists them. They ship with the game in `assets/textures/ground`.

use crate::{
    surface::SurfaceKit,
    region::{Build, MIDDLE, REGION, Way},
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
    /// Where the tracks and roads run: closely in the middle of the map, and all over it.
    #[texture(104, filterable = false)]
    pub paths: Handle<Image>,
    /// x: metres from the middle of the map to its edge. y: how far out `paths` goes.
    #[uniform(105)]
    pub map: Vec4,
    #[texture(106, sample_type = "u_int")]
    pub roads: Handle<Image>,
    /// Tarmac: colour, normal, and occlusion and roughness.
    #[texture(107)]
    pub tar: Handle<Image>,
    #[texture(108)]
    pub tar_normal: Handle<Image>,
    #[texture(109)]
    pub tar_surface: Handle<Image>,
    /// Whereabouts in `roads` each part of the map is (see `Sheet`).
    #[texture(110, sample_type = "u_int")]
    pub road_pages: Handle<Image>,
}

impl MaterialExtension for TerrainLayers {
    fn fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/terrain.wesl".into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/terrain.wesl".into()
    }
}

/// The lakes. Everything about them is in the shader.
pub type WaterMaterial = ExtendedMaterial<StandardMaterial, Ripples>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Ripples {}

impl MaterialExtension for Ripples {
    fn fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/water.wesl".into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/water.wesl".into()
    }
}

pub struct TerrainMaterialPlugin;

impl Plugin for TerrainMaterialPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/terrain.wesl");
        embedded_asset!(app, "shaders/water.wesl");
        app.add_plugins((MaterialPlugin::<TerrainMaterial>::default(), MaterialPlugin::<WaterMaterial>::default()));
    }
}

pub fn terrain_material(surfaces: &mut SurfaceKit, images: &mut Assets<Image>) -> TerrainMaterial {
    let (roads, road_pages) = road_images(&path_map(&paths(), HALF, ROADS, true));
    ExtendedMaterial {
        base: StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.15, ..default() },
        extension: TerrainLayers {
            colour: surfaces.tiling("textures/ground/colour.ktx2", true),
            normal: surfaces.tiling("textures/ground/normal.ktx2", false),
            surface: surfaces.tiling("textures/ground/surface.ktx2", false),
            paths: images.add(path_image(&path_map(&paths(), MIDDLE, 1024, false).texels)),
            roads: images.add(roads),
            road_pages: images.add(road_pages),
            map: Vec4::new(HALF, MIDDLE, 0.0, 0.0),
            tar: surfaces.tiling("textures/pbr/Road015C/albedo.ktx2", true),
            tar_normal: surfaces.tiling("textures/pbr/Road015C/normal.ktx2", false),
            tar_surface: surfaces.tiling("textures/pbr/Road015C/orm.ktx2", false),
        },
    }
}

/// A path's middle line. It starts as a stony village lane for the first `lane` metres, then turns
/// to dirt. Or it's tarmac all the way.
struct Path {
    points: Vec<Vec2>,
    lane: f32,
    tarmac: Option<Tar>,
}

#[derive(Clone, Copy)]
enum Tar {
    /// Out in the country, its edges broken.
    Road = 2,
    /// Between kerbs, with a line down the middle and without.
    Street = 3,
    Plain = 4,
}

impl Path {
    /// 1 on the lane, 0 on the dirt track, changing over a few metres. 2 and up on tarmac, and
    /// half way from a main street to a plain one where there's a crossing: just short of each end.
    fn stony(&self, along: f32, long: f32) -> f32 {
        let end = along.min(long - along);
        if let Some(t) = self.tarmac { t as u8 as f32 + if matches!(t, Tar::Street) && (1.2..4.2).contains(&end) { 0.5 } else { 0.0 } } else if self.lane == 0.0 { 0.0 } else { 1.0 - smoothstep(self.lane - 7.0, self.lane + 5.0, along) }
    }
}

fn paths() -> Vec<Path> {
    let mut all = vec![Path { points: rounded(&crate::street::TRACK), lane: 0.0, tarmac: None }];
    for v in crate::village::VILLAGES.iter() {
        // One path from the far end of the lane out along the track, so the ruts run on.
        let mut points = v.lane.clone();
        if v.track[0].distance(points[0]) < v.track[0].distance(points[points.len() - 1]) {
            points.reverse();
        }
        let lane = points.windows(2).map(|s| s[0].distance(s[1])).sum();
        let joined = v.track[0].distance(points[points.len() - 1]) < 0.5;
        points.extend(v.track.iter().skip(joined as usize));
        all.push(Path { points: rounded(&points), lane, tarmac: None });
    }
    // Beyond the middle: a lane and the track out of it run on from each other there, too.
    for r in &REGION.roads {
        let long = if r.way == Way::Lane { f32::MAX } else { 0.0 };
        all.push(Path { points: r.points.clone(), lane: long, tarmac: (r.way == Way::Tarmac).then_some(Tar::Road) });
    }
    // The streets of the towns, and where they meet.
    for s in &REGION.sites {
        match s.build {
            Build::Street { len, busy } => {
                let ends = [-0.5, 0.5].map(|e| s.spot(Vec2::new(e * len, 0.0)));
                all.push(Path { points: ends.to_vec(), lane: 0.0, tarmac: Some(if busy { Tar::Street } else { Tar::Plain }) });
            }
            Build::Circus { ref spokes, r } => {
                for a in spokes {
                    all.push(Path { points: vec![s.at, s.spot(Vec2::from_angle(*a) * r)], lane: 0.0, tarmac: Some(Tar::Plain) });
                }
            }
            Build::Junction { .. } => {
                let out = crate::street::ROAD_HALF + crate::street::WALK;
                for d in [Vec2::X, Vec2::Y] {
                    all.push(Path { points: vec![s.spot(-d * out), s.spot(d * out)], lane: 0.0, tarmac: Some(Tar::Plain) });
                }
            }
            _ => {}
        }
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

/// How far from a path the map knows about it, in metres.
const REACH: f32 = 9.0;

/// How many pixels wide the map of all the roads is: one to every two metres.
const ROADS: usize = HALF as usize;
/// Most of the country has no road in it, so the map of them all is kept in pages this many pixels
/// wide, and only the ones with something on them.
const PAGE: usize = 64;

/// A map of the paths, all in one piece or in pages.
struct Sheet {
    size: usize,
    /// For each page of the map, which one it is in `texels`, counting from 1.
    pages: Option<Vec<u32>>,
    texels: Vec<[f32; 4]>,
}

const BARE: [f32; 4] = [99.0, 0.0, 1.0, 0.0];

impl Sheet {
    fn page(&self, x: usize, y: usize) -> usize {
        y / PAGE * (self.size / PAGE) + x / PAGE
    }

    fn at(&self, x: usize, y: usize) -> [f32; 4] {
        match &self.pages {
            None => self.texels[y * self.size + x],
            Some(p) => match p[self.page(x, y)] {
                0 => BARE,
                n => self.texels[(n as usize - 1) * PAGE * PAGE + y % PAGE * PAGE + x % PAGE],
            },
        }
    }

    fn put(&mut self, x: usize, y: usize, to: [f32; 4]) {
        let k = self.page(x, y);
        let i = match &mut self.pages {
            None => y * self.size + x,
            Some(p) => {
                if p[k] == 0 {
                    self.texels.resize(self.texels.len() + PAGE * PAGE, BARE);
                    p[k] = (self.texels.len() / PAGE / PAGE) as u32;
                }
                (p[k] as usize - 1) * PAGE * PAGE + y % PAGE * PAGE + x % PAGE
            }
        };
        self.texels[i] = to;
    }
}

/// For each spot on the map: metres right of the nearest path (negative is left), metres along it,
/// and its direction, whose length is 1 for dirt up to 2 for stony, and 3 for tarmac. The map is
/// `size` pixels wide and goes `half` metres out from the middle.
fn path_map(paths: &[Path], half: f32, size: usize, paged: bool) -> Sheet {
    let metres = half * 2.0 / size as f32;
    let mut sheet = if paged { Sheet { size, pages: Some(vec![0; (size / PAGE).pow(2)]), texels: Vec::new() } } else { Sheet { size, pages: None, texels: vec![BARE; size * size] } };
    let mut start = 0.0;
    for (nth, path) in paths.iter().enumerate() {
        let mut walked = 0.0;
        let long: f32 = path.points.windows(2).map(|s| s[0].distance(s[1])).sum();
        // A dirt track that just stops thins out over its last few metres.
        let stops = [path.points[0], path.points[path.points.len() - 1]].map(|end| {
            let near = |p: &Path| p.points.windows(2).any(|s| {
                let d = s[1] - s[0];
                end.distance(s[0] + d * ((end - s[0]).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0)) < 3.0
            });
            path.tarmac.is_none() && !paths.iter().enumerate().any(|(i, p)| i != nth && near(p))
        });
        for s in path.points.windows(2) {
            let (a, b) = (s[0], s[1]);
            let length = a.distance(b);
            if length < 1e-3 {
                continue;
            }
            let dir = (b - a) / length;
            let texel = |v: f32| ((v + half) / metres).clamp(0.0, size as f32 - 1.0) as usize;
            let (lo, hi) = (a.min(b) - REACH, a.max(b) + REACH);
            if lo.max_element() > half || hi.min_element() < -half {
                walked += length;
                continue;
            }
            for y in texel(lo.y)..=texel(hi.y) {
                for x in texel(lo.x)..=texel(hi.x) {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * metres - half;
                    let along = (q - a).dot(dir);
                    // Past an end like that it runs straight on, out of sight, for the shader to
                    // measure from.
                    let (first, last) = (stops[0] && walked == 0.0, stops[1] && walked + length > long - 0.01);
                    let along = along.clamp(if first { -3.0 } else { 0.0 }, if last { length + 3.0 } else { length });
                    let d = q.distance(a + dir * along);
                    if d < REACH && d < sheet.at(x, y)[0].abs() {
                        let side = if (q - a).dot(Vec2::new(-dir.y, dir.x)) < 0.0 { -1.0 } else { 1.0 };
                        let along = walked + along;
                        let left = [if stops[0] { along } else { 9.0 }, if stops[1] { long - along } else { 9.0 }];
                        let v = dir * ((1.0 + path.stony(along, long)) * (left[0].min(left[1]) / 7.0).clamp(0.1, 1.0));
                        sheet.put(x, y, [d * side, start + along, v.x, v.y]);
                    }
                }
            }
            walked += length;
        }
        // Keep one path's distances clear of the next one's.
        start += walked + 50.0;
    }
    sheet
}

fn square(bytes: Vec<u8>, count: usize, format: TextureFormat) -> Image {
    let size = count.isqrt() as u32;
    Image::new(Extent3d { width: size, height: size, depth_or_array_layers: 1 }, TextureDimension::D2, bytes, format, RenderAssetUsages::RENDER_WORLD)
}

fn path_image(texels: &[[f32; 4]]) -> Image {
    square(texels.iter().flatten().flat_map(|v| v.to_le_bytes()).collect(), texels.len(), TextureFormat::Rgba32Float)
}

/// The same in half the room, for the map of everywhere: how far along as it is, then how far to
/// the side in centimetres (11 bits), which way it goes (12 bits) and what it's made of (9 bits).
/// Then where each page of it is, counting from 1 along the rows of them.
fn road_images(s: &Sheet) -> (Image, Image) {
    let pages = s.pages.as_ref().unwrap();
    let many = s.texels.len() / PAGE / PAGE;
    let wide = many.isqrt() + 1;
    let mut px = vec![pack(BARE); (wide * PAGE).pow(2)];
    for (i, t) in s.texels.iter().enumerate() {
        let (page, x, y) = (i / PAGE / PAGE, i % PAGE, i / PAGE % PAGE);
        px[(page / wide * PAGE + y) * wide * PAGE + page % wide * PAGE + x] = pack(*t);
    }
    (
        square(px.iter().flatten().flat_map(|v| v.to_le_bytes()).collect(), px.len(), TextureFormat::Rg32Uint),
        square(pages.iter().flat_map(|v| v.to_le_bytes()).collect(), pages.len(), TextureFormat::R32Uint),
    )
}

/// What the side reads when there's no road.
const NOWHERE: u32 = 2047;

fn pack(t: [f32; 4]) -> [u32; 2] {
    let v = Vec2::new(t[2], t[3]);
    let side = if t[0].abs() > 10.0 { NOWHERE } else { ((t[0] + 10.0) * 100.0).round() as u32 };
    let turn = ((v.to_angle() / std::f32::consts::TAU + 0.5) * 4096.0).round() as u32 % 4096;
    [t[1].to_bits(), side | turn << 11 | ((v.length() * 100.0).round() as u32).min(511) << 23]
}

/// As the shader reads it back.
#[cfg(test)]
fn unpack(p: [u32; 2]) -> [f32; 4] {
    let side = p[1] & 2047;
    let turn = ((p[1] >> 11 & 4095) as f32 / 4096.0 - 0.5) * std::f32::consts::TAU;
    let v = Vec2::from_angle(turn) * ((p[1] >> 23) as f32 / 100.0);
    [if side == NOWHERE { 99.0 } else { side as f32 / 100.0 - 10.0 }, f32::from_bits(p[0]), v.x, v.y]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_map_knows_both_sides_and_the_way_along() {
        let map = path_map(&[Path { points: vec![Vec2::new(-50.0, 10.0), Vec2::new(50.0, 10.0)], lane: 80.0, tarmac: None }], 200.0, 1024, false);
        let at = |x: f32, z: f32| {
            let i = |v: f32| ((v + 200.0) / 400.0 * 1024.0) as usize;
            map.at(i(x), i(z))
        };
        // Facing east, south (+z) is on the right.
        let (south, north) = (at(0.0, 12.0), at(0.0, 8.0));
        assert!((south[0] - 2.0).abs() < 0.3 && (north[0] + 2.0).abs() < 0.3, "{south:?} {north:?}");
        assert!((south[1] - 50.0).abs() < 0.4);
        assert_eq!([south[2], south[3]], [2.0, 0.0]);
        // Past the end of the lane it's a dirt track, which gives out.
        assert_eq!(at(39.0, 11.0)[2], 1.0);
        assert!(at(49.5, 11.0)[2] < 0.2);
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

    /// The shader's own sums (`path_in`), done here: along every road it has to find the middle.
    #[test]
    fn the_shader_finds_the_middle_of_every_road() {
        let (all, size) = (paths(), ROADS);
        let data = path_map(&all, HALF, size, true);
        println!("{} pages of roads", data.texels.len() / PAGE / PAGE);
        let texel = |x: i32, y: i32| unpack(pack(data.at(x as usize, y as usize)));
        let metres = HALF * 2.0 / size as f32;
        let at = |p: Vec2| {
            let g = (p + HALF) / metres - 0.5;
            let (r, i) = (g.round(), g.floor());
            let near = texel(r.x as i32, r.y as i32);
            let dir = Vec2::new(near[2], near[3]).normalize();
            let reference = near[1] + (p - ((r + 0.5) * metres - HALF)).dot(dir);
            let (mut total, mut across) = (0.0, 0.0);
            for k in 0..4 {
                let c = Vec2::new((k & 1) as f32, (k >> 1) as f32);
                let t = texel((i + c).x as i32, (i + c).y as i32);
                let d = Vec2::new(t[2], t[3]).normalize();
                let off = p - ((i + c + 0.5) * metres - HALF);
                if (t[1] + off.dot(d) - reference).abs() <= 1.0 {
                    let w = (1.0 - (g - i - c).x.abs()) * (1.0 - (g - i - c).y.abs()) + 1e-5;
                    total += w;
                    across += w * (t[0] + off.dot(Vec2::new(-d.y, d.x)));
                }
            }
            across / total
        };
        let mut worst: Vec<(f32, Vec2)> = Vec::new();
        for p in &all {
            for s in p.points.windows(2) {
                for t in [0.1f32, 0.35, 0.6, 0.85] {
                    let q = s[0].lerp(s[1], t);
                    worst.push((at(q).abs(), q));
                }
            }
        }
        worst.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("{} spots, {} over half a metre: {:?}", worst.len(), worst.iter().filter(|w| w.0 > 0.5).count(), &worst[..12]);
        let r = Vec2::new(1465.5, 843.0);
        println!("{} {:?}", at(r), all.iter().filter_map(|p| p.points.windows(2).map(|s| (s[0].distance(r) + s[1].distance(r) - s[0].distance(s[1]), s[0], s[1])).min_by(|a, b| a.0.total_cmp(&b.0))).min_by(|a, b| a.0.total_cmp(&b.0)));
    }

    /// The track and lanes are where everything else (trees, cottages, the mini map) thinks.
    #[test]
    fn every_path_is_drawn_where_the_world_says() {
        for p in paths() {
            for q in &p.points {
                let d = crate::street::track_dist(q.x, q.y).min(crate::village::path_dist(q.x, q.y)).min(REGION.road_dist(*q).max(0.0));
                let on_street = REGION.sites_near(*q).any(|s| matches!(s.build, Build::Street { .. } | Build::Junction { .. } | Build::Circus { .. }) && s.round().0.distance(*q) < s.round().1);
                assert!(d < 1.2 || on_street, "{q:?} is {d} m off");
            }
        }
    }
}
