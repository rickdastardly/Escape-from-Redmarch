//! Photo-scanned 3D models from Poly Haven (https://polyhaven.com/models, CC0), embedded in the
//! binary like the textures. Each model folder in `assets/models/<id>/` holds Poly Haven's glTF
//! (`model.gltf` + `model.bin`) and its 1k/2k texture set (`diff`, `nor`, `arm`, optional `alpha`
//! cut-out mask for leaves and grass).
//!
//! The glTF is parsed directly with the `gltf` crate rather than through Bevy's asset server, so
//! models are ready synchronously when the world is populated, and the build stays one
//! self-contained executable.

use crate::procgen::image_with_mips;
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

pub struct ModelSrc {
    pub name: &'static str,
    gltf: &'static [u8],
    bin: &'static [u8],
    pub tex: TexBytes,
}

/// Raw texture bytes (JPEG) for one material.
pub struct TexBytes {
    pub name: &'static str,
    pub diff: &'static [u8],
    pub nor: &'static [u8],
    pub arm: &'static [u8],
    pub alpha: Option<&'static [u8]>,
}

macro_rules! model {
    ($id:literal) => {
        ModelSrc {
            name: $id,
            gltf: include_bytes!(concat!("../assets/models/", $id, "/model.gltf")),
            bin: include_bytes!(concat!("../assets/models/", $id, "/model.bin")),
            tex: TexBytes {
                name: $id,
                diff: include_bytes!(concat!("../assets/models/", $id, "/diff.jpg")),
                nor: include_bytes!(concat!("../assets/models/", $id, "/nor.jpg")),
                arm: include_bytes!(concat!("../assets/models/", $id, "/arm.jpg")),
                alpha: None,
            },
        }
    };
    ($id:literal, alpha) => {
        ModelSrc {
            name: $id,
            gltf: include_bytes!(concat!("../assets/models/", $id, "/model.gltf")),
            bin: include_bytes!(concat!("../assets/models/", $id, "/model.bin")),
            tex: TexBytes {
                name: $id,
                diff: include_bytes!(concat!("../assets/models/", $id, "/diff.jpg")),
                nor: include_bytes!(concat!("../assets/models/", $id, "/nor.jpg")),
                arm: include_bytes!(concat!("../assets/models/", $id, "/arm.jpg")),
                alpha: Some(include_bytes!(concat!("../assets/models/", $id, "/alpha.jpg"))),
            },
        }
    };
}

