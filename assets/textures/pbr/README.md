# 4K PBR sets

46 CC0 sets from Poly Haven and ambientCG (credits in `CREDITS.md`, list in `manifest.json`), plus
the overcast sky in `../sky/` and the wear map `../grunge.ktx2`. Built by `tools/tex_pipeline`.
`src/surface.rs` loads them; the town buildings, roads, pavements and yards use 11 of the sets.

Each folder holds zstd-supercompressed KTX2 files with full mip chains:

| File | Format | Contents | Load as |
|---|---|---|---|
| `albedo.ktx2` | BC7 sRGB | colour | colour (`is_srgb: true`) |
| `normal.ktx2` | BC5 | tangent-space X, Y, OpenGL (+Y) | data (`is_srgb: false`) |
| `orm.ktx2` | BC7 linear | AO (R), roughness (G), metallic (B) | data (`is_srgb: false`) |
| `depth.ktx2` | BC4, 1024 wide | depth for relief parallax: 0 is the surface, 1 the deepest joint | data (`is_srgb: false`) |

* Only the brick, concrete, asphalt and mud sets have `depth.ktx2` (23 of them). Broad bulges are
  flattened out so the whole depth range goes to joints and cracks. `relief` in
  `tools/tex_pipeline/themes.json` (and the manifest) is the real depth in metres.
* `surface::pbr_material(&asset_server, &surface::BRICK_WORN)` builds a `StandardMaterial` with the
  right settings (repeat sampling, anisotropy, relief parallax). To use another set, add a `Set4k`
  line with its folder name and how many metres one repeat covers. Meshes need tangents and UVs.
* Video memory at 4K: about 65 MB per set with mips (a quarter of uncompressed), so load what a
  place needs, not all 46. The Textures setting (4K, 2K, 1K) drops the largest mips.
* The asphalt sets are baked wet (darker, glossy, flatter normals). Set `wetness` in
  `tools/tex_pipeline/themes.json` to change that.
* Distant mips of rough, bumpy surfaces are slightly less glossy than the source, so they don't
  sparkle.
* `../grunge.ktx2` tiles, and is deliberately soft: blotches (R), rain streaks (G), low spots where
  water stands (B).
* `../sky/` has the sky picture (BC6H cube map, for `Skybox`) and its light, already filtered for
  `EnvironmentMapLight` (`_diffuse`, `_specular`).

## Rebuild

    cd tools/tex_pipeline
    cargo run --release -- build            # about 30 minutes, downloads a few GB
    cargo run --release -- preview          # contact sheets, to choose different sets
    cd ../.. && cargo test pbr -- --ignored # checks the game's Bevy loads every file

The sets (2.4 GB) are kept out of git by `.gitignore`; the tool regenerates them. Without them the
game falls back to its older, smaller textures.
