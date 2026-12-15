//! The two layers a [`Frame`](super::Frame) carries as lists for the GPU: the free glyphs
//! (glyphs at any sub-pixel position, turned, scaled, or banded) and the glow (a glowing glyph's
//! halo and glints). Each is a list as its shader takes it, a uniform of plain numbers, and a
//! texture or two.
//!
//! **A free glyph is one instance** ([`GlyphInstance`]): its quad's corners and turn, and what
//! it draws; the host makes the four corners. **A glow is a quad of four vertices**
//! ([`GlowVertex`]), its corners clockwise from the top left (y down), drawn as the triangles
//! `0 1 2` and `0 2 3`; the host makes the indices. Both are drawn in list order, later over
//! earlier. An empty list draws nothing.
//!
//! As in [`layers`](super::layers), what changes rarely is an `Option`, sent only when it
//! changed.

use super::layers::Bitmap;

/// The free-glyph layer: over the map console and the glow's halos, under the tint and the UI
/// console. Its glyphs are slots of the frame's [`Atlas`](super::Atlas).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FreeGlyphs {
    pub params: FreeGlyphParams,
    /// The glyphs, when they may have changed (none when every producer kept its own).
    pub instances: Option<Vec<GlyphInstance>>,
    /// The looks the glyphs name ([`GlyphLook`]), sent with them: `Some` whenever
    /// [`FreeGlyphs::instances`] is.
    pub looks: Option<Vec<GlyphLook>>,
    /// The glyphs of the first part: the particles of the layer `over` are drawn over these
    /// and under the rest (docs/design/particles.md, 9.1). More than there are: every glyph.
    pub split: u32,
    /// The cells under the open sky, when they changed: one byte a cell, 255 open; the glyphs
    /// flagged [`GLYPH_SKY`] are drawn over those alone. Read by texel, never filtered; every
    /// cell outside it is closed. A host starts with one closed cell.
    pub sky: Option<Bitmap>,
}

/// Glyph flag ([`GlyphInstance::glyph`]`[1]`): read the 1:1 atlas, by texel (the quad is on
/// whole pixels, unscaled and upright). Without it the smooth atlas is read, filtered.
pub const GLYPH_CRISP: u32 = 1;

/// Glyph flag: drawn only over the cells [`FreeGlyphs::sky`] has open, pixel by pixel.
pub const GLYPH_SKY: u32 = 2;

/// Glyph flag: a morph, a shape between the glyph and a second one ([`GlyphInstance::morph`]),
/// drawn from the atlas's distance field ([`Atlas::sdf`](super::Atlas::sdf)): the two glyphs'
/// distances are blended and there is ink where the blend is inside, so one's strokes flow
/// into the other's. At a blend of 0 the glyph is drawn exactly as without the flag, at 1 the
/// second glyph is.
pub const GLYPH_MORPH: u32 = 4;

/// Glyph flag: lit by its shape as the map's glyphs are (`shape.wgsl`), with
/// [`GlyphInstance::tilt`]: the host reads the way the light falls across it from the map's
/// light ([`Frame::light`](super::Frame::light)) at its rectangle's centre, before its curve
/// moves it ([`FreeGlyphParams::grid_origin`]). Without it the glyph is drawn in its colour
/// alone.
pub const GLYPH_SHAPED: u32 = 8;

/// Glyph flag: lit by the map's light ([`Frame::light`](super::Frame::light)) in the vertex
/// shader, as the console lights a map glyph (`lighting.wgsl::light_at` and `shade`): the
/// light at [`GlyphInstance::light`]'s point, or where that cell is not lit at its home, with
/// [`GlyphInstance::shade`]'s floor times [`FreeGlyphParams::keep`]; where neither is lit, the
/// colour times `keep`. The colour and the bands are the glyph's unlit ones, so its instance
/// stays the same while the light under it changes.
pub const GLYPH_LIT: u32 = 16;

/// Glyph flag: light itself (a burning missile): its colour and bands times
/// [`FreeGlyphParams::keep`] alone, whatever the light under it.
pub const GLYPH_LIGHT: u32 = 32;

/// Glyph flag: after the light ([`GLYPH_LIT`], [`GLYPH_LIGHT`]), its colour and bands kept at
/// most 1 (bright light alone never blooms) and then multiplied by [`GlyphInstance::shade`]'s
/// gain (a glowing glyph's, past 1, for bloom).
pub const GLYPH_GLOW: u32 = 64;

