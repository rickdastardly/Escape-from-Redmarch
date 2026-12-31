// Guns: steel, alloy, wood and plastic told apart by their colour and how metallic they are, each
// with the marks its kind picks up (see finish.rs). It's all worked out in the gun's own space, in
// metres, and every part of it fades out before it's finer than the pixels it's drawn with.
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

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> how: vec4<f32>;

@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;

/// How soaked things out in the weather are, 0 to 1 (packed by src/weather.rs).
fn soaked() -> f32 {
    return saturate((f32((globals.frame_count >> 8u) & 255u) / 255.0 - 0.45) / 0.5);
}

/// Beads of water in the squares of a grid, each growing until it runs off and another gathers: how
/// far across each one this is (-1 to 1 both ways), and how much of it there is to see.
fn beads(p: vec2<f32>, cell: f32, some: f32, px: f32) -> vec3<f32> {
    let q = p / cell;
    let i = floor(q);
    let beat = globals.time * 0.07 + hash2(i).z * 13.0;
    let r = hash2(i + floor(beat) * vec2<f32>(7.0, 3.0));
    if (r.z > some) {
        return vec3<f32>(0.0);
    }
    let size = 0.27 * (0.4 + 0.6 * r.x) * smoothstep(0.0, 0.2, fract(beat));
    let o = (fract(q) - 0.5 - (r.xy - 0.5) * 0.44) / max(size, 0.01);
    let there = (1.0 - smoothstep(0.80, 1.0, length(o))) * seen(cell * size * 1.6, px);
    return vec3<f32>(o * there, there);
}

fn hash3(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn hash2(p: vec2<f32>) -> vec3<f32> {
    var q = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yzz) * q.zyx);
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
    return 1.0 - smoothstep(0.30, 0.85, px / size);
}

