//! The layers a [`Frame`](super::Frame) carries: the glyph atlas, the two consoles, and the
//! visual light, each as its shader takes it (byte grids and bitmaps, sizes in cells or texels,
//! positions in framebuffer pixels, colours as named here).
//!
//! **What changes rarely is sent only when it changed** (`Option`: `None` means "as it was").
//! The client knows what changed; a host keeps what it was last given, and so takes what every
//! frame carries, in order, whether or not it draws that frame.
//!
//! **The contract's two ends:**
//!
//! - **A host draws nothing before the first
//!   [`InputEvent::Resized`](super::InputEvent::Resized) has arrived.** The frames before it
//!   are of a client that has laid nothing out: no atlas, consoles of one transparent cell,
//!   parameters of a cell size of zero. A host still takes what they carry. The first frame
//!   after the first `Resized` carries everything.
//! - **A host that lost what it was given asks for it again** with
//!   [`InputEvent::SurfaceLost`](super::InputEvent::SurfaceLost): the next frame carries every
//!   one of these fields, changed or not, here and in [`quads`](super::quads). The client keeps
//!   no copy of what it sent, so it makes them again (the atlases are rasterized anew).

/// A bitmap of one byte a pixel, rows top to bottom.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bitmap {
    /// Width and height in pixels.
    pub size: [u32; 2],
    /// `size[0] × size[1]` bytes.
    pub pixels: Vec<u8>,
}

/// The glyph atlas: a grid of equal slots, each a little bitmap (coverage, 0 to 255) that a
/// cell names by its number, row-major, and the character it draws ([`Atlas::chars`]). The
/// slot size and the slots per row are in each layer's parameters
/// ([`ConsoleParams::cell_size`], [`ConsoleParams::atlas_columns`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Atlas {
    /// Slots of one cell each, drawn pixel for pixel (read by texel, never filtered).
    pub crisp: Bitmap,
    /// The same slots [`ConsoleParams::supersample`] times larger, read with linear filtering
    /// by glyphs that move within their cell, slide, or scale.
    pub smooth: Bitmap,
    /// The slots' signed distance field, read with linear filtering by the free glyphs that
    /// morph ([`GLYPH_MORPH`](super::GLYPH_MORPH)) and by the painted highlights
    /// ([`Cells::shiny`]): the same slots, as many a row, each
    /// [`FreeGlyphParams::sdf_cell`](super::FreeGlyphParams::sdf_cell) texels. A byte `b` is
    /// the distance from the texel to the edge of its slot's ink, `(`[`SDF_EDGE`]` - b / 255)
    /// × `[`SDF_RANGE`] slot widths: positive outside the ink, clamped at both ends. A host
    /// starts with one texel, and a client that morphs and paints nothing may send one.
    pub sdf: Bitmap,
    /// The character each slot draws, one a slot in slot order: what a host that draws
    /// characters, not bitmaps, shows for a cell (the terminal's, `crates/ascmearc-tui`). The
    /// GPU hosts never read it.
    pub chars: Vec<char>,
}

/// The level of a byte of [`Atlas::sdf`] on the edge of the ink, of 1: more is inside.
pub const SDF_EDGE: f32 = 0.75;

/// The distance the bytes of [`Atlas::sdf`] span, in slot widths: three quarters of one outside
/// the ink and a quarter inside, in steps of 1/255.
pub const SDF_RANGE: f32 = 1.0;

/// One console layer: a grid of cells drawn by the console shader.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Console {
    pub params: ConsoleParams,
    /// The cells, when they changed.
    pub cells: Option<Cells>,
}

/// A console's cells as five grids of four bytes a cell (the ground's eight), row-major, and its
/// shiny cells.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cells {
    /// Columns and rows, each at least 1 (an empty console is one transparent cell).
    pub size: [u32; 2],
    /// The atlas slot (low byte, high byte), running water's flow, the depth blur.
    pub glyphs: Vec<u8>,
    /// The glyph's colour, sRGB, a byte a channel; alpha 255, [`TILTED_ALPHA`] on an object's cell
    /// (shape light lights it from its sides), or 0 on a transparent cell.
    pub fg: Vec<u8>,
    /// The background, as [`Cells::fg`]; alpha 255, or 0 on a transparent cell.
    pub bg: Vec<u8>,
    /// The animation table entry plus one (0 is still), the phase, the glow, and [`HIDDEN`] where
    /// the glyph is not drawn (a glyph over it stands in for it; it still casts its shadow from
    /// the sky), else 0.
    pub anims: Vec<u8>,
    /// The ground on the cell. The snow on it as the player perceives it, which the
    /// shader draws over the ground: its depth in units of 2 mm (0 none), and what it does to the
    /// glyph: 0 the glyph stands out of it with a little snow on top, 1 to 254 how deep the
    /// ground's glyph is buried (its colour drifts toward the snow's shade), 255 left as it is
    /// (what the player acts on or finds the way by). Then the noise profile of its glyph's and of
    /// its background's colours ([`ConsoleParams::ground`]): the entry plus one, 0 none; the
    /// glyph's with 128 added for petals, which keep their hue. Then how far the snow is packed,
    /// from as it fell (0) to trodden firm (255), and three bytes of none. Empty: all none.
    pub ground: Vec<u8>,
    /// The cells whose thing shines, raw facts the shaders paint from, in any order: each its
    /// column, its row, its shine (1 to 255, polished), and its facets, how many surfaces of it
    /// catch the light apart (1, or 0, smooth). The painted highlights are drawn a quad for
    /// each (`console.wgsl`'s `sheen_vertex`; a free glyph's shine comes with it,
    /// [`GlyphInstance::tilt`](super::GlyphInstance::tilt)); a cell not named costs nothing.
    pub shiny: Vec<[u16; 4]>,
}

