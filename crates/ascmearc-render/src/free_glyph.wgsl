// Free-glyph layer: one instance per glyph, all in one instance buffer, drawn in one or two
// draws of six vertices an instance (the triangles `0 1 2` and `0 2 3` of its quad's corners,
// clockwise from the top left). `frame.wgsl`, `lighting.wgsl` (the map's light, for shape
// light), `sdf.wgsl`, `shape.wgsl`, and `anim.wgsl` are joined before it.
//
// The vertex shader makes a corner from the instance's unturned rectangle and its turn, in
// framebuffer pixels, and maps it straight to clip space (`clip_from_pixels`), so glyphs line
// up with the console grids pixel for pixel. A glyph at rest (whole-pixel position,
// scale 1) reads the 1:1 atlas with integer texel addressing, exactly like the grid; a moving or
// scaled glyph samples the supersampled atlas with linear filtering.
//
// A morphing glyph (`MORPH`) is a shape between two glyphs. Coverage cannot make one (blended,
// it is a cross-fade), so it is drawn from the atlas's signed distance field: the two glyphs'
// distances to their ink's edge are blended, and there is ink where the blend is inside, so
// the strokes of one flow into the other's. At the ends of the blend the glyph's own coverage
// is drawn, as without the flag.
//
// A glyph flagged `SHAPED` takes shape light (`shape.wgsl`) over its colour, as the map's
// glyphs take it in the console: the vertex shader reads its sides from the map's light at the
// centre of its rectangle at rest, before its curve moves it (`light_sides_at`, between cells
// bilinear), and its tilt and turn come with it; the fragment shader turns the pixel's place
// into the screen's directions, where the sides are. A shaped glyph in the light with a shine
// (its tilt's third part, and its facets the fourth: a creature's, a feature's) also takes the
// painted highlights: the vertex shader finds them once for the glyph (`sheen_spots`, lit from
// the strongest light at its place, `sheen_way`, turned into the glyph's own frame) with its
// light, and the fragment shader paints them (`sheen_spot`).
//
// A glyph flagged `IN_LIGHT` is lit by the map's light as the console lights a map glyph
// (`light_at`, `shade`), in the vertex shader: at the point the instance names, or where that
// cell is not lit at its home, with its readability floor times `keep`; where neither is lit,
// its colour times `keep`. One flagged `IS_LIGHT` (a burning missile) is only darkened by
// `keep`. Then one flagged `GLOWS` is kept at most 1 and multiplied by its gain, for bloom.
// The colour and the bands all take the one light. So the instance carries the unlit colour
// and stays the same while the light under it flickers (the client's `FreeGlyph::resolved` is
// this on the CPU, for the death scene's sheet).
//
// A glyph on a curve (`CURVE_WAVE`, `CURVE_PULSE`: a creature's bob, an altar's heartbeat) is
// animated here from the frame's visual time, so its instance stays the same frame after frame
// while it only animates. Its rectangle is its cell at rest; the vertex shader moves and
// scales it as the client's `glyph_instances` would (the curves are `anim.wgsl`'s), and draws
// it from the smooth atlas while it is off its rest.
//
// A glyph with a look (`BREATH`, `SWAY`, `SHIMMER`, `CYCLE`: a creature's unaware mark, its
// bands' sway, a `shimmer` or a `cycle`) names a row of `looks`, and the vertex shader makes its
// colours, its bands' drift, and its atlas slot from the row and the frame's visual time, as
// the client's `ui/glyphs.rs` did before (#2587): so the instance and the row stay the same
// frame after frame while the glyph only animates. The row's colours are unlit, as the
// instance's are: the breath goes from the instance's colours to the row's far ones and a
// shimmer moves them toward the row's tint (`looked_colours`), and then the light lights what
// they made (`lit_colours`), as it lights a glyph without a look.


