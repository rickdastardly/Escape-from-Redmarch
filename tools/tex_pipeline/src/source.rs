//! The two public APIs: what they offer, and downloading the maps for one set.
//!
//! * Poly Haven: `api.polyhaven.com/assets` and `/files/{id}`. They ask for a named User-Agent.
//! * ambientCG: `ambientcg.com/api/v2/full_json`. Each set is one zip per resolution.

use crate::{Theme, encode};
use anyhow::{Context, Result, anyhow, bail, ensure};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    time::Duration,
};

const USER_AGENT: &str = "tex_pipeline/0.1 (CC0 texture fetcher for a hobby game)";

#[derive(Clone, Debug)]
pub struct Candidate {
    pub source: &'static str,
    pub id: String,
    pub name: String,
    category: String,
    /// Lower-case name, tags, category and description, for matching.
    words: String,
    downloads: u64,
    pub metres: Option<f32>,
    /// ambientCG only: resolution label ("4K-JPG") to zip link.
    zips: BTreeMap<String, String>,
    /// ambientCG only: which of the theme queries returned it.
    queries: Vec<String>,
}

impl Candidate {
    pub fn page(&self) -> String {
        match self.source {
            "polyhaven" => format!("https://polyhaven.com/a/{}", self.id),
            _ => format!("https://ambientcg.com/a/{}", self.id),
        }
    }
}

/// The maps of one set, decoded and ready to encode.
pub struct Maps {
    pub width: usize,
    pub height: usize,
    /// RGB8, sRGB.
    pub albedo: Vec<u8>,
    /// RGB8, OpenGL convention (+Y up).
    pub normal: Vec<u8>,
    /// AO, roughness, metallic.
    pub orm: Vec<[u8; 3]>,
}

pub struct Catalogue {
    all: Vec<Candidate>,
}

impl Catalogue {
    pub fn get(&self, source: &str, id: &str) -> Option<&Candidate> {
        self.all.iter().find(|c| c.source == source && c.id == id)
    }

    /// The theme's candidates, best first: matching words count for, unwanted words against, and
    /// popularity breaks ties.
    pub fn ranked(&self, t: &Theme) -> Vec<(f32, &Candidate)> {
        let mut out: Vec<(f32, &Candidate)> = self
            .all
            .iter()
            .filter(|c| match c.source {
                "polyhaven" => t.polyhaven_categories.iter().any(|p| c.category.starts_with(p.as_str())),
                _ => t.ambientcg_queries.iter().any(|q| c.queries.contains(q)),
            })
            .map(|c| {
                let hits = |list: &[String]| list.iter().filter(|w| c.words.contains(w.as_str())).count() as f32;
                (3.0 * hits(&t.want) - 5.0 * hits(&t.avoid) + (c.downloads as f32 + 1.0).log10(), c)
            })
            .collect();
        out.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
        out
    }
}

pub struct Api {
    agent: ureq::Agent,
    cache: PathBuf,
}

impl Api {
    pub fn new(cache: PathBuf) -> Self {
        let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        let config = ureq::Agent::config_builder().tls_config(tls).user_agent(USER_AGENT).timeout_global(Some(Duration::from_secs(900))).build();
        Api { agent: config.into(), cache }
    }

    pub fn bytes(&self, url: &str) -> Result<Vec<u8>> {
        let mut last = None;
        for attempt in 0..4 {
            match self.agent.get(url).call().and_then(|mut r| r.body_mut().with_config().limit(2 << 30).read_to_vec()) {
                Ok(b) => return Ok(b),
                Err(e) => last = Some(e),
            }
            std::thread::sleep(Duration::from_secs(2 << attempt));
        }
        Err(anyhow!("{url}: {}", last.unwrap()))
    }

    fn json(&self, url: &str) -> Result<Value> {
        serde_json::from_slice(&self.bytes(url)?).with_context(|| format!("bad JSON from {url}"))
    }

    pub fn polyhaven_files(&self, id: &str) -> Result<Value> {
        self.json(&format!("https://api.polyhaven.com/files/{id}"))
    }

