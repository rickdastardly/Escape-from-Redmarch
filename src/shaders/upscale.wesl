// Blows the picture up to the size of the window: a Catmull-Rom filter, which keeps edges crisper
// than a plain stretch, then a little sharpening that never goes past what's around a pixel.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

@group(2) @binding(0) var picture: texture_2d<f32>;
@group(2) @binding(1) var smooth_sampler: sampler;
@group(2) @binding(2) var<uniform> sharpen: vec4<f32>;

fn at(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(picture, smooth_sampler, uv, 0.0).rgb;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    let texel = 1.0 / size;
    let pos = in.uv * size;
    let centre = floor(pos - 0.5) + 0.5;
    let f = pos - centre;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let t0 = (centre - 1.0) * texel;
    let t3 = (centre + 2.0) * texel;
    let t12 = (centre + w2 / w12) * texel;
    let middle = at(t12);
    var c = middle * w12.x * w12.y;
    let up = at(vec2(t12.x, t0.y));
    let left = at(vec2(t0.x, t12.y));
    let right = at(vec2(t3.x, t12.y));
    let down = at(vec2(t12.x, t3.y));
    c += up * w12.x * w0.y + left * w0.x * w12.y + right * w3.x * w12.y + down * w12.x * w3.y;
    // (The four corners weigh next to nothing.)
    let weight = w12.x * w12.y + w12.x * w0.y + w0.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    c = c / weight;
    let n = at(in.uv + vec2(0.0, -texel.y));
    let s = at(in.uv + vec2(0.0, texel.y));
    let e = at(in.uv + vec2(texel.x, 0.0));
    let w = at(in.uv + vec2(-texel.x, 0.0));
    let lo = min(min(n, s), min(min(e, w), middle));
    let hi = max(max(n, s), max(max(e, w), middle));
    let around = (n + s + e + w) * 0.25;
    c = clamp(c + (c - around) * sharpen.x, lo, hi);
    return vec4(c, 1.0);
}