pub const ROCK_MOSS_1: ModelSrc = model!("rock_moss_set_01");
pub const ROCK_MOSS_2: ModelSrc = model!("rock_moss_set_02");
pub const FERN: ModelSrc = model!("fern_02", alpha);
pub const GRASS: ModelSrc = model!("grass_medium_01", alpha);
pub const STUMP: ModelSrc = model!("tree_stump_01");
pub const DEAD_TRUNK: ModelSrc = model!("dead_tree_trunk");
pub const BRANCHES: ModelSrc = model!("dry_branches_medium_01");
pub const FIRE_PIT: ModelSrc = model!("stone_fire_pit");
pub const WOOD_CRATE: ModelSrc = model!("wooden_crate_01");
pub const MILITARY_CRATE: ModelSrc = model!("old_military_crate");
pub const ROAD_BARRIER: ModelSrc = model!("concrete_road_barrier");
pub const TRASH_CAN: ModelSrc = model!("metal_trash_can");
pub const UTILITY_BOX: ModelSrc = model!("utility_box_01");
pub const HYDRANT: ModelSrc = model!("fire_hydrant");
pub const TYRE: ModelSrc = model!("old_tyre");
pub const SHELVES: ModelSrc = model!("steel_frame_shelves_01");
pub const DRAWERS: ModelSrc = model!("drawer_cabinet");
pub const CARDBOARD: ModelSrc = model!("cardboard_box_01");
pub const BARREL: ModelSrc = model!("barrel_03");
pub const SHUTTER: ModelSrc = model!("rollershutter_door");
pub const TILL: ModelSrc = model!("CashRegister_01");
pub const TINNED_FOOD: ModelSrc = model!("long_life_food");
pub const MED_BOX: ModelSrc = model!("medical_box");
pub const TUBE_LIGHT: ModelSrc = model!("mounted_fluorescent_lights");
pub const LOW_TABLE: ModelSrc = model!("WoodenTable_01");
pub const PLASTIC_CRATE: ModelSrc = model!("plastic_crate_01");
pub const TOOLBOX: ModelSrc = model!("metal_toolbox");
pub const JERRYCAN: ModelSrc = model!("metal_jerrycan");
pub const DESK: ModelSrc = model!("metal_office_desk");
pub const SOFA: ModelSrc = model!("Sofa_01");
pub const TRASH_BAG: ModelSrc = model!("trashbag");
pub const RUSTY_CAN: ModelSrc = model!("can_rusted");
pub const AIRCON: ModelSrc = model!("exterior_aircon_unit");
pub const WALL_LAMP: ModelSrc = model!("industrial_wall_lamp");
pub const CAFE_CHAIRS: ModelSrc = model!("outdoor_table_chair_set_01");
/// The same set's table, with its own textures (`assets/models/outdoor_table`).
pub const CAFE_TABLE: ModelSrc = model!("outdoor_table");
pub const TOOL_CHEST: ModelSrc = model!("metal_tool_chest");
/// A petrol generator, and a field radio with its microphone, aerial and leads (Poly Haven, CC0).
pub const GENERATOR: ModelSrc = model!("portable_generator");
pub const RADIO_SET: ModelSrc = model!("vintage_radio_transceiver");
pub const RADIO_BITS: ModelSrc = ModelSrc {
    tex: TexBytes {
        name: "vintage_radio_transceiver_accessories",
        diff: include_bytes!("../assets/models/vintage_radio_transceiver/bits_diff.jpg"),
        nor: include_bytes!("../assets/models/vintage_radio_transceiver/bits_nor.jpg"),
        arm: include_bytes!("../assets/models/vintage_radio_transceiver/bits_arm.jpg"),
        alpha: None,
    },
    ..RADIO_SET
};
/// "Antique Iron Safe" by pixelgrapher (Sketchfab, CC-BY), set up by `tools/build_safe.py`.
pub const SAFE: ModelSrc = model!("iron_safe");
pub const CUPBOARD: ModelSrc = model!("painted_wooden_cabinet");
pub const SIDEBOARD: ModelSrc = model!("modern_wooden_cabinet");
pub const STASH_CRATE: ModelSrc = model!("wooden_military_crate");
/// Only the first of the two suitcases in the file (`vintage_suitcase_01_*`), with its textures.
pub const SUITCASE: ModelSrc = model!("vintage_suitcase");
pub const SECURITY_LIGHT: ModelSrc = model!("security_light");
pub const GAS_BOTTLE: ModelSrc = model!("small_lpg_tank");
pub const STEPLADDER: ModelSrc = model!("wooden_ladder_02");
/// Hand tools and the sidearm, photo-scanned (Poly Haven, CC0).
pub const HATCHET: ModelSrc = model!("hatchet");
pub const PICKAXE: ModelSrc = model!("picke_dirty_01");
/// A wartime 9 mm service pistol with a separate slide, hammer, trigger and magazine
/// (`service_pistol`, the `_a` set).
pub const SERVICE_PISTOL: ModelSrc = model!("service_pistol");

/// Fir twig atlas and bark from Poly Haven's `fir_tree_01`, used for the procedural trees.
pub const FIR_TWIG: TexBytes = TexBytes {
    name: "fir_twig",
    diff: include_bytes!("../assets/textures/fir_twig/diff.jpg"),
    nor: include_bytes!("../assets/textures/fir_twig/nor.jpg"),
    arm: include_bytes!("../assets/textures/fir_twig/arm.jpg"),
    alpha: Some(include_bytes!("../assets/textures/fir_twig/alpha.jpg")),
};
pub const FIR_BARK: TexBytes = TexBytes {
    name: "fir_bark",
    diff: include_bytes!("../assets/textures/fir_bark/diff.jpg"),
    nor: include_bytes!("../assets/textures/fir_bark/nor.jpg"),
    arm: include_bytes!("../assets/textures/fir_bark/arm.jpg"),
    alpha: None,
};

fn decode(bytes: &[u8], what: &str) -> (u32, Vec<[u8; 4]>) {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg).unwrap_or_else(|e| panic!("bad embedded texture {what}: {e}")).to_rgba8();
    let (w, h) = img.dimensions();
    assert!(w == h && w.is_power_of_two(), "texture {what} must be square and a power of two");
    (w, img.pixels().map(|p| p.0).collect())
}

