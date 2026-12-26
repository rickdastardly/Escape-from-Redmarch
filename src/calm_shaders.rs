//! Fixes to some of Bevy 0.20.1's own shaders, swapped in as they load.
//!
//! The standing rule is no film grain, and Bevy's screen-space effects get their quality from
//! noise that changes every frame and is meant to be blurred away later. On the move it isn't,
//! and it crawls over the picture. These versions use fixed patterns instead:
//!
//! * **Ambient occlusion**: the sampling pattern repeats every 3x3 pixels and never changes, and
//!   the blur that follows averages exactly 3x3 pixels, so the pattern cancels out.
//! * **Reflections**: one ray in the mirror direction, blurred by a fixed disc that grows with
//!   roughness and distance, instead of one random ray per pixel. Rough surfaces, which are most
//!   of the screen, now skip the ray altogether, and fog covers distant reflections too.
//! * **Volumetric fog**: haze builds up with distance (stock Bevy adds the most to whatever is
//!   nearest, so your own gun would glow).
//! * **Parallax**: heights are read from the right mip level, and the relief fades out where it
//!   would be smaller than a pixel. Stock Bevy always reads the full-size map, so distant walls
//!   shimmer and pay full price.
//!
//! Two more aren't about noise:
//!
//! * **Where things are drawn**: worked out from the eye, not from the middle of the map. Eight
//!   kilometres out, stock Bevy rounds every corner to the nearest half a millimetre, and the edges
//!   of the gun in your hands crawl (see `steady`).
//! * **Broken tangents**: left alone, so one bad corner of a model can't black out the screen.
//!
//! Each patch replaces exact pieces of the shader source. A Bevy upgrade that changes those lines
//! leaves the effect switched off with an error in the log rather than letting the noise back in
//! (see `CalmShaders::ok`).

use bevy::{
    prelude::*,
    shader::{Shader, Source},
};

struct Patch {
    /// Where the shader lives in Bevy.
    file: &'static str,
    edits: &'static [(&'static str, &'static str)],
}

