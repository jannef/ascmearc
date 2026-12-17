// The sky's shadows of the glyphs (#3600, `sky_shadows.rs`). A glyph's ink (or its convex hull's,
// for a shrink-wrapped caster) is its footprint on the ground, stood straight up as tall as the
// thing is; its shadow is that footprint swept along the ground away from the sun or the moon,
// `height` times the cot of the body's elevation long: as long as a box that tall casts.
//
// Two passes. `profile` bakes, for each atlas slot, the footprint as strips along the sun's way
// on the ground (`STRIPS` across it, and one more for the whole slot): where each strip's ink
// starts and ends along the way, the ink's in red and green, its hull's in blue and alpha; only when the sun's way turns past a
// step (`sky_shadows.rs`) or the atlas changes. Then a flat quad a caster on the map
// (`shadow_vertex`, an instance a cell of the solid cells and a caster on it, the grid's glyph
// or a creature) covers its shadow, and its pixels (`shadow_fragment`) read their strip's start
// and end once each across the penumbra, and write the light they keep into the shadow buffer,
// the least of all casters' (a min blend): a share of each channel of the light in red, green,
// and blue (the sun's light taken, the sky's left: a shadow is bluer than the light about it),
// none on the caster's own ink, which the console and the free glyphs scale the light by before
// they shade with it, as the compose pass shades a cell the game shades whole. A drop shadow's
// quad (`drop_vertex`) writes what the floor keeps under it into alpha, which the console takes
// off the ground after the light.

// The strips across the sun's way a slot's footprint is cut into.
const STRIPS: u32 = 32u;
// Steps along a strip, and reads across it a step, that find its ink's ends.
const ALONG: i32 = 64;
const ACROSS: i32 = 3;
// A strip's ends while it holds no ink.
const NO_INK: vec2<f32> = vec2(9.0, -9.0);
// A coverage, or a hull's distance field's level, that is ink.
const INK: f32 = 0.25;
const HULL_EDGE: f32 = 0.75;

struct ProfileParams {
    // The shadow's way on the ground (a unit vector, cells: x east, y south).
    way: vec2<f32>,
    // The supersampled atlas's slot, in its texels; the distance field's.
    slot_size: vec2<f32>,
    sdf_cell: vec2<f32>,
    atlas_columns: u32,
    slots: u32,
}

@group(1) @binding(0) var<uniform> profile_params: ProfileParams;
@group(1) @binding(1) var smooth_atlas: texture_2d<f32>;
@group(1) @binding(2) var sdf: texture_2d<f32>;
@group(1) @binding(3) var smooth_sampler: sampler;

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
        return vec4(NO_INK, NO_INK);
    }
    let way = profile_params.way;
    let side = side_of(way);
    let across = square_span(side);
    let along = square_span(way);
    // Strip `STRIPS`, past the last, is the whole slot's: where its ink starts and ends.
    let whole = strip == STRIPS;
    let strips = select(f32(STRIPS), 1.0, whole);
    let width = (across.y - across.x) / strips;
    let first = select(f32(strip), 0.0, whole);
    let reads = select(ACROSS, ACROSS * i32(STRIPS), whole);
    let corner = vec2<f32>(vec2(slot % profile_params.atlas_columns, slot / profile_params.atlas_columns));
    let atlas = vec2<f32>(textureDimensions(smooth_atlas));
    let field = vec2<f32>(textureDimensions(sdf));
    var ink = NO_INK;
    var hull = NO_INK;
    for (var k = 0; k < ALONG; k++) {
        let a = mix(along.x, along.y, (f32(k) + 0.5) / f32(ALONG));
        for (var c = 0; c < reads; c++) {
            let u = across.x + width * (first + (f32(c) + 0.5) / f32(reads));
            let p = way * a + side * u;
            if any(p < vec2(0.0)) || any(p >= vec2(1.0)) {
                continue;
            }
            let uv = (corner * profile_params.slot_size + p * profile_params.slot_size) / atlas;
            if textureSampleLevel(smooth_atlas, smooth_sampler, uv, 0.0).r >= INK {
                ink = vec2(min(ink.x, a), max(ink.y, a));
            }
            let q = clamp(p * profile_params.sdf_cell, vec2(0.5), profile_params.sdf_cell - vec2(0.5));
            let level = textureSampleLevel(sdf, smooth_sampler, (corner * profile_params.sdf_cell + q) / field, 0.0).g;
            if level >= HULL_EDGE {
                hull = vec2(min(hull.x, a), max(hull.y, a));
            }
        }
    }
    return vec4(ink, hull);
}

