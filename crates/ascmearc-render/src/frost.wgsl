// Frosted glass (`frost.rs`, `Post::frosts`): the screen blurred (bloom's `blur`, into a
// half-size target), with the tint over it. The triangle covers the screen, cut to the frost's
// clip (`lib.rs::clip`). Drawn once for each frost
// of the frame, in order, over the tints and under the UI console. `frame.wgsl`,
// `fullscreen.wgsl`, and `noise.wgsl` are joined before it.

struct FrostParams {
    // Linear RGB over the blur, and how much of it.
    tint: vec4<f32>,
    // One framebuffer pixel in the blurred target's uv.
    texel: vec2<f32>,
    // The haze (`Haze`): the farthest a point is moved and the size of a piece of the noise, in
    // pixels; the pieces that pass a second; how far the colours part.
    bend: f32,
    wave: f32,
    pace: f32,
    split: f32,
}

@group(1) @binding(0) var<uniform> params: FrostParams;
// The screen blurred, at half its size.
@group(1) @binding(1) var blurred: texture_2d<f32>;
@group(1) @binding(2) var blurred_sampler: sampler;

// Noise from -1 to 1 at `p`, in its pieces: two layers of it that pass one against the other, so
// it boils in place and drifts nowhere.
fn boil(p: vec2<f32>, seed: u32) -> f32 {
    let up = vec2(0.0, frame.time * params.pace);
    return seeded_noise(p + up, seed) + seeded_noise(p * 1.7 - up, seed + 1u) - 1.0;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let frag = in.position.xy;
    let p = frag / params.wave;
    let bend = vec2(boil(p, 11u), boil(p, 13u)) * params.bend;
    var blur: vec3<f32>;
    for (var c = 0; c < 3; c += 1) {
        let at = frag + bend * (1.0 + f32(1 - c) * params.split);
        blur[c] = textureSampleLevel(blurred, blurred_sampler, at * params.texel, 0.0)[c];
    }
    return vec4(mix(blur, params.tint.rgb, params.tint.a), 1.0);
}
