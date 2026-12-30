// A piece of the map (minimap.rs): the drawn sheet turned and zoomed to suit, what you've built,
// where you're looking, the places a task wants you, and the rim with its compass.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct MapView {
    // The ground in the middle (x, z), and the sine and cosine of how far it's turned.
    at: vec4<f32>,
    // Size in pixels, metres to a pixel, and how round: 0 square, 1 a disc.
    size: vec4<f32>,
    // You: where from the middle in pixels, which way you look (from up, clockwise), half the angle you see.
    you: vec4<f32>,
    // How far the light of that reaches in pixels, how bright the paper is, how solid it all is, rim width.
    look: vec4<f32>,
    // What you've built: its sheet's middle and width in metres (never 0), and 1 if there is any.
    plan: vec4<f32>,
    // The sheet of what's round you: its middle, its width in metres (never 0), and how much of it
    // shows over the one of everything.
    close: vec4<f32>,
    // Places to be: x, z, radius in metres, 1 if it's there.
    spots: array<vec4<f32>, 4>,
}

@group(1) @binding(0) var<uniform> m: MapView;
@group(1) @binding(1) var sheet: texture_2d<f32>;
@group(1) @binding(2) var sheet_s: sampler;
@group(1) @binding(3) var plan: texture_2d<f32>;
@group(1) @binding(4) var plan_s: sampler;
@group(1) @binding(5) var close: texture_2d<f32>;
@group(1) @binding(6) var close_s: sampler;

// How wide the whole sheet is: twice HALF in terrain.rs (a test in minimap.rs checks).
const LAND: f32 = 16384.0;
const GOLD = vec3<f32>(0.85, 0.53, 0.10);
const INK = vec3<f32>(0.78, 0.75, 0.62);

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let hs = m.size.xy * 0.5;
    let q = (in.uv - 0.5) * m.size.xy;
    // One screen pixel, in ours.
    let px = max(fwidth(q.x) + fwidth(q.y), 0.02) * 0.5;
    let corner = 5.0;
    let square = max(abs(q) - hs + corner, vec2(0.0));
    let d = select(length(square) - corner, length(q) - hs.x, m.size.w > 0.5);
    let mpp = m.size.z;
    let g = m.at.xy + vec2(m.at.w * q.x + m.at.z * q.y, m.at.w * q.y - m.at.z * q.x) * mpp;

    let uv = g / LAND + 0.5;
    // (A little sharper than the usual choice of size, so walls stay crisp.)
    var c = textureSampleBias(sheet, sheet_s, uv, -0.8).rgb;
    let cv = (g - m.close.xy) / m.close.z + 0.5;
    let near = textureSampleBias(close, close_s, cv, -0.8).rgb;
    let inside = (0.5 - max(abs(cv.x - 0.5), abs(cv.y - 0.5))) * m.close.z;
    c = mix(c, near, smoothstep(0.0, 14.0, inside) * m.close.w);
    let pv = (g - m.plan.xy) / m.plan.z + 0.5;
    let built = textureSample(plan, plan_s, pv);
    let in_plan = step(abs(pv.x - 0.5), 0.499) * step(abs(pv.y - 0.5), 0.499) * m.plan.w;
    c = mix(c, built.rgb, built.a * in_plan);
    let off_map = max(abs(uv.x - 0.5), abs(uv.y - 0.5)) - 0.5;
    c = mix(c, vec3(0.010, 0.011, 0.009), clamp(off_map * LAND / mpp + 0.5, 0.0, 1.0));

    // Where a task wants you.
    for (var i = 0; i < 4; i++) {
        let s = m.spots[i];
        let e = (length(g - s.xy) - s.z) / mpp;
        let fill = clamp(0.5 - e / px, 0.0, 1.0) * 0.20;
        let edge = clamp(1.5 - abs(e) / px, 0.0, 1.0) * 0.85;
        c = mix(c, GOLD, max(fill, edge) * s.w);
    }

    // What you can see from where you stand.
    let r = q - m.you.xy;
    let far = length(r);
    let toward = r.x * sin(m.you.z) - r.y * cos(m.you.z);
    let side = r.x * cos(m.you.z) + r.y * sin(m.you.z);
    let wide = abs(atan2(side, toward)) - m.you.w;
    let cone = clamp(0.5 - wide * far / (px * 1.6), 0.0, 1.0) * pow(clamp(1.0 - far / max(m.look.x, 1.0), 0.0, 1.0), 1.3) * smoothstep(4.0, 12.0, far);
    c = c + vec3(0.62, 0.58, 0.46) * cone * 0.55;

    c *= m.look.y;
    // The paper darkens towards its edge.
    let rim = m.look.w;
    c *= 1.0 - 0.45 * smoothstep(-26.0 - rim, -rim, d);

    // The rim: a dark band with a stroke for every ten degrees and a longer one for thirty.
    if rim > 0.0 {
        c = mix(c, vec3(0.012, 0.013, 0.011), clamp(0.5 + (d + rim) / px, 0.0, 1.0) * 0.86);
        // (Which way is north depends on how far the map is turned.)
        let bearing = degrees(atan2(q.x, -q.y)) - degrees(atan2(m.at.z, m.at.w));
        let k = round(bearing / 10.0);
        let along = abs(bearing - k * 10.0) * 0.01745 * length(q);
        let third = abs(fract(k / 3.0 + 0.5) - 0.5) < 0.1;
        let quarter = abs(fract(k / 9.0 + 0.5) - 0.5) < 0.05;
        let tall = select(4.0, 7.0, third);
        let stroke = clamp(0.5 + (0.7 - along) / px, 0.0, 1.0) * clamp(0.5 + (d + 2.5 + tall) / px, 0.0, 1.0) * clamp(0.5 - (d + 2.5) / px, 0.0, 1.0);
        // (The letters stand where the quarters are.)
        c = mix(c, INK, stroke * select(select(0.30, 0.62, third), 0.0, quarter));
    }
    let line = clamp(1.1 - abs(d + 1.0) / px, 0.0, 1.0);
    c = mix(c, INK, line * 0.55);
    return vec4(c, clamp(0.5 - d / px, 0.0, 1.0) * m.look.z);
}
