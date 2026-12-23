// Reading a slot of a glyph atlas: the smooth atlas's coverage, and the signed distance field's
// levels (`Atlas::sdf`, `frontend/layers.rs`). Each shader binds its atlas and passes it in.

// The column and row of slot `index` in an atlas `columns` slots across. In floats, which GPUs
// divide faster than integers; half a slot in, so that rounding never reaches the next row.
fn slot_of(index: u32, columns: u32) -> vec2<f32> {
    let row = floor((f32(index) + 0.5) / f32(columns));
    return vec2(f32(index) - row * f32(columns), row);
}

// The level at `texel` of the slot at column and row `slot`, its slots `side` texels each: read
// with linear filtering, half a texel inside the slot so that no neighbour shows.
fn slot_level(
    atlas: texture_2d<f32>,
    atlas_sampler: sampler,
    slot: vec2<f32>,
    side: vec2<f32>,
    texel: vec2<f32>,
) -> f32 {
    let at = slot * side + clamp(texel, vec2(0.5), side - vec2(0.5));
    return textureSampleLevel(atlas, atlas_sampler, at / vec2<f32>(textureDimensions(atlas)), 0.0).r;
}

// The distance field's bytes: the level on the ink's edge, and the distance the levels span,
// in slot widths.
const SDF_EDGE: f32 = 0.75;
const SDF_RANGE: f32 = 1.0;

// How far `local` (pixels of a cell) is outside the ink of the glyph in the atlas slot at
// column and row `slot`, in pixels of the cell (negative inside). The field's slots are `cell`
// texels each, `scale` texels a pixel of a cell.
fn sdf_outside(
    field: texture_2d<f32>,
    field_sampler: sampler,
    slot: vec2<f32>,
    cell: vec2<f32>,
    scale: f32,
    local: vec2<f32>,
) -> f32 {
    let level = slot_level(field, field_sampler, slot, cell, local * scale);
    return (SDF_EDGE - level) * SDF_RANGE * cell.x / max(scale, 1e-6);
}
