//! Photoreal town surfaces: 4K scanned materials with relief, and wear that never repeats.
//!
//! * [`pbr_material`] loads one of the 4K sets in `assets/textures/pbr` (see `tools/tex_pipeline`)
//!   into a `StandardMaterial`: colour, normals, roughness and metal, occlusion, and a depth map
//!   for relief parallax, so brick joints and cracks look cut in, not painted on.
//! * [`SurfaceMaterial`] extends any `StandardMaterial` with `shaders/surface.wesl`: grime,
//!   fading, rain streaks and puddles from a low-frequency texture placed in world space, which
//!   hides the repeating grid on long walls and roads.
//!
//! World-building code keeps using plain `StandardMaterial` handles. It registers the ones that
//! should be worn with [`SurfaceKit`], and `wear_in` swaps them over as things spawn. The plain
//! material stays as the ray tracer's copy, since Solari only understands `StandardMaterial`.

use bevy::{
    asset::embedded_asset,
    ecs::system::SystemParam,
    image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    math::Affine2,
    pbr::{ExtendedMaterial, MaterialExtension, ParallaxMappingMethod},
    platform::collections::HashMap,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        mesh::RenderMesh,
        render_asset::{RenderAssetBytesPerFrame, RenderAssetBytesPerFrameLimiter, prepare_assets},
        render_resource::{AsBindGroup, PipelineCache, ShaderType, TextureViewDimension},
        texture::GpuImage,
    },
    shader::ShaderRef,
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

pub type SurfaceMaterial = ExtendedMaterial<StandardMaterial, Grunge>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Grunge {
    #[texture(100)]
    #[sampler(101)]
    pub map: Handle<Image>,
    #[uniform(102)]
    pub wear: Wear,
    /// Metres per repeat of the base textures (for lining them up in world space), then how much
    /// of their fine contrast to calm away, the roughness to even them out to, and by how much.
    #[uniform(102)]
    pub base: Vec4,
    /// Brickwork: two shifts of the texture that land courses and joints back on themselves (see
    /// `Set4k::shifts`). Zero for everything else.
    #[uniform(102)]
    pub shifts: Vec4,
    /// Tarmac: the road's middle line (z), half its width and its zebra crossing (x), for the
    /// markings, repairs and gutters the shader draws on. Zero for everything else. The last is 1
    /// for roofs, which grow moss, 2 for old render and 3 for cast concrete.
    #[uniform(102)]
    pub road: Vec4,
}

/// How worn a surface is (see `shaders/surface.wesl`).
#[derive(ShaderType, Reflect, Debug, Clone, Copy)]
pub struct Wear {
    /// rgb: what grime multiplies the colour by. a: how much of it there is.
    pub grime: Vec4,
    /// Metres per repeat of the big and small grunge, light and dark variation, rain streaks.
    pub size: Vec4,
    /// Blend in a turned copy of the texture, share of ground under puddles, extra roughness of
    /// grime, damp around puddles.
    pub ground: Vec4,
}

/// Wear, and how far to calm the texture under it: contrast to take out, target roughness, and
/// how far to go toward it.
pub type Finish = (Wear, Vec3);

const AS_IS: Vec3 = Vec3::new(0.0, 0.5, 0.0);