/// The console shader's parameters (its uniform; a host lays them out as its shader wants).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ConsoleParams {
    /// Framebuffer position of cell (0, 0)'s top-left corner.
    pub origin: [f32; 2],
    /// Cell size in pixels: the atlas's slot size.
    pub cell_size: [f32; 2],
    /// Nothing of the map is drawn outside this rectangle: its console, the glow, the particles,
    /// and the free glyphs. The UI's is not read: it has the whole screen.
    pub clip_min: [f32; 2],
    pub clip_max: [f32; 2],
    /// Columns and rows.
    pub grid_size: [u32; 2],
    /// Slots per atlas row.
    pub atlas_columns: u32,
    /// Linear size of the smooth atlas relative to the crisp one.
    pub supersample: u32,
    /// HDR gain of glowing glyphs (`1 + glow × glow_gain`); 0 turns glow off.
    pub glow_gain: f32,
    /// Largest heat-haze displacement in pixels; 0 turns haze off.
    pub haze_px: f32,
    /// Level position shown in cell (0, 0) (map grid), so per-cell randomness such as glints
    /// stays with the level as the camera scrolls.
    pub level_origin: [i32; 2],
    /// How much a spell effect darkens the map: the readability floor and cells drawn unlit
    /// are scaled by `1 − dim`; 0 on the UI.
    pub dim: f32,
    /// Depth blur radius per blur step in pixels; 0 turns the blur off.
    pub blur_px: f32,
    /// Shape light (`shape.wgsl`, `lighting.wgsl::light_sides`): the share of a cell's
    /// light by which it must differ across the cell to lean fully, and how much a lit glyph's
    /// half toward the light gains (the far half as much less). With `shape_tilt` 0 (the UI
    /// console's) it is off, and the console draws exactly as without it.
    pub shape_lean: f32,
    pub shape_tilt: f32,
    /// A wall's face in basic light (`lighting.wgsl::wall_light`): the band of the cell (in
    /// cells) its open neighbour's light lights fully, and the cells over which it then falls
    /// off to none (together at most 1). Read only with `shape_tilt` above 0.
    pub shape_face_band: f32,
    pub shape_face_fall: f32,
    /// A slot of the atlas's distance field in texels, and its texels a pixel of a cell
    /// ([`FreeGlyphParams::sdf_cell`](super::FreeGlyphParams::sdf_cell)): where the painted
    /// highlights read the ink's slope.
    pub sdf_cell: [f32; 2],
    pub sdf_scale: f32,
    /// Ambient occlusion on the map: the share of its colour an open pixel shut in by solid
    /// cells all round loses, read from the solid field ([`Solid`]); 0 (the UI's) turns it off.
    pub occlusion: f32,
    /// The map's air, read from the air field ([`Solid::air`]): how much of what lies in air of
    /// density 1 is dimmed (`1 − e^(−air_dim)` of it), and how much of the point lights' light
    /// reaching it such air gives back in `air_color` (linear). 0 for both turns it off.
    pub air_dim: f32,
    pub air_glow: f32,
    pub air_color: [f32; 3],
    /// Drop shadows on the map: the share of its lit colour the floor right under what stands
    /// on a cell loses, shaped by its glyph ([`Solid::casts`], [`Solid::creatures`]); 0 is off.
    pub drop: f32,
    /// The snow on the ground ([`Cells::ground`]): its linear colour in full light and in
    /// shade; the UI's has none.
    pub snow_color: [f32; 3],
    pub snow_shade: [f32; 3],
    /// The ground's noise profiles ([`Cells::ground`]), two rows each: the factors of a
    /// colour's linear channels where the noise fields are lowest and where highest; the first
    /// row's alpha is the share of the fine field in the noise, the rest the broad one's.
    pub ground: [[f32; 4]; 2 * GROUND_PROFILES],
}

