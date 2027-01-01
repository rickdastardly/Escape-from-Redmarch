// Town surfaces: any StandardMaterial (with its relief parallax) plus wear laid over it in world
// space, so big walls and long roads never show their texture's repeating grid.
//
// The wear comes from one smooth, low-frequency texture (tools/tex_pipeline, grunge.ktx2), read
// at two sizes that never line up and at two angles. Because it's placed by world position, it
// runs straight across the joins between wall pieces. Nothing in it is finer than about a third
// of a metre, so it can't speckle.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_bindings;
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

struct Wear {
    // rgb: what grime multiplies the colour by. a: how much of it there is, 0..1.
    grime: vec4<f32>,
    // x, y: metres per repeat of the big and small grunge. z: light and dark variation.
    // w: how strongly rain streaks show on walls.
    size: vec4<f32>,
    // x: blend in a second, turned copy of the texture (for surfaces with no courses to line up).
    // y: share of the ground under puddles. z: how much rougher grime is. w: damp around puddles.
    ground: vec4<f32>,
}

struct Surface {
    wear: Wear,
    // Metres per repeat of the base textures, how much of their fine contrast to calm away, the
    // roughness to even them out to, and by how much.
    base: vec4<f32>,
    // Brickwork: two shifts that put its courses back on themselves. Zero for the rest.
    shifts: vec4<f32>,
    // Tarmac: the road's middle line (z), half its width, and where the zebra crossing is (x).
    // Zero width for everything that isn't a road. w: 1 for roofs, 2 for walls whose render has
    // come away in places, 3 for walls of cast concrete, 4 for painted metal, 5 for painted timber,
    // 6 for papered rooms and 7 for painted ones.
    road: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var grunge_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var grunge_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> surface: Surface;

fn turn(p: vec2<f32>) -> vec2<f32> {
    // 37 degrees.
    return vec2<f32>(p.x * 0.7986 - p.y * 0.6018, p.x * 0.6018 + p.y * 0.7986);
}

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

/// How much of a line `half` metres either side of `d` = 0 covers a pixel `px` metres wide. Lines
/// thinner than a pixel fade instead of breaking up.
fn line(d: f32, half: f32, px: f32) -> f32 {
    let soft = max(px, half * 0.3);
    return (1.0 - smoothstep(half - soft * 0.5, half + soft * 0.5, abs(d))) * min(1.0, half * 2.0 / px);
}

/// Inside a box of half size `b` round the origin (negative inside).
fn box_edge(p: vec2<f32>, b: vec2<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
}

struct Tarmac {
    // Multiplies the tarmac's colour.
    shade: f32,
    // Tar poured over cracks and round repairs: black, smooth, slightly proud.
    tar: f32,
    // Newer tarmac, evener than the old.
    patched: f32,
    dirt: f32,
    paint: f32,
}

/// Everything that has happened to the road: dug up and patched, cracked and sealed, driven on,
/// painted, and never swept. `u` runs along it, `v` across from the middle.
fn tarmac(u: f32, v: f32, px: f32) -> Tarmac {
    let half = surface.road.y;
    var t: Tarmac;
    let at = vec2<f32>(u, v);
    let ragged = (lumps(at * 3.1) - 0.5) * 0.05 + (lumps(at * 11.0) - 0.5) * 0.015;

    // A trench down one side where they laid a pipe, dug and filled in lengths, and patches.
    let length_ = 14.0;
    let run = floor(u / length_);
    let dug = step(0.42, hash2(vec2<f32>(run, 3.0)));
    let trench = box_edge(vec2<f32>(u - (run + 0.5) * length_, v + 1.45), vec2<f32>(length_ * 0.5 - 0.6 - hash2(vec2<f32>(run, 8.0)) * 3.0, 0.38)) + ragged;
    var edge = select(9.0, trench, dug > 0.5);
    var tone = hash2(vec2<f32>(run, 21.0));
    let cell = floor(u / 5.3);
    let r = vec3<f32>(hash2(vec2<f32>(cell, 41.0)), hash2(vec2<f32>(cell, 57.0)), hash2(vec2<f32>(cell, 73.0)));
    if (r.x > 0.45) {
        let c = vec2<f32>((cell + 0.3 + r.y * 0.4) * 5.3, mix(-0.75, 0.75, r.z) * half);
        let patch_ = box_edge(at - c, vec2<f32>(0.45 + r.z * 0.75, 0.4 + r.y * 0.55)) + ragged;
        if (patch_ < edge) {
            edge = patch_;
            tone = r.x;
        }
    }
    t.patched = 1.0 - smoothstep(-0.02, 0.02 + px, edge);
    t.shade = mix(1.0, mix(0.62, 0.85, tone), t.patched);
    t.tar = line(edge, 0.028, px) * step(0.35, tone);

    // Cracks that were sealed with tar, wandering down the lanes and now and then across.
    let wander = (lumps(vec2<f32>(u * 0.21, 5.0)) - 0.5) * 1.5 + (lumps(vec2<f32>(u * 1.1, 9.0)) - 0.5) * 0.35 + (lumps(vec2<f32>(u * 4.7, 2.0)) - 0.5) * 0.08;
    let old = 1.0 - t.patched;
    let along = line(v - 0.85 - wander, 0.022, px) * smoothstep(0.42, 0.5, lumps(vec2<f32>(u * 0.12, 33.0)));
    let k = floor(u / 7.9);
    let sway = (lumps(vec2<f32>(v * 0.7, k * 3.3)) - 0.5) * 1.3 + (lumps(vec2<f32>(v * 3.9, k * 7.1)) - 0.5) * 0.2;
    let across = line(u - (k + 0.5 + (hash2(vec2<f32>(k, 5.0)) - 0.5) * 0.5) * 7.9 - sway, 0.02, px) * step(0.3, hash2(vec2<f32>(k, 77.0)));
    t.tar = max(t.tar, max(along, across) * old);
    // And ones that weren't: thin, dark, with branches near the edges.
    let fine = (lumps(vec2<f32>(u * 0.6, 51.0)) - 0.5) * 1.1 + (lumps(vec2<f32>(u * 3.3, 57.0)) - 0.5) * 0.3 + (lumps(vec2<f32>(u * 9.0, 61.0)) - 0.5) * 0.09;
    let open_ = max(line(v + half - 1.15 - fine, 0.008, px), line(v - half + 1.0 + fine * 0.8, 0.008, px) * step(0.5, lumps(vec2<f32>(u * 0.09, 70.0))));
    t.shade *= 1.0 - 0.6 * open_ * old;

    // Tyres have polished two paler bands down each lane, with a drip of oil between them.
    let lane = abs(abs(v) - half * 0.5);
    t.shade *= 1.0 + 0.10 * exp(-pow((lane - 0.72) / 0.3, 2.0)) - 0.16 * exp(-pow(lane / 0.28, 2.0)) * lumps(vec2<f32>(u * 0.35, 90.0));

    // Mud and leaf mould wash into the gutters.
    let gutter = half - abs(v);
    t.dirt = smoothstep(0.62, 0.05, gutter + (lumps(at * 0.8) - 0.5) * 0.7 + (lumps(at * 4.0) - 0.5) * 0.18);

    // Paint, last done years before the war: broken centre line, edge lines and a zebra crossing.
    let zebra = abs(u - surface.road.z);
    let dash = (fract(u / 6.0) - 0.5) * 6.0;
    var paint = line(v, 0.055, px) * (1.0 - smoothstep(1.48, 1.5 + px, abs(dash))) * step(3.4, zebra);
    paint = max(paint, line(abs(v) - half + 0.45, 0.05, px) * step(2.0, zebra));
    let bar = (fract(v / 1.0) - 0.5) * 1.0;
    paint = max(paint, (1.0 - smoothstep(0.24, 0.26 + px, abs(bar))) * (1.0 - smoothstep(1.3, 1.32 + px, zebra)) * step(abs(v), half - 0.3));
    // It goes first where the wheels run, and a repair takes it with it.
    let thin = lumps(at * 1.7) * 0.45 + lumps(at * 6.3) * 0.3 + lumps(at * 19.0) * 0.25;
    let worn = 0.30 + 0.16 * exp(-pow((lane - 0.72) / 0.35, 2.0));
    t.paint = paint * smoothstep(worn, worn + 0.16, thin) * (1.0 - t.patched) * (1.0 - open_) * (1.0 - t.tar);
    return t;
}

/// How far gone the face of a wall is there: it lets go in ragged patches, sooner near the ground,
/// where the damp gets up. Above zero it has come off.
fn letting_go(p: vec2<f32>, high: f32, hold: f32) -> f32 {
    let broad = lumps(p * vec2<f32>(0.21, 0.27) + 31.0) * 0.50 + lumps(p * 0.83 + 5.0) * 0.27 + 0.10 * (1.0 - smoothstep(0.0, 1.8, high)) - hold;
    // (The finer two can't add up to enough: most of any wall is sound.)
    if (broad < -0.40) {
        return broad + 0.115;
    }
    return broad + lumps(p * 3.1) * 0.15 + lumps(p * 11.0) * 0.08;
}

struct Break {
    // Above zero it has come off.
    gone: f32,
    // How near the crazing between two flakes is, in metres.
    craze: f32,
}

/// The same, as it really breaks: render doesn't wear away in round blobs, it goes a flake at a
/// time, each with straight-ish sides. `whole` is what `letting_go` says there.
fn flaked(p: vec2<f32>, high: f32, hold: f32, whole: f32, px: f32) -> Break {
    let near = 1.0 - smoothstep(0.010, 0.030, px);
    if (near <= 0.0 || abs(whole) > 0.13) {
        return Break(whole, 1.0);
    }
    let size = vec2<f32>(0.115, 0.088);
    let bent = p + (vec2<f32>(lumps(p * 14.0), lumps(p * 14.0 + 40.0)) - 0.5) * 0.050 + (vec2<f32>(lumps(p * 60.0), lumps(p * 60.0 + 9.0)) - 0.5) * 0.010;
    let home = floor(bent / size);
    var best = 1e3;
    var next = 1e3;
    var flake = p;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let cell = home + vec2<f32>(f32(x), f32(y));
            let at = (cell + 0.12 + 0.76 * vec2<f32>(hash2(cell + 3.0), hash2(cell + 57.0))) * size;
            let d = distance(at, bent);
            if (d < best) {
                next = best;
                best = d;
                flake = at;
            } else {
                next = min(next, d);
            }
        }
    }
    let one = letting_go(flake, high, hold);
    return Break(mix(whole, one, 0.82 * near), mix(1.0, (next - best) * 0.5, near));
}

