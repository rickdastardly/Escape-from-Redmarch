// Grass (src/grass.rs). Every corner of a blade starts at its foot; this puts it where it belongs:
// bent the way the blade leans, turned to face you, never thinner than a pixel, moved by the wind
// and out of the way of your boots. Blades too many for how far off they are sink into the
// ground. The colours are worked out as the ground's own (terrain.wesl) and change little from
// blade to blade in the distance, so a meadow never glitters.
import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
    pbr_fragment::pbr_input_from_standard_material,
};

@if(PREPASS_PIPELINE)
import bevy_render::globals::Globals;
@else
import bevy_pbr::render::mesh_view_bindings::globals;

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;


// x: what distances are multiplied by. y: how far out grass grows.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> reach: vec4<f32>;

/// All blades stand up to here.
const FULL: f32 = 10.0;

fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030) + vec2<f32>(0.13, 0.71));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x * 7.31);
}

fn lumps(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x);
    let b = mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(a, b, u.y);
}

/// How far the wind pushes a blade at `p` over, as a share of its height.
fn wind(p: vec2<f32>, odd: f32, time: f32) -> vec2<f32> {
    // (weather.rs packs how windy it is into the frame count; 0.4 is an ordinary breeze.)
    let blow = 0.55 + 1.12 * f32((globals.frame_count >> 16u) & 255u) / 255.0;
    let along = vec2<f32>(0.88, 0.47);
    // Gusts cross the meadow; each blade shivers a little by itself.
    let gust = sin(dot(p, vec2<f32>(0.31, 0.19)) - time * 1.15) * 0.5 + sin(dot(p, vec2<f32>(0.83, -0.36)) - time * 1.9) * 0.25;
    let shiver = sin(time * (3.1 + odd * 1.7) + odd * 40.0) * 0.045;
    return (along * (0.12 + 0.17 * gust) + vec2<f32>(-along.y, along.x) * shiver + along * shiver) * blow;
}

/// Where this corner of the blade is: `t` of the way up, `side` of its middle.
fn place(foot: vec3<f32>, lean: vec3<f32>, tall: f32, side: f32, t: f32, odd: f32, half_wide: f32, right: vec3<f32>, time: f32) -> vec3<f32> {
    let bow = lean.xz + wind(foot.xz, odd, time);
    // It bows more towards the tip, and so doesn't reach as high.
    let over = min(dot(bow, bow), 1.0);
    let up = tall * t * (1.0 - 0.38 * over * t);
    let at = foot + vec3<f32>(bow.x, 0.0, bow.y) * tall * t * t * 0.78 + vec3<f32>(0.0, up, 0.0);
    return at + right * side * half_wide * (1.0 - t * 0.55);
}

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let in = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    var foot = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(in.position, 1.0)).xyz;
    let rank = floor(in.uv_b.y / 4096.0) / 4095.0;
    let odd = fract(in.uv_b.y / 4096.0);
    let to = view.world_position.xyz - foot;
    let d = length(to);
    let far = d * reach.x;

    // --- how much of it stands ---
    let standing = pow(FULL / max(far, FULL), 1.78);
    // (The last few to go shrink over a stretch of ground, so none of them pops.)
    let grown = clamp((standing * 1.0 - rank) / max(standing * 0.22, 1e-3), 0.0, 1.0) * select(1.0, 0.0, rank > standing);
    let shown = select(grown, 1.0, far <= FULL) * (1.0 - smoothstep(reach.y * 0.72, reach.y * 0.98, far));
    var tall = in.uv_b.x * shown;
    var lean = in.normal;

    // Your boots, or your belly, push it aside.
    let low = 1.0 - smoothstep(0.5, 1.1, to.y);
    let under = (1.0 - smoothstep(0.12, mix(0.62, 1.7, low), length(to.xz))) * (1.0 - smoothstep(1.9, 2.6, to.y));
    let out_of_the_way = -to.xz / max(length(to.xz), 0.05);
    lean = vec3<f32>(lean.x + out_of_the_way.x * under * 1.1, lean.y, lean.z + out_of_the_way.y * under * 1.1);
    tall *= 1.0 - 0.72 * under;

    // --- how wide ---
    let pixel = 2.0 * d / (view.clip_from_view[1][1] * view.viewport.w);
    let own = mix(0.0036, 0.0058, fract(odd * 7.0)) / sqrt(max(standing, 0.05));
    // (A sunken blade has no width either.)
    let half_wide = max(own, pixel * 0.62) * smoothstep(0.0, 0.25, shown);
    let facing = normalize(vec3<f32>(to.x, 0.0, to.z) + vec3<f32>(1e-4, 0.0, 0.0));
    let right = vec3<f32>(facing.z, 0.0, -facing.x);

    let t = in.uv.y;
    let at = place(foot, lean, tall, in.uv.x, t, odd, half_wide, right, globals.time);
    out.world_position = vec4<f32>(at, 1.0);
    out.position = position_world_to_clip(at);
    out.uv = vec2<f32>(t, odd);
    out.uv_b = vec2<f32>(foot.x, foot.z);

    // Lit nearly as the ground is, a little rounder close to.
    let round = 1.0 - smoothstep(4.0, 22.0, d);
    let normal = normalize(vec3<f32>(0.0, 1.0, 0.0) + (facing * 0.28 + right * in.uv.x * 0.32) * round + vec3<f32>(lean.x, 0.0, lean.z) * 0.25 * round);