// What a cell of the solid cells casts (`Solid::casts`): its height in quarter cells, its
// hull's, and a drop shadow.
const SHADOW_HEIGHT: u32 = 63u;
const SHADOW_HULL: u32 = 64u;
const SHADOW_DROP: u32 = 128u;
// A creature's height, in cells.
const SHADOW_CREATURE: f32 = 1.0;
// The cells the solid cells reach past the grid on each side (`SOLID_MARGIN`).
const SHADOW_MARGIN: i32 = 2;
// The light grid's margin (`lighting.wgsl`'s `MARGIN`).
const LIGHT_MARGIN: i32 = 1;
// The penumbra, in cells: `PENUMBRA` where the shadow leaves the ink, wider by `SPREAD` a cell
// along it, at most `PENUMBRA_MOST`.
const PENUMBRA: f32 = 0.02;
const SPREAD: f32 = 0.05;
const PENUMBRA_MOST: f32 = 0.2;
// The sky's diffuse light on open ground against the direct beam's (`compose_light.wgsl`).
const SHADOW_DIFFUSE: f32 = 0.1;
const SHADOW_LUMA: vec3<f32> = vec3(0.2126, 0.7152, 0.0722);

struct ShadowParams {
    // The map console's cell (0, 0) top-left corner and its cell, in pixels of the target.
    origin: vec2<f32>,
    cell_size: vec2<f32>,
    // The way the profiles were baked for, and the shadow of a cell-tall caster along it, in
    // cells (0 for none: the sky down or overhead, or the creatures' shadows off).
    way: vec2<f32>,
    length: f32,
    // The drop shadows' depth (the share of the light the floor right under a thing loses; 0
    // off), the distance field's slot in its texels, and the atlas's columns.
    drop: f32,
    sdf_cell: vec2<f32>,
    atlas_columns: u32,
    // The factor the compose pass scales the steady light by (the spells' darkening, slow
    // eyes): the sky's light in the light it composed.
    light: f32,
}

@group(1) @binding(0) var<uniform> shadow_params: ShadowParams;
@group(1) @binding(1) var solid_cells: texture_2d<u32>;
@group(1) @binding(2) var glyphs: texture_2d<u32>;
@group(1) @binding(3) var profiles: texture_2d<f32>;
@group(1) @binding(4) var sky_light: texture_2d<f32>;
@group(1) @binding(5) var light_values: texture_2d<f32>;
@group(1) @binding(6) var ink_field: texture_2d<f32>;
@group(1) @binding(7) var field_sampler: sampler;

struct ShadowOut {
    @builtin(position) position: vec4<f32>,
    // The point in the caster's frame: along its way and across it, in cells.
    @location(0) local: vec2<f32>,
    // The point on the grid, in cells.
    @location(1) grid: vec2<f32>,
    // Its glyph's slot, whether its hull casts, and its glyph's corner on the grid.
    @location(2) @interpolate(flat) slot: u32,
    @location(3) @interpolate(flat) hull: u32,
    @location(4) @interpolate(flat) corner: vec2<f32>,
    // How long its shadow is, in cells.
    @location(5) @interpolate(flat) long: f32,
}

