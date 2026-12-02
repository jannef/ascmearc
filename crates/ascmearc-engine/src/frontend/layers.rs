//! The layers a [`Frame`](super::Frame) carries: the glyph atlas, the two consoles, and the
//! visual light, each as its shader takes it (byte grids and bitmaps, sizes in texels,
//! positions in framebuffer pixels, colours as the texture formats named here).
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
/// cell names by its number, row-major. What is drawn in a slot is the client's business. The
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
    /// morph ([`GLYPH_MORPH`](super::GLYPH_MORPH)): the same slots, as many a row, each
    /// [`FreeGlyphParams::sdf_cell`](super::FreeGlyphParams::sdf_cell) texels. A byte `b` is
    /// the distance from the texel to the edge of its slot's ink, `(`[`SDF_EDGE`]` - b / 255)
    /// × `[`SDF_RANGE`] slot widths: positive outside the ink, clamped at both ends. A host
    /// starts with one texel, and a client that morphs nothing may send one.
    pub sdf: Bitmap,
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

/// A console's cells as four textures of four bytes a cell, row-major.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cells {
    /// Columns and rows, each at least 1 (an empty console is one transparent cell).
    pub size: [u32; 2],
    /// `Rgba8Uint`: the atlas slot (low byte, high byte), running water's flow, the depth blur.
    pub glyphs: Vec<u8>,
    /// `Rgba8UnormSrgb`: the glyph's colour; alpha 255, [`TILTED_ALPHA`] on an object's cell
    /// (shape light lights it from its sides), or 0 on a transparent cell.
    pub fg: Vec<u8>,
    /// `Rgba8UnormSrgb`: the background; alpha 255, or 0 on a transparent cell.
    pub bg: Vec<u8>,
    /// `Rgba8Uint`: the animation table entry plus one (0 is still), the phase, the glow, the
    /// heat haze.
    pub anims: Vec<u8>,
}

/// The console shader's parameters (its uniform; a host lays them out as its shader wants).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ConsoleParams {
    /// Framebuffer position of cell (0, 0)'s top-left corner.
    pub origin: [f32; 2],
    /// Cell size in pixels: the atlas's slot size.
    pub cell_size: [f32; 2],
    /// Nothing of the console is drawn outside this rectangle.
    pub clip_min: [f32; 2],
    pub clip_max: [f32; 2],
    /// Columns and rows.
    pub grid_size: [u32; 2],
    /// Slots per atlas row.
    pub atlas_columns: u32,
    /// Linear size of the smooth atlas relative to the crisp one.
    pub supersample: u32,
    /// Visual time in seconds.
    pub time: f32,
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
    /// Shape light (`shape.wgsl`, [`light_sides`](super::light_sides)): the share of a cell's
    /// light by which it must differ across the cell to lean fully, and how much a lit glyph's
    /// half toward the light gains (the far half as much less). With `shape_tilt` 0 (the UI
    /// console's) it is off, and the console draws exactly as without it.
    pub shape_lean: f32,
    pub shape_tilt: f32,
    /// A wall's face in basic light (`lighting.wgsl::wall_face`): the band of the cell (in
    /// cells) its open neighbour's light lights fully, and the cells over which it then falls
    /// off to none (together at most 1). Read only with `shape_tilt` above 0.
    pub shape_face_band: f32,
    pub shape_face_fall: f32,
}

/// The map console's burn mask (#2400, #2421): the console burnt away pixel by pixel, in pieces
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
/// That is the death scene's mode, [`BurnMode::Scene`]. In [`BurnMode::Map`] (#2463) the field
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
    /// The death scene (#2400, #2421): [`Burn`] has how; the field's texels are
    /// [`BurnField::new`]'s.
    #[default]
    Scene,
    /// Fire on the ground in a run (#2463): the field is a texel a cell of the map console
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
    ///   giving off the look's `flame` (mottled by a still noise), the front hot and fading over [`BurnParams::flare`]
    ///   seconds; then the paint thins to [`BurnParams::body`], each pixel at its own moment
    ///   within [`BurnParams::settle`], and the console's own cell shows through (the client
    ///   draws the burning terrain from the hold);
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
    /// Glint strength, 0 to 1, of any kind (water's `wave` and `flow`, a room's still frost).
    pub glint: f32,
}

