//! Block-compresses the pictures that come as JPEG or PNG, for the shipped game: a picture on the
//! graphics card takes four bytes a pixel as it is and one as BC7, and the game has hundreds.
//!
//! Reads an assets folder and writes only what it converted, laid out the same way, elsewhere:
//! * `*diff.jpg`, `*nor.jpg`, `*arm.jpg` (Poly Haven's 1K sets) become `.ktx2`, with a set's
//!   `*alpha.jpg` put in the colour's alpha.
//! * `.glb` files keep their name and get their pictures swapped inside. Pictures that several models
//!   share are files of their own, and become `.ktx2` beside where they were.
//!
//! Every picture gets a mip chain, which the ones in the models never had.

use crate::{encode, ktx2::{self, Format}};
use anyhow::{Context, Result, bail, ensure};
use image::RgbaImage;
use rayon::prelude::*;
use serde_json::{Value, json};
use std::{collections::HashMap, path::{Path, PathBuf}};

pub fn build(from: &Path, to: &Path) -> Result<u64> {
    let mut files = Vec::new();
    walk(from, &mut files)?;
    let ends = |p: &Path, end: &str| p.file_name().is_some_and(|n| n.to_string_lossy().ends_with(end));
    let mut total = 0;
    for f in files.iter().filter(|f| ends(f, "diff.jpg") || ends(f, ".glb")) {
        let out = to.join(f.strip_prefix(from)?);
        std::fs::create_dir_all(out.parent().unwrap())?;
        let bytes = if ends(f, ".glb") { model(f, &out) } else { set(f, &out) }.with_context(|| f.display().to_string())?;
        if bytes > 0 {
            println!("{:6.1} MB  {}", bytes as f64 / 1e6, out.display());
        }
        total += bytes;
    }
    Ok(total)
}

fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() { walk(&p, files)? } else { files.push(p) }
    }
    files.sort();
    Ok(())
}

fn set(diff: &Path, out: &Path) -> Result<u64> {
    let name = diff.file_name().unwrap().to_string_lossy().replace("diff.jpg", "");
    let open = |map: &str| -> Result<RgbaImage> { Ok(image::open(diff.with_file_name(format!("{name}{map}.jpg"))).with_context(|| map.to_string())?.to_rgba8()) };
    let write = |map: &str, format, i: &RgbaImage, levels: &[Vec<u8>]| ktx2::write(&out.with_file_name(format!("{name}{map}.ktx2")), format, i.width(), i.height(), 1, levels);
    let mut colour = open("diff")?;
    if diff.with_file_name(format!("{name}alpha.jpg")).exists() {
        for (p, a) in colour.pixels_mut().zip(open("alpha")?.pixels()) {
            p[3] = a[0];
        }
    }
    let (normal, arm) = (open("nor")?, open("arm")?);
    let (n, lengths) = encode::rgb_normal_chain(&normal, normal.width() as usize, normal.height() as usize);
    Ok(write("diff", Format::Bc7Srgb, &colour, &encode::rgba_chain(&colour, colour.width() as usize, colour.height() as usize))?
        + write("nor", Format::Bc7Unorm, &normal, &n)?
        + write("arm", Format::Bc7Unorm, &arm, &encode::orm_chain(&rgb(&arm), arm.width() as usize, arm.height() as usize, &lengths))?)
}

fn rgb(i: &RgbaImage) -> Vec<[u8; 3]> {
    i.pixels().map(|p| [p[0], p[1], p[2]]).collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Colour,
    Normal,
    /// Occlusion, roughness and metal, with the normal map that goes with it.
    Surface(Option<usize>),
    Data,
}

/// What each picture in a model is for, going by the materials that use it.
fn kinds(j: &Value) -> HashMap<usize, Kind> {
    let mut kinds = HashMap::new();
    let picture = |v: &Value| j["textures"][v["index"].as_u64()? as usize]["source"].as_u64().map(|s| s as usize);
    for m in j["materials"].as_array().into_iter().flatten() {
        let (pbr, normal) = (&m["pbrMetallicRoughness"], picture(&m["normalTexture"]));
        let specular = &m["extensions"]["KHR_materials_specular"];
        for (texture, kind) in [
            (&pbr["baseColorTexture"], Kind::Colour),
            (&m["emissiveTexture"], Kind::Colour),
            (&specular["specularColorTexture"], Kind::Colour),
            (&m["normalTexture"], Kind::Normal),
            (&pbr["metallicRoughnessTexture"], Kind::Surface(normal)),
            (&m["occlusionTexture"], Kind::Surface(normal)),
        ] {
            if let Some(i) = picture(texture) {
                kinds.entry(i).or_insert(kind);
            }
        }
    }
    kinds
}

