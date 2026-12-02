// The glyph atlas's signed distance field (`Atlas::sdf`, `frontend/layers.rs`), read the same
// way by the free glyphs (`free_glyph.wgsl`, morphs) and the console layers (`console.wgsl`):
// joined before both. Each binds the field itself and passes it in.

// The distance field's bytes: the level on the ink's edge, and the distance the levels span,
// in slot widths.
const SDF_EDGE: f32 = 0.75;
const SDF_RANGE: f32 = 1.0;

// How far `local` (pixels of a cell) is outside the ink of the glyph in the atlas slot at
// column and row `slot`, in pixels of the cell (negative inside). The field's slots are `cell`
// texels each, `scale` texels a pixel of a cell; it is read with linear filtering, half a texel
// inside the slot so that no neighbour shows.
fn sdf_outside(
    field: texture_2d<f32>,
    field_sampler: sampler,
    slot: vec2<f32>,
    cell: vec2<f32>,
    scale: f32,
    local: vec2<f32>,
) -> f32 {
    let p = clamp(local * scale, vec2(0.5), cell - vec2(0.5));
    let size = vec2<f32>(textureDimensions(field));
    let level = textureSampleLevel(field, field_sampler, (slot * cell + p) / size, 0.0).r;
    return (SDF_EDGE - level) * SDF_RANGE * cell.x / max(scale, 1e-6);
}

// A glyph's distance field about a point: how far it is outside the ink (pixels of the cell,
// negative inside), and the field's gradient there (unnormalised, pointing away from the ink;
// zero where the field is flat).
struct SdfShape {
    outside: f32,
    gradient: vec2<f32>,
}

// `sdf_outside`'s field about `local`, from four reads half a pixel either side: their mean and
// their differences.
fn sdf_shape(
    field: texture_2d<f32>,
    field_sampler: sampler,
    slot: vec2<f32>,
    cell: vec2<f32>,
    scale: f32,
    local: vec2<f32>,
) -> SdfShape {
    let h = 0.5;
    let right = sdf_outside(field, field_sampler, slot, cell, scale, local + vec2(h, 0.0));
    let left = sdf_outside(field, field_sampler, slot, cell, scale, local - vec2(h, 0.0));
    let down = sdf_outside(field, field_sampler, slot, cell, scale, local + vec2(0.0, h));
    let up = sdf_outside(field, field_sampler, slot, cell, scale, local - vec2(0.0, h));
    return SdfShape(0.25 * (right + left + down + up), vec2(right - left, down - up));
}
