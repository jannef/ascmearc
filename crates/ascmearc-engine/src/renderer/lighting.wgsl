// Visual lighting of the map grid, joined before the console shader. Mirrors the client's
// `render/lighting.rs`: change both together.
//
// `light_values` holds each cell's light (red, green, blue: 1.0 = fully lit, more = overbright)
// and color saturation; `light_flags` marks cells that are lit (visible) and opaque (red) and holds
// their intensity gain (green, `gain_byte` in lighting.rs; light stability). Both cover the
// console with a margin of `MARGIN` cells. Consoles without light (the UI) get 1×1 textures, so
// every lookup misses and their cells are drawn as they are.
//
// Two modes (`Light` in `frontend/layers.rs`), a pipeline each, built from this one source with
// the pipeline constant `REAL_LIGHTS`: basic light is the grid alone; dynamic light adds the point
// sources of `light_sources` per pixel, each only in the lit cells its bit of `light_reach`'s red
// names, times the cell's share of them (its green, a byte a channel over 128), and only where
// its way to the pixel crosses no wall the player knows (`shadowed`: 2D shadows). Basic light
// binds those two but never reads them.

override REAL_LIGHTS: bool = false;

@group(1) @binding(9) var light_values: texture_2d<f32>;
@group(1) @binding(10) var light_flags: texture_2d<u32>;
@group(1) @binding(12) var<uniform> light_sources: LightSources;
@group(1) @binding(13) var light_reach: texture_2d<u32>;

// `PointLight` in `frontend/layers.rs`: `place` its position (cells of the light grid), `R²`,
// and 1 for a soft falloff; `color` its red, green, blue, and fourth (UV) channel.
struct PointLight {
    place: vec4<f32>,
    color: vec4<f32>,
}

// `LightSources`: how many lights there are, the fourth channel's colour, and the lights.
struct LightSources {
    count: u32,
    uv_tint: vec4<f32>,
    lights: array<PointLight, 32>,
}

const MARGIN: i32 = 1;
const LIT: u32 = 1u;
const OPAQUE: u32 = 2u;
const BLOCKS: u32 = 8u;
// A solid feature set in a wall (a wall torch): its background lit as the wall is (`IN_WALL` in
// lighting.rs).
const IN_WALL: u32 = 16u;
// The most cells a shadow's walk crosses (`MAX_STEPS` in light_sources.rs).
const MAX_STEPS: i32 = 64;
const TERRAIN_FLOOR: f32 = 0.12;
const OVERBRIGHT: f32 = 0.6;
const GLOW: f32 = 0.03;
const LUMA: vec3<f32> = vec3(0.2126, 0.7152, 0.0722);

// `CellLight` in lighting.rs.
struct CellLight {
    rgb: vec3<f32>,
    saturation: f32,
    gain: f32,
    // False where the cell is not lit: draw it as it is.
    lit: bool,
}

fn flags_at(t: vec2<i32>) -> vec2<u32> {
    let size = vec2<i32>(textureDimensions(light_flags));
    if any(t < vec2(0)) || any(t >= size) {
        return vec2(0u);
    }
    return textureLoad(light_flags, t, 0).rg;
}

fn is_open(t: vec2<i32>) -> bool {
    return (flags_at(t).r & (LIT | OPAQUE)) == LIT;
}

// A cell's intensity gain from light stability (`gain_byte` in lighting.rs).
fn gain_at(t: vec2<i32>) -> f32 {
    return 1.0 + (f32(flags_at(t).g) - 128.0) / 256.0;
}

// The light at a point of console cell `cell`, `frac` its position inside the cell (0 to 1 on
// each axis): the grid's (`grid_light_at`), and with dynamic light the point sources'
// (`sources_at`) on the open cells.
fn light_at(cell: vec2<i32>, frac: vec2<f32>) -> CellLight {
    var light = grid_light_at(cell, frac);
    if REAL_LIGHTS && light.lit {
        light.rgb += sources_at(cell + vec2(MARGIN), frac);
    }
    return light;
}