/// Glyph flag: the unaware mark's breath ([`GlyphLook::far`]): the glyph's colour and its
/// bands' go from theirs in the instance to their look's and back, by
/// `breathe(time, BREATH_PERIOD, phase)` (`free_glyph.wgsl`).
pub const GLYPH_BREATH: u32 = 128;

/// Glyph flag: the borders between its colour bands sway up and down, by
/// `SWAY × sin(TAU (time / SWAY_PERIOD + phase))` band heights on top of its drift
/// (`free_glyph.wgsl`).
pub const GLYPH_SWAY: u32 = 256;

/// Glyph flag: a `shimmer`, its colour and its bands' moving toward its look's
/// [`GlyphLook::tint`] by `shimmer_mix(time, rate, phase)` (`anim.wgsl`).
pub const GLYPH_SHIMMER: u32 = 512;

/// Glyph flag: a `cycle`, drawn as the frame of its look's [`GlyphLook::frames`] that
/// `cycle_frame(time, rate, phase, count)` picks (`anim.wgsl`) instead of its atlas slot.
pub const GLYPH_CYCLE: u32 = 1024;

/// The flags a glyph's look serves ([`GlyphLook`]): with any of them the glyph changes with the
/// frame's visual time on the host. The look's colours, like the instance's, are unlit: the
/// shader applies the look first and then the light ([`GLYPH_LIT`], [`GLYPH_LIGHT`],
/// [`GLYPH_GLOW`]).
pub const GLYPH_LOOKS: u32 = GLYPH_BREATH | GLYPH_SWAY | GLYPH_SHIMMER | GLYPH_CYCLE;

/// A glyph's curve ([`GlyphInstance::curve`]`[0]`): none, the glyph stays where its rectangle is.
pub const CURVE_STILL: u32 = 0;

/// A glyph's curve: `wave`, a bob of `amount` cell widths with a smaller sideways sway (an
/// ellipse), `rate` times a second, behind by `phase` cycles. The glyph moves by
/// `(WAVE_SWAY cos a, sin a) × amount × cell.x` with `a = TAU (time × rate − phase)`
/// (`anim.wgsl::wave_offset`).
pub const CURVE_WAVE: u32 = 1;

/// A glyph's curve: `pulse`, a heartbeat at `rate` beats a minute, ahead by `phase` beats: the
/// glyph grows about its centre to `1 + amount × heartbeat(time × rate / 60 + phase)`, 1 at
/// rest (`anim.wgsl::pulse_scale`).
pub const CURVE_PULSE: u32 = 2;

/// One free glyph, drawn as a quad whose four corners the host makes. Corner `k`, clockwise
/// from the top left (y down), is the unturned rectangle's corner `c` (from [`min`] and
/// [`max`]) turned about its centre: `centre + turn.rotate(c - centre)` with `centre = (min +
/// max) * 0.5`, in that order of operations; its place in the glyph's cell is `[0, 0]`,
/// `[cell.x, 0]`, the cell, or `[0, cell.y]` ([`FreeGlyphParams::cell_size`]).
///
/// A glyph on a curve ([`GlyphInstance::curve`]) is animated by the host from the frame's
/// visual time, so its instance stays the same while it only animates: it is a cell-sized glyph
/// whose cell's top-left corner is `min` (`max` is `min` plus [`FreeGlyphParams::cell_size`]);
/// at each frame the curve moves that corner by `offset` and scales the cell about its centre
/// by `scale`, and the rectangle is `min' = min + offset + (cell − cell × scale) × 0.5`,
/// `max' = min' + cell × scale`, in that order of operations, before the turn. A curve that
/// moves or scales the glyph draws it from the smooth atlas, whatever [`GLYPH_CRISP`] says.
///
/// [`min`]: GlyphInstance::min
/// [`max`]: GlyphInstance::max
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlyphInstance {
    /// Framebuffer position of the unturned quad's top-left and bottom-right corners.
    pub min: [f32; 2],
    pub max: [f32; 2],
    /// The turn about the quad's centre as its cosine and sine, clockwise on screen (y down):
    /// `[1, 0]` is upright.
    pub turn: [f32; 2],
    /// Linear RGBA; alpha fades the glyph. With bands, the first band's colour.
    pub color: [f32; 4],
    /// The atlas slot, the flags ([`GLYPH_CRISP`], [`GLYPH_SKY`], [`GLYPH_MORPH`],
    /// [`GLYPH_SHAPED`], [`GLYPH_LIT`], [`GLYPH_LIGHT`], [`GLYPH_GLOW`], and those of
    /// [`GLYPH_LOOKS`]), the number of colour bands (fewer than 2: one colour) in the low 8 bits
    /// with, above them, the row of [`FreeGlyphs::looks`] its look is (read only with a flag of
    /// [`GLYPH_LOOKS`]), and the bands' drift in band heights (an `f32`'s bits).
    pub glyph: [u32; 4],
    /// The second, third, and fourth bands' colours (linear RGB).
    pub bands: [[f32; 3]; 3],
    /// With [`GLYPH_MORPH`]: the second glyph's atlas slot, and the blend from the glyph (0)
    /// to it (1), an `f32`'s bits. The colour is [`GlyphInstance::color`] throughout: the
    /// client blends it.
    pub morph: [u32; 2],
    /// With [`GLYPH_SHAPED`]: shape light's tilt, the glyph's turn in radians (the angle of
    /// [`GlyphInstance::turn`]), so the shader finds the screen's directions in the glyph, and
    /// with [`GLYPH_LIT`] too, how shiny the thing is, 0 to 1, and how many facets it has, 1
    /// (smooth) or more (the painted highlights, `shape.wgsl`'s `sheen_spots`; shine 0 none).
    pub tilt: [f32; 4],
    /// The curve the host animates the glyph by: its kind ([`CURVE_STILL`], [`CURVE_WAVE`],
    /// [`CURVE_PULSE`]), and its rate, amount, and phase (each an `f32`'s bits).
    pub curve: [u32; 4],
    /// With [`GLYPH_LIT`]: the point whose light it takes, then its home's, in the map
    /// console's cells (cell `c` spans `c` to `c + 1`; the light grid's margin is the
    /// shader's).
    pub light: [f32; 4],
    /// With [`GLYPH_LIT`], the readability floor; with [`GLYPH_GLOW`], the gain.
    pub shade: [f32; 2],
}

