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

@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;

/// The weather (src/weather.rs), packed into the frame count: how wet it is, how windy and how hard
/// it's raining.
fn weather() -> vec3<f32> {
    let w = globals.frame_count;
    return vec3<f32>(f32((w >> 8u) & 255u), f32((w >> 16u) & 255u), f32(w >> 24u)) / 255.0;
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var colour_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var ground_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var normal_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var surface_tex: texture_2d_array<f32>;
// Per texel: metres left or right of the nearest path, metres along it, and its direction (whose
// length is 1 for a dirt track up to 2 for a stony lane, 3 for a tarmac road, 4 for a street and 5
// for one with no line down it; it shrinks to nothing where a track gives out). See `path_map` in
// terrain_mat.rs. This one is the middle of the map, close up; `road_tex` is all of it.
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var path_tex: texture_2d<f32>;
// x: metres from the map's middle to its edge. y: how far out `path_tex` goes.
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var<uniform> map_size: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var road_tex: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var tar_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var tar_normal: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(109) var tar_surface: texture_2d<f32>;
// Which page of `road_tex` each 128 metres of the map is in, counting from 1.
@group(constants::MATERIAL_BIND_GROUP) @binding(110) var road_pages: texture_2d<u32>;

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
    // 0 dirt track, 1 stony lane, 2 tarmac, 3 street (3.5 where people cross it), 4 street with no line.
    stony: f32,
    // Metres off the middle of the nearest tarmac, whichever road that is, as if it were an open
    // road: a street is this much wider.
    tar: f32,
}

const STREET_WIDER: f32 = 1.4;

fn path_at(p: vec2<f32>) -> Path {
    if (max(abs(p.x), abs(p.y)) < map_size.y - 1.0) {
        return path_in(false, map_size.y, p);
    }
    return path_in(true, map_size.x, p);
}

/// What the road map says at a pixel, unpacked (see `pack` in terrain_mat.rs).
fn road_at(i: vec2<i32>) -> vec4<f32> {
    // Only the parts of the map with a road in them are there at all.
    let page = textureLoad(road_pages, i / 64, 0).x;
    if (page == 0u) {
        return vec4<f32>(99.0, 0.0, 1.0, 0.0);
    }
    let wide = i32(textureDimensions(road_tex).x) / 64;
    let n = i32(page) - 1;
    let t = textureLoad(road_tex, vec2<i32>(n % wide, n / wide) * 64 + i % 64, 0).xy;
    let side = t.y & 2047u;
    let turn = (f32((t.y >> 11u) & 4095u) / 4096.0 - 0.5) * 6.2831853;
    let v = vec2<f32>(cos(turn), sin(turn)) * (f32(t.y >> 23u) / 100.0);
    return vec4<f32>(select(f32(side) / 100.0 - 10.0, 99.0, side == 2047u), bitcast<f32>(t.x), v);
}

fn texel_at(whole: bool, i: vec2<i32>) -> vec4<f32> {
    if (whole) {
        return road_at(i);
    }
    return textureLoad(path_tex, i, 0);
}