// The point sources' light at `frac` in light grid cell `t`, a lit one. Each light's falloff
// (`PointLight::falloff`) times its colour, weighed by the cells about the point as the grid's
// light is (`grid_light_at`): each open one's weight times its share (per channel) where its
// reach has the light's bit. So at an open cell's centre it is that cell's alone, and between cells a light
// one reaches and the next does not it fades as basic light does. None on walls, which take
// their light flat from the grid. `VisualLight::sample` in lighting.rs (the plain light).
fn sources_at(t: vec2<i32>, frac: vec2<f32>) -> vec3<f32> {
    if (flags_at(t).r & OPAQUE) != 0u {
        return vec3(0.0);
    }
    // The cells and their weights, as `grid_light_at` has them.
    let f = frac - vec2(0.5);
    let step = select(vec2(1), vec2(-1), f < vec2(0.0));
    let a = abs(f);
    let cells = array(t, t + vec2(step.x, 0), t + vec2(0, step.y), t + step);
    let open_x = is_open(cells[1]);
    let open_y = is_open(cells[2]);
    let open_d = (open_x || open_y) && is_open(cells[3]);
    var weights = array(
        (1.0 - a.x) * (1.0 - a.y),
        select(0.0, a.x * (1.0 - a.y), open_x),
        select(0.0, (1.0 - a.x) * a.y, open_y),
        select(0.0, a.x * a.y, open_d),
    );
    let total = weights[0] + weights[1] + weights[2] + weights[3];
    var reach = array(0u, 0u, 0u, 0u);
    var shares = array(vec4(0.0), vec4(0.0), vec4(0.0), vec4(0.0));
    for (var k = 0; k < 4; k++) {
        if weights[k] > 0.0 {
            let texel = textureLoad(light_reach, cells[k], 0).rg;
            reach[k] = texel.x;
            shares[k] = unpack4x8unorm(texel.y) * (255.0 / 128.0) * (weights[k] / total);
        }
    }
    let p = vec2<f32>(t) + frac;
    var sum = vec4(0.0);
    let count = min(light_sources.count, 32u);
    for (var i = 0u; i < count; i++) {
        let bit = 1u << i;
        var weight = vec4(0.0);
        var reached = false;
        for (var k = 0; k < 4; k++) {
            if (reach[k] & bit) != 0u {
                weight += shares[k];
                reached = true;
            }
        }
        if !reached {
            continue;
        }
        let light = light_sources.lights[i];
        if shadowed(light.place.xy, p) {
            continue;
        }
        let d = p - light.place.xy;
        let r2 = light.place.z;
        var share = max(r2 - dot(d, d), 0.0) / max(r2, 1e-6);
        if light.place.w > 0.0 {
            share *= share;
        }
        sum += light.color * share * weight;
    }
    return sum.rgb + light_sources.uv_tint.rgb * sum.a;
}

// Whether a cell stops light: a wall the player knows (`BLOCKS`).
fn blocks(t: vec2<i32>) -> bool {
    return (flags_at(t).r & BLOCKS) != 0u;
}

// Whether the way from a light at `start` to `stop` (cells of the light grid) is stopped by a cell
// that blocks, past the light's own cell and before `stop`'s: the cells the segment crosses, in
// order. A light in a wall shines from its face: the walls the way leaves first stop nothing.
// Through a corner exactly, the cells beside it stop nothing. `shadowed` in light_sources.rs.
fn shadowed(start: vec2<f32>, stop: vec2<f32>) -> bool {
    let d = stop - start;
    var cell = vec2<i32>(floor(start));
    let end = vec2<i32>(floor(stop));
    let step = vec2<i32>(sign(d));
    let edge = select(floor(start), floor(start) + 1.0, d > vec2(0.0));
    let none = d == vec2(0.0);
    var t = select((edge - start) / d, vec2(1e30), none);
    let delta = select(1.0 / abs(d), vec2(1e30), none);
    var leaving = blocks(cell);
    for (var i = 0; i < MAX_STEPS; i++) {
        if all(cell == end) {
            return false;
        }
        if abs(t.x - t.y) < 1e-5 {
            cell += step;
            t += delta;
        } else if t.x < t.y {
            cell.x += step.x;
            t.x += delta.x;
        } else {
            cell.y += step.y;
            t.y += delta.y;
        }
        if all(cell == end) {
            return false;
        }
        if !blocks(cell) {
            leaving = false;
        } else if !leaving {
            return true;
        }
    }
    return false;
}