impl Wear {
    /// Brick and other coursed walls: soot, fading and rain streaks.
    pub const WALL: Finish = (Wear { grime: Vec4::new(0.42, 0.39, 0.35, 0.65), size: Vec4::new(23.0, 7.3, 0.22, 0.45), ground: Vec4::new(0.0, 0.0, 0.12, 0.0) }, AS_IS);
    /// Brick whose pale and dark bricks are so mixed that across the street they flicker like noise.
    pub const WALL_CALM: Finish = (Self::WALL.0, Vec3::new(0.4, 0.85, 0.3));
    /// Painted render and stucco, which show dirt more.
    pub const RENDER: Finish = (Wear { grime: Vec4::new(0.52, 0.47, 0.4, 0.7), size: Vec4::new(19.0, 6.1, 0.14, 0.6), ground: Vec4::new(0.0, 0.0, 0.1, 0.0) }, AS_IS);
    /// Render whose stains are so strong that from across the road they look like spots.
    pub const RENDER_CALM: Finish = (Self::RENDER.0, Vec3::new(0.55, 0.85, 0.3));
    /// Slates, tiles and felt: soot, moss, and the odd slate that's been replaced.
    pub const ROOF: Finish = (Wear { grime: Vec4::new(0.5, 0.47, 0.42, 0.55), size: Vec4::new(13.0, 4.3, 0.24, 0.0), ground: Vec4::new(0.0, 0.0, 0.1, 0.0) }, Vec3::new(0.0, 0.95, 0.6));
    /// Bare concrete walls: as `RENDER`, and the texture itself is broken up.
    pub const CONCRETE_WALL: Finish = (Wear { grime: Vec4::new(0.45, 0.42, 0.38, 0.65), size: Vec4::new(21.0, 6.7, 0.2, 0.6), ground: Vec4::new(0.0, 0.0, 0.1, 0.0) }, AS_IS);
    /// Sheet metal and weatherboard: dirt that has run down it, and little else.
    pub const SHEET: Finish = (Wear { grime: Vec4::new(0.5, 0.45, 0.38, 0.5), size: Vec4::new(17.0, 5.9, 0.16, 0.4), ground: Vec4::new(0.0, 0.0, 0.1, 0.0) }, Vec3::new(0.15, 0.85, 0.4));
    /// Concrete underfoot: damp, with the odd shallow puddle.
    pub const PAVING: Finish = (Wear { grime: Vec4::new(0.45, 0.41, 0.36, 0.6), size: Vec4::new(17.0, 5.3, 0.2, 0.0), ground: Vec4::new(1.0, 0.16, 0.1, 0.8) }, Vec3::new(0.35, 0.8, 0.6));
    /// Kerb stones: rubbed by tyres, stained by the gutter.
    pub const KERB: Finish = (Wear { grime: Vec4::new(0.5, 0.45, 0.38, 0.6), size: Vec4::new(9.0, 3.1, 0.2, 0.0), ground: Vec4::new(0.0, 0.0, 0.1, 0.0) }, Vec3::new(0.2, 0.8, 0.5));
    /// Paving flags: damp, but their joints must stay lined up.
    pub const FLAGS: Finish = (Wear { grime: Vec4::new(0.5, 0.45, 0.38, 0.65), size: Vec4::new(15.0, 4.7, 0.24, 0.0), ground: Vec4::new(0.0, 0.13, 0.1, 0.8) }, Vec3::new(0.2, 0.8, 0.6));
    /// Painted metal and timber: frames, gutters, shop fronts. (What the paint does is in the shader.)
    pub const TRIM: Finish = (Wear { grime: Vec4::new(0.48, 0.42, 0.34, 0.85), size: Vec4::new(5.1, 1.9, 0.16, 0.4), ground: Vec4::new(0.0, 0.0, 0.12, 0.0) }, Vec3::new(0.0, 0.6, 0.0));
    /// Walls and ceilings of rooms nobody has looked after.
    pub const INDOORS: Finish = (Wear { grime: Vec4::new(0.62, 0.55, 0.44, 0.55), size: Vec4::new(6.3, 2.2, 0.12, 0.0), ground: Vec4::new(0.0, 0.0, 0.05, 0.0) }, Vec3::new(0.0, 0.8, 0.0));
    /// Wet tarmac after rain.
    pub const ROAD: Finish = (Wear { grime: Vec4::new(0.7, 0.64, 0.55, 0.5), size: Vec4::new(26.0, 8.7, 0.25, 0.0), ground: Vec4::new(1.0, 0.3, 0.1, 1.0) }, Vec3::new(0.6, 0.6, 0.85));
}

