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

// Whether the cell `c` of the mask is open.
fn open_at(c: vec2<i32>) -> bool {
    return textureLoad(solid_cells, c, 0).r == 0u;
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
    let reach = vec2<i32>(ceil(3.0 / air_sides));
    let home = vec2<i32>(floor(at));
    var share = 0.0;
    var open = 0.0;
    var air = 0.0;
    for (var dy = -reach.y; dy <= reach.y; dy++) {
        for (var dx = -reach.x; dx <= reach.x; dx++) {
            let cell = home + vec2(dx, dy);
            if any(cell < vec2(0)) || any(cell >= size) {
                continue;
            }
            let texel = textureLoad(solid_cells, cell, 0);
            if texel.r != 0u {
                share += box_share(cell, at, sides);
                continue;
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
    return vec4(share, select(0.0, air / open, open > 0.0), 0.0, 1.0);
}