    /// Every 4K-capable set either API offers for these themes.
    pub fn catalogue(&self, themes: &[&Theme]) -> Result<Catalogue> {
        let mut all = Vec::new();
        let list = self.json("https://api.polyhaven.com/assets?t=textures")?;
        for (id, a) in list.as_object().context("Poly Haven asset list")? {
            if a["max_resolution"][0].as_u64().unwrap_or(0) < 4096 {
                continue;
            }
            let strings = |v: &Value| v.as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(" ");
            let category = a["category"].as_str().unwrap_or_default().to_string();
            let words = [a["name"].as_str().unwrap_or_default(), &strings(&a["tags"]), &strings(&a["attributes"]["condition"]), &category].join(" ").to_lowercase();
            all.push(Candidate {
                source: "polyhaven",
                id: id.clone(),
                name: a["name"].as_str().unwrap_or(id).to_string(),
                category,
                words,
                downloads: a["download_count"].as_u64().unwrap_or(0),
                metres: a["dimensions"][0].as_f64().map(|mm| mm as f32 / 1000.0),
                zips: BTreeMap::new(),
                queries: Vec::new(),
            });
        }

        let mut ambient: BTreeMap<String, Candidate> = BTreeMap::new();
        let queries: std::collections::BTreeSet<&String> = themes.iter().flat_map(|t| &t.ambientcg_queries).collect();
        for q in queries {
            let url = format!(
                "https://ambientcg.com/api/v2/full_json?type=Material&sort=Popular&limit=100&include=downloadData,tagData,dimensionsData&q={}",
                q.replace(' ', "%20")
            );
            for a in self.json(&url)?["foundAssets"].as_array().into_iter().flatten() {
                let Some(id) = a["assetId"].as_str() else { continue };
                let c = ambient.entry(id.to_string()).or_insert_with(|| {
                    let zips: BTreeMap<String, String> = a["downloadFolders"]["default"]["downloadFiletypeCategories"]["zip"]["downloads"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|d| Some((d["attribute"].as_str()?.to_string(), d["downloadLink"].as_str()?.to_string())))
                        .collect();
                    let tags: Vec<&str> = a["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                    let category = a["displayCategory"].as_str().unwrap_or_default().to_string();
                    let name = a["displayName"].as_str().unwrap_or(id).to_string();
                    let words = format!("{name} {category} {}", tags.join(" ")).to_lowercase();
                    let cm = a["dimensionX"].as_f64().or_else(|| a["dimensionX"].as_str()?.parse().ok());
                    Candidate {
                        source: "ambientcg",
                        id: id.to_string(),
                        name,
                        category,
                        words,
                        downloads: a["downloadCount"].as_u64().unwrap_or(0),
                        metres: cm.filter(|v| *v > 0.0).map(|v| v as f32 / 100.0),
                        zips,
                        queries: Vec::new(),
                    }
                });
                c.queries.push(q.clone());
            }
        }
        all.extend(ambient.into_values().filter(|c| c.zips.contains_key("4K-JPG")));
        Ok(Catalogue { all })
    }

    pub fn download_maps(&self, c: &Candidate) -> Result<Maps> {
        match c.source {
            "polyhaven" => self.polyhaven_maps(c),
            _ => self.ambientcg_maps(c),
        }
    }

    fn polyhaven_maps(&self, c: &Candidate) -> Result<Maps> {
        let files = self.polyhaven_files(&c.id)?;
        let keys: Vec<&String> = files.as_object().context("file list")?.keys().collect();
        let url = |key: &str| {
            let at = &files[key]["4k"];
            at["jpg"]["url"].as_str().or_else(|| at["png"]["url"].as_str()).map(str::to_string)
        };
        let fetch = |key: &str| -> Result<Option<Vec<u8>>> { url(key).map(|u| self.bytes(&u)).transpose() };

        let colour = keys
            .iter()
            .find(|k| k.as_str() == "Diffuse")
            .or_else(|| keys.iter().find(|k| k.to_lowercase().starts_with("col") || k.to_lowercase().starts_with("diff")))
            .context("no colour map")?;
        let albedo = Image::decode(&fetch(colour)?.context("no 4K colour map")?)?;
        let normal = match fetch("nor_gl")? {
            Some(n) => Image::decode(&n)?,
            None => flipped(Image::decode(&fetch("nor_dx")?.context("no normal map")?)?),
        };
        // Poly Haven's "arm" map is already AO, roughness, metalness in red, green, blue.
        let orm = match fetch("arm")? {
            Some(a) => Image::decode(&a)?.pixels(),
            None => {
                let grey = |key: &str| -> Result<Option<Image>> { fetch(key)?.map(|b| Image::decode(&b)).transpose() };
                pack(&albedo, grey("AO")?, grey("Rough")?, grey("Metal")?)?
            }
        };
        assemble(albedo, normal, orm)
    }

    /// The set's height map (white high), 0..1. 2K is enough: the relief map is 1K.
    pub fn download_height(&self, c: &Candidate) -> Result<(Vec<f32>, usize, usize)> {
        let bytes = match c.source {
            "polyhaven" => {
                let at = &self.polyhaven_files(&c.id)?["Displacement"]["2k"];
                // The PNG is 16-bit; the JPEG can step visibly on smooth slopes.
                self.bytes(at["png"]["url"].as_str().or_else(|| at["jpg"]["url"].as_str()).context("no displacement map")?)?
            }
            _ => self.ambientcg_zip(c, "2K-JPG")?.remove("Displacement").context("no displacement map")?,
        };
        let img = image::load_from_memory(&bytes)?.to_luma32f();
        let (w, h) = (img.width() as usize, img.height() as usize);
        ensure!(w % 4 == 0 && h % 4 == 0 && w >= encode::RELIEF_WIDTH, "unexpected height map size {w}x{h}");
        Ok((img.into_raw(), w, h))
    }

    fn ambientcg_zip(&self, c: &Candidate, resolution: &str) -> Result<BTreeMap<String, Vec<u8>>> {
        let link = c.zips.get(resolution).with_context(|| format!("no {resolution} download"))?;
        let mut zip = zip::ZipArchive::new(Cursor::new(self.bytes(link)?))?;
        let mut maps = BTreeMap::new();
        for i in 0..zip.len() {
            let mut f = zip.by_index(i)?;
            // Keep only "..._Kind.jpg" images, keyed by Kind.
            let name = f.name().to_string();
            let Some(kind) = name.strip_suffix(".jpg").and_then(|s| s.rsplit_once('_')).map(|(_, k)| k.to_string()) else { continue };
            let mut data = Vec::new();
            f.read_to_end(&mut data)?;
            maps.insert(kind, data);
        }
        Ok(maps)
    }

    fn ambientcg_maps(&self, c: &Candidate) -> Result<Maps> {
        let mut maps = self.ambientcg_zip(c, "4K-JPG")?;
        let mut take = |kind: &str| maps.remove(kind).map(|b| Image::decode(&b)).transpose();
        let albedo = take("Color")?.context("no colour map")?;
        let normal = match take("NormalGL")? {
            Some(n) => n,
            None => flipped(take("NormalDX")?.context("no normal map")?),
        };
        let orm = pack(&albedo, take("AmbientOcclusion")?, take("Roughness")?, take("Metalness")?)?;
        assemble(albedo, normal, orm)
    }

    /// A small colour image of a set, for the contact sheet.
    fn thumbnail(&self, c: &Candidate) -> Result<image::RgbImage> {
        let cached = self.cache.join(format!("thumb_{}.jpg", c.id));
        if !cached.exists() {
            let bytes = match c.source {
                "polyhaven" => {
                    let files = self.polyhaven_files(&c.id)?;
                    let keys = files.as_object().context("file list")?;
                    let key = keys.keys().find(|k| k.as_str() == "Diffuse").or_else(|| keys.keys().find(|k| k.to_lowercase().starts_with("col"))).context("no colour")?;
                    self.bytes(files[key.as_str()]["1k"]["jpg"]["url"].as_str().context("no 1k colour")?)?
                }
                _ => self.ambientcg_zip(c, "1K-JPG")?.remove("Color").context("no colour")?,
            };
            std::fs::write(&cached, bytes)?;
        }
        Ok(image::open(&cached)?.thumbnail_exact(320, 320).to_rgb8())
    }

    pub fn contact_sheet(&self, list: &[Candidate], path: &Path) -> Result<PathBuf> {
        ensure!(!list.is_empty(), "nothing matched");
        let (cell, cols) = (320u32, 4u32);
        let rows = (list.len() as u32).div_ceil(cols);
        let mut sheet = image::RgbImage::from_pixel(cols * (cell + 8), rows * (cell + 8), image::Rgb([255, 0, 255]));
        for (i, c) in list.iter().enumerate() {
            match self.thumbnail(c) {
                Ok(t) => image::imageops::replace(&mut sheet, &t, ((i as u32 % cols) * (cell + 8)) as i64, ((i as u32 / cols) * (cell + 8)) as i64),
                Err(e) => println!("no preview for {}: {e:#}", c.id),
            }
        }
        sheet.save(path)?;
        Ok(path.to_path_buf())
    }
}

struct Image {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

impl Image {
    fn decode(bytes: &[u8]) -> Result<Image> {
        let img = image::load_from_memory(bytes)?.to_rgb8();
        Ok(Image { width: img.width() as usize, height: img.height() as usize, rgb: img.into_raw() })
    }

