// Trees and ferns in the wind (see src/sway.rs). Only the shape moves; what they're made of is left
// to the ordinary shader. A trunk bends from its foot, further the higher up you look, each tree in
// its own time and all of them as a gust goes through; its branches lift and drop on top of that.
import bevy_pbr::render::{
    mesh_functions,
    view_transformations::position_world_to_clip,
};

@if(PREPASS_PIPELINE)
import bevy_render::globals::Globals;
@else
import bevy_pbr::render::mesh_view_bindings::globals;

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@else
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};

@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;

// x: metres the top of a ten-metre trunk goes over. y: how far a branch lifts for each metre of its
// length. z: for ferns, how far a metre of frond goes over.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> how: vec4<f32>;

/// How far the wind has moved a point `off` from the foot of what's rooted at `foot`.
fn blown(foot: vec3<f32>, off: vec3<f32>, time: f32) -> vec3<f32> {
    // (weather.rs packs how windy it is into the frame count; 0.4 is an ordinary breeze.)
    let blow = f32((globals.frame_count >> 16u) & 255u) / 255.0;
    let power = 0.10 + 1.60 * blow * blow;
    let along = vec3<f32>(0.88, 0.0, 0.47);
    let own = dot(foot.xz, vec2<f32>(0.73, 0.41));
    let gust = 0.62 + 0.38 * sin(dot(foot.xz, along.xz) * 0.045 - time * 0.62);

    // The trunk.
    let h = max(off.y, 0.0) * 0.1;
    let over = how.x * h * h / (1.0 + 0.35 * h) + how.z * off.y * off.y;
    let to = 0.60 * sin(time * 1.35 + own) + 0.40 * sin(time * 0.83 + own * 1.7);
    let side = sin(time * 1.07 + own * 2.3);
    var moved = (along * gust * (0.62 * blow + 0.55 * to) + vec3<f32>(-along.z, 0.0, along.x) * 0.24 * side) * over * power;

    // The branches, each a little behind the one below it.
    let r = length(off.xz);
    let limb = smoothstep(0.30, 1.1, r) * r;
    let turn = off.y * 1.9 + dot(off.xz, vec2<f32>(1.3, -0.9)) + own;
    moved.y += (0.62 * sin(time * 2.2 + turn) + 0.38 * sin(time * 3.7 + turn * 1.7)) * how.y * limb * power * gust;
    let shiver = sin(time * 6.9 + dot(off, vec3<f32>(3.1, 4.7, 2.9)) + own) * how.y * 0.16 * limb * power;
    return moved + vec3<f32>(-along.z, 0.3, along.x) * shiver;
}

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let in = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    let stood = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(in.position, 1.0)).xyz;
    let foot = world_from_local[3].xyz;
    let at = stood + blown(foot, stood - foot, globals.time);
    out.world_position = vec4<f32>(at, 1.0);
    out.position = position_world_to_clip(at);

@if(PREPASS_PIPELINE && UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
    out.previous_world_position = vec4<f32>(stood + blown(foot, stood - foot, globals.time - globals.delta_time), 1.0);

@if(VERTEX_UVS_A)
    out.uv = in.uv;
@if(VERTEX_UVS_B)
    out.uv_b = in.uv_b;

@if(VERTEX_NORMALS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    out.world_normal = mesh_functions::mesh_normal_local_to_world(in.normal, packed.instance_index);
@if(VERTEX_TANGENTS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(world_from_local, in.tangent, packed.instance_index);

@if(VERTEX_COLORS)
    out.color = in.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(packed.instance_index, world_from_local[3]);
    return out;
}
