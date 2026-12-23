//! Fetches CC0 4K PBR texture sets and an overcast HDRI from Poly Haven and ambientCG and packs
//! them into mipmapped, zstd-supercompressed KTX2 files for the game.
//!
//! ```text
//! cargo run --release -- search [--theme brick]        what the APIs offer, best matches first
//! cargo run --release -- preview --theme brick         contact sheet of the top matches
//! cargo run --release -- build [--only ID] [--force]   download and convert the picks and the sky
//! cargo run --release -- ground                        pack the terrain layers into texture arrays
//! cargo run --release -- local --dir OUT --size 2048 --albedo a.png --normal n.png --orm o.png
//!                                                      convert one model's own textures (glTF layout)
//! cargo run --release -- pack --dir ../../assets --out OUT
//!                                                      compress every JPEG set and model for shipping
//! ```
//!
//! Which sets get built is set in `themes.json`: each theme's `picks`, or if it has none, its
//! `count` best matches. Per set: `albedo.ktx2` (BC7 sRGB), `normal.ktx2` (BC5, OpenGL +Y) and
//! `orm.ktx2` (BC7 linear: AO, roughness, metallic). Themes with a `relief` also get `depth.ktx2`
//! (BC4, 1K) for parallax. The sky comes as a cubemap to look at plus prefiltered diffuse and
//! specular maps to light the world with, and `grunge.ktx2` is a generated dirt map. Poly Haven and ambientCG assets are CC0.

mod encode;
mod ground;
mod grunge;
mod ktx2;
mod pack;
mod sky;
mod source;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use source::{Api, Candidate};
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
pub struct Config {
    pub themes: Vec<Theme>,
    pub sky: String,
}

#[derive(Deserialize)]
pub struct Theme {
    pub name: String,
    /// How many to take when `picks` is empty.
    pub count: usize,
    /// Poly Haven category paths (prefix match).
    pub polyhaven_categories: Vec<String>,
    pub ambientcg_queries: Vec<String>,
    /// Words that make a candidate a better fit, and a worse one.
    pub want: Vec<String>,
    pub avoid: Vec<String>,
    #[serde(default)]
    pub picks: Vec<Pick>,
    /// 0 is dry. Above that the set is baked wet: darker, glossier, with the pores filled in.
    #[serde(default)]
    pub wetness: f32,
    /// How deep the relief goes, in metres (0: no relief map). Brick joints are about 1 cm.
    #[serde(default)]
    pub relief: f32,
    /// Biggest width to ship: these sets cover about 2 m, where 2K is already 1 px a millimetre.
    #[serde(default = "full_size")]
    pub size: usize,
}

fn full_size() -> usize {
    4096
}

#[derive(Deserialize, Clone)]
pub struct Pick {
    pub source: String,
    pub id: String,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    id: String,
    theme: String,
    source: String,
    name: String,
    page: String,
    width: usize,
    height: usize,
    /// Real-world width of one repeat in metres, where the source says.
    #[serde(skip_serializing_if = "Option::is_none")]
    metres: Option<f32>,
    /// Depth of the relief map in metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relief: Option<f32>,
}

struct Args {
    command: String,
    theme: Option<String>,
    only: Option<String>,
    top: usize,
    force: bool,
    /// `local`: colour, normal and AO/roughness/metal images, a cut-out mask for the colour, the
    /// size to bring them to, and where to.
    local: [Option<PathBuf>; 3],
    alpha: Option<PathBuf>,
    size: usize,
    /// The ORM image's red channel isn't ambient occlusion: leave it out.
    no_ao: bool,
    dir: PathBuf,
    out: PathBuf,
    cache: PathBuf,
}

