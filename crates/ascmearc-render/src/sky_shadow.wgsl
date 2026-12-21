// The sky's shadows of the glyphs (`sky_shadows.rs`). A glyph's ink is its footprint on
// the ground, stood straight up as tall as the thing is; its shadow is that footprint swept
// along the ground away from the sun or the moon, `height` times the cot of the body's elevation
// long: as long as a box that tall casts.
//
// Two passes. `profile` bakes, for each atlas slot, the footprint as strips along the sun's way
// on the ground (`STRIPS` across it): where each strip's ink starts and ends along the way, in
// red and green; only when the sun's way turns past a step (`sky_shadows.rs`) or the atlas
// changes. Then a flat quad a caster on the map (`shadow_vertex`, an instance a cell of the
// solid cells, its grid's glyph: a fixture, a tree; no creature, no item) covers its shadow, and
// its pixels (`shadow_fragment`) read their strip's start and end once each across the
// penumbra, and write the light they keep into the shadow buffer, the least of all casters' (a
// min blend): a share of each channel of the light in red, green, and blue (the sun's light
// taken, the sky's left: a shadow is bluer than the light about it), none on the caster's own
// ink, which the console and the free glyphs scale the light by before they shade with it, as
// the compose pass shades a cell the game shades whole. A drop shadow's
// quad (`drop_vertex`) writes what the floor keeps under it into alpha, which the console takes
// off the ground after the light.

// The strips across the sun's way a slot's footprint is cut into.
const STRIPS: u32 = 32u;
// Steps along a strip, and reads across it a step, that find its ink's ends.
const ALONG: i32 = 64;
const ACROSS: i32 = 3;
// A strip's ends while it holds no ink.
const NO_INK: vec2<f32> = vec2(9.0, -9.0);
// A coverage that is ink.
const INK: f32 = 0.25;

struct ProfileParams {
    // The shadow's way on the ground (a unit vector, cells: x east, y south).
    way: vec2<f32>,
    // The supersampled atlas's slot, in its texels.
    slot_size: vec2<f32>,
    atlas_columns: u32,
    slots: u32,
}

@group(1) @binding(0) var<uniform> profile_params: ProfileParams;
@group(1) @binding(1) var smooth_atlas: texture_2d<f32>;
@group(1) @binding(2) var smooth_sampler: sampler;

// A cell's square (0 to 1 each way), along `way` and across it (`side`): the least and the most.
fn square_span(axis: vec2<f32>) -> vec2<f32> {
    let lo = min(0.0, axis.x) + min(0.0, axis.y);
    let hi = max(0.0, axis.x) + max(0.0, axis.y);
    return vec2(lo, hi);
}

// The way across the shadow, a quarter turn from `way`.
fn side_of(way: vec2<f32>) -> vec2<f32> {
    return vec2(-way.y, way.x);
}

@fragment
fn profile(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let strip = u32(position.x);
    let slot = u32(position.y);
    if slot >= profile_params.slots {
        return vec4(NO_INK, 0.0, 0.0);
    }
    let way = profile_params.way;
    let side = side_of(way);
    let across = square_span(side);
    let along = square_span(way);
    let width = (across.y - across.x) / f32(STRIPS);
    let corner = vec2<f32>(vec2(slot % profile_params.atlas_columns, slot / profile_params.atlas_columns));
    let atlas = vec2<f32>(textureDimensions(smooth_atlas));
    var ink = NO_INK;
    for (var k = 0; k < ALONG; k++) {
        let a = mix(along.x, along.y, (f32(k) + 0.5) / f32(ALONG));
        for (var c = 0; c < ACROSS; c++) {
            let u = across.x + width * (f32(strip) + (f32(c) + 0.5) / f32(ACROSS));
            let p = way * a + side * u;
            if any(p < vec2(0.0)) || any(p >= vec2(1.0)) {
                continue;
            }
            // Half a texel inside the slot, so the filter never reads a neighbour's ink.
            let q = clamp(p * profile_params.slot_size, vec2(0.5), profile_params.slot_size - vec2(0.5));
            let uv = (corner * profile_params.slot_size + q) / atlas;
            if textureSampleLevel(smooth_atlas, smooth_sampler, uv, 0.0).r >= INK {
                ink = vec2(min(ink.x, a), max(ink.y, a));
            }
        }
    }
    return vec4(ink, 0.0, 0.0);
}