fn path_in(whole: bool, half: f32, p: vec2<f32>) -> Path {
    let size = select(vec2<f32>(textureDimensions(path_tex)), vec2<f32>(textureDimensions(road_pages)) * 64.0, whole);
    let metres = half * 2.0 / size.x;
    let g = clamp((p + half) / metres - 0.5, vec2<f32>(0.0), size - 1.001);
    let i = floor(g);
    let f = g - i;
    let near = texel_at(whole, vec2<i32>(round(g)));
    var out: Path;
    out.across = near.x;
    out.along = near.y;
    out.stony = length(near.zw) - 1.0;
    out.dir = normalize(near.zw + vec2<f32>(1e-5, 0.0));
    out.tar = 99.0;
    if (abs(near.x) > 9.0) {
        return out;
    }
    // Each texel knows the path near it exactly; carry that to this spot and average the four.
    var total = 0.0;
    var sum = vec3<f32>(0.0);
    var dir = vec2<f32>(0.0);
    let off0 = p - ((round(g) + 0.5) * metres - half);
    let reference = near.y + dot(off0, out.dir);
    for (var k = 0; k < 4; k++) {
        let c = vec2<f32>(f32(k & 1), f32(k >> 1));
        let t = texel_at(whole, vec2<i32>(i + c));
        let kind = length(t.zw) - 1.0;
        let d = normalize(t.zw + vec2<f32>(1e-5, 0.0));
        let off = p - ((i + c + 0.5) * metres - half);
        let along = t.y + dot(off, d);
        let across = t.x + dot(off, vec2<f32>(-d.y, d.x));
        // A texel nearer some other path has nothing to say about this one.
        let same = step(abs(along - reference), 1.0);
        let w = (1.0 - abs(f.x - c.x)) * (1.0 - abs(f.y - c.y)) * same + 1e-5 * same;
        total += w;
        sum += w * vec3<f32>(across, along, kind);
        dir += w * d;
        if (kind > 1.5 && same < 0.5 && abs(t.x) < 90.0) {
            out.tar = min(out.tar, abs(across) - select(0.0, STREET_WIDER, kind > 2.5));
        }
    }
    if (total > 0.0) {
        out.across = sum.x / total;
        out.along = sum.y / total;
        out.stony = sum.z / total;
        out.dir = normalize(dir);
    }
    if (out.stony > 1.5) {
        out.tar = min(out.tar, abs(out.across) - select(0.0, STREET_WIDER, out.stony > 2.5));
    }
    return out;
}

/// How much of a pixel `wide` metres across a stripe covers, `off` metres from its middle.
fn stripe(off: f32, half: f32, wide: f32) -> f32 {
    return clamp((half - abs(off)) / max(wide, 1e-4) + 0.5, 0.0, 1.0) * min(1.0, half * 2.0 / max(wide, 1e-4));
}

/// How deep in a wheel rut, 0..1, this far off the middle.
fn rut(across: f32) -> f32 {
    let r = (abs(across) - 0.8) / 0.24;
    return exp(-r * r);
}

/// 1 on the lines between the cells of a crazed surface, one cell or so per unit.
fn cracks(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var near = 9.0;
    var next = 9.0;
    for (var k = 0; k < 9; k++) {
        let c = i + vec2<f32>(f32(k % 3) - 1.0, f32(k / 3) - 1.0);
        let q = c + vec2<f32>(hash2(c), hash2(c + vec2<f32>(37.0, 17.0)));
        let d = distance(p, q);
        next = min(next, max(d, near));
        near = min(near, d);
    }
    return 1.0 - smoothstep(0.03, 0.11, next - near);
}

/// Inside a box of half size `b` round the origin (negative inside).
fn box_edge(p: vec2<f32>, b: vec2<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
}

/// What's been done to a town's streets, which have been dug up, patched, sealed, painted and
/// never swept.
struct Street {
    // Multiplies the tarmac's colour.
    shade: f32,
    // Tar poured along cracks and round repairs: black and smooth.
    tar: f32,
    // Newer tarmac, evener than the old.
    patched: f32,
    dirt: f32,
    paint: f32,
}

/// Half the width of a street between its kerbs (street.rs).
const KERB: f32 = 4.0;