/// Build a PBR material from a texture set. Sets with an alpha mask become alpha-tested foliage.
pub fn material(t: &TexBytes, images: &mut Assets<Image>, tint: Color) -> StandardMaterial {
    let (size, mut diff) = decode(t.diff, t.name);
    if let Some(a) = t.alpha {
        let (asz, alpha) = decode(a, t.name);
        assert_eq!(asz, size, "alpha mask for {} must match its colour map", t.name);
        for (p, a) in diff.iter_mut().zip(alpha) {
            p[3] = a[0];
        }
    }
    let (ns, nor) = decode(t.nor, t.name);
    let (as_, arm) = decode(t.arm, t.name);
    let foliage = t.alpha.is_some();
    let arm = images.add(image_with_mips(as_, arm, false));
    StandardMaterial {
        base_color: tint,
        base_color_texture: Some(images.add(image_with_mips(size, diff, true))),
        normal_map_texture: Some(images.add(image_with_mips(ns, nor, false))),
        metallic_roughness_texture: Some(arm.clone()),
        occlusion_texture: Some(arm),
        perceptual_roughness: 1.0,
        metallic: 0.0,
        reflectance: if foliage { 0.35 } else { 0.4 },
        alpha_mode: if foliage { AlphaMode::Mask(0.5) } else { AlphaMode::Opaque },
        // Foliage cards are seen from both sides; keep their normals as authored (no flip) so
        // a whole plant shades as one soft volume.
        cull_mode: if foliage { None } else { Some(bevy::render::render_resource::Face::Back) },
        double_sided: false,
        // Light shining through leaves.
        diffuse_transmission: if foliage { 0.3 } else { 0.0 },
        ..default()
    }
}

/// One mesh per glTF node, keeping each node's rotation and scale but not its position, so the
/// pieces of a "set" (six rocks laid out side by side) each come out centred on the origin.
/// `filter` picks nodes by name.
pub fn parts(src: &ModelSrc, filter: impl Fn(&str) -> bool) -> Vec<(String, Mesh)> {
    let doc = gltf::Gltf::from_slice(src.gltf).unwrap_or_else(|e| panic!("bad model {}: {e}", src.name));
    let mut out = Vec::new();
    for node in doc.nodes() {
        let (Some(mesh), name) = (node.mesh(), node.name().unwrap_or("").to_string()) else { continue };
        if !filter(&name) {
            continue;
        }
        let (_, r, s) = node.transform().decomposed();
        let m = Mat4::from_scale_rotation_translation(Vec3::from(s), Quat::from_array(r), Vec3::ZERO);
        out.push((name, build(src, &[(mesh, m)])));
    }
    out
}

/// One mesh per matching node with its full transform (position included), in the model's own
/// space, with `place` applied on top. For models whose parts must stay where they were built,
/// like a pistol's slide on its frame.
pub fn parts_placed(src: &ModelSrc, place: Mat4, filter: impl Fn(&str) -> bool) -> Vec<(String, Mesh)> {
    let doc = gltf::Gltf::from_slice(src.gltf).unwrap_or_else(|e| panic!("bad model {}: {e}", src.name));
    let mut out = Vec::new();
    for node in doc.nodes() {
        let (Some(mesh), name) = (node.mesh(), node.name().unwrap_or("").to_string()) else { continue };
        if !filter(&name) {
            continue;
        }
        let (t, r, sc) = node.transform().decomposed();
        let m = place * Mat4::from_scale_rotation_translation(Vec3::from(sc), Quat::from_array(r), Vec3::from(t));
        out.push((name, build(src, &[(mesh, m)])));
    }
    out
}

/// All matching nodes merged into one mesh with their full transforms, then moved so the model
/// stands on y = 0 centred over the origin.
pub fn whole(src: &ModelSrc, filter: impl Fn(&str) -> bool) -> Mesh {
    let doc = gltf::Gltf::from_slice(src.gltf).unwrap_or_else(|e| panic!("bad model {}: {e}", src.name));
    // Walk the node tree so children (a toolbox lid's handle) sit where their parent puts them.
    fn walk<'a>(n: gltf::Node<'a>, parent: Mat4, filter: &dyn Fn(&str) -> bool, out: &mut Vec<(gltf::Mesh<'a>, Mat4)>) {
        let (t, r, s) = n.transform().decomposed();
        let m = parent * Mat4::from_scale_rotation_translation(Vec3::from(s), Quat::from_array(r), Vec3::from(t));
        if let Some(mesh) = n.mesh()
            && filter(n.name().unwrap_or(""))
        {
            out.push((mesh, m));
        }
        for c in n.children() {
            walk(c, m, filter, out);
        }
    }
    let mut list = Vec::new();
    let roots: Vec<_> = match doc.default_scene().or_else(|| doc.scenes().next()) {
        Some(scene) => scene.nodes().collect(),
        None => doc.nodes().collect(),
    };
    for n in roots {
        walk(n, Mat4::IDENTITY, &filter, &mut list);
    }
    let mut mesh = build(src, &list);
    if let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for v in p {
            lo = lo.min(Vec3::from(*v));
            hi = hi.max(Vec3::from(*v));
        }
        let off = Vec3::new(-(lo.x + hi.x) * 0.5, -lo.y, -(lo.z + hi.z) * 0.5);
        mesh = mesh.translated_by(off);
    }
    mesh
}

