// The shadows the sky's light casts from the glyphs (#3600), read by the map console (its
// ground and the grid's ink) and the free glyphs (a creature standing in one). A part joined
// with either: it names their `params` (`cell_size`, `supersample`, `atlas_columns`,
// `sdf_cell`), `smooth_atlas`, `smooth_sampler`, `solid_cells`, the map console's `glyphs`,
// and `sky_light` (`shape.wgsl`).

// The atlas's slots filled to their ink's convex hull (`Atlas::hull`), laid out as `sdf`.
@group(1) @binding(21) var hull_atlas: texture_2d<f32>;

// What the glyph the grid draws on a cell of the solid cells casts (`Solid::casts`): how tall it
// stands for the sky's shadows, in quarter cells (0 none), its hull's, and a drop shadow.
const CAST_HEIGHT: u32 = 63u;
const CAST_HULL: u32 = 64u;
const CAST_DROP: u32 = 128u;
// A creature's height for the sky's shadows, in cells.
const CREATURE_HEIGHT: f32 = 1.0;
// Where a glyph stands in its cell, down from its top: the foot its sky's shadow starts from.
const FOOT: f32 = 0.8;
// The tallest caster, in cells (the tallest terrain's height), which bounds a shadow's reach.
const TALLEST: f32 = 3.0;
// The sky's diffuse light on open ground against the direct beam's (`compose_light.wgsl`).
const CAST_DIFFUSE: f32 = 0.1;

// Something on the map that casts shadows: its glyph's atlas slot, where that glyph is drawn
// (its cell's top left corner, in cells of the solid cells), whether its hull casts, its height
// for the sky's shadows in cells (0 none), and whether it casts a drop shadow.
struct Caster {
    slot: u32,
    at: vec2<f32>,
    hull: bool,
    height: f32,
    drop: bool,
}

// The casters on cell `c` of the solid cells: the glyph the grid draws there, if it casts, and
// the creature drawn there (`creature_byte`: a nibble each way from its cell's middle, x low).
fn casters_at(c: vec2<i32>) -> array<Caster, 2> {
    let none = Caster(0u, vec2(0.0), false, 0.0, false);
    var out = array(none, none);
    if any(c < vec2(0)) || any(c >= vec2<i32>(textureDimensions(solid_cells))) {
        return out;
    }
    let texel = textureLoad(solid_cells, c, 0);
    let casts = texel.g >> 8u;
    let grid = c - vec2(i32(SOLID_MARGIN));
    if casts != 0u && all(grid >= vec2(0)) && all(grid < vec2<i32>(textureDimensions(glyphs))) {
        let g = textureLoad(glyphs, grid, 0);
        let height = f32(casts & CAST_HEIGHT) / 4.0;
        let hull = (casts & CAST_HULL) != 0u;
        // What stands in a wall (a wall torch) drops no shadow.
        let drop = (casts & CAST_DROP) != 0u && texel.r == 0u;
        out[0] = Caster(g.r | (g.g << 8u), vec2<f32>(c), hull, height, drop);
    }
    if texel.a != 0u {
        let shift = (vec2<f32>(vec2(texel.a & 15u, texel.a >> 4u)) - 8.0) / 16.0;
        out[1] = Caster(texel.b, vec2<f32>(c) + shift, false, CREATURE_HEIGHT, true);
    }
    return out;
}

// The ink of glyph `index` at `local` (0 to 1 across its cell), read between the smooth atlas's
// texels, or its hull's, read between the hulls' (laid out as the distance field).
fn ink_at(index: u32, local: vec2<f32>, hull: bool) -> f32 {
    if any(local < vec2(0.0)) || any(local >= vec2(1.0)) {
        return 0.0;
    }
    let slot = vec2<f32>(vec2(index % params.atlas_columns, index / params.atlas_columns));
    if hull {
        let p = clamp(local * params.sdf_cell, vec2(0.5), params.sdf_cell - vec2(0.5));
        let uv = (slot * params.sdf_cell + p) / vec2<f32>(textureDimensions(hull_atlas));
        return textureSampleLevel(hull_atlas, smooth_sampler, uv, 0.0).r;
    }
    let ss = params.cell_size * f32(params.supersample);
    let p = clamp(local * ss, vec2(0.5), ss - vec2(0.5));
    let uv = (slot * ss + p) / vec2<f32>(textureDimensions(smooth_atlas));
    return textureSampleLevel(smooth_atlas, smooth_sampler, uv, 0.0).r;
}