/// How many noise profiles [`ConsoleParams::ground`] holds.
pub const GROUND_PROFILES: usize = 16;

/// The map console's solid cells and air, as the client knows them: over the map console's grid
/// and [`SOLID_MARGIN`] cells on each side. Sent when it changed; the renderer makes the solid
/// field from it on the GPU (`renderer/solid.rs`): how much of the solid lies about each point
/// of the map (ambient occlusion) and how thick the air is there, soft across cells and stopped
/// by the solid (fog).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solid {
    pub size: [u32; 2],
    /// A byte a cell, not 0 where the cell is solid.
    pub cells: Vec<u8>,
    /// A byte a cell, the density of the cell's own air (255 the thickest), or empty for none.
    pub air: Vec<u8>,
    /// A word a cell for the air a terrain gives, which the GPU spreads ([`air_word`]); empty
    /// for none.
    pub air_spread: Vec<u16>,
    /// A byte a cell, what the glyph the map console draws there casts, as the
    /// player perceives it; empty for none. The low five bits: how tall it stands for the sun's
    /// and the moons' shadows, in quarter cells (0 casts none: a wall's are the game's, whole
    /// cells); its join group times [`CAST_JOIN`]; [`CAST_DROP`]: it stands on an open cell (an
    /// item, a fixture) and casts a drop shadow.
    pub casts: Vec<u8>,
    /// A byte a cell, 0 to 100: by how many percent either way the height the sky's shadows take
    /// from [`Solid::casts`] varies over the land (the GPU's noise picks where within it), so a
    /// stand of trees casts no two shadows alike; empty or 0 for none.
    pub height_noise: Vec<u8>,
    /// A byte a cell, not 0 where a creature's glyph is drawn: where in the cell, a
    /// nibble each way (x the low one), 8 its middle and a sixteenth of a cell a step
    /// ([`creature_byte`]); empty for none. It casts a drop shadow there, so the shadow slides
    /// with the glyph; it casts none from the sky.
    pub creatures: Vec<u8>,
    /// The atlas slot of each creature's glyph of [`Solid::creatures`], which shapes
    /// its drop shadow; on a cell with no creature, of the glyph of a caster the map console does
    /// not draw (out of sight), which shapes its sky shadow; empty for none.
    pub creature_glyphs: Vec<u16>,
    /// A byte a cell, how hot the terrain of a cell in sight is (255 the hottest), which the
    /// GPU raises into the heat haze over it; empty for none.
    pub heat: Vec<u8>,
}

/// [`Solid::casts`]: a drop shadow.
pub const CAST_DROP: u8 = 128;

/// [`Solid::casts`]: a shadow's join group, 1 to 3 times this (0 for none): it joins a
/// neighbour's of the same group (plants', or a fence's run).
pub const CAST_JOIN: u8 = 32;

/// [`Solid::air_spread`]'s word for a cell whose terrain gives air of `density` (0 to 1) that
/// reaches `reach` cells past it (at most 3), thinning evenly to none one cell beyond; `open`
/// where air passes the cell, `seen` where it is in sight and so holds what reaches it
/// (`solid.wgsl`'s `spread` reads it).
pub fn air_word(density: f32, reach: u8, open: bool, seen: bool) -> u16 {
    (density.clamp(0.0, 1.0) * 4095.0).round() as u16
        | u16::from(reach.min(3)) << 12
        | u16::from(open) << 14
        | u16::from(seen) << 15
}

/// [`Solid::creatures`]' byte for a creature drawn `offset` cells from its cell's middle (each
/// way within half a cell; held to seven sixteenths).
pub fn creature_byte(offset: [f32; 2]) -> u8 {
    let [x, y] = offset.map(|o| (8.0 + o * 16.0).round().clamp(1.0, 15.0) as u8);
    x | y << 4
}

/// The cells [`Solid`] reaches past the map console's grid on each side: a solid cell further
/// out shades no pixel of the grid.
pub const SOLID_MARGIN: u32 = 2;

