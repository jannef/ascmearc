// The glow layer (`glow.rs`): an instance per glowing glyph, a quad about its square. A spell
// glow's glyph glows and glints in its colour; an own halo (an altar's) glows about its ink alone.
// The time is the parameters', so an instance stays as it was sent while its glow does.
// `frame.wgsl` is joined before it.
//
// Two draws of the same instances, from the glyph atlas (`glyph_glow.rs::GlyphGlow`): `halo`
// under the free-glyph layer, and `glints` over it.
//
// The map's per-cell light flags (`cell_facts.wgsl`'s `light_flags`, `lighting.rs`) keep the halo
// to what the player sees: it fades by the cell under its pixel, softly across cell edges; nothing
// over unseen or remembered cells or walls, nothing over a cell holding another glyph (a creature,
// an object, a torch), the glyph's own cell left out. Then the LOS mask (`sight.wgsl`, joined
// before this), last: no halo or glint on a pixel whose cell is out of sight, a hard edge.

struct GlowParams {
    // Framebuffer rectangle outside of which nothing is drawn (the map viewport).
    clip_min: vec2<f32>,
    clip_max: vec2<f32>,
    // Framebuffer position of the map grid's cell (0, 0), and the cell size, in pixels.
    grid_origin: vec2<f32>,
    cell_size: vec2<f32>,
    // The glyph atlas's slot side and padding (texels), slots per row, and its square (pixels).
    glyph_slot: u32,
    glyph_pad: u32,
    columns: u32,
    glyph_square: f32,
    // 1 with the `glow` switch on (glints bloom), else 0.
    bloom: f32,
    // The visual time, and 1 with motion on (else 0): the glints' clock.
    time: f32,
    motion: f32,
}

@group(1) @binding(0) var<uniform> params: GlowParams;
@group(1) @binding(1) var glyphs: texture_2d<f32>;
@group(1) @binding(2) var glyphs_sampler: sampler;

const TAU: f32 = 6.2831853;

// The glyph's halo.
const GLYPH_HALO_ALPHA: f32 = 0.6;
// An own halo's (an altar's) reach: its blur raised to this power, so it spreads farther.
const OWN_HALO_REACH: f32 = 0.6;
// How much less of it lies over the glyph's own ink (1 none, 0 as much as about it).
const OWN_HALO_CORE: f32 = 0.5;
// `glow.rs`: the glints' periods and sharpness, their opacity, how far toward white, and how
// overbright with the `glow` switch on.
const GLINT_PERIOD_A: f32 = 5.3;
const GLINT_PERIOD_B: f32 = 7.1;
const GLINT_SHARP: f32 = 24.0;
const GLINT_ALPHA: f32 = 0.9;
const GLINT_WHITE: f32 = 0.75;
const GLINT_BLOOM: f32 = 1.5;
// Half the width of the soft edge between cells, in cells, either side of the edge.
const SOFT: f32 = 0.22;

struct Instance {
    // The glyph's centre, in framebuffer pixels.
    @location(0) center: vec2<f32>,
    // The glyph's map grid cell, the darkening, and whether the glow is an own halo (1).
    @location(1) cell: vec4<f32>,
    // The glow's colour (linear rgb) and strength.
    @location(2) color: vec4<f32>,
    // The glyph's slot and seed: `slot << 16 | seed`.
    @location(3) glyph: u32,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    // From the glyph's centre, in pixels.
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) cell: vec4<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) glyph: u32,
};

// The glyph's square and a pixel more, a strip that begins at its top right corner.
@vertex
fn vertex(@builtin(vertex_index) index: u32, glow: Instance) -> VertexOutput {
    let corner = vec2(select(1.0, -1.0, (index & 1u) == 1u), select(-1.0, 1.0, index >= 2u));
    var out: VertexOutput;
    out.local = corner * (params.glyph_square + 1.0);
    out.position = clip_from_pixels(glow.center + out.local);
    out.cell = glow.cell;
    out.color = glow.color;
    out.glyph = glow.glyph;
    return out;
}

// The glow's glyph at the pixel (its halo and glints reach into the padding about its square):
// coverage, halo, two glints. None outside the map's rectangle.
fn glyph_texel(in: VertexOutput) -> vec4<f32> {
    let frag = in.position.xy;
    if any(frag < params.clip_min) || any(frag >= params.clip_max) {
        return vec4(0.0);
    }
    let s = f32(params.glyph_slot);
    let pad = f32(params.glyph_pad);
    let inner = s - 2.0 * pad;
    // Inside the slot's one-texel border: filtering never reads a neighbour.
    let t = pad + (in.local / params.glyph_square + vec2(0.5)) * inner;
    if any(t < vec2(1.0)) || any(t > vec2(s - 1.0)) {
        return vec4(0.0);
    }
    let origin = slot_of(in.glyph >> 16u, params.columns) * s;
    let size = vec2<f32>(textureDimensions(glyphs));
    return textureSampleLevel(glyphs, glyphs_sampler, (origin + t) / size, 0.0);
}

