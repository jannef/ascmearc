// The LOS mask (#2544; `docs/design/gpu-visual-light.md` §9, slice 2): the cells of the map
// the effects may draw over. Joined before the shaders that apply it: the console (a glyph's
// glow, the heat haze), the glow (its halos and glints), and bloom's screen pass (the halos,
// last, after everything that blurs). A cell is in sight where the map's light flags (`flags`,
// `light_flags` in `lighting.wgsl`, with its margin) say `SIGHT_LIT` (seen now) or
// `SIGHT_MARKED` (seen in the dark by a spell effect or a burning missile over it this frame);
// every other cell, and every place past the flags, takes none of them. Mirrors `LIT` and
// `MARKED` in the client's `render/lighting.rs`.
//
// A console without light (the UI, a map before its first light) has a 1×1 texture: nothing is
// masked there.

const SIGHT_LIT: u32 = 1u;
const SIGHT_MARKED: u32 = 32u;
const SIGHT_MARGIN: i32 = 1;

// Whether map grid cell `cell` (the console's cells, without the margin) is in sight.
fn in_sight(flags: texture_2d<u32>, cell: vec2<i32>) -> bool {
    let size = vec2<i32>(textureDimensions(flags));
    if size.x * size.y <= 1 {
        return true;
    }
    let t = cell + vec2(SIGHT_MARGIN);
    if any(t < vec2(0)) || any(t >= size) {
        return false;
    }
    return (textureLoad(flags, t, 0).r & (SIGHT_LIT | SIGHT_MARKED)) != 0u;
}