struct FreeGlyphParams {
    // Framebuffer rectangle outside of which nothing is drawn.
    clip_min: vec2<f32>,
    clip_max: vec2<f32>,
    // Cell (and 1:1 atlas slot) size in physical pixels.
    cell_size: vec2<f32>,
    atlas_columns: u32,
    supersample: u32,
    // The rows of a cell a capital letter covers, top and bottom: where colour bands lie.
    ink: vec2<f32>,
    // The sky mask's cell (0, 0) top-left corner and cell size, in framebuffer pixels.
    sky_origin: vec2<f32>,
    sky_cell: vec2<f32>,
    // A slot of the distance field in texels, and its texels a pixel of a cell.
    sdf_cell: vec2<f32>,
    sdf_scale: f32,
    // The map console's cell (0, 0) top-left corner and cell size, in framebuffer pixels:
    // where a shaped glyph is in the map's light (`light_sides_at`).
    grid_origin: vec2<f32>,
    grid_cell: vec2<f32>,
    // Shape light's share at which a side lights its half fully (`light_sides`).
    shape_lean: f32,
    // The share of light and of the readability floor kept while spell effects or slow eyes
    // darken the view (`IN_LIGHT`, `IS_LIGHT`).
    keep: f32,
    // The map's air (`console.wgsl`'s `through_air`): how it dims and how it glows, and its
    // colour (linear); 0 for both off.
    air_dim: f32,
    air_glow: f32,
    air_color: vec4<f32>,
}

// Glyph flag: whole-pixel position at scale 1, so read the 1:1 atlas.
const CRISP: u32 = 1u;
// Glyph flag: drawn only over the cells `FreeGlyphs::sky` has open, pixel by pixel (the seam's
// `GLYPH_SKY`).
const SKY: u32 = 2u;

// Glyph flag: a shape between the glyph and a second one, from the distance field.
const MORPH: u32 = 4u;
// Glyph flag: lit by its shape (`shape`), the seam's `GLYPH_SHAPED`.
const SHAPED: u32 = 8u;
// Glyph flag: lit by the map's light, the seam's `GLYPH_LIT`.
const IN_LIGHT: u32 = 16u;
// Glyph flag: light itself, only darkened, the seam's `GLYPH_LIGHT`.
const IS_LIGHT: u32 = 32u;
// Glyph flag: kept in range, then multiplied by its gain, the seam's `GLYPH_GLOW`.
const GLOWS: u32 = 64u;

// Glyph flags of a look (the seam's `GLYPH_BREATH`, `GLYPH_SWAY`, `GLYPH_SHIMMER`,
// `GLYPH_CYCLE`), and all of them.
const BREATH: u32 = 128u;
const SWAY: u32 = 256u;
const SHIMMER: u32 = 512u;
const CYCLE: u32 = 1024u;
const LOOKS: u32 = 1920u;

// Seconds for one breath of the unaware mark (the client's `free_glyph::BREATH_PERIOD`).
const BREATH_PERIOD: f32 = 6.0;
// The most a composite's band borders sway either way, in band heights, and the seconds for one
// sway down and back (the client's `free_glyph::SWAY_AMOUNT` and `SWAY_PERIOD`).
const SWAY_AMOUNT: f32 = 0.3;
const SWAY_PERIOD: f32 = 7.0;

// A glyph's curve (`Instance::curve`'s kind), the seam's `CURVE_WAVE` and `CURVE_PULSE`; 0 is
// none.
const CURVE_WAVE: u32 = 1u;
const CURVE_PULSE: u32 = 2u;

// How much thicker a morph is drawn halfway, in cell widths (none at its ends): strokes a
// stroke's width apart would otherwise thin away to nothing between two glyphs.
const MORPH_SWELL: f32 = 0.025;
// The part of the blend, at each end, over which the glyph's own coverage gives way to the
// shape from the distance field: the field is coarser than the glyph.
const MORPH_SETTLE: f32 = 0.12;

// The width of the soft border between two colour bands, in band heights.
const SEAM: f32 = 0.35;

@group(1) @binding(0) var<uniform> params: FreeGlyphParams;
@group(1) @binding(1) var atlas: texture_2d<f32>;
@group(1) @binding(2) var smooth_atlas: texture_2d<f32>;
@group(1) @binding(3) var smooth_sampler: sampler;
// One texel a cell: 1 under the open sky, 0 roofed, a building's wall, or unseen.
@group(1) @binding(4) var sky: texture_2d<f32>;
// The atlas's distance field: the smooth atlas's slots, `sdf_cell` texels each.
@group(1) @binding(5) var sdf: texture_2d<f32>;

