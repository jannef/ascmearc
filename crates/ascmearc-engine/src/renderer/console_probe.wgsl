// The distance field test's own stage (`tests.rs`), joined after `console.wgsl` in tests alone:
// over a float target, the pixel at (x, y) is `glyph_outside` of the slot `x / cell width`, at
// the centre of pixel (x mod cell width, y) of that slot.

@fragment
fn sdf_probe(in: VertexOutput) -> @location(0) vec4<f32> {
    let pixel = vec2<u32>(floor(in.position.xy));
    let width = u32(params.cell_size.x);
    let local = vec2<f32>(vec2(pixel.x % width, pixel.y)) + vec2(0.5);
    return vec4(glyph_outside(pixel.x / width, local), 0.0, 0.0, 1.0);
}