/// The map console's burn mask: the console burnt away pixel by pixel, in pieces
/// finer than its cells, as paper burns. Off by default, and never on the UI console.
///
/// The client gives a field of texels over the framebuffer, each the moment its place catches
/// fire and the colour shown there once it has burnt away. A pixel's moment is its texels'
/// read between their centres (bilinear: the front moves smoothly from texel to texel), put
/// off either way by up to [`BurnParams::fray`] seconds by a noise whose pieces are about
/// [`BurnParams::grain`] pixels across, so the front is ragged within a texel. Each pixel then
/// picks its own stage from the time since its moment:
/// - more than [`BurnParams::scorch`] seconds before it, the cell as it is;
/// - within them, scorching: the cell's lit colours times the [`BurnParams::tints`] (evenly
///   along those seconds, read between), plus [`BurnParams::heat`] in their last quarter,
///   its glyph sinking into its background;
/// - for [`BurnParams::flame`] seconds from it, burning, and for [`BurnParams::cooling`]
///   more, char: [`BurnParams::charcoal`] plus [`BurnParams::glow`] times a warmth that falls
///   from 1 to [`BurnParams::embers`] while it burns and from there to 0 while it cools;
/// - then ash: the char eases into the field's colour over [`BurnParams::ash`] seconds and
///   crumbles away into it meanwhile, each pixel at its own moment within them (a second
///   noise of the same pieces); after that, the field's colour (read between the centres).
///
/// Every stage after the scorching is drawn in place of the cell, glyph and all, unlit.
/// Outside the field the console is drawn whole.
///
/// That is the death scene's mode, [`BurnMode::Scene`]. In [`BurnMode::Map`] the field
/// is the map console's own cells, each a [`MapTexel`] or none, and it burns fire on the
/// ground; [`BurnMode::Map`] has how.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Burn {
    pub params: BurnParams,
    /// The field, when it changed.
    pub field: Option<BurnField>,
}

/// How many scorching tints the burn mask takes ([`BurnParams::tints`]).
pub const BURN_TINTS: usize = 5;

/// The longest [`MapTexel::hold`] and [`MapTexel::release`], in seconds.
pub const MAP_SPAN_MOST: f32 = 255.875;

/// How many looks the map mode's table holds ([`BurnParams::looks`]).
pub const BURN_LOOKS: usize = 8;

/// What the burn mask's field is, and so how it draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BurnMode {
    /// The death scene: [`Burn`] has how; the field's texels are [`BurnField::new`]'s.
    #[default]
    Scene,
    /// Fire on the ground in a run: the field is a texel a cell of the map console
    /// ([`BurnField::map`]), each a [`MapTexel`] (a cell in the fire) or none. A pixel of a
    /// cell with none is drawn as the console draws it: the mask costs it one texture load.
    /// A pixel of a cell in the fire reads its moments (when it catches, when it burns out)
    /// between the four nearest texels' centres, puts each off either way by up to
    /// [`BurnParams::fray`] seconds by a noise of pieces [`BurnParams::grain`] pixels across
    /// (fixed to the level, [`BurnParams::level`], so they stay put as the map scrolls), and
    /// by its cell's look ([`BurnLook`]) and the time since them it is:
    /// - more than [`BurnParams::scorch`] seconds before it catches, the cell as it is;
    /// - within them, scorching: the cell's colours drawn toward the look's char (light, then
    ///   heavy), the glyph sinking in, before the light; the look's hot colour times
    ///   [`BurnParams::warmth`] given off at the very front (glowing past the light);
    /// - caught, until the cell's hold ([`MapTexel::hold`] after it caught: every pixel of
    ///   it has), painted: its colours (glyph hidden) the look's `paint`, lit as the cell,
    ///   giving off the look's `flame` (mottled by a still noise), the front hot and fading
    ///   over [`BurnParams::flare`] seconds; then the paint thins to [`BurnParams::body`],
    ///   each pixel at its own moment within [`BurnParams::settle`], and the console's own
    ///   cell shows through (the client draws the burning terrain from the hold);
    /// - from `settle` before the cell's release ([`MapTexel::release`] before it burns out,
    ///   never before its hold) painted again, fading in; from the release the client draws
    ///   what the fire left; the flame gives way to [`BurnParams::embers`] of the hot colour
    ///   over the `settle` before the pixel's own burn-out;
    /// - burnt out, that glow fading out over [`BurnParams::cooling`] seconds, over the paint
    ///   until the cell's release (a front wider than a cell burns: the pixel lies dark), then
    ///   over the console's cell, each pixel uncovered within `settle`.
    ///
    /// A look with `soot` above 0 is a cell that does not burn: it only scorches, stopping at
    /// `soot` of the way to the look's light char, with the front's heat passing over it.
    /// A cell with none counts, to the cells in the fire beside it, as the moments the client
    /// gave its texel (later than theirs), so a lone burning cell still catches all over.
    /// Between it (or a soot cell) and a burning cell the fire's edge wanders either side of
    /// the cells' line by up to [`BurnParams::edge`], a noise deciding where: the fire
    /// overhangs it there, and gives the burning cell's pixels to it elsewhere (they show it,
    /// until the burning cell's paint has gone), so the edge never follows the cells.
    Map,
}