// How much of the sky's light the casters about point `at` of the grid (in cells) hide, 0 to
// 1: all of them, and all but those on cell `skip` of the solid cells (a thing's own ink is not
// in its own shadow). Each stands upright at its glyph's foot, and its glyph's ink (or hull) is
// cast away from the sun or the moon, `height` times the shadow a cell-tall caster casts
// (`light_table.shadow.zw`), as wide as its cell across. Walls cast none here: theirs are the
// game's, whole cells (`compose_light.wgsl`).
fn cast_at(at_grid: vec2<f32>, skip: vec2<i32>) -> vec2<f32> {
    let shadow = light_table.shadow.zw;
    let length = length(shadow);
    // Off with the creatures' shadows (`Settings::creature_shadows`).
    if light_table.casters == 0u || length < 1e-3 {
        return vec2(0.0);
    }
    let at = at_grid + SOLID_MARGIN;
    let way = shadow / length;
    let side = vec2(-way.y, way.x);
    var hidden = vec2(0.0);
    // A foot whose shadow reaches `at` lies within half a cell, along and across, of a point a
    // whole number of cells back toward the sky: so among the four cells nearest that point.
    let steps = i32(ceil(length * TALLEST)) + 1;
    for (var k = 0; k <= steps; k++) {
        let q = vec2<i32>(floor(at - way * f32(k) - vec2(0.5, FOOT)));
        for (var n = 0; n < 4; n++) {
            let cell = q + vec2(n & 1, n >> 1);
            let casters = casters_at(cell);
            for (var m = 0; m < 2; m++) {
                let c = casters[m];
                if c.height <= 0.0 {
                    continue;
                }
                // From its foot: up its glyph (t, 0 to 1 at the cell's top) and across it.
                let r = at - (c.at + vec2(0.5, FOOT));
                let t = dot(r, way) / (length * c.height);
                if t >= 0.0 && t <= 1.0 {
                    let local = vec2(0.5 + dot(r, side), FOOT * (1.0 - t));
                    let ink = ink_at(c.slot, local, c.hull);
                    hidden.x = max(hidden.x, ink);
                    if any(cell != skip) {
                        hidden.y = max(hidden.y, ink);
                    }
                }
            }
        }
    }
    // The light a shadow keeps against the beam by the sun's height (`sky_shaded`).
    let sine = 1.0 / sqrt(1.0 + length * length);
    return hidden * sine / (sine + CAST_DIFFUSE);
}

// What of `light`, the light at point `at` of the grid (in cells), the casters' shadows leave:
// all of them, and all but those on its own cell when `own` (`cast_at`). Only the sky's share
// of the light on its cell is taken (`sky_light`; none where the game shades it whole); none on
// a solid cell.
fn sky_kept(at: vec2<f32>, light: vec3<f32>, own: bool) -> vec2<f32> {
    let cell = vec2<i32>(floor(at));
    let solid = cell + vec2(i32(SOLID_MARGIN));
    let t = cell + vec2(MARGIN);
    let size = vec2<i32>(textureDimensions(sky_light));
    if any(t < vec2(0)) || any(t >= size) || textureLoad(solid_cells, solid, 0).r != 0u {
        return vec2(1.0);
    }
    let sky = textureLoad(sky_light, t, 0);
    let share = dot(sky.rgb, LUMA) * (1.0 - sky.a) / max(dot(light, LUMA), 1e-4);
    if share <= 0.0 {
        return vec2(1.0);
    }
    return 1.0 - cast_at(at, select(vec2(-1), solid, own)) * min(share, 1.0);
}