@if(PREPASS_PIPELINE) {
@if(NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
    out.world_normal = normal;
}
@if(MOTION_VECTOR_PREPASS)
    out.previous_world_position = vec4<f32>(place(foot, lean, tall, in.uv.x, t, odd, half_wide, right, globals.time - globals.delta_time), 1.0);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.unclipped_depth = out.position.z;
}
@else {
    out.world_normal = normal;
}
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let t = in.uv.x;
    let odd = in.uv.y;
    let p = in.uv_b;
    let d = distance(in.world_position.xyz, view.world_position.xyz);

    // --- the ground's own shade here (terrain.wesl) ---
    let drift = lumps(p * 0.23 + vec2<f32>(17.0, 5.0));
    let broad = lumps(p * 0.043 + vec2<f32>(3.0, 9.0));
    let scruff = lumps(p * 0.37 + vec2<f32>(29.0, 13.0)) * 0.6 + lumps(p * 1.3 + vec2<f32>(2.0, 19.0)) * 0.4;
    var colour = vec3<f32>(0.0670, 0.0695, 0.0320) * (0.78 + 0.26 * broad + 0.18 * drift);
    colour *= mix(vec3<f32>(1.0), vec3<f32>(1.24, 1.05, 0.74), smoothstep(0.32, 0.72, broad * 0.6 + scruff * 0.4));

    // Some blades are straw, some fresh, and all are darkest at the foot: close to, that is.
    let near = 1.0 - smoothstep(7.0, 30.0, d);
    let straw = smoothstep(0.70, 0.98, fract(odd * 13.0));
    let fresh = 1.0 - smoothstep(0.0, 0.4, fract(odd * 13.0));
    let own = mix(mix(vec3<f32>(1.0), vec3<f32>(2.1, 1.62, 1.35), straw * 0.8), vec3<f32>(0.86, 1.16, 0.80), fresh * 0.7);
    colour *= mix(vec3<f32>(1.06), own * mix(0.62, 1.34, t), 0.18 + 0.82 * near);

    pbr_input.material.base_color = vec4<f32>(colour, 1.0);
    pbr_input.material.perceptual_roughness = 1.0;
    pbr_input.material.metallic = 0.0;
    pbr_input.material.reflectance = vec3<f32>(0.04);
    pbr_input.N = normalize(in.world_normal);
    pbr_input.world_normal = pbr_input.N;
    pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * mix(0.42, 1.0, mix(0.75, smoothstep(0.0, 0.7, t), near));

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    return out;
}