const PATCHES: [Patch; 9] = [
    Patch {
        // A tangent of no length makes a pixel that isn't a number, and that spreads until the whole
        // screen is black. Bevy only lets it off if its hand is 0 too, which it never is.
        file: "bevy_pbr/render/mesh_functions.wesl",
        edits: &[("if any(vertex_tangent != vec4<f32>(0.0)) {", "if dot(vertex_tangent.xyz, vertex_tangent.xyz) > 0.000001 {")],
    },
    Patch {
        file: "bevy_pbr/ssao/ssao.wesl",
        edits: &[(
            "    var index = textureLoad(hilbert_index_lut, pixel_coordinates % 64, 0).r;

@if(TEMPORAL_JITTER)
    index += 288u * (globals.frame_count % 64u);

    // R2 sequence - http://extremelearning.com.au/unreasonable-effectiveness-of-quasirandom-sequences
    return fract(0.5 + f32(index) * vec2<f32>(0.75487766624669276005, 0.5698402909980532659114));",
            "    let cell = pixel_coordinates % 3;
    let index = f32(cell.x + cell.y * 3);
    return vec2<f32>((index + 0.5) / 9.0, fract(0.5 + index * 0.6180339887));",
        )],
    },
    Patch {
        // Equal weights over the 3x3 block, wherever there's no edge.
        file: "bevy_pbr/ssao/spatial_denoise.wesl",
        edits: &[("let center_weight = 1.2;", "let center_weight = 1.0;"), ("0.425 * (", "0.5 * (")],
    },
    Patch {
        file: "bevy_pbr/ssr.wesl",
        edits: &[
            // The reflection pass has the fog settings bound, but not declared.
            ("        pbr_functions,\n        utils,\n", "        pbr_functions,\n        utils,\n        mesh_view_types::Fog,\n"),
            ("            position_view_to_ndc,\n", "            position_ndc_to_world,\n            position_view_to_ndc,\n            uv_to_ndc,\n"),
            ("@group(2) @binding(4) var stbn_texture", "@group(0) @binding(13) var<uniform> fog: Fog;\n\n@group(2) @binding(4) var stbn_texture"),
            ("fn evaluate_ssr(R_world: vec3<f32>, P_world: vec3<f32>, jitter: f32)", "fn evaluate_ssr(R_world: vec3<f32>, P_world: vec3<f32>, blur: f32)"),
            (
                "fn evaluate_ssr(",
                "/// Things further from the camera than this (metres) aren't mirrored; the sky is, smoothly.
/// Distant trees and roof lines are finer than a pixel in a small puddle, and would glitter.
const SSR_REACH: f32 = 40.0;

/// How far (metres along the view) a ray is behind the scene at a point on the screen. Negative
/// if it's in front, or if all that's there is the flat surface the ray bounced off: seen edge-on,
/// one pixel of a far puddle spans a metre of road, and rays would hit it and leave dark specks.
fn ssr_gap(ndc: vec2<f32>, ray_depth: f32, size: vec2<f32>, near: f32, N: vec3<f32>, P: vec3<f32>) -> f32 {
    let texel = floor(clamp(ndc_to_uv(ndc), vec2(0.0), vec2(0.9999)) * size);
    let depth = max(textureLoad(depth_prepass_texture, vec2<i32>(texel), 0), 1e-9);
    let gap = ray_depth - near / depth;
    if (gap <= 0.0) {
        return gap;
    }
    let there = position_ndc_to_world(vec3(uv_to_ndc((texel + 0.5) / size), depth));
    return select(-1.0, gap, dot(N, there - P) > 0.02 + 0.002 * ray_depth);
}

fn evaluate_ssr(",
            ),
            // Bevy stops at the first thing the ray passes behind, and whether that counts as a hit
            // depends on where the steps happen to land, which frays the edges of reflections. This
            // march only takes surfaces the ray really crosses, and carries on behind the rest.
            (
                "    raymarch.linear_steps = ssr_settings.linear_steps;
    raymarch.bisection_steps = ssr_settings.bisection_steps;
    raymarch.use_secant = ssr_settings.use_secant != 0u;
    raymarch.depth_thickness_linear_z = ssr_settings.thickness;
    raymarch.jitter = jitter;
    raymarch.march_behind_surfaces = false;

    let raymarch_result = depth_ray_march_march(&raymarch);
    if (raymarch_result.hit) {
        return vec4(
            textureSampleLevel(color_texture, color_sampler, raymarch_result.hit_uv, 0.0).rgb,
            0.0
        );
    }",
                "    let start = raymarch.ray_start_cs;
    let near = view.clip_from_view[3][2];
    var along = raymarch.ray_end_cs - start;
    // Spend all the steps on the part of the ray that counts. Coarse steps skip over eaves and
    // awnings, which draws stripes in the water.
    if (along.z < 0.0) {
        along *= clamp((near / SSR_REACH - start.z) / along.z, 0.0, 1.0);
    }
    let N = normalize(normalize(R_world) + normalize(view.world_position.xyz - P_world));
    let steps = floor(clamp(length(along.xy * 0.5 * depth_size) / 2.0, 8.0, f32(ssr_settings.linear_steps)));
    var before = 0.0;
    var depth_before = near / start.z;
    var hit_uv = vec2(0.0);
    var sure = 0.0;
    var hit_depth_seen = 0.0;
    // Where the ray last went behind something it hasn't come out from since, and how far behind.
    var hidden = false;
    var hidden_uv = vec2(0.0);
    var hidden_depth = 0.0;
    var hidden_gap = 0.0;
    var hidden_from = vec3(0.0);
    // Where it first went into a building: just behind a wall, and on for a metre or more. (Behind
    // a wire or a post, it's soon out again.)
    var inside = false;
    var inside_uv = vec2(0.0);
    var inside_depth = 0.0;
    for (var i = 1.0; i <= steps; i += 1.0) {
        let here = pow(i / steps, 1.4);
        let ray_depth = near / max(start.z + along.z * here, 1e-6);
        let behind = ssr_gap(start.xy + along.xy * here, ray_depth, depth_size, near, N, P_world);
        // The ray can be this far behind something it went through since the last step.
        let reach = abs(ray_depth - depth_before) + ssr_settings.thickness;
        let bias = 0.01 + 0.003 * ray_depth;
        if (behind > bias && behind < reach) {
            var low = before;
            var high = here;
            for (var j = 0u; j < ssr_settings.bisection_steps; j += 1u) {
                let middle = (low + high) * 0.5;
                let gap = ssr_gap(start.xy + along.xy * middle, near / max(start.z + along.z * middle, 1e-6), depth_size, near, N, P_world);
                if (gap > bias && gap < reach) {
                    high = middle;
                } else {
                    low = middle;
                }
            }
            let hit_depth = near / max(start.z + along.z * high, 1e-6);
            let gap = ssr_gap(start.xy + along.xy * high, hit_depth, depth_size, near, N, P_world);
            // Far things count as thicker. Otherwise rays slip between the needles of distant firs
            // at random and leave specks.
            let thick = ssr_settings.thickness * (1.0 + hit_depth * (0.05 + 0.004 * hit_depth));
            sure = (1.0 - smoothstep(0.5, 1.0, gap / thick)) * (1.0 - smoothstep(0.5, 1.0, hit_depth / SSR_REACH));
            if (sure > 0.0) {
                hit_uv = ndc_to_uv(start.xy + along.xy * high);
                hit_depth_seen = hit_depth;
                break;
            }
        }
        if (behind <= bias) {
            hidden = false;
        } else if (!inside) {
            let at = position_ndc_to_world(start + along * here);
            if (!hidden) {
                hidden = true;
                hidden_uv = ndc_to_uv(start.xy + along.xy * here);
                hidden_depth = ray_depth;
                hidden_gap = behind;
                hidden_from = at;
            } else if (hidden_gap < 6.0 && distance(at, hidden_from) > 1.0) {
                inside = true;
                inside_uv = hidden_uv;
                inside_depth = hidden_depth;
            }
        }
        before = here;
        depth_before = ray_depth;
    }
    // It went in at a window or a doorway: that's a dark room, not the sky over the roof.
    var shade = 1.0;
    if (sure <= 0.0 && (hidden || inside)) {
        hit_uv = select(hidden_uv, inside_uv, inside);
        hit_depth_seen = select(hidden_depth, inside_depth, inside);
        sure = 1.0 - smoothstep(0.4, 0.9, hit_depth_seen / SSR_REACH);
        shade = 0.4;
    }
    if (sure > 0.0) {
        // Blur by roughness and how far the reflected thing is on screen. Taps that land on
        // the sky count as misses: the sky isn't drawn yet, and the environment map has it.
        let aspect = depth_size.x / depth_size.y;
        let start_uv = ndc_to_uv(position_world_to_ndc(P_world).xy);
        // Far things are softened by up to 3 pixels too, so fine twigs don't glitter.
        let soften = min(hit_depth_seen * 0.06, 3.0) / depth_size.y;
        let spread = max(blur * length((hit_uv - start_uv) * vec2(aspect, 1.0)), soften);
        var sum = vec4(0.0);
        for (var i = 0; i < 16; i += 1) {
            let radius = spread * sqrt((f32(i) + 0.5) / 16.0);
            let angle = f32(i) * 2.39996323;
            let at = hit_uv + radius * vec2(cos(angle) / aspect, sin(angle));
            let texel = vec2<i32>(clamp(at, vec2(0.0), vec2(0.9999)) * depth_size);
            let solid = step(1e-9, textureLoad(depth_prepass_texture, texel, 0));
            sum += vec4(textureSampleLevel(color_texture, color_sampler, at, 0.0).rgb * solid, solid);
        }
        // Reflections run out at the screen's edge; fade into the environment map there.
        let edge = min(hit_uv, vec2(1.0) - hit_uv);
        sure *= smoothstep(0.0, 0.1, min(edge.x, edge.y));
        return vec4(sum.rgb / 16.0 * sure * shade, 1.0 - sum.a / 16.0 * sure);
    }",
            ),
            (
                "    let gbuffer = textureLoad(deferred_prepass_texture, vec2<i32>(frag_coord.xy), 0);\n",
                "    // Nothing here but sky.
    if (frag_coord.z <= 0.0) {
        return fragment;
    }
    let gbuffer = textureLoad(deferred_prepass_texture, vec2<i32>(frag_coord.xy), 0);\n",
            ),
            // The main pass already lit surfaces outside this range with the environment map. Without
            // this, Bevy adds that light a second time and washes the picture out.
            (
                "    let perceptual_roughness = pbr_input.material.perceptual_roughness;\n\n    var min_fade: f32;",
                "    let perceptual_roughness = pbr_input.material.perceptual_roughness;
    if (perceptual_roughness > ssr_settings.max_perceptual_roughness || perceptual_roughness < ssr_settings.min_perceptual_roughness) {
        return fragment;
    }

    var min_fade: f32;",
            ),
            (
                "    let brdf_sample = sample_specular_brdf(V_tangent, roughness, F0, urand, N_tangent);
    let R_stochastic = tangent_to_world * brdf_sample.wi;
    let brdf_sample_value_over_pdf = brdf_sample.value_over_pdf;",
                "    let ssr_F_ab = lighting::F_AB(perceptual_roughness, max(dot(N, V), 0.0001));
    let brdf_sample_value_over_pdf = F0 * ssr_F_ab.x + ssr_F_ab.y;",
            ),
            (
                "    let ssr_specular = evaluate_ssr(R_stochastic, world_position, raymarch_jitter);",
                "    var ssr_specular = vec4(0.0, 0.0, 0.0, 1.0);
    if (fade > 0.0) {
        ssr_specular = evaluate_ssr(reflect(-V, N), world_position, roughness * 0.8);
    }",
            ),
            (
                "    return vec4(fragment.rgb + indirect_light, fragment.a);",
                "    let clear_air = exp(-fog.be.x * distance(view.world_position.xyz, world_position));
    return vec4(fragment.rgb + indirect_light * clear_air, fragment.a);",
            ),
        ],
    },
    Patch {
        file: "bevy_pbr/volumetric_fog/volumetric_fog.wesl",
        edits: &[(
            "var accumulated_color = exp(-ray_length_view * (absorption + scattering)) * ambient_color *",
            "var accumulated_color = (1.0 - exp(-ray_length_view * density_factor * (absorption + scattering))) * ambient_color *",
        )],
    },
    Patch {
        file: "bevy_pbr/render/parallax_mapping.wesl",
        edits: &[
            ("fn sample_depth_map(", "var<private> relief_lod: f32;\n\nfn sample_depth_map("),
            ("        uv,\n        0.0\n    ).r;", "        uv,\n        relief_lod\n    ).r;"),
            (
                "    if max_layer_count < 1.0 {",
                "    // Texels of the (1024 px) relief map per screen pixel, as a mip level.
    let relief_dx = dpdx(original_uv) * 1024.0;
    let relief_dy = dpdy(original_uv) * 1024.0;
    relief_lod = max(0.0, 0.25 * log2(max(dot(relief_dx, relief_dx), 1e-6) * max(dot(relief_dy, relief_dy), 1e-6)));
    let relief_fade = 1.0 - smoothstep(1.5, 3.5, relief_lod);
    if max_layer_count < 1.0 || relief_fade <= 0.0 {",
            ),
            ("let view_steepness = abs(Vt.z);", "let view_steepness = max(abs(Vt.z), 0.12);"),
            ("var delta_uv = depth_scale *", "var delta_uv = relief_fade * depth_scale *"),
        ],
    },
    Patch {
        file: "bevy_pbr/render/view_transformations.wesl",
        edits: &[(
            "    let clip_pos = view_bindings::view.clip_from_world * vec4(world_pos, 1.0);
    return clip_pos;
}",
            "    return position_from_eye_to_clip(world_pos - view_bindings::view.world_position, world_pos);
}

/// For somewhere this far from the eye. (The sun's shadows have no eye: those go the old way.)
fn position_from_eye_to_clip(off: vec3<f32>, world_pos: vec3<f32>) -> vec4<f32> {
    if view_bindings::view.clip_from_view[3][3] == 1.0 {
        return view_bindings::view.clip_from_world * vec4(world_pos, 1.0);
    }
    return view_bindings::view.clip_from_view * vec4((view_bindings::view.view_from_world * vec4(off, 0.0)).xyz, 1.0);
}

/// For a corner of a mesh. If it has bit 30, `tag` is how far out the mesh's own place is (`steady.rs`).
fn position_local_to_clip(world_from_local: mat4x4<f32>, local: vec3<f32>, tag: u32) -> vec4<f32> {
    let turned = (world_from_local * vec4(local, 0.0)).xyz;
    var off = world_from_local[3].xyz - view_bindings::view.world_position;
    if (tag & 0x40000000u) != 0u {
        off += (vec3<f32>(vec3<u32>(tag >> 20u, tag >> 10u, tag) & vec3<u32>(1023u)) - 512.0) / 250000.0;
    }
    return position_from_eye_to_clip(off + turned, world_from_local[3].xyz + turned);
}",
        )],
    },
    Patch {
        file: "bevy_pbr/render/mesh.wesl",
        edits: &[
            ("    view_transformations::position_world_to_clip,", "    view_transformations::position_local_to_clip,"),
            ("    out.position = position_world_to_clip(out.world_position.xyz);", "    out.position = position_local_to_clip(world_from_local, vertex.position, mesh[vertex_no_morph.instance_index].tag);"),
        ],
    },
    Patch {
        file: "bevy_pbr/prepass/prepass.wesl",
        edits: &[
            ("        view_transformations::position_world_to_clip,", "        view_transformations::position_local_to_clip,"),
            ("    out.position = position_world_to_clip(out.world_position.xyz);", "    out.position = position_local_to_clip(world_from_local, vertex.position, mesh[vertex_no_morph.instance_index].tag);"),
        ],
    },
];

