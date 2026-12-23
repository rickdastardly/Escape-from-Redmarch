//! Procedural meshes and textures. These stand in for authored art: swap any of them for
//! glTF models or texture files without touching gameplay code.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use noise::{Fbm, MultiFractal, NoiseFn, Perlin};
use rand::{Rng, rngs::StdRng};
use std::f32::consts::TAU;

pub fn lin(r: f32, g: f32, b: f32) -> [f32; 4] {
    Color::srgb(r, g, b).to_linear().to_f32_array()
}

fn jitter(c: [f32; 4], rng: &mut StdRng, amt: f32) -> [f32; 4] {
    let k = 1.0 + rng.random_range(-amt..amt);
    [c[0] * k, c[1] * k, c[2] * k, 1.0]
}

/// Collects triangles with per-vertex colours and builds a mesh with smooth or flat normals.
#[derive(Default)]
pub struct MeshBuilder {
    pub pos: Vec<[f32; 3]>,
    pub col: Vec<[f32; 4]>,
    pub nrm: Vec<[f32; 3]>,
    pub idx: Vec<u32>,
}

impl MeshBuilder {
    pub fn vert(&mut self, p: Vec3, c: [f32; 4]) -> u32 {
        self.pos.push(p.to_array());
        self.col.push(c);
        self.nrm.push([0.0, 0.0, 0.0]);
        (self.pos.len() - 1) as u32
    }
    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend_from_slice(&[a, b, c]);
    }
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }

    /// Normals averaged from faces; `up_bias` bends them toward +Y (soft foliage lighting).
    pub fn build_smooth(mut self, up_bias: f32) -> Mesh {
        let mut acc = vec![Vec3::ZERO; self.pos.len()];
        for t in self.idx.chunks(3) {
            let (a, b, c) = (Vec3::from(self.pos[t[0] as usize]), Vec3::from(self.pos[t[1] as usize]), Vec3::from(self.pos[t[2] as usize]));
            let n = (b - a).cross(c - a);
            for &i in t {
                acc[i as usize] += n;
            }
        }
        for (i, n) in acc.iter().enumerate() {
            let n = n.normalize_or(Vec3::Y).lerp(Vec3::Y, up_bias).normalize_or(Vec3::Y);
            self.nrm[i] = n.to_array();
        }
        self.finish()
    }

    pub fn build_flat(self) -> Mesh {
        let mut out = MeshBuilder::default();
        for t in self.idx.chunks(3) {
            let (a, b, c) = (Vec3::from(self.pos[t[0] as usize]), Vec3::from(self.pos[t[1] as usize]), Vec3::from(self.pos[t[2] as usize]));
            let n = (b - a).cross(c - a).normalize_or(Vec3::Y).to_array();
            for &i in t {
                out.pos.push(self.pos[i as usize]);
                out.col.push(self.col[i as usize]);
                out.nrm.push(n);
                out.idx.push(out.idx.len() as u32);
            }
        }
        out.finish()
    }

    fn finish(self) -> Mesh {
        // Box-projected UVs (2 m per tile) so photo textures can be laid over any shape:
        // each vertex takes the two axes its normal points away from.
        let uv: Vec<[f32; 2]> = self
            .pos
            .iter()
            .zip(&self.nrm)
            .map(|(p, n)| {
                let a = Vec3::from(*n).abs();
                let uv = if a.x >= a.y && a.x >= a.z { [p[2], p[1]] } else if a.y >= a.z { [p[0], p[2]] } else { [p[0], p[1]] };
                [uv[0] * 0.5, uv[1] * 0.5]
            })
            .collect();
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx));
        let _ = m.generate_tangents();
        m
    }

    /// Tapered cylinder between two heights, with optional colour banding (birch bark).
    pub fn trunk(&mut self, base: Vec3, h: f32, r0: f32, r1: f32, segs: u32, rings: u32, color: &mut dyn FnMut(u32, u32) -> [f32; 4], bend: Vec3) {
        let mut prev: Vec<u32> = Vec::new();
        for ring in 0..=rings {
            let t = ring as f32 / rings as f32;
            let r = r0 + (r1 - r0) * t;
            let center = base + Vec3::Y * (h * t) + bend * (t * t);
            let mut cur = Vec::new();
            for s in 0..segs {
                let a = s as f32 / segs as f32 * TAU;
                cur.push(self.vert(center + Vec3::new(a.cos() * r, 0.0, a.sin() * r), color(ring, s)));
            }
            if !prev.is_empty() {
                for s in 0..segs as usize {
                    let n = (s + 1) % segs as usize;
                    self.quad(prev[s], cur[s], cur[n], prev[n]);
                }
            }
            prev = cur;
        }
    }
}

