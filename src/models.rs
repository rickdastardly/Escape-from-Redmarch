//! Photo-scanned 3D models from Poly Haven (https://polyhaven.com/models, CC0), embedded in the
//! binary like the textures. Each model folder in `assets/models/<id>/` holds Poly Haven's glTF
//! (`model.gltf` + `model.bin`) and its 1k/2k texture set (`diff`, `nor`, `arm`, optional `alpha`
//! cut-out mask for leaves and grass).
//!
//! The glTF is parsed directly with the `gltf` crate rather than through Bevy's asset server, so
//! models are ready synchronously when the world is populated, and the build stays one
//! self-contained executable.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    platform::collections::HashMap,
    prelude::*,
};
use std::sync::LazyLock;

pub struct ModelSrc {
    pub name: &'static str,
    gltf: &'static [u8],
    bin: &'static [u8],
    pub tex: TexBytes,
}

/// The pictures of one material: `assets/<at>diff`, `nor`, `arm` and, for cut-outs, `alpha`.
pub struct TexBytes {
    at: &'static str,
    cutout: bool,
}

macro_rules! model {
    ($id:literal) => {
        model!($id, false)
    };
    ($id:literal, alpha) => {
        model!($id, true)
    };
    ($id:literal, $cutout:literal) => {
        ModelSrc {
            name: $id,
            gltf: include_bytes!(concat!("../assets/models/", $id, "/model.gltf")),
            bin: include_bytes!(concat!("../assets/models/", $id, "/model.bin")),
            tex: TexBytes { at: concat!("models/", $id, "/"), cutout: $cutout },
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
pub const RADIO_BITS: ModelSrc = ModelSrc { tex: TexBytes { at: "models/vintage_radio_transceiver/bits_", cutout: false }, ..RADIO_SET };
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
pub const FIR_TWIG: TexBytes = TexBytes { at: "textures/fir_twig/", cutout: true };
pub const FIR_BARK: TexBytes = TexBytes { at: "textures/fir_bark/", cutout: false };

/// The same firs seen from far off, one picture each (made by trees.rs).
pub const FAR_FIRS: TexBytes = TexBytes { at: "textures/far_firs/", cutout: true };

/// Build a PBR material from a texture set. Sets with an alpha mask become alpha-tested foliage.
pub fn material(t: &TexBytes, images: &mut Assets<Image>, tint: Color) -> StandardMaterial {
    let foliage = t.cutout;
    let mask = format!("{}alpha", t.at);
    let mut map = |name: &str, srgb: bool, mask: Option<&str>| Some(crate::textures::picture(&format!("{}{name}", t.at), srgb, mask, images));
    let arm = map("arm", false, None);
    StandardMaterial {
        base_color: tint,
        base_color_texture: map("diff", true, foliage.then_some(&mask)),
        normal_map_texture: map("nor", false, None),
        metallic_roughness_texture: arm.clone(),
        occlusion_texture: arm,
        perceptual_roughness: 1.0,
        metallic: 0.0,
        // Leaves catch the light every which way. Any real shine turns them white against a low sun.
        reflectance: if foliage { 0.08 } else { 0.4 },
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
    parts_as(src, Detail::Close, filter)
}

/// How closely a model will be looked at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Detail {
    /// Right up against it. Scans come with far more triangles than ever show; these are the ones
    /// that do.
    Close,
    /// Across the street.
    Far,
}

/// The triangles worth drawing of every scan, worked out ahead of time by the test
/// `lighten_the_models`: for each, its model's name, which mesh and which part of it, how closely
/// it's seen, and its corners.
static LIGHT: LazyLock<HashMap<(String, u16, u16, u8), Vec<u32>>> = LazyLock::new(|| {
    let mut all = HashMap::default();
    let mut rest: &[u8] = include_bytes!("../assets/models/light.bin");
    let mut take = |n: usize| {
        let (a, b) = rest.split_at(n.min(rest.len()));
        rest = b;
        a
    };
    loop {
        let [len] = *take(1) else { return all };
        let name = String::from_utf8_lossy(take(len as usize)).into_owned();
        let &[a, b, c, d, level, e, f, g, h] = take(9) else { return all };
        let n = u32::from_le_bytes([e, f, g, h]) as usize;
        let corners = take(n * 4).chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        all.insert((name, u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]), level), corners);
    }
});

pub fn parts_as(src: &ModelSrc, detail: Detail, filter: impl Fn(&str) -> bool) -> Vec<(String, Mesh)> {
    let doc = gltf::Gltf::from_slice(src.gltf).unwrap_or_else(|e| panic!("bad model {}: {e}", src.name));
    let mut out = Vec::new();
    for node in doc.nodes() {
        let (Some(mesh), name) = (node.mesh(), node.name().unwrap_or("").to_string()) else { continue };
        if !filter(&name) {
            continue;
        }
        let (_, r, s) = node.transform().decomposed();
        let m = Mat4::from_scale_rotation_translation(Vec3::from(s), Quat::from_array(r), Vec3::ZERO);
        out.push((name, build(src, &[(mesh, m)], detail)));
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
        out.push((name, build(src, &[(mesh, m)], Detail::Close)));
    }
    out
}

/// All matching nodes merged into one mesh with their full transforms, then moved so the model
/// stands on y = 0 centred over the origin.
pub fn whole(src: &ModelSrc, filter: impl Fn(&str) -> bool) -> Mesh {
    whole_as(src, Detail::Close, filter)
}

pub fn whole_as(src: &ModelSrc, detail: Detail, filter: impl Fn(&str) -> bool) -> Mesh {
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
    let mut mesh = build(src, &list, detail);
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

fn build(src: &ModelSrc, list: &[(gltf::Mesh, Mat4)], detail: Detail) -> Mesh {
    let (mut pos, mut nrm, mut uv, mut idx) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 3]>::new(), Vec::<[f32; 2]>::new(), Vec::<u32>::new());
    for (mesh, m) in list {
        let nm = Mat3::from_mat4(*m).inverse().transpose();
        for prim in mesh.primitives() {
            // See-through parts (a till's display, a lamp's glass, a fan grille) would need their own
            // see-through material; leave them out. Foliage keeps its blended cards: it has an
            // alpha map of its own.
            let see_through = !src.tex.cutout && prim.material().alpha_mode() == gltf::material::AlphaMode::Blend;
            if see_through || prim.material().name().is_some_and(|n| n.to_lowercase().contains("glass")) {
                continue;
            }
            let r = prim.reader(|_| Some(src.bin));
            let light = LIGHT.get(&(src.name.to_string(), mesh.index() as u16, prim.index() as u16, detail as u8));
            let p: Vec<[f32; 3]> = r.read_positions().expect("model without positions").collect();
            let n: Vec<[f32; 3]> = r.read_normals().map(|n| n.collect()).unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; p.len()]);
            let t: Vec<[f32; 2]> = r.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or_else(|| vec![[0.0, 0.0]; p.len()]);
            let corners: Vec<u32> = match (light, r.read_indices()) {
                (Some(l), _) => l.clone(),
                (None, Some(i)) => i.into_u32().collect(),
                (None, None) => (0..p.len() as u32).collect(),
            };
            // Only what those corners use.
            let mut moved = vec![u32::MAX; p.len()];
            for i in corners {
                let k = i as usize;
                if moved[k] == u32::MAX {
                    moved[k] = pos.len() as u32;
                    pos.push(m.transform_point3(Vec3::from(p[k])).to_array());
                    nrm.push((nm * Vec3::from(n[k])).normalize_or(Vec3::Y).to_array());
                    uv.push(t[k]);
                }
                idx.push(moved[k]);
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

    /// Finds the triangles worth keeping of every scanned model: `Detail::Close` stays within a few
    /// millimetres of the scan, `Detail::Far` within a few centimetres.
    /// `cargo test lighten_the_models -- --ignored`
    #[test]
    #[ignore = "makes assets/models/light.bin"]
    fn lighten_the_models() {
        let mut out: Vec<u8> = Vec::new();
        let mut names: Vec<_> = std::fs::read_dir("assets/models").unwrap().map(|e| e.unwrap().path()).filter(|p| p.join("model.gltf").exists()).collect();
        names.sort();
        for dir in names {
            let name = dir.file_name().unwrap().to_string_lossy().into_owned();
            let doc = gltf::Gltf::from_slice(&std::fs::read(dir.join("model.gltf")).unwrap()).unwrap();
            let bin = std::fs::read(dir.join("model.bin")).unwrap();
            let leaves = dir.join("alpha.jpg").exists();
            let mut told = [0; 3];
            // What you hold up to your face stays as it was scanned, near enough.
            let held = ["hatchet", "picke_dirty_01", "service_pistol", "long_life_food", "medical_box", "can_rusted"].contains(&&*name);
            let (fine, care) = if held { (0.0012, 0.35) } else { (0.0035, 0.12) };
            for mesh in doc.meshes() {
                for prim in mesh.primitives() {
                    let r = prim.reader(|_| Some(&bin));
                    let p: Vec<[f32; 3]> = r.read_positions().unwrap().collect();
                    let Some(i) = r.read_indices() else { continue };
                    let i: Vec<u32> = i.into_u32().collect();
                    let n: Vec<[f32; 3]> = r.read_normals().unwrap().collect();
                    let uv: Vec<[f32; 2]> = r.read_tex_coords(0).map_or(vec![[0.0; 2]; p.len()], |t| t.into_f32().collect());
                    let more: Vec<f32> = n.iter().zip(&uv).flat_map(|(n, t)| [n[0], n[1], n[2], t[0], t[1]]).collect();
                    let bytes: Vec<u8> = p.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
                    let at = meshopt::VertexDataAdapter::new(&bytes, 12, 0).unwrap();
                    told[0] += i.len() / 3;
                    for (level, error, share) in [(0u8, fine, 0.04), (1, 0.02, 0.0)] {
                        // (Leaves are cards. They're only thinned out for far off.)
                        let few = if leaves { if level == 0 { continue } else { i.len() * 2 / 5 } } else { (i.len() as f32 * share) as usize };
                        let mut kept = meshopt::simplify_with_attributes_and_locks(&i, &at, &more, &[care, care, care, 0.6, 0.6], 20, &vec![false; p.len()], few / 3 * 3, error, meshopt::SimplifyOptions::None, None);
                        // Seams between parts of the picture can hold up a lot of triangles.
                        if level == 1 && !leaves && kept.len() > (i.len() / 7).max(2100) {
                            let rough = meshopt::simplify_with_attributes_and_locks(&i, &at, &more, &[0.1, 0.1, 0.1, 0.1, 0.1], 20, &vec![false; p.len()], (i.len() / 9).max(1800) / 3 * 3, 0.04, meshopt::SimplifyOptions::Permissive | meshopt::SimplifyOptions::Prune, None);
                            if rough.len() < kept.len() {
                                kept = rough;
                            }
                        }
                        told[level as usize + 1] += kept.len() / 3;
                        out.push(name.len() as u8);
                        out.extend(name.as_bytes());
                        out.extend((mesh.index() as u16).to_le_bytes());
                        out.extend((prim.index() as u16).to_le_bytes());
                        out.push(level);
                        out.extend((kept.len() as u32).to_le_bytes());
                        out.extend(kept.iter().flat_map(|i| i.to_le_bytes()));
                    }
                }
            }
            println!("N={name}: {told:?}");
        }
        std::fs::write("assets/models/light.bin", out).unwrap();
    }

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