/// One look of the map mode's table ([`BurnParams::looks`]), colours linear.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BurnLook {
    /// The char the scorching draws a cell toward: light at its start, heavy at the front.
    pub char_light: [f32; 3],
    pub char_heavy: [f32; 3],
    /// 0: a cell that burns. Above 0: one that only scorches, this share of the way to
    /// `char_light` at most (soot).
    pub soot: f32,
    /// The colour a burning pixel is painted, before the light.
    pub paint: [f32; 3],
    /// The fire's hot colour: the front's heat, the flames' hottest, the embers.
    pub hot: [f32; 3],
    /// The light a burning pixel gives off while painted, as the cell's flames do once it
    /// holds (and as it burns out, giving way to the embers).
    pub flame: [f32; 3],
    /// How much brighter than it the light given off is (the console's glow byte's share),
    /// so bloom takes it.
    pub glow: f32,
}

/// A cell of the map mode's field ([`BurnField::map`]). Moments in seconds on the field's
/// clock ([`BurnParams::time`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MapTexel {
    /// When it catches, and when it burns out.
    pub catch: f32,
    pub out: f32,
    /// Its look: an index into [`BurnParams::looks`]; `None` for a cell outside the fire,
    /// whose moments only the cells beside it read.
    pub look: Option<u8>,
    /// Outside the fire (`look` none) but beside it: the fire may overhang it
    /// ([`BurnParams::edge`]). A cell far from it costs one texture load a pixel.
    pub beside: bool,
    /// How long after catching every pixel of the cell has caught (its hold), and how long
    /// before burning out the first of them burns out (its release, never before its hold):
    /// each 0 to [`MAP_SPAN_MOST`] seconds, kept to an eighth of a second.
    pub hold: f32,
    pub release: f32,
}

/// The burn mask's parameters (its uniform): [`Burn`] has what each does. Times in seconds,
/// colours linear.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BurnParams {
    /// Whether the mask is drawn at all.
    pub on: bool,
    /// Framebuffer position of texel (0, 0)'s top-left corner, and a texel's size in pixels.
    pub origin: [f32; 2],
    pub texel: [f32; 2],
    /// Now, on the field's clock.
    pub time: f32,
    /// The most the noise puts a pixel's moment off, either way (0: a smooth front).
    pub fray: f32,
    /// How large the noise's pieces are, in pixels.
    pub grain: f32,
    /// The stages: scorching before the moment; burning, char, and ash after it.
    pub scorch: f32,
    pub flame: f32,
    pub cooling: f32,
    pub ash: f32,
    /// The scorching's tints, the first at its start and the last at the moment: the first
    /// `tint_count` of them (1 to [`BURN_TINTS`]; 0 reads as 1).
    pub tints: [[f32; 3]; BURN_TINTS],
    pub tint_count: u32,
    /// Added to the scorching's tint at the very front.
    pub heat: [f32; 3],
    /// The char, the glow added to it at the flames' hottest, and the share of the glow left
    /// as the flames go out ([`BurnMode::Map`]: the share of the hot colour a cell glows with
    /// as it burns out, fading over `cooling`).
    pub charcoal: [f32; 3],
    pub glow: [f32; 3],
    pub embers: f32,
    /// What the field is.
    pub mode: BurnMode,
    /// [`BurnMode::Map`]: the level position of texel (0, 0), which the noise is fixed to.
    pub level: [i32; 2],
    /// [`BurnMode::Map`]: the seconds the paint takes to fade at a cell's hold and release,
    /// the front's heat behind it, and how much of the look's hot colour the front gives off.
    pub settle: f32,
    pub flare: f32,
    pub warmth: f32,
    /// [`BurnMode::Map`]: how far, in texels, the fire's edge wanders either side of the line
    /// between a burning cell and one beside it (outside the fire, or soot), by a noise.
    pub edge: f32,
    /// [`BurnMode::Map`]: how much of the paint (and its flame) stays over a cell between its
    /// hold and its release, the console's burning cell showing through the rest.
    pub body: f32,
    /// [`BurnMode::Map`]: the most later than its own cell's that a pixel's burn-out is read
    /// from a neighbour that burns out later, in seconds (0: none later).
    pub apart: f32,
    /// [`BurnMode::Map`]: the looks a texel names.
    pub looks: [BurnLook; BURN_LOOKS],
}

/// The burn mask's field: one texture of `Rgba32Float` texels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BurnField {
    /// Columns and rows, each at least 1.
    pub size: [u32; 2],
    /// As native-endian bytes (16 a texel), row-major: the linear red, green, and blue shown
    /// once the place has burnt away, and the moment it catches, in seconds.
    pub texels: Vec<u8>,
}

impl BurnField {
    /// A field of `size` texels from each one's colour once burnt away and its moment,
    /// row-major.
    pub fn new(size: [u32; 2], texels: impl IntoIterator<Item = ([f32; 3], f32)>) -> Self {
        let texels = (texels.into_iter())
            .flat_map(|([r, g, b], at)| [r, g, b, at])
            .flat_map(|v| v.to_ne_bytes())
            .collect();
        Self { size, texels }
    }