/// Conifer: dark, layered and slightly drooping, like the pines of a northern forest.
pub fn pine_mesh(rng: &mut StdRng, height: f32) -> Mesh {
    let mut mb = MeshBuilder::default();
    let bark = lin(0.20, 0.15, 0.11);
    let lean = Vec3::new(rng.random_range(-0.3..0.3), 0.0, rng.random_range(-0.3..0.3));
    mb.trunk(Vec3::ZERO, height * 0.92, 0.16 + height * 0.012, 0.03, 7, 5, &mut |_, _| jitter(bark, rng, 0.15), lean);
    let layers = rng.random_range(8..12);
    let start = height * rng.random_range(0.22..0.35);
    for l in 0..layers {
        let t = l as f32 / (layers - 1) as f32;
        let y_top = start + (height - start) * (t * 0.92 + 0.08);
        let radius = (1.0 - t).powf(0.9) * height * 0.21 + 0.35;
        let drop = radius * rng.random_range(0.55..0.8);
        let center = lean * ((y_top / height).powi(2));
        let dark = lin(0.055, 0.085, 0.05);
        let light = lin(0.10, 0.14, 0.07);
        let segs = 11;
        let tip = mb.vert(Vec3::new(center.x, y_top + 0.25, center.z), light);
        let mut ring = Vec::new();
        let mut inner = Vec::new();
        for s in 0..segs {
            let a = s as f32 / segs as f32 * TAU + rng.random_range(-0.15..0.15);
            let r = radius * rng.random_range(0.75..1.18);
            let dir = Vec3::new(a.cos(), 0.0, a.sin());
            let y = y_top - drop * rng.random_range(0.8..1.2);
            let mix = rng.random_range(0.0..1.0);
            let c = [dark[0] + (light[0] - dark[0]) * mix, dark[1] + (light[1] - dark[1]) * mix, dark[2] + (light[2] - dark[2]) * mix, 1.0];
            ring.push(mb.vert(Vec3::new(center.x, 0.0, center.z) + dir * r + Vec3::Y * y, c));
            inner.push(mb.vert(Vec3::new(center.x, 0.0, center.z) + dir * (r * 0.35) + Vec3::Y * (y + drop * 0.55), jitter(dark, rng, 0.2)));
        }
        for s in 0..segs {
            let n = (s + 1) % segs;
            mb.tri(tip, inner[n], inner[s]);
            mb.quad(inner[s], inner[n], ring[n], ring[s]);
        }
    }
    mb.build_smooth(0.35)
}

/// Birch: pale banded trunk with loose clumps of leaves.
pub fn birch_mesh(rng: &mut StdRng, height: f32) -> Mesh {
    let mut mb = MeshBuilder::default();
    let white = lin(0.72, 0.70, 0.65);
    let dark = lin(0.12, 0.11, 0.10);
    let lean = Vec3::new(rng.random_range(-0.6..0.6), 0.0, rng.random_range(-0.6..0.6));
    let mut marks: Vec<bool> = (0..200).map(|_| rng.random::<f32>() < 0.22).collect();
    let mut k = 0;
    mb.trunk(Vec3::ZERO, height * 0.85, 0.13, 0.05, 8, 14, &mut |_, _| {
        k += 1;
        if marks[k % 200] { dark } else { white }
    }, lean);
    marks.clear();
    let leaf_a = lin(0.24, 0.30, 0.10);
    let leaf_b = lin(0.34, 0.37, 0.12);
    let blobs = rng.random_range(7..11);
    for _ in 0..blobs {
        let t = rng.random_range(0.45..0.98);
        let c = lean * (t * t) + Vec3::Y * (height * t) + Vec3::new(rng.random_range(-1.6..1.6), 0.0, rng.random_range(-1.6..1.6));
        let r = rng.random_range(1.0..1.9);
        blob(&mut mb, rng, c, Vec3::new(r, r * 0.8, r), leaf_a, leaf_b, 0.3);
    }
    mb.build_smooth(0.45)
}