/// Hairlines: one short straight scratch to some of the squares of a grid, each its own way. `wide`
/// is half its width.
fn hairlines(p: vec2<f32>, cell: f32, wide: f32, some: f32, px: f32) -> f32 {
    let q = p / cell;
    let i = floor(q);
    let r = hash2(i);
    if (r.z > some) {
        return 0.0;
    }
    let f = fract(q) - 0.5;
    let a = r.x * 3.14159265;
    let d = vec2<f32>(cos(a), sin(a));
    let along = dot(f, d);
    let off = dot(f, vec2<f32>(-d.y, d.x)) - (r.y - 0.5) * 0.35 - along * along * (r.x - 0.5) * 0.5;
    let reach = 0.16 + 0.22 * r.y;
    let w = max(wide, px * 0.7) / cell;
    return (1.0 - smoothstep(w * 0.4, w, abs(off))) * (1.0 - smoothstep(reach * 0.5, reach, abs(along))) * min(1.0, wide / (px * 0.7));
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
    var metal = pbr_input.material.metallic;
    let worn = f32((get_tag(in.instance_index) >> 24u) & 63u) / 63.0;

    // Where this is on the gun, in metres, whichever way it's held and however small it's drawn.
    let m = get_world_from_local(in.instance_index);
    let size2 = max(dot(m[0].xyz, m[0].xyz), 1e-8);
    let away = in.world_position.xyz - m[3].xyz;
    let p = vec3<f32>(dot(away, m[0].xyz), dot(away, m[1].xyz), dot(away, m[2].xyz)) / size2;
    let ng = normalize(in.world_normal);
    let nl = abs(vec3<f32>(dot(ng, m[0].xyz), dot(ng, m[1].xyz), dot(ng, m[2].xyz)));
    let px = max(length(dpdx(p)), length(dpdy(p)));

    let grey = dot(albedo, vec3<f32>(0.30, 0.59, 0.11));
    let warm = (albedo.r - albedo.b) / max(albedo.r, 0.01);
    let steel = smoothstep(0.30, 0.65, metal);
    let wood = (1.0 - steel) * smoothstep(0.40, 0.62, warm) * smoothstep(0.008, 0.03, albedo.r);
    let plastic = (1.0 - steel) * (1.0 - wood);

    // What tools/wear_guns.py marked: how far this sticks out for things to rub, and how tucked away
    // it is. A picture it hasn't been over is 1 everywhere.
    let mark = select(pbr_input.material.base_color.a, 0.5, pbr_input.material.base_color.a > 0.96);
    let edge = saturate((mark - 0.5) * 2.5);
    let tucked = saturate(1.0 - mark * 2.0);

    // Moulded black is a dark grey you can see the shape of, never a hole in the picture.
    albedo = max(albedo, vec3<f32>(0.0500, 0.0492, 0.0482) * plastic * how.x);
    rough = mix(rough, max(rough, 0.56), plastic * how.x);
    // Nor is blacked steel: oxide gives some of the light back, a touch blue.
    // (And where a maker drew a neat white line along every edge, take it off: ours comes below, and
    // it's never neat.)
    let neat = steel * how.z * smoothstep(0.055, 0.12, grey);
    albedo = mix(albedo, vec3<f32>(0.070, 0.071, 0.074), neat * how.x);
    // A phosphate or anodised finish is a dull black coat with the metal shut in under it: it doesn't
    // mirror the sky. Bright steel and nickel do, and so does this where it's rubbed through (below).
    let coated = steel * (1.0 - smoothstep(0.20, 0.42, grey)) * how.x;
    albedo = mix(albedo, albedo * 0.85 + vec3<f32>(0.098, 0.099, 0.102), (steel - coated) * how.x);
    albedo = mix(albedo, min(albedo, vec3<f32>(grey * 1.05)) * 0.40 + vec3<f32>(0.0125, 0.0120, 0.0113), coated);
    metal = mix(mix(metal, max(metal, 0.94), steel * how.x), 0.28, coated);
    rough = mix(rough, clamp(rough, 0.40, 0.58), steel * how.x);
    rough = mix(rough, clamp(rough + 0.18, 0.62, 0.80), coated);
    // Stocks are walnut, birch and beech in old varnish. None of them are red.
    albedo = mix(albedo, vec3<f32>(albedo.r * 0.95, max(albedo.g, albedo.r * 0.47), max(albedo.b, albedo.r * 0.19)), wood * 0.85 * how.x);

    // Handling: broad patches that hands and slings have polished, and oil that's crept and dried.
    let hands = lumps(p * 26.0) * 0.6 + lumps(p * 71.0 + 5.0) * 0.4;
    let oil = smoothstep(0.52, 0.74, lumps(p * 47.0 + 19.0) * 0.65 + lumps(p * 160.0) * 0.35);

    // Grain, about a third of a millimetre: the tooth of blasted steel, moulded plastic, open pores.
    let fine = seen(0.00045, px);
    let mid = seen(0.0014, px);
    let tooth = (lumps(p * 2300.0) - 0.5) * fine;
    let mottle = (lumps(p * 760.0 + 7.0) - 0.5) * mid;

    albedo *= 1.0 + how.x * (tooth * (0.30 * steel + 0.22 * plastic) + mottle * (0.26 * steel + 0.10 * plastic + 0.34 * wood));
    albedo *= 1.0 + how.x * (hands - 0.5) * (0.34 * steel + 0.22 * plastic + 0.42 * wood);
    rough += how.x * (tooth * 0.16 + mottle * 0.14 + (0.5 - hands) * mix(0.30, 0.20, wood) - oil * (0.13 * steel + 0.05 * plastic));
    albedo = max(mix(albedo, mix(vec3<f32>(grey), albedo, 1.35) * 0.82, wood * how.x), vec3<f32>(0.004));
    // Hand-rubbed wood is deeper in colour where it's darker, not greyer.
    albedo = mix(albedo, albedo * mix(vec3<f32>(0.90, 0.84, 0.76), vec3<f32>(1.06, 1.04, 1.0), hands), wood * 0.7 * how.x);

    // The lines a cutter or a belt left, along the length of it.
    let drawn = (lumps(p * vec3<f32>(1500.0, 1500.0, 38.0)) - 0.5) * seen(0.0007, px);
    rough += how.x * steel * drawn * 0.16;

    // You can feel both: the pebble of moulded plastic and the tooth of blasted steel.
    if (px < 0.0008) {
        let at = p * mix(1350.0, 2100.0, steel);
        let here = lumps(at);
        let slope = vec3<f32>(lumps(at + vec3<f32>(0.35, 0.0, 0.0)), lumps(at + vec3<f32>(0.0, 0.35, 0.0)), lumps(at + vec3<f32>(0.0, 0.0, 0.35))) - here;
        let world = m[0].xyz * slope.x + m[1].xyz * slope.y + m[2].xyz * slope.z;
        let felt = (world - ng * dot(world, ng)) / sqrt(size2);
        pbr_input.N = normalize(pbr_input.N - felt * how.x * seen(0.0009, px) * (0.55 * plastic + 0.16 * steel) * (1.0 - 0.5 * hands));
    }

    // Dirt gathers where the light doesn't reach.
    let shade = 1.0 - saturate(dot(pbr_input.diffuse_occlusion, vec3<f32>(0.3333)));
    let bent = 1.0 - saturate(dot(pbr_input.N, ng));
    let dirt = saturate(shade * 1.1 + bent * 0.9 * (1.0 - edge) + tucked * 0.8 - 0.12) * (0.35 + 0.65 * lumps(p * 210.0)) * (0.35 + 0.65 * worn);
    albedo = mix(albedo, vec3<f32>(0.030, 0.026, 0.020), dirt * 0.55 * how.x);
    rough = mix(rough, 0.86, dirt * 0.6 * how.x);

    // Scratches, laid on whichever way the surface faces most.
    if (px < 0.0012) {
        let flat = select(select(p.xy, p.xz, nl.y > nl.z), p.yz, nl.x > max(nl.y, nl.z));
        let more = 0.10 + 0.62 * worn;
        var cut = hairlines(flat, 0.0210, 0.00016, more, px);
        cut = max(cut, 0.8 * hairlines(flat.yx + 3.7, 0.0117, 0.00011, more * 0.8, px));
        cut = max(cut, 0.55 * hairlines(flat + 9.1, 0.0063, 0.00008, more * 0.6, px));
        cut *= how.x * (0.35 + 0.65 * hands);
        // Through the finish to bright steel, or a pale line in plastic and varnish.
        albedo = mix(albedo, mix(albedo * 1.7 + 0.015, vec3<f32>(0.42, 0.41, 0.39), steel), cut * mix(0.30, 0.62, steel));
        rough = mix(rough, mix(0.72, 0.30, steel), cut * 0.7);
    }

    // Edges go first: through to bright steel, to pale scuffed plastic, or to the raw wood.
    let ragged = lumps(p * 170.0 + 11.0) * 0.50 + lumps(p * 620.0) * 0.32 * mid + 0.16 * (1.0 - mid) + hands * 0.40 - 0.61;
    let spent = sqrt(worn);
    let bare = smoothstep(0.98 - 0.72 * spent, 1.14 - 0.66 * spent, edge + ragged * 0.95) * smoothstep(0.03, 0.12, edge) * how.x;
    albedo = mix(albedo, steel * vec3<f32>(0.37, 0.36, 0.345) + plastic * (albedo * 1.8 + 0.022) + wood * (albedo * 1.9 + vec3<f32>(0.05, 0.032, 0.016)), bare * mix(0.60, 0.82, steel));
    rough = mix(rough, mix(mix(0.50, 0.66, wood), 0.34, steel), bare * 0.8);
    metal = mix(metal, 1.0, bare * steel);

    // Let go: rust, first as freckles and then in blooms.
    let neglect = smoothstep(0.50, 1.0, worn) * steel * how.y;
    if (neglect > 0.0) {
        let bloom = lumps(p * 58.0 + 31.0) * 0.55 + lumps(p * 190.0) * 0.30 + lumps(p * 640.0) * 0.15 * mid + 0.075 * (1.0 - mid) + dirt * 0.12;
        let rust = smoothstep(0.80 - 0.24 * neglect, 0.90 - 0.18 * neglect, bloom);
        albedo = mix(albedo, mix(vec3<f32>(0.115, 0.045, 0.018), vec3<f32>(0.21, 0.085, 0.030), lumps(p * 420.0)), rust * 0.85);
        rough = mix(rough, 0.92, rust);
        metal = mix(metal, 0.05, rust);
    }

    // Out in the rain: a film of water that dulls the wood and shines the rest, and beads standing
    // on it wherever they won't fall straight off.
    let wet = soaked() * how.x;
    var bead = 0.0;
    if (wet > 0.0) {
        let open_ = wet * smoothstep(-0.45, 0.25, ng.y);
        albedo *= 1.0 - open_ * (0.12 + 0.24 * wood);
        rough = mix(rough, rough * 0.66, open_);
        if (px < 0.0012) {
            let side = nl.x > max(nl.y, nl.z);
            let top = !side && nl.y > nl.z;
            let flat = select(select(p.xy, p.xz, top), p.yz, side);
            let u = select(m[0].xyz, m[1].xyz, side);
            let v = select(m[1].xyz, m[2].xyz, side || top);
            let a = beads(flat, 0.0062, 0.62 * open_, px);
            let b = beads(flat + 0.0031, 0.0029, 0.70 * open_, px);
            let drop = select(b, a, a.z > b.z);
            bead = drop.z;
            pbr_input.N = normalize(mix(pbr_input.N, ng, bead) + (u * drop.x + v * drop.y) / sqrt(size2) * 0.85);
            albedo *= 1.0 - 0.30 * bead;
            rough = mix(rough, 0.10, bead);
        }
    }

    pbr_input.material.base_color = vec4<f32>(max(albedo, vec3<f32>(0.0)), pbr_input.material.base_color.a);
    pbr_input.material.perceptual_roughness = clamp(rough, mix(0.18, 0.08, bead), 0.96);
    pbr_input.material.metallic = metal;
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
