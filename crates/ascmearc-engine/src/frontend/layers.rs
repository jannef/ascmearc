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
    /// morph ([`GLYPH_MORPH`](super::GLYPH_MORPH)), and bound in the console layers too
    /// ([`ConsoleParams::sdf_cell`]): the same slots, as many a row, each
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
    /// `Rgba8UnormSrgb`: the glyph's colour; alpha 255, or 0 on a transparent cell.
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
    /// A slot of the atlas's distance field ([`Atlas::sdf`]) in texels, and its texels a pixel
    /// of a cell: as [`FreeGlyphParams::sdf_cell`](super::FreeGlyphParams::sdf_cell) has them.
    /// The console shader binds the field too, so a cell's glyph can be read as distances.
    pub sdf_cell: [f32; 2],
    pub sdf_scale: f32,
    /// Shape light (`shape.wgsl`, [`light_lean`](super::light_lean)): how much the side of a
    /// lit glyph's stroke facing the light gains (and the far side loses) on its bevel, how
    /// much more its rim on the lit side, the bevel's width in pixels of the cell, the share
    /// of a cell's light by which it must differ across the cell to lean fully, and how much
    /// the glyph's side toward the light gains across the whole glyph (the far side as much
    /// less). With `shape_strength` and `shape_rim` both 0 (the UI console's) it is off, and
    /// the console draws exactly as without it.
    pub shape_strength: f32,
    pub shape_rim: f32,
    pub shape_bevel: f32,
    pub shape_lean: f32,
    pub shape_tilt: f32,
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
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Burn {
    pub params: BurnParams,
    /// The field, when it changed.
    pub field: Option<BurnField>,
}

/// How many scorching tints the burn mask takes ([`BurnParams::tints`]).
pub const BURN_TINTS: usize = 5;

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
    /// as the flames go out.
    pub charcoal: [f32; 3],
    pub glow: [f32; 3],
    pub embers: f32,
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
    /// bit), `None` where it is not or `t` is outside: what [`light_lean`] reads.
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

/// How bright a light's red, green, and blue are taken to be together (`LUMA` in
/// `lighting.wgsl`).
pub const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// The way the light falls across cell `t` of a light grid (margin included), for shape light:
/// `light_lean` in `lighting.wgsl`, for the free glyphs, which the shader cannot light by their
/// cell. `luma` is a cell's brightness where it is lit ([`LightGrid::luma`]), `cell` a cell's
/// size in pixels. Toward where the light is brighter, in pixels' directions: a unit direction
/// times how strongly, at most 1, the difference of the cells either side (one not lit counts
/// as `t` itself) over `t`'s own brightness, over `full` (the share at which it leans fully);
/// zero on a cell not lit or in even light.
pub fn light_lean(
    luma: impl Fn([i32; 2]) -> Option<f32>,
    t: [i32; 2],
    cell: [f32; 2],
    full: f32,
) -> [f32; 2] {
    let Some(own) = luma(t) else {
        return [0.0; 2];
    };
    let side = |dx: i32, dy: i32| luma([t[0] + dx, t[1] + dy]).unwrap_or(own);
    let g = [
        0.5 * (side(1, 0) - side(-1, 0)),
        0.5 * (side(0, 1) - side(0, -1)),
    ];
    let d = [g[0] / cell[0], g[1] / cell[1]];
    let size = d[0].hypot(d[1]);
    if size <= 0.0 {
        return [0.0; 2];
    }
    let amount = (g[0].hypot(g[1]) / own.max(1e-4) / full.max(1e-6)).min(1.0);
    [d[0] / size * amount, d[1] / size * amount]
}

/// [`light_lean`] at `at` (cells of the light grid, fractional: cell `t` spans `t` to `t + 1`),
/// between the four cells whose centres are nearest, weighed bilinearly: at a cell's centre it
/// is that cell's, as the console lights a glyph standing there, and a glyph moving between
/// cells passes smoothly from one cell's lean to the next.
pub fn light_lean_at(
    luma: impl Fn([i32; 2]) -> Option<f32>,
    at: [f32; 2],
    cell: [f32; 2],
    full: f32,
) -> [f32; 2] {
    let p = [at[0] - 0.5, at[1] - 0.5];
    let base = [p[0].floor(), p[1].floor()];
    let f = [p[0] - base[0], p[1] - base[1]];
    let mut lean = [0.0; 2];
    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let wx = if dx == 0 { 1.0 - f[0] } else { f[0] };
        let wy = if dy == 0 { 1.0 - f[1] } else { f[1] };
        let weight = wx * wy;
        if weight > 0.0 {
            let t = [base[0] as i32 + dx, base[1] as i32 + dy];
            let l = light_lean(&luma, t, cell, full);
            lean = [lean[0] + l[0] * weight, lean[1] + l[1] * weight];
        }
    }
    lean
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
