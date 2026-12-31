//! Photo-scanned PBR textures from Poly Haven (https://polyhaven.com, CC0: free for any use,
//! no attribution needed; credited in `assets/textures/CREDITS.md` anyway).
//!
//! Each set is three 1k JPEGs: colour, OpenGL-style normal map, and "ARM" (ambient occlusion in
//! red, roughness in green, metal in blue), which matches what Bevy's `StandardMaterial` reads
//! from its occlusion and metallic-roughness textures, so one file feeds both.
//!
//! The game ships them as KTX2, block-compressed with a full mip chain (`tex_pipeline pack`): a
//! quarter of the memory on the graphics card. A copy of the source has just the JPEGs, which are
//! given their mips at startup (without them the ground shimmers in the distance).

use crate::procgen::{image_with_mips, sampler_repeat};
use bevy::{
    asset::{RenderAssetUsages, uuid::Uuid},
    image::{CompressedImageFormats, ImageType},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::{marker::PhantomData, path::Path};

/// One Poly Haven texture set: the pictures in `assets/textures/<name>`.
pub struct TexSet {
    pub name: &'static str,
}

macro_rules! tex_set {
    ($name:literal) => {
        TexSet { name: $name }
    };
}

pub const FOREST_GROUND: TexSet = tex_set!("forest_ground_04");
/// How bright that is on average (linear), for `detail_material`.
pub const FOREST_GROUND_AVERAGE: f32 = 0.1147;
/// Sacking, half a metre to the repeat (`tools/make_hessian.py`).
pub const HESSIAN: TexSet = tex_set!("hessian");
/// The same cloth, clean and grey (0.327, linear), to be coloured.
pub const CANVAS: TexSet = tex_set!("canvas");
pub const CANVAS_AVERAGE: f32 = 0.327;
pub const PLANKS: TexSet = tex_set!("weathered_planks");
pub const STONE_WALL: TexSet = tex_set!("rustic_stone_wall_02");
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
fn decode(path: &Path) -> Result<(u32, Vec<[u8; 4]>), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg).map_err(|e| e.to_string())?.to_rgba8();
    let (w, h) = img.dimensions();
    if w != h || !w.is_power_of_two() {
        return Err(format!("{w}x{h} isn't a square power of two"));
    }
    Ok((w, img.pixels().map(|p| p.0).collect()))
}

/// How far textures stay sharp when seen edge-on. `HOLDOUT_ANISO=1` turns it off, for filming
/// without a graphics card, where it's most of the drawing time.
pub fn anisotropy() -> u16 {
    std::env::var("HOLDOUT_ANISO").ok().and_then(|v| v.parse().ok()).unwrap_or(8)
}

/// The picture at `assets/<file>` (no extension), as KTX2 or else JPEG. Only colour is sRGB. A
/// JPEG's cut-out mask is a second file, `alpha`; a KTX2 has it already.
///
/// It's loaded the first time it's asked for and shared after that, because every copy takes its
/// own room on the graphics card. Its id is made from its name, and a one-pixel note that never
/// goes to the card says it's there.
pub fn picture(file: &str, srgb: bool, alpha: Option<&str>, images: &mut Assets<Image>) -> Handle<Image> {
    // FNV-1a.
    let key = file.bytes().fold(0x6c62272e07bb014262b821756295c58du128, |h, b| (h ^ b as u128).wrapping_mul(0x0000000001000000000000000000013b));
    let (id, note) = (Uuid::from_u128(key), Uuid::from_u128(!key));
    let handle = Handle::Uuid(id, PhantomData);
    if images.contains(AssetId::Uuid { uuid: note }) {
        return handle;
    }
    let image = load(file, srgb, alpha).unwrap_or_else(|e| {
        error!("texture {file}: {e}");
        image_with_mips(1, vec![[128, 128, if srgb { 128 } else { 255 }, 255]], srgb)
    });
    let blank = Image::new(Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, vec![0; 4], TextureFormat::Rgba8Unorm, RenderAssetUsages::MAIN_WORLD);
    for (uuid, i) in [(id, image), (note, blank)] {
        images.insert(AssetId::Uuid { uuid }, i).expect("a fixed id is always free");
    }
    handle
}

fn load(file: &str, srgb: bool, alpha: Option<&str>) -> Result<Image, String> {
    // (The raid server never sees it.)
    if crate::monkey::serving() {
        return Ok(image_with_mips(1, vec![[128; 4]], srgb));
    }
    let at = |file: &str, kind: &str| crate::surface::assets_dir().join(format!("{file}.{kind}"));
    if let Ok(bytes) = std::fs::read(at(file, "ktx2")) {
        return Image::from_buffer(&bytes, ImageType::Extension("ktx2"), CompressedImageFormats::BC, srgb, sampler_repeat(), RenderAssetUsages::RENDER_WORLD).map_err(|e| e.to_string());
    }
    let (size, mut px) = decode(&at(file, "jpg"))?;
    if let Some(mask) = alpha {
        let (mask_size, mask) = decode(&at(mask, "jpg"))?;
        if mask_size != size {
            return Err("its cut-out mask is another size".into());
        }
        for (p, m) in px.iter_mut().zip(mask) {
            p[3] = m[0];
        }
    }
    Ok(image_with_mips(size, px, srgb))
}

/// A PBR material from a texture set. `brightness` scales the colour map, so a texture can stand
/// in for older art (or sit under vertex colours) without the scene getting darker or lighter.
pub fn material(set: &TexSet, images: &mut Assets<Image>, brightness: f32) -> StandardMaterial {
    let mut map = |name: &str, srgb: bool| Some(picture(&format!("textures/{}/{name}", set.name), srgb, None, images));
    let arm = map("arm", false);
    StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::rgb(brightness, brightness, brightness)),
        base_color_texture: map("diff", true),
        normal_map_texture: map("nor", false),
        metallic_roughness_texture: arm.clone(),
        occlusion_texture: arm,
        perceptual_roughness: 1.0,
        metallic: 0.0,
        reflectance: 0.35,
        ..default()
    }
}

/// Like `material`, but scaled so the texture's average brightness becomes `target` (linear),
/// given what it is now. Used where vertex colours already carry the colour and the photo should
/// add detail.
pub fn detail_material(set: &TexSet, average: f32, images: &mut Assets<Image>, target: f32) -> StandardMaterial {
    StandardMaterial { reflectance: 0.3, ..material(set, images, target / average) }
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