impl MaterialExtension for Grunge {
    fn fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/surface.wesl".into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/surface.wesl".into()
    }
}

/// One of the 4K sets, at the size it should be in the world.
#[derive(Clone, Copy)]
pub struct Set4k {
    /// Folder in `assets/textures/pbr`.
    pub id: &'static str,
    /// Metres across one repeat. For brick this is set so courses come out at a real 75-80 mm.
    pub metres: f32,
    /// Depth of the relief in metres (the pipeline's `relief` for its theme).
    pub relief: f32,
    /// Width over height of the image.
    pub aspect: f32,
    /// Colour multiplier.
    pub tint: [f32; 3],
    /// For brick: two (u, v) shifts, in repeats, that put courses and joints back on top of
    /// themselves but bring different bricks there. Walls swap between them in patches so the
    /// same odd brick doesn't come round every metre. Found by autocorrelating the depth map.
    pub shifts: [f32; 4],
}

const fn set(id: &'static str, metres: f32, relief: f32) -> Set4k {
    Set4k { id, metres, relief, aspect: 1.0, tint: [1.0; 3], shifts: [0.0; 4] }
}

pub const BRICK_MIXED: Set4k = Set4k { shifts: [0.7109, 0.2148, 0.5254, 0.5], ..set("brick_wall_001", 1.1, 0.012) };
pub const BRICK_FACTORY: Set4k = Set4k { shifts: [0.1836, 0.25, 0.8164, 0.75], ..set("factory_brick", 1.25, 0.01) };
pub const BRICK_WORN: Set4k = Set4k { shifts: [0.1699, 0.2266, 0.8301, 0.7734], ..set("worn_brick_wall", 1.6, 0.012) };
pub const BRICK_WHITE: Set4k = Set4k { shifts: [0.1504, 0.3223, 0.7949, 0.5469], ..set("white_bricks", 1.6, 0.012) };
pub const BRICK_ORANGE: Set4k = Set4k { tint: [0.8, 0.86, 0.9], shifts: [0.6855, 0.7129, 0.5449, 0.2852], ..set("broken_brick_wall", 1.65, 0.01) };
pub const BRICK_OLD: Set4k = Set4k { aspect: 2.0, shifts: [0.1816, 0.375, 0.5156, 0.5625], ..set("Bricks097", 2.1, 0.012) };
/// Stone, for churches, old cottages and anything else older than bricks. (2K sets.)
pub const STONE_RUBBLE: Set4k = Set4k { tint: [0.9, 0.9, 0.9], ..set("old_stone_wall", 2.4, 0.014) };
pub const STONE_ASHLAR: Set4k = Set4k { tint: [0.66, 0.68, 0.70], ..set("sandstone_blocks_05", 2.6, 0.014) };
pub const STONE_ROUGH: Set4k = Set4k { tint: [1.0, 1.0, 1.02], ..set("rough_block_wall", 2.5, 0.01) };
pub const CONCRETE_CAST: Set4k = set("concrete_wall_007", 2.16, 0.006);
pub const CONCRETE_LAYERS: Set4k = set("concrete_layers", 3.1, 0.006);
pub const CONCRETE_YARD: Set4k = set("concrete_floor_damaged_01", 5.0, 0.008);
pub const TARMAC: Set4k = Set4k { tint: [1.55, 1.52, 1.48], ..set("Road015C", 5.0, 0.008) };
/// Concrete paving flags, 60 x 30 cm.
pub const FLAGS: Set4k = Set4k { tint: [1.15, 1.1, 1.0], shifts: [1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 0.0], ..set("concrete_tiles_02", 1.825, 0.006) };
/// For sheds, yards and barns. No relief on these, and shipped at 2K (`tools/ktx_half.py`).
pub const SHEET_GREY: Set4k = set("corrugated_iron_02", 2.3, 0.0);
pub const SHEET_GREEN: Set4k = Set4k { tint: [0.72, 0.74, 0.74], ..set("factory_wall", 2.4, 0.0) };
pub const SHEET_RED: Set4k = Set4k { tint: [0.72, 0.8, 0.86], ..set("rusty_painted_metal", 2.4, 0.0) };
pub const BOARDS_LAPPED: Set4k = Set4k { tint: [0.74, 0.74, 0.76], ..set("planks_brown_10", 1.5, 0.0) };
pub const BOARDS_BROWN: Set4k = Set4k { tint: [0.9, 0.9, 0.92], ..set("old_planks_02", 1.5, 0.0) };
pub const BOARDS_GREY: Set4k = Set4k { tint: [1.35, 1.33, 1.3], ..set("wood_planks_grey", 1.4, 0.0) };
/// Plaster has no courses to keep in line, so any shift will do.
const SHUFFLE: [f32; 4] = [0.37, 0.21, 0.68, 0.55];
/// Painted render in all states: sound (tint it), stained, and off the brick in places.
pub const RENDER_SOUND: Set4k = Set4k { shifts: SHUFFLE, ..set("painted_plaster_wall", 2.0, 0.004) };
pub const RENDER_OCHRE: Set4k = Set4k { shifts: SHUFFLE, ..set("rough_plaster_broken", 1.5, 0.008) };
pub const RENDER_MOULD: Set4k = Set4k { shifts: SHUFFLE, ..set("concrete_wall_003", 3.0, 0.004) };
pub const RENDER_BARE: Set4k = Set4k { shifts: SHUFFLE, ..set("plastered_wall_03", 4.0, 0.004) };

