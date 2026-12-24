// Visual lighting of the map grid, joined after `light_table.wgsl` and before the console
// shader. The terminal's `host/shade.rs` mirrors the shading (`shade`): change both together.
//
// `light_values` holds each cell's light (red, green, blue: 1.0 = fully lit, more = overbright)
// and in alpha its colour saturation and its intensity gain (light stability): the compose pass's
// target (`compose_light.wgsl`), made on the GPU from the game's light. The cells' light facts
// (`cell_facts.wgsl`) mark cells that are lit (visible) and opaque. Both cover the console with a
// margin (`light_first`). Consoles without light (the UI) get one cell of none, so every lookup
// misses and their cells are drawn as they are.
//
// Three modes (`LightMode` in `frontend/layers.rs`), a pipeline each, built from this one source
// with the pipeline constants `REAL_LIGHTS` and `FLAT_LIGHT`: basic light is the grid alone,
// read between the cells' centres; dynamic light adds the table's point lights per pixel
// (`sources_at`), each only where its way to the pixel crosses no wall the player knows and
// less what the creatures in the way take (`light_way`: 2D shadows); flat light (the lowest
// graphics quality) is the pixel's own cell's light as it is, one read.

override REAL_LIGHTS: bool = false;
override FLAT_LIGHT: bool = false;

@group(1) @binding(8) var light_values: texture_2d<f32>;
// What of each cell's light a shadow from the sky takes (`compose_sky`): the sun's, which comes
// from above, never from a neighbouring cell (`light_sides`); in alpha, the share of the lights
// that shows there.
@group(1) @binding(12) var light_taken: texture_2d<f32>;
// The solid field (`solid.wgsl`), read through the sampler its module binds (`smooth_sampler`).
@group(1) @binding(13) var solid_field: texture_2d<f32>;

const TERRAIN_FLOOR: f32 = 0.12;
const OVERBRIGHT: f32 = 0.6;
const GLOW: f32 = 0.03;

// The light one cell is drawn with.
struct CellLight {
    rgb: vec3<f32>,
    saturation: f32,
    gain: f32,
    // False where the cell is not lit: draw it as it is.
    lit: bool,
    // How far the point is from the ground remembered, over `RIM`: 0 or less on its side (on a
    // corner a hair more), 1 or more where nothing fades.
    depth: f32,
}

// The solid field at `at` (console cells, fractional): how shut in by solid cells it is, the
// air's density (smoke, gas, falling snow), and the heat haze, each 0 to 1 and smooth from cell to
// cell; and how shut in it is over a wider reach. The first two are for the open cells: on a solid
// one (`is_solid`) nothing is shut in, and it holds no air.
fn field_at(at: vec2<f32>) -> vec4<f32> {
    let uv = (at + vec2<f32>(solid_first())) / vec2<f32>(solid_size());
    return textureSampleLevel(solid_field, smooth_sampler, uv, 0.0);
}

// The light at a point of console cell `cell`, `frac` its position inside the cell (0 to 1 on
// each axis): the grid's (`grid_light_at`), and with dynamic light the point sources'
// (`sources_at`) on the open cells.
fn light_at(cell: vec2<i32>, frac: vec2<f32>) -> CellLight {
    return light_kept(cell, frac, vec3(1.0));
}

// `light_at` with the grid's light times `kept` (the map's ambient occlusion, `console.wgsl`;
// what the glyphs' shadows from the sky leave, `sky_shadow.wgsl`): the ambient and the sky, and
// in basic light, where the grid holds them too, the point lights; dynamic light's point
// sources are added as much as shows over what is kept of the grid's light (`adapted`), so in a
// glyph's shadow as in a shadow the game shades whole.
fn light_kept(cell: vec2<i32>, frac: vec2<f32>, kept: vec3<f32>) -> CellLight {
    if FLAT_LIGHT {
        let t = cell + light_first();
        if (light_flags(t) & LIT) == 0u {
            return CellLight(vec3(0.0), 1.0, 1.0, false, 1.0);
        }
        var own = composed(t);
        own.rgb *= kept;
        own.depth = 1.0;
        return own;
    }
    var light = grid_light_at(cell, frac);
    light.rgb *= kept;
    if REAL_LIGHTS && light.lit {
        light.rgb += sources_at(cell + light_first(), frac, 0.0) * adapted(light.rgb);
    }
    return light;
}