// A glyph's look (the seam's `GlyphLook`): each field read only under its flag.
struct Look {
    // `BREATH`: the glyph's colour and its second, third, and fourth bands' at the breath's far
    // end (linear RGB; `w` unused).
    far: array<vec4<f32>, 4>,
    // `SHIMMER`: the colour it moves toward (linear RGB; `w` unused).
    tint: vec4<f32>,
    // `CYCLE`: its frames' atlas slots, two to a word, the first in the low half.
    frames: vec4<u32>,
    // Its phase in cycles; a shimmer's speed or a cycle's frames a second; a cycle's frames.
    phase: f32,
    rate: f32,
    count: u32,
}

@group(1) @binding(6) var<storage, read> looks: array<Look>;

// The solid field and the solid cells (`solid.rs`): the air a lit glyph stands in.
@group(1) @binding(17) var solid_field: texture_2d<f32>;
@group(1) @binding(18) var solid_cells: texture_2d<u32>;
// The cells the solid cells reach past the grid on each side (`SOLID_MARGIN` in
// `frontend/layers.rs`).
const SOLID_MARGIN: f32 = 2.0;
// The map's snow (`Cells::snow`; the console's `snow_on`): a glyph standing on a cell with snow
// takes a dark outline, so a creature reads on the white (#3544).
@group(1) @binding(19) var snow_cells: texture_2d<u32>;
// The glyphs' shadows (`sky_shadow.wgsl`), a texel a pixel of the target: the light each pixel
// keeps of the sky's shadows, each channel's (none on a standing thing's ink as tall as the
// shadow).
@group(1) @binding(24) var sky_shadows: texture_2d<f32>;
// The outline's width, in cell widths.
const SNOW_OUTLINE: f32 = 0.09;

struct Instance {
    // The unturned quad's top-left and bottom-right corners, in framebuffer pixels.
    @location(0) min: vec2<f32>,
    @location(1) max: vec2<f32>,
    // The turn about the quad's centre: its cosine and sine.
    @location(2) turn: vec2<f32>,
    // Linear RGB and alpha.
    @location(3) color: vec4<f32>,
    // Atlas slot, flags, band count (low 8 bits) and look row (above them), and band drift
    // (f32 bits).
    @location(4) glyph: vec4<u32>,
    // A banded glyph's second, third, and fourth colours (linear RGB).
    @location(5) band1: vec3<f32>,
    @location(6) band2: vec3<f32>,
    @location(7) band3: vec3<f32>,
    // A morph's second atlas slot and its blend (f32 bits).
    @location(8) morph: vec2<u32>,
    // Shape light: the tilt and the turn (`shape_gain`); and the shine and the facets (the
    // highlights).
    @location(9) tilt: vec4<f32>,
    // The curve: its kind, and its rate, amount, and phase (f32 bits).
    @location(10) curve: vec4<u32>,
    // `IN_LIGHT`: the point whose light it takes, then its home, in map console cells.
    @location(11) light: vec4<f32>,
    // The readability floor (`IN_LIGHT`) and the gain (`GLOWS`).
    @location(12) shade: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) glyph: vec4<u32>,
    @location(3) @interpolate(flat) band1: vec3<f32>,
    @location(4) @interpolate(flat) band2: vec3<f32>,
    @location(5) @interpolate(flat) band3: vec3<f32>,
    @location(6) @interpolate(flat) morph: vec2<u32>,
    @location(7) @interpolate(flat) sides: vec4<f32>,
    // Shape light's tilt and turn, and the highlights' gleam (`Sheen::along`).
    @location(8) @interpolate(flat) tilt: vec4<f32>,
    // The painted highlights (`sheen_spots`): the light on the glyph times their strength, and
    // their radius (0: none); and their spots (`sheen_packed`).
    @location(9) @interpolate(flat) sheen: vec4<f32>,
    @location(10) @interpolate(flat) spots0: vec4<u32>,
    @location(11) @interpolate(flat) spots1: vec4<u32>,
    // 1 where an `IN_LIGHT` glyph stands on snow (`snow_cells`): it takes an outline.
    @location(12) @interpolate(flat) on_snow: f32,
};

