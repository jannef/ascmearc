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

// How much dynamic light leans on a glyph's stroke: the side facing a light takes up to this
// much more of it, the far side as much less (`lit_at`).
const NORMAL_GAIN: f32 = 0.5;

// The light at a point of console cell `cell`, `frac` its position inside the cell (0 to 1 on
// each axis): the grid's (`grid_light_at`), and with dynamic light the point sources'
// (`sources_at`) on the open cells.
fn light_at(cell: vec2<i32>, frac: vec2<f32>) -> CellLight {
    return lit_at(cell, frac, vec2(0.0), vec2(1.0)).plain;
}

// `light_at`'s light (`plain`), and the light on a glyph's stroke there (`facing`), whose
// outward normal is `normal` (unit, in pixels; zero off the ink): with dynamic light, each point
// source's light on it leans by `NORMAL_GAIN` times how squarely the stroke faces the light, so
// the side of a stroke toward a light is brighter and the far side darker (glyph normals). On a
// wall, whose light is the grid's, it leans so toward the lights about it, weighed by what each
// gives there (`wall_lean`). `cell_size` turns cells into pixels, for the directions. In basic
// light the two are the same.
struct Lit {
    plain: CellLight,
    facing: CellLight,
}

fn lit_at(cell: vec2<i32>, frac: vec2<f32>, normal: vec2<f32>, cell_size: vec2<f32>) -> Lit {
    var plain = grid_light_at(cell, frac);
    var facing = plain;
    if REAL_LIGHTS && plain.lit {
        let t = cell + vec2(MARGIN);
        if (flags_at(t).r & OPAQUE) != 0u {
            let lean = dot(normal, wall_lean(t, frac, cell_size));
            facing.rgb = plain.rgb * (1.0 + NORMAL_GAIN * lean);
        } else {
            let sources = sources_at(t, frac, normal, cell_size);
            plain.rgb += sources.plain;
            facing.rgb += sources.facing;
        }
    }
    return Lit(plain, facing);
}

// The unit direction (pixels) from `p` to a light at `at`, both in cells; zero at the light.
fn toward(p: vec2<f32>, at: vec2<f32>, cell_size: vec2<f32>) -> vec2<f32> {
    let d = (at - p) * cell_size;
    let size = length(d);
    return select(vec2(0.0), d / size, size > 1e-4);
}

// The direction a wall's light comes from at `frac` in light grid cell `t`: the point sources'
// directions, each weighed by its falloff there times its brightness, where its way is clear
// (`walk`) and the game lights the wall's face from that light (`lights_face`); at most 1 long
// (all from one side), zero with none about.
fn wall_lean(t: vec2<i32>, frac: vec2<f32>, cell_size: vec2<f32>) -> vec2<f32> {
    let p = vec2<f32>(t) + frac;
    var lean = vec2(0.0);
    var total = 0.0;
    let count = min(light_sources.count, 32u);
    for (var i = 0u; i < count; i++) {
        let light = light_sources.lights[i];
        let d = p - light.place.xy;
        let r2 = light.place.z;
        let weight = max(r2 - dot(d, d), 0.0) / max(r2, 1e-6) * dot(light.color.rgb, LUMA);
        if weight <= 0.0 {
            continue;
        }
        let way = walk(light.place.xy, p);
        if way.blocked || !lights_face(way.before, vec2<i32>(floor(light.place.xy)), i) {
            continue;
        }
        lean += toward(p, light.place.xy, cell_size) * weight;
        total += weight;
    }
    return select(vec2(0.0), lean / total, total > 0.0);
}

// Whether light `i`, in cell `home`, lights a wall's face toward `before`, the cell its way
// crosses just before the wall: an open cell its reach names (the game's light on that side; a
// wall lit only from the other side never leans toward a light behind it), or the light's own
// cell when that is a wall (a light set in this wall or the next, shining from its face).
fn lights_face(before: vec2<i32>, home: vec2<i32>, i: u32) -> bool {
    if is_open(before) {
        return (textureLoad(light_reach, before, 0).r & (1u << i)) != 0u;
    }
    return all(before == home) && (flags_at(before).r & OPAQUE) != 0u;
}

