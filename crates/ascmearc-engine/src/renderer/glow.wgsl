// The glow layer (`glow.rs`): one quad per glowing glyph, all in one vertex buffer and one draw. A spell
// glow's glyph glows and glints in its colour; an own halo (an altar's) glows about its ink
// alone. Every vertex of a quad carries the glow (flat): its map cell, the darkening, its glyph,
// its colour; the time is the parameters', so a quad stays as it was sent while its glow does.
// `frame.wgsl` is joined before it.
//
// The glyph's halo is drawn here, under the free-glyph layer, and its glints in a second pass
// over it (`params.top`), from the glyph atlas (`glyph_glow.rs::GlyphGlow`).
//
// The map's per-cell flags (`light_flags`, `lighting.rs`) keep the halo to what the player sees:
// it fades by the cell under its pixel, softly across cell edges; nothing over unseen or
// remembered cells or walls, nothing over a cell holding another glyph (a creature, an object, a
// torch), the glyph's own cell left out. Then the LOS mask (`sight.wgsl`, joined before this),
// last: no halo or glint on a pixel whose cell is out of sight, a hard edge.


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
    // 1: the pass over the free-glyph layer, the glyphs' glints alone.
    top: u32,
    // The visual time, and 1 with motion on (else 0): the glints' clock.
    time: f32,
    motion: f32,
}

@group(1) @binding(0) var<uniform> params: GlowParams;
@group(1) @binding(1) var light_flags: texture_2d<u32>;
@group(1) @binding(2) var glyphs: texture_2d<f32>;
@group(1) @binding(3) var glyphs_sampler: sampler;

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
// The glyph slot that means none (`frontend::NO_GLYPH`).
const NO_GLYPH: u32 = 255u;
// `lighting.rs`'s cell flags, and the margin of its textures (cells).
const LIT: u32 = 1u;
const OPAQUE: u32 = 2u;
const OCCUPIED: u32 = 4u;
const MARGIN: i32 = 1;
// Half the width of the soft edge between cells, in cells, either side of the edge.
const SOFT: f32 = 0.22;

struct Vertex {
    // Framebuffer pixels.
    @location(0) position: vec2<f32>,
    // From the glyph's centre, in pixels.
    @location(1) local: vec2<f32>,
    // The glyph's map grid cell, the darkening, and whether the glow is an own halo (1).
    @location(2) cell: vec4<f32>,
    // The glow's colour (linear rgb) and strength.
    @location(3) color: vec4<f32>,
    // The glyph's slot and seed (`glow.rs::pack_glyph`).
    @location(4) glyph: f32,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) cell: vec4<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) glyph: f32,
};

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    out.position = clip_from_pixels(vertex.position);
    out.local = vertex.local;
    out.cell = vertex.cell;
    out.color = vertex.color;
    out.glyph = vertex.glyph;
    return out;
}

// The glyph in atlas slot `slot` at `q`, the pixel's place in its square (0 to 1 across, y
// down; its halo and glints reach into the padding about it): coverage, halo, two glints.
fn glyph_texel(slot: u32, q: vec2<f32>) -> vec4<f32> {
    let s = f32(params.glyph_slot);
    let pad = f32(params.glyph_pad);
    let inner = s - 2.0 * pad;
    // Inside the slot's one-texel border: filtering never reads a neighbour.
    let t = pad + q * inner;
    if any(t < vec2(1.0)) || any(t > vec2(s - 1.0)) {
        return vec4(0.0);
    }
    let origin = vec2<f32>(f32(slot % params.columns), f32(slot / params.columns)) * s;
    let size = vec2<f32>(textureDimensions(glyphs));
    return textureSampleLevel(glyphs, glyphs_sampler, (origin + t) / size, 0.0);
}

// How much of the halo shows over map grid cell `cell`: none where the player does not see it
// now (unseen, remembered, outside the view), where it is a wall, or where another glyph is
// (`OCCUPIED`); all of it elsewhere and on the glyph's own cell `own`.
fn show_cell(cell: vec2<i32>, own: vec2<i32>) -> f32 {
    let t = cell + vec2(MARGIN);
    let size = vec2<i32>(textureDimensions(light_flags));
    if any(t < vec2(0)) || any(t >= size) {
        return 0.0;
    }
    let flags = textureLoad(light_flags, t, 0).r;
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
    return in_sight(light_flags, vec2<i32>(floor((frag - params.grid_origin) / params.cell_size)));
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

// `src` (straight colour, alpha `a`) over a premultiplied `dst`.
fn over(dst: vec4<f32>, rgb: vec3<f32>, a: f32) -> vec4<f32> {
    return vec4(rgb * a + dst.rgb * (1.0 - a), a + dst.a * (1.0 - a));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let frag = in.position.xy;
    if any(frag < params.clip_min) || any(frag >= params.clip_max) {
        return vec4(0.0);
    }
    let clock = vec2(params.time, params.motion);
    let packed = u32(in.glyph);
    let glyph = packed >> 16u;
    let seed = packed & 0xffffu;
    let own_halo = in.cell.w > 0.0;
    // The glyph's own square (and its padding) about the centre, if it has one.
    var glyph_tex = vec4(0.0);
    let near = all(abs(in.local) < vec2(params.glyph_square));
    if params.top == 1u && !near {
        return vec4(0.0);
    }
    if glyph != NO_GLYPH && near {
        glyph_tex = glyph_texel(glyph, in.local / params.glyph_square + vec2(0.5));
    }

    // Over the free-glyph layer: the glyph's glints, nothing else (an own halo has none).
    if params.top == 1u && own_halo {
        return vec4(0.0);
    }
    if params.top == 1u {
        if !sight_at(frag) {
            return vec4(0.0);
        }
        let g = in.color;
        let a_glint = glyph_tex.b * glint(glint_phase(seed, 0u), GLINT_PERIOD_A, clock);
        let b_glint = glyph_tex.a * glint(glint_phase(seed, 1u), GLINT_PERIOD_B, clock);
        let a = min(GLINT_ALPHA * max(a_glint, b_glint) * g.a, 1.0);
        if a <= 0.0 {
            return vec4(0.0);
        }
        return vec4(glint_colour(g.rgb) * in.cell.z, a);
    }

    // The glyph's halo, under the glyph itself (drawn over this layer).
    var ink = vec4(0.0);
    if glyph_tex.g > 0.0 {
        let g = in.color;
        let own = vec2<i32>(round(in.cell.xy));
        let shown = show_at(frag, own);
        // An own halo lies over a map glyph (an altar's), not under a free one: about its ink
        // only, its solid core left as it is drawn (the atlas's outline and the map's may part
        // by a pixel, so the edge is not cut), and reaching a little farther
        // (`OWN_HALO_REACH`: a thin glyph's halo is thin).
        var halo = glyph_tex.g;
        if own_halo {
            halo = pow(halo, OWN_HALO_REACH) * (1.0 - OWN_HALO_CORE * glyph_tex.r);
        }
        ink = over(ink, g.rgb, GLYPH_HALO_ALPHA * halo * g.a * shown);
    }
    if ink.a <= 0.0 {
        return vec4(0.0);
    }
    // A spell effect's darkening dims it as it dims free glyphs.
    return vec4(ink.rgb / ink.a * in.cell.z, ink.a);
}