// How much brighter the grid's light is on each side of console cell `cell` than on the cell,
// for shape light (`shape_gain` in `shape.wgsl`): left, right, up, and down, each the
// neighbour's brightness (luma) above the cell's own (never below 0; a side that is not lit
// counts as the cell itself), halved, over the cell's own, over `full` (the share at which a
// side lights its half fully), at most 1. Zero on a cell that is not lit, or where the light is
// even. With `open_only` (a wall's in dynamic light, `is_wall`; basic light lights walls with
// `wall_light` instead), a side whose neighbour is solid (`BLOCKS`: a wall the player knows)
// counts as the cell itself too: a wall is lit only on its faces to open space, so along a wall
// row nothing changes from tile to tile. One value a cell, so a glyph is
// lit by one set whole; the free glyphs (objects) take it between cells (`light_sides_at`).
fn light_sides(cell: vec2<i32>, full: f32, open_only: bool) -> vec4<f32> {
    let t = cell + vec2(MARGIN);
    if (flags_at(t).r & LIT) == 0u {
        return vec4(0.0);
    }
    let own = lean_luma(t, 0.0, false);
    let around = vec4(
        lean_luma(t - vec2(1, 0), own, open_only),
        lean_luma(t + vec2(1, 0), own, open_only),
        lean_luma(t - vec2(0, 1), own, open_only),
        lean_luma(t + vec2(0, 1), own, open_only),
    );
    let scale = 0.5 / max(own, 1e-4) / max(full, 1e-6);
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
// (`OPAQUE` and `BLOCKS`: terrain that stops light, a wall, a closed door, a tree), for shape
// light. The title's and the death scene's dark cells (`VisualLight::show`'s walls) are opaque
// but block nothing, so they are none.
fn is_wall(cell: vec2<i32>) -> bool {
    let wall = LIT | OPAQUE | BLOCKS;
    return (flags_at(cell + vec2(MARGIN)).r & wall) == wall;
}

// Whether console cell `cell` is a solid feature set in a wall the player knows (`IN_WALL`: a
// wall torch), whose background is lit as that wall is (`wall_light`) though its glyph is an
// object's.
fn in_wall(cell: vec2<i32>) -> bool {
    return is_wall(cell) && (flags_at(cell + vec2(MARGIN)).r & IN_WALL) != 0u;
}

// Basic light's walls (#2293): the light at a point of wall cell `cell` (`is_wall`), `frac` its
// place in the cell (0 to 1 on each axis). A wall is lit by the open cells beside it, each on its
// own face: a face toward a lit open neighbour (`is_open`) takes that neighbour's light, colour
// and all, as the neighbour has it at the shared edge right there (`grid_light_at`: read between
// the cells along the edge, so a row's band is continuous from tile to tile and with the floor
// beside it). Into the cell it falls off by `wall_face` with the distance from the face. Its body
// (where no face reaches, and the faces toward walls, the unknown, and what is out of sight)
// takes none, so it is drawn at the readability floor (`TERRAIN_FLOOR`), about as dim as a
// remembered wall. A wall with no open side beside a diagonal open cell (a room's inner corner)
// takes that cell's light at their shared corner, falling off along both axes, so the bands of
// the two walls beside it meet without a step. The faces join softly: their weights as a union
// (`1 - (1 - a)(1 - b)`), their light weighed by them. So a wall between a bright hall and a dark
// corridor shows the hall's light on the hall's side only, and nothing of it on the other.
fn wall_light(cell: vec2<i32>, frac: vec2<f32>, band: f32, fall: f32) -> vec3<f32> {
    let t = cell + vec2(MARGIN);
    let f = clamp(frac, vec2(0.0), vec2(1.0));
    // Left, right, up, down: whether that side is open, and its face's weight here.
    let open = vec4<bool>(
        is_open(t - vec2(1, 0)),
        is_open(t + vec2(1, 0)),
        is_open(t - vec2(0, 1)),
        is_open(t + vec2(0, 1)),
    );
    let w = wall_face(vec4(f.x, 1.0 - f.x, f.y, 1.0 - f.y), band, fall);
    let faces = select(vec4(0.0), w, open);
    var sum = vec4(0.0);
    var dark = 1.0;
    sum += face_light(cell, vec2(-1, 0), vec2(1.0, f.y), faces.x);
    sum += face_light(cell, vec2(1, 0), vec2(0.0, f.y), faces.y);
    sum += face_light(cell, vec2(0, -1), vec2(f.x, 1.0), faces.z);
    sum += face_light(cell, vec2(0, 1), vec2(f.x, 0.0), faces.w);
    dark *= (1.0 - faces.x) * (1.0 - faces.y) * (1.0 - faces.z) * (1.0 - faces.w);
    // The inner corners: a diagonal open cell where neither side beside it is.
    for (var k = 0; k < 4; k++) {
        let right = (k & 1) == 1;
        let down = (k & 2) == 2;
        let side_x = select(open.x, open.y, right);
        let side_y = select(open.z, open.w, down);
        let d = vec2(select(-1, 1, right), select(-1, 1, down));
        let weight = select(w.x, w.y, right) * select(w.z, w.w, down);
        if !side_x && !side_y && weight > 0.0 && is_open(t + d) {
            let at = vec2(select(1.0, 0.0, right), select(1.0, 0.0, down));
            sum += face_light(cell, d, at, weight);
            dark *= 1.0 - weight;
        }
    }
    if sum.w <= 0.0 {
        return vec3(0.0);
    }
    return sum.rgb / sum.w * (1.0 - dark);
}

// How much a wall's face lights a point `near` cells from it (each of four at once): all of it
// over a `band` of cells at the face, then an eased drop (smoothstep: flat where it starts and
// where it ends, so no kink shows) over `fall` cells to none.
fn wall_face(near: vec4<f32>, band: f32, fall: f32) -> vec4<f32> {
    return vec4(1.0) - smoothstep(vec4(band), vec4(band + max(fall, 1e-3)), near);
}

// One face of a wall: the light of its open neighbour at `d` (console cells from the wall) where
// the face is, `at` in that neighbour's cell, times `weight`, and the weight; nothing at weight 0.
fn face_light(cell: vec2<i32>, d: vec2<i32>, at: vec2<f32>, weight: f32) -> vec4<f32> {
    if weight <= 0.0 {
        return vec4(0.0);
    }
    return vec4(grid_light_at(cell + d, at).rgb * weight, weight);
}

// The brightness (luma) of light grid cell `t`'s light, or `none` where it is not lit, or with
// `open_only` where it is solid.
fn lean_luma(t: vec2<i32>, none: f32, open_only: bool) -> f32 {
    let flags = flags_at(t).r;
    if (flags & LIT) == 0u || (open_only && (flags & BLOCKS) != 0u) {
        return none;
    }
    return dot(textureLoad(light_values, t, 0).rgb, LUMA);
}

// The grid's light at a point of console cell `cell`, `frac` its position inside the cell. Walls
// take their own light flat; open cells interpolate bilinearly between the centers of their cell
// and the three nearest neighbors, leaving out neighbors that are not open (and the diagonal
// unless an orthogonal neighbor next to it is open): `interpolation_weights` and
// `VisualLight::sample` in lighting.rs.
fn grid_light_at(cell: vec2<i32>, frac: vec2<f32>) -> CellLight {
    let t = cell + vec2(MARGIN);
    let flags = flags_at(t).r;
    if (flags & LIT) == 0u {
        return CellLight(vec3(0.0), 1.0, 1.0, false);
    }
    let own = textureLoad(light_values, t, 0);
    if (flags & OPAQUE) != 0u {
        return CellLight(own.rgb, own.a, gain_at(t), true);
    }
    let f = frac - vec2(0.5);
    let step = select(vec2(1), vec2(-1), f < vec2(0.0));
    let a = abs(f);
    let dx = vec2(step.x, 0);
    let dy = vec2(0, step.y);
    let open_x = is_open(t + dx);
    let open_y = is_open(t + dy);
    let open_d = (open_x || open_y) && is_open(t + step);
    var total = (1.0 - a.x) * (1.0 - a.y);
    var sum = own * total;
    var gain = gain_at(t) * total;
    if open_x {
        let w = a.x * (1.0 - a.y);
        sum += textureLoad(light_values, t + dx, 0) * w;
        gain += gain_at(t + dx) * w;
        total += w;
    }
    if open_y {
        let w = (1.0 - a.x) * a.y;
        sum += textureLoad(light_values, t + dy, 0) * w;
        gain += gain_at(t + dy) * w;
        total += w;
    }
    if open_d {
        let w = a.x * a.y;
        sum += textureLoad(light_values, t + step, 0) * w;
        gain += gain_at(t + step) * w;
        total += w;
    }
    sum /= total;
    return CellLight(sum.rgb, sum.a, gain / total, true);
}

// `knee` in lighting.rs: how overbright the light is, 0 at full light approaching 1.
fn knee(light: vec3<f32>) -> vec3<f32> {
    let over = max(light - 1.0, vec3(0.0));
    return over / (1.0 + over);
}

// The overbright glow of `shade` in lighting.rs, in the light's hue.
fn glow(light: vec3<f32>) -> vec3<f32> {
    let peak = max(light.r, max(light.g, light.b));
    if peak <= 1.0 {
        return vec3(0.0);
    }
    return light / peak * (GLOW * knee(vec3(peak)).r);
}

// `exposure` in lighting.rs, per channel.
fn exposure(light: vec3<f32>, floor: f32) -> vec3<f32> {
    let dim = floor + (1.0 - floor) * max(light, vec3(0.0));
    let bright = 1.0 + OVERBRIGHT * knee(light);
    return select(dim, bright, light > vec3(1.0));
}

// `shade` in lighting.rs: a linear color under `light` (from `light_at`), with readability
// floor `floor` (`TERRAIN_FLOOR`, less while a spell effect darkens the view).
fn shade(color: vec3<f32>, light: CellLight, floor: f32) -> vec3<f32> {
    let lit = color * exposure(light.rgb, floor) + glow(light.rgb);
    return mix(vec3(dot(lit, LUMA)), lit, light.saturation) * light.gain;
}