// What a cell of the solid cells casts (`Solid::casts`): its height in quarter cells, the group
// whose shadows it joins (0 for none: a plant's, a fence's run), and a drop shadow.
const SHADOW_HEIGHT: u32 = 31u;
const SHADOW_JOIN: u32 = 96u;
const SHADOW_DROP: u32 = 128u;
// The cells the solid cells reach past the grid on each side (`SOLID_MARGIN`).
const SHADOW_MARGIN: i32 = 2;
// The light grid's margin (`lighting.wgsl`'s `MARGIN`).
const LIGHT_MARGIN: i32 = 1;
// The softness of a standing thing's ink's edge, which a lower shadow leaves, in the field's
// levels.
const INK_SOFT: f32 = 0.05;
// How far below the shadow's top, in cells of height, a standing thing's top is fully shaded.
const TOP_SOFT: f32 = 0.25;
// Half the width a standing thing's ink reads its shadow over, in cells: its cell's.
const INK_WIDE: f32 = 0.5;
// The penumbra, in cells: `PENUMBRA` at the caster's middle, wider by `SPREAD` a cell along the
// shadow over the share of the sun's direct light the clouds let through (the more of the light
// the wide sky gives, the softer), at most `PENUMBRA_MOST`.
const PENUMBRA: f32 = 0.02;
const SPREAD: f32 = 0.05;
const PENUMBRA_MOST: f32 = 0.2;

struct ShadowParams {
    // The map console's cell (0, 0) top-left corner and its cell, in pixels of the target.
    origin: vec2<f32>,
    cell_size: vec2<f32>,
    // The way the profiles were baked for, and the shadow of a cell-tall caster along it, in
    // cells (0 for none: the sky down or overhead, or the shadows off).
    way: vec2<f32>,
    length: f32,
    // The drop shadows' depth (the share of the light the floor right under a thing loses; 0
    // off), the distance field's slot in its texels, and the atlas's columns.
    drop: f32,
    sdf_cell: vec2<f32>,
    atlas_columns: u32,
    // The share of the sun's direct light the clouds let through (1 clear).
    direct: f32,
    // The level position of the map console's cell (0, 0).
    level_origin: vec2<i32>,
}

@group(1) @binding(0) var<uniform> shadow_params: ShadowParams;
@group(1) @binding(1) var solid_cells: texture_2d<u32>;
@group(1) @binding(2) var glyphs: texture_2d<u32>;
@group(1) @binding(3) var profiles: texture_2d<f32>;
@group(1) @binding(4) var sky_taken: texture_2d<f32>;
@group(1) @binding(5) var light_values: texture_2d<f32>;
@group(1) @binding(6) var ink_field: texture_2d<f32>;
@group(1) @binding(7) var field_sampler: sampler;

struct ShadowOut {
    @builtin(position) position: vec4<f32>,
    // The point in the caster's frame: along its way and across it, in cells.
    @location(0) local: vec2<f32>,
    // The point on the grid, in cells.
    @location(1) grid: vec2<f32>,
    // Its glyph's slot.
    @location(2) @interpolate(flat) slot: u32,
    // How long its shadow is, in cells.
    @location(3) @interpolate(flat) long: f32,
    // Its first and last strips with ink on a side that joins, whether each side across the
    // shadow joins a caster beside it, and the way along the run there (`shade_at`).
    @location(4) @interpolate(flat) outer: vec2<i32>,
    @location(5) @interpolate(flat) joined: vec2<u32>,
    @location(6) @interpolate(flat) slope: vec2<f32>,
}

// The group whose shadows from the sky cell `s` of the solid cells joins (0 for none).
fn join_group(s: vec2<i32>) -> u32 {
    let size = vec2<i32>(textureDimensions(solid_cells));
    return select(0u, (textureLoad(solid_cells, s, 0).g >> 8u) & SHADOW_JOIN, all(s >= vec2(0)) && all(s < size));
}

