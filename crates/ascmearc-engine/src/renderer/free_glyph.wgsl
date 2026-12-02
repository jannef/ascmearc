// Free-glyph layer: one quad per glyph, all in one vertex buffer and one draw. `frame.wgsl`,
// `sdf.wgsl`, and `shape.wgsl` are joined before it.
//
// Vertex positions are framebuffer pixels; the vertex shader maps them straight to clip space
// (`clip_from_pixels`), so glyphs line up with the console grids pixel for pixel. A glyph at rest (whole-pixel position,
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
// glyphs take it in the console: its lean, strength, and rim come with it (the client works the
// lean out of the light where the glyph is, turned into the glyph's own frame).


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
    // Shape light's bevel, in pixels of the cell, and how much a glyph's side toward the light
    // gains (`shape_gain`).
    shape_bevel: f32,
    shape_tilt: f32,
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

struct Vertex {
    // Framebuffer pixels.
    @location(0) position: vec2<f32>,
    // Position inside the glyph's slot, in 1:1 atlas pixels.
    @location(1) local: vec2<f32>,
    // Linear RGB and alpha.
    @location(2) color: vec4<f32>,
    // Atlas slot, flags, band count, and band drift (f32 bits).
    @location(3) glyph: vec4<u32>,
    // A banded glyph's second, third, and fourth colours (linear RGB).
    @location(4) band1: vec4<f32>,
    @location(5) band2: vec4<f32>,
    @location(6) band3: vec4<f32>,
    // A morph's second atlas slot and its blend (f32 bits).
    @location(7) morph: vec2<u32>,
    // Shape light: the lean (the glyph's own pixels), the strength, and the rim.
    @location(8) shape: vec4<f32>,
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
    @location(7) @interpolate(flat) shape: vec4<f32>,
};

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    out.position = clip_from_pixels(vertex.position);
    out.local = vertex.local;
    out.color = vertex.color;
    out.glyph = vertex.glyph;
    out.band1 = vertex.band1.rgb;
    out.band2 = vertex.band2.rgb;
    out.band3 = vertex.band3.rgb;
    out.morph = vertex.morph;
    out.shape = vertex.shape;
    return out;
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

// The distance field of the glyph in atlas slot `index` about `local` (`sdf_shape`).
fn slot_shape(index: u32, local: vec2<f32>) -> SdfShape {
    let slot = vec2<f32>(f32(index % params.atlas_columns), f32(index / params.atlas_columns));
    return sdf_shape(sdf, smooth_sampler, slot, params.sdf_cell, params.sdf_scale, local);
}

// The glyph's distance field at this pixel, for shape light: a morph's the blend of its two
// glyphs' (as its shape is).
fn glyph_field(in: VertexOutput) -> SdfShape {
    let own = slot_shape(in.glyph.x, in.local);
    if (in.glyph.y & MORPH) == 0u {
        return own;
    }
    let t = clamp(bitcast<f32>(in.morph.y), 0.0, 1.0);
    let other = slot_shape(in.morph.x, in.local);
    return SdfShape(mix(own.outside, other.outside, t), mix(own.gradient, other.gradient, t));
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
        let across = (in.local - half) / half;
        let gain = shape_gain(
            glyph_field(in),
            in.shape.xy,
            in.shape.z,
            in.shape.w,
            params.shape_bevel,
            across,
            params.shape_tilt,
        );
        color = shape_lit(color, gain);
    }
    return vec4(color, in.color.a * coverage);
}
