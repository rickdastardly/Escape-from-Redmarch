// The ground: eight scanned layers (tools/tex_pipeline/src/ground.rs), plus the dirt tracks and
// lanes, which are drawn here per pixel from a small map of where the paths run.
//
// terrain.rs puts the wide-area weights in the vertex colours (r meadow, g woodland litter,
// b rock, a bare earth). Everything meets along the layers' own height maps, so grass thins out
// through weeds and dirt instead of fading. Each layer is read from two places that swap over in
// patches, so nothing repeats in a grid.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::mesh_view_bindings::view;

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

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var colour_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var ground_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var normal_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var surface_tex: texture_2d_array<f32>;
// Per texel: metres left or right of the nearest path, metres along it, and its direction (whose
// length is 1 for a dirt track up to 2 for a stony lane). See `path_map` in terrain_mat.rs.
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var path_tex: texture_2d<f32>;
// x: metres from the map's middle to its edge.
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var<uniform> map_size: vec4<f32>;

const GRASS: i32 = 0;
const LITTER: i32 = 1;
const ROCK: i32 = 2;
const MUD: i32 = 3;
const DIRT: i32 = 4;
const TYRES: i32 = 5;
const WEEDS: i32 = 6;
const STONES: i32 = 7;
const COUNT: i32 = 8;

/// Metres per repeat, and how deep each layer's relief is in metres.
const METRES = array<f32, 8>(2.5, 2.3, 4.2, 2.6, 2.4, 2.25, 1.7, 2.2);
const DEPTH = array<f32, 8>(0.025, 0.03, 0.0, 0.04, 0.01, 0.03, 0.035, 0.035);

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

struct Ground {
    colour: vec3<f32>,
    height: f32,
    // Which way its bumps lean, in the texture's own right and up.
    lean: vec2<f32>,
    // Occlusion, roughness.
    surface: vec2<f32>,
}