/// The visual light of the map console, in one of two modes (the client's setting).
///
/// - [`Light::Grid`], basic light: one value a cell, which the shader interpolates between
///   the open cells' centres.
/// - [`Light::Sources`], dynamic light: the same grid for the light that is not one of its
///   point sources (ambient, the sky, bounce, darkvision's glow, walls' light, the sources past
///   [`MAX_LIGHTS`]), and the point sources themselves, which the shader sums per pixel with
///   the gameplay falloff. A source lights only cells the grid marks lit and its bit in
///   [`LightSources::reach`] names, weighed between cells as the grid's light is: the visual
///   light never lights a cell the game calls dark.
///
/// The host builds the lit pipelines (the map, the particles) for both modes when it starts,
/// and draws with the one the last light given asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Light {
    Grid(LightGrid),
    Sources(LightSources),
}

impl Light {
    /// The per-cell grid both modes carry.
    pub fn grid(&self) -> &LightGrid {
        match self {
            Self::Grid(grid) => grid,
            Self::Sources(sources) => &sources.grid,
        }
    }
}

/// The per-cell light of the map console: two textures of one texel a cell, aligned with the
/// map grid plus a margin the shader knows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LightGrid {
    /// Columns and rows, each at least 1.
    pub size: [u32; 2],
    /// `Rgba32Float`, as native-endian bytes (16 a cell): red, green, and blue light (1 is
    /// fully lit, more is overbright) and the colour saturation.
    pub light: Vec<u8>,
    /// `Rgba8Uint`: the cell's flags, its intensity gain, and its field light: the level a
    /// field's light range is tested against ([`EmitterRow::field`](super::EmitterRow::field)),
    /// a `u16` over [`FIELD_LIGHT_SCALE`] in blue (low byte) and alpha ([`field_light_bytes`]).
    /// What light that is, is the client's choice; a cell not lit has none.
    pub flags: Vec<u8>,
}

impl LightGrid {
    /// The brightness ([`LUMA`]) of cell `t`'s light where the cell is lit (its flags' first
    /// bit), `None` where it is not or `t` is outside: what [`light_sides`] reads.
    pub fn luma(&self, [x, y]: [i32; 2]) -> Option<f32> {
        let [w, h] = self.size.map(|s| s as i32);
        if x < 0 || y < 0 || x >= w || y >= h {
            return None;
        }
        let i = (y * w + x) as usize;
        if self.flags.get(i * 4).is_none_or(|f| f & 1 == 0) {
            return None;
        }
        let channel = |c: usize| {
            let at = i * 16 + c * 4;
            let bytes: [u8; 4] = self.light[at..at + 4].try_into().expect("four bytes");
            <f32>::from_ne_bytes(bytes)
        };
        Some(LUMA[0] * channel(0) + LUMA[1] * channel(1) + LUMA[2] * channel(2))
    }
}

/// [`Cells::fg`]'s alpha on a cell whose glyph is an object (an item, a feature): shape light
/// (`shape.wgsl`) lights it from its sides; a surface's glyphs (walls, floors), alpha 255, take
/// none, or their tiles would each be lit apart, seams and all (`TILTED_ALPHA` in
/// `console.wgsl`).
pub const TILTED_ALPHA: u8 = 254;