// How much of the halo shows over map grid cell `cell`: none where the player does not see it
// now (unseen, remembered, outside the view), where it is a wall, or where another glyph is
// (`OCCUPIED`); all of it elsewhere and on the glyph's own cell `own`.
fn show_cell(cell: vec2<i32>, own: vec2<i32>) -> f32 {
    let flags = light_flags(cell + vec2(LIGHT_MARGIN));
    if (flags & (LIT | OPAQUE)) != LIT {
        return 0.0;
    }
    if (flags & OCCUPIED) != 0u && any(cell != own) {
        return 0.0;
    }
    return 1.0;
}

// Whether the map cell under framebuffer position `frag` is in sight (`sight.wgsl`).
fn sight_at(frag: vec2<f32>) -> bool {
    return in_sight(vec2<i32>(floor((frag - params.grid_origin) / params.cell_size)));
}

// `show_cell` at framebuffer position `frag`, eased from cell to cell over `SOFT` either side
// of their edge: a soft edge, but for the LOS mask's, a cut (none on a pixel out of sight).
fn show_at(frag: vec2<f32>, own: vec2<i32>) -> f32 {
    if !sight_at(frag) {
        return 0.0;
    }
    let c = (frag - params.grid_origin) / params.cell_size - vec2(0.5);
    let base = vec2<i32>(floor(c));
    let f = smoothstep(vec2(0.5 - SOFT), vec2(0.5 + SOFT), c - floor(c));
    let top = mix(show_cell(base, own), show_cell(base + vec2(1, 0), own), f.x);
    let bottom = mix(show_cell(base + vec2(0, 1), own), show_cell(base + vec2(1, 1), own), f.x);
    return mix(top, bottom, f.y);
}

// `glow.rs::glint_phase` and `glint`: glint `g` of a glyph's (`seed`), and how bright it is at
// the frame's time (`clock`: the visual time, and 1 with motion on, from `params`): a moment's
// sparkle, then gone. None without motion or with reduced effects.
fn glint_phase(seed: u32, g: u32) -> f32 {
    return fract(f32(seed) * 0.137036 + f32(g) * 0.5);
}

fn glint(phase: f32, period: f32, clock: vec2<f32>) -> f32 {
    let s = max(sin(TAU * (clock.x / period + phase)), 0.0);
    return pow(s, GLINT_SHARP) * clock.y;
}

// A glint's colour: the glow's colour most of the way to white, and overbright with the `glow`
// switch on (`params.bloom`), so the bloom gives it a tiny star.
fn glint_colour(rgb: vec3<f32>) -> vec3<f32> {
    return mix(rgb, vec3(1.0), GLINT_WHITE) * (1.0 + GLINT_BLOOM * params.bloom);
}

// The glyph's halo, under the glyph itself (drawn over this layer).
@fragment
fn halo(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex = glyph_texel(in);
    if tex.g <= 0.0 {
        return vec4(0.0);
    }
    // An own halo lies over a map glyph (an altar's), not under a free one: about its ink only,
    // its solid core left as it is drawn (the atlas's outline and the map's may part by a pixel,
    // so the edge is not cut), and reaching a little farther (a thin glyph's halo is thin).
    var a = tex.g;
    if in.cell.w > 0.0 {
        a = pow(a, OWN_HALO_REACH) * (1.0 - OWN_HALO_CORE * tex.r);
    }
    let shown = show_at(in.position.xy, vec2<i32>(round(in.cell.xy)));
    // A spell effect's darkening dims it as it dims free glyphs.
    return vec4(in.color.rgb * in.cell.z, GLYPH_HALO_ALPHA * a * in.color.a * shown);
}

// The glyph's glints, over it; an own halo has none.
@fragment
fn glints(in: VertexOutput) -> @location(0) vec4<f32> {
    if in.cell.w > 0.0 || !sight_at(in.position.xy) {
        return vec4(0.0);
    }
    let tex = glyph_texel(in);
    let clock = vec2(params.time, params.motion);
    let seed = in.glyph & 0xffffu;
    let first = tex.b * glint(glint_phase(seed, 0u), GLINT_PERIOD_A, clock);
    let second = tex.a * glint(glint_phase(seed, 1u), GLINT_PERIOD_B, clock);
    let a = min(GLINT_ALPHA * max(first, second) * in.color.a, 1.0);
    return vec4(glint_colour(in.color.rgb) * in.cell.z, a);
}
