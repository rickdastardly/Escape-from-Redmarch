// Terrain: four photo-scanned PBR layers (grass, needle litter, rock, mud) blended per pixel.
// The vertex colour carries the layer weights (r grass, g needles, b rock, a mud), set by
// terrain.rs from slope, forest density and distance to water. Each layer is sampled at two
// scales mixed by low-frequency noise so it doesn't visibly tile, layers meet along the
// texture's own crevices (height blend), and rock is projected from three sides so cliffs
// aren't stretched.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;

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

struct TerrainParams {
    // Metres per texture repeat for grass, needles, rock, mud.
    scales: vec4<f32>,
    // x: albedo multiplier, y: normal strength, z: height-blend sharpness.
    tune: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var albedo_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var tex_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var normal_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var arm_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> params: TerrainParams;

struct Sample {
    albedo: vec3<f32>,
    // Tangent-space normal, -1..1.
    n: vec3<f32>,
    // Ambient occlusion, roughness, unused.
    arm: vec3<f32>,
}

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash2(i);
    let b = hash2(i + vec2<f32>(1.0, 0.0));
    let c = hash2(i + vec2<f32>(0.0, 1.0));
    let d = hash2(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn tex(uv: vec2<f32>, layer: i32) -> Sample {
    var s: Sample;
    s.albedo = textureSample(albedo_tex, tex_sampler, uv, layer).rgb;
    s.n = textureSample(normal_tex, tex_sampler, uv, layer).rgb * 2.0 - 1.0;
    s.arm = textureSample(arm_tex, tex_sampler, uv, layer).rgb;
    return s;
}

fn mix_sample(a: Sample, b: Sample, t: f32) -> Sample {
    var s: Sample;
    s.albedo = mix(a.albedo, b.albedo, t);
    s.n = mix(a.n, b.n, t);
    s.arm = mix(a.arm, b.arm, t);
    return s;
}

// One layer, planar along the ground, at two scales to hide repeats.
fn planar(p: vec2<f32>, layer: i32, scale: f32, t: f32) -> Sample {
    let r = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    let a = tex(p / scale, layer);
    let b = tex(r * (p / (scale * 2.6)) + vec2<f32>(0.37, 0.71) * f32(layer + 1), layer);
    return mix_sample(a, b, t);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let wp = in.world_position.xyz;
    let ng = normalize(in.world_normal);
    var w = vec4<f32>(1.0, 0.0, 0.0, 0.0);
@if(VERTEX_COLORS) {
    w = max(in.color, vec4<f32>(0.0));
}
    let t = smoothstep(0.3, 0.7, vnoise(wp.xz * 0.045));

    let grass = planar(wp.xz, 0, params.scales.x, t);
    let needles = planar(wp.xz, 1, params.scales.y, t);
    let mud = planar(wp.xz, 3, params.scales.w, t);
    // Rock from three sides.
    let tri = pow(abs(ng), vec3<f32>(4.0));
    let tw = tri / (tri.x + tri.y + tri.z);
    let rs = params.scales.z;
    let rx = tex(wp.zy / rs, 2);
    let ry = tex(wp.xz / rs, 2);
    let rz = tex(wp.xy / rs, 2);
    var rock: Sample;
    rock.albedo = rx.albedo * tw.x + ry.albedo * tw.y + rz.albedo * tw.z;
    rock.arm = rx.arm * tw.x + ry.arm * tw.y + rz.arm * tw.z;

    // Height blend: each layer's own relief (occlusion and brightness) decides where it shows
    // through at the borders.
    let h = vec4<f32>(
        grass.arm.r * 0.6 + dot(grass.albedo, vec3<f32>(0.33)),
        needles.arm.r * 0.6 + dot(needles.albedo, vec3<f32>(0.33)),
        rock.arm.r * 0.6 + dot(rock.albedo, vec3<f32>(0.33)),
        mud.arm.r * 0.6 + dot(mud.albedo, vec3<f32>(0.33)),
    );
    let k = params.tune.z;
    let wh = w + h * 0.35 * k;
    let top = max(max(wh.x, wh.y), max(wh.z, wh.w)) - 0.25;
    var bw = max(wh - vec4<f32>(top), vec4<f32>(0.0)) * step(vec4<f32>(0.001), w);
    bw = bw / max(bw.x + bw.y + bw.z + bw.w, 1e-4);

    let albedo = grass.albedo * bw.x + needles.albedo * bw.y + rock.albedo * bw.z + mud.albedo * bw.w;
    let arm = grass.arm * bw.x + needles.arm * bw.y + rock.arm * bw.z + mud.arm * bw.w;

    // Planar layers: tangent +X, bitangent +Z, re-orthogonalised on the slope.
    let tx = normalize(vec3<f32>(1.0, 0.0, 0.0) - ng * ng.x);
    let bz = cross(tx, ng);
    let s = params.tune.y;
    let tn = (grass.n * bw.x + needles.n * bw.y + mud.n * bw.w) * vec3<f32>(s, s, 1.0);
    var n = tx * tn.x - bz * tn.y + ng * tn.z;
    // Rock: blend the three projections' detail onto the geometric normal.
    let rn = vec3<f32>(0.0, rx.n.y, rx.n.x) * tw.x + vec3<f32>(ry.n.x, 0.0, ry.n.y) * tw.y + vec3<f32>(rz.n.x, rz.n.y, 0.0) * tw.z;
    n = n + (ng + rn * s) * bw.z;
    pbr_input.N = normalize(n);

    pbr_input.material.base_color = vec4<f32>(albedo * params.tune.x, 1.0);
    // Matte: rough enough that the sky never glints off the ground detail as sparkle.
    pbr_input.material.perceptual_roughness = clamp(mix(arm.g, 1.0, 0.5), 0.85, 1.0);
    pbr_input.material.metallic = 0.0;
    pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * mix(1.0, arm.r, 0.8);

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    return out;
}
