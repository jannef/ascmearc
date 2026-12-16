// The reference test's own stages (`particle_tests.rs`), joined after `particles.wgsl` in tests
// alone: instance `i` writes what `mote` computes for it into texel `i` of float targets, row by
// row, to be read back and compared with `evaluate`.

struct Probe {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) a: vec4<f32>,
    @location(1) @interpolate(flat) b: vec4<f32>,
    @location(2) @interpolate(flat) c: vec4<f32>,
    @location(3) @interpolate(flat) d: vec4<f32>,
}

// A device takes 32 bytes of colour a sample at most: two float targets a pass, so two passes.
struct Probed {
    @location(0) first: vec4<f32>,
    @location(1) second: vec4<f32>,
}

@vertex
fn probe(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Probe {
    let p = mote(vertex / 4u, instance);
    let width = u32(frame.screen.x);
    let texel = vec2(f32(instance % width), f32(instance / width));
    var out: Probe;
    out.position = clip_from_pixels(texel + corner_of(vertex));
    out.a = vec4(p.place, p.color.a, select(0.0, 1.0, p.alive));
    out.b = vec4(p.color.rgb, p.scale);
    out.c = vec4(f32(p.glyph), f32(p.slot), p.slant, p.birth);
    out.d = vec4(p.turn, p.source);
    return out;
}

// The place, the opacity, and whether it is alive; the colour and the scale.
@fragment
fn probed(in: Probe) -> Probed {
    return Probed(in.a, in.b);
}

// The glyph, the slot, the slant, and the birth; the turn and the source.
@fragment
fn probed_more(in: Probe) -> Probed {
    return Probed(in.c, in.d);
}