fn args() -> Result<Args> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut a = Args {
        command: String::new(),
        theme: None,
        only: None,
        top: 16,
        force: false,
        local: [None, None, None],
        alpha: None,
        size: 2048,
        no_ao: false,
        dir: PathBuf::new(),
        out: here.join("../../assets/textures"),
        cache: std::env::temp_dir().join("tex_pipeline"),
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--theme" => a.theme = Some(value()?),
            "--only" => a.only = Some(value()?),
            "--top" => a.top = value()?.parse()?,
            "--out" => a.out = value()?.into(),
            "--cache" => a.cache = value()?.into(),
            "--force" => a.force = true,
            "--albedo" => a.local[0] = Some(value()?.into()),
            "--normal" => a.local[1] = Some(value()?.into()),
            "--orm" => a.local[2] = Some(value()?.into()),
            "--alpha" => a.alpha = Some(value()?.into()),
            "--size" => a.size = value()?.parse()?,
            "--no-ao" => a.no_ao = true,
            "--dir" => a.dir = value()?.into(),
            "search" | "preview" | "build" | "local" | "ground" | "pack" => a.command = arg,
            _ => bail!("unknown argument {arg}"),
        }
    }
    if a.command.is_empty() {
        bail!("usage: tex_pipeline search|preview|build [--theme T] [--only ID] [--force] [--out DIR]");
    }
    Ok(a)
}

fn main() -> Result<()> {
    let args = args()?;
    if args.command == "local" {
        return local(&args);
    }
    if args.command == "pack" {
        println!("packed: {:.0} MB", pack::build(&args.dir, &args.out)? as f64 / 1e6);
        return Ok(());
    }
    let config: Config = serde_json::from_str(include_str!("../themes.json")).context("themes.json")?;
    std::fs::create_dir_all(&args.cache)?;
    let api = Api::new(args.cache.clone());
    let themes: Vec<&Theme> = config.themes.iter().filter(|t| args.theme.as_ref().is_none_or(|n| *n == t.name)).collect();
    let catalogue = api.catalogue(&themes)?;

    match args.command.as_str() {
        "search" => {
            for t in &themes {
                println!("\n== {} ==", t.name);
                for (score, c) in catalogue.ranked(t).into_iter().take(args.top) {
                    println!("{score:6.1}  {:10} {:40} {}", c.source, c.id, c.name);
                }
            }
        }
        "preview" => {
            for t in &themes {
                let top: Vec<Candidate> = catalogue.ranked(t).into_iter().take(args.top).map(|(_, c)| c.clone()).collect();
                let sheet = api.contact_sheet(&top, &args.cache.join(format!("preview_{}.jpg", t.name)))?;
                println!("\n== {} -> {}", t.name, sheet.display());
                for (i, c) in top.iter().enumerate() {
                    println!("{:3}  {:10} {}", i + 1, c.source, c.id);
                }
            }
        }
        "ground" => println!("ground -> {:.1} MB", ground::build(&api, &catalogue, &args.out.join("ground"))? as f64 / 1e6),
        "build" => build(&args, &config, &themes, &api, &catalogue)?,
        _ => unreachable!(),
    }
    Ok(())
}

/// Convert the textures that came with a model, resized to `size`.
fn local(args: &Args) -> Result<()> {
    std::fs::create_dir_all(&args.dir)?;
    let load = |p: &Path| -> Result<Vec<u8>> {
        let img = image::open(p).with_context(|| p.display().to_string())?.to_rgb8();
        let n = args.size as u32;
        Ok(if img.dimensions() == (n, n) { img } else { image::imageops::resize(&img, n, n, image::imageops::FilterType::CatmullRom) }.into_raw())
    };
    let n = args.size;
    let write = |name: &str, format, levels: &[Vec<u8>]| ktx2::write(&args.dir.join(name), format, n as u32, n as u32, 1, levels);
    let mut bytes = 0;
    let mut lengths = Vec::new();
    if let Some(p) = &args.local[1] {
        let (levels, l) = encode::normal_chain(&load(p)?, n, n);
        bytes += write("normal.ktx2", ktx2::Format::Bc5Unorm, &levels)?;
        lengths = l;
    }
    if let Some(p) = &args.local[2] {
        let orm: Vec<[u8; 3]> = load(p)?.chunks(3).map(|c| [if args.no_ao { 255 } else { c[0] }, c[1], c[2]]).collect();
        bytes += write("orm.ktx2", ktx2::Format::Bc7Unorm, &encode::orm_chain(&orm, n, n, &lengths))?;
    }
    if let Some(p) = &args.local[0] {
        let levels = match &args.alpha {
            Some(a) => encode::cutout_chain(&load(p)?, &load(a)?, n),
            None => encode::albedo_chain(&load(p)?, n, n),
        };
        bytes += write("albedo.ktx2", ktx2::Format::Bc7Srgb, &levels)?;
    }
    println!("{} {n}x{n} {:.1} MB", args.dir.display(), bytes as f64 / 1e6);
    Ok(())
}