    fn pixels(&self) -> Vec<[u8; 3]> {
        self.rgb.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect()
    }
}

fn flipped(mut n: Image) -> Image {
    encode::dx_to_gl(&mut n.rgb);
    n
}

/// Pack separate grey maps into AO, roughness, metallic. A missing AO means unoccluded and a
/// missing metalness means not metal.
fn pack(albedo: &Image, ao: Option<Image>, rough: Option<Image>, metal: Option<Image>) -> Result<Vec<[u8; 3]>> {
    let n = albedo.width * albedo.height;
    let rough = rough.context("no roughness map")?;
    for m in [&ao, &metal].into_iter().flatten().chain([&rough]) {
        ensure!(m.width == albedo.width && m.height == albedo.height, "maps differ in size");
    }
    Ok((0..n).map(|i| [ao.as_ref().map_or(255, |m| m.rgb[i * 3]), rough.rgb[i * 3], metal.as_ref().map_or(0, |m| m.rgb[i * 3])]).collect())
}

fn assemble(albedo: Image, normal: Image, orm: Vec<[u8; 3]>) -> Result<Maps> {
    let (width, height) = (albedo.width, albedo.height);
    if width % 4 != 0 || height % 4 != 0 || width.max(height) < 4096 {
        bail!("unexpected size {width}x{height}");
    }
    ensure!(normal.width == width && normal.height == height && orm.len() == width * height, "maps differ in size");
    Ok(Maps { width, height, albedo: albedo.rgb, normal: normal.rgb, orm })
}
