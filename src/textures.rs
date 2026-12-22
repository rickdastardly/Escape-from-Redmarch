//! Photo-scanned PBR textures from Poly Haven (https://polyhaven.com, CC0: free for any use,
//! no attribution needed; credited in `assets/textures/CREDITS.md` anyway).
//!
//! Each set is three 1k JPEGs: colour, OpenGL-style normal map, and "ARM" (ambient occlusion in
//! red, roughness in green, metal in blue), which matches what Bevy's `StandardMaterial` reads
//! from its occlusion and metallic-roughness textures, so one file feeds both.
//!
//! The JPEGs are compiled into the binary and given a full mip chain at startup (Bevy doesn't
//! generate mips for loaded images, and without them the ground shimmers in the distance).

use crate::procgen::image_with_mips;
use bevy::prelude::*;

/// One Poly Haven texture set, embedded at compile time.
pub struct TexSet {
    pub name: &'static str,
    diff: &'static [u8],
    nor: &'static [u8],
    arm: &'static [u8],
}

macro_rules! tex_set {
    ($name:literal) => {
        TexSet {
            name: $name,
            diff: include_bytes!(concat!("../assets/textures/", $name, "/diff.jpg")),
            nor: include_bytes!(concat!("../assets/textures/", $name, "/nor.jpg")),
            arm: include_bytes!(concat!("../assets/textures/", $name, "/arm.jpg")),
        }
    };
}

pub const FOREST_GROUND: TexSet = tex_set!("forest_ground_04");
pub const ROCK: TexSet = tex_set!("rock_boulder_dry");
pub const PLANKS: TexSet = tex_set!("weathered_planks");
pub const STONE_WALL: TexSet = tex_set!("rustic_stone_wall_02");
pub const GUN_WOOD: TexSet = tex_set!("gun_wood");
pub const ASPHALT: TexSet = tex_set!("clean_asphalt");
pub const CONCRETE: TexSet = tex_set!("brushed_concrete_2");
pub const BRICK: TexSet = tex_set!("brick_wall_02");
pub const PLASTER: TexSet = tex_set!("beige_wall_001");
pub const METAL_SHEET: TexSet = tex_set!("box_profile_metal_sheet");
pub const BITUMEN: TexSet = tex_set!("bitumen");
// Shop interiors.
pub const PAINTED_PLASTER: TexSet = tex_set!("painted_plaster_wall");
pub const CEILING: TexSet = tex_set!("ceiling_interior");
pub const SHOP_TILES: TexSet = tex_set!("floor_tiles_06");
pub const WARM_TILES: TexSet = tex_set!("interior_tiles");
pub const CHECKER_TILES: TexSet = tex_set!("checkered_pavement_tiles");
pub const LAMINATE: TexSet = tex_set!("laminate_floor_02");
pub const GARAGE_FLOOR: TexSet = tex_set!("garage_floor");
// Facades and roofs, so streets aren't all one brick (see `street::Kit`).
pub const BRICK_LARGE_RED: TexSet = tex_set!("large_red_bricks");
pub const BRICK_RED: TexSet = tex_set!("red_brick_03");
pub const BRICK_PALE_MORTAR: TexSet = tex_set!("brick_4");
pub const BRICK_DARK: TexSet = tex_set!("dark_brick_wall");
pub const BRICK_YELLOW: TexSet = tex_set!("brown_brick_02");
pub const BRICK_PAINTED: TexSet = tex_set!("painted_brick");
pub const STUCCO: TexSet = tex_set!("white_stucco");
pub const SLATE_GREY: TexSet = tex_set!("roof_slates_03");
pub const CLAY_TILES: TexSet = tex_set!("clay_roof_tiles_02");
pub const MOSSY_TILES: TexSet = tex_set!("grey_roof_tiles");
pub const SHUTTER_RUSTY: TexSet = tex_set!("rusty_metal_shutter");
pub const SHUTTER_PAINTED: TexSet = tex_set!("painted_metal_shutter");

/// Decode a square JPEG into RGBA8 pixels.
fn decode(bytes: &[u8], what: &str) -> (u32, Vec<[u8; 4]>) {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg).unwrap_or_else(|e| panic!("bad embedded texture {what}: {e}")).to_rgba8();
    let (w, h) = img.dimensions();
    assert_eq!(w, h, "texture {what} must be square");
    assert!(w.is_power_of_two(), "texture {what} must be a power of two");
    (w, img.pixels().map(|p| p.0).collect())
}

fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub struct LoadedSet {
    pub base: Handle<Image>,
    pub normal: Handle<Image>,
    pub arm: Handle<Image>,
    /// Mean linear luminance of the colour map, for matching brightness to the old art.
    pub mean_luminance: f32,
}

pub fn load(set: &TexSet, images: &mut Assets<Image>) -> LoadedSet {
    let (size, diff) = decode(set.diff, set.name);
    let mean_luminance = diff.iter().map(|p| 0.2126 * srgb_to_linear(p[0]) + 0.7152 * srgb_to_linear(p[1]) + 0.0722 * srgb_to_linear(p[2])).sum::<f32>() / diff.len() as f32;
    let (ns, nor) = decode(set.nor, set.name);
    let (as_, arm) = decode(set.arm, set.name);
    LoadedSet {
        base: images.add(image_with_mips(size, diff, true)),
        normal: images.add(image_with_mips(ns, nor, false)),
        arm: images.add(image_with_mips(as_, arm, false)),
        mean_luminance: mean_luminance.max(0.01),
    }
}

