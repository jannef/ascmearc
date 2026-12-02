// Shape light (#2293): a lit glyph lit from one side, its half toward the light a touch brighter
// and its far half a touch darker. Joined before the console (`console.wgsl`, the map's glyphs)
// and the free glyphs (`free_glyph.wgsl`, the creatures and the scenes' dabs), so a glyph is lit
// the same in either: the one function both call.

// How much brighter the ink is at a point than its light alone makes it, as a factor: `lean`
// the way the light falls across the glyph (toward where it is brighter, in the glyph's own
// pixels: a unit direction times how strongly, at most 1; `light_lean` in `lighting.wgsl`),
// `across` where the pixel is in its cell (-1 to 1 from the middle to either edge, in the
// glyph's own frame). The ink on the cell's side toward the light takes up to `tilt` more and
// the far side as much less. Exactly 1 where nothing leans; never below 0, so a far edge at full
// tilt goes dark, not past black.
fn shape_gain(lean: vec2<f32>, across: vec2<f32>, tilt: f32) -> f32 {
    let side = tilt * dot(clamp(across, vec2(-1.0), vec2(1.0)), lean);
    return max(1.0 + side, 0.0);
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