// A caster's quad: instance `2 c` is the grid's glyph on cell `c` of the solid cells, `2 c + 1`
// its creature; a corner of its shadow's rectangle in its frame, or nothing where it casts none.
@vertex
fn shadow_vertex(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) instance: u32,
) -> ShadowOut {
    var out: ShadowOut;
    out.position = vec4(0.0, 0.0, 0.0, 1.0);
    let size = vec2<i32>(textureDimensions(solid_cells));
    let index = i32(instance / 2u);
    let c = vec2(index % size.x, index / size.x);
    if shadow_params.length <= 0.0 || c.y >= size.y {
        return out;
    }
    let texel = textureLoad(solid_cells, c, 0);
    let grid = c - vec2(SHADOW_MARGIN);
    var corner = vec2<f32>(grid);
    var height = 0.0;
    if instance % 2u == 0u {
        // The grid's glyph, on the grid alone (past it no glyph is known).
        let casts = texel.g >> 8u;
        let inside = all(grid >= vec2(0)) && all(grid < vec2<i32>(textureDimensions(glyphs)));
        if casts == 0u || !inside {
            return out;
        }
        let g = textureLoad(glyphs, grid, 0);
        out.slot = g.r | (g.g << 8u);
        out.hull = u32((casts & SHADOW_HULL) != 0u);
        height = f32(casts & SHADOW_HEIGHT) / 4.0;
    } else {
        if texel.a == 0u {
            return out;
        }
        corner += (vec2<f32>(vec2(texel.a & 15u, texel.a >> 4u)) - 8.0) / 16.0;
        out.slot = texel.b;
        out.hull = 0u;
        height = SHADOW_CREATURE;
    }
    if height <= 0.0 {
        return out;
    }
    let way = shadow_params.way;
    let side = side_of(way);
    let long = shadow_params.length * height;
    let along = square_span(way);
    let across = square_span(side);
    let m = PENUMBRA_MOST;
    let a = select(along.x - m, along.y + long + m, (vertex & 1u) != 0u);
    let u = select(across.x - m, across.y + m, (vertex & 2u) != 0u);
    let point = corner + way * a + side * u;
    out.local = vec2(a, u);
    out.grid = point;
    out.corner = corner;
    out.long = long;
    out.position = clip_from_pixels(shadow_params.origin + point * shadow_params.cell_size);
    return out;
}

// How much of strip `strip` of the caster's profile shades the point `a` along its way: from its
// ink's start, soft by `soft` there, to its end and the shadow's length past it, softer there.
fn strip_shade(slot: u32, hull: bool, strip: i32, a: f32, long: f32) -> f32 {
    if strip < 0 || strip >= i32(STRIPS) {
        return 0.0;
    }
    let p = textureLoad(profiles, vec2(strip, i32(slot)), 0);
    let ends = select(p.xy, p.zw, hull);
    if ends.x > ends.y {
        return 0.0;
    }
    let start = PENUMBRA * 0.5;
    let tip = min(PENUMBRA + SPREAD * (ends.y + long - ends.x), PENUMBRA_MOST);
    return smoothstep(ends.x - start, ends.x + start, a)
        * (1.0 - smoothstep(ends.y + long - tip, ends.y + long + tip, a));
}

// The share of the light at point `grid` (in cells) a full shadow takes, each channel's, between
// the open cells' centres: as the compose pass shades a cell the game shades whole
// (`sky_shaded`), the sky's light goes and a grey `DIFFUSE / (sin h + DIFFUSE)` of it stays, so
// the shadow is the sky's blue; scaled as the compose pass scales the steady light (`light`).
fn sky_share(grid: vec2<f32>) -> vec3<f32> {
    let length = shadow_params.length;
    let stays = SHADOW_DIFFUSE / (1.0 / sqrt(1.0 + length * length) + SHADOW_DIFFUSE);
    let p = grid - 0.5;
    let base = vec2<i32>(floor(p));
    let f = p - floor(p);
    var sky = vec3(0.0);
    var all = vec3(0.0);
    for (var k = 0; k < 4; k++) {
        let d = vec2(k & 1, k >> 1);
        let c = base + d;
        let t = c + vec2(LIGHT_MARGIN);
        let s = c + vec2(SHADOW_MARGIN);
        if any(t < vec2(0)) || any(t >= vec2<i32>(textureDimensions(sky_light)))
            || any(s >= vec2<i32>(textureDimensions(solid_cells))) || textureLoad(solid_cells, s, 0).r != 0u {
            continue;
        }
        let w = mix(1.0 - f.x, f.x, f32(d.x)) * mix(1.0 - f.y, f.y, f32(d.y));
        let s_light = textureLoad(sky_light, t, 0);
        let taken = s_light.rgb - vec3(dot(s_light.rgb, SHADOW_LUMA) * stays);
        sky += w * max(taken, vec3(0.0)) * (1.0 - s_light.a);
        all += w * textureLoad(light_values, t, 0).rgb;
    }
    return clamp(sky * shadow_params.light / max(all, vec3(1e-4)), vec3(0.0), vec3(1.0));
}