/// A PBR material from a texture set. `brightness` scales the colour map, so a texture can stand
/// in for older art (or sit under vertex colours) without the scene getting darker or lighter.
pub fn material(set: &TexSet, images: &mut Assets<Image>, brightness: f32) -> StandardMaterial {
    let t = load(set, images);
    StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::rgb(brightness, brightness, brightness)),
        base_color_texture: Some(t.base),
        normal_map_texture: Some(t.normal),
        metallic_roughness_texture: Some(t.arm.clone()),
        occlusion_texture: Some(t.arm),
        perceptual_roughness: 1.0,
        metallic: 0.0,
        reflectance: 0.35,
        ..default()
    }
}

/// Like `material`, but scaled so the texture's average brightness becomes `target` (linear).
/// Used where vertex colours already carry the colour and the photo should add detail.
pub fn detail_material(set: &TexSet, images: &mut Assets<Image>, target: f32) -> StandardMaterial {
    let t = load(set, images);
    let k = target / t.mean_luminance;
    StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::rgb(k, k, k)),
        base_color_texture: Some(t.base),
        normal_map_texture: Some(t.normal),
        metallic_roughness_texture: Some(t.arm.clone()),
        occlusion_texture: Some(t.arm),
        perceptual_roughness: 1.0,
        metallic: 0.0,
        reflectance: 0.3,
        ..default()
    }
}

/// The 4K sets built by `tools/tex_pipeline` (assets/textures/pbr and sky) load in this game's
/// Bevy, in the formats the renderer expects. Slow (it unpacks gigabytes), so run it on purpose:
/// `cargo test pbr -- --ignored`.
#[cfg(test)]
mod pbr_tests {
    use bevy::{
        asset::RenderAssetUsages,
        image::{CompressedImageFormats, Image, ImageSampler, ImageType},
        render::render_resource::{TextureFormat, TextureViewDimension},
    };
    use std::path::Path;

    fn load(path: &Path, is_srgb: bool) -> Image {
        let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        Image::from_buffer(&bytes, ImageType::Extension("ktx2"), CompressedImageFormats::BC, is_srgb, ImageSampler::Default, RenderAssetUsages::default())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    /// Mips and bytes in a chain of 4x4 blocks. The diffuse light map is a single level.
    fn chain_bytes(mut w: u32, mut h: u32, layers: u32, block: u32, one_level: bool) -> (u32, usize) {
        let (mut mips, mut bytes) = (0, 0);
        loop {
            mips += 1;
            bytes += (w.div_ceil(4) * h.div_ceil(4) * block * layers) as usize;
            if one_level || (w == 1 && h == 1) {
                return (mips, bytes);
            }
            (w, h) = ((w / 2).max(1), (h / 2).max(1));
        }
    }

    fn check(path: &Path, is_srgb: bool, format: TextureFormat, layers: u32) {
        let image = load(path, is_srgb);
        let size = image.texture_descriptor.size;
        let block = if format == TextureFormat::Bc4RUnorm { 8 } else { 16 };
        let one_level = path.to_string_lossy().ends_with("_diffuse.ktx2");
        let (mips, bytes) = chain_bytes(size.width, size.height, layers, block, one_level);
        assert_eq!(image.texture_descriptor.format, format, "{}", path.display());
        assert_eq!(size.depth_or_array_layers, layers, "{}", path.display());
        assert_eq!(image.texture_descriptor.mip_level_count, mips, "{}", path.display());
        assert_eq!(image.data.as_ref().map(Vec::len), Some(bytes), "{}", path.display());
        if layers == 6 {
            assert_eq!(image.texture_view_descriptor.and_then(|v| v.dimension), Some(TextureViewDimension::Cube));
        }
    }

    #[test]
    #[ignore = "reads every 4K set; needs tools/tex_pipeline to have been run"]
    fn every_pbr_set_and_sky_loads() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/textures");
        let (mut sets, mut reliefs) = (0, 0);
        for dir in std::fs::read_dir(root.join("pbr")).expect("run tools/tex_pipeline first") {
            let dir = dir.unwrap().path();
            if !dir.is_dir() {
                continue;
            }
            // ORM and normals are data, not colour: load them with `is_srgb: false`.
            check(&dir.join("albedo.ktx2"), true, TextureFormat::Bc7RgbaUnormSrgb, 1);
            check(&dir.join("normal.ktx2"), false, TextureFormat::Bc5RgUnorm, 1);
            check(&dir.join("orm.ktx2"), false, TextureFormat::Bc7RgbaUnorm, 1);
            if dir.join("depth.ktx2").exists() {
                check(&dir.join("depth.ktx2"), false, TextureFormat::Bc4RUnorm, 1);
                reliefs += 1;
            }
            sets += 1;
        }
        let mut skies = 0;
        for f in std::fs::read_dir(root.join("sky")).expect("no sky built") {
            let f = f.unwrap().path();
            if f.extension().is_some_and(|e| e == "ktx2") {
                check(&f, false, TextureFormat::Bc6hRgbUfloat, 6);
            } else {
                continue;
            }
            skies += 1;
        }
        check(&root.join("grunge.ktx2"), false, TextureFormat::Bc7RgbaUnorm, 1);
        println!("{sets} sets ({reliefs} with relief) and {skies} sky maps load");
        assert!(sets >= 20 && reliefs >= 20 && skies >= 3);
    }
}