/// Load a tiling KTX2 texture. Only colour is sRGB: normals, roughness and depth must
/// load as plain numbers.
fn load(assets: &AssetServer, path: String, srgb: bool) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(move |s: &mut ImageLoaderSettings| {
            s.is_srgb = srgb;
            s.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                anisotropy_clamp: crate::textures::anisotropy(),
                ..ImageSamplerDescriptor::linear()
            });
        })
        .load(path)
}

/// A `StandardMaterial` from one of the 4K sets, with relief parallax. Its mesh needs tangents
/// and UVs of one unit per `metres`.
pub fn pbr_material(assets: &AssetServer, s: &Set4k) -> StandardMaterial {
    let map = |name: &str, srgb: bool| load(assets, format!("textures/pbr/{}/{name}.ktx2", s.id), srgb);
    let orm = map("orm", false);
    StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::rgb(s.tint[0], s.tint[1], s.tint[2])),
        base_color_texture: Some(map("albedo", true)),
        normal_map_texture: Some(map("normal", false)),
        // One packed file: occlusion in red, roughness in green, metal in blue.
        metallic_roughness_texture: Some(orm.clone()),
        occlusion_texture: Some(orm),
        metallic: 1.0,
        perceptual_roughness: 1.0,
        reflectance: 0.4,
        depth_map: (s.relief > 0.0).then(|| map("depth", false)),
        // In repeats, not metres.
        parallax_depth_scale: s.relief / s.metres,
        parallax_mapping_method: ParallaxMappingMethod::Relief { max_steps: 4 },
        max_parallax_layer_count: 20.0,
        uv_transform: Affine2::from_scale(Vec2::new(1.0, s.aspect)),
        ..default()
    }
}

/// The folder holding `assets`, as Bevy finds it.
pub fn assets_dir() -> std::path::PathBuf {
    bevy::asset::io::file::FileAssetReader::get_base_path().join("assets")
}

/// A worn material and the plain copy the ray tracer uses.
#[derive(Clone)]
pub struct Worn {
    pub material: Handle<SurfaceMaterial>,
    #[cfg_attr(not(feature = "rtx"), allow(dead_code))]
    pub ray_traced: Handle<StandardMaterial>,
}