// How tall what cell `s` of the solid cells casts stands for the sky's shadows, in cells: its
// height (`Solid::casts`) varied either way by up to its share in percent
// (`Solid::height_noise`) by the ground's fine noise at its cell's middle, as the console reads
// it, so no two trees of a stand cast alike.
fn cast_height(s: vec2<i32>) -> f32 {
    let texel = textureLoad(solid_cells, s, 0);
    let aspect = vec2(1.0, shadow_params.cell_size.y / shadow_params.cell_size.x);
    let middle = (vec2<f32>(s - vec2(SHADOW_MARGIN) + shadow_params.level_origin) + 0.5) * aspect;
    let n = 2.0 * smoothstep(0.3, 0.7, fine_noise(middle)) - 1.0;
    return f32((texel.g >> 8u) & SHADOW_HEIGHT) / 4.0 * (1.0 + f32(texel.a >> 8u) / 100.0 * n);
}

// The first and the last strip of slot `slot`'s profile that hold ink (all of them for none).
fn inked_strips(slot: u32) -> vec2<i32> {
    var outer = vec2(i32(STRIPS), -1);
    for (var i = 0; i < i32(STRIPS); i++) {
        let ends = textureLoad(profiles, vec2(i, i32(slot)), 0).xy;
        if ends.x <= ends.y {
            outer = vec2(min(outer.x, i), i);
        }
    }
    return select(outer, vec2(0, i32(STRIPS) - 1), outer.x > outer.y);
}

// A caster's quad: instance `c` is the grid's glyph on cell `c` of the solid cells; a corner of
// its shadow's rectangle in its frame, or nothing where it casts none.
@vertex
fn shadow_vertex(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) instance: u32,
) -> ShadowOut {
    var out: ShadowOut;
    out.position = vec4(0.0, 0.0, 0.0, 1.0);
    let size = vec2<i32>(textureDimensions(solid_cells));
    let c = vec2(i32(instance) % size.x, i32(instance) / size.x);
    if shadow_params.length <= 0.0 || c.y >= size.y {
        return out;
    }
    // The grid's glyph, on the grid alone (past it no glyph is known), or one out of sight the
    // grid does not draw, given in the cell's creature glyph where no creature is.
    let grid = c - vec2(SHADOW_MARGIN);
    let corner = vec2<f32>(grid);
    let texel = textureLoad(solid_cells, c, 0);
    let height = cast_height(c);
    let inside = all(grid >= vec2(0)) && all(grid < vec2<i32>(textureDimensions(glyphs)));
    if height <= 0.0 || !inside {
        return out;
    }
    let g = textureLoad(glyphs, grid, 0);
    out.slot = select(g.r | (g.g << 8u), texel.b, (texel.a & 255u) == 0u && texel.b != 0u);
    let way = shadow_params.way;
    let side = side_of(way);
    // A side of a shadow that joins does where any of its eight neighbours half a cell or more
    // across it that way joins its group too: abreast, or a step along (plants staggered side
    // by side), whatever the sun's way. The run goes on toward that neighbour `slope` cells along
    // the way a cell across (of several on one side, the one nearest abreast).
    out.joined = vec2(0u);
    var slope = vec2(9.0);
    let group = join_group(c);
    for (var k = 0; k < 9 && group != 0u; k++) {
        let d = vec2(k % 3, k / 3) - vec2(1);
        let t = dot(vec2<f32>(d), side);
        if abs(t) >= 0.5 && join_group(c + d) == group {
            let here = select(vec2(true, false), vec2(false, true), t > 0.0);
            out.joined = max(out.joined, vec2<u32>(here));
            let s = vec2(dot(vec2<f32>(d), way) / t);
            slope = select(slope, s, here & (abs(s) < abs(slope)));
        }
    }
    out.slope = select(vec2(0.0), slope, out.joined != vec2(0u));
    out.outer = vec2(0, i32(STRIPS) - 1);
    if any(out.joined != vec2(0u)) {
        out.outer = select(out.outer, inked_strips(out.slot), out.joined != vec2(0u));
    }
    let long = shadow_params.length * height;
    let along = square_span(way);
    let across = square_span(side);
    // Behind the caster, past the penumbra. Ahead and across, over the whole of a standing
    // thing the shadow shades: its middle within `INK_WIDE` of the shadow across (short of the
    // tip ahead, where the shadow's top is under any thing), its ink a cell's half-span from
    // its middle.
    let ahead = 0.5 * (along.y - along.x);
    let side_reach = INK_WIDE + 0.5 * (across.y - across.x);
    // As far again as a run's slope moves its strips past a joining side's ink.
    let run = max(abs(out.slope.x), abs(out.slope.y)) * (across.y - across.x + PENUMBRA_MOST);
    let a = select(along.x - PENUMBRA_MOST - run, along.y + long + ahead + run, (vertex & 1u) != 0u);
    let u = select(across.x - side_reach, across.y + side_reach, (vertex & 2u) != 0u);
    let point = corner + way * a + side * u;
    out.local = vec2(a, u);
    out.grid = point;
    out.long = long;
    out.position = clip_from_pixels(shadow_params.origin + point * shadow_params.cell_size);
    return out;
}