    /// The map mode's field ([`BurnMode::Map`]) of `size` texels, row-major: a texel's red and
    /// green are its moments, blue its look plus 1 (0: none, -1: none but beside the fire),
    /// alpha its hold and release in eighths of a second, `hold + 2048 × release`.
    pub fn map(size: [u32; 2], texels: impl IntoIterator<Item = MapTexel>) -> Self {
        let texels = (texels.into_iter())
            .flat_map(|t| {
                let look = match (t.look, t.beside) {
                    (Some(l), _) => (l as f32) + 1.0,
                    (None, true) => -1.0,
                    (None, false) => 0.0,
                };
                let eighths = |s: f32| (s.clamp(0.0, MAP_SPAN_MOST) * 8.0).round();
                let spans = eighths(t.hold) + 2048.0 * eighths(t.release);
                [t.catch, t.out, look, spans]
            })
            .flat_map(|v| v.to_ne_bytes())
            .collect();
        Self { size, texels }
    }
}

/// Entries in the console shader's animation table.
pub const GRID_ANIMS: usize = 32;

/// The console shader's animation table (a uniform), which a cell's animation byte indexes.
pub type GridAnims = [GridAnim; GRID_ANIMS];

/// One grid animation as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridAnim {
    /// 0 means static.
    pub kind: u32,
    /// Cycles per second (`wave`, `shimmer`), frames per second (`cycle`), or cells per second
    /// (`flow`).
    pub speed: f32,
    /// Sway in cell widths (`wave`) or how far a ripple drifts, in cell widths (`flow`).
    pub amount: f32,
    pub frame_count: u32,
    /// Target colour, linear RGB (`shimmer`).
    pub color: [f32; 4],
    /// Atlas slots of the frames, two 16-bit slots per component (`cycle`).
    pub frames: [u32; 4],
    /// Glint strength, 0 to 1, of any kind (water's `wave` and `flow`).
    pub glint: f32,
}

/// How the map console reads its light (the client's settings).
///
/// The renderer keeps a pipeline of the map's console for each, built when it is made, and
/// draws with the one the frame's [`LightParams::mode`] asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightMode {
    /// A pixel takes its own cell's light as it is: one read, nothing between cells (the
    /// lowest graphics quality).
    Flat,
    /// One value a cell, which the shader interpolates between the centres of open cells.
    #[default]
    Basic,
    /// The table's point lights summed per pixel, with the gameplay falloff from each light's
    /// place and shadows along the walls the player knows; the grid carries the rest. A light
    /// lights only cells the flags mark lit and its bit in [`LightCells::reach`] names, weighed
    /// between cells as the grid's light is: the visual light never lights a cell the game
    /// calls dark.
    Dynamic,
}

/// The game's light on the map console, as the client has it from the game: sent when it
/// changed, about once a turn. The renderer makes the light the map is drawn with from it on
/// the GPU (the compose pass, `compose_light.wgsl`), again on every frame something in it moves
/// ([`LightParams::moves_until`]), with no more from the client than [`LightParams`].
///
/// Every grid is one entry a cell, aligned with the map console's grid plus a margin of one cell
/// on each side, so `size` is the grid's plus 2 each way.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Light {
    /// In cells, the margin included.
    pub size: [u32; 2],
    /// Four bytes a cell: its flags (which cells are lit, which are walls, where a creature stands:
    /// `light_table.wgsl`), its colour saturation (a byte over 255), and its field light: the level
    /// a field's light range is tested against ([`EmitterRow::field`](super::EmitterRow::field)), a
    /// `u16` over [`FIELD_LIGHT_SCALE`] in the third (low) and fourth bytes
    /// ([`field_light_bytes`]). What light that is, is the client's choice; a cell not lit has
    /// none.
    pub flags: Vec<u8>,
    /// The light itself, when it changed (the flags alone change more often).
    pub cells: Option<LightCells>,
}

