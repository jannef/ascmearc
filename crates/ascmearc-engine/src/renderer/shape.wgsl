// Shape light (#2293): a lit glyph lit from its sides, the half toward a brighter side a touch
// brighter, and the half away from it a touch darker unless its own side is lit too. Joined
// before the console (`console.wgsl`, the map's glyphs) and the free glyphs (`free_glyph.wgsl`,
// the creatures and the scenes' dabs), so a glyph is lit the same in either: the one function
// both call.

// How much brighter the ink is at a point than its light alone makes it, as a factor: `sides`
// how much brighter the light is on the glyph's left, right, top, and bottom than on it (each 0
// to 1; `light_sides` in `lighting.wgsl`), `across` where the pixel is in its cell (-1 to 1 from
// the middle to either edge, in the screen's directions). Each half takes its own side, less what
// the far side has more: by one light, the near half up to `tilt` more and the far half as much
// less; between two alike, both outer halves brighter and the middle as it was. Exactly 1 where
// the light is even; never below 0, so a far edge at full tilt goes dark, not past black.
fn shape_gain(sides: vec4<f32>, across: vec2<f32>, tilt: f32) -> f32 {
    let a = clamp(across, vec2(-1.0), vec2(1.0));
    // The side each half faces and the one it turns from: x for the left and right halves, y
    // for the top and bottom ones.
    let near = vec2(select(sides.x, sides.y, a.x > 0.0), select(sides.z, sides.w, a.y > 0.0));
    let far = vec2(select(sides.y, sides.x, a.x > 0.0), select(sides.w, sides.z, a.y > 0.0));
    let lit = near - max(far - near, vec2(0.0));
    return max(1.0 + tilt * dot(abs(a), lit), 0.0);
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