fn build(args: &Args, config: &Config, themes: &[&Theme], api: &Api, catalogue: &source::Catalogue) -> Result<()> {
    let pbr = args.out.join("pbr");
    std::fs::create_dir_all(&pbr)?;
    let manifest_path = pbr.join("manifest.json");
    let mut manifest: Vec<Entry> = std::fs::read_to_string(&manifest_path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();

    let mut failed = Vec::new();
    for theme in themes {
        let picks: Vec<Pick> = if theme.picks.is_empty() {
            catalogue.ranked(theme).into_iter().take(theme.count).map(|(_, c)| Pick { source: c.source.into(), id: c.id.clone() }).collect()
        } else {
            theme.picks.clone()
        };
        for pick in picks.iter().filter(|p| args.only.as_ref().is_none_or(|o| *o == p.id)) {
            let Some(c) = catalogue.get(&pick.source, &pick.id) else {
                failed.push(format!("{}: the {} API has no such 4K set", pick.id, pick.source));
                continue;
            };
            let dir = pbr.join(&c.id);
            let done = ["albedo", "normal", "orm"].iter().all(|m| dir.join(format!("{m}.ktx2")).exists());
            let relief = (theme.relief > 0.0).then_some(theme.relief);
            if relief.is_some() && (args.force || !dir.join("depth.ktx2").exists()) {
                match relief_map(api, c, &dir) {
                    Ok((w, h, bytes)) => println!("{:12} {:40} relief {w}x{h} {:5.2} MB", theme.name, c.id, bytes as f64 / 1e6),
                    Err(e) => failed.push(format!("{} relief: {e:#}", c.id)),
                }
            }
            if let Some(e) = manifest.iter_mut().find(|e| e.id == c.id).filter(|_| done && !args.force) {
                e.relief = relief;
                std::fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)?;
                println!("{} already built", c.id);
                continue;
            }
            let started = std::time::Instant::now();
            match convert(api, c, theme, &dir) {
                Ok((width, height, bytes)) => {
                    println!("{:12} {:40} {width}x{height} {:5.1} MB in {:.0} s", theme.name, c.id, bytes as f64 / 1e6, started.elapsed().as_secs_f32());
                    manifest.retain(|e| e.id != c.id);
                    manifest.push(Entry { id: c.id.clone(), theme: theme.name.clone(), source: c.source.into(), name: c.name.clone(), page: c.page(), width, height, metres: c.metres, relief });
                    manifest.sort_by(|a, b| (&a.theme, &a.id).cmp(&(&b.theme, &b.id)));
                    // Saved after every set, so an interrupted run can be resumed.
                    std::fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)?;
                }
                Err(e) => {
                    println!("{} FAILED: {e:#}", c.id);
                    failed.push(format!("{}: {e:#}", c.id));
                }
            }
        }
    }

    if args.theme.is_none() && args.only.is_none() {
        let grunge = args.out.join("grunge.ktx2");
        if !grunge.exists() || args.force {
            println!("grunge -> {:.1} MB", grunge::build(&grunge)? as f64 / 1e6);
        }
        let sky_dir = args.out.join("sky");
        let sky_path = sky_dir.join(format!("{}_cube.ktx2", config.sky));
        let lit = ["diffuse", "specular"].iter().all(|m| sky_dir.join(format!("{}_{m}.ktx2", config.sky)).exists());
        if sky_path.exists() && lit && !args.force {
            println!("sky {} already built", config.sky);
        } else {
            std::fs::create_dir_all(sky_path.parent().unwrap())?;
            let bytes = sky::build(api, &config.sky, &sky_dir)?;
            println!("sky {} -> {:.1} MB", config.sky, bytes as f64 / 1e6);
        }
    }

    write_credits(&pbr.join("CREDITS.md"), &manifest, &config.sky)?;
    println!("{} sets in {}", manifest.len(), pbr.display());
    if !failed.is_empty() {
        bail!("{} failed:\n{}", failed.len(), failed.join("\n"));
    }
    Ok(())
}