/// Which plain materials are swapped for worn ones, and the images still on their way in.
#[derive(Resource, Default)]
pub struct Surfaces {
    pub worn: HashMap<AssetId<StandardMaterial>, Worn>,
    images: Vec<Handle<Image>>,
    grunge: Option<Handle<Image>>,
}

impl Surfaces {
    /// Fraction of the 4K textures loaded, for the loading screen.
    pub fn load_progress(&self, server: &AssetServer) -> f32 {
        let done = self.images.iter().filter(|h| server.load_state(h.id()).is_loaded() || server.load_state(h.id()).is_failed()).count();
        if self.images.is_empty() { 1.0 } else { done as f32 / self.images.len() as f32 }
    }
}

/// Everything the world builders need to make worn surfaces.
#[derive(SystemParam)]
pub struct SurfaceKit<'w> {
    server: Res<'w, AssetServer>,
    materials: ResMut<'w, Assets<SurfaceMaterial>>,
    surfaces: ResMut<'w, Surfaces>,
}

impl SurfaceKit<'_> {
    /// Wear `plain` in: everything spawned with it gets the grunge shader on top, with its
    /// texture (one repeat every `metres`) laid out in world space so neighbouring pieces join up.
    pub fn wear(&mut self, plain: &Handle<StandardMaterial>, metres: f32, finish: Finish, mats: &mut Assets<StandardMaterial>) {
        self.wear_shifted(plain, metres, finish, Vec4::ZERO, mats);
    }

    fn wear_shifted(&mut self, plain: &Handle<StandardMaterial>, metres: f32, (wear, calm): Finish, shifts: Vec4, mats: &mut Assets<StandardMaterial>) {
        // The grunge map ships with the 4K textures. Without them, walls stay as they were.
        if self.surfaces.grunge.is_none() && assets_dir().join("textures/grunge.ktx2").exists() {
            let map = load(&self.server, "textures/grunge.ktx2".into(), false);
            self.surfaces.images.push(map.clone());
            self.surfaces.grunge = Some(map);
        }
        let (Some(map), Some(base)) = (self.surfaces.grunge.clone(), mats.get(plain).cloned()) else { return };
        // Solari can't read two-channel normal maps or relief, and only sees this in bounced light.
        let ray_traced = mats.add(StandardMaterial { normal_map_texture: None, depth_map: None, ..base.clone() });
        let material = self.materials.add(SurfaceMaterial { base, extension: Grunge { map, wear, base: Vec4::new(metres, calm.x, calm.y, calm.z), shifts, road: Vec4::ZERO } });
        self.surfaces.worn.insert(plain.id(), Worn { material, ray_traced });
    }

    /// A worn 4K material and its metres per repeat, if that set is installed (they're too big for
    /// the GitHub copy of the game; `tools/tex_pipeline` rebuilds them).
    pub fn set(&mut self, s: &Set4k, finish: Finish, mats: &mut Assets<StandardMaterial>) -> Option<(Handle<StandardMaterial>, f32)> {
        let dir = assets_dir().join("textures/pbr").join(s.id);
        let needs = ["albedo", "normal", "orm", "depth"];
        if !needs[..if s.relief > 0.0 { 4 } else { 3 }].iter().all(|m| dir.join(format!("{m}.ktx2")).exists()) {
            return None;
        }
        let m = pbr_material(&self.server, s);
        self.surfaces.images.extend([&m.base_color_texture, &m.normal_map_texture, &m.occlusion_texture, &m.depth_map].into_iter().flatten().cloned());
        let plain = mats.add(m);
        self.wear_shifted(&plain, s.metres, finish, Vec4::from_array(s.shifts), mats);
        let old = match s.id {
            id if id == RENDER_SOUND.id || id == RENDER_OCHRE.id => 2.0,
            id if id == CONCRETE_CAST.id || id == CONCRETE_LAYERS.id => 3.0,
            _ => 0.0,
        };
        // (Only where it's a wall that goes by `finish`: the same sets are floors and kerbs elsewhere.)
        if old > 0.0 && finish.0.size.w > 0.0 {
            if let Some(mut m) = self.surfaces.worn.get(&plain.id()).and_then(|w| self.materials.get_mut(&w.material)) {
                m.extension.road.w = old;
            }
        }
        Some((plain, s.metres))
    }
}

