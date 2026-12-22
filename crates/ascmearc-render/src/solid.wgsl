// The solid field (`solid.rs`): how much of the solid lies about each point of the map, made on the
// GPU from the map's solid cells as the client sends them (`Solid` in `frontend/layers.rs`, with a
// margin; their cell facts, `cell_facts.wgsl`), and only when they or the cell's shape changed. A
// texel is the share of a round neighbourhood of the point that is solid: the solid cells under a
// Gaussian of `SPREAD` cell widths, each cell's share the product of two error functions (the
// Gaussian over a box is exact, not sampled), so the field is smooth everywhere, a half beside a
// straight wall, three quarters in a room's corner, and fades out within a third of a cell. Its
// green is the air's density there: the cells' air under a wider Gaussian of `AIR_SPREAD` cell
// widths, over the open cells only and divided by their share, so the air is soft across cells,
// keeps its density up to a wall's face, and never passes into the solid; nor through it: a cell
// two away counts only when the cell between is open, and a step between two walls that meet at a
// corner counts as shut. Its Gaussian is centred a little off the point, by a value noise over the
// level (`air_shift`), so a cloud's edge wavers and never shows its cells' outline, while the air
// inside keeps its density. Its blue is the heat haze there, the cells' under the solid's
// Gaussian. The cells' air and haze are `spread`'s, made first. `SOLID_TEXELS` texels a cell
// each way; the console reads it filtered (`console.wgsl`'s `occlusion_at`).

struct SolidParams {
    // A cell's width and height, in pixels: the Gaussian is round on the screen.
    cell_size: vec2<f32>,
    // The level position of the mask's cell (0, 0), so the air's noise stays with the level.
    level_origin: vec2<i32>,
}

@group(1) @binding(0) var<uniform> solid: SolidParams;
// The air on each cell and the haze over it, `spread`'s target, which the field reads.
@group(1) @binding(1) var air_cells: texture_2d<f32>;

// The field's texels a cell, each way (`SOLID_TEXELS` in `solid.rs`).
const SOLID_TEXELS: f32 = 8.0;
// The Gaussians' sigmas, in cell widths: the solid's, and the air's.
const SPREAD: f32 = 0.3;
const AIR_SPREAD: f32 = 0.6;
// How far the air's Gaussian is moved off the point at most, each way, in cell widths.
const AIR_WAVER: f32 = 0.3;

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

// A value noise over the level, 0 to 1, in pieces a cell width across, at `p` in cell widths.
fn level_noise(p: vec2<f32>, seed: u32) -> f32 {
    let i = vec2<i32>(floor(p));
    let u = smoothstep(vec2(0.0), vec2(1.0), p - floor(p));
    let h = array(i, i + vec2(1, 0), i + vec2(0, 1), i + vec2(1, 1));
    var v = array(0.0, 0.0, 0.0, 0.0);
    for (var k = 0; k < 4; k++) {
        var x = (bitcast<u32>(h[k].x) * 0x8da6b343u) ^ (bitcast<u32>(h[k].y) * 0xd8163841u) ^ seed;
        x = (x ^ (x >> 16u)) * 0x85ebca6bu;
        x = (x ^ (x >> 13u)) * 0xc2b2ae35u;
        v[k] = f32((x ^ (x >> 16u)) >> 8u) / 16777216.0;
    }
    return mix(mix(v[0], v[1], u.x), mix(v[2], v[3], u.x), u.y);
}

// Where the air's Gaussian is centred for the point `at` (in cells of the mask, whose cells are
// `aspect` cell widths): moved up to `AIR_WAVER` cell widths each way by the level's noise.
fn air_shift(at: vec2<f32>, aspect: vec2<f32>) -> vec2<f32> {
    let p = (at + vec2<f32>(solid.level_origin)) * aspect;
    let n = vec2(level_noise(p, 0u), level_noise(p, 0x9e3779b9u)) - 0.5;
    return at + n * (2.0 * AIR_WAVER) / aspect;
}

// Whether the cell `c` of the mask is open.
fn open_at(c: vec2<i32>) -> bool {
    return !is_solid(c);
}

// Whether the air steps from cell `a` to its neighbour `b`: never diagonally between two solid
// cells that meet at a corner (as `spread`).
fn steps(a: vec2<i32>, b: vec2<i32>) -> bool {
    return a.x == b.x || a.y == b.y || open_at(vec2(b.x, a.y)) || open_at(vec2(a.x, b.y));
}

// The farthest a terrain's air reaches past its cell (`content::air_glow::MOST_REACH`), and the
// square about a cell it can come from.
const MOST_REACH: i32 = 3;
const SIDE: i32 = 2 * MOST_REACH + 1;
// `Solid::air_spread`'s word (`air_word`).
const AIR_OPEN: u32 = 0x4000u;
const AIR_SEEN: u32 = 0x8000u;