// Whether the cell `s` of the solid cells is a wall's, which the game shades whole and no
// glyph's shadow falls on (a glyph that casts stands on its cell, a tree's too).
fn walled(s: vec2<i32>) -> bool {
    let texel = textureLoad(solid_cells, s, 0);
    return texel.r != 0u && (texel.g >> 8u) == 0u;
}

@fragment
fn shadow_fragment(in: ShadowOut) -> @location(0) vec4<f32> {
    let cell = vec2<i32>(floor(in.grid));
    let s = cell + vec2(SHADOW_MARGIN);
    if any(s < vec2(0)) || any(s >= vec2<i32>(textureDimensions(solid_cells))) || walled(s) {
        discard;
    }
    let way = shadow_params.way;
    let across = square_span(side_of(way));
    let width = (across.y - across.x) / f32(STRIPS);
    let hull = in.hull != 0u;
    let a = in.local.x;
    // How far along the shadow from the ink's foot the point is sets its penumbra's width.
    let whole = textureLoad(profiles, vec2(i32(STRIPS), i32(in.slot)), 0);
    let foot = select(whole.x, whole.z, hull);
    let soft = min(PENUMBRA + SPREAD * max(a - foot, 0.0), PENUMBRA_MOST);
    // The strips' shade averaged over the penumbra's width across, each by how much of it it
    // covers: smooth across, however wide the penumbra or narrow the strips.
    let lo = (in.local.y - soft - across.x) / width;
    let hi = (in.local.y + soft - across.x) / width;
    var shade = 0.0;
    for (var i = i32(floor(lo)); i <= i32(floor(hi)); i++) {
        let cover = min(hi, f32(i + 1)) - max(lo, f32(i));
        shade += cover * strip_shade(in.slot, hull, i, a, in.long);
    }
    shade /= hi - lo;
    if shade <= 0.0 {
        discard;
    }
    // What the shadow takes of the light there (none where the game shades the cell whole), but
    // on the caster's own ink, which its shadow never shades.
    let own = in.grid - in.corner;
    var ink = 0.0;
    if all(own >= vec2(0.0)) && all(own <= vec2(1.0)) {
        ink = smoothstep(DROP_EDGE - INK_SOFT, DROP_EDGE + INK_SOFT, ink_level(in.slot, own));
    }
    return vec4(1.0 - shade * (1.0 - ink) * sky_share(in.grid), 1.0);
}

// A drop shadow (#3519): how far below the thing it lies, and its edge's softness, in cell
// widths.
const DROP_SHIFT: f32 = 0.06;
const DROP_SPREAD: f32 = 0.12;
// The distance field's edge and range (`SDF_EDGE`, `SDF_RANGE`): a level of `DROP_EDGE` is the
// ink's edge, and each step of the level down `DROP_RANGE` slot widths farther out.
const DROP_EDGE: f32 = 0.75;
const DROP_RANGE: f32 = 1.0;
// The softness of the caster's own ink's edge, which its shadow leaves, in the field's levels.
const INK_SOFT: f32 = 0.05;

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
        if texel.a == 0u {
            return out;
        }
        corner += (vec2<f32>(vec2(texel.a & 15u, texel.a >> 4u)) - 8.0) / 16.0;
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