impl SurfaceKit<'_> {
    /// Have the shader draw a road's markings, repairs and gutters on a worn material: its middle
    /// line (z), half its width, and where its zebra crossing is (x).
    pub fn mark_road(&mut self, plain: &Handle<StandardMaterial>, z: f32, half: f32, zebra: f32) -> bool {
        let Some(worn) = self.surfaces.worn.get(&plain.id()) else { return false };
        let Some(mut m) = self.materials.get_mut(&worn.material) else { return false };
        m.extension.road = Vec4::new(z, half, zebra, 0.0);
        true
    }

    /// Old render that has come off a lot more of the wall than usual (`more` of about 0.05).
    pub fn broken(&mut self, plain: &Handle<StandardMaterial>, more: f32) {
        if let Some(mut m) = self.surfaces.worn.get(&plain.id()).and_then(|w| self.materials.get_mut(&w.material)) {
            m.extension.road.x = more;
        }
    }

    /// Paint that chips, over rust if it's `metal` and grey wood if not.
    pub fn painted(&mut self, plain: &Handle<StandardMaterial>, metal: bool, mats: &mut Assets<StandardMaterial>) {
        self.aged(plain, 1.0, Wear::TRIM, if metal { 4.0 } else { 5.0 }, mats);
    }

    /// Damp, mould, and paper or paint coming off the walls of a room.
    pub fn indoors(&mut self, plain: &Handle<StandardMaterial>, metres: f32, papered: bool, mats: &mut Assets<StandardMaterial>) {
        self.aged(plain, metres, Wear::INDOORS, if papered { 6.0 } else { 7.0 }, mats);
    }

    fn aged(&mut self, plain: &Handle<StandardMaterial>, metres: f32, finish: Finish, how: f32, mats: &mut Assets<StandardMaterial>) {
        self.wear(plain, metres, finish, mats);
        if let Some(mut m) = self.surfaces.worn.get(&plain.id()).and_then(|w| self.materials.get_mut(&w.material)) {
            m.extension.road.w = how;
        }
    }

    /// Let moss grow on a worn material, and its relief only show from near by.
    pub fn roofing(&mut self, plain: &Handle<StandardMaterial>, metres: f32, mats: &mut Assets<StandardMaterial>) {
        self.wear(plain, metres, Wear::ROOF, mats);
        if let Some(mut m) = self.surfaces.worn.get(&plain.id()).and_then(|w| self.materials.get_mut(&w.material)) {
            m.extension.road.w = 1.0;
        }
    }

    /// The material of a scanned model whose own textures are in `assets/<dir>` as KTX2.
    pub fn scan(&mut self, dir: &str) -> StandardMaterial {
        let mut m = scan_material(&self.server, dir);
        m.reflectance = 0.4;
        self.surfaces.images.extend([&m.base_color_texture, &m.normal_map_texture, &m.occlusion_texture].into_iter().flatten().cloned());
        m
    }

    /// A 4K set without the wear, for a model with its own UVs in metres. (None if it isn't installed.)
    pub fn unworn(&mut self, s: &Set4k) -> Option<StandardMaterial> {
        if !assets_dir().join("textures/pbr").join(s.id).join("albedo.ktx2").exists() {
            return None;
        }
        let m = pbr_material(&self.server, s);
        self.surfaces.images.extend([&m.base_color_texture, &m.normal_map_texture, &m.occlusion_texture].into_iter().flatten().cloned());
        Some(StandardMaterial { uv_transform: Affine2::from_scale(Vec2::new(1.0, s.aspect) / s.metres), ..m })
    }

    /// A tiling KTX2 texture, or array of them.
    pub fn tiling(&mut self, path: &str, srgb: bool) -> Handle<Image> {
        let map = load(&self.server, path.to_string(), srgb);
        self.surfaces.images.push(map.clone());
        map
    }

    /// One primitive of the first mesh in a .glb.
    pub fn mesh(&self, path: &str, primitive: usize) -> Handle<Mesh> {
        self.server.load(GltfAssetLabel::Primitive { mesh: 0, primitive }.from_asset(path.to_string()))
    }
}