// The heat haze rising off a hot cell (`cell_heat`), by the rows above it (0 the cell itself): in
// its column, and in each column beside it.
const PLUME = array(vec2(0.5, 0.0), vec2(1.0, 0.45), vec2(0.75, 0.3), vec2(0.35, 0.0));

// The strongest haze rising over cell `home` from it and the cells below.
fn haze_over(home: vec2<i32>) -> f32 {
    var plume = PLUME;
    var haze = 0.0;
    for (var up = 0; up < 4; up++) {
        for (var dx = -1; dx <= 1; dx++) {
            let share = select(plume[up].x, plume[up].y, dx != 0);
            haze = max(haze, share * cell_heat(home + vec2(dx, up)));
        }
    }
    return haze;
}

// The air on a cell (red) and the heat haze over it (green), a texel a cell. The air: its own, or
// on a cell in sight the densest a terrain about it gives, which thins evenly with the way there to
// none one cell past its reach: the shortest way through cells air passes, a step 1 straight and √2
// diagonal, never between two shut cells that meet at a corner. A way within the reach takes at
// most `MOST_REACH` steps, so as many rounds of relaxing every step find it; the air comes from a
// shut cell, but never passes one.
@fragment
fn spread(in: VertexOutput) -> @location(0) vec4<f32> {
    let home = vec2<i32>(floor(in.position.xy));
    let haze = haze_over(home);
    var air = own_air(home);
    if (air_word(home) & AIR_SEEN) == 0u {
        return vec4(air, haze, 0.0, 0.0);
    }
    var words: array<u32, 49>;
    var far: array<f32, 49>;
    for (var i = 0; i < SIDE * SIDE; i++) {
        words[i] = air_word(home + vec2(i % SIDE, i / SIDE) - MOST_REACH);
        far[i] = f32(MOST_REACH + 1);
    }
    far[SIDE * SIDE / 2] = 0.0;
    for (var round = 0; round < MOST_REACH; round++) {
        for (var i = 0; i < SIDE * SIDE; i++) {
            let a = vec2(i % SIDE, i / SIDE);
            if far[i] >= f32(MOST_REACH) || (words[i] & AIR_OPEN) == 0u {
                continue;
            }
            for (var k = 0; k < 9; k++) {
                let s = vec2(k % 3, k / 3) - 1;
                let b = a + s;
                if k == 4 || any(b < vec2(0)) || any(b >= vec2(SIDE)) {
                    continue;
                }
                let side = (words[a.y * SIDE + b.x] | words[b.y * SIDE + a.x]) & AIR_OPEN;
                if s.x != 0 && s.y != 0 && side == 0u {
                    continue;
                }
                let j = b.y * SIDE + b.x;
                far[j] = min(far[j], far[i] + select(1.0, sqrt(2.0), s.x != 0 && s.y != 0));
            }
        }
    }
    for (var i = 0; i < SIDE * SIDE; i++) {
        let density = f32(words[i] & 0xfffu) / 4095.0;
        let reach = f32((words[i] >> 12u) & 3u) + 1.0;
        air = max(air, density * max(1.0 - far[i] / reach, 0.0));
    }
    return vec4(air, haze, 0.0, 0.0);
}

@fragment
fn field(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = solid_size();
    // The texel's centre, in cells of the mask.
    let at = in.position.xy / SOLID_TEXELS;
    // A cell's sides in sigmas, and the cells within three of them.
    let aspect = vec2(1.0, solid.cell_size.y / solid.cell_size.x);
    let sides = aspect / SPREAD;
    let air_sides = aspect / AIR_SPREAD;
    let reach = vec2<i32>(ceil(3.0 / air_sides));
    let home = vec2<i32>(floor(at));
    let air_at = air_shift(at, aspect);
    var share = 0.0;
    var open = 0.0;
    var air = 0.0;
    var haze = 0.0;
    for (var dy = -reach.y; dy <= reach.y; dy++) {
        for (var dx = -reach.x; dx <= reach.x; dx++) {
            let cell = home + vec2(dx, dy);
            if any(cell < vec2(0)) || any(cell >= size) {
                continue;
            }
            let solid_share = box_share(cell, at, sides);
            haze += solid_share * textureLoad(air_cells, cell, 0).g;
            if is_solid(cell) {
                share += solid_share;
                continue;
            }
            // By the cell half way there (the home cell for a neighbour): a wall stops the air,
            // and so does a corner where two walls meet.
            let between = home + vec2<i32>(round(vec2(f32(dx), f32(dy)) * 0.5));
            if open_at(between) && steps(home, between) && steps(between, cell) {
                let w = box_share(cell, air_at, air_sides);
                open += w;
                air += w * textureLoad(air_cells, cell, 0).r;
            }
        }
    }
    return vec4(share, select(0.0, air / open, open > 0.0), haze, 1.0);
}
