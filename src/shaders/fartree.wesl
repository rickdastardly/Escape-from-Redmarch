// Trees too far off to see the twigs of: a picture of each (trees.rs bakes the sheet), turned to
// face you. Nearer than `near.x` metres they fold away, since the real tree stands there instead.
import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::view,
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

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> near: vec4<f32>;

/// How far over a point `up` its trunk is blown (as in tree.wesl, less the branches).
fn blown(foot: vec3<f32>, up: f32, time: f32) -> vec3<f32> {
    let blow = f32((globals.frame_count >> 16u) & 255u) / 255.0;
    let along = vec3<f32>(0.88, 0.0, 0.47);
    let own = dot(foot.xz, vec2<f32>(0.73, 0.41));
    let gust = 0.62 + 0.38 * sin(dot(foot.xz, along.xz) * 0.045 - time * 0.62);
    let h = max(up, 0.0) * 0.1;
    let to = 0.60 * sin(time * 1.35 + own) + 0.40 * sin(time * 0.83 + own * 1.7);
    let side = sin(time * 1.07 + own * 2.3);
    return (along * gust * (0.62 * blow + 0.55 * to) + vec3<f32>(-along.z, 0.0, along.x) * 0.24 * side) * near.y * h * h / (1.0 + 0.35 * h) * (0.10 + 1.60 * blow * blow);
}

// Each corner sits at the foot of its tree; `uv_b` is how far right and up it belongs.
@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let in = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    let foot = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(in.position, 1.0)).xyz;
    let to = view.world_position.xyz - foot;
    let facing = normalize(vec3<f32>(to.x, 0.0, to.z) + vec3<f32>(1e-4, 0.0, 0.0));
    let right = vec3<f32>(facing.z, 0.0, -facing.x);
    let shown = step(near.x, length(to));
    let stood = foot + (right * in.uv_b.x + vec3<f32>(0.0, in.uv_b.y, 0.0)) * shown;
    let at = stood + blown(foot, in.uv_b.y, globals.time) * shown;
    out.world_position = vec4<f32>(at, 1.0);
    out.position = position_world_to_clip(at);
    out.uv = in.uv;
    out.uv_b = in.uv_b;
@if(PREPASS_PIPELINE) {
@if(NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
    out.world_normal = facing;
    out.world_tangent = vec4<f32>(right, 1.0);
}
@if(MOTION_VECTOR_PREPASS)
    out.previous_world_position = vec4<f32>(stood + blown(foot, in.uv_b.y, globals.time - globals.delta_time) * shown, 1.0);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.unclipped_depth = out.position.z;
}
@else {
    out.world_normal = facing;
    out.world_tangent = vec4<f32>(right, 1.0);
}
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    return out;
}