/// A `StandardMaterial` from a scanned model's colour, normal and occlusion/roughness/metal maps.
pub fn scan_material(assets: &AssetServer, dir: &str) -> StandardMaterial {
    let map = |name: &str, srgb: bool| load(assets, format!("{dir}/{name}.ktx2"), srgb);
    let orm = map("orm", false);
    StandardMaterial {
        base_color_texture: Some(map("albedo", true)),
        normal_map_texture: Some(map("normal", false)),
        metallic_roughness_texture: Some(orm.clone()),
        occlusion_texture: Some(orm),
        metallic: 1.0,
        perceptual_roughness: 1.0,
        ..default()
    }
}

/// Swap registered materials for their worn versions as things spawn.
fn wear_in(mut commands: Commands, surfaces: Res<Surfaces>, new: Query<(Entity, &MeshMaterial3d<StandardMaterial>), (With<Mesh3d>, Added<MeshMaterial3d<StandardMaterial>>)>) {
    for (e, m) in &new {
        if let Some(w) = surfaces.worn.get(&m.id()) {
            commands.entity(e).try_remove::<MeshMaterial3d<StandardMaterial>>().try_insert(MeshMaterial3d(w.material.clone()));
        }
    }
}

/// Drop the biggest mips of the 4K textures before they reach the graphics card, for the texture
/// quality setting: each step down halves the size and quarters the memory.
fn trim_mips(mut events: MessageReader<AssetEvent<Image>>, surfaces: Res<Surfaces>, settings: Res<crate::settings::Settings>, card: Res<crate::safety::Card>, mut images: ResMut<Assets<Image>>) {
    let skip = 2u32.saturating_sub(card.textures(settings.textures) as u32);
    for e in events.read() {
        let AssetEvent::Added { id } = e else { continue };
        if skip == 0 || !surfaces.images.iter().any(|h| h.id() == *id) {
            continue;
        }
        // Untracked: a "modified" event would make Bevy upload it a second time.
        if let Some(img) = images.get_mut_untracked(*id) {
            // The scanned models' maps start at 2K, so they're trimmed one step less.
            let skip = if img.texture_descriptor.size.width < 4096 { skip - 1 } else { skip };
            if skip > 0 {
                drop_mips(img, skip);
            }
            // For looking at the game where there's no graphics card and not much memory.
            #[cfg(debug_assertions)]
            if std::env::var("HOLDOUT_SMALL").is_ok() {
                while img.texture_descriptor.size.width.min(img.texture_descriptor.size.height) > 512 {
                    let w = img.texture_descriptor.size.width;
                    drop_mips(img, 1);
                    if w == img.texture_descriptor.size.width {
                        break;
                    }
                }
            }
        }
    }
}

const SMALLEST: u32 = if cfg!(debug_assertions) { 1024 } else { 2048 };

