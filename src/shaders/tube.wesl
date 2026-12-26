//! What you see through goggles or field glasses: round glass with black round it, and, with the
//! goggles, whatever light there is made a great deal more of and shown in green. There's no
//! noise in it (standing rule).

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Tube {
    /// How many times brighter, 0 to leave it as it is.
    gain: f32,
    /// How far in front of your eyes it is, 0 to 1.
    down: f32,
    /// Half the distance between the middles of the two rounds, and how big they are, in heights.
    apart: f32,
    size: f32,
}

@group(0) @binding(0) var seen: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var<uniform> tube: Tube;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(seen));
    // Heights from the middle, and up out of sight as they're swung away.
    var p = (in.uv - vec2(0.5)) * vec2(dims.x / dims.y, 1.0);
    p.y += (1.0 - tube.down) * 1.6;
    let d = min(length(p - vec2(tube.apart, 0.0)), length(p + vec2(tube.apart, 0.0))) / tube.size;
    var c = textureSampleLevel(seen, smooth_sampler, in.uv, 0.0);
    if tube.gain > 0.0 {
        let light = dot(c.rgb, vec3(0.30, 0.52, 0.18));
        // The tube tops out: a lamp is a white blot, and a dark corner still has something in it.
        let bright = 1.0 - exp(-light * tube.gain);
        let glow = mix(vec3(0.05, 0.34, 0.10), vec3(0.34, 0.92, 0.42), bright) * (bright * 0.85 + 0.012);
        // Softer towards the rim.
        c = vec4(glow * (1.0 - 0.45 * smoothstep(0.55, 1.0, d)), c.a);
    }
    let edge = 1.5 / (dims.y * tube.size);
    let open = 1.0 - smoothstep(0.985 - edge, 1.0 + edge, d);
    let rim = 1.0 - 0.7 * smoothstep(0.86, 1.0, d);
    return vec4(c.rgb * open * rim, c.a);
}