struct Face {
    colour: vec3<f32>,
    rough: f32,
    // How much of the wall's own bumps are left.
    bumps: f32,
    // How it leans there, along the wall and down it.
    tilt: vec2<f32>,
}

/// Old render: hairline cracks, and patches that have come away and left the bricks showing.
/// `speck` is how much lighter or darker than its surroundings the wall's own texture is.
fn old_render(p: vec2<f32>, high: f32, colour: vec3<f32>, rough: f32, tone: f32, speck: f32) -> Face {
    var f = Face(colour, rough, 1.0, vec2<f32>(0.0));
    let px = max(length(fwidth(p)) * 0.7, 0.0015);
    // Cracks follow a line nobody drew, and only where the wall has moved.
    let moved = smoothstep(0.50, 0.62, lumps(p * 0.19 + 3.0));
    if (moved > 0.0 && px < 0.05) {
        let c = lumps(p * vec2<f32>(0.62, 0.40) + 70.0) * 0.62 + lumps(p * 2.3 + 11.0) * 0.24 + lumps(p * 9.0) * 0.09 + lumps(p * 27.0) * 0.05 - 0.5;
        let off = abs(c) / max(length(vec2<f32>(dpdx(c), dpdy(c))) / px, 0.12);
        f.colour *= 1.0 - 0.62 * line(off, 0.0035, px) * moved;
    }

    let hold = 0.655 - surface.road.x;
    let whole = letting_go(p, high, hold);
    let soft = max(fwidth(whole), 0.002);
    if (whole < -0.16) {
        return f;
    }
    let here = flaked(p, high, hold, whole, px);
    // What's a centimetre and a half further up: under a top edge it's in shadow, and a bottom edge
    // catches the light.
    let near = 1.0 - smoothstep(0.006, 0.020, px);
    let up = p - vec2<f32>(0.004, 0.015);
    var above = whole;
    if (near > 0.0) {
        above = flaked(up, high, hold, letting_go(up, high, hold), px).gone;
    }
    // The skim coat has gone further than the coat under it, which is sandy and rough.
    let sand = mix(colour, vec3<f32>(0.36, 0.31, 0.24), 0.62) * (0.70 + 0.4 * tone) * (1.0 + speck * 1.6) * (0.86 + 0.28 * lumps(p * 90.0));
    let skim = 0.030;
    let coat = smoothstep(-skim - soft, -skim + soft, here.gone);
    f.colour = mix(f.colour, sand, coat);
    f.rough = mix(f.rough, 0.95, coat);
    f.colour *= 1.0 - 0.22 * coat * near * (1.0 - smoothstep(-skim - 0.004, -skim + 0.004, above));
    // It's cracked right through round what has fallen, a flake at a time.
    let loose = smoothstep(-0.080, -0.020, here.gone) * near;
    f.colour *= 1.0 - 0.60 * loose * line(here.craze, 0.0014, px);

    let bare = smoothstep(-soft, soft, here.gone);
    f.colour *= 1.0 + 0.14 * near * (1.0 - bare) * smoothstep(-0.004, 0.004, above);
    if (bare > 0.0) {
        let row = floor(p.y / 0.075);
        let run = p.x / 0.225 + 0.5 * (row - 2.0 * floor(row * 0.5)) + 0.03 * hash2(vec2<f32>(row, 5.0));
        let brick = vec2<f32>(floor(run), row);
        let q = vec2<f32>((fract(run) - 0.5) * 0.225, (fract(p.y / 0.075) - 0.5) * 0.075);
        let b = vec2<f32>(0.1065, 0.0325);
        // Chipped along their edges.
        let edge = box_edge(q, b) + (lumps(p * 70.0) - 0.5) * 0.005 + smoothstep(0.62, 0.80, lumps(p * 17.0 + 80.0)) * 0.007;
        // From across the street a joint is thinner than a pixel: only its share of the colour is left.
        let far = smoothstep(0.012, 0.035, px);
        let joint = mix(smoothstep(-0.002 - px * 0.5, 0.002 + px * 0.5, edge), 0.18, far);
        // Each came out of the kiln its own colour, a few of them burnt nearly blue.
        let kiln = mix(hash2(brick), 0.5, far);
        var fired = mix(vec3<f32>(0.170, 0.060, 0.036), vec3<f32>(0.285, 0.130, 0.078), kiln);
        fired = mix(fired, vec3<f32>(0.085, 0.052, 0.046), step(0.86, mix(hash2(brick + 31.0), 0.5, far)) * 0.8);
        // Fire marks, pores and the odd white bloom of salt.
        fired *= (0.66 + 0.40 * lumps(p * 31.0) + 0.34 * lumps(p * vec2<f32>(83.0, 130.0))) * (1.0 + speck * 2.2);
        fired = mix(fired, vec3<f32>(0.33, 0.30, 0.27), smoothstep(0.60, 0.95, lumps(p * 2.7 + 21.0) * 0.6 + lumps(p * 13.0) * 0.4) * 0.6);
        let lime = vec3<f32>(0.235, 0.210, 0.175) * (0.62 + 0.5 * lumps(p * 110.0)) * (1.0 + speck * 2.0);
        var under = mix(fired, lime, joint);
        // Smears of render that wouldn't let go, most of them near the edge.
        let stuck = lumps(p * 6.1 + 15.0) * 0.46 + lumps(p * 19.0) * 0.34 + lumps(p * 57.0) * 0.20;
        let left = smoothstep(0.60, 0.68, stuck + 0.10 * (1.0 - smoothstep(0.0, 0.09, here.gone)));
        under = mix(under, sand * 0.94, left * 0.85);
        // What's left of the render stands proud of it: a shadow under the top edge.
        under *= mix(0.42, 1.0, smoothstep(-0.004, 0.004, above) * 0.75 + 0.25 * smoothstep(0.0, 0.05, here.gone));
        f.colour = mix(f.colour, under, bare);
        f.rough = mix(f.rough, 0.93, bare);
        f.bumps = 1.0 - bare;
        // Bricks are rounded off towards joints that have been raked out by the weather.
        let side = select(vec2<f32>(0.0, sign(q.y)), vec2<f32>(sign(q.x), 0.0), abs(q.x) - b.x > abs(q.y) - b.y);
        let fall = smoothstep(-0.009, -0.001, edge) * (1.0 - smoothstep(0.001, 0.006, edge));
        let rub = vec2<f32>(lumps(p * 48.0 + 7.0), lumps(p * 48.0 + 90.0)) - 0.5;
        f.tilt = (side * fall * 0.75 * (1.0 - left) + rub * 0.34) * bare * near;
    }
    // The broken edge itself faces up or down.
    let lip = (smoothstep(-0.004, 0.004, above) - smoothstep(-0.004, 0.004, here.gone)) * near;
    f.tilt.y -= lip * 0.40;
    return f;
}

