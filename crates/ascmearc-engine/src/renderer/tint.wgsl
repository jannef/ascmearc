// Screen tint overlay (post-processing): a colour over the map viewport, the same everywhere
// or shaped by a falloff about a centre (`frontend::Falloff`), for the fade on level change and
// flashes. The triangle covers the screen; pixels outside the clip rectangle are left untouched.
// Drawn once for each tint of the frame, in order. `Tint::opacity` is the reference: the
// falloff below is computed as it is, step by step. `frame.wgsl` and `fullscreen.wgsl` are
// joined before it.


struct TintParams {
    // Framebuffer rectangle the tint covers (the map viewport).
    clip_min: vec2<f32>,
    clip_max: vec2<f32>,
    // Linear RGB and peak opacity.
    color: vec4<f32>,
    // The falloff's centre and outer half-axes, in pixels; a flat tint sends `ends` [1, 1].
    center: vec2<f32>,
    radius: vec2<f32>,
    // The opacity's factor at the centre and at the outer ellipse and past it.
    ends: vec2<f32>,
    // The inner ellipse as a share of the outer.
    inner: f32,
}

@group(1) @binding(0) var<uniform> params: TintParams;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let frag = in.position.xy;
    if any(frag < params.clip_min) || any(frag >= params.clip_max) {
        return vec4(0.0);
    }
    let d = length((frag - params.center) / params.radius);
    let s = clamp((d - params.inner) / max(1.0 - params.inner, 1e-4), 0.0, 1.0);
    let k = params.ends.x + (params.ends.y - params.ends.x) * (s * s * (3.0 - 2.0 * s));
    return vec4(params.color.rgb, params.color.a * k);
}