fn convert(api: &Api, c: &Candidate, theme: &Theme, dir: &Path) -> Result<(usize, usize, u64)> {
    let mut maps = api.download_maps(c)?;
    if theme.wetness > 0.0 {
        encode::wet(&mut maps.albedo, &mut maps.normal, &mut maps.orm, theme.wetness);
    }
    let (w, h) = (maps.width, maps.height);
    // Leaving out the biggest mips brings a set down to its theme's size.
    let skip = (w / theme.size.min(w)).ilog2() as usize;
    let (sw, sh) = (w >> skip, h >> skip);
    let write = |name: &str, format, levels: &[Vec<u8>]| ktx2::write(&dir.join(name), format, sw as u32, sh as u32, 1, &levels[skip..]);
    std::fs::create_dir_all(dir)?;
    // One map at a time: each is 4096x4096 and the encoders already use every core.
    let (normal_levels, lengths) = encode::normal_chain(&maps.normal, w, h);
    let mut bytes = write("normal.ktx2", ktx2::Format::Bc5Unorm, &normal_levels)?;
    drop(normal_levels);
    let orm = encode::orm_chain(&maps.orm, w, h, &lengths);
    bytes += write("orm.ktx2", ktx2::Format::Bc7Unorm, &orm)?;
    drop((orm, lengths));
    let albedo = encode::albedo_chain(&maps.albedo, w, h);
    bytes += write("albedo.ktx2", ktx2::Format::Bc7Srgb, &albedo)?;
    Ok((sw, sh, bytes))
}

fn relief_map(api: &Api, c: &Candidate, dir: &Path) -> Result<(usize, usize, u64)> {
    let (height, w, h) = api.download_height(c)?;
    let (levels, w, h) = encode::relief_chain(&height, w, h);
    std::fs::create_dir_all(dir)?;
    let bytes = ktx2::write(&dir.join("depth.ktx2"), ktx2::Format::Bc4Unorm, w as u32, h as u32, 1, &levels)?;
    Ok((w, h, bytes))
}

fn write_credits(path: &Path, manifest: &[Entry], sky: &str) -> Result<()> {
    let mut text = String::from("# 4K texture sets and sky\n\nAll CC0 (public domain). Built by `tools/tex_pipeline`.\n\n## Poly Haven (https://polyhaven.com)\n\n");
    for (source, heading) in [("polyhaven", None), ("ambientcg", Some("\n## ambientCG (https://ambientcg.com)\n\n"))] {
        if let Some(h) = heading {
            text += h;
        }
        for e in manifest.iter().filter(|e| e.source == source) {
            text += &format!("- [{}]({}) ({})\n", e.name, e.page, e.theme);
        }
        if source == "polyhaven" {
            text += &format!("- [{sky}](https://polyhaven.com/a/{sky}) (sky)\n");
        }
    }
    std::fs::write(path, text)?;
    Ok(())
}