/// How bright a light's red, green, and blue are taken to be together (`LUMA` in
/// `lighting.wgsl`).
pub const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// How much brighter the light is on each side of cell `t` of a light grid (margin included)
/// than on the cell itself, for shape light: `light_sides` in `lighting.wgsl`, for the free
/// glyphs, which the shader cannot light by their cell. `luma` is a cell's brightness where it
/// is lit ([`LightGrid::luma`]). Left, right, up, and down, each the neighbour's brightness above
/// the cell's own (never below 0; a neighbour not lit counts as the cell itself), halved, over
/// the cell's own, over `full` (the share at which a side lights its half fully), at most 1;
/// zero on a cell not lit or in even light.
pub fn light_sides(luma: impl Fn([i32; 2]) -> Option<f32>, t: [i32; 2], full: f32) -> [f32; 4] {
    let Some(own) = luma(t) else {
        return [0.0; 4];
    };
    let scale = 0.5 / own.max(1e-4) / full.max(1e-6);
    [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(dx, dy)| {
        let side = luma([t[0] + dx, t[1] + dy]).unwrap_or(own);
        ((side - own).max(0.0) * scale).min(1.0)
    })
}

/// The sides at `at` (cells of the light grid, fractional: cell `t` spans `t` to `t + 1`), from
/// `sides`, each cell's ([`light_sides`]; a caller drawing many glyphs works each cell's out
/// once), between the four cells whose centres are nearest, weighed bilinearly: at a cell's
/// centre they are that cell's, as the console lights a glyph standing there, and a glyph moving
/// between cells passes smoothly from one cell's to the next.
pub fn light_sides_at(sides: impl Fn([i32; 2]) -> [f32; 4], at: [f32; 2]) -> [f32; 4] {
    let p = [at[0] - 0.5, at[1] - 0.5];
    let base = [p[0].floor(), p[1].floor()];
    let f = [p[0] - base[0], p[1] - base[1]];
    let mut sum = [0.0; 4];
    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let wx = if dx == 0 { 1.0 - f[0] } else { f[0] };
        let wy = if dy == 0 { 1.0 - f[1] } else { f[1] };
        let weight = wx * wy;
        if weight > 0.0 {
            let s = sides([base[0] as i32 + dx, base[1] as i32 + dy]);
            for (total, side) in sum.iter_mut().zip(s) {
                *total += side * weight;
            }
        }
    }
    sum
}

/// The steps of a unit of [`LightGrid::flags`]'s field light: levels 0 to 64, about 0.001 apart.
pub const FIELD_LIGHT_SCALE: u32 = 1024;

/// A field light `level` as [`LightGrid::flags`]'s blue and alpha bytes, clamped to what they
/// hold (0 to 64).
pub fn field_light_bytes(level: f32) -> [u8; 2] {
    let steps = (level * FIELD_LIGHT_SCALE as f32).round();
    (steps.clamp(0.0, 65535.0) as u16).to_le_bytes()
}

/// The most point sources the shader sums per pixel: one bit each in [`LightSources::reach`].
pub const MAX_LIGHTS: usize = 32;

/// Dynamic light ([`Light::Sources`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LightSources {
    /// The light that is not one of [`LightSources::lights`], as basic light has it.
    pub grid: LightGrid,
    /// `Rg32Uint`, as native-endian bytes (8 a cell, the grid's size): bit `i` of the first
    /// word set where light `i` reaches the cell in the game; the second word the share of the
    /// lights' red, green, blue, and fourth channel the cell takes, a byte each from the lowest,
    /// over 128 (the light at the cell's centre is then what the game gives it).
    pub reach: Vec<u8>,
    /// Linear RGB the fourth channel of a light ([`PointLight::uv`]) is drawn in.
    pub uv_tint: [f32; 3],
    /// At most [`MAX_LIGHTS`]; the rest are not drawn.
    pub lights: Vec<PointLight>,
}

/// A point light of [`LightSources`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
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
    /// The fourth channel (UV light), drawn in [`LightSources::uv_tint`].
    pub uv: f32,
}

impl PointLight {
    /// The share of its colour the light gives at `p` (cells of the light grid), as
    /// `lighting.wgsl` computes it.
    pub fn falloff(&self, p: [f32; 2]) -> f32 {
        let d = [p[0] - self.at[0], p[1] - self.at[1]];
        let d2 = d[0] * d[0] + d[1] * d[1];
        let share = (self.reach2 - d2).max(0.0) / self.reach2.max(1e-6);
        if self.soft { share * share } else { share }
    }
}