// How much of strip `strip` of the caster's profile shades the point `a` along its way: from its
// ink's start, soft by `soft` there, to its end and the shadow's length past it, softer there.
// On a thing `tall` cells tall standing there (0 for the ground), none where its top is as high
// as the shadow's there or higher, the shadow's height measured from the strip's ink's end (the
// caster's own ink too), leaving it over `TOP_SOFT` cells of height.
fn strip_shade(slot: u32, strip: i32, a: f32, long: f32, tall: f32) -> f32 {
    if strip < 0 || strip >= i32(STRIPS) {
        return 0.0;
    }
    let ends = textureLoad(profiles, vec2(strip, i32(slot)), 0).xy;
    if ends.x > ends.y {
        return 0.0;
    }
    let start = PENUMBRA * 0.5;
    let tip = widened(ends.y + long - ends.x);
    var shade = smoothstep(ends.x - start, ends.x + start, a)
        * (1.0 - smoothstep(ends.y + long - tip, ends.y + long + tip, a));
    if tall > 0.0 {
        let above = tall - (long - max(a - ends.y, 0.0)) / shadow_params.length;
        shade *= 1.0 - smoothstep(-TOP_SOFT, 0.0, above);
    }
    return shade;
}

// The share of the light at point `grid` (in cells) a full shadow takes, each channel's: what the
// compose pass would take of the cell's light (`compose_sky`) in the light it composed, both read
// between the cells as the grid's light is (`grid_weights`), so the shadow is the sky's blue, as
// deep as the game's own, even up to a cell's edge, and leaves the lights' light alone.
fn sky_share(grid: vec2<f32>) -> vec3<f32> {
    var weights = grid_weights(vec2<i32>(floor(grid)) + vec2(LIGHT_MARGIN), fract(grid));
    var sky = vec3(0.0);
    var all = vec3(0.0);
    for (var k = 0; k < 4; k++) {
        let w = weights.weights[k];
        if w > 0.0 {
            sky += w * textureLoad(sky_taken, weights.cells[k], 0).rgb;
            all += w * textureLoad(light_values, weights.cells[k], 0).rgb;
        }
    }
    return clamp(sky / max(all, vec3(1e-7)), vec3(0.0), vec3(1.0));
}

// Whether the cell `s` of the solid cells is a wall's, which the game shades whole and no
// glyph's shadow falls on (a glyph that casts stands on its cell, a tree's too).
fn walled(s: vec2<i32>) -> bool {
    let texel = textureLoad(solid_cells, s, 0);
    return texel.r != 0u && ((texel.g >> 8u) & SHADOW_HEIGHT) == 0u;
}

// The penumbra's half-width `d` cells along a shadow.
fn widened(d: f32) -> f32 {
    return min(PENUMBRA + SPREAD * max(d, 0.0) / max(shadow_params.direct, 1e-3), PENUMBRA_MOST);
}

// The penumbra's half-width at `a` along a caster's way: wider the farther from its middle.
fn penumbra(a: f32) -> f32 {
    let along = square_span(shadow_params.way);
    return widened(a - 0.5 * (along.x + along.y));
}

