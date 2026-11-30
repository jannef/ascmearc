// One triangle that covers the screen, from the vertex index alone (no vertex buffer): the
// consoles, the tint, and the bloom passes decide what each pixel shows from its framebuffer
// position.

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
}

@vertex
fn fullscreen(@builtin(vertex_index) index: u32) -> VertexOutput {
    // (-1, -1), (3, -1), (-1, 3).
    let p = vec2(f32(index & 1u), f32(index >> 1u)) * 4.0 - 1.0;
    return VertexOutput(vec4(p, 0.0, 1.0));
}
