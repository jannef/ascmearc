// Group 0, the same for every pipeline: what a whole frame shares. Joined before every shader
// that uses it.

struct FrameParams {
    // The target's size in framebuffer pixels.
    screen: vec2<f32>,
    // Visual time in seconds.
    time: f32,
}

@group(0) @binding(0) var<uniform> frame: FrameParams;

// A framebuffer position (pixels, y down) in clip space: the quad layers' vertices are given in
// pixels, so they line up with the console grids pixel for pixel.
fn clip_from_pixels(p: vec2<f32>) -> vec4<f32> {
    let uv = p / frame.screen;
    return vec4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
}
