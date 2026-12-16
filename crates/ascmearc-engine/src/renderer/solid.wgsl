// The solid field (#3418; `solid.rs`): how much of the solid lies about each point of the map,
// made on the GPU from the map's solid cells as the client sends them (`Solid` in
// `frontend/layers.rs`: a byte a cell, with a margin), and only when they or the cell's shape
// changed. A texel is the share of a round neighbourhood of the point that is solid: the solid
// cells under a Gaussian of `SPREAD` cell widths, each cell's share the product of two error
// functions (the Gaussian over a box is exact, not sampled), so the field is smooth everywhere,
// a half beside a straight wall, three quarters in a room's corner, and fades out within a third
// of a cell.
// Its green is the air's density there (#3420): the cells' air under a wider Gaussian of
// `AIR_SPREAD` cell widths, over the open cells only and divided by their share, so the air is
// soft across cells, keeps its density up to a wall's face, and never passes into the solid;
// nor through it: a cell two away counts only when the cell between is open, and a step
// between two walls that meet at a corner counts as shut.
// Its blue is the drop shadows' depth (#3519): what stands on a cell (an item, a fixture, the
// cells' blue; a creature, their alpha, moved by where its glyph is drawn) shades the floor
// under it and just beside, as the solid does, but from a box the middle `DROP_SIZE` of the
// cell's sides, set `DROP_SHIFT` down, under a narrower Gaussian of `DROP_SPREAD`: the most
// under the thing, fading within a fifth of a cell past its own.
// Its alpha is the wall's edges (#3523): on a solid cell with a solid neighbour on a side, which
// of its eight neighbours are open and in sight (`edges_of`, over 255), the same in every
// texel of the cell; none on any other cell. The console reads it unfiltered (`edge_at`).
// `SOLID_TEXELS` texels a cell each way; the console reads it filtered (`console.wgsl`'s
// `occlusion_at`).

struct SolidParams {
    // A cell's width and height, in pixels: the Gaussian is round on the screen.
    cell_size: vec2<f32>,
}

@group(1) @binding(0) var<uniform> solid: SolidParams;
@group(1) @binding(1) var solid_cells: texture_2d<u32>;

// The field's texels a cell, each way (`SOLID_TEXELS` in `solid.rs`).
const SOLID_TEXELS: f32 = 8.0;
// The Gaussians' sigmas, in cell widths: the solid's, and the air's.
const SPREAD: f32 = 0.3;
const AIR_SPREAD: f32 = 0.45;
// The drop shadow's box (a share of the cell's sides), how far it is set down (in cells), and
// its Gaussian's sigma (in cell widths).
const DROP_SIZE: f32 = 0.7;
const DROP_SHIFT: f32 = 0.16;
const DROP_SPREAD: f32 = 0.18;

// The standard normal's distribution function (a tanh fit, within 2e-4), held within four
// sigmas, past which it is 0 or 1 anyway: a tanh far out overflows to NaN on some GPUs.
fn normal_below(x: f32) -> f32 {
    let z = clamp(x, -4.0, 4.0);
    return 0.5 + 0.5 * tanh(0.7978846 * (z + 0.044715 * z * z * z));
}

// A cell's share of a Gaussian whose cell sides are `sides` sigmas, about `at` (in cells).
fn box_share(cell: vec2<i32>, at: vec2<f32>, sides: vec2<f32>) -> f32 {
    let low = (vec2<f32>(cell) - at) * sides;
    let high = low + sides;
    return (normal_below(high.x) - normal_below(low.x))
        * (normal_below(high.y) - normal_below(low.y));
}

// The drop shadow's share from what stands on `cell`, moved by `shift` (in cells), about `at`
// (in cells): its box under a Gaussian whose cell sides are `sides` sigmas.
fn drop_share(cell: vec2<i32>, shift: vec2<f32>, at: vec2<f32>, sides: vec2<f32>) -> f32 {
    let middle = vec2<f32>(cell) + shift + vec2(0.5, 0.5 + DROP_SHIFT) - at;
    let low = (middle - 0.5 * DROP_SIZE) * sides;
    let high = (middle + 0.5 * DROP_SIZE) * sides;
    return (normal_below(high.x) - normal_below(low.x))
        * (normal_below(high.y) - normal_below(low.y));
}