// The point sources' light at a point (`sources_at`): as it falls on the ground, and on a
// glyph's stroke (`lit_at`).
struct SourcesLight {
    plain: vec3<f32>,
    facing: vec3<f32>,
}

// The point sources' light at `frac` in light grid cell `t`, a lit one. Each light's falloff
// (`PointLight::falloff`) times its colour, weighed by the cells about the point as the grid's
// light is (`grid_light_at`): each open one's weight times its share (per channel) where its
// reach has the light's bit. So at an open cell's centre it is that cell's alone, and between cells a light
// one reaches and the next does not it fades as basic light does. None on walls, which take
// their light flat from the grid. `VisualLight::sample` in lighting.rs (the plain light).
fn sources_at(
    t: vec2<i32>,
    frac: vec2<f32>,
    normal: vec2<f32>,
    cell_size: vec2<f32>,
) -> SourcesLight {
    if (flags_at(t).r & OPAQUE) != 0u {
        return SourcesLight(vec3(0.0), vec3(0.0));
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
    var facing = vec4(0.0);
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
        let part = light.color * share * weight;
        sum += part;
        let lean = dot(normal, toward(p, light.place.xy, cell_size));
        facing += part * (1.0 + NORMAL_GAIN * lean);
    }
    let uv = light_sources.uv_tint.rgb;
    return SourcesLight(sum.rgb + uv * sum.a, facing.rgb + uv * facing.a);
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
    return walk(start, stop).blocked;
}

// `shadowed`'s walk: whether the way is stopped, and the last cell it crosses before `stop`'s
// (the light's own when it crosses none).
struct Way {
    blocked: bool,
    before: vec2<i32>,
}

fn walk(start: vec2<f32>, stop: vec2<f32>) -> Way {
    let d = stop - start;
    var cell = vec2<i32>(floor(start));
    let end = vec2<i32>(floor(stop));
    let step = vec2<i32>(sign(d));
    let edge = select(floor(start), floor(start) + 1.0, d > vec2(0.0));
    let none = d == vec2(0.0);
    var t = select((edge - start) / d, vec2(1e30), none);
    let delta = select(1.0 / abs(d), vec2(1e30), none);
    var leaving = blocks(cell);
    var before = cell;
    for (var i = 0; i < MAX_STEPS; i++) {
        if all(cell == end) {
            return Way(false, before);
        }
        before = cell;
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
            return Way(false, before);
        }
        if !blocks(cell) {
            leaving = false;
        } else if !leaving {
            return Way(true, before);
        }
    }
    return Way(false, before);
}

// The way the grid's light falls across console cell `cell`, for shape light (`shape_gain` in
// `shape.wgsl`): toward where it is brighter, in pixels' directions (`cell_size` a cell), a unit
// direction times how strongly, at most 1: the difference of the cells on either side (a side
// that is not lit counts as the cell itself) over the cell's own brightness, over `full`, the
// share at which it leans fully. Zero on a cell that is not lit, or where the light is even. One value a cell, so a glyph is lit by one lean
// whole; `frontend::light_lean` mirrors it for the free glyphs, which take it between cells.
fn light_lean(cell: vec2<i32>, cell_size: vec2<f32>, full: f32) -> vec2<f32> {
    let t = cell + vec2(MARGIN);
    if (flags_at(t).r & LIT) == 0u {
        return vec2(0.0);
    }
    let own = lean_luma(t, 0.0);
    let g = 0.5 * vec2(
        lean_luma(t + vec2(1, 0), own) - lean_luma(t - vec2(1, 0), own),
        lean_luma(t + vec2(0, 1), own) - lean_luma(t - vec2(0, 1), own),
    );
    let d = g / cell_size;
    let size = length(d);
    if size <= 0.0 {
        return vec2(0.0);
    }
    return d / size * min(length(g) / max(own, 1e-4) / max(full, 1e-6), 1.0);
}

// The brightness (luma) of light grid cell `t`'s light, or `none` where it is not lit.
fn lean_luma(t: vec2<i32>, none: f32) -> f32 {
    if (flags_at(t).r & LIT) == 0u {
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