/// What the host changes of a glyph with the frame's visual time besides its curve: a row the
/// glyph names ([`GlyphInstance::glyph`]`[2]`) when it has a flag of [`GLYPH_LOOKS`], so a
/// glyph that only animates is the same instance and the same row frame after frame. Each
/// field is read only under its flag.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlyphLook {
    /// [`GLYPH_BREATH`]: the glyph's colour and its second, third, and fourth bands' at the
    /// breath's far end (linear RGB); the instance's are those at its near end.
    pub far: [[f32; 3]; 4],
    /// [`GLYPH_SHIMMER`]: the colour it shimmers toward (linear RGB).
    pub tint: [f32; 3],
    /// [`GLYPH_CYCLE`]: its frames' atlas slots, two to a word, the first in the low half.
    pub frames: [u32; 4],
    /// Its phase in cycles, for all of them.
    pub phase: f32,
    /// A [`GLYPH_SHIMMER`]'s speed (times a second), a [`GLYPH_CYCLE`]'s frames a second.
    pub rate: f32,
    /// A [`GLYPH_CYCLE`]'s number of frames, 1 to 8.
    pub count: u32,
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
    /// Framebuffer position of the map console's cell (0, 0) and its cell size: where a shaped
    /// glyph's centre is in the map's light ([`GLYPH_SHAPED`]; the light grid has a margin of
    /// a cell the shader knows, as the console's has).
    pub grid_origin: [f32; 2],
    pub grid_cell: [f32; 2],
    /// Shape light's share at which a side lights its half fully
    /// ([`ConsoleParams::shape_lean`](super::ConsoleParams::shape_lean)).
    pub shape_lean: f32,
    /// The share of light and of the readability floor kept while spell effects or slow eyes
    /// darken the view, for the glyphs flagged [`GLYPH_LIT`] or [`GLYPH_LIGHT`]; 1 when they
    /// do not.
    pub keep: f32,
    /// The map's air (`ConsoleParams::air_dim`, `air_glow`, `air_color`): a glyph flagged
    /// `GLYPH_LIT` is seen through the air on its cell as the map's ground is; 0 for both turns
    /// it off.
    pub air_dim: f32,
    pub air_glow: f32,
    pub air_color: [f32; 3],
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

/// The glyph slot that means none (in [`GlowVertex::glyph`]).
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
    /// beats as one number, `slot << 16 | seed`. Nothing in a vertex changes with the time
    /// ([`GlowParams::time`]), so unchanged glows are not sent again.
    pub glyph: f32,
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
    /// The visual time in seconds, for the glints' beats, and whether the glints move (0 or 1:
    /// none without motion).
    pub time: f32,
    pub motion: f32,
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