// The table's lights' light at `frac` in light grid cell `t`, a lit one. Each light's colour
// times its modulation now (`light_mods`: colour and intensity both), its falloff
// (`light_falloff`), and what its way to the point keeps of it (`light_way`: none past a wall).
// A light the cells' reach names is weighed by the cells about the point as the grid's light is
// (`grid_light_at`): each open one's weight times its share (per channel) where its reach has
// the light's bit. So at an open cell's centre it is that cell's alone, and between cells a
// light one reaches and the next does not it fades as basic light does. A free light (a moving
// one, a spell effect's) lights by its way alone. None on walls, which take their light flat
// from the grid (the compose pass). Each light is kept `e^(−fade · d)` of at `d` cells from it:
// none lost with `fade` 0 (the ground's light); the air's glow passes its density times
// `air_dim`, so the light through the fog fades with the distance to it, as through a fog's
// thickness.
fn sources_at(t: vec2<i32>, frac: vec2<f32>, fade: f32) -> vec3<f32> {
    let count = min(light_table.count, arrayLength(&light_table.lights));
    if count == 0u || (light_flags(t) & OPAQUE) != 0u {
        return vec3(0.0);
    }
    // The cells and their weights, as the grid's light has them.
    var grid = grid_weights(t, frac);
    var reach = array(vec4(0u), vec4(0u), vec4(0u), vec4(0u));
    var shares = array(vec3(0.0), vec3(0.0), vec3(0.0), vec3(0.0));
    for (var k = 0; k < 4; k++) {
        if grid.weights[k] > 0.0 {
            reach[k] = light_reach(grid.cells[k]);
            shares[k] = reach_shares(reach[k]) * grid.weights[k];
        }
    }
    let p = vec2<f32>(t) + frac;
    var sum = vec3(0.0);
    for (var i = 0u; i < count; i++) {
        var weight = vec3(1.0);
        if i < light_table.reached {
            weight = vec3(0.0);
            var any_reach = false;
            for (var k = 0; k < 4; k++) {
                if reached(reach[k], i) {
                    weight += shares[k];
                    any_reach = true;
                }
            }
            if !any_reach {
                continue;
            }
        }
        let light = light_table.lights[i];
        let falloff = light_falloff(light, p);
        if falloff <= 0.0 {
            continue;
        }
        let way = light_way(light.place.xy, p, true);
        if way <= 0.0 {
            continue;
        }
        let mods = textureLoad(light_mods, vec2<i32>(i32(i), 0), 0);
        let kept_through = exp(-fade * distance(p, light.place.xy));
        sum += light.color.rgb * mods.rgb * weight * (mods.a * falloff * way * kept_through);
    }
    return sum;
}

// How much brighter the grid's light is on each side of console cell `cell` than on the cell,
// for shape light (`shape_gain` in `shape.wgsl`): left, right, up, and down, each the
// neighbour's brightness (luma) above the cell's own (never below 0; a side that is not lit
// counts as the cell itself), halved, over the cell's light, over `full` (the share at which a
// side lights its half fully), at most 1. The brightness leaves out the sun's light a shadow
// would take (`lean_luma`): it comes from the sky, never from a neighbour, so a sunlit cell
// beside a thing in a shadow lights neither of its sides. Zero on a cell that is not
// lit, or where the light is even. With `open_only` (a wall's in dynamic light, `is_wall`; basic
// light lights walls with `wall_light` instead), a side whose neighbour is solid (`BLOCKS`: a
// wall the player knows) counts as the cell itself too: a wall is lit only on its faces to open
// space, so along a wall row nothing changes from tile to tile. One value a cell, so a glyph is
// lit by one set whole; the free glyphs (objects) take it between cells (`light_sides_at`).
fn light_sides(cell: vec2<i32>, full: f32, open_only: bool) -> vec4<f32> {
    let t = cell + light_first();
    if (light_flags(t) & LIT) == 0u {
        return vec4(0.0);
    }
    let own = lean_luma(t, 0.0, false);
    let around = vec4(
        lean_luma(t - vec2(1, 0), own, open_only),
        lean_luma(t + vec2(1, 0), own, open_only),
        lean_luma(t - vec2(0, 1), own, open_only),
        lean_luma(t + vec2(0, 1), own, open_only),
    );
    let whole = dot(textureLoad(light_values, t, 0).rgb, LUMA);
    let scale = 0.5 / max(whole, 1e-4) / max(full, 1e-6);
    return min(max(around - own, vec4(0.0)) * scale, vec4(1.0));
}

