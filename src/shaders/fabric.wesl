// Vests, packs and helmets (see fabric.rs). Worked out in the thing's own space, in metres, so it
// rides along with whoever's wearing it, and every part of it fades out before it's finer than the
// pixels it's drawn with.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::mesh_functions::{get_tag, get_world_from_local};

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

fn hash3(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

/// Smooth noise, 0..1, one lump per unit.
fn lumps(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash3(i), hash3(i + vec3<f32>(1.0, 0.0, 0.0)), u.x), mix(hash3(i + vec3<f32>(0.0, 1.0, 0.0)), hash3(i + vec3<f32>(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(hash3(i + vec3<f32>(0.0, 0.0, 1.0)), hash3(i + vec3<f32>(1.0, 0.0, 1.0)), u.x), mix(hash3(i + vec3<f32>(0.0, 1.0, 1.0)), hash3(i + vec3<f32>(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}

/// How visible something `size` metres across still is with pixels `px` metres wide.
fn seen(size: f32, px: f32) -> f32 {
    return 1.0 - smoothstep(0.22, 0.60, px / size);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

@if(VERTEX_OUTPUT_INSTANCE_INDEX) {
    var albedo = pbr_input.material.base_color.rgb;
    var rough = pbr_input.material.perceptual_roughness;
    var n = pbr_input.N;
    let tag = get_tag(in.instance_index);
    // How long it's been worn, and how dirty it's got: each its own.
    let used = 0.25 + 0.75 * f32(tag & 255u) / 255.0;
    let mud = f32((tag >> 9u) & 255u) / 255.0;

    let m = get_world_from_local(in.instance_index);
    let size2 = max(dot(m[0].xyz, m[0].xyz), 1e-8);
    let away = in.world_position.xyz - m[3].xyz;
    let p = vec3<f32>(dot(away, m[0].xyz), dot(away, m[1].xyz), dot(away, m[2].xyz)) / size2;
    let ng = normalize(in.world_normal);
    let across = dpdx(in.world_position.xyz);
    let down = dpdy(in.world_position.xyz);
    let px = max(max(length(dpdx(p)), length(dpdy(p))), 1e-6);
    let nl = abs(vec3<f32>(dot(ng, m[0].xyz), dot(ng, m[1].xyz), dot(ng, m[2].xyz)));

    // Buckles, lenses and plates have a shine to them. Cloth hasn't.
    let soft = (1.0 - what.x) * (1.0 - smoothstep(0.25, 0.5, pbr_input.material.metallic)) * smoothstep(0.42, 0.62, rough);
    let hard = 1.0 - soft;

    // Which way it bends: ridges stand proud and rub, hollows keep what falls in them.
    let turn = (dot(dpdx(ng), across) + dot(dpdy(ng), down)) / max(dot(across, across) + dot(down, down), 1e-12) * sqrt(size2);
    let close = 1.0 - smoothstep(0.0012, 0.0040, px);
    let ridge = smoothstep(25.0, 130.0, turn) * close;
    let bent = 1.0 - saturate(dot(n, ng));
    let shade = 1.0 - saturate(dot(pbr_input.diffuse_occlusion, vec3<f32>(0.3333)));

    // Threads a millimetre apart, each going over one and under the next.
    let pitch = 0.0011;
    let woven = seen(pitch, px) * soft;
    if (woven > 0.0) {
        let side = nl.x > max(nl.y, nl.z);
        let top = !side && nl.y > nl.z;
        let flat = select(select(p.xy, p.xz, top), p.zy, side) / pitch;
        let u = select(m[0].xyz, m[2].xyz, side);
        let v = select(m[1].xyz, m[2].xyz, top);
        let cell = floor(flat);
        let f = fract(flat) - 0.5;
        let over = fract((cell.x + cell.y) * 0.5) < 0.25;
        // Round across the thread that's on top, and dipping at its ends.
        let q = select(f.yx, f, over);
        let lift = (1.0 - 4.0 * q.x * q.x) * (1.0 - 2.2 * q.y * q.y);
        let slope = select(vec2<f32>(q.y * 0.5, q.x), vec2<f32>(q.x, q.y * 0.5), over);
        albedo *= 1.0 + (lift - 0.52) * 0.55 * woven;
        // No two threads took the dye the same.
        albedo *= 1.0 + (hash3(vec3<f32>(select(cell.y, cell.x, over), f32(over), 3.0)) - 0.5) * 0.16 * woven;
        n = normalize(n + (normalize(u) * slope.x + normalize(v) * slope.y) * 0.55 * woven);
    }
    // Further off, only the unevenness of it.
    albedo *= 1.0 + (lumps(p * 330.0) - 0.5) * 0.20 * seen(0.0030, px) * soft;

    // Sun and washing: broad fading, most on the ridges, which rub down to the pale of the yarn.
    let patchy = lumps(p * 9.0) * 0.6 + lumps(p * 27.0 + 4.0) * 0.4;
    let grey = dot(albedo, vec3<f32>(0.30, 0.59, 0.11));
    albedo = mix(albedo, mix(vec3<f32>(grey), albedo, 0.72) * 1.22, smoothstep(0.35, 0.70, patchy) * used * 0.80 * soft);
    let rubbed = ridge * used * smoothstep(0.30, 0.62, lumps(p * 85.0) * 0.6 + patchy * 0.4);
    albedo = mix(albedo, albedo * 1.35 + vec3<f32>(0.030, 0.028, 0.024), rubbed * 0.85 * soft);
    // On a shell it's the paint that goes, down to a dull primer.
    albedo = mix(albedo, vec3<f32>(0.115, 0.108, 0.098), rubbed * 0.75 * hard * what.x);

    // Sweat and gun oil, dark and a little slick; then mud, dried pale, in the seams and hollows.
    let grease = smoothstep(0.56, 0.76, lumps(p * 13.0 + 17.0) * 0.65 + lumps(p * 44.0) * 0.35) * used;
    albedo *= 1.0 - grease * 0.46 * soft;
    rough = mix(rough, rough - 0.12, grease * soft);
    let caught = saturate(shade * 0.9 + bent * 1.6 + lumps(p * 21.0 + 50.0) * 0.60 - 0.34) * (0.45 + 0.55 * mud);
    let splashed = smoothstep(0.58 - 0.12 * mud, 0.70, lumps(p * 31.0 + 9.0) * 0.6 + lumps(p * 97.0) * 0.4) * mud;
    let soil = mix(vec3<f32>(0.110, 0.086, 0.060), vec3<f32>(0.070, 0.055, 0.038), lumps(p * 60.0));
    albedo = mix(albedo, soil, saturate(caught * 0.75 + splashed * 0.55));
    // Moulded shells pick up smears and scuffs that break the shine.
    let scuffed = smoothstep(0.42, 0.68, lumps(p * vec3<f32>(18.0, 34.0, 18.0) + 70.0) * 0.6 + lumps(p * vec3<f32>(120.0, 45.0, 90.0)) * 0.4) * used;
    rough = mix(rough, max(rough, 0.62), scuffed * 0.8 * hard);
    albedo = mix(albedo, albedo * 1.25 + vec3<f32>(0.010, 0.009, 0.008), scuffed * 0.6 * hard);
    // Dust settles on whatever faces up.
    let dust = smoothstep(0.35, 0.95, n.y) * (0.16 + 0.26 * mud) * (0.5 + lumps(p * 38.0));
    albedo = mix(albedo, vec3<f32>(0.165, 0.145, 0.115), dust);
    rough = mix(rough, 0.93, saturate(caught + splashed + dust) * 0.8);

    // The nap of it catches the light at a glancing angle.
    let glance = 1.0 - saturate(dot(n, pbr_input.V));
    albedo *= 1.0 + 0.40 * glance * glance * glance * soft;

    // Rain soaks in from the top down, in patches, and makes a shell shine.
    let wet = soaked();
    if (wet > 0.0) {
        let reached = wet * smoothstep(-0.55, 0.45, ng.y + (lumps(p * 15.0) - 0.5) * 1.1 + wet * 0.25);
        albedo *= 1.0 - reached * mix(0.18, 0.48, soft);
        rough = mix(rough, rough * mix(0.45, 0.74, soft), reached);
    }

    pbr_input.material.base_color = vec4<f32>(max(albedo, vec3<f32>(0.0)), pbr_input.material.base_color.a);
    pbr_input.material.perceptual_roughness = clamp(rough, 0.2, 0.96);
    pbr_input.N = n;
}

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    return out;
}