/// `u` runs along it and `v` across from the middle; `kind` as in `Path`, and `px` how many metres
/// a pixel covers.
fn street_at(u: f32, v: f32, kind: f32, px: f32) -> Street {
    var t: Street;
    let at = vec2<f32>(u, v);
    let ragged = (lumps(at * 3.1) - 0.5) * 0.05 + (lumps(at * 11.0) - 0.5) * 0.015;

    // A trench down one side, dug for a pipe and filled in by the length, and square repairs.
    let run = floor(u / 14.0);
    let side = select(-1.45, 1.45, hash2(vec2<f32>(floor(u / 84.0), 13.0)) > 0.5);
    let dug = step(0.42, hash2(vec2<f32>(run, 3.0)));
    let trench = box_edge(vec2<f32>(u - (run + 0.5) * 14.0, v - side), vec2<f32>(6.4 - hash2(vec2<f32>(run, 8.0)) * 3.0, 0.38)) + ragged;
    var edge = select(9.0, trench, dug > 0.5);
    var tone = hash2(vec2<f32>(run, 21.0));
    let cell = floor(u / 5.3);
    let r = vec3<f32>(hash2(vec2<f32>(cell, 41.0)), hash2(vec2<f32>(cell, 57.0)), hash2(vec2<f32>(cell, 73.0)));
    if (r.x > 0.4) {
        let c = vec2<f32>((cell + 0.3 + r.y * 0.4) * 5.3, mix(-0.75, 0.75, r.z) * KERB);
        let square = box_edge(at - c, vec2<f32>(0.45 + r.z * 0.75, 0.4 + r.y * 0.55)) + ragged;
        if (square < edge) {
            edge = square;
            tone = r.x;
        }
    }
    t.patched = 1.0 - smoothstep(-0.02, 0.02 + px, edge);
    t.shade = mix(1.0, mix(0.60, 0.86, tone), t.patched);
    t.tar = stripe(edge, 0.03, px) * step(0.35, tone);

    // Cracks sealed with tar, wandering down the lanes and now and then across.
    let old = 1.0 - t.patched;
    let wander = (lumps(vec2<f32>(u * 0.21, 5.0)) - 0.5) * 1.5 + (lumps(vec2<f32>(u * 1.1, 9.0)) - 0.5) * 0.35 + (lumps(vec2<f32>(u * 4.7, 2.0)) - 0.5) * 0.08;
    let along = stripe(v - 0.85 - wander, 0.022, px) * smoothstep(0.42, 0.5, lumps(vec2<f32>(u * 0.12, 33.0)));
    let k = floor(u / 7.9);
    let sway = (lumps(vec2<f32>(v * 0.7, k * 3.3)) - 0.5) * 1.3 + (lumps(vec2<f32>(v * 3.9, k * 7.1)) - 0.5) * 0.2;
    let across = stripe(u - (k + 0.5 + (hash2(vec2<f32>(k, 5.0)) - 0.5) * 0.5) * 7.9 - sway, 0.02, px) * step(0.3, hash2(vec2<f32>(k, 77.0)));
    t.tar = max(t.tar, max(along, across) * old);

    // Tyres have polished two paler bands down each lane, with a drip of oil between them.
    let lane = abs(abs(v) - KERB * 0.5);
    let band = (lane - 0.72) / 0.32;
    let drip = lane / 0.28;
    t.shade *= 1.0 + 0.13 * exp(-band * band) - 0.18 * exp(-drip * drip) * lumps(vec2<f32>(u * 0.35, 90.0));

    // Mud and leaf mould wash into the gutters.
    let gutter = KERB - abs(v);
    t.dirt = smoothstep(0.70, 0.05, gutter + (lumps(at * 0.8) - 0.5) * 0.7 + (lumps(at * 4.0) - 0.5) * 0.18);

    // Paint, last done years before the war: a broken line down the middle and one along each
    // side, and on the main streets a crossing where they end.
    let crossing = smoothstep(3.22, 3.28, kind) * (1.0 - smoothstep(3.7, 3.8, kind));
    let main = 1.0 - smoothstep(3.7, 3.8, kind);
    let dash = (fract(u / 6.0) - 0.5) * 6.0;
    var paint = stripe(v, 0.055, px) * (1.0 - smoothstep(1.48, 1.5 + px, abs(dash)));
    paint = max(paint, stripe(abs(v) - KERB + 0.45, 0.05, px)) * (1.0 - crossing);
    let bar = abs(fract(v) - 0.5);
    paint = max(paint, (1.0 - smoothstep(0.24, 0.26 + px, bar)) * crossing * step(abs(v), KERB - 0.45)) * main;
    // It goes first where the wheels run, and a repair takes it with it.
    let thin = lumps(at * 1.7) * 0.45 + lumps(at * 6.3) * 0.3 + lumps(at * 19.0) * 0.25;
    let worn = 0.30 + 0.16 * exp(-band * band);
    t.paint = paint * smoothstep(worn, worn + 0.16, thin) * old * (1.0 - t.tar);
    return t;
}

