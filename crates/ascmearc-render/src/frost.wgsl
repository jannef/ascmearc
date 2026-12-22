// Frosted glass (`frost.rs`, `Post::frosts`): the screen blurred (bloom's `blur`, into a
// half-size target), with the tint over it. The triangle covers the screen, cut to the frost's
// clip (`lib.rs::clip`). Drawn once for each frost
// of the frame, in order, over the tints and under the UI console. `frame.wgsl` and
// `fullscreen.wgsl` are joined before it.

struct FrostParams {
    // Linear RGB over the blur, and how much of it.
    tint: vec4<f32>,
    // One framebuffer pixel in the blurred target's uv.
    texel: vec2<f32>,
}

@group(1) @binding(0) var<uniform> params: FrostParams;
// The screen blurred, at half its size.
@group(1) @binding(1) var blurred: texture_2d<f32>;
@group(1) @binding(2) var blurred_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let frag = in.position.xy;
    let blur = textureSampleLevel(blurred, blurred_sampler, frag * params.texel, 0.0).rgb;
    return vec4(mix(blur, params.tint.rgb, params.tint.a), 1.0);
}