/// Cast concrete: the joints and tie holes its shuttering left, and corners blown off by the
/// rusting bars inside.
fn cast_wall(p: vec2<f32>, high: f32, colour: vec3<f32>, rough: f32, tone: f32, speck: f32) -> Face {
    var f = Face(colour, rough, 1.0, vec2<f32>(0.0));
    let px = max(length(fwidth(p)) * 0.7, 0.0015);
    let lift = vec2<f32>(2.4, 1.2);
    let sheet = floor(p / lift);
    let q = (fract(p / lift) - 0.5) * lift;
    // Each sheet of ply came off a slightly different grey.
    f.colour *= 0.90 + 0.20 * hash2(sheet + 13.0);
    f.colour *= 1.0 - 0.45 * max(line(lift.x * 0.5 - abs(q.x), 0.004, px), line(lift.y * 0.5 - abs(q.y), 0.004, px));
    let tie = length(abs(q) - vec2<f32>(0.6, 0.3));
    f.colour *= 1.0 - 0.75 * (1.0 - smoothstep(0.014 - px * 0.5, 0.014 + px * 0.5, tie)) * min(1.0, 0.028 / px);

    let hold = 0.70;
    let whole = letting_go(p, high, hold);
    let soft = max(fwidth(whole), 0.002);
    let bar = abs(fract(p.x / 0.28) - 0.5) * 0.28;
    let tied = abs(fract(p.y / 0.33) - 0.5) * 0.33;
    // Rust weeps down the face from the bars.
    let weep = smoothstep(-0.05, 0.02, letting_go(p - vec2<f32>(0.0, 0.30), high, hold)) * smoothstep(0.09, 0.0, bar) * (0.5 + 0.5 * lumps(vec2<f32>(p.x * 23.0, p.y * 1.5)));
    f.colour *= mix(vec3<f32>(1.0), vec3<f32>(0.62, 0.40, 0.25), weep * 0.8);
    let near = 1.0 - smoothstep(0.006, 0.020, px);
    if (whole < -0.16) {
        return f;
    }
    let here = flaked(p, high, hold, whole, px);
    let up = p - vec2<f32>(0.005, 0.022);
    var above = whole;
    if (near > 0.0) {
        above = flaked(up, high, hold, letting_go(up, high, hold), px).gone;
    }
    let bare = smoothstep(-soft, soft, here.gone);
    f.colour *= 1.0 - 0.55 * smoothstep(-0.10, -0.025, here.gone) * near * line(here.craze, 0.0014, px);
    f.colour *= 1.0 + 0.14 * near * (1.0 - bare) * smoothstep(-0.004, 0.004, above);
    if (bare > 0.0) {
        let stones = lumps(p * 55.0) * 0.6 + lumps(p * 120.0) * 0.4;
        var under = vec3<f32>(0.120, 0.106, 0.090) * (1.0 + speck * 2.0) * mix(0.55 + 0.9 * stones, 1.0, smoothstep(0.004, 0.012, px));
        let rod = max(line(bar, 0.007, px), line(tied, 0.004, px));
        under = mix(under, vec3<f32>(0.115, 0.045, 0.020), rod);
        under *= mix(0.36, 1.0, smoothstep(-0.004, 0.004, above) * 0.8 + 0.2 * smoothstep(0.0, 0.05, here.gone));
        f.colour = mix(f.colour, under, bare);
        f.rough = mix(f.rough, 0.95, bare);
        f.bumps = 1.0 - bare * 0.7;
        f.tilt = (vec2<f32>(lumps(p * 55.0 + 2.0), lumps(p * 55.0 + 61.0)) - 0.5) * 0.9 * bare * near;
    }
    f.tilt.y -= (smoothstep(-0.004, 0.004, above) - smoothstep(-0.004, 0.004, here.gone)) * near * 0.45;
    return f;
}

