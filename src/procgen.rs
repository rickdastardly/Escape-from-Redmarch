//! Procedural meshes and textures. These stand in for authored art: swap any of them for
//! glTF models or texture files without touching gameplay code.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::f32::consts::TAU;

pub fn lin(r: f32, g: f32, b: f32) -> [f32; 4] {
    Color::srgb(r, g, b).to_linear().to_f32_array()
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
