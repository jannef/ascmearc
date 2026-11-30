//! The two layers a [`Frame`](super::Frame) carries as lists of quads: the free glyphs (glyphs
//! at any sub-pixel position, turned, scaled, or banded) and the circles (a glowing glyph's
//! halo and glints, and a circle's rings). Each is a list of vertices as its shader takes them,
//! a uniform of plain numbers, and a texture or two.
//!
//! **A quad is four vertices**, its corners clockwise from the top left (y down), drawn as the
//! triangles `0 1 2` and `0 2 3`; quads are drawn in list order, later over earlier. A host
//! makes the indices. An empty list draws nothing.
//!
//! As in [`layers`](super::layers), what changes rarely is an `Option`, sent only when it
//! changed.

use super::layers::Bitmap;

/// The free-glyph layer: over the map console and the circles, under the tint and the UI
/// console. Its glyphs are slots of the frame's [`Atlas`](super::Atlas).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FreeGlyphs {
    pub params: FreeGlyphParams,
    /// The glyphs' quads, when they changed.
    pub vertices: Option<Vec<GlyphVertex>>,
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
    /// The atlas slot, the flags ([`GLYPH_CRISP`], [`GLYPH_SKY`]), the number of colour bands
    /// (fewer than 2: one colour), and the bands' drift in band heights (an `f32`'s bits).
    pub glyph: [u32; 4],
    /// The second, third, and fourth bands' colours (linear RGB; alpha unused).
    pub bands: [[f32; 4]; 3],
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
}

/// The circle layer, drawn twice from the same quads: under the free glyphs (the halos and the
/// lines) and over them (the glints on the glyphs). The shader tells the two by a number the
/// host sets; the frame says nothing of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Circles {
    pub params: CircleParams,
    /// The circles' quads, when they changed.
    pub vertices: Option<Vec<CircleVertex>>,
    /// The glowing glyphs' atlas, when it changed.
    pub glow: Option<GlowAtlas>,
}

/// The glyph slot that means none ([`CircleVertex::under`]`[3]`).
pub const NO_GLYPH: u32 = 255;

/// One corner of a circle's quad. Every corner of a quad carries the same values but for its
/// position.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CircleVertex {
    /// Framebuffer position.
    pub position: [f32; 2],
    /// The corner from the circle's centre, in pixels.
    pub local: [f32; 2],
    /// The cell height in pixels, the darkening (1 none), and the map cell at the centre.
    pub shape: [f32; 4],
    /// The buffs' circle and the hexes': each its figure's packed head and that of the figure
    /// it changes from (0: no circle).
    pub rings: [[u32; 2]; 2],
    /// Each circle's angle, fade, blend, and place.
    pub motion: [[f32; 4]; 2],
    /// Half the size of the glyph's ink at the centre in pixels, the visual time, and whether
    /// things move (0 or 1).
    pub ink: [f32; 4],
    /// The earlier circle this one passes under (its centre from this one's and its radius, in
    /// pixels; radius 0: none), and the glyph's slot in [`Circles::glow`] ([`NO_GLYPH`]: none)
    /// and a seed for its glints' beats as one number, `slot << 16 | seed`.
    pub under: [f32; 4],
    /// A halo of the circle's own colour (linear RGB and strength; strength 0: none).
    pub tint: [f32; 4],
}

/// The circle shader's parameters (its uniform).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CircleParams {
    /// Nothing of the layer is drawn outside this rectangle.
    pub clip_min: [f32; 2],
    pub clip_max: [f32; 2],
    /// Framebuffer position of the map console's cell (0, 0) and its cell size: where a pixel's
    /// cell is in the flags of [`Frame::light`](super::Frame::light), which the shader reads.
    pub grid_origin: [f32; 2],
    pub cell_size: [f32; 2],
    /// [`Circles::glow`]'s slot side and padding in texels, its slots per row, and the square a
    /// slot holds, in pixels.
    pub glyph_slot: u32,
    pub glyph_pad: u32,
    pub columns: u32,
    pub glyph_square: f32,
    /// The glows' strength (0 off, 1 on).
    pub halo: f32,
    /// 1: the glints are overbright, so they bloom.
    pub bloom: f32,
    /// 1: the rings and the polygon are drawn; 0: the glyphs' glow alone.
    pub lines: u32,
    /// The colours a circle's packed head names by number: linear RGBA.
    pub schools: [[f32; 4]; 8],
}

/// The glowing glyphs' atlas: a grid of square slots of four bytes a texel (`Rgba8Unorm`), read
/// with linear filtering: the glyph's coverage, its halo, and two glints. The slot size, the
/// padding, and the slots per row are in [`CircleParams`]. A host starts with one empty texel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GlowAtlas {
    /// Width and height in texels, each at least 1.
    pub size: [u32; 2],
    /// `size[0] × size[1] × 4` bytes, rows top to bottom.
    pub pixels: Vec<u8>,
}