/// Paint on something small that has stood outside for years: gutters, frames, shutter boxes, shop
/// fronts. It chips, and what's under it rusts and runs, or goes grey if it's wood.
fn old_paint(p: vec2<f32>, colour: vec3<f32>, rough: f32, tone: f32, metal: bool) -> Face {
    var f = Face(colour, rough, 1.0, vec2<f32>(0.0));
    let px = max(length(fwidth(p)) * 0.7, 0.0008);
    let near = 1.0 - smoothstep(0.004, 0.016, px);
    // Faded by the sun, unevenly.
    let grey = vec3<f32>(dot(colour, vec3<f32>(0.3, 0.5, 0.2)));
    f.colour = mix(colour, grey * 1.18 + 0.006, 0.10 + 0.30 * tone) * (0.90 + 0.20 * lumps(p * 3.7 + 9.0));
    let wide = lumps(p * 1.1 + vec2<f32>(17.0, 3.0));
    let c = lumps(p * 8.0 + 4.0) * 0.20 + lumps(p * 27.0) * 0.27 + lumps(p * 71.0) * 0.23 + lumps(p * 190.0) * 0.08 + wide * 0.44 - 0.790;
    let soft = max(fwidth(c), 0.006);
    let chip = smoothstep(-soft, soft, c);
    let run = smoothstep(0.60, 0.86, lumps(vec2<f32>(p.x * 37.0, p.y * 1.4)) * 0.62 + wide * 0.50);
    var under = vec3<f32>(0.150, 0.135, 0.115) * (0.62 + 0.62 * lumps(vec2<f32>(p.x * 150.0, p.y * 7.0)));
    if (metal) {
        under = mix(vec3<f32>(0.048, 0.022, 0.013), vec3<f32>(0.170, 0.068, 0.026), lumps(p * 47.0) * 0.7 + lumps(p * 130.0) * 0.3);
        f.colour = mix(f.colour, f.colour * vec3<f32>(0.70, 0.46, 0.30) + vec3<f32>(0.012, 0.004, 0.001), run * 0.62);
        // It lifts round the edge before it goes.
        f.colour = mix(f.colour, under * 0.8 + colour * 0.35, smoothstep(-0.075, -0.015, c) * 0.55);
    } else {
        f.colour *= 1.0 - 0.22 * run;
    }
    f.colour = mix(f.colour, f.colour * 1.30 + 0.008, smoothstep(-0.022, -0.008, c) * (1.0 - chip) * near);
    f.colour = mix(f.colour, under, chip);
    f.rough = mix(saturate(rough + 0.16 * tone), 0.94, chip);
    f.tilt = (vec2<f32>(lumps(p * 40.0 + 2.0), lumps(p * 40.0 + 61.0)) - 0.5) * (0.05 + 0.30 * chip) * near;
    return f;
}