@vertex
fn vertex(@builtin(vertex_index) index: u32, glyph: Instance) -> VertexOutput {
    // The corner of the quad, clockwise from the top left: 0 1 2, then 0 2 3.
    let corner = array<u32, 6>(0u, 1u, 2u, 0u, 2u, 3u)[index];
    let right = corner == 1u || corner == 2u;
    let down = corner >= 2u;
    var lo = glyph.min;
    var hi = glyph.max;
    var flags = glyph.glyph.y;
    let kind = glyph.curve.x;
    if kind == CURVE_WAVE || kind == CURVE_PULSE {
        let rate = bitcast<f32>(glyph.curve.y);
        let amount = bitcast<f32>(glyph.curve.z);
        let phase = bitcast<f32>(glyph.curve.w);
        var offset = vec2(0.0);
        var scale = 1.0;
        if kind == CURVE_WAVE {
            offset = wave_offset(frame.time, rate, amount, phase);
        } else {
            scale = pulse_scale(frame.time, rate, amount, phase);
        }
        // As the client's `glyph_instances` makes a rectangle: the cell moved by the offset
        // (in cell widths) and scaled about its centre, in the same order of operations.
        let cell = params.cell_size;
        let size = cell * scale;
        lo = glyph.min + offset * cell.x + (cell - size) * 0.5;
        hi = lo + size;
        if scale != 1.0 || any(offset != vec2(0.0)) {
            flags = flags & ~CRISP;
        }
    }
    let at = vec2(select(lo.x, hi.x, right), select(lo.y, hi.y, down));
    // Turned about the centre with the same operations in the same order as the client's
    // `Vec2::rotate` before (#2535), so the corners are where its vertices were, to the bit:
    // an upright glyph's are its rectangle's.
    let centre = (lo + hi) * 0.5;
    let d = at - centre;
    let c = glyph.turn.x;
    let s = glyph.turn.y;
    let turned = vec2(c * d.x - s * d.y, s * d.x + c * d.y);
    var out: VertexOutput;
    out.position = clip_from_pixels(centre + turned);
    // The corner's place in the glyph's cell, whatever its scale.
    out.local = vec2(select(0.0, params.cell_size.x, right), select(0.0, params.cell_size.y, down));
    out.glyph = vec4(glyph.glyph.x, flags, glyph.glyph.z & 0xffu, glyph.glyph.w);
    // The look first, on the unlit colours, then the light over what it made.
    var colours = array<vec3<f32>, 4>(glyph.color.rgb, glyph.band1, glyph.band2, glyph.band3);
    if (flags & LOOKS) != 0u {
        let look = looks[glyph.glyph.z >> 8u];
        let t = frame.time;
        colours = looked_colours(colours, look, flags, t);
        if (flags & CYCLE) != 0u {
            out.glyph.x = cycle_slot(look.frames, cycle_frame(t, look.rate, look.phase, look.count));
        }
        if (flags & SWAY) != 0u {
            let sway = SWAY_AMOUNT * sin(TAU * (t / SWAY_PERIOD + look.phase));
            out.glyph.w = bitcast<u32>(bitcast<f32>(glyph.glyph.w) + sway);
        }
    }
    let lit = lit_colours(glyph, flags, colours);
    out.color = vec4(lit[0], glyph.color.a);
    out.band1 = lit[1];
    out.band2 = lit[2];
    out.band3 = lit[3];
    out.morph = glyph.morph;
    out.on_snow = 0.0;
    if (flags & (IN_LIGHT | MORPH)) == IN_LIGHT {
        let cell = vec2<i32>(floor(glyph.light.xy));
        let size = vec2<i32>(textureDimensions(snow_cells));
        if all(cell >= vec2(0)) && all(cell < size) && textureLoad(snow_cells, cell, 0).r > 0u {
            out.on_snow = 1.0;
        }
    }
    // Shape light's sides (left, right, up, down, the screen's) at the glyph's centre at
    // rest: read once a corner, the same for all six.
    out.sides = vec4(0.0);
    out.tilt = vec4(glyph.tilt.xy, 0.0, 0.0);
    out.sheen = vec4(0.0);
    if (flags & SHAPED) != 0u {
        let rest = (glyph.min + glyph.max) * 0.5;
        let place = (rest - params.grid_origin) / max(params.grid_cell, vec2(1e-6));
        out.sides = light_sides_at(place, params.shape_lean);
        if (flags & (IN_LIGHT | MORPH)) == IN_LIGHT && glyph.tilt.z > 0.0 {
            let light = glyph_light(glyph);
            // The lights' ways, turned into the glyph's own frame.
            let ways = sheen_turned(sheen_way(place), c, s, light.lit);
            let slot = vec2(f32(out.glyph.x % params.atlas_columns), f32(out.glyph.x / params.atlas_columns));
            let sheen = sheen_spots(
                sdf,
                smooth_sampler,
                slot,
                params.sdf_cell,
                params.sdf_scale,
                params.cell_size,
                ways,
                glyph.tilt.z,
                max(glyph.tilt.w, 1.0),
            );
            out.tilt = vec4(glyph.tilt.xy, sheen.along);
            out.sheen = vec4(min(light.rgb, vec3(1.0)) * light.gain * sheen.bright, sheen.size);
            let packed = sheen_packed(sheen);
            out.spots0 = packed[0];
            out.spots1 = packed[1];
        }
    }
    return out;
}