// The share of a caster's shadow at `local` (along its way and across it, in cells) on a thing
// `tall` cells tall (`strip_shade`): its strips' shade averaged over `soft` either side across,
// each by how much of it it covers, smooth across however wide that or narrow the strips. On a
// side where the cell beside it joins too (`joined`), the strip there with ink (`outer`) runs on
// over the font's margin to its cell's side and past it for the penumbra: two plants side by
// side cast one shadow, with no pale seam between their inks and no two half penumbras meeting
// at their cells' edge. That strip runs on along the run (`slope`), not straight across the way,
// so a run's band is edged along it with the sun aslant, not toothed at each cell. A thing alone,
// or beside what does not join, keeps its ink's width.
fn shade_at(local: vec2<f32>, slot: u32, long: f32, soft: f32, tall: f32, outer: vec2<i32>, joined: vec2<u32>, slope: vec2<f32>) -> f32 {
    let across = square_span(side_of(shadow_params.way));
    let width = (across.y - across.x) / f32(STRIPS);
    let lo = (local.y - soft - across.x) / width;
    let hi = (local.y + soft - across.x) / width;
    let past = penumbra(local.x) / width;
    let start = max(lo, select(0.0, -past, joined.x != 0u));
    let end = min(hi, select(f32(STRIPS), f32(STRIPS) + past, joined.y != 0u));
    var shade = 0.0;
    for (var i = i32(floor(start)); f32(i) < end; i++) {
        let near = max(start, f32(i));
        let far = min(end, f32(i + 1));
        let middle = 0.5 * (near + far);
        let past_ink = (middle - clamp(middle, f32(outer.x) + 0.5, f32(outer.y) + 0.5)) * width;
        let shift = past_ink * select(slope.y, slope.x, past_ink < 0.0);
        shade += (far - near) * strip_shade(slot, clamp(i, outer.x, outer.y), local.x - shift, long, tall);
    }
    return shade / (hi - lo);
}

@fragment
fn shadow_fragment(in: ShadowOut) -> @location(0) vec4<f32> {
    let cell = vec2<i32>(floor(in.grid));
    let s = cell + vec2(SHADOW_MARGIN);
    if any(s < vec2(0)) || any(s >= vec2<i32>(textureDimensions(solid_cells))) || walled(s) {
        discard;
    }
    var shade = shade_at(in.local, in.slot, in.long, penumbra(in.local.x), 0.0, in.outer, in.joined, in.slope);
    // The ink of a thing standing there is one surface: the shadow is read once for the whole of
    // it, at its cell's middle over its cell's width, so it takes the share of its width the shadow
    // covers, all of its ink alike, and the shadow's top is under it in the sun.
    let tall = cast_height(s);
    if tall > 0.0 && all(cell < vec2<i32>(textureDimensions(glyphs))) && all(cell >= vec2(0)) {
        let g = textureLoad(glyphs, cell, 0);
        let level = ink_level(g.r | (g.g << 8u), in.grid - vec2<f32>(cell));
        let ink = smoothstep(DROP_EDGE - INK_SOFT, DROP_EDGE + INK_SOFT, level);
        if ink > 0.0 {
            let way = shadow_params.way;
            let to_middle = vec2<f32>(cell) + 0.5 - in.grid;
            let middle = in.local + vec2(dot(to_middle, way), dot(to_middle, side_of(way)));
            shade = mix(shade, shade_at(middle, in.slot, in.long, INK_WIDE, tall, in.outer, in.joined, in.slope), ink);
        }
    }
    if shade <= 0.0 {
        discard;
    }
    // What the shadow takes of the light there: none where the game shades the cell whole.
    return vec4(1.0 - shade * sky_share(in.grid), 1.0);
}

// A drop shadow: how far below the thing it lies, and its edge's softness, in cell
// widths.
const DROP_SHIFT: f32 = 0.06;
const DROP_SPREAD: f32 = 0.12;
// The distance field's edge and range (`SDF_EDGE`, `SDF_RANGE`): a level of `DROP_EDGE` is the
// ink's edge, and each step of the level down `DROP_RANGE` slot widths farther out.
const DROP_EDGE: f32 = 0.75;
const DROP_RANGE: f32 = 1.0;