/// Jittered low-poly sphere appended to a builder.
pub fn blob(mb: &mut MeshBuilder, rng: &mut StdRng, c: Vec3, scale: Vec3, ca: [f32; 4], cb: [f32; 4], rough: f32) {
    let ico = Sphere::new(1.0).mesh().ico(1).expect("ico");
    let Some(VertexAttributeValues::Float32x3(ps)) = ico.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
    let base = mb.pos.len() as u32;
    for p in ps {
        let v = Vec3::from(*p) * (1.0 + rng.random_range(-rough..rough));
        let m = rng.random::<f32>();
        let col = [ca[0] + (cb[0] - ca[0]) * m, ca[1] + (cb[1] - ca[1]) * m, ca[2] + (cb[2] - ca[2]) * m, 1.0];
        mb.vert(c + v * scale, col);
    }
    if let Some(Indices::U32(ix)) = ico.indices() {
        for i in ix {
            mb.idx.push(base + i);
        }
    } else if let Some(Indices::U16(ix)) = ico.indices() {
        for i in ix {
            mb.idx.push(base + *i as u32);
        }
    }
}

/// Granite boulder with moss on top; `ore` adds rusty iron streaks.
pub fn rock_mesh(rng: &mut StdRng, ore: bool) -> Mesh {
    let ico = Sphere::new(1.0).mesh().ico(2).expect("ico");
    let Some(VertexAttributeValues::Float32x3(ps)) = ico.attribute(Mesh::ATTRIBUTE_POSITION) else { unreachable!() };
    let noise = Fbm::<Perlin>::new(rng.random()).set_octaves(3).set_frequency(1.3);
    let squash = Vec3::new(rng.random_range(0.9..1.4), rng.random_range(0.55..0.85), rng.random_range(0.9..1.3));
    let mut mb = MeshBuilder::default();
    let stone = if ore { lin(0.25, 0.24, 0.23) } else { lin(0.40, 0.39, 0.37) };
    let moss = lin(0.20, 0.25, 0.10);
    let rust = lin(0.42, 0.22, 0.10);
    for p in ps {
        let v = Vec3::from(*p);
        let n = noise.get([v.x as f64 * 1.7, v.y as f64 * 1.7, v.z as f64 * 1.7]) as f32;
        let mut pos = v * (1.0 + n * 0.35) * squash;
        if pos.y < -0.2 {
            pos.y = -0.2 + (pos.y + 0.2) * 0.3;
        }
        let mut c = jitter(stone, rng, 0.12);
        if v.y > 0.45 && !ore {
            let m = ((v.y - 0.45) * 2.5).min(1.0) * rng.random_range(0.6..1.0);
            c = [c[0] + (moss[0] - c[0]) * m, c[1] + (moss[1] - c[1]) * m, c[2] + (moss[2] - c[2]) * m, 1.0];
        }
        if ore && n > 0.05 {
            c = jitter(rust, rng, 0.2);
        }
        mb.vert(pos, c);
    }
    if let Some(Indices::U32(ix)) = ico.indices() {
        mb.idx = ix.clone();
    } else if let Some(Indices::U16(ix)) = ico.indices() {
        mb.idx = ix.iter().map(|&i| i as u32).collect();
    }
    mb.build_flat()
}

/// A tuft of grass blades. `tall` gives the harvestable fibre plant.
pub fn grass_mesh(rng: &mut StdRng, blades: u32, height: f32, base: [f32; 4], tip: [f32; 4]) -> Mesh {
    let mut mb = MeshBuilder::default();
    for _ in 0..blades {
        let a = rng.random_range(0.0..TAU);
        let r = rng.random_range(0.0..0.35);
        let p = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        let h = height * rng.random_range(0.55..1.1);
        let face = rng.random_range(0.0..TAU);
        let side = Vec3::new(face.cos(), 0.0, face.sin()) * 0.035;
        let bend = Vec3::new(a.cos(), 0.0, a.sin()) * h * rng.random_range(0.15..0.45);
        let b0 = mb.vert(p - side, base);
        let b1 = mb.vert(p + side, base);
        let m0 = mb.vert(p - side * 0.6 + Vec3::Y * h * 0.55 + bend * 0.3, jitter(tip, rng, 0.1));
        let m1 = mb.vert(p + side * 0.6 + Vec3::Y * h * 0.55 + bend * 0.3, jitter(tip, rng, 0.1));
        let t = mb.vert(p + Vec3::Y * h + bend, tip);
        mb.quad(b0, b1, m1, m0);
        mb.tri(m0, m1, t);
    }
    mb.build_smooth(0.7)
}

