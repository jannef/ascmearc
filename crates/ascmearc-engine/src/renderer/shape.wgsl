// Shape light (#2293): a glyph's ink lit a little by its shape, as if each stroke had a soft
// bevel. Joined after `sdf.wgsl` before the console (`console.wgsl`, the map's glyphs) and the
// free glyphs (`free_glyph.wgsl`, the creatures and the scenes' dabs), so a glyph is lit the
// same in either: the one function both call.

// How much brighter the ink is at a point than its light alone makes it, as a factor: `shape`
// the glyph's distance field there (`sdf_shape`), `lean` the way the light falls across the
// glyph (toward where it is brighter, in the glyph's own pixels: a unit direction times how
// strongly, at most 1; `light_lean` in `lighting.wgsl`). The stroke's side facing the light
// takes up to `strength` more, the far side as much less, on a bevel `bevel` pixels of the
// cell wide inside the ink's edge (a stroke's middle, further in, stays as its light makes it);
// and the outer half of the bevel on the lit side up to `rim` more again, a faint rim where the
// light grazes the edge. Exactly 1 where the field is flat or nothing leans.
fn shape_gain(shape: SdfShape, lean: vec2<f32>, strength: f32, rim: f32, bevel: f32) -> f32 {
    let size = length(shape.gradient);
    if size <= 1e-4 {
        return 1.0;
    }
    let facing = dot(shape.gradient / size, lean);
    let depth = max(-shape.outside, 0.0);
    let width = max(bevel, 1e-3);
    let slope = 1.0 - smoothstep(0.0, width, depth);
    let edge = 1.0 - smoothstep(0.0, 0.5 * width, depth);
    return 1.0 + strength * slope * facing + rim * edge * max(facing, 0.0);
}

// `color` (linear, lit) times `gain` (`shape_gain`), never across 1 where it was not past it:
// shape light alone makes nothing bloom.
fn shape_lit(color: vec3<f32>, gain: f32) -> vec3<f32> {
    let shaped = color * gain;
    return select(shaped, min(shaped, vec3(1.0)), color <= vec3(1.0));
}