/// A pothole or a crater (holes.rs).
struct Hole {
    // 0 none, 1 a pothole, 2 a crater.
    kind: f32,
    seed: f32,
    // How far out: 1 at the edge. And which way, in turns.
    out: f32,
    turn: f32,
}

fn hole_in(uv: vec2<f32>) -> Hole {
    var h: Hole;
    let tens = floor(uv / 16.0 + 0.5);
    h.kind = tens.x;
    h.seed = tens.y;
    let o = uv - tens * 16.0;
    let a = atan2(o.y, o.x);
    h.turn = a / 6.2831853;
    h.out = length(o) / (1.0 + 0.13 * sin(2.0 * a + h.seed * 1.7) + 0.10 * sin(3.0 * a + h.seed * 2.9) + 0.05 * sin(7.0 * a + h.seed));
    return h;
}

/// Rings spreading on standing water where drops land: how far it tips the surface.
fn rings(p: vec2<f32>, hard: f32, away: f32) -> vec2<f32> {
    let close = 1.0 - smoothstep(6.0, 15.0, away);
    if (hard < 0.02 || close <= 0.0) {
        return vec2<f32>(0.0);
    }
    var tip = vec2<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        let q = p * (3.1 + f32(i) * 0.9) + vec2<f32>(f32(i) * 17.3, f32(i) * 5.9);
        let cell = floor(q);
        let beat = globals.time * 1.15 + hash2(cell + f32(i) * 31.0) * 9.0;
        let r = hash2(cell + floor(beat) * vec2<f32>(3.7, 1.9));
        if (r > 0.15 + 0.85 * hard) {
            continue;
        }
        let o = q - cell - 0.5 - (vec2<f32>(r, fract(r * 7.7)) - 0.5) * 0.3;
        let age = fract(beat);
        let d = length(o);
        let wave = (d - age * 0.34) * 26.0;
        tip += o / max(d, 0.02) * sin(wave) * exp(-wave * wave * 0.12) * (1.0 - age) * smoothstep(0.5, 0.36, d);
    }
    return tip * 0.16 * close;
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
    let bald = smoothstep(0.68, 0.86, scrape);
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
    // (A scrape in the turf is dark earth with roots and dead leaves in it, not sand.)
    w[DIRT] = cover.a * worn * (1.0 - soft) + cover.r * bald * 0.55;
    w[MUD] += cover.r * bald * 0.6;
    w[LITTER] += cover.r * bald * 0.35;

    // --- tracks and lanes ---
    let path = path_at(p);
    let side = sign(path.across);
    var ruts = 0.0;
    var bed = 0.0;
    var tilt = vec2<f32>(0.0);
    let right = vec2<f32>(-path.dir.y, path.dir.x);
    if (abs(path.across) < 5.0 && path.stony < 1.5) {
        // Edges wander and fray.
        let ragged = (lumps(p * 2.9) - 0.5) * 0.45 + (lumps(p * 7.7 + vec2<f32>(7.0, 3.0)) - 0.5) * 0.3;
        let fray = (lumps(vec2<f32>(path.along * 0.32, side * 3.7)) - 0.5) * 0.7 + (clumps - 0.5) * 0.45 + ragged;
        let edge = abs(path.across) + fray;
        // It gives out towards an end that goes nowhere.
        let gone = clamp(-path.stony, 0.0, 1.0);
        let half_width = mix(1.5, 2.05, max(path.stony, 0.0)) - gone * gone * 2.6;
        bed = 1.0 - smoothstep(half_width - 0.5, half_width + 0.4, edge);
        let verge = (1.0 - smoothstep(half_width + 0.3, half_width + 1.9, edge)) * (1.0 - bed);
        // Nobody drives quite the same line twice.
        let line = path.across + (lumps(vec2<f32>(path.along * 0.11, 11.3)) - 0.5) * 0.35;
        let deep = 0.55 + 0.45 * lumps(vec2<f32>(path.along * 0.19, side * 5.1 + 2.0));
        ruts = rut(line) * bed * deep * (1.0 - gone);
        let slope = (rut(line + 0.03) - rut(line - 0.03)) / 0.06 * bed * deep;
        tilt = right * slope * mix(0.085, 0.045, max(path.stony, 0.0)) * (1.0 - gone);
        // Weeds left standing between the wheels, in stretches.
        let strip = (1.0 - smoothstep(0.05, 0.62, abs(line) + (clumps - 0.5) * 0.35 + ragged * 0.7)) * smoothstep(0.25, 0.6, lumps(vec2<f32>(path.along * 0.14, 23.0))) * bed;

        let rest = (1.0 - bed) * (1.0 - verge);
        for (var i = 0; i < COUNT; i++) {
            w[i] *= rest;
        }
        let bare = bed * (1.0 - strip);
        let wheels = smoothstep(0.08, 0.8, ruts + (clumps - 0.5) * 0.3 + ragged * 0.35);
        w[WEEDS] += verge * 0.9 + strip;
        let stony = max(path.stony, 0.0);
        w[TYRES] += bare * wheels * (1.0 - 0.7 * stony);
        w[MUD] += bare * wheels * 0.7 * stony;
        w[DIRT] += bare * (1.0 - wheels) * (1.0 - stony * smoothstep(0.3, 0.6, drift));
        w[STONES] += bare * (1.0 - wheels) * stony * smoothstep(0.3, 0.6, drift);
    }

    // Tarmac, with its edges broken away and mud and weeds creeping over them.
    var tar = 0.0;
    if (path.tar < 7.0) {
        let chew = (lumps(p * 1.7 + vec2<f32>(9.0, 2.0)) - 0.5) * 0.5 + (lumps(p * 5.1 + vec2<f32>(1.0, 8.0)) - 0.5) * 0.22;
        let edge = path.tar + chew;
        tar = 1.0 - smoothstep(3.05, 3.17 + fwidth(path.tar) * 0.5, edge);
        let verge = 1.0 - smoothstep(3.4, 5.4, path.tar + (clumps - 0.5) * 1.4);
        for (var i = 0; i < COUNT; i++) {
            w[i] *= 1.0 - verge;
        }
        let trodden = smoothstep(0.35, 0.65, drift) * (1.0 - smoothstep(3.1, 4.3, path.tar));
        w[WEEDS] += verge * (1.0 - trodden);
        w[DIRT] += verge * trodden;
        bed *= 1.0 - tar;
        ruts *= 1.0 - tar;
        tilt *= 1.0 - tar;
    }

    // --- potholes and craters ---
    var pit = 0.0;
    var spray = 0.0;
    var broken = 0.0;
    var standing = 0.0;
    var gaps = 0.0;