/// The per-cell light of a [`Light`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LightCells {
    /// Four `f32`s a cell, as native-endian bytes: the red, green, and blue light that
    /// is steady and no light of the table's (1 is fully lit, more is overbright); alpha
    /// unused.
    pub base: Vec<u8>,
    /// Four `u32`s a cell, native-endian: bit `i` of the first three words set where
    /// light `i` of [`LightParams::lights`] reaches the cell in the game; the fourth word the
    /// share of those lights' red, green, and blue the cell takes, a byte each from the
    /// lowest, over 128 (the light at the cell's centre is then what the game gives it), its
    /// highest byte unused. `None` for a light that never has a light in its table (nothing
    /// reads it then).
    pub reach: Option<Vec<u8>>,
    /// Four `f32`s a cell as [`LightCells::base`]: the sky's light (the sun's, or by night the
    /// brighter moon's), which the cloud shadows scale; `None` where there is none. Alpha 1 on a
    /// cell under the open sky that the game shades from it (the light is then what would reach
    /// it), which the GPU shades by [`LightParams::sky`]; 0 elsewhere.
    pub sky: Option<Vec<u8>>,
    /// Four bytes a cell, each over 255: the share of the steady light (the base, the sky, the
    /// lights that are not [`PointLight::bright`]) a running ease starts from, per channel
    /// ([`LightParams::ease`]); `None` when nothing eases.
    pub ease: Option<Vec<u8>>,
}

/// [`Cells::fg`]'s alpha on a cell whose glyph is an object (an item, a feature): shape light
/// (`shape.wgsl`) lights it from its sides; a surface's glyphs (walls, floors), alpha 255, take
/// none, or their tiles would each be lit apart, seams and all (`TILTED_ALPHA` in
/// `console.wgsl`).
pub const TILTED_ALPHA: u8 = 254;

/// The bit of a cell's fourth byte of [`Cells::anims`] that hides its glyph (`HIDDEN` in
/// `cell_facts.wgsl`).
pub const HIDDEN: u8 = 1;

/// The steps of a unit of [`Light::flags`]'s field light.
pub const FIELD_LIGHT_SCALE: u32 = 1024;

/// A field light `level` as [`Light::flags`]'s blue and alpha bytes, clamped to what they hold.
pub fn field_light_bytes(level: f32) -> [u8; 2] {
    let steps = (level * FIELD_LIGHT_SCALE as f32).round();
    (steps.clamp(0.0, 65535.0) as u16).to_le_bytes()
}

/// The most lights [`LightCells::reach`] has a bit for.
pub const MAX_LIGHTS: usize = 96;

/// How many numbers [`LightParams::sheen`] holds.
pub const SHEEN_LOOK: usize = 32;

/// What of the map's light a frame says anew: the table of point lights and what scales the
/// light with time. Every frame carries it; the renderer composes the light again only when it
/// or the [`Light`] changed, or until [`LightParams::moves_until`].
#[derive(Clone, Debug, PartialEq)]
pub struct LightParams {
    pub mode: LightMode,
    /// The point lights, at most [`MAX_LIGHTS`]: first the [`LightParams::reached`] ones the
    /// cells' reach names, then the free ones (a moving light, a spell effect's), which light
    /// every lit cell they have a way to past the walls the player knows.
    pub lights: Vec<PointLight>,
    pub reached: u32,
    /// The lights flicker by their [`PointLight::flicker`] and the frame's visual time.
    pub flicker: bool,
    /// The share of light kept while spell effects darken the view (but for the
    /// [`PointLight::bright`] ones): 1 for all of it.
    pub keep: f32,
    /// Slow eyes: a factor on all of the light, 1 for none.
    pub eyes: f32,
    /// The running ease of [`LightCells::ease`].
    pub ease: Option<LightEase>,
    /// The cloud shadows over [`LightCells::sky`]; `None` where there are none.
    pub clouds: Option<CloudShadows>,
    /// The creatures' shadows (the flagged cells shade the light behind them); `None` for none.
    pub shadows: Option<CreatureShadows>,
    /// Where the sky's light comes from, for its shadows and the painted highlights.
    pub sky: SkyShadow,
    /// The painted highlights' look (`data/highlights.toml`): `SheenLook`'s numbers in the
    /// renderer's order (`light_table.wgsl`); all 0 paints none.
    pub sheen: [f32; SHEEN_LOOK],
    /// The level position of the light grid's first cell (the clouds are the level's).
    pub origin: [i32; 2],
    /// The level position the player sees from: a wall shows the light of its faces toward it.
    pub viewer: [i32; 2],
}

impl Default for LightParams {
    fn default() -> Self {
        Self {
            mode: <LightMode as Default>::default(),
            lights: <Vec<PointLight> as Default>::default(),
            reached: 0,
            flicker: false,
            keep: 1.0,
            eyes: 1.0,
            ease: None,
            clouds: None,
            shadows: None,
            sky: <SkyShadow as Default>::default(),
            sheen: [0.0; SHEEN_LOOK],
            origin: [0; 2],
            viewer: [0; 2],
        }
    }
}

impl LightParams {
    /// The visual time (seconds) until which the light made from these changes with it alone: a
    /// light flickers, the clouds drift (both without end), or light is easing in. The renderer
    /// composes again every frame till then, and the client keeps the frames coming.
    pub fn moves_until(&self) -> f32 {
        let endless = (self.flicker
            && self
                .lights
                .iter()
                .any(|l| l.fade > 0.0 && !l.flicker.is_steady()))
            || self.clouds.is_some_and(|c| c.moves);
        if endless {
            return f32::INFINITY;
        }
        (self.ease).map_or(f32::NEG_INFINITY, |e| e.start + e.seconds)
    }
}