struct DropOut {
    @builtin(position) position: vec4<f32>,
    // The point in the caster's cell, its ink set `DROP_SHIFT` down (0 to 1 across the cell).
    @location(0) local: vec2<f32>,
    // The point on the grid, in cells.
    @location(1) grid: vec2<f32>,
    @location(2) @interpolate(flat) slot: u32,
}

// A drop shadow's quad: instance `2 c` the grid's glyph on cell `c` of the solid cells, if it
// drops one and stands out of a wall, `2 c + 1` its creature; its cell set down, and the
// shadow's soft edge about it.
@vertex
fn drop_vertex(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) instance: u32,
) -> DropOut {
    var out: DropOut;
    out.position = vec4(0.0, 0.0, 0.0, 1.0);
    let size = vec2<i32>(textureDimensions(solid_cells));
    let index = i32(instance / 2u);
    let c = vec2(index % size.x, index / size.x);
    if shadow_params.drop <= 0.0 || c.y >= size.y {
        return out;
    }
    let texel = textureLoad(solid_cells, c, 0);
    let grid = c - vec2(SHADOW_MARGIN);
    var corner = vec2<f32>(grid);
    if instance % 2u == 0u {
        let inside = all(grid >= vec2(0)) && all(grid < vec2<i32>(textureDimensions(glyphs)));
        if ((texel.g >> 8u) & SHADOW_DROP) == 0u || texel.r != 0u || !inside {
            return out;
        }
        let g = textureLoad(glyphs, grid, 0);
        out.slot = g.r | (g.g << 8u);
    } else {
        let place = texel.a & 255u;
        if place == 0u {
            return out;
        }
        corner += (vec2<f32>(vec2(place & 15u, place >> 4u)) - 8.0) / 16.0;
        out.slot = texel.b;
    }
    let spread = vec2(DROP_SPREAD, DROP_SPREAD * shadow_params.cell_size.x / shadow_params.cell_size.y);
    let corner_of = vec2(f32(vertex & 1u), f32((vertex >> 1u) & 1u));
    let local = mix(-spread, vec2(1.0) + spread, corner_of);
    let point = corner + vec2(0.0, DROP_SHIFT) + local;
    out.local = local;
    out.grid = point;
    out.position = clip_from_pixels(shadow_params.origin + point * shadow_params.cell_size);
    return out;
}

// The distance field's level of slot `slot`'s glyph at `at` in its cell (0 to 1 each way).
fn ink_level(slot: u32, at: vec2<f32>) -> f32 {
    let cell = shadow_params.sdf_cell;
    let corner = vec2<f32>(vec2(slot % shadow_params.atlas_columns, slot / shadow_params.atlas_columns));
    let q = clamp(at * cell, vec2(0.5), cell - vec2(0.5));
    return textureSampleLevel(ink_field, field_sampler, (corner * cell + q) / vec2<f32>(textureDimensions(ink_field)), 0.0).r;
}

// The light the floor keeps under a drop shadow (blue): the caster's ink, read from its distance
// field and softened over `DROP_SPREAD` either side of its edge; none on a solid cell.
@fragment
fn drop_fragment(in: DropOut) -> @location(0) vec4<f32> {
    let s = vec2<i32>(floor(in.grid)) + vec2(SHADOW_MARGIN);
    if any(s < vec2(0)) || any(s >= vec2<i32>(textureDimensions(solid_cells))) || textureLoad(solid_cells, s, 0).r != 0u {
        discard;
    }
    // Past the cell, the distance from its edge on (in slot widths).
    let inside = clamp(in.local, vec2(0.0), vec2(1.0));
    let past = (in.local - inside) * vec2(1.0, shadow_params.cell_size.y / shadow_params.cell_size.x);
    let distance = (DROP_EDGE - ink_level(in.slot, inside)) * DROP_RANGE + length(past);
    let depth = 1.0 - smoothstep(-DROP_SPREAD, DROP_SPREAD, distance);
    if depth <= 0.0 {
        discard;
    }
    return vec4(vec3(1.0), 1.0 - shadow_params.drop * depth);
}