/// Remove the `skip` largest mips of a block-compressed 2D image or array.
fn drop_mips(img: &mut Image, skip: u32) {
    let d = &mut img.texture_descriptor;
    let layers = d.size.depth_or_array_layers;
    let flat = img.texture_view_descriptor.as_ref().is_none_or(|v| !matches!(v.dimension, Some(TextureViewDimension::Cube)));
    let Some(block) = d.format.block_copy_size(None) else { return };
    // Small maps (relief, grunge) aren't worth trimming.
    if !flat || d.size.width.min(d.size.height) < SMALLEST || d.mip_level_count <= skip {
        return;
    }
    let Some(data) = img.data.as_mut() else { return };
    let mut cut = 0;
    for _ in 0..skip {
        cut += (d.size.width.div_ceil(4) * d.size.height.div_ceil(4) * block * layers) as usize;
        d.size.width /= 2;
        d.size.height /= 2;
        d.mip_level_count -= 1;
    }
    data.drain(..cut);
}

pub struct SurfacePlugin;

impl Plugin for SurfacePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/surface.wesl");
        app.init_resource::<Surfaces>()
            .add_plugins(MaterialPlugin::<SurfaceMaterial>::default())
            .add_systems(Update, wear_in)
            // Runs in the frame an image lands, before it goes to the renderer.
            .add_systems(Last, trim_mips);

        // Send textures to the graphics card a bit at a time. Sent all at once, the copies on
        // their way there need as much room again, and loading ran an 8 GB card out.
        app.insert_resource(RenderAssetBytesPerFrame::new(192 * 1024 * 1024));

        let left = ShadersLeft::default();
        app.insert_resource(left.clone());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(left)
                .init_resource::<TexturesWaiting>()
                .add_systems(Render, count_shaders.in_set(RenderSystems::Cleanup))
                .add_systems(Render, let_meshes_through.after(prepare_assets::<GpuImage>).before(prepare_assets::<RenderMesh>));
        }
    }
}

/// Only textures wait their turn. Bevy never goes back for something whose mesh was held up a
/// frame (`specialize_material_meshes` skips it for good), so the land and trees stayed invisible.
fn let_meshes_through(mut limit: ResMut<RenderAssetBytesPerFrameLimiter>, mut waiting: ResMut<TexturesWaiting>) {
    waiting.0 = limit.max_bytes.is_some_and(|max| limit.bytes_written.load(Ordering::Relaxed) >= max);
    limit.max_bytes = None;
    // With no limit set, Bevy doesn't start the count again for the next frame.
    limit.bytes_written.store(0, Ordering::Relaxed);
}

/// This frame's share was used up, so there are more textures to come.
#[derive(Resource, Default)]
struct TexturesWaiting(bool);

/// Shaders the graphics driver is still compiling, and one more while there are textures on their
/// way to it. Until they're done, things are missing from the picture, so the loading screen
/// waits for them.
#[derive(Resource, Clone, Default)]
pub struct ShadersLeft(Arc<AtomicUsize>);

impl ShadersLeft {
    pub fn count(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

fn count_shaders(cache: Res<PipelineCache>, waiting: Res<TexturesWaiting>, left: Res<ShadersLeft>) {
    left.0.store(cache.waiting_pipelines().count() + waiting.0 as usize, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        asset::RenderAssetUsages,
        render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    };

    #[test]
    fn dropping_mips_keeps_the_smaller_ones() {
        let bytes = |s: u32| (s.div_ceil(4) * s.div_ceil(4) * 16) as usize;
        let mut img = Image::new_uninit(Extent3d { width: 4096, height: 4096, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Bc7RgbaUnorm, RenderAssetUsages::RENDER_WORLD);
        img.texture_descriptor.mip_level_count = 13;
        // Each level filled with its own number.
        img.data = Some((0..13u32).flat_map(|l| vec![l as u8; bytes(4096 >> l)]).collect());
        drop_mips(&mut img, 2);
        assert_eq!((img.texture_descriptor.size.width, img.texture_descriptor.mip_level_count), (1024, 11));
        let data = img.data.unwrap();
        assert_eq!(data[0], 2);
        assert_eq!(data.len(), (2..13).map(|l| bytes(4096 >> l)).sum::<usize>());
    }
}
