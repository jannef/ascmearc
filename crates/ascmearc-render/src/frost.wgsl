// Frosted glass (`frost.rs`, `Post::frosts`): the screen blurred (bloom's `blur`, into a
// half-size target), with the tint over it, inside the clip rectangle; pixels outside it are
// left untouched, as the tint's are. The triangle covers the screen. Drawn once for each frost
// of the frame, in order, over the tints and under the UI console. `frame.wgsl` and
// `fullscreen.wgsl` are joined before it.

struct FrostParams {
    // Framebuffer rectangle the frost covers.
    clip_min: vec2<f32>,
    clip_max: vec2<f32>,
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
    if any(frag < params.clip_min) || any(frag >= params.clip_max) {
        return vec4(0.0);
    }
    let blur = textureSampleLevel(blurred, blurred_sampler, frag * params.texel, 0.0).rgb;
    return vec4(mix(blur, params.tint.rgb, params.tint.a), 1.0);
}