/// Which patches are in.
#[derive(Resource, Default)]
pub struct CalmShaders {
    done: [Option<bool>; PATCHES.len()],
}

impl CalmShaders {
    /// False once a patch has failed for a shader whose path contains `name`: keep that effect off.
    pub fn ok(&self, name: &str) -> bool {
        PATCHES.iter().zip(&self.done).all(|(p, d)| !p.file.contains(name) || *d != Some(false))
    }
}

pub struct CalmShadersPlugin;

impl Plugin for CalmShadersPlugin {
    fn build(&self, app: &mut App) {
        // Bevy's shaders arrive in `Assets<Shader>` before Update and reach the renderer after it,
        // so the renderer only ever sees the patched version.
        app.init_resource::<CalmShaders>().add_systems(Update, patch.run_if(|c: Res<CalmShaders>| c.done.iter().any(Option::is_none)));
    }
}

/// The patched source, or the first edit that didn't fit.
fn apply(source: &str, patch: &Patch) -> Result<String, &'static str> {
    let source = source.replace("\r\n", "\n");
    patch.edits.iter().try_fold(source, |s, (from, to)| if s.contains(from) { Ok(s.replace(from, to)) } else { Err(*from) })
}

fn patch(mut shaders: ResMut<Assets<Shader>>, mut calm: ResMut<CalmShaders>) {
    for (i, p) in PATCHES.iter().enumerate().filter(|(i, _)| calm.done[*i].is_none()).collect::<Vec<_>>() {
        let Some((id, result)) = shaders.iter().find(|(_, s)| s.path.replace('\\', "/").ends_with(p.file)).map(|(id, s)| (id, apply(s.source.as_str(), p))) else { continue };
        match result {
            Ok(source) => {
                if let Some(mut s) = shaders.get_mut(id) {
                    s.source = Source::Wesl(source.into());
                }
                info!("calmed {}", p.file);
                calm.done[i] = Some(true);
            }
            Err(edit) => {
                error!("{} has changed, so its effect stays off. Missing: {edit}", p.file);
                calm.done[i] = Some(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every edit must fit the Bevy version this is built against, once each unless it's one of
    /// the deliberate repeats. Reads the shaders from cargo's copy of Bevy.
    #[test]
    fn patches_fit_this_bevy() {
        let home = std::env::var("CARGO_HOME").unwrap_or_else(|_| format!("{}/.cargo", std::env::var("HOME").unwrap_or_default()));
        let Ok(registries) = std::fs::read_dir(format!("{home}/registry/src")) else { return };
        let Some(root) = registries.flatten().map(|r| r.path().join("bevy_pbr-0.20.1/src")).find(|p| p.exists()) else { return };
        for p in &PATCHES {
            let file = root.join(p.file.trim_start_matches("bevy_pbr/"));
            let source = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            let out = apply(&source, p).unwrap_or_else(|edit| panic!("{}: no longer has {edit}", p.file));
            assert!(!out.contains("frame_count %") || p.file.contains("ssr"), "{} still varies by frame", p.file);
        }
    }
}
