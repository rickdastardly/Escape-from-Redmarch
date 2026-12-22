// Overhead cables. A wire a few centimetres thick is thinner than a pixel from across the street,
// where it would break up into dashes that crawl as you move. So it's drawn at least a pixel or so
// wide, and made as much more see-through as it was fattened.
import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_functions,
    mesh_view_bindings::view,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> radius: vec4<f32>;

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let in = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    var at = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(in.position, 1.0));
    let normal = mesh_functions::mesh_normal_local_to_world(in.normal, packed.instance_index);
    let pixel = 2.0 * distance(at.xyz, view.world_position.xyz) / (view.clip_from_view[1][1] * view.viewport.w);
    let wide = max(radius.x, pixel * 1.1);
    at = vec4<f32>(at.xyz + normal * (wide - radius.x), 1.0);
    out.world_position = at;
    out.position = position_world_to_clip(at.xyz);
    out.world_normal = normal;
@if(VERTEX_UVS_A)
    out.uv = vec2<f32>(radius.x / wide, 0.0);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    // Soft along its edges, solid down the middle.
    let facing = abs(dot(normalize(in.world_normal), pbr_input.V));
    pbr_input.material.base_color.a = smoothstep(0.0, 0.7, facing) * min(in.uv.x * 1.5, 1.0);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