// The light an `IN_LIGHT` glyph takes: where it is, or at its home where that is not lit; less
// what the casters' shadows from the sky take of it there (#3600), none of its own.
fn glyph_light(glyph: Instance) -> CellLight {
    var at = glyph.light.xy;
    var light = light_kept(vec2<i32>(floor(at)), fract(at), sky_kept(at));
    if !light.lit {
        at = glyph.light.zw;
        light = light_kept(vec2<i32>(floor(at)), fract(at), sky_kept(at));
    }
    return light;
}

// What the casters' shadows from the sky leave of the grid's light at `at` (in console cells).
fn sky_kept(at: vec2<f32>) -> vec3<f32> {
    let p = vec2<i32>(params.grid_origin + at * params.grid_cell);
    let size = vec2<i32>(textureDimensions(sky_shadows));
    if any(p < vec2(0)) || any(p >= size) {
        return vec3(1.0);
    }
    return textureLoad(sky_shadows, p, 0).rgb;
}

// The air at `at` (in console cells, fractional), read once: its density (`w`, none on a solid
// cell) and the glow it adds (`rgb`: the point lights' light there, eased as the console's,
// times `air_glow` and the density).
fn glyph_air(at: vec2<f32>) -> vec4<f32> {
    let p = at + SOLID_MARGIN;
    let size = vec2<f32>(textureDimensions(solid_cells));
    if textureLoad(solid_cells, vec2<i32>(floor(p)), 0).r != 0u {
        return vec4(0.0);
    }
    let air = textureSampleLevel(solid_field, smooth_sampler, p / size, 0.0).g;
    if air <= 0.0 {
        return vec4(0.0);
    }
    let cell = vec2<i32>(floor(at));
    let points = sources_at(cell + vec2(MARGIN), fract(at), params.air_dim * air);
    let scattered = points / (1.0 + max(points.r, max(points.g, points.b)));
    return vec4(scattered * (params.air_glow * air), air);
}