// Where a creature's glyph is drawn from its cell's middle, in cells, from its byte
// (`Solid::creatures`): a nibble each way, x low, 8 the middle, a sixteenth of a cell a step.
fn creature_shift(byte: u32) -> vec2<f32> {
    return (vec2<f32>(vec2(byte & 15u, byte >> 4u)) - 8.0) / 16.0;
}

// Whether the cell `c` of the mask is open (in sight or not).
fn open_at(c: vec2<i32>) -> bool {
    return textureLoad(solid_cells, c, 0).r != 1u;
}

// The cell `c` of the mask (`Solid::cells`): 1 solid, 0 open and in sight, 2 open out of sight;
// past the mask, out of sight.
fn mask_at(c: vec2<i32>) -> u32 {
    if any(c < vec2(0)) || any(c >= vec2<i32>(textureDimensions(solid_cells))) {
        return 2u;
    }
    return textureLoad(solid_cells, c, 0).r;
}

// The wall's edges at cell `c`: a bit for each neighbour open and in sight, row by row from the
// north-west, the cell itself skipped (`console.wgsl`'s `edge_at` reads them), on a solid cell
// with a solid neighbour on a side (a lone tree, a pillar takes none: the edge belongs to a
// wall's run); else 0.
fn edges_of(c: vec2<i32>) -> u32 {
    if mask_at(c) != 1u {
        return 0u;
    }
    var open = 0u;
    var run = false;
    var bit = 1u;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            if dx == 0 && dy == 0 {
                continue;
            }
            let m = mask_at(c + vec2(dx, dy));
            open |= select(0u, bit, m == 0u);
            run = run || (dx * dy == 0 && m == 1u);
            bit <<= 1u;
        }
    }
    return select(0u, open, run);
}

// Whether the air steps from cell `a` to its neighbour `b`: never diagonally between two solid
// cells that meet at a corner (as `ui/air_glow.rs`'s `spread`).
fn steps(a: vec2<i32>, b: vec2<i32>) -> bool {
    return a.x == b.x || a.y == b.y || open_at(vec2(b.x, a.y)) || open_at(vec2(a.x, b.y));
}

@fragment
fn field(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(solid_cells));
    // The texel's centre, in cells of the mask.
    let at = in.position.xy / SOLID_TEXELS;
    // A cell's sides in sigmas, and the cells within three of them.
    let aspect = vec2(1.0, solid.cell_size.y / solid.cell_size.x);
    let sides = aspect / SPREAD;
    let air_sides = aspect / AIR_SPREAD;
    let drop_sides = aspect / DROP_SPREAD;
    let reach = vec2<i32>(ceil(3.0 / air_sides));
    let home = vec2<i32>(floor(at));
    var share = 0.0;
    var open = 0.0;
    var air = 0.0;
    var drop = 0.0;
    for (var dy = -reach.y; dy <= reach.y; dy++) {
        for (var dx = -reach.x; dx <= reach.x; dx++) {
            let cell = home + vec2(dx, dy);
            if any(cell < vec2(0)) || any(cell >= size) {
                continue;
            }
            let texel = textureLoad(solid_cells, cell, 0);
            if texel.r == 1u {
                share += box_share(cell, at, sides);
                continue;
            }
            if texel.b != 0u {
                drop += drop_share(cell, vec2(0.0), at, drop_sides);
            }
            if texel.a != 0u {
                drop += drop_share(cell, creature_shift(texel.a), at, drop_sides);
            }
            // By the cell half way there (the home cell for a neighbour): a wall stops the air,
            // and so does a corner where two walls meet.
            let between = home + vec2<i32>(round(vec2(f32(dx), f32(dy)) * 0.5));
            if open_at(between) && steps(home, between) && steps(between, cell) {
                let w = box_share(cell, at, air_sides);
                open += w;
                air += w * f32(texel.g) / 255.0;
            }
        }
    }
    let edges = f32(edges_of(home)) / 255.0;
    return vec4(share, select(0.0, air / open, open > 0.0), min(drop, 1.0), edges);
}
