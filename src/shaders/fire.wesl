// Fire, smoke and explosions. Campfire flames, the embers that lift off them, the glowing bed under them and the smoke above.
// Everything is drawn on upright cards that turn to face you. The flames are smooth moving noise
// shaped into tongues and coloured by heat, so there's no picture to repeat and nothing gritty.
import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::{view, globals},
    forward_io::{Vertex, decompress_vertex},
    view_transformations::{position_world_to_clip, depth_ndc_to_view_z},
};
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;

struct Fire {
    // x: 0 flames, 1 embers, 2 ember bed (lies flat), 3 smoke, 4 a grenade's fireball, 5 a soft puff,
    // 6 a scorch mark (lies flat), 7 signal smoke. y: a seed. z: width, w: height (metres).
    kind: vec4<f32>,
    // Colour the smoke picks up from the sky, and how thick it is.
    smoke: vec4<f32>,
    // For 4 to 6, which come and go: when it began (globals.time) and how many seconds it lasts. z: for
    // puffs, how close to a wall they thin out (0 for the usual).
    life: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> fire: Fire;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) seed: f32,
    @location(2) at: vec3<f32>,
}

@vertex
fn vertex(packed: Vertex) -> Out {
    var out: Out;
    let in = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    let base = world_from_local[3].xyz;
    let size = length(world_from_local[0].xyz);
    var at: vec3<f32>;
    if fire.kind.x == 2.0 || fire.kind.x == 6.0 {
        at = (world_from_local * vec4<f32>(in.position.x * fire.kind.z, 0.0, in.position.y * fire.kind.z - fire.kind.z * 0.5, 1.0)).xyz;
    } else {
        // Turn about the upright axis only; from right above, lean back so the card isn't edge on.
        let to = view.world_position.xyz - base;
        let flat_to = normalize(vec3<f32>(to.x, 0.0, to.z) + vec3<f32>(1e-4, 0.0, 0.0));
        let right = vec3<f32>(flat_to.z, 0.0, -flat_to.x);
        let steep = clamp(normalize(to).y, 0.0, 1.0);
        let up = normalize(vec3<f32>(0.0, 1.0, 0.0) - flat_to * steep * 0.7);
        at = base + (right * in.position.x * fire.kind.z + up * in.position.y * fire.kind.w) * size;
    }
    out.position = position_world_to_clip(at);
    out.uv = vec2<f32>(in.position.x * 2.0, in.position.y);
    out.seed = fire.kind.y + fract(base.x * 0.37 + base.z * 0.73) * 40.0;
    out.at = at;
    return out;
}

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(
        mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

fn billow(p: vec2<f32>) -> f32 {
    return noise(p) * 0.55 + noise(p * 2.03 + 17.1) * 0.29 + noise(p * 4.1 + 41.7) * 0.16;
}

/// How hot the flame is at a point of its card: 0 outside it, 1 in its heart.
fn heat(uv: vec2<f32>, seed: f32, t: f32) -> f32 {
    let y = uv.y;
    // The whole fire leans about slowly, more towards the tips.
    let sway = (noise(vec2<f32>(t * 0.9, seed)) - 0.5) * 0.55 * y * y;
    // Rising lumps push the edges in and out, and tear the tips off.
    let lick = billow(vec2<f32>(uv.x * 2.1 + seed, y * 2.3 - t * 2.1)) - 0.5;
    let fine = billow(vec2<f32>(uv.x * 4.6 - seed, y * 4.2 - t * 3.6)) - 0.5;
    let x = uv.x + sway + (lick * 0.75 + fine * 0.28) * smoothstep(0.02, 0.6, y);
    // Three tongues of different heights that take turns.
    var h = 0.0;
    for (var i = 0; i < 3; i++) {
        let k = f32(i) - 1.0;
        let tall = 0.62 + 0.36 * noise(vec2<f32>(t * 1.3 + f32(i) * 9.0, seed + f32(i) * 3.7)) - abs(k) * 0.2;
        let up = y / tall;
        let wide = (0.42 - abs(k) * 0.1) * pow(max(1.0 - up, 0.0), 0.62) * smoothstep(-0.10, 0.16, y);
        let d = abs(x - k * 0.24 * (1.0 - 0.5 * y)) / max(wide, 1e-3);
        h = max(h, (1.0 - smoothstep(0.0, 1.0, d)) * (1.0 - up * 0.55));
    }
    return h;
}

fn flame_colour(h: f32) -> vec3<f32> {
    // Deep red at the ragged edges, orange through the body, straw yellow in the heart.
    let red = vec3<f32>(0.85, 0.11, 0.012);
    let orange = vec3<f32>(2.6, 0.74, 0.085);
    let straw = vec3<f32>(5.2, 2.75, 0.75);
    let a = mix(red, orange, smoothstep(0.08, 0.42, h));
    return mix(a, straw, smoothstep(0.45, 0.95, h));
}

/// Seconds since it began, minding that the clock starts again every hour.
fn age() -> f32 {
    let a = globals.time - fire.life.x;
    return select(a, a + 3600.0, a < -1800.0);
}

/// Fades a card out where it meets the ground or a wall, so there's no hard line.
fn soften(position: vec4<f32>, over: f32) -> f32 {
    @if(DEPTH_PREPASS) {
        let behind = depth_ndc_to_view_z(prepass_depth(position, 0u));
        let here = depth_ndc_to_view_z(position.z);
        return smoothstep(0.0, over, here - behind);
    }
    @if(!DEPTH_PREPASS) {
        return 1.0;
    }
}

/// A grenade going off: a ball of flame for a moment, then a dark roll of smoke.
fn fireball(in: Out) -> vec4<f32> {
    let k = clamp(age() / fire.life.y, 0.0, 1.0);
    let p = vec2<f32>(in.uv.x, (in.uv.y - 0.5) * 2.0);
    let big = 0.30 + 0.56 * (1.0 - exp(-k * 7.0));
    let lumps = billow(p * 1.9 + vec2<f32>(in.seed, in.seed * 0.7 - k * 1.2)) - 0.5;
    let fine = billow(p * 4.4 - vec2<f32>(in.seed, k * 2.0)) - 0.5;
    let r = length(p) + lumps * 0.55 + fine * 0.22;
    let body = 1.0 - smoothstep(big * 0.55, big, r);
    // It burns from the outside in: only pockets of flame are left after a tenth of a second.
    let burn = clamp((1.0 - k * 4.2) + lumps * 1.4 - r * 0.35, 0.0, 1.0);
    let a = body * (1.0 - smoothstep(0.35, 1.0, k)) * fire.smoke.w;
    let hot = flame_colour(clamp(burn * 1.25, 0.0, 1.0)) * smoothstep(0.04, 0.35, burn) * (1.0 + 2.2 * exp(-k * 26.0));
    return vec4<f32>(hot * body + fire.smoke.rgb * a, max(a, body * smoothstep(0.1, 0.5, burn) * 0.8));
}

/// One soft lump of dust or smoke, turning over slowly. Clouds are made of many.
fn puff(in: Out) -> vec4<f32> {
    let t = age();
    let k = clamp(t / fire.life.y, 0.0, 1.0);
    let p = vec2<f32>(in.uv.x, (in.uv.y - 0.5) * 2.0);
    let turn = in.seed + t * 0.05;
    let q = vec2<f32>(p.x * cos(turn) - p.y * sin(turn), p.x * sin(turn) + p.y * cos(turn));
    let lumps = billow(q * 1.5 + vec2<f32>(in.seed * 1.7, t * 0.10)) - 0.5;
    let r = length(p) + lumps * 0.62;
    let a = (1.0 - smoothstep(0.12, 0.92, r)) * (1.0 - smoothstep(0.78, 1.0, length(p)));
    let fade = smoothstep(0.0, 0.05, k) * (1.0 - smoothstep(0.45, 1.0, k));
    // Lighter on top, where the sky reaches it, and in the thin parts.
    let lit = 0.78 + 0.26 * p.y + 0.30 * lumps;
    let alpha = a * fade * fire.smoke.w * smoothstep(0.35, 1.6, distance(in.at, view.world_position.xyz));
    return vec4<f32>(fire.smoke.rgb * lit * alpha, alpha);
}

/// Burnt ground: darkest in the middle, streaked outwards.
fn scorch(in: Out) -> vec4<f32> {
    let p = vec2<f32>(in.uv.x, (in.uv.y - 0.5) * 2.0);
    let r = length(p);
    let way = p / max(r, 1e-3);
    let streaks = billow(way * 2.6 + in.seed) - 0.5;
    let a = (1.0 - smoothstep(0.10, 0.72 + streaks * 0.5, r)) * (1.0 - smoothstep(0.9, 1.0, r));
    let k = age() / fire.life.y;
    return vec4<f32>(vec3<f32>(0.0), a * fire.smoke.w * (1.0 - smoothstep(0.7, 1.0, k)));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let t = globals.time;
    let uv = in.uv;
    let off = distance(in.at, view.world_position.xyz);
    if fire.kind.x == 4.0 {
        return fireball(in) * soften(in.position, 0.35);
    }
    if fire.kind.x == 5.0 {
        return puff(in) * soften(in.position, select(0.8, fire.life.z, fire.life.z > 0.0));
    }
    if fire.kind.x == 6.0 {
        return scorch(in);
    }
    if fire.kind.x == 0.0 {
        let h = heat(uv, in.seed, t);
        // Nearly clear at the very foot, where the gas hasn't caught yet.
        let a = smoothstep(0.02, 0.30, h) * smoothstep(-0.01, 0.10, uv.y) * (1.0 - smoothstep(0.86, 1.0, uv.y));
        return vec4<f32>(flame_colour(h) * a, a * 0.35);
    }
    if fire.kind.x == 1.0 {
        // Sparks: each rises along its own wandering line, cools and goes out.
        var c = vec3<f32>(0.0);
        // Never smaller than a pixel or so, or they'd twinkle; further off they fade instead.
        let pixel = 2.0 * off / (view.clip_from_view[1][1] * view.viewport.w);
        let r = max(0.007, pixel * 1.1);
        let fade = min(0.007 / r * 1.6, 1.0);
        for (var i = 0; i < 9; i++) {
            let n = f32(i) + in.seed;
            let life = 1.3 + hash(vec2<f32>(n, 1.0)) * 1.6;
            let turn = floor(t / life + hash(vec2<f32>(n, 2.0)));
            let u = fract(t / life + hash(vec2<f32>(n, 2.0)));
            let from_x = (hash(vec2<f32>(n, turn + 3.0)) - 0.5) * 0.3;
            let drift = (hash(vec2<f32>(n, turn + 5.0)) - 0.5) * 0.9;
            let p = vec2<f32>(
                from_x + drift * u * u + 0.10 * sin(t * 3.0 + n * 2.0) * u,
                0.12 + u * (0.55 + 0.35 * hash(vec2<f32>(n, turn + 7.0))),
            );
            let d = (vec2<f32>(uv.x * 0.5 * fire.kind.z, uv.y * fire.kind.w) - vec2<f32>(p.x * fire.kind.z, p.y * fire.kind.w)) / vec2<f32>(r, r * 1.5);
            let glow = exp(-dot(d, d));
            c += mix(vec3<f32>(5.0, 1.9, 0.4), vec3<f32>(1.6, 0.22, 0.03), u) * glow * (1.0 - u) * smoothstep(0.0, 0.08, u);
        }
        return vec4<f32>(c * fade, 0.0);
    }
    if fire.kind.x == 2.0 {
        // The bed: charcoal with heat breathing through its cracks.
        let p = vec2<f32>(uv.x, uv.y * 2.0 - 1.0);
        let r = length(p);
        let cells = billow(p * 4.0 + in.seed);
        let breath = 0.75 + 0.25 * noise(vec2<f32>(t * 0.7, in.seed)) + 0.35 * (noise(p * 2.0 + vec2<f32>(t * 0.35, 0.0)) - 0.5);
        let glow = smoothstep(0.38, 0.72, cells) * (1.0 - smoothstep(0.45, 0.95, r)) * breath;
        return vec4<f32>(vec3<f32>(3.4, 0.62, 0.06) * glow, 0.0);
    }
    let y = uv.y;
    if fire.kind.x == 7.0 {
        // Signal smoke: it pours out thick, rolls as it climbs, leans with the wind and spreads.
        let lean = 0.62 * y * sqrt(y) + 0.10 * (noise(vec2<f32>(y * 3.0 - t * 0.3, in.seed)) - 0.5) * smoothstep(0.0, 0.3, y);
        let m = vec2<f32>((uv.x + 0.3 - lean) * 0.5 * fire.kind.z, y * fire.kind.w - t * 2.6) + in.seed;
        let high = smoothstep(0.05, 0.55, y);
        let lumps = mix(billow(m * 1.5), billow(m * 0.62), high);
        // The same lumps a little towards the light: where they fall away, they're lit.
        let over = mix(billow((m + vec2<f32>(-0.10, 0.22)) * 1.5), billow((m + vec2<f32>(-0.25, 0.55)) * 0.62), high);
        let wide = 0.055 + 0.36 * pow(y, 0.8);
        let edge = abs(uv.x + 0.3 - lean) / wide + (0.5 - lumps) * 1.5;
        let body = 1.0 - smoothstep(0.35, 1.05, edge);
        let thin = (1.0 - smoothstep(0.45, 1.0, y)) * (1.0 - 0.55 * high * smoothstep(0.6, 0.35, lumps));
        let a = body * thin * smoothstep(0.0, 0.015, y) * fire.smoke.w * soften(in.position, 0.5);
        return vec4<f32>(fire.smoke.rgb * clamp(0.82 + (lumps - over) * 2.4, 0.4, 1.5) * a, a);
    }
    // Smoke: a thin column that widens, drifts downwind and thins away.
    let bend = 0.55 * y * y + 0.16 * (noise(vec2<f32>(y * 2.0 - t * 0.35, in.seed)) - 0.5) * y;
    let wide = 0.10 + 0.40 * y;
    let d = abs(uv.x * 0.9 - bend + 0.2) / wide;
    let puffs = billow(vec2<f32>(uv.x * 2.2 + in.seed, y * 3.4 - t * 0.42));
    let a = (1.0 - smoothstep(0.15, 1.0, d)) * smoothstep(0.25, 0.75, puffs) * smoothstep(0.10, 0.28, y) * (1.0 - smoothstep(0.45, 1.0, y)) * fire.smoke.w;
    // Lit orange from below, by the sky further up.
    let lit = fire.smoke.rgb + vec3<f32>(0.32, 0.12, 0.035) * exp(-y * 9.0);
    return vec4<f32>(lit * a, a);
}