fn read(layer: i32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Ground {
    var g: Ground;
    let c = textureSampleGrad(colour_tex, ground_sampler, uv, layer, dx, dy);
    g.colour = c.rgb;
    g.height = c.a;
    let n = textureSampleGrad(normal_tex, ground_sampler, uv, layer, dx, dy).rg * 2.0 - 1.0;
    g.lean = n / sqrt(max(0.1, 1.0 - dot(n, n)));
    g.surface = textureSampleGrad(surface_tex, ground_sampler, uv, layer, dx, dy).rg;
    return g;
}

/// One layer at `uv`. `slope` is how far the texture slides per unit of depth, for its relief, and
/// `patch_at` (0..8, changing slowly) picks which part of the texture shows here.
fn layer_at(layer: i32, uv: vec2<f32>, slope: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, patch_at: f32) -> Ground {
    let i = floor(patch_at);
    let f = smoothstep(0.35, 0.65, fract(patch_at));
    let u1 = uv + sin(vec2<f32>(3.0, 7.0) * i);
    let u2 = uv + sin(vec2<f32>(3.0, 7.0) * (i + 1.0));
    var s1 = u1;
    var s2 = u2;
    if (any(slope != vec2<f32>(0.0))) {
        let a = 1.0 - textureSampleGrad(colour_tex, ground_sampler, u1, layer, dx, dy).a;
        let b = 1.0 - textureSampleGrad(colour_tex, ground_sampler, u1 + slope * a, layer, dx, dy).a;
        s1 = u1 + slope * (a + b) * 0.5;
        s2 = u2 + slope * (1.0 - textureSampleGrad(colour_tex, ground_sampler, u2, layer, dx, dy).a);
    }
    var g: Ground;
    if (f < 1.0) {
        g = read(layer, s1, dx, dy);
    }
    if (f > 0.0) {
        let h = read(layer, s2, dx, dy);
        if (f >= 1.0) {
            return h;
        }
        // They swap along whichever stands higher, not by fading through each other.
        let t = smoothstep(0.3, 0.7, f + (h.height - g.height) * 0.5);
        g.colour = mix(g.colour, h.colour, t);
        g.height = mix(g.height, h.height, t);
        g.lean = mix(g.lean, h.lean, t);
        g.surface = mix(g.surface, h.surface, t);
    }
    return g;
}

struct Path {
    // Metres off the middle (left is negative) and along it.
    across: f32,
    along: f32,
    dir: vec2<f32>,
    // 0 dirt track, 1 stony lane.
    stony: f32,
}

fn path_at(p: vec2<f32>) -> Path {
    let size = vec2<f32>(textureDimensions(path_tex));
    let metres = map_size.x * 2.0 / size.x;
    let g = clamp((p + map_size.x) / metres - 0.5, vec2<f32>(0.0), size - 1.001);
    let i = floor(g);
    let f = g - i;
    let near = textureLoad(path_tex, vec2<i32>(round(g)), 0);
    var out: Path;
    out.across = near.x;
    out.along = near.y;
    out.stony = length(near.zw) - 1.0;
    out.dir = normalize(near.zw + vec2<f32>(1e-5, 0.0));
    if (abs(near.x) > 6.0) {
        return out;
    }
    // Each texel knows the path near it exactly; carry that to this spot and average the four.
    var total = 0.0;
    var sum = vec3<f32>(0.0);
    var dir = vec2<f32>(0.0);
    let off0 = p - ((round(g) + 0.5) * metres - map_size.x);
    let reference = near.y + dot(off0, out.dir);
    for (var k = 0; k < 4; k++) {
        let c = vec2<f32>(f32(k & 1), f32(k >> 1));
        let t = textureLoad(path_tex, vec2<i32>(i + c), 0);
        let d = normalize(t.zw + vec2<f32>(1e-5, 0.0));
        let off = p - ((i + c + 0.5) * metres - map_size.x);
        let along = t.y + dot(off, d);
        // A texel nearer some other path has nothing to say about this one.
        let w = (1.0 - abs(f.x - c.x)) * (1.0 - abs(f.y - c.y)) * step(abs(along - reference), 1.0) + 1e-5 * step(abs(along - reference), 1.0);
        total += w;
        sum += w * vec3<f32>(t.x + dot(off, vec2<f32>(-d.y, d.x)), along, length(t.zw) - 1.0);
        dir += w * d;
    }
    if (total > 0.0) {
        out.across = sum.x / total;
        out.along = sum.y / total;
        out.stony = sum.z / total;
        out.dir = normalize(dir);
    }
    return out;
}

/// How deep in a wheel rut, 0..1, this far off the middle.
fn rut(across: f32) -> f32 {
    let r = (abs(across) - 0.8) / 0.24;
    return exp(-r * r);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let wp = in.world_position.xyz;
    let ng = normalize(in.world_normal);
    let p = wp.xz;
    let dx = dpdx(p);
    let dy = dpdy(p);
    var cover = vec4<f32>(1.0, 0.0, 0.0, 0.0);
@if(VERTEX_COLORS) {
    cover = max(in.color, vec4<f32>(0.0));
}
    let away = distance(wp, view.world_position.xyz);
    let clumps = lumps(p * 0.9);
    let drift = lumps(p * 0.23 + vec2<f32>(17.0, 5.0));
    let broad = lumps(p * 0.043 + vec2<f32>(3.0, 9.0));

    var w = array<f32, 8>();
    // Bare earth thins to weeds where there's less of it, in ragged patches.
    let worn = smoothstep(0.42, 0.82, cover.a + (clumps * 0.4 + drift * 0.4 + lumps(p * 3.3) * 0.2 - 0.5) * 0.8);
    // A meadow is never one lawn: weedy stretches, drifts of dead leaves and the odd bald scrape.
    let scruff = lumps(p * 0.37 + vec2<f32>(29.0, 13.0)) * 0.6 + lumps(p * 1.3 + vec2<f32>(2.0, 19.0)) * 0.4;
    let scrape = lumps(p * 0.16 + vec2<f32>(51.0, 3.0)) * 0.5 + lumps(p * 0.8 + vec2<f32>(8.0, 44.0)) * 0.27 + lumps(p * 2.9 + vec2<f32>(33.0, 6.0)) * 0.23;
    let bald = smoothstep(0.67, 0.77, scrape);
    // Weeds are first to come back round a scrape.
    let weedy = max(smoothstep(0.46, 0.7, scruff), smoothstep(0.57, 0.67, scrape));
    let fallen = smoothstep(0.54, 0.74, lumps(p * 0.21 + vec2<f32>(71.0, 27.0)) * 0.6 + clumps * 0.4);
    let turf = cover.r * (1.0 - bald);
    w[GRASS] = turf * (1.0 - weedy * 0.7);
    // Under the trees the leaves lie in drifts, with moss and weeds coming up between them.
    let mossy = smoothstep(0.47, 0.66, lumps(p * 0.29 + vec2<f32>(63.0, 38.0)) * 0.5 + clumps * 0.3 + lumps(p * 2.3 + vec2<f32>(4.0, 81.0)) * 0.2);
    w[LITTER] = cover.g * (1.0 - 0.85 * mossy) + turf * fallen * 0.7;
    w[ROCK] = cover.b;
    w[WEEDS] = cover.a * (1.0 - worn) + turf * weedy * 0.9 + cover.g * mossy * 0.95;
    let soft = smoothstep(0.42, 0.62, drift);
    w[MUD] = cover.a * worn * soft;
    w[DIRT] = cover.a * worn * (1.0 - soft) + cover.r * bald;

    // --- tracks and lanes ---
    let path = path_at(p);
    let side = sign(path.across);
    var ruts = 0.0;
    var bed = 0.0;
    var tilt = vec2<f32>(0.0);
    let right = vec2<f32>(-path.dir.y, path.dir.x);
    if (abs(path.across) < 5.0) {
        // Edges wander and fray.
        let ragged = (lumps(p * 2.9) - 0.5) * 0.45 + (lumps(p * 7.7 + vec2<f32>(7.0, 3.0)) - 0.5) * 0.3;
        let fray = (lumps(vec2<f32>(path.along * 0.32, side * 3.7)) - 0.5) * 0.7 + (clumps - 0.5) * 0.45 + ragged;
        let edge = abs(path.across) + fray;
        let half_width = mix(1.5, 2.05, path.stony);
        bed = 1.0 - smoothstep(half_width - 0.5, half_width + 0.4, edge);
        let verge = (1.0 - smoothstep(half_width + 0.3, half_width + 1.9, edge)) * (1.0 - bed);
        // Nobody drives quite the same line twice.
        let line = path.across + (lumps(vec2<f32>(path.along * 0.11, 11.3)) - 0.5) * 0.35;
        let deep = 0.55 + 0.45 * lumps(vec2<f32>(path.along * 0.19, side * 5.1 + 2.0));
        ruts = rut(line) * bed * deep;
        let slope = (rut(line + 0.03) - rut(line - 0.03)) / 0.06 * bed * deep;
        tilt = right * slope * mix(0.085, 0.045, path.stony);
        // Weeds left standing between the wheels, in stretches.
        let strip = (1.0 - smoothstep(0.05, 0.62, abs(line) + (clumps - 0.5) * 0.35 + ragged * 0.7)) * smoothstep(0.25, 0.6, lumps(vec2<f32>(path.along * 0.14, 23.0))) * bed;

        let rest = (1.0 - bed) * (1.0 - verge);
        for (var i = 0; i < COUNT; i++) {
            w[i] *= rest;
        }
        let bare = bed * (1.0 - strip);
        let wheels = smoothstep(0.08, 0.8, ruts + (clumps - 0.5) * 0.3 + ragged * 0.35);
        w[WEEDS] += verge * 0.9 + strip;
        w[TYRES] += bare * wheels * (1.0 - 0.7 * path.stony);
        w[MUD] += bare * wheels * 0.7 * path.stony;
        w[DIRT] += bare * (1.0 - wheels) * (1.0 - path.stony * smoothstep(0.3, 0.6, drift));
        w[STONES] += bare * (1.0 - wheels) * path.stony * smoothstep(0.3, 0.6, drift);
    }

    // --- read the layers that show here ---
    let v = pbr_input.V;
    let near = 1.0 - smoothstep(7.0, 14.0, away);
    let slide = -v.xz / max(v.y, 0.3) * near;
    let patch_at = lumps(p * 0.13 + vec2<f32>(41.0, 7.0)) * 8.0;
    var got = array<Ground, 8>();
    var top = 0.0;
    for (var i = 0; i < COUNT; i++) {
        if (w[i] < 0.02) {
            w[i] = 0.0;
            continue;
        }
        if (i == ROCK) {
            // Cliffs: seen from three sides so they aren't stretched.
            let m = 1.0 / METRES[ROCK];
            let tri = pow(abs(ng), vec3<f32>(4.0));
            let tw = tri / (tri.x + tri.y + tri.z);
            let a = read(ROCK, wp.zy * m, dpdx(wp.zy) * m, dpdy(wp.zy) * m);
            let b = read(ROCK, p * m, dx * m, dy * m);
            let c = read(ROCK, wp.xy * m, dpdx(wp.xy) * m, dpdy(wp.xy) * m);
            got[ROCK].colour = a.colour * tw.x + b.colour * tw.y + c.colour * tw.z;
            got[ROCK].height = a.height * tw.x + b.height * tw.y + c.height * tw.z;
            got[ROCK].surface = a.surface * tw.x + b.surface * tw.y + c.surface * tw.z;
            got[ROCK].lean = b.lean * tw.y + vec2<f32>(c.lean.x * tw.z, -a.lean.x * tw.x);
            // Across the valley a four metre repeat reads as pleats, so the same rock takes over at
            // seven times the size, slanting, with its own light and dark.
            let far = smoothstep(22.0, 80.0, away);
            if (far > 0.0) {
                let s = m / 7.3;
                let side = vec2<f32>(wp.x + wp.z, wp.y * 1.25 + (wp.x - wp.z) * 0.35) * s;
                let big = read(ROCK, side, dpdx(side), dpdy(side));
                let face = mix(1.0, 0.62 + 0.8 * lumps(side * 9.0 + vec2<f32>(3.0, 60.0)), 0.7);
                got[ROCK].colour = mix(got[ROCK].colour, big.colour * face, far * 0.85);
                got[ROCK].height = mix(got[ROCK].height, big.height, far * 0.85);
                got[ROCK].surface = mix(got[ROCK].surface, big.surface, far * 0.85);
            }
        } else {
            let m = 1.0 / METRES[i];
            if (i == TYRES) {
                // Laid along the path, so the tread marks follow the wheels.
                let uv = vec2<f32>(path.across, path.along) * m;
                let along = mat2x2<f32>(vec2<f32>(right.x, path.dir.x), vec2<f32>(right.y, path.dir.y));
                got[i] = layer_at(i, uv, along * slide * DEPTH[i] * m, along * dx * m, along * dy * m, 0.0);
                got[i].lean = right * got[i].lean.x + path.dir * got[i].lean.y * -1.0;
                got[i].lean.y = -got[i].lean.y;
            } else {
                got[i] = layer_at(i, p * m, slide * DEPTH[i] * m, dx * m, dy * m, patch_at);
                if (i == LITTER) {
                    // Pale leaves on black gaps speckle; damp ones are closer to one brown.
                    let calm = textureSampleGrad(colour_tex, ground_sampler, p * m, i, vec2<f32>(0.03, 0.0), vec2<f32>(0.0, 0.03)).rgb;
                    got[i].colour = mix(got[i].colour, calm, 0.5) * vec3<f32>(0.92, 0.95, 0.90);
                    got[i].lean *= 0.65;
                    got[i].surface.x = mix(got[i].surface.x, 1.0, 0.45);
                }
            }
        }
        // The taller layer wins at a border.
        w[i] += (got[i].height - 0.5) * 0.8 * min(w[i] * 4.0, 1.0);
        top = max(top, w[i]);
    }
    var total = 0.0;
    var mixed: Ground;
    for (var i = 0; i < COUNT; i++) {
        if (w[i] <= 0.0) {
            continue;
        }
        let k = max(w[i] - top + 0.22, 0.0);
        total += k;
        mixed.colour += got[i].colour * k;
        mixed.height += got[i].height * k;
        mixed.lean += got[i].lean * k;
        mixed.surface += got[i].surface * k;
    }
    mixed.colour /= total;
    mixed.height /= total;
    mixed.lean /= total;
    mixed.surface /= total;

    // --- broad changes of shade, and drier, yellower grass in places ---
    var albedo = mixed.colour * (0.78 + 0.26 * broad + 0.18 * drift);
    albedo *= mix(vec3<f32>(1.0), vec3<f32>(1.24, 1.05, 0.74), smoothstep(0.32, 0.72, broad * 0.6 + scruff * 0.4) * cover.r * (1.0 - bed));

    // --- wet ---
    // Rain stands in the ruts, and in hollows on bare earth; everything round it is dark.
    let level = smoothstep(0.975, 0.995, ng.y);
    let pool = lumps(vec2<f32>(path.along * 0.27 + side * 13.7, 0.5)) * 0.7 + lumps(vec2<f32>(path.along * 0.9, side + 4.0)) * 0.3;
    let in_rut = ruts * 0.62 + pool * 0.75 - mixed.height * 0.16;
    let hollow = lumps(p * 0.21 + vec2<f32>(5.0, 31.0)) * 0.7 + lumps(p * 0.67) * 0.3;
    let in_yard = cover.a * worn * (1.0 - bed) * (0.3 + hollow) - mixed.height * 0.10;
    let damp = max(smoothstep(0.45, 0.95, in_rut) * bed, smoothstep(0.55, 0.92, in_yard)) * level;
    let water = max(smoothstep(0.86, 0.90, in_rut) * bed, smoothstep(0.90, 0.94, in_yard)) * level;
    albedo *= mix(1.0, 0.55, damp);
    albedo = mix(albedo, vec3<f32>(0.035, 0.028, 0.02), water * 0.75);

    // Matte unless wet: rough enough that the sky never glints off the detail as sparkle.
    var rough = clamp(mixed.surface.y, 0.82, 1.0);
    rough = mix(mix(rough, 0.5, damp), 0.06, water);

    // --- shape ---
    // The bumps soften with distance and under a film of water.
    let bumps = mix(0.75, 0.3, smoothstep(6.0, 45.0, away)) * (1.0 - damp * 0.6) * (1.0 - water);
    var lean = vec2<f32>(mixed.lean.x, -mixed.lean.y) * bumps + tilt * (1.0 - water);
    let n = normalize(ng + vec3<f32>(lean.x, 0.0, lean.y));
    pbr_input.N = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), water));

    pbr_input.material.base_color = vec4<f32>(albedo, 1.0);
    pbr_input.material.perceptual_roughness = rough;
    pbr_input.material.metallic = 0.0;
    pbr_input.material.reflectance = mix(vec3<f32>(0.15), vec3<f32>(0.36), max(water, damp * 0.6));
    let shade = mix(1.0, mixed.surface.x, 0.85) * (1.0 - 0.3 * ruts);
    pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * mix(shade, 1.0, water);

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    return out;
}