// The glyph's colour and its three bands' (`colours`, unlit: the instance's, or as its look
// made them) as the light makes them (`IN_LIGHT`, `IS_LIGHT`, `GLOWS`); as they are without
// those flags. The client's `FreeGlyph::resolved`.
fn lit_colours(glyph: Instance, flags: u32, colours: array<vec3<f32>, 4>) -> array<vec3<f32>, 4> {
    var c = colours;
    let keep = params.keep;
    if (flags & (IN_LIGHT | IS_LIGHT)) != 0u {
        var light = CellLight(vec3(0.0), 1.0, 1.0, false);
        if (flags & IN_LIGHT) != 0u {
            light = glyph_light(glyph);
        }
        let lowest = glyph.shade.x * keep;
        for (var i = 0; i < 4; i++) {
            if light.lit {
                c[i] = shade(c[i], light, lowest);
            } else {
                c[i] = c[i] * keep;
            }
        }
        // Seen through the air on its cell, the whole glyph at once, as the ground under it
        // (`console.wgsl`'s `through_air`).
        if light.lit && (params.air_dim > 0.0 || params.air_glow > 0.0) {
            let air = glyph_air(glyph.light.xy);
            if air.w > 0.0 {
                for (var i = 0; i < 4; i++) {
                    c[i] = c[i] * exp(-params.air_dim * air.w) + params.air_color.rgb * air.rgb;
                }
            }
        }
    }
    if (flags & GLOWS) != 0u {
        for (var i = 0; i < 4; i++) {
            c[i] = min(c[i], vec3(1.0)) * glyph.shade.y;
        }
    }
    return c;
}

// The glyph's colour and its three bands' (`colours`, unlit) as its look makes them at `t`:
// the breath (`BREATH`) between the instance's and the look's far ones, then the shimmer
// (`SHIMMER`) toward the look's tint, in the order the client made them in before (#2587).
fn looked_colours(colours: array<vec3<f32>, 4>, look: Look, flags: u32, t: f32) -> array<vec3<f32>, 4> {
    var c = colours;
    if (flags & BREATH) != 0u {
        let b = breathe(t, BREATH_PERIOD, look.phase);
        var far = look.far;
        for (var i = 0; i < 4; i++) {
            c[i] = mix(c[i], far[i].rgb, b);
        }
    }
    if (flags & SHIMMER) != 0u {
        let s = shimmer_mix(t, look.rate, look.phase);
        for (var i = 0; i < 4; i++) {
            c[i] = mix(c[i], look.tint.rgb, s);
        }
    }
    return c;
}

// Band `i` of a banded glyph (0 is the glyph's own colour).
fn band(in: VertexOutput, i: u32) -> vec3<f32> {
    switch i {
        case 0u: { return in.color.rgb; }
        case 1u: { return in.band1; }
        case 2u: { return in.band2; }
        default: { return in.band3; }
    }
}

// The glyph's colour at this pixel: its own, or for a composite
// horizontal bands of its colours over the rows a capital letter covers, top first, with soft
// borders that the drift moves up and down (the top and bottom bands always stay).
fn banded(in: VertexOutput) -> vec3<f32> {
    let n = in.glyph.z;
    if n < 2u {
        return in.color.rgb;
    }
    let span = max(params.ink.y - params.ink.x, 1.0);
    let t = clamp((in.local.y - params.ink.x) / span, 0.0, 1.0);
    // Band coordinates, centred: band k's middle is at k.
    let x = t * f32(n) + bitcast<f32>(in.glyph.w) - 0.5;
    let i = floor(x);
    let last = f32(n - 1u);
    let above = u32(clamp(i, 0.0, last));
    let below = u32(clamp(i + 1.0, 0.0, last));
    let w = smoothstep(0.5 - SEAM * 0.5, 0.5 + SEAM * 0.5, x - i);
    return mix(band(in, above), band(in, below), w);
}

// The coverage of the glyph in atlas slot `index` at `local`: the 1:1 atlas by texel for a
// crisp glyph, the supersampled one filtered for any other.
fn ink(index: u32, crisp: bool, local_px: vec2<f32>) -> f32 {
    let slot = vec2<f32>(f32(index % params.atlas_columns), f32(index / params.atlas_columns));
    if crisp {
        let local = clamp(vec2<i32>(floor(local_px)), vec2(0), vec2<i32>(params.cell_size) - 1);
        return textureLoad(atlas, vec2<i32>(slot * params.cell_size) + local, 0).r;
    }
    let ss = f32(params.supersample);
    // Stay half a texel inside the slot so filtering never reads a neighbor.
    let p = clamp(local_px * ss, vec2(0.5), params.cell_size * ss - vec2(0.5));
    let size = vec2<f32>(textureDimensions(smooth_atlas));
    return textureSampleLevel(smooth_atlas, smooth_sampler, (slot * params.cell_size * ss + p) / size, 0.0).r;
}

