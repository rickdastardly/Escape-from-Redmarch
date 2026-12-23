// Lakes: dark, still water with ripples the wind moves about. It's solid, not see-through, so
// that it mirrors the trees on the far bank like the puddles do; near the edge it takes on the
// colour of the mud under it.
//
// Every ripple fades out before it gets as small as a pixel, and the water turns that much
// duller instead, so it never glitters.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;

@if(PREPASS_PIPELINE)
import bevy_render::globals::Globals;
@else
import bevy_pbr::render::mesh_view_bindings::globals;

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;


const WAVES: i32 = 7;
/// Which way each set of ripples runs, how long it is in metres and how steep.
const WAVE = array<vec4<f32>, 7>(
    vec4<f32>(0.94, 0.34, 5.3, 0.010),
    vec4<f32>(0.71, 0.70, 3.1, 0.013),
    vec4<f32>(0.99, -0.12, 1.9, 0.016),
    vec4<f32>(0.42, 0.91, 1.17, 0.018),
    vec4<f32>(0.87, -0.49, 0.71, 0.020),
    vec4<f32>(0.80, 0.60, 0.43, 0.020),
    vec4<f32>(0.22, 0.98, 0.27, 0.018),
);

fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030) + vec2<f32>(0.13, 0.71));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x * 7.31);
}

/// Smooth noise, 0..1, one lump per unit.
fn lumps(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x);
    let b = mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(a, b, u.y);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;
    let px = max(length(dpdx(p)), length(dpdy(p)));
    let t = globals.time;
    // Metres of water here.
    let deep = max(in.uv.x, 0.0);

    // The wind only roughens some of it at once; between the gusts it lies nearly flat.
    let gust = lumps(p * 0.021 + vec2<f32>(t * 0.05, t * 0.017)) * 0.65 + lumps(p * 0.075 + vec2<f32>(t * 0.11, -t * 0.04)) * 0.35;
    let wind = mix(0.22, 1.0, smoothstep(0.36, 0.66, gust)) * mix(0.35, 1.0, smoothstep(0.05, 0.9, deep));
    // Bends the crests, so they don't run dead straight right across.
    let bend = vec2<f32>(lumps(p * 0.31 + vec2<f32>(7.0, 2.0)), lumps(p * 0.31 + vec2<f32>(31.0, 12.0))) * 2.4;

    var slope = vec2<f32>(0.0);
    var lost = 0.0;
    for (var i = 0; i < WAVES; i++) {
        let w = WAVE[i];
        let k = 6.2832 / w.z;
        let kept = 1.0 - smoothstep(0.12, 0.38, px / w.z);
        lost += (1.0 - kept) * w.w;
        if (kept > 0.0) {
            // Water waves go as fast as their length lets them.
            slope += w.xy * cos(dot(p + bend, w.xy) * k + t * sqrt(9.8 * k) * 0.8 + f32(i) * 1.7) * w.w * kept;
        }
    }
    slope *= wind;

    let shallow = 1.0 - smoothstep(0.0, 0.85, deep);
    let colour = mix(vec3<f32>(0.011, 0.019, 0.017), vec3<f32>(0.062, 0.050, 0.031), shallow * shallow);

    pbr_input.N = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    pbr_input.material.base_color = vec4<f32>(colour, 1.0);
    pbr_input.material.perceptual_roughness = 0.07 + min(lost * wind * 1.6, 0.16);
    pbr_input.material.metallic = 0.0;
    // As water is: hardly a mirror looking down, nearly all of one across it.
    pbr_input.material.reflectance = vec3<f32>(0.36);

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    return out;
}
