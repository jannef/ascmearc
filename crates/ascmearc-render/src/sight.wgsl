// The LOS mask: the cells of the map the effects may draw over. Joined before the shaders that
// apply it: the console (a glyph's glow, the heat haze), the glow (its halos and glints), and
// bloom's screen pass (the halos, last, after everything that blurs). A cell is in sight where the
// map's light flags (`cell_facts.wgsl`) say `LIT` or `MARKED`; every other cell, and every place
// past the flags, takes none of them.
//
// A console without light (the UI, a map before its first light) has one cell of it: nothing is
// masked there.

// Whether map grid cell `cell` (the console's cells, without the margin) is in sight.
fn in_sight(cell: vec2<i32>) -> bool {
    let size = light_size();
    if size.x * size.y <= 1 {
        return true;
    }
    return (light_flags(cell + vec2(LIGHT_MARGIN)) & (LIT | MARKED)) != 0u;
}
