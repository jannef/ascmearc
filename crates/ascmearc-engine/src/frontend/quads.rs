//! The two layers a [`Frame`](super::Frame) carries as lists of quads: the free glyphs (glyphs
//! at any sub-pixel position, turned, scaled, or banded) and the glow (a glowing glyph's halo
//! and glints). Each is a list of vertices as its shader takes them,
//! a uniform of plain numbers, and a texture or two.
//!
//! **A quad is four vertices**, its corners clockwise from the top left (y down), drawn as the
//! triangles `0 1 2` and `0 2 3`; quads are drawn in list order, later over earlier. A host
//! makes the indices. An empty list draws nothing.
//!
//! As in [`layers`](super::layers), what changes rarely is an `Option`, sent only when it
//! changed.

use super::layers::Bitmap;

/// The free-glyph layer: over the map console and the glow's halos, under the tint and the UI
/// console. Its glyphs are slots of the frame's [`Atlas`](super::Atlas).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FreeGlyphs {
    pub params: FreeGlyphParams,
    /// The glyphs' quads, when they changed.
    pub vertices: Option<Vec<GlyphVertex>>,
    /// The quads of the first part: the particles of the layer `over` are drawn over these
    /// and under the rest (docs/design/particles.md, 9.1). More than there are: every quad.
    pub split: u32,
    /// The cells under the open sky, when they changed: one byte a cell, 255 open; the quads
    /// flagged [`GLYPH_SKY`] are drawn over those alone. Read by texel, never filtered; every
    /// cell outside it is closed. A host starts with one closed cell.
    pub sky: Option<Bitmap>,
}

/// Glyph flag ([`GlyphVertex::glyph`]`[1]`): read the 1:1 atlas, by texel (the quad is on whole
/// pixels, unscaled and upright). Without it the smooth atlas is read, filtered.
pub const GLYPH_CRISP: u32 = 1;

/// Glyph flag: drawn only over the cells [`FreeGlyphs::sky`] has open, pixel by pixel.
pub const GLYPH_SKY: u32 = 2;

/// Glyph flag: a morph, a shape between the glyph and a second one ([`GlyphVertex::morph`]),
/// drawn from the atlas's distance field ([`Atlas::sdf`](super::Atlas::sdf)): the two glyphs'
/// distances are blended and there is ink where the blend is inside, so one's strokes flow
/// into the other's. At a blend of 0 the glyph is drawn exactly as without the flag, at 1 the
/// second glyph is.
pub const GLYPH_MORPH: u32 = 4;

/// Glyph flag: lit by its shape as the map's glyphs are (`shape.wgsl`), with
/// [`GlyphVertex::shape`]'s lean, strength, and rim and [`FreeGlyphParams::shape_bevel`].
/// Without it the glyph is drawn in its colour alone.
pub const GLYPH_SHAPED: u32 = 8;

/// One corner of a free glyph's quad.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlyphVertex {
    /// Framebuffer position.
    pub position: [f32; 2],
    /// The corner's place in the glyph's cell, in pixels: `[0, 0]` to the cell size.
    pub local: [f32; 2],
    /// Linear RGBA; alpha fades the glyph. With bands, the first band's colour.
    pub color: [f32; 4],
    /// The atlas slot, the flags ([`GLYPH_CRISP`], [`GLYPH_SKY`], [`GLYPH_MORPH`], [`GLYPH_SHAPED`]), the number of colour bands
    /// (fewer than 2: one colour), and the bands' drift in band heights (an `f32`'s bits).
    pub glyph: [u32; 4],
    /// The second, third, and fourth bands' colours (linear RGB; alpha unused).
    pub bands: [[f32; 4]; 3],
    /// With [`GLYPH_MORPH`]: the second glyph's atlas slot, and the blend from the glyph (0)
    /// to it (1), an `f32`'s bits. The colour is [`GlyphVertex::color`] throughout: the client
    /// blends it.
    pub morph: [u32; 2],
    /// With [`GLYPH_SHAPED`]: the lean of the light across the glyph, in the glyph's own frame
    /// (turned with it: [`light_lean`](super::light_lean)'s, at most 1 long), then shape
    /// light's strength and rim.
    pub shape: [f32; 4],
}