@if(VERTEX_UVS_B) {
    let hole = hole_in(in.uv_b);
    if (hole.kind > 0.5) {
        let grit = (lumps(p * 9.0 + vec2<f32>(3.0, 7.0)) - 0.5) * 0.16 + (lumps(p * 27.0) - 0.5) * 0.08;
        let d = hole.out + grit;
        if (hole.kind < 1.5) {
            pit = 1.0 - smoothstep(0.93, 1.0, d);
            // The tarmac round it is crazed and coming away in pieces.
            broken = (1.0 - smoothstep(1.02, 1.75, d + (lumps(p * 3.0) - 0.5) * 0.6)) * (1.0 - pit);
            // Rain stands in about half of them.
            standing = step(0.5, fract(hole.seed * 0.37)) * (1.0 - smoothstep(0.52, 0.66, hole.out + grit * 0.7));
        } else {
            pit = 1.0 - smoothstep(1.08, 1.2, d);
            broken = (1.0 - smoothstep(1.2, 1.7, d + (lumps(p * 2.0) - 0.5) * 0.5)) * (1.0 - pit);
            // Earth thrown out of it in streaks.
            let flung = lumps(vec2<f32>(hole.turn * 22.0, hole.seed * 3.0)) * 0.6 + lumps(p * 2.7) * 0.4;
            spray = (1.0 - smoothstep(0.35, 0.75, (hole.out - 1.1) / 1.5 + (0.5 - flung) * 1.2)) * (1.0 - smoothstep(2.1, 2.55, hole.out)) * (1.0 - pit);
            standing = step(0.6, fract(hole.seed * 0.29)) * (1.0 - smoothstep(0.34, 0.42, hole.out + grit * 0.5));
        }
        // The cracks themselves, between the pieces.
        let warp = p + (vec2<f32>(lumps(p * 4.0), lumps(p * 4.0 + vec2<f32>(9.0, 31.0))) - 0.5) * 0.22;
        gaps = cracks(warp * 5.5) * broken;
        let loose = max(pit, spray * 0.9);
        for (var i = 0; i < COUNT; i++) {
            w[i] *= 1.0 - loose;
        }
        let stones = smoothstep(0.35, 0.65, lumps(p * 2.2 + vec2<f32>(hole.seed, 3.0)));
        w[STONES] += loose * mix(0.35, 0.9, stones);
        w[select(DIRT, MUD, hole.kind < 1.5 || hole.out < 0.75)] += loose * mix(0.9, 0.4, stones);
        tar *= 1.0 - loose;
        bed *= 1.0 - loose;
    }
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
    albedo *= 1.0 - 0.28 * bald * cover.r;
    albedo *= mix(vec3<f32>(1.0), vec3<f32>(1.24, 1.05, 0.74), smoothstep(0.32, 0.72, broad * 0.6 + scruff * 0.4) * cover.r * (1.0 - bed));
    // Olive and bracken rather than lawn (the same as the blades that stand on it).
    albedo *= mix(vec3<f32>(1.0), vec3<f32>(0.985, 0.88, 1.185), cover.r * (1.0 - bed));

    // --- wet ---
    // Rain stands in the ruts, and in hollows on bare earth; everything round it is dark.
    let level = smoothstep(0.975, 0.995, ng.y);
    let pool = lumps(vec2<f32>(path.along * 0.27 + side * 13.7, 0.5)) * 0.7 + lumps(vec2<f32>(path.along * 0.9, side + 4.0)) * 0.3;
    let lies = ruts * 0.62 + pool * 0.75 - mixed.height * 0.16;
    let hollow = lumps(p * 0.21 + vec2<f32>(5.0, 31.0)) * 0.7 + lumps(p * 0.67) * 0.3;
    let hollows = cover.a * worn * (1.0 - bed) * (0.3 + hollow) - mixed.height * 0.10;
    let sky = weather();
    let soak = (sky.x - 0.35) / 0.65;
    let in_rut = lies + soak * 0.16;
    let in_yard = hollows + soak * 0.15;
    let damp = max(smoothstep(0.45, 0.95, in_rut) * bed, smoothstep(0.55, 0.92, in_yard)) * level;
    var water = max(smoothstep(0.86, 0.90, in_rut) * bed, smoothstep(0.90, 0.94, in_yard)) * level;
    albedo *= mix(1.0, 0.55, damp);
    albedo = mix(albedo, vec3<f32>(0.035, 0.028, 0.02), water * 0.75);

    // Dug earth is dark and damp, darkest at the bottom.
    albedo *= 1.0 - 0.42 * pit - 0.16 * spray;
    albedo = mix(albedo, vec3<f32>(0.035, 0.028, 0.02), standing * 0.8);
    water = max(water * (1.0 - pit), standing);

    // Matte unless wet: rough enough that the sky never glints off the detail as sparkle.
    var rough = clamp(mixed.surface.y, 0.82, 1.0);
    rough = mix(mix(rough, 0.5, damp), 0.06, water);
    let soaked = max(soak, 0.0) * smoothstep(0.55, 0.85, ng.y) * (1.0 - water);
    albedo *= mix(1.0, 0.70, soaked * (1.0 - 0.7 * damp));
    // (Leaves and stalks keep their own gloss: any more and the sky would glitter in them.)
    rough = mix(rough, min(rough, 0.66), soaked * 0.8);

    // --- shape ---
    // The bumps soften with distance and under a film of water.
    // By night too: a torch or headlamps skim the ground, and every grain of it would throw a shadow.
    let dark = 1.0 - smoothstep(7.5, 10.0, -log2(view.exposure * 1.2));
    let bumps = mix(0.75, 0.3, smoothstep(6.0, 45.0, away)) * (1.0 - damp * 0.6) * (1.0 - water) * (1.0 - 0.55 * dark);
    var lean = vec2<f32>(mixed.lean.x, -mixed.lean.y) * bumps + tilt * (1.0 - water);
    var shade = mix(1.0, mixed.surface.x, 0.55) * (1.0 - 0.3 * ruts);
    var wet = max(water, damp * 0.6);

    if (tar > 0.0) {
        let m = 1.0 / 5.0;
        var colour = textureSampleGrad(tar_tex, ground_sampler, p * m, dx * m, dy * m).rgb * vec3<f32>(1.95, 1.91, 1.85);
        // Years of patching and weather: long repairs, paler wheel tracks, silt towards the edges.
        let mend = smoothstep(0.60, 0.64, lumps(vec2<f32>(path.along * 0.055, 31.0)) * 0.55 + lumps(vec2<f32>(path.along * 0.4, floor(path.across / 1.6 + 0.5) * 7.0)) * 0.45);
        colour *= mix(1.0, 0.74, mend) * (0.86 + 0.22 * broad + 0.10 * drift);
        colour *= 1.0 + 0.10 * rut(path.across * 0.62);
        let silt = smoothstep(1.7, 3.2, path.tar + (clumps - 0.5) * 1.3) * smoothstep(0.3, 0.6, drift + 0.15);
        colour = mix(colour, vec3<f32>(0.115, 0.098, 0.074), silt * 0.62);
        // What's left of the white line down the middle.
        let px = max(abs(dot(dx, right)), abs(dot(dy, right)));
        let dash = path.along / 9.0;
        let on = smoothstep(0.0, 0.02 + fwidth(dash), 0.34 - abs(fract(dash) - 0.5) * 1.0 - 0.17);
        let left = 0.35 + 0.65 * smoothstep(0.35, 0.6, lumps(p * 0.7 + vec2<f32>(4.0, 66.0)) * 0.6 + lumps(p * 4.3) * 0.4);
        colour = mix(colour, vec3<f32>(0.50, 0.49, 0.45), stripe(path.across, 0.06, px) * on * left * 0.75 * step(1.5, path.stony) * step(path.stony, 2.5) * (1.0 - silt));
        // In a town, everything that has happened to the street.
        var smooth_ = 0.0;
        if (path.stony > 2.5) {
            let across = max(px, 0.002);
            let s = street_at(path.along, path.across, path.stony, across);
            let grey = vec3<f32>(dot(colour, vec3<f32>(0.33)));
            colour = mix(colour, grey, s.patched * 0.7) * s.shade * 1.22;
            colour = mix(colour, colour * vec3<f32>(0.32, 0.32, 0.34), s.tar);
            colour = mix(colour, vec3<f32>(0.42, 0.41, 0.37) * (0.75 + 0.4 * broad), s.paint * 0.88);
            colour = mix(colour, vec3<f32>(0.095, 0.075, 0.052) * (0.7 + 0.6 * clumps), s.dirt * 0.8);
            smooth_ = max(s.patched * 0.5, max(s.tar, s.paint * 0.6));
        }
        // Rain lies in the dips.
        // (Bent out of line, or the noise's own squares would show as straight shores.)
        let bent = p + (vec2<f32>(lumps(p * 0.55 + vec2<f32>(21.0, 4.0)), lumps(p * 0.55 + vec2<f32>(6.0, 47.0))) - 0.5) * 2.6;
        let across_it = vec2<f32>(bent.x * 0.80 - bent.y * 0.60, bent.x * 0.60 + bent.y * 0.80);
        let low = lumps(bent * 0.24 + vec2<f32>(5.0, 90.0)) * 0.60 + lumps(across_it * 0.9 + vec2<f32>(3.0, 14.0)) * 0.33 + lumps(p * 3.7) * 0.07 + silt * 0.05 + soak * 0.075;
        let moist = smoothstep(0.42, 0.66, low);
        let pond = smoothstep(0.70, 0.73, low) * smoothstep(0.975, 0.995, ng.y) * (1.0 - step(0.01, broken));
        colour *= mix(1.0, 0.62, moist);
        colour = mix(colour, vec3<f32>(0.030, 0.029, 0.027), pond * 0.75);
        colour *= mix(1.0, 0.68, soaked * (1.0 - 0.8 * moist));
        colour *= (1.0 - 0.75 * gaps) * (1.0 - 0.22 * broken);
        let s = textureSampleGrad(tar_surface, ground_sampler, p * m, dx * m, dy * m).rg;
        let n2 = textureSampleGrad(tar_normal, ground_sampler, p * m, dx * m, dy * m).rg * 2.0 - 1.0;
        albedo = mix(albedo, colour, tar);
        rough = mix(rough, mix(mix(clamp(s.y, 0.75, 1.0), 0.55, moist) * mix(1.0, 0.62, soaked), 0.07, pond), tar);
        lean = mix(lean, vec2<f32>(n2.x, -n2.y) * mix(0.55, 0.0, smoothstep(4.0, 26.0, away)) * (1.0 - pond) * (1.0 - smooth_) * (1.0 - 0.45 * soaked), tar);
        shade = mix(shade, mix(1.0, s.x, 0.7), tar);
        wet = mix(wet, max(pond, max(moist * 0.5, soaked * 0.7)), tar);
        water = mix(water, pond, tar);
    }
    let n = normalize(ng + vec3<f32>(lean.x, 0.0, lean.y));
    let tip = rings(p, sky.z, away) * water;
    pbr_input.N = normalize(mix(n, vec3<f32>(tip.x, 1.0, tip.y), water));

    pbr_input.material.base_color = vec4<f32>(albedo, 1.0);
    pbr_input.material.perceptual_roughness = rough;
    pbr_input.material.metallic = 0.0;
    pbr_input.material.reflectance = mix(vec3<f32>(0.15), vec3<f32>(0.36), wet);
    pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * mix(shade, 1.0, water);
    // On a clear day the sunlit ground all round throws its light into the shade as well, which no
    // sky map knows about. (Such days are the only ones exposed for this much light. It goes in as a
    // glow, already exposed, since occlusion can't be carried over to the lighting pass above 1.)
    let bounced = 0.52 * smoothstep(12.05, 12.9, -log2(view.exposure * 1.2));
    pbr_input.material.emissive = vec4<f32>(albedo * vec3<f32>(1.0, 0.94, 0.84) * mix(shade, 0.0, water) * bounced, 0.0);

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    return out;
}
