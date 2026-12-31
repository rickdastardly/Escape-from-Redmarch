// People: skin, cloth, leather and hair told apart by their colour, each with its own shine and
// wear (see skin.rs). Nothing here is finer than the pixels it's drawn with: the weave fades out
// before it could shimmer.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_bindings;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::mesh_functions::get_tag;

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

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> what: vec4<f32>;

@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;

/// How soaked things out in the weather are, 0 to 1 (packed by src/weather.rs).
fn soaked() -> f32 {
    return saturate((f32((globals.frame_count >> 8u) & 255u) / 255.0 - 0.45) / 0.5);
}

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
    var albedo = pbr_input.material.base_color.rgb;
    let ng = normalize(in.world_normal);
    var n = pbr_input.N;

    // This person's own numbers, each 0..1.
    var tag = 0u;
@if(VERTEX_OUTPUT_INSTANCE_INDEX) {
    tag = get_tag(in.instance_index);
    // (With this bit it's a pair of arms of your own, and says something else: see steady.rs.)
    tag = select(tag, 0u, (tag & 0x40000000u) != 0u);
}
    let own = vec4<f32>(f32(tag & 255u), f32((tag >> 6u) & 255u), f32((tag >> 12u) & 255u), f32((tag >> 16u) & 255u)) / 255.0;

    // Skin is warm and neither very dark nor washed out. On a head, all but the hair is.
    let grey = dot(albedo, vec3<f32>(0.30, 0.59, 0.11));
    let warm = (albedo.r - albedo.b) / max(albedo.r, 0.02);
    let ruddy = (albedo.r - albedo.g) / max(albedo.r, 0.02);
    var skin = smoothstep(0.32, 0.50, warm) * smoothstep(0.16, 0.30, ruddy) * smoothstep(0.05, 0.12, grey);
    skin *= mix(0.65, 1.0, what.x);

@if(VERTEX_UVS_A) {
    let uv = in.uv;
    let px = max(length(dpdx(uv)), length(dpdy(uv)));

    // Folds: the bumps stand out more, and where the cloth turns away there's shadow and dirt.
    let bent = n - ng * dot(n, ng);
    n = normalize(ng + bent * mix(1.65, 1.25, skin));
    let fold = 1.0 - smoothstep(0.55, 0.99, dot(n, ng));
    albedo *= 1.0 - fold * mix(0.42, 0.22, skin);
    pbr_input.diffuse_occlusion *= 1.0 - fold * 0.45;

    // Cloth: dyed a little differently, faded where it stands proud, and worn dirty.
    let cloth = 1.0 - skin;
    let dye = mix(vec3<f32>(0.80, 0.86, 0.94), vec3<f32>(1.16, 1.06, 0.92), own.x) * mix(0.74, 1.16, own.y);
    let faded = mix(albedo, vec3<f32>(grey), own.z * 0.35);
    let body = cloth * (1.0 - what.x);
    albedo = mix(albedo, faded * dye, body);
    let at = uv * 9.0 + own.xy * 40.0;
    let stain = lumps(at) * 0.5 + lumps(at * 2.7 + vec2<f32>(3.0, 8.0)) * 0.32 + lumps(at * 7.1) * 0.18;
    let dirty = smoothstep(mix(0.66, 0.50, own.w), 0.78, stain + fold * 0.12);
    albedo *= mix(vec3<f32>(1.0), vec3<f32>(0.52, 0.44, 0.34), dirty * mix(0.30, 0.75, body));
    // Wool and canvas catch the light at a glancing angle.
    let side = 1.0 - saturate(dot(n, pbr_input.V));
    albedo *= 1.0 + 0.45 * side * side * side * body;

    // Weave: ribs a couple of millimetres apart, gone before they're finer than a pixel.
    let ribs = 520.0;
    let seen = 1.0 - smoothstep(0.12, 0.38, px * ribs);
    var rough = 0.86 - 0.10 * lumps(at * 1.7);
    if (seen > 0.0) {
        let a = (uv.x + uv.y) * ribs * 6.2831853;
        let b = (uv.x - uv.y) * ribs * 6.2831853;
        let thread = sin(a) * (0.7 + 0.3 * sin(b * 0.5));
        albedo *= 1.0 + thread * 0.10 * seen * body;
        n = normalize(n + normalize(dpdx(in.world_position.xyz) + vec3<f32>(1e-6)) * cos(a) * 0.10 * seen * body);
    }
    // Leather, straps and buckles are the dark, colourless parts of a body.
    let hide = (1.0 - smoothstep(0.012, 0.045, grey)) * body;
    rough = mix(rough, 0.48, hide);

    // Skin: red where the blood's near, sweat on what faces the sky, and never one flat colour.
    let blood = lumps(uv * 23.0 + own.zw * 17.0) * 0.6 + lumps(uv * 61.0) * 0.4;
    albedo = mix(albedo, albedo * mix(vec3<f32>(0.90, 0.95, 0.97), vec3<f32>(1.10, 0.96, 0.92), blood), skin);
    let sweat = smoothstep(0.1, 0.8, n.y) * 0.16 + lumps(uv * 130.0) * 0.08;
    rough = mix(rough, 0.60 - sweat, skin);
    // Hair and beard lie in between.
    rough = mix(rough, 0.62, (1.0 - skin) * what.x);

    // Rain soaks into cloth from the shoulders down, in patches, and stands on skin.
    let wet = soaked();
    if (wet > 0.0) {
        let reached = wet * smoothstep(-0.55, 0.45, ng.y + (lumps(at * 1.9) - 0.5) * 1.1 + wet * 0.25);
        albedo *= 1.0 - reached * mix(0.12, 0.46, body);
        rough = mix(rough, rough * 0.70, reached);
    }

    pbr_input.material.perceptual_roughness = clamp(rough, 0.35, 0.95);
    pbr_input.material.reflectance = mix(vec3<f32>(0.30), vec3<f32>(0.42), max(skin, hide));
}

    pbr_input.material.base_color = vec4<f32>(albedo, pbr_input.material.base_color.a);
    pbr_input.N = n;

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    return out;
}