// How far `local` is outside the ink of the glyph in atlas slot `index`, in pixels of the cell
// (negative inside).
fn outside(index: u32, local: vec2<f32>) -> f32 {
    let slot = vec2<f32>(f32(index % params.atlas_columns), f32(index / params.atlas_columns));
    return sdf_outside(sdf, smooth_sampler, slot, params.sdf_cell, params.sdf_scale, local);
}

// A morph's coverage: ink where the blend of the two glyphs' distances is inside, the edge
// one framebuffer pixel wide (`pixel`: the pixels of the cell a framebuffer pixel spans).
fn morphed(in: VertexOutput, crisp: bool, pixel: f32) -> f32 {
    let t = clamp(bitcast<f32>(in.morph.y), 0.0, 1.0);
    let middle = 4.0 * t * (1.0 - t);
    let d = mix(outside(in.glyph.x, in.local), outside(in.morph.x, in.local), t)
        - MORPH_SWELL * params.cell_size.x * middle;
    let shape = clamp(0.5 - d / max(pixel, 1e-6), 0.0, 1.0);
    // The nearer end's own coverage, which the shape leaves and settles into.
    var end = in.glyph.x;
    if t >= 0.5 {
        end = in.morph.x;
    }
    return mix(ink(end, crisp, in.local), shape, smoothstep(0.0, MORPH_SETTLE, min(t, 1.0 - t)));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Derivatives are taken before any branch: the pixels of the cell one framebuffer pixel
    // spans (1 at scale 1, whatever the glyph's turn).
    let pixel = length(vec2(length(dpdx(in.local)), length(dpdy(in.local)))) * 0.70710678;
    let frag = in.position.xy;
    if any(frag < params.clip_min) || any(frag >= params.clip_max) {
        return vec4(0.0);
    }
    if (in.glyph.y & SKY) != 0u {
        let cell = floor((frag - params.sky_origin) / params.sky_cell);
        let size = vec2<f32>(textureDimensions(sky));
        if any(cell < vec2(0.0)) || any(cell >= size) || textureLoad(sky, vec2<i32>(cell), 0).r < 0.5 {
            return vec4(0.0);
        }
    }
    let crisp = (in.glyph.y & CRISP) != 0u;
    var coverage: f32;
    if (in.glyph.y & MORPH) != 0u {
        coverage = morphed(in, crisp, pixel);
    } else {
        coverage = ink(in.glyph.x, crisp, in.local);
    }
    var color = banded(in);
    if (in.glyph.y & SHAPED) != 0u && coverage > 0.0 {
        let half = 0.5 * params.cell_size;
        // The pixel's place in the glyph's own frame, turned into the screen's.
        let own = clamp((in.local - half) / half, vec2(-1.0), vec2(1.0));
        let c = cos(in.tilt.y);
        let s = sin(in.tilt.y);
        let across = vec2(c * own.x - s * own.y, s * own.x + c * own.y);
        color = shape_lit(color, shape_gain(in.sides, across, in.tilt.x));
    }
    if in.sheen.w > 0.0 && coverage > 0.0 {
        let amount = sheen_amount(in.local, array(in.spots0, in.spots1), SHEEN_SPOTS, in.sheen.w, in.tilt.zw);
        color = sheen_lit(color, in.sheen.rgb, amount.x);
    }
    // On snow, a dark outline round the ink (from the distance field), the ink over it.
    var alpha = coverage;
    if in.on_snow > 0.0 {
        let d = outside(in.glyph.x, in.local) - SNOW_OUTLINE * params.cell_size.x;
        alpha = max(coverage, clamp(0.5 - d / max(pixel, 1e-6), 0.0, 1.0));
        color *= coverage / max(alpha, 1e-6);
    }
    return vec4(color, in.color.a * alpha);
}
