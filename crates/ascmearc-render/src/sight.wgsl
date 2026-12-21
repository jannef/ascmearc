// The LOS mask: the cells of the map the effects may draw over. Joined before the shaders that
// apply it: the console (a glyph's glow, the heat haze), the glow (its halos and glints), and
// bloom's screen pass (the halos, last, after everything that blurs). A cell is in sight where the
// map's light flags (`cell_facts.wgsl`'s `light_flags`, with its margin) say `SIGHT_LIT`
// (seen now) or `SIGHT_MARKED` (seen in the dark by a spell effect or a burning missile over it
// this frame); every other cell, and every place past the flags, takes none of them. Mirrors `LIT`
// and `MARKED` in the client's `render/lighting.rs`.
//
// A console without light (the UI, a map before its first light) has one cell of it: nothing is
// masked there.

const SIGHT_LIT: u32 = 1u;
const SIGHT_MARKED: u32 = 32u;
const SIGHT_MARGIN: i32 = 1;

// Whether map grid cell `cell` (the console's cells, without the margin) is in sight.
fn in_sight(cell: vec2<i32>) -> bool {
    let size = light_size();
    if size.x * size.y <= 1 {
        return true;
    }
    return (light_flags(cell + vec2(SIGHT_MARGIN)) & (SIGHT_LIT | SIGHT_MARKED)) != 0u;
}
