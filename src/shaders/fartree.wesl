// Trees too far off to see the twigs of: a picture of each (trees.rs bakes the sheet), turned to
// face you. Nearer than `near.x` metres they fold away, since the real tree stands there instead.
import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@else
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> near: vec4<f32>;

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
    let at = foot + (right * in.uv_b.x + vec3<f32>(0.0, in.uv_b.y, 0.0)) * shown;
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
    out.previous_world_position = out.world_position;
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