// The sides (`light_sides`, an object's) at `at`, a point in console cells (fractional: cell
// `c` spans `c` to `c + 1`), weighed bilinearly between the four cells whose centres are
// nearest: at a cell's centre exactly that cell's, as the console lights a glyph standing
// there, and between cells a smooth passage from one cell's to the next. For the free glyphs:
// a creature on the move is lit as it is standing in its cell.
fn light_sides_at(at: vec2<f32>, full: f32) -> vec4<f32> {
    let p = at - vec2(0.5);
    let base = floor(p);
    let f = p - base;
    let first = vec2<i32>(base);
    var sum = vec4(0.0);
    for (var k = 0; k < 4; k++) {
        let d = vec2(k & 1, k >> 1u);
        let w = select(1.0 - f, f, d == vec2(1));
        let weight = w.x * w.y;
        if weight > 0.0 {
            sum += light_sides(first + d, full, false) * weight;
        }
    }
    return sum;
}

// Whether console cell `cell` is a wall in sight: lit, and solid terrain the player knows
// (`OPAQUE` and `BLOCKS`: a wall, a closed door, what is set in a wall), for shape
// light.
fn is_wall(cell: vec2<i32>) -> bool {
    let wall = LIT | OPAQUE | BLOCKS;
    return (light_flags(cell + light_first()) & wall) == wall;
}

// Whether console cell `cell` is a solid feature set in a wall the player knows (`IN_WALL`: a
// wall torch), whose background is lit as that wall is (`wall_light`) though its glyph is an
// object's.
fn in_wall(cell: vec2<i32>) -> bool {
    return is_wall(cell) && (light_flags(cell + light_first()) & IN_WALL) != 0u;
}

// Basic light's walls: the light at a point of wall cell `cell` (`is_wall`), `frac` its
// place in the cell (0 to 1 on each axis), whose light flat is `own`. A wall is lit by the open
// cells (`is_open`) beside its faces, and at a room's inner corner, where neither side is open, by
// the one diagonally across it: each gives its light, saturation and all, at its point nearest
// here (`grid_light_at`, so a row's band is continuous from tile to tile and with the floor beside
// it), all of it within `band` cells of it on each axis, then an eased drop over `fall` cells to
// none. They join softly, their weights as a union (`1 - (1 - a)(1 - b)`), so a wall between a
// bright hall and a dark corridor shows the hall's light on the hall's side only. Where none
// reaches there is no light: the body is drawn at the readability floor (`TERRAIN_FLOOR`), about
// as dim as a remembered wall, in the saturation of `own`.
fn wall_light(cell: vec2<i32>, frac: vec2<f32>, band: f32, fall: f32, own: CellLight) -> CellLight {
    let t = cell + light_first();
    let f = clamp(frac, vec2(0.0), vec2(1.0));
    var sum = vec4(0.0);
    var saturation = 0.0;
    var dark = 1.0;
    for (var k = 0; k < 9; k++) {
        let d = vec2(k % 3 - 1, k / 3 - 1);
        let from_it = f - vec2<f32>(d);
        let at = clamp(from_it, vec2(0.0), vec2(1.0));
        let near = 1.0 - smoothstep(vec2(band), vec2(band + max(fall, 1e-3)), abs(from_it - at));
        let weight = near.x * near.y;
        if weight <= 0.0 || !is_open(t + d) {
            continue;
        }
        if d.x != 0 && d.y != 0 && (is_open(t + vec2(d.x, 0)) || is_open(t + vec2(0, d.y))) {
            continue;
        }
        let light = grid_light_at(cell + d, at);
        sum += vec4(light.rgb, 1.0) * weight;
        saturation += light.saturation * weight;
        dark *= 1.0 - weight;
    }
    let lit = 1.0 - dark;
    let whole = max(sum.w, 1e-6);
    let colour = mix(own.saturation, saturation / whole, lit);
    return CellLight(sum.rgb / whole * lit, colour, own.gain, true, 1.0);
}