/// Fern: a rosette of arching fronds.
pub fn fern_mesh(rng: &mut StdRng) -> Mesh {
    let mut mb = MeshBuilder::default();
    let c0 = lin(0.10, 0.17, 0.06);
    let c1 = lin(0.22, 0.32, 0.10);
    let fronds = rng.random_range(6..10);
    for f in 0..fronds {
        let a = f as f32 / fronds as f32 * TAU + rng.random_range(-0.2..0.2);
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let len = rng.random_range(0.5..0.9);
        let mut prev: Option<(u32, u32, u32)> = None;
        for s in 0..=5 {
            let t = s as f32 / 5.0;
            let p = dir * len * t + Vec3::Y * (len * 0.9 * t - len * 0.85 * t * t);
            let w = 0.16 * (1.0 - t).max(0.08) * (t * 4.0).min(1.0);
            let col = [c0[0] + (c1[0] - c0[0]) * t, c0[1] + (c1[1] - c0[1]) * t, c0[2] + (c1[2] - c0[2]) * t, 1.0];
            let m = mb.vert(p + Vec3::Y * 0.02, col);
            let l = mb.vert(p + side * w - Vec3::Y * w * 0.3, col);
            let r = mb.vert(p - side * w - Vec3::Y * w * 0.3, col);
            if let Some((pm, pl, pr)) = prev {
                mb.quad(pm, m, l, pl);
                mb.quad(pr, r, m, pm);
            }
            prev = Some((m, l, r));
        }
    }
    mb.build_smooth(0.5)
}

// ---------------------------------------------------------------------------------------------
// Textures
// ---------------------------------------------------------------------------------------------

pub fn sampler_repeat() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: crate::textures::anisotropy(),
        ..default()
    })
}

/// Builds an RGBA8 image with a full box-filtered mip chain.
pub fn image_with_mips(size: u32, pixels: Vec<[u8; 4]>, srgb: bool) -> Image {
    let mut levels: Vec<Vec<[u8; 4]>> = vec![pixels];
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
                next.push([(acc[0] / 4) as u8, (acc[1] / 4) as u8, (acc[2] / 4) as u8, (acc[3] / 4) as u8]);
            }
        }
        levels.push(next);
        s = ns;
    }
    let format = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
    let base: Vec<u8> = levels[0].iter().flatten().copied().collect();
    let mut img = Image::new(Extent3d { width: size, height: size, depth_or_array_layers: 1 }, TextureDimension::D2, base, format, RenderAssetUsages::RENDER_WORLD);
    img.texture_descriptor.mip_level_count = levels.len() as u32;
    img.data = Some(levels.into_iter().flatten().flatten().collect());
    img.sampler = sampler_repeat();
    img
}

/// Tileable noise via sampling a 4D torus.
fn tile_noise(n: &Fbm<Perlin>, u: f32, v: f32, scale: f32) -> f32 {
    let (a, b) = (u * TAU, v * TAU);
    let r = scale as f64;
    n.get([a.cos() as f64 * r, a.sin() as f64 * r, b.cos() as f64 * r, b.sin() as f64 * r]) as f32
}

fn normal_from_height(size: u32, h: &[f32], strength: f32) -> Vec<[u8; 4]> {
    let at = |x: i32, y: i32| h[(((y + size as i32) % size as i32) * size as i32 + (x + size as i32) % size as i32) as usize];
    let mut out = Vec::with_capacity((size * size) as usize);
    for y in 0..size as i32 {
        for x in 0..size as i32 {
            let dx = (at(x + 1, y) - at(x - 1, y)) * strength;
            let dy = (at(x, y + 1) - at(x, y - 1)) * strength;
            let n = Vec3::new(-dx, -dy, 1.0).normalize();
            out.push([((n.x * 0.5 + 0.5) * 255.0) as u8, ((n.y * 0.5 + 0.5) * 255.0) as u8, ((n.z * 0.5 + 0.5) * 255.0) as u8, 255]);
        }
    }
    out
}

