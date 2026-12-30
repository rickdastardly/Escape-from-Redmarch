// Rain (src/weather.rs): thin streaks in a box that goes where you go, and little splashes where they
// land. Each drop has a place of its own in the world and wraps round the box as you move, so
// walking through it feels like walking through it. `cover` is the height of whatever's overhead in
// each square metre: there's no rain below it, and splashes on top of it.
import bevy_render::view::View;

const STREAKS: u32 = 4200u;
const SPLASHES: u32 = 1500u;
const ACROSS: i32 = 28;

struct Rain {
    // How far it has all fallen and blown. w: how hard it's raining, 0..1.
    gone: vec4<f32>,
    // Metres a second. w: the time.
    going: vec4<f32>,
    colour: vec4<f32>,
    cover: array<vec4<f32>, 196>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> rain: Rain;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // How solid it is, and 1 for a splash.
    @location(1) @interpolate(flat) how: vec2<f32>,
}

const ROOM: vec3<f32> = vec3<f32>(25.0, 15.0, 25.0);

fn top_at(sq: vec2<i32>) -> f32 {
    let w = ((sq % ACROSS) + ACROSS) % ACROSS;
    let k = w.x + w.y * ACROSS;
    return rain.cover[k / 4][k % 4];
}

fn hash3(p: vec3<f32>) -> vec3<f32> {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yxx) * q.zyx);
}

fn mixed(n: u32) -> u32 {
    let s = n * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn chance(n: u32) -> f32 {
    return f32(mixed(n) >> 8u) / 16777216.0;
}

@vertex
fn vertex(@builtin(vertex_index) corner: u32) -> Out {
    var out: Out;
    let n = corner / 6u;
    let splash = n >= STREAKS;
    // (In order of strength, so that a drizzle is the same rain with fewer drops.)
    let rank = select(f32(n) / f32(STREAKS), f32(n - STREAKS) / f32(SPLASHES), splash);
    let own = vec3<f32>(chance(n * 3u), chance(n * 3u + 1u), chance(n * 3u + 2u));
    let k = corner % 6u;
    let uv = vec2<f32>(select(-1.0, 1.0, k == 1u || k == 2u || k == 4u), select(0.0, 1.0, k == 2u || k == 4u || k == 5u));
    let eye = view.world_position.xyz;
    let hard = rain.gone.w;
    // Behind you, or more than there is today.
    out.position = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    out.uv = uv;
    out.how = vec2<f32>(0.0, f32(splash));
    if (rank > 0.10 + 0.90 * hard) {
        return out;
    }
    let pixel = 2.0 / (view.clip_from_view[1][1] * view.viewport.w);

    if (!splash) {
        // The heavier the drop, the faster it falls.
        let quick = 0.80 + 0.35 * fract(rank * 977.0);
        let way = rain.going.xyz * vec3<f32>(1.0, quick, 1.0);
        let home = own * ROOM + rain.gone.xyz * vec3<f32>(1.0, quick, 1.0);
        let middle = eye + vec3<f32>(0.0, 2.5, 0.0);
        let at = middle + (fract((home - middle) / ROOM) - 0.5) * ROOM;
        let to = eye - at;
        let d = length(to);
        let top = top_at(vec2<i32>(floor(at.xz)));
        // Those at the edge of the box thin out, and so does one right in your eye.
        let edge = 1.0 - smoothstep(8.5, 12.0, length(to.xz));
        let near = smoothstep(0.35, 1.3, d);
        if (at.y < top || edge * near <= 0.01) {
            return out;
        }
        let along = normalize(way);
        let wide = normalize(cross(along, to));
        let thin = 0.0011 + 0.0007 * hard;
        let shown = max(thin, pixel * d * 0.62);
        let long = length(way) * (0.022 + 0.018 * hard);
        let p = at + wide * uv.x * shown - along * uv.y * long;
        out.position = view.clip_from_world * vec4<f32>(p, 1.0);
        out.how.x = edge * near * mix(0.20, 0.34, hard) * clamp(thin / shown * 1.6, 0.35, 1.0);
        return out;
    }

    // A splash: a moment's crown of water, somewhere new each time.
    let beat = rain.going.w / 0.22 + own.y * 7.0;
    let age = fract(beat);
    let r = hash3(vec3<f32>(own.x * 511.0, own.z * 733.0, floor(beat) % 1024.0));
    let near = 17.0;
    let spot = r.xy * near;
    let at2 = eye.xz + (fract((spot - eye.xz) / near) - 0.5) * near;
    let sq = vec2<i32>(floor(at2 - 0.5));
    let f = fract(at2 - 0.5);
    let a = top_at(sq);
    let b = top_at(sq + vec2<i32>(1, 0));
    let c = top_at(sq + vec2<i32>(0, 1));
    let e = top_at(sq + vec2<i32>(1, 1));
    // Not where a roof stops and the ground starts: there's no telling which it is.
    if (max(max(a, b), max(c, e)) - min(min(a, b), min(c, e)) > 0.7) {
        return out;
    }
    let ground = mix(mix(a, b, f.x), mix(c, e, f.x), f.y);
    let foot = vec3<f32>(at2.x, ground + 0.01, at2.y);
    let to = eye - foot;
    let d = length(to);
    let right = normalize(vec3<f32>(to.z, 0.0, -to.x) + vec3<f32>(1e-4, 0.0, 0.0));
    let size = (0.010 + 0.022 * age) * (0.6 + 0.9 * r.z);
    let p = foot + right * uv.x * size + vec3<f32>(0.0, uv.y * size * 1.5, 0.0);
    out.position = view.clip_from_world * vec4<f32>(p, 1.0);
    out.how.x = (1.0 - age) * mix(0.18, 0.40, r.z) * (1.0 - smoothstep(5.0, 8.3, d)) * smoothstep(0.4, 1.0, d);
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    var a = in.how.x;
    if (in.how.y < 0.5) {
        // Soft at both sides and both ends.
        a *= (1.0 - in.uv.x * in.uv.x) * smoothstep(0.0, 0.25, in.uv.y) * (1.0 - smoothstep(0.55, 1.0, in.uv.y));
    } else {
        // A crown: a few drops thrown up and out from one place, more to the sides than the middle.
        let q = vec2<f32>(in.uv.x, in.uv.y * 1.2);
        let r = length(q);
        let round = atan2(q.x, max(q.y, 0.001));
        let drops = smoothstep(0.15, 0.75, abs(sin(round * 2.6 + in.how.y * 3.0)));
        a *= smoothstep(0.25, 0.65, r) * (1.0 - smoothstep(0.70, 1.0, r)) * drops;
    }
    return vec4<f32>(rain.colour.rgb * a, a);
}
