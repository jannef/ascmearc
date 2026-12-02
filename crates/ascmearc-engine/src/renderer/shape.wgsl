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
// light grazes the edge. Across the whole glyph, too, the ink on the cell's side toward the
// light takes up to `tilt` more and the far side as much less (`across`: where the pixel is in
// its cell, -1 to 1 from the middle to either edge, in the glyph's own frame): at the font's
// sizes a stroke is a pixel or two wide, too thin for its bevel alone to show which way it
// faces. Exactly 1 where nothing leans.
fn shape_gain(
    shape: SdfShape,
    lean: vec2<f32>,
    strength: f32,
    rim: f32,
    bevel: f32,
    across: vec2<f32>,
    tilt: f32,
) -> f32 {
    // The outward normal, shorter where the field is flatter than a distance field's (a
    // stroke's middle, as thin as the reads are apart): there the stroke faces no way.
    let normal = shape.gradient / max(length(shape.gradient), 1.0);
    let facing = dot(normal, lean);
    let depth = max(-shape.outside, 0.0);
    let width = max(bevel, 1e-3);
    let slope = 1.0 - smoothstep(0.0, width, depth);
    let edge = 1.0 - smoothstep(0.0, 0.5 * width, depth);
    let side = tilt * dot(clamp(across, vec2(-1.0), vec2(1.0)), lean);
    // Never below 0: a far edge at full strength and tilt goes dark, not past black.
    return max(1.0 + strength * slope * facing + rim * edge * max(facing, 0.0) + side, 0.0);
}

// `color` (linear, lit) times `gain` (`shape_gain`), its hue kept and its brightest channel
// never past 1, so shape light alone makes nothing bloom; a glyph already past 1 (a glowing
// one, a light of its own) is left as it is.
fn shape_lit(color: vec3<f32>, gain: f32) -> vec3<f32> {
    let peak = max(color.r, max(color.g, color.b));
    if peak > 1.0 {
        return color;
    }
    let shaped = color * gain;
    return shaped / max(max(shaped.r, max(shaped.g, shaped.b)), 1.0);
}