/// The walls of a room nobody has heated for years: damp from the top and the bottom, mould, and
/// paper (or paint) that has let go of the plaster.
fn indoors(p: vec2<f32>, high: f32, let_go: f32, colour: vec3<f32>, rough: f32, papered: bool) -> Face {
    var f = Face(colour, rough, 1.0, vec2<f32>(0.0));
    let px = max(length(fwidth(p)) * 0.7, 0.0008);
    let near = 1.0 - smoothstep(0.004, 0.016, px);
    // Worst under the ceiling and just over the floor.
    let ends = smoothstep(1.55, 2.75, high) * 0.11 + (1.0 - smoothstep(0.05, 0.80, high)) * 0.06 + let_go * 0.21 - 0.155;
    // Water has come through and dried, more than once, and left a tide mark each time.
    let wet = lumps(p * vec2<f32>(0.55, 0.42) + 23.0) * 0.58 + lumps(p * 1.7 + 2.0) * 0.25 + lumps(p * 5.1) * 0.12 + lumps(p * 15.0) * 0.05 + ends;
    if (wet > 0.60) {
        let faint = 0.15 + 0.75 * lumps(p * 3.1 + 77.0);
        for (var i = 0; i < 3; i++) {
            let d = wet - (0.615 + 0.050 * f32(i));
            f.colour *= mix(vec3<f32>(1.0), vec3<f32>(0.95, 0.91, 0.83), smoothstep(-0.01, 0.05, d));
            f.colour *= mix(vec3<f32>(1.0), vec3<f32>(0.85, 0.76, 0.62), smoothstep(-0.006, 0.0, d) * (1.0 - smoothstep(0.0, 0.030, d)) * faint);
        }
    }
    // Hands, chair backs, and the dust that settles above a skirting board.
    f.colour *= 1.0 - 0.13 * lumps(p * 2.3 + 40.0) * (1.0 - smoothstep(0.9, 1.5, high)) - 0.20 * (1.0 - smoothstep(0.10, 0.34, high));

    // Where it has come off.
    let strip = vec2<f32>(p.x / 0.53, 0.0);
    let nth = floor(strip.x);
    let seam = abs(fract(strip.x) - 0.5) * 2.0;
    var off = lumps(p * vec2<f32>(0.90, 0.52) + 57.0) * 0.58 + lumps(p * 2.6 + 13.0) * 0.21 + lumps(p * 8.3) * 0.08 + lumps(p * 29.0) * 0.06 + ends * 1.15 - 0.705;
    if (papered) {
        // It starts at a seam, and one length hangs on better than the next.
        off += 0.050 * smoothstep(0.72, 1.0, seam) + 0.10 * (hash2(vec2<f32>(nth, 7.0)) - 0.5);
        f.colour *= 1.0 - 0.20 * line((1.0 - seam) * 0.265, 0.0009, px);
    }
    let soft = max(fwidth(off), 0.003);
    let bare = smoothstep(-soft, soft, off);
    // Torn paper is white inside; paint shows the colour before it.
    if (off > -0.045 - soft) {
        let rim = 0.002 + 0.030 * smoothstep(0.35, 0.75, lumps(p * 4.3 + 19.0));
        let torn = smoothstep(-rim - soft, -rim + soft, off + (lumps(p * 63.0) - 0.5) * 0.014);
        let core = select(mix(vec3<f32>(0.20, 0.27, 0.23), colour, 0.25), vec3<f32>(0.36, 0.33, 0.27), papered);
        f.colour = mix(f.colour, core * (0.80 + 0.3 * lumps(p * 80.0)), torn * 0.9);
    }
    if (bare > 0.0) {
        // What's still up curls out over what isn't.
        let above = lumps((p - vec2<f32>(0.004, 0.014)) * 8.3) * 0.13 - lumps(p * 8.3) * 0.13 + lumps((p - vec2<f32>(0.004, 0.014)) * 2.6 + 13.0) * 0.24 - lumps(p * 2.6 + 13.0) * 0.24;
        // Old plaster: patched, crazed, and streaked with paste.
        let paste = lumps(vec2<f32>(p.x * 21.0, p.y * 3.1)) * 0.5 + lumps(p * 37.0) * 0.5;
        var plaster = mix(vec3<f32>(0.285, 0.262, 0.222), vec3<f32>(0.385, 0.362, 0.316), lumps(p * 3.3 + 71.0)) * (0.78 + 0.36 * paste);
        let c = lumps(p * vec2<f32>(1.3, 0.9) + 90.0) * 0.60 + lumps(p * 4.7 + 11.0) * 0.27 + lumps(p * 17.0) * 0.13 - 0.5;
        // (A crack runs out before it can come round to where it began.)
        let runs = smoothstep(0.50, 0.66, lumps(p * vec2<f32>(2.1, 1.2) + 141.0));
        plaster *= 1.0 - 0.34 * runs * line(abs(c) / max(length(vec2<f32>(dpdx(c), dpdy(c))) / px, 0.3), 0.0016, px);
        plaster *= mix(0.62, 1.0, smoothstep(-0.002, 0.020, off + above));
        // (The wet has been at this as well.)
        plaster *= mix(vec3<f32>(1.0), vec3<f32>(0.80, 0.72, 0.58), smoothstep(0.60, 0.74, wet));
        f.colour = mix(f.colour, plaster, bare);
        f.rough = mix(f.rough, 0.96, bare);
        f.tilt = (vec2<f32>(lumps(p * 33.0 + 2.0), lumps(p * 33.0 + 61.0)) - 0.5) * 0.16 * bare * near;
    }
    // Mould, in colonies, where it stays damp.
    let damp = smoothstep(0.66, 0.90, lumps(p * 0.8 + 5.0) * 0.5 + lumps(p * 2.9 + 31.0) * 0.3 + ends * 1.7);
    if (damp > 0.0) {
        let spots = smoothstep(0.66, 0.92, lumps(p * 34.0 + 3.0) * 0.36 + lumps(p * 95.0) * 0.36 + lumps(p * 240.0) * 0.28 + damp * 0.24);
        let haze = smoothstep(0.25, 1.0, damp) * 0.20;
        f.colour = mix(f.colour, vec3<f32>(0.030, 0.034, 0.026), max(spots * damp * damp * 0.50, haze * (0.35 + 0.65 * lumps(p * 9.0))));
    }
    return f;
}

