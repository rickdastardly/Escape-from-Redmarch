//! Terrain material: four PBR layers from ambientCG and Poly Haven (CC0), blended per pixel by
//! `shaders/terrain.wesl`. Layer weights ride in the terrain mesh's vertex colours.
//!
//! | Layer | Source |
//! |---|---|
//! | 0 grass | ambientCG Ground037 (damp forest grass and moss) |
//! | 1 needles | Poly Haven forest_ground_04 (needle litter, soil, pebbles) |
//! | 2 rock | ambientCG Rock064 (mossy forest rock) |
//! | 3 mud | ambientCG Ground023 (mud with leaves and sticks) |
//!
//! The layers are packed into 2048 px texture arrays with full mip chains at startup.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
    shader::ShaderRef,
};

pub type TerrainMaterial = ExtendedMaterial<StandardMaterial, TerrainLayers>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct TerrainLayers {
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    pub albedo: Handle<Image>,
    #[texture(102, dimension = "2d_array")]
    pub normal: Handle<Image>,
    #[texture(103, dimension = "2d_array")]
    pub arm: Handle<Image>,
    /// Metres per repeat for grass, needles, rock, mud.
    #[uniform(104)]
    pub scales: Vec4,
    /// x: albedo multiplier, y: normal strength, z: height-blend sharpness.
    #[uniform(104)]
    pub tune: Vec4,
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

macro_rules! layer {
    ($name:literal) => {
        [
            include_bytes!(concat!("../assets/textures/terrain/", $name, "_diff.jpg")).as_slice(),
            include_bytes!(concat!("../assets/textures/terrain/", $name, "_nor.jpg")).as_slice(),
            include_bytes!(concat!("../assets/textures/terrain/", $name, "_arm.jpg")).as_slice(),
        ]
    };
}

const LAYERS: [[&[u8]; 3]; 4] = [layer!("grass"), layer!("needles"), layer!("rock"), layer!("mud")];

fn mips(size: u32, base: Vec<[u8; 4]>) -> Vec<Vec<[u8; 4]>> {
    let mut levels = vec![base];
    let mut s = size;
    while s > 1 {
        let prev = levels.last().unwrap();
        let ns = s / 2;
        let mut next = Vec::with_capacity((ns * ns) as usize);
        for y in 0..ns {
            for x in 0..ns {
                let mut acc = [0u32; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let p = prev[((y * 2 + dy) * s + x * 2 + dx) as usize];
                    for c in 0..4 {
                        acc[c] += p[c] as u32;
                    }
                }
                next.push(acc.map(|v| (v / 4) as u8));
            }
        }
        levels.push(next);
        s = ns;
    }
    levels
}

/// Decode one map (0 colour, 1 normal, 2 ARM) of every layer into a mipped texture array.
fn array(map: usize, srgb: bool) -> Image {
    let mut size = 0;
    let mut data = Vec::new();
    let mut levels = 0;
    for layer in &LAYERS {
        let img = image::load_from_memory_with_format(layer[map], image::ImageFormat::Jpeg).expect("bad terrain texture").to_rgba8();
        let (w, h) = img.dimensions();
        assert!(w == h && w.is_power_of_two(), "terrain textures must be square powers of two");
        assert!(size == 0 || size == w, "terrain layers must all be the same size");
        size = w;
        let chain = mips(w, img.pixels().map(|p| p.0).collect());
        levels = chain.len() as u32;
        // Layer-major: every mip of layer 0, then layer 1, ...
        data.extend(chain.into_iter().flatten().flatten());
    }
    let format = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
    let mut img = Image::new_fill(Extent3d { width: size, height: size, depth_or_array_layers: LAYERS.len() as u32 }, TextureDimension::D2, &[0, 0, 0, 255], format, RenderAssetUsages::RENDER_WORLD);
    img.texture_descriptor.mip_level_count = levels;
    img.data = Some(data);
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    img
}

pub fn terrain_material(images: &mut Assets<Image>) -> TerrainMaterial {
    ExtendedMaterial {
        base: StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.15, ..default() },
        extension: TerrainLayers {
            albedo: images.add(array(0, true)),
            normal: images.add(array(1, false)),
            arm: images.add(array(2, false)),
            scales: Vec4::new(3.2, 3.0, 4.5, 3.5),
            // Normal detail at 0.6: full-strength bumps on gravel and needles flicker in sunlight.
            tune: Vec4::new(1.0, 0.6, 1.0, 0.0),
        },
    }
}