// The brightness (luma) of light grid cell `t`'s light less the sun's a shadow would take, or
// `none` where it is not lit, or with `open_only` where it is solid.
fn lean_luma(t: vec2<i32>, none: f32, open_only: bool) -> f32 {
    let flags = light_flags(t);
    if (flags & LIT) == 0u || (open_only && (flags & BLOCKS) != 0u) {
        return none;
    }
    return dot(textureLoad(light_values, t, 0).rgb - textureLoad(light_taken, t, 0).rgb, LUMA);
}

// The share of the table's lights that shows over light grid cell `t`'s steady light
// and the share of the sky's the terrain leaves there (`compose_sky`'s alpha).
fn lights_shown(t: vec2<i32>) -> vec2<f32> {
    return max(unpack_look(textureLoad(light_taken, t, 0).a) - vec2(0.0, 1.0), vec2(0.0));
}

// Light grid cell `t`'s light, a lit one's, as the compose pass made it.
fn composed(t: vec2<i32>) -> CellLight {
    let texel = textureLoad(light_values, t, 0);
    let look = unpack_light(texel.a);
    return CellLight(texel.rgb, look.x, look.z, true, look.y);
}

// The grid's light at a point of console cell `cell`, `frac` its position inside the cell. Walls
// take their own light flat; open cells interpolate between the centers of their cell and the
// nearest open neighbors (`grid_weights`). The depth in sight counts a cell remembered as half a
// cell past its side, so it comes to 0 there.
fn grid_light_at(cell: vec2<i32>, frac: vec2<f32>) -> CellLight {
    let t = cell + light_first();
    let flags = light_flags(t);
    if (flags & LIT) == 0u {
        return CellLight(vec3(0.0), 1.0, 1.0, false, 1.0);
    }
    if (flags & OPAQUE) != 0u {
        return composed(t);
    }
    var grid = grid_weights(t, frac);
    var sum = CellLight(vec3(0.0), 0.0, 0.0, true, -0.5 / RIM * grid.past);
    for (var k = 0; k < 4; k++) {
        let w = grid.weights[k];
        if w > 0.0 {
            let light = composed(grid.cells[k]);
            sum.rgb += light.rgb * w;
            sum.saturation += light.saturation * w;
            sum.gain += light.gain * w;
            sum.depth += light.depth * w;
        }
    }
    sum.depth /= 1.0 + grid.past;
    return sum;
}

// How overbright the light is, 0 at full light approaching 1.
fn knee(light: vec3<f32>) -> vec3<f32> {
    let over = max(light - 1.0, vec3(0.0));
    return over / (1.0 + over);
}

// The overbright glow of `shade`, in the light's hue.
fn glow(light: vec3<f32>) -> vec3<f32> {
    let peak = max(light.r, max(light.g, light.b));
    if peak <= 1.0 {
        return vec3(0.0);
    }
    return light / peak * (GLOW * knee(vec3(peak)).r);
}

// How bright a surface under `light` is relative to its base colour, per channel.
fn exposure(light: vec3<f32>, floor: f32) -> vec3<f32> {
    let dim = floor + (1.0 - floor) * max(light, vec3(0.0));
    let bright = 1.0 + OVERBRIGHT * knee(light);
    return select(dim, bright, light > vec3(1.0));
}

// A linear color under `light` (from `light_at`), with readability
// floor `floor` (`TERRAIN_FLOOR`, less while a spell effect darkens the view).
fn shade(color: vec3<f32>, light: CellLight, floor: f32) -> vec3<f32> {
    let lit = color * exposure(light.rgb, floor) + glow(light.rgb);
    return mix(vec3(dot(lit, LUMA)), lit, light.saturation) * light.gain;
}