@if(VERTEX_UVS && VERTEX_TANGENTS && !BINDLESS)
struct Laid {
    colour: vec3<f32>,
    // Occlusion, roughness, metal.
    orm: vec3<f32>,
    normal: vec3<f32>,
}

/// The base textures read at `uv`, with a cheap two-step version of the relief. `slope` is how far
/// the texture moves per unit of depth.
@if(VERTEX_UVS && VERTEX_TANGENTS && !BINDLESS)
fn lay(uv: vec2<f32>, slope: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, t: vec3<f32>, b: vec3<f32>, n: vec3<f32>) -> Laid {
    let first = textureSampleGrad(pbr_bindings::depth_map_texture, pbr_bindings::depth_map_sampler, uv, dx, dy).r;
    let second = textureSampleGrad(pbr_bindings::depth_map_texture, pbr_bindings::depth_map_sampler, uv + slope * first, dx, dy).r;
    let at = uv + slope * (first + second) * 0.5;
    var laid: Laid;
    laid.colour = textureSampleGrad(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, at, dx, dy).rgb * pbr_bindings::material.base_color.rgb;
    laid.orm = textureSampleGrad(pbr_bindings::metallic_roughness_texture, pbr_bindings::metallic_roughness_sampler, at, dx, dy).rgb;
    laid.orm.g *= pbr_bindings::material.perceptual_roughness;
    let nt = textureSampleGrad(pbr_bindings::normal_map_texture, pbr_bindings::normal_map_sampler, at, dx, dy).rg * 2.0 - 1.0;
    laid.normal = normalize(t * nt.x + b * nt.y + n * sqrt(max(0.05, 1.0 - dot(nt, nt))));
    return laid;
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
    mesh_in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    let wear = surface.wear;
    var in = mesh_in;
    // (0.35 is an ordinary damp day, which is what the shares of puddles are given for.)
    let sky = weather();
    let soak = (sky.x - 0.35) / 0.65;
@if(VERTEX_UVS_A && VERTEX_TANGENTS) {
    // Buildings are made of separate boxes, each with its texture starting from its own corner.
    // Laying the texture out by world position instead makes brick courses run straight across
    // the joins: above a door, along a terrace, round a yard.
    let tw = normalize(in.world_tangent.xyz);
    let bw = in.world_tangent.w * cross(normalize(in.world_normal), tw);
    in.uv = vec2<f32>(dot(in.world_position.xyz, tw), -dot(in.world_position.xyz, bw)) / surface.base.x;
}
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let wp = in.world_position.xyz;
    let ng = normalize(in.world_normal);

    // Metres along and down a wall, or across the floor.
    let level = abs(ng.y) > 0.7;
    let along = normalize(vec3<f32>(ng.z, 0.0, -ng.x) + vec3<f32>(1e-5, 0.0, 0.0));
    let p = select(vec2<f32>(dot(wp, along) + dot(wp, vec3<f32>(ng.x, 0.0, ng.z)) * 0.37, -wp.y), wp.xz, level);
    let big = textureSample(grunge_tex, grunge_sampler, p / wear.size.x).rgb;
    let small = textureSample(grunge_tex, grunge_sampler, turn(p) / wear.size.y + vec2<f32>(0.37, 0.71)).rgb;

    var albedo = pbr_input.material.base_color.rgb;
    var rough = pbr_input.material.perceptual_roughness;
    var n = pbr_input.N;

@if(VERTEX_UVS && VERTEX_TANGENTS && !BINDLESS) {
    // Ground and bare concrete: swap between the texture and a turned, slightly larger copy of
    // itself in broad patches. Their edges follow the texture's own light and dark, so the change
    // from one to the other doesn't show.
    if (wear.ground.x > 0.0) {
        let other = turn(in.uv) * 0.83 + vec2<f32>(0.19, 0.43);
        let c2 = textureSample(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, other).rgb * pbr_bindings::material.base_color.rgb;
        let r2 = textureSample(pbr_bindings::metallic_roughness_texture, pbr_bindings::metallic_roughness_sampler, other).g * pbr_bindings::material.perceptual_roughness;
        // The normal map is two-channel (BC5); its bumps turn with the copy.
        let nt = textureSample(pbr_bindings::normal_map_texture, pbr_bindings::normal_map_sampler, other).rg * 2.0 - 1.0;
        let nt2 = turn(nt);
        let t = normalize(in.world_tangent.xyz);
        let b = in.world_tangent.w * cross(ng, t);
        let n2 = normalize(t * nt2.x + b * nt2.y + ng * sqrt(max(0.05, 1.0 - dot(nt, nt))));
        let lean = (dot(c2, vec3<f32>(0.33)) - dot(albedo, vec3<f32>(0.33))) * 1.5;
        let swap = smoothstep(0.42, 0.58, small.r * 0.55 + big.b * 0.45 + lean) * wear.ground.x;
        albedo = mix(albedo, c2, swap);
        rough = mix(rough, r2, swap);
        n = normalize(mix(n, n2, swap));
    }
}

@if(VERTEX_UVS && VERTEX_TANGENTS && !BINDLESS) {
    // Brick can't be turned, but it can be slid along: patches a metre or two wide show the same
    // texture from another place, shifted by whole courses, so no odd brick comes round in a grid.
    if (any(surface.shifts != vec4<f32>(0.0))) {
        let uv = (pbr_bindings::material.uv_transform * vec3<f32>(in.uv, 1.0)).xy;
        let dx = dpdx(uv);
        let dy = dpdy(uv);
        let t = normalize(in.world_tangent.xyz);
        let b = in.world_tangent.w * cross(ng, t);
        let facing = max(dot(pbr_input.V, ng), 0.25);
        // Relief fades out with distance, as in the main parallax.
        let near = 1.0 - smoothstep(8.0, 16.0, distance(wp, view.world_position.xyz));
        let slope = -vec2<f32>(dot(pbr_input.V, t), -dot(pbr_input.V, b)) / facing * pbr_bindings::material.parallax_depth_scale * near;
        let low = smoothstep(0.46, 0.54, small.b);
        let high = smoothstep(0.46, 0.54, small.r);
        var occlusion = pbr_input.diffuse_occlusion;
        if (low > 0.0 && high < 1.0) {
            let laid = lay(uv + surface.shifts.xy, slope, dx, dy, t, b, ng);
            albedo = mix(albedo, laid.colour, low);
            rough = mix(rough, laid.orm.g, low);
            occlusion = mix(occlusion, vec3<f32>(laid.orm.r), low);
            n = normalize(mix(n, laid.normal, low));
        }
        if (high > 0.0) {
            let laid = lay(uv + surface.shifts.zw, slope, dx, dy, t, b, ng);
            albedo = mix(albedo, laid.colour, high);
            rough = mix(rough, laid.orm.g, high);
            occlusion = mix(occlusion, vec3<f32>(laid.orm.r), high);
            n = normalize(mix(n, laid.normal, high));
        }
        pbr_input.diffuse_occlusion = occlusion;
    }
}

@if(VERTEX_UVS && !BINDLESS) {
    // Pull bright scratches and specks toward the local colour. On wet ground they'd crawl like
    // film grain as you move.
    if (surface.base.y > 0.0) {
        let local = textureSampleBias(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, in.uv, 4.5).rgb * pbr_bindings::material.base_color.rgb;
        albedo = mix(albedo, local, surface.base.y);
        n = normalize(mix(n, ng, surface.base.y * 0.6));
    }
}
    rough = mix(rough, surface.base.z, surface.base.w);

    // Broad fading and dirt.
    let tone = big.r * 0.6 + small.r * 0.4;
    albedo *= 1.0 + (tone - 0.5) * 2.0 * wear.size.z;
    var dirt = smoothstep(0.45, 0.85, 1.0 - tone) * wear.grime.a;
    // Rain streaks: walls only.
    var streak = select(smoothstep(0.25, 0.9, big.g) * wear.size.w, 0.0, level);
    // How far the rain has got down a wall: in runs from the top, and splashed up from the ground.
    var driven = 0.0;
@if(VERTEX_UVS_B) {
    // A wall gets dirty from its ends: soot and rain down from the eaves in runs as wide as the
    // drips that made them, and mud splashed up from the ground, green where it never dries.
    // Everywhere between, only a little of the cloudy dirt that looks like nothing in particular.
    let high = in.uv_b.x;
    let below = abs(in.uv_b.y);
    if (surface.road.w > 5.5) {
        // (No rain in here.)
        streak = 0.0;
    } else if (!level && below < 60.0) {
        let run = lumps(vec2<f32>(p.x * 1.7, p.y * 0.09)) * 0.45 + lumps(vec2<f32>(p.x * 5.3 + 7.0, p.y * 0.2)) * 0.3 + lumps(vec2<f32>(p.x * 0.31, 3.0)) * 0.25;
        let fall = exp(-below / 1.9);
        streak = smoothstep(0.42, 0.80, run + fall * 0.34) * mix(0.30, 1.0, fall) * wear.grime.a * 1.25;
        dirt *= 0.35;
        var splash = 0.0;
        if (high < 1.3) {
            let ragged = lumps(p * 1.3) * 0.6 + lumps(p * 4.9) * 0.4;
            splash = 1.0 - smoothstep(0.0, 0.95, high + (ragged - 0.5) * 0.7);
            let mud = mix(vec3<f32>(0.50, 0.44, 0.36), vec3<f32>(0.40, 0.45, 0.30), smoothstep(0.45, 0.7, lumps(vec2<f32>(p.x * 0.4, 11.0))));
            albedo *= mix(vec3<f32>(1.0), mud, splash * 0.85);
            rough = saturate(rough + splash * 0.08);
        }
        if (soak > 0.0) {
            let reached = lumps(vec2<f32>(p.x * 0.9, p.y * 0.22)) * 0.55 + lumps(vec2<f32>(p.x * 3.7 + 5.0, p.y * 0.35)) * 0.25 + 0.28 * splash;
            driven = smoothstep(0.30, 0.62, reached);
        }
    }
}
    if (surface.road.w > 0.5 && surface.road.w < 1.5) {
        // Roofs. Each slate has weathered its own way, and the odd one is new; moss creeps along
        // the courses out of the damp. From further off the relief would only sparkle.
        let slate = floor(vec2<f32>(in.uv.x * surface.base.x / 0.30, in.uv.y * surface.base.x / 0.34));
        let one = hash2(slate);
        let away = distance(wp, view.world_position.xyz);
        albedo *= mix(1.0, 0.80 + 0.42 * one, 1.0 - smoothstep(18.0, 60.0, away));
        n = normalize(mix(n, ng, smoothstep(5.0, 22.0, away)));
        let damp = lumps(wp.xz * 0.35) * 0.55 + lumps(wp.xz * 1.6 + vec2<f32>(4.0, 9.0)) * 0.3 + lumps(vec2<f32>(wp.x * 5.0, wp.z * 5.0)) * 0.15;
        let moss = smoothstep(0.52, 0.70, damp);
        albedo = mix(albedo, vec3<f32>(0.050, 0.066, 0.026) * (0.7 + 0.7 * small.r), moss * 0.75);
        rough = mix(rough, 1.0, moss);
    }
@if(VERTEX_UVS_B) {
    // (Fine detail for whatever is under the face comes from the face's own texture, read closer up.)
    var speck = 0.0;
    if (surface.road.w > 1.5 && surface.road.w < 3.5) {
        let fine = textureSample(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, in.uv * 2.3 + vec2<f32>(0.41, 0.17)).g;
        let round = textureSampleBias(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, in.uv * 2.3 + vec2<f32>(0.41, 0.17), 5.0).g;
        speck = clamp((fine - round) / max(round, 0.02), -0.4, 0.4);
    }
    if (surface.road.w > 3.5) {
        var face: Face;
        if (surface.road.w < 5.5) {
            face = old_paint(p, albedo, rough, tone, surface.road.w < 4.5);
        } else {
            // One flat has been looked after longer than the next. (A ceiling has no foot or head.)
            let let_go = smoothstep(0.25, 0.75, lumps(wp.xz * 0.12 + floor(wp.y / 3.0) * 7.3));
            face = indoors(p, select(in.uv_b.x, 1.4, level), let_go * select(1.0, 0.75, level), albedo, rough, surface.road.w < 6.5);
        }
        albedo = face.colour;
        rough = face.rough;
        n = normalize(n + along * face.tilt.x - vec3<f32>(0.0, face.tilt.y, 0.0));
    } else if (surface.road.w > 1.5 && !level && abs(in.uv_b.y) < 60.0) {
        var face: Face;
        if (surface.road.w < 2.5) {
            face = old_render(p, in.uv_b.x, albedo, rough, tone, speck);
        } else {
            face = cast_wall(p, in.uv_b.x, albedo, rough, tone, speck);
        }
        albedo = face.colour;
        rough = face.rough;
        n = normalize(mix(ng, n, face.bumps) + along * face.tilt.x - vec3<f32>(0.0, face.tilt.y, 0.0));
    }
}
    let grimy = saturate(dirt + streak * (1.0 - dirt));
    albedo *= mix(vec3<f32>(1.0), wear.grime.rgb, grimy);
    rough = saturate(rough + grimy * wear.ground.z);

    if (surface.road.y > 0.0 && level) {
        let px = max(length(fwidth(wp.xz)), 0.002);
        let road = tarmac(wp.x, wp.z - surface.road.x, px);
        // A repair is one even colour, whatever the tarmac round it looks like.
        let even = vec3<f32>(dot(albedo, vec3<f32>(0.33)));
        albedo = mix(albedo, even, road.patched * 0.7) * road.shade;
        albedo = mix(albedo, albedo * vec3<f32>(0.32, 0.32, 0.34), road.tar);
        rough = mix(rough, 0.5, road.tar);
        // Paint is a film: the tarmac's own light and dark shows through it.
        let chalk = vec3<f32>(0.40, 0.39, 0.35) * (0.75 + 0.5 * tone);
        albedo = mix(albedo, chalk, road.paint * 0.85);
        rough = mix(rough, 0.75, road.paint);
        let soil = vec3<f32>(0.075, 0.058, 0.040) * (0.7 + 0.6 * small.g);
        albedo = mix(albedo, soil, road.dirt * 0.85);
        rough = mix(rough, 0.92, road.dirt);
        n = normalize(mix(n, ng, max(road.patched * 0.5, max(road.tar, road.paint * 0.6))));
    }

    // Standing water on level ground: flat, dark and mirror-smooth, with a damp rim.
    var dip = big.b * 0.6 + small.b * 0.4;
    // Paving has sunk here and there, a slab or two at a time, and rain finds every dip in it.
    let walked = step(0.001, wear.ground.y) * step(surface.road.y, 0.001);
    if (walked * soak > 0.0) {
        let sunk = lumps(wp.xz * vec2<f32>(0.9, 1.3)) * 0.62 + lumps(wp.xz * 3.1 + vec2<f32>(9.0, 2.0)) * 0.26 + lumps(wp.xz * 9.0) * 0.12;
        dip = mix(dip, sunk * 0.72 + dip * 0.36, walked * soak);
    }
    let edge = 1.0 - wear.ground.y * (1.0 + mix(0.75, 2.3, walked) * soak);
    let up = smoothstep(0.96, 0.995, ng.y) * step(0.001, wear.ground.y);
    let damp = smoothstep(edge - 0.22, edge, dip) * up * wear.ground.w;
    let water = smoothstep(edge - 0.015, edge + 0.045, dip) * up;
    albedo *= mix(1.0, 0.62, damp) * mix(1.0, 0.7, water);
    rough = mix(mix(rough, min(rough, 0.5), damp), 0.07, water);
    // The ground is under a film of water well before the puddle's edge, so it's already smooth
    // there. (Bumps under a mirror finish would sparkle.)
    let film = smoothstep(edge - 0.12, edge - 0.02, dip) * up;
    n = normalize(mix(n, ng, max(film, damp * 0.4)));
    if (soak > 0.0) {
        // In the rain it's wet all over, puddles or no puddles; roofs too.
        let roof = step(0.5, surface.road.w) * step(surface.road.w, 1.5) * step(0.3, ng.y);
        let all = soak * max(up, roof) * (1.0 - water);
        // (Never quite evenly: it dries on the high spots and lies in the low ones.)
        let lies = all * mix(0.72, 1.0, smoothstep(0.35, 0.60, dip));
        albedo *= mix(1.0, 0.50, lies * (1.0 - damp * 0.6));
        rough = mix(rough, min(rough, 0.24), lies * 0.9);
        n = normalize(mix(n, ng, lies * 0.5));
        pbr_input.material.reflectance = mix(pbr_input.material.reflectance, vec3<f32>(0.55), lies);
        let wall = soak * driven;
        albedo *= mix(1.0, 0.66, wall);
        rough = mix(rough, min(rough, 0.62), wall * 0.7);
        let tip = rings(wp.xz, sky.z, distance(wp, view.world_position.xyz)) * max(water, film * 0.4);
        n = normalize(n + vec3<f32>(tip.x, 0.0, tip.y));
    }

    pbr_input.material.base_color = vec4<f32>(albedo, pbr_input.material.base_color.a);
    pbr_input.material.perceptual_roughness = rough;
    pbr_input.material.metallic *= 1.0 - max(grimy, water);
    pbr_input.material.reflectance = mix(pbr_input.material.reflectance, vec3<f32>(0.36), water);
    pbr_input.diffuse_occlusion = mix(pbr_input.diffuse_occlusion, vec3<f32>(1.0), water);
    pbr_input.N = n;

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    return out;
}