/// The free-glyph shader's parameters (its uniform).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FreeGlyphParams {
    /// Nothing of the layer is drawn outside this rectangle.
    pub clip_min: [f32; 2],
    pub clip_max: [f32; 2],
    /// Cell size in pixels: the atlas's slot size.
    pub cell_size: [f32; 2],
    /// Slots per atlas row.
    pub atlas_columns: u32,
    /// Linear size of the smooth atlas relative to the crisp one.
    pub supersample: u32,
    /// The rows of a cell a capital letter covers, top and bottom: where colour bands lie.
    pub ink: [f32; 2],
    /// Framebuffer position of the top-left corner of [`FreeGlyphs::sky`]'s cell (0, 0), and its
    /// cells' size in pixels (at least 1).
    pub sky_origin: [f32; 2],
    pub sky_cell: [f32; 2],
    /// A slot of the atlas's distance field ([`Atlas::sdf`](super::Atlas::sdf)) in texels, and
    /// its texels a pixel of a cell.
    pub sdf_cell: [f32; 2],
    pub sdf_scale: f32,
    /// Shape light's bevel, in pixels of the cell, and how much a glyph's side toward the light
    /// gains across the whole glyph ([`GLYPH_SHAPED`]).
    pub shape_bevel: f32,
    pub shape_tilt: f32,
}

/// The glow layer, drawn twice from the same quads: under the free glyphs (the halos) and over
/// them (the glints on the glyphs). The shader tells the two by a number the host sets; the
/// frame says nothing of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Glow {
    pub params: GlowParams,
    /// The glows' quads, when they changed.
    pub vertices: Option<Vec<GlowVertex>>,
    /// The glowing glyphs' atlas, when it changed.
    pub atlas: Option<GlowAtlas>,
}

/// The glyph slot that means none ([`GlowVertex::glyph`]`[0]`).
pub const NO_GLYPH: u32 = 255;

/// One corner of a glow's quad: a glyph's square. Every corner of a quad carries the same
/// values but for its position.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlowVertex {
    /// Framebuffer position.
    pub position: [f32; 2],
    /// The corner from the glyph's centre, in pixels.
    pub local: [f32; 2],
    /// The map cell at the centre, the darkening (1 none), and whether the glow is an own halo
    /// (1: about the glyph's ink only, no glints; 0: a glow with glints).
    pub cell: [f32; 4],
    /// The glow's colour, linear RGB, and its strength.
    pub color: [f32; 4],
    /// The glyph's slot in [`Glow::atlas`] ([`NO_GLYPH`]: none) and a seed for its glints'
    /// beats as one number, `slot << 16 | seed`; the visual time; and whether things move (0
    /// or 1).
    pub glyph: [f32; 3],
}

/// The glow shader's parameters (its uniform).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlowParams {
    /// Nothing of the layer is drawn outside this rectangle.
    pub clip_min: [f32; 2],
    pub clip_max: [f32; 2],
    /// Framebuffer position of the map console's cell (0, 0) and its cell size: where a pixel's
    /// cell is in the flags of [`Frame::light`](super::Frame::light), which the shader reads.
    pub grid_origin: [f32; 2],
    pub cell_size: [f32; 2],
    /// [`Glow::atlas`]'s slot side and padding in texels, its slots per row, and the square a
    /// slot holds, in pixels.
    pub glyph_slot: u32,
    pub glyph_pad: u32,
    pub columns: u32,
    pub glyph_square: f32,
    /// 1: the glints are overbright, so they bloom.
    pub bloom: f32,
}

/// The glowing glyphs' atlas: a grid of square slots of four bytes a texel (`Rgba8Unorm`), read
/// with linear filtering: the glyph's coverage, its halo, and two glints. The slot size, the
/// padding, and the slots per row are in [`GlowParams`]. A host starts with one empty texel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GlowAtlas {
    /// Width and height in texels, each at least 1.
    pub size: [u32; 2],
    /// `size[0] × size[1] × 4` bytes, rows top to bottom.
    pub pixels: Vec<u8>,
}
