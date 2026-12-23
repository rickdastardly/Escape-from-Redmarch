//! A small KTX2 writer for the block formats this tool produces, with mip chains, cubemaps
//! and zstd supercompression. Follows the Khronos KTX 2.0 spec (and passes `ktx validate`).

use anyhow::{Result, ensure};
use rayon::prelude::*;
use std::{io::Write, path::Path};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format {
    Bc7Srgb,
    Bc7Unorm,
    Bc4Unorm,
    Bc5Unorm,
    Bc6hUfloat,
}

impl Format {
    fn vk(self) -> u32 {
        match self {
            Format::Bc7Srgb => 146,
            Format::Bc7Unorm => 145,
            Format::Bc4Unorm => 139,
            Format::Bc5Unorm => 141,
            Format::Bc6hUfloat => 143,
        }
    }

    fn block_bytes(self) -> u8 {
        if self == Format::Bc4Unorm { 8 } else { 16 }
    }

    /// The Data Format Descriptor KTX2 needs to describe the blocks.
    fn dfd(self) -> Vec<u8> {
        // (colour model, transfer function, samples as (bit offset, bit length - 1, channel, lower, upper))
        let (model, transfer, samples): (u8, u8, Vec<(u16, u8, u8, u32, u32)>) = match self {
            Format::Bc7Srgb => (134, 2, vec![(0, 127, 0, 0, u32::MAX)]),
            Format::Bc7Unorm => (134, 1, vec![(0, 127, 0, 0, u32::MAX)]),
            Format::Bc4Unorm => (131, 1, vec![(0, 63, 0, 0, u32::MAX)]),
            Format::Bc5Unorm => (132, 1, vec![(0, 63, 0, 0, u32::MAX), (64, 63, 1, 0, u32::MAX)]),
            // Float samples: the range is 0.0 to 1.0 written as f32 bits.
            Format::Bc6hUfloat => (133, 1, vec![(0, 127, 0x80, 0, 1f32.to_bits())]),
        };
        let block_size = 24 + 16 * samples.len() as u16;
        let mut d = Vec::new();
        d.extend((4 + block_size as u32).to_le_bytes()); // dfdTotalSize
        d.extend(0u32.to_le_bytes()); // vendorId + descriptorType
        d.extend(2u16.to_le_bytes()); // versionNumber
        d.extend(block_size.to_le_bytes());
        d.extend([model, 1 /* BT.709 primaries */, transfer, 0 /* straight alpha */]);
        d.extend([3, 3, 0, 0]); // 4x4 texel blocks
        d.extend([self.block_bytes(), 0, 0, 0, 0, 0, 0, 0]); // bytes per block
        for (offset, length, channel, lower, upper) in samples {
            d.extend(offset.to_le_bytes());
            d.extend([length, channel, 0, 0, 0, 0]);
            d.extend(lower.to_le_bytes());
            d.extend(upper.to_le_bytes());
        }
        d
    }
}

/// Writes a KTX2 file. `levels[0]` is the full-size mip; for cubemaps each level holds the six
/// faces back to back in +X, -X, +Y, -Y, +Z, -Z order.
pub fn write(path: &Path, format: Format, width: u32, height: u32, faces: u32, levels: &[Vec<u8>]) -> Result<u64> {
    write_layers(path, format, width, height, 0, faces, levels)
}

/// Writes a 2D texture array: each level holds that mip of every layer, back to back.
pub fn write_array(path: &Path, format: Format, width: u32, height: u32, layers: u32, levels: &[Vec<u8>]) -> Result<u64> {
    write_layers(path, format, width, height, layers, 1, levels)
}

fn write_layers(path: &Path, format: Format, width: u32, height: u32, layers: u32, faces: u32, levels: &[Vec<u8>]) -> Result<u64> {
    let out = bytes(format, width, height, layers, faces, levels)?;
    // Write beside the target and rename, so an interrupted run never leaves half a texture.
    let tmp = path.with_extension("ktx2.part");
    std::fs::File::create(&tmp)?.write_all(&out)?;
    std::fs::rename(&tmp, path)?;
    Ok(out.len() as u64)
}

/// The whole file, for putting inside another one.
pub fn bytes(format: Format, width: u32, height: u32, layers: u32, faces: u32, levels: &[Vec<u8>]) -> Result<Vec<u8>> {
    ensure!(!levels.is_empty(), "no mip levels");
    let packed: Vec<Vec<u8>> = levels.par_iter().map(|l| zstd::encode_all(l.as_slice(), 17)).collect::<std::io::Result<_>>()?;

    let dfd = format.dfd();
    let mut kvd = Vec::new();
    let kv = b"KTXwriter\0tex_pipeline 0.1\0";
    kvd.extend((kv.len() as u32).to_le_bytes());
    kvd.extend(kv);
    kvd.resize(kvd.len().next_multiple_of(4), 0);

    let level_count = levels.len() as u32;
    let dfd_offset = 80 + 24 * level_count;
    let kvd_offset = dfd_offset + dfd.len() as u32;
    let data_start = (kvd_offset + kvd.len() as u32) as u64;

    // The smallest mip is stored first; the index still lists the largest first.
    let mut offsets = vec![0u64; levels.len()];
    let mut at = data_start;
    for i in (0..levels.len()).rev() {
        offsets[i] = at;
        at += packed[i].len() as u64;
    }

    let mut out = Vec::with_capacity(at as usize);
    out.extend([0xAB, b'K', b'T', b'X', b' ', b'2', b'0', 0xBB, b'\r', b'\n', 0x1A, b'\n']);
    let header = [format.vk(), 1 /* typeSize */, width, height, 0 /* depth */, layers, faces, level_count, 2 /* zstd */];
    for v in header {
        out.extend(v.to_le_bytes());
    }
    for v in [dfd_offset, dfd.len() as u32, kvd_offset, kvd.len() as u32] {
        out.extend(v.to_le_bytes());
    }
    out.extend([0u8; 16]); // no supercompression global data
    for i in 0..levels.len() {
        for v in [offsets[i], packed[i].len() as u64, levels[i].len() as u64] {
            out.extend(v.to_le_bytes());
        }
    }
    out.extend(&dfd);
    out.extend(&kvd);
    for i in (0..levels.len()).rev() {
        out.extend(&packed[i]);
    }
    Ok(out)
}