fn build(src: &ModelSrc, list: &[(gltf::Mesh, Mat4)]) -> Mesh {
    let (mut pos, mut nrm, mut uv, mut idx) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 3]>::new(), Vec::<[f32; 2]>::new(), Vec::<u32>::new());
    for (mesh, m) in list {
        let nm = Mat3::from_mat4(*m).inverse().transpose();
        for prim in mesh.primitives() {
            // See-through parts (a till's display, a lamp's glass, a fan grille) would need their own
            // see-through material; leave them out. Foliage keeps its blended cards: it has an
            // alpha map of its own.
            let see_through = src.tex.alpha.is_none() && prim.material().alpha_mode() == gltf::material::AlphaMode::Blend;
            if see_through || prim.material().name().is_some_and(|n| n.to_lowercase().contains("glass")) {
                continue;
            }
            let r = prim.reader(|_| Some(src.bin));
            let base = pos.len() as u32;
            let p: Vec<[f32; 3]> = r.read_positions().expect("model without positions").collect();
            let n: Vec<[f32; 3]> = r.read_normals().map(|n| n.collect()).unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; p.len()]);
            let t: Vec<[f32; 2]> = r.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or_else(|| vec![[0.0, 0.0]; p.len()]);
            pos.extend(p.iter().map(|v| m.transform_point3(Vec3::from(*v)).to_array()));
            nrm.extend(n.iter().map(|v| (nm * Vec3::from(*v)).normalize_or(Vec3::Y).to_array()));
            uv.extend(t);
            match r.read_indices() {
                Some(i) => idx.extend(i.into_u32().map(|i| i + base)),
                None => idx.extend(base..pos.len() as u32),
            }
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx));
    if let Err(e) = mesh.generate_tangents() {
        warn!("no tangents for {}: {e}", src.name);
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_parse() {
        let rocks = parts(&ROCK_MOSS_1, |_| true);
        assert_eq!(rocks.len(), 6);
        assert_eq!(parts(&FERN, |_| true).len(), 4);
        let c = whole(&MILITARY_CRATE, |n| n.ends_with("_a"));
        assert!(c.count_vertices() > 100);
    }
}

/// Gun models from Quaternius' "Ultimate Gun Pack" (CC0, via the Shooter Asset Library).
/// They come untextured, with one node per material kind ("Wood", "Metal", "DarkMetal",
/// "Black"), so each part gets a real texture from Poly Haven by its name.
pub const PISTOL_GLB: &[u8] = include_bytes!("../assets/models/guns/pistol.glb");

/// What a gun part is made of, from its node name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GunPart {
    Wood,
    DarkWood,
    Metal,
    DarkMetal,
    Polymer,
}