/// Ground micro-detail: albedo multiplier and normal map (pebbles, needles, soil).
pub fn ground_textures(images: &mut Assets<Image>) -> (Handle<Image>, Handle<Image>) {
    let size = 512u32;
    let n1 = Fbm::<Perlin>::new(11).set_octaves(5);
    let n2 = Fbm::<Perlin>::new(12).set_octaves(3);
    let mut h = Vec::with_capacity((size * size) as usize);
    let mut alb = Vec::with_capacity((size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            let (u, v) = (x as f32 / size as f32, y as f32 / size as f32);
            let a = tile_noise(&n1, u, v, 2.5);
            let b = tile_noise(&n2, u, v, 9.0);
            let pebble = (b * 3.0).max(0.0).powf(2.0);
            let height = a * 0.6 + pebble;
            h.push(height);
            let k = (0.82 + a * 0.25 + pebble * 0.25).clamp(0.4, 1.0);
            let g = (k * 255.0) as u8;
            alb.push([g, (g as f32 * 0.98) as u8, (g as f32 * 0.95) as u8, 255]);
        }
    }
    let nrm = normal_from_height(size, &h, 3.0);
    (images.add(image_with_mips(size, alb, true)), images.add(image_with_mips(size, nrm, false)))
}

/// Weathered wooden planks for walls and floors.
pub fn plank_textures(images: &mut Assets<Image>) -> (Handle<Image>, Handle<Image>) {
    let size = 256u32;
    let grain = Fbm::<Perlin>::new(21).set_octaves(4);
    let mut h = Vec::new();
    let mut alb = Vec::new();
    let planks = 6.0;
    for y in 0..size {
        for x in 0..size {
            let (u, v) = (x as f32 / size as f32, y as f32 / size as f32);
            let pu = u * planks;
            let plank = pu.floor();
            let f = pu.fract();
            let gap = if !(0.03..=0.97).contains(&f) { 1.0 } else { 0.0 };
            let g = tile_noise(&grain, u * 0.2 + plank * 0.37, v, 6.0);
            let streak = (tile_noise(&grain, u, v * 0.15, 14.0) * 0.5 + 0.5).powf(3.0);
            let tone = 0.5 + 0.12 * ((plank * 12.9898).sin() * 43758.5453).fract() + g * 0.12 - streak * 0.18;
            let (r, gg, b) = if gap > 0.0 { (0.05, 0.04, 0.03) } else { (0.48 * tone, 0.38 * tone, 0.27 * tone) };
            alb.push([(r * 255.0) as u8, (gg * 255.0) as u8, (b * 255.0) as u8, 255]);
            h.push(if gap > 0.0 { -1.0 } else { g * 0.3 - streak * 0.2 });
        }
    }
    let nrm = normal_from_height(size, &h, 2.5);
    (images.add(image_with_mips(size, alb, true)), images.add(image_with_mips(size, nrm, false)))
}

/// Mortared stone blocks for foundations.
pub fn stone_textures(images: &mut Assets<Image>) -> (Handle<Image>, Handle<Image>) {
    let size = 256u32;
    let n = Fbm::<Perlin>::new(31).set_octaves(4);
    let mut h = Vec::new();
    let mut alb = Vec::new();
    let rows = 4.0;
    for y in 0..size {
        for x in 0..size {
            let (u, v) = (x as f32 / size as f32, y as f32 / size as f32);
            let row = (v * rows).floor();
            let fu = (u * 3.0 + if row as i32 % 2 == 0 { 0.0 } else { 0.5 }).fract();
            let fv = (v * rows).fract();
            let mortar = !(0.04..=0.96).contains(&fu) || !(0.06..=0.94).contains(&fv);
            let s = tile_noise(&n, u, v, 5.0);
            let tone = 0.55 + s * 0.2 + 0.08 * ((row * 7.31 + (u * 3.0).floor() * 3.7).sin() * 1000.0).fract();
            let c = if mortar { [0.30, 0.29, 0.27] } else { [0.42 * tone, 0.41 * tone, 0.39 * tone] };
            alb.push([(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255]);
            h.push(if mortar { -0.8 } else { s * 0.5 });
        }
    }
    let nrm = normal_from_height(size, &h, 2.0);
    (images.add(image_with_mips(size, alb, true)), images.add(image_with_mips(size, nrm, false)))
}