/// Light easing in: the share of the steady light drawn goes from [`LightCells::ease`] to all
/// of it over `seconds` from visual time `start`, fast at first (ease-out).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LightEase {
    pub start: f32,
    pub seconds: f32,
}

/// Cloud shadows: soft patches of value noise over the level, where the sky's light is dimmer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CloudShadows {
    /// Cells to one unit of the noise: the patches are about this wide.
    pub size: f32,
    /// The wind, cells a second.
    pub wind: [f32; 2],
    /// Whether they drift with the visual time (else they stand as at time 0).
    pub moves: bool,
    /// The most of the sky's light a patch takes, at its heart.
    pub depth: f32,
    /// The noise (0 to 1) below which there is no cloud.
    pub threshold: f32,
    /// How far above the threshold the noise rises to the patch's full depth: its soft edge.
    pub edge: f32,
}

/// The creatures' shadows: a creature in a light's way keeps `keep` of it right behind it,
/// easing back to all of it `reach` cells away.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CreatureShadows {
    pub keep: f32,
    pub reach: f32,
}

/// The sun or the moon whose light is [`LightCells::sky`]: its shadow line, one step of which
/// is a cell along its longer axis (away from the body; zero while none is up or it stands
/// overhead), its height above the horizon, and its apparent diameter (the shadows' penumbra),
/// in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SkyShadow {
    pub step: [f32; 2],
    /// The steps of the shadow a caster a cell tall casts (`sky_shadow.wgsl`).
    pub length: f32,
    pub elevation: f32,
    pub disc: f32,
    /// The share of its direct light the clouds let through (1 under a clear sky): the less,
    /// the more of the light comes from the wide sky, so the penumbras widen by its inverse.
    pub direct: f32,
}

/// A point light of [`LightParams::lights`]. The default is a steady light of no colour, drawn
/// in full.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointLight {
    /// Where it is, in cells of the light grid: its cell (0, 0) spans 0 to 1 on each axis.
    pub at: [f32; 2],
    /// `R²` of the falloff, in cells squared: the light at distance `d` (cells) is its colour
    /// times `(R² − d²) / R²`, none at `R` and past it ([`PointLight::falloff`]).
    pub reach2: f32,
    /// The falloff squared: softer, for a light far brighter than a lamp (a spell's).
    pub soft: bool,
    /// Linear red, green, and blue at the light (1 is fully lit, more is overbright).
    pub rgb: [f32; 3],
    /// The spells' darkening leaves it alone, and it never eases in (a spell's own light, a
    /// flash).
    pub bright: bool,
    /// The share of it drawn: 1 for all of it, 0 for a light not shown yet or faded out.
    pub fade: f32,
    /// Seeds its flicker: stable for as long as the light is the same light.
    pub key: u32,
    pub flicker: Flicker,
}

/// How a light's drawn light varies with the visual time; all zeros is steady.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flicker {
    /// The intensity drifts smoothly within ±`amount` (0.1 is ±10 %), about `speed` changes a
    /// second.
    pub amount: f32,
    pub speed: f32,
    /// The hue turns back and forth within ±`degrees`, its luminance kept.
    pub degrees: f32,
    pub hue_speed: f32,
    /// About once every `dip_every` seconds, at an irregular moment, the intensity eases down
    /// by up to `dip_depth` and back over `dip_length` seconds, and the hue turns toward its
    /// deep end.
    pub dip_depth: f32,
    pub dip_every: f32,
    pub dip_length: f32,
}

impl Flicker {
    /// Whether the light never varies.
    pub fn is_steady(&self) -> bool {
        self.amount == 0.0 && self.degrees == 0.0 && self.dip_depth == 0.0
    }
}

impl Default for PointLight {
    fn default() -> Self {
        Self {
            at: [0.0; 2],
            reach2: 0.0,
            soft: false,
            rgb: [0.0; 3],
            bright: false,
            fade: 1.0,
            key: 0,
            flicker: <Flicker as Default>::default(),
        }
    }
}

impl PointLight {
    /// The share of its colour the light gives at `p` (cells of the light grid), as
    /// `light_table.wgsl` computes it.
    pub fn falloff(&self, p: [f32; 2]) -> f32 {
        let d = [p[0] - self.at[0], p[1] - self.at[1]];
        let d2 = d[0] * d[0] + d[1] * d[1];
        let share = (self.reach2 - d2).max(0.0) / self.reach2.max(1e-6);
        if self.soft { share * share } else { share }
    }
}