/// Load a gun `.glb` and bake `place` into it, so the parts come out in the space they're used
/// in (metres). Adds box-projected UVs (one texture repeat per `tile` metres) and tangents.
pub fn gun_parts(glb: &[u8], place: Mat4, tile: f32) -> Vec<(GunPart, Mesh)> {
    let doc = gltf::Gltf::from_slice(glb).expect("bad gun model");
    let blob = doc.blob.as_deref().expect("gun model has no binary chunk");
    let nm = Mat3::from_mat4(place).inverse().transpose();
    let mut out = Vec::new();
    for node in doc.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        let name = node.name().unwrap_or("");
        let kind = match name {
            n if n.contains("DarkWood") => GunPart::DarkWood,
            n if n.contains("Wood") => GunPart::Wood,
            n if n.contains("DarkMetal") => GunPart::DarkMetal,
            n if n.contains("Metal") => GunPart::Metal,
            _ => GunPart::Polymer,
        };
        let (mut pos, mut nrm, mut idx) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 3]>::new(), Vec::<u32>::new());
        for prim in mesh.primitives() {
            let r = prim.reader(|_| Some(blob));
            let base = pos.len() as u32;
            let p: Vec<[f32; 3]> = r.read_positions().expect("gun without positions").collect();
            let n: Vec<[f32; 3]> = r.read_normals().map(|n| n.collect()).unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; p.len()]);
            pos.extend(p.iter().map(|v| place.transform_point3(Vec3::from(*v)).to_array()));
            nrm.extend(n.iter().map(|v| (nm * Vec3::from(*v)).normalize_or(Vec3::Y).to_array()));
            match r.read_indices() {
                Some(i) => idx.extend(i.into_u32().map(|i| i + base)),
                None => idx.extend(base..pos.len() as u32),
            }
        }
        // Box projection on the dominant normal axis.
        let uv: Vec<[f32; 2]> = pos
            .iter()
            .zip(&nrm)
            .map(|(p, n)| {
                let (p, n) = (Vec3::from(*p) / tile, Vec3::from(*n).abs());
                if n.x >= n.y && n.x >= n.z { [p.z, p.y] } else if n.y >= n.z { [p.x, p.z] } else { [p.x, p.y] }
            })
            .collect();
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(idx));
        let _ = m.generate_tangents();
        out.push((kind, m));
    }
    out
}

/// Textured materials for gun parts: worn varnished wood, blued steel and black polymer.
pub struct GunMaterials {
    pub wood: Handle<StandardMaterial>,
    pub dark_wood: Handle<StandardMaterial>,
    pub metal: Handle<StandardMaterial>,
    pub dark_metal: Handle<StandardMaterial>,
    pub polymer: Handle<StandardMaterial>,
}

impl GunMaterials {
    pub fn new(mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) -> Self {
        let wood = crate::textures::material(&crate::textures::GUN_WOOD, images, 1.0);
        let tint = |m: &StandardMaterial, c: Color| StandardMaterial { base_color: c, ..m.clone() };
        // Steel and polymer are plain PBR: tileable metal photos are all tread plate or rust,
        // which read wrong at gun scale.
        let plain = |c: Color, metallic: f32, rough: f32| StandardMaterial { base_color: c, metallic, perceptual_roughness: rough, reflectance: 0.5, ..default() };
        Self {
            wood: mats.add(tint(&wood, Color::srgb(0.95, 0.75, 0.6))),
            dark_wood: mats.add(tint(&wood, Color::srgb(0.55, 0.4, 0.32))),
            metal: mats.add(plain(Color::srgb(0.22, 0.225, 0.235), 1.0, 0.58)),
            dark_metal: mats.add(plain(Color::srgb(0.1, 0.103, 0.11), 1.0, 0.62)),
            polymer: mats.add(plain(Color::srgb(0.03, 0.03, 0.03), 0.0, 0.75)),
        }
    }
    pub fn get(&self, part: GunPart) -> Handle<StandardMaterial> {
        match part {
            GunPart::Wood => self.wood.clone(),
            GunPart::DarkWood => self.dark_wood.clone(),
            GunPart::Metal => self.metal.clone(),
            GunPart::DarkMetal => self.dark_metal.clone(),
            GunPart::Polymer => self.polymer.clone(),
        }
    }
}

/// Service pistol model space (muzzle along +x, y up, grip centred on x = 0) to view-model space:
/// barrel along -z, top of the slide on y = 0, and the grip where the old pistol's was (15.6 cm
/// behind `muzzle_z`), so the posed hand still closes around it. Real size.
pub fn service_pistol_place(muzzle_z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(0.0, -0.0785, muzzle_z + 0.156)) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2)
}

/// Where the service pistol's muzzle ends up under `service_pistol_place`.
pub fn service_pistol_muzzle(muzzle_z: f32) -> Vec3 {
    Vec3::new(0.0, -0.016, muzzle_z + 0.156 - 0.174)
}

/// Pistol model space to view-model space: muzzle at z = `muzzle_z`, sights on y = 0, 19 cm long.
pub fn pistol_place(muzzle_z: f32) -> Mat4 {
    let s = 0.104;
    Mat4::from_translation(Vec3::new(0.0, -0.75 * s, muzzle_z + 1.48 * s)) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2) * Mat4::from_scale(Vec3::splat(s))
}
