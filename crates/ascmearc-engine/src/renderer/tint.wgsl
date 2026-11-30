// Screen tint overlay (post-processing): one color over the map viewport, for the fade
// on level change and flashes. The triangle covers the screen; pixels outside the clip rectangle
// are left untouched. Not drawn while no tint is running. Ported from the Bevy host's `tint.wesl`
// (a test keeps the two alike); `fullscreen.wgsl` is joined before it.


struct TintParams {
    // Framebuffer rectangle the tint covers (the map viewport).
    clip_min: vec2<f32>,
    clip_max: vec2<f32>,
    // Linear RGB and opacity.
    color: vec4<f32>,
}

@group(1) @binding(0) var<uniform> params: TintParams;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let frag = in.position.xy;
    if any(frag < params.clip_min) || any(frag >= params.clip_max) {
        return vec4(0.0);
    }
    return params.color;
}