/// Where one of a model's pictures is.
enum Place {
    Inside(usize),
    /// A file of its own, from where the model is.
    Beside(PathBuf),
}

fn model(from: &Path, to: &Path) -> Result<u64> {
    let d = std::fs::read(from)?;
    ensure!(&d[..4] == b"glTF", "not a .glb");
    let at = |i: usize| u32::from_le_bytes(d[i..i + 4].try_into().unwrap()) as usize;
    let json_end = 20 + at(12);
    let mut j: Value = serde_json::from_slice(&d[20..json_end])?;
    let Some(count) = j["images"].as_array().map(Vec::len).filter(|n| *n > 0) else { return Ok(0) };
    let bin = if d.len() > json_end { &d[json_end + 8..json_end + 8 + at(json_end)] } else { &[] };
    let views = j["bufferViews"].as_array().cloned().unwrap_or_default();
    let slice = |v: &Value| {
        let start = v["byteOffset"].as_u64().unwrap_or(0) as usize;
        &bin[start..start + v["byteLength"].as_u64().unwrap() as usize]
    };

    let kinds = kinds(&j);
    let places: Vec<Place> = (0..count)
        .map(|i| match (j["images"][i]["bufferView"].as_u64(), j["images"][i]["uri"].as_str()) {
            (Some(v), _) => Ok(Place::Inside(v as usize)),
            (None, Some(u)) if !u.contains(':') => Ok(Place::Beside(u.into())),
            _ => bail!("picture {i} isn't anywhere"),
        })
        .collect::<Result<_>>()?;
    let pictures: Vec<RgbaImage> = places
        .par_iter()
        .map(|p| {
            let i = match p {
                Place::Inside(v) => image::load_from_memory(slice(&views[*v]))?,
                Place::Beside(u) => image::open(from.with_file_name(u)).with_context(|| u.display().to_string())?,
            };
            Ok(i.to_rgba8())
        })
        .collect::<Result<_>>()?;
    let mut lengths = HashMap::new();
    let mut packed: HashMap<usize, Vec<u8>> = HashMap::new();
    // Normal maps first: the roughness under them is widened by what their mips lose.
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by_key(|i| kinds.get(i) != Some(&Kind::Normal));
    for i in order {
        let p = &pictures[i];
        let (w, h) = (p.width() as usize, p.height() as usize);
        ensure!(w % 4 == 0 && h % 4 == 0, "picture {i} is {w}x{h}");
        let (format, levels) = match kinds.get(&i).copied().unwrap_or(Kind::Data) {
            Kind::Colour => (Format::Bc7Srgb, encode::rgba_chain(p, w, h)),
            Kind::Normal => {
                let (levels, l) = encode::rgb_normal_chain(p, w, h);
                lengths.insert(i, l);
                (Format::Bc7Unorm, levels)
            }
            Kind::Surface(normal) => (Format::Bc7Unorm, encode::orm_chain(&rgb(p), w, h, normal.and_then(|n| lengths.get(&n)).map_or(&[], Vec::as_slice))),
            Kind::Data => (Format::Bc7Unorm, encode::orm_chain(&rgb(p), w, h, &[])),
        };
        match &places[i] {
            Place::Inside(v) => {
                packed.insert(*v, ktx2::bytes(format, w as u32, h as u32, 0, 1, &levels)?);
            }
            Place::Beside(u) => {
                let u = u.with_extension("ktx2");
                let out = to.with_file_name(&u);
                std::fs::create_dir_all(out.parent().unwrap())?;
                std::fs::write(&out, ktx2::bytes(format, w as u32, h as u32, 0, 1, &levels)?)?;
                j["images"][i]["uri"] = json!(u.to_string_lossy());
            }
        }
        j["images"][i]["mimeType"] = json!("image/ktx2");
    }

    let mut data = Vec::new();
    for (i, v) in views.iter().enumerate() {
        let bytes = packed.get(&i).map_or_else(|| slice(v), Vec::as_slice);
        data.resize(data.len().next_multiple_of(4), 0);
        j["bufferViews"][i]["byteOffset"] = json!(data.len());
        j["bufferViews"][i]["byteLength"] = json!(bytes.len());
        data.extend(bytes);
    }
    data.resize(data.len().next_multiple_of(4), 0);
    j["buffers"][0]["byteLength"] = json!(data.len());
    let mut text = serde_json::to_vec(&j)?;
    text.resize(text.len().next_multiple_of(4), b' ');

    let mut out = Vec::with_capacity(28 + text.len() + data.len());
    out.extend(b"glTF");
    for v in [2, 28 + text.len() + data.len(), text.len()] {
        out.extend((v as u32).to_le_bytes());
    }
    out.extend(b"JSON");
    out.extend(&text);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(&data);
    std::fs::write(to, &out)?;
    Ok(out.len() as u64)
}
