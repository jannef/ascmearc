//! The particles a [`Frame`](super::Frame) carries (docs/design/particles.md, #2268): a table
//! of **kinds** (how one sort of particle is born, moves, and looks: a row of numbers), a list
//! of **emitters** (one placed source right now), and a **cell mask** (where particles may
//! spawn and show). A host draws every particle from these and the frame's visual time alone:
//! a particle is a pure function of its rows, its place in its emitter, and the time (the
//! renderer's `particles.wgsl`). Nothing is kept from frame to frame.
//!
//! As in [`layers`](super::layers), what changes rarely is an `Option`, sent only when it
//! changed. Units are **level cells** (x in cell widths, y in cell heights, y down; a position
//! is the top-left corner of the particle's glyph cell) and **seconds** of visual time.
//!
//! A host validates nothing and trusts nothing: a kind index past the table draws nothing, a
//! mask read outside the texture is clear. The client's loader has checked every number.

/// The particle layer: drawn twice from the same rows, the emitters without
/// [`EMITTER_OVER`] under the free glyphs' first part and the ones with it over that part
/// ([`FreeGlyphs::split`](super::FreeGlyphs::split)).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Particles {
    pub params: ParticleParams,
    /// The kinds table, when the content, the palette, or the atlas changed.
    pub kinds: Option<Vec<KindRow>>,
    /// The emitters, when the list changed: sorted by layer, then by kind, so each run of one
    /// kind is one draw ([`draws`]).
    pub emitters: Option<Vec<EmitterRow>>,
    /// The cell mask, when the view or what is seen changed.
    pub mask: Option<CellMask>,
}

/// The particle shader's parameters (its uniform). The visual time is the map console's.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParticleParams {
    /// Nothing of the layer is drawn outside this rectangle: the map viewport.
    pub clip_min: [f32; 2],
    pub clip_max: [f32; 2],
    /// Framebuffer position of the map console's cell (0, 0), and a cell's size in pixels: the
    /// camera's slide and a shake move the particles through these alone.
    pub origin: [f32; 2],
    pub cell_size: [f32; 2],
    /// Level position shown in that cell; the light's first texel is its margin before it.
    pub level_origin: [i32; 2],
    /// Level position of the mask's first texel.
    pub mask_origin: [i32; 2],
    /// The atlas's slots per row, and the smooth atlas's size against the crisp one.
    pub atlas_columns: u32,
    pub supersample: u32,
    /// HDR gain of glowing particles (`1 + glow × glow_gain`); 0 with the glow switch off.
    pub glow_gain: f32,
    /// How much a spell effect darkens the map, as [`ConsoleParams::dim`](super::ConsoleParams).
    pub dim: f32,
    /// The deepest level of a `then` chain drawn (0: no follow-ups).
    pub chain_depth: u32,
}

/// Bits of [`KindRow::flags`]`[0]`: the glyph count (1 to 8) and the colour count (1 to 4).
pub const KIND_GLYPHS: u32 = 0xf;
pub const KIND_COLORS_SHIFT: u32 = 4;
pub const KIND_COLORS: u32 = 0x7;
/// The particles in the air move with their source.
pub const KIND_FOLLOW: u32 = 1 << 8;
/// The glyphs in turn over the life, not one for each particle.
pub const KIND_PICK_LIFE: u32 = 1 << 9;
/// Sheared along the kind's velocity.
pub const KIND_SHEAR: u32 = 1 << 10;
/// Turned along the particle's own motion.
pub const KIND_TURN: u32 = 1 << 11;
/// Shaded by the world's light (ignored with a glow).
pub const KIND_LIT: u32 = 1 << 12;
/// Cut off pixel by pixel at the edge of the cells it may show over.
pub const KIND_CLIP: u32 = 1 << 13;
/// Born on a ring ([`KindRow::ring`]), not in the box of `spawn`.
pub const KIND_RING: u32 = 1 << 14;

/// One kind as the shader reads it: fifteen vectors of four numbers, 240 bytes. Its colours
/// are linear RGB, already through the palette; its glyphs are atlas slots.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KindRow {
    /// `rate`, `count` (above 0: a burst), `life.min`, `life.max`.
    pub emission: [f32; 4],
    /// `offset`, `area`.
    pub spawn: [f32; 4],
    /// `ring.min`, `ring.max`, `radial.min`, `radial.max`.
    pub ring: [f32; 4],
    /// `velocity`, `velocity_jitter`.
    pub velocity: [f32; 4],
    /// `gravity`, `drag`, `wander_rate`, `jitter`.
    pub forces: [f32; 4],
    /// `wander`, `scale.from`, `scale.to`.
    pub shape: [f32; 4],
    /// `glow`, `orbit`, `shade`, `stagger`.
    pub look: [f32; 4],
    /// The alpha curve's four moments, never falling, and its four values.
    pub alpha_t: [f32; 4],
    pub alpha_a: [f32; 4],
    /// The colour stops, linear RGB (the fourth number unused).
    pub colors: [[f32; 4]; 4],
    /// Eight atlas slots, 16 bits each, the first in the low half of the first number.
    pub glyphs: [u32; 4],
    /// The counts and the switches (`KIND_*`); the mask bits it shows over; the `then` kind's
    /// row plus one (0: none); spare.
    pub flags: [u32; 4],
}

/// Bits of [`EmitterRow::flags`]. A trail: its particles are born along the line from
/// `origin` to `to` over its span, and stay behind.
pub const EMITTER_TRAIL: u32 = 1;
/// A field: one emitter on every cell of a rectangle that has its `where` mask bits.
pub const EMITTER_FIELD: u32 = 1 << 1;
/// Drawn over the free glyphs' first part.
pub const EMITTER_OVER: u32 = 1 << 2;
/// Not darkened by a spell effect's darkening (a spell's own particles).
pub const EMITTER_UNDIMMED: u32 = 1 << 3;
/// Its particles also show over cells with [`MASK_MARKED`].
pub const EMITTER_MARKED: u32 = 1 << 4;
/// Where a field's `where` mask bits (16) and the density byte (255 keeps every slot) start.
pub const EMITTER_WHERE_SHIFT: u32 = 5;
pub const EMITTER_DENSITY_SHIFT: u32 = 21;

/// The mask bit [`EMITTER_MARKED`] reads: the cell is not in sight, but an effect was seen
/// over it.
pub const MASK_MARKED: u32 = 1 << 5;

/// An emitter's flags: `bits` (`EMITTER_*`), a field's `where` mask, and its density, above 0
/// and at most 1 (the least a byte can say is one slot in 255).
pub fn emitter_flags(bits: u32, spawn: u16, density: f32) -> u32 {
    let density = ((density.clamp(0.0, 1.0) * 255.0).round() as u32).max(1);
    bits | u32::from(spawn) << EMITTER_WHERE_SHIFT | density << EMITTER_DENSITY_SHIFT
}

/// One emitter as the shader reads it: 80 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EmitterRow {
    /// The source's cell (a field: its first cell; a source that moved: where it is going).
    pub origin: [f32; 2],
    /// A trail: where the source ends its flight.
    pub to: [f32; 2],
    /// It emits from `span[0]` to `span[1]` (negative infinity: it always has; infinity: it
    /// goes on); a burst goes off at `span[0]`.
    pub span: [f32; 2],
    /// Which way its y points, and its unit: every displacement of its particles from the
    /// source (the spawn offset and area, the ring, the velocity, gravity, `wander`, and each
    /// level of a `then` chain) is turned so its y points `down` and scaled by `down`'s length.
    /// `[0, 1]`: upright, in level cells; `[0, 2]`: upright, everything twice as far. The
    /// source's place, the glyph's size (the kind's `scale`), the shear, and the turn are not
    /// scaled.
    pub down: [f32; 2],
    /// Linear RGB that multiplies the kind's colours (white: none); the fourth number is a
    /// trail's easing (0: an even flight).
    pub tint: [f32; 4],
    /// Its 64-bit seed, the low half first.
    pub key: [u32; 2],
    /// Its kind's row.
    pub kind: u32,
    /// [`emitter_flags`].
    pub flags: u32,
    /// A field: columns, rows, and the range of the cell's field light it spawns in
    /// ([`Light::flags`](super::Light::flags)). Any other emitter: its source's last move (where it came from, and when the slide began and ended).
    pub field: [f32; 4],
}

/// The cell mask: two bytes a cell (`Rg8Uint`), row-major, 16 bits of which every one is set by
/// the client from what the player sees; [`ParticleParams::mask_origin`] is its first cell.
/// Outside it every bit is clear. A host starts with one clear cell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CellMask {
    /// Columns and rows, each at least 1.
    pub size: [u32; 2],
    /// `size[0] × size[1] × 2` bytes: the low byte, then the high one.
    pub bits: Vec<u8>,
}

/// The levels of a chain a shader walks at most: the kind an emitter emits and six below it
/// (the loader's ceiling for `chain_depth`).
pub const LEVELS: usize = 7;

/// One instanced draw: a run of emitters of one kind at one level of the kind's `then` chain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParticleDraw {
    /// The run's first emitter row, and how many rows it has.
    pub first: u32,
    pub emitters: u32,
    /// The cells each emitter of the run is given: a run of fields, its first field's columns
    /// × rows (a smaller field leaves the cells past its own empty); 1 for any other run.
    pub cells: u32,
    /// The time slots of one emitter (of one cell of a field) that may hold a live particle
    /// of this level; a burst's `count`.
    pub slots: u32,
    /// The level: 0 is the emitted kind.
    pub level: u32,
    /// The product of the `count`s along the chain to this level (1 at level 0).
    pub counts: u32,
    /// Instances: `emitters × cells × slots × counts`.
    pub instances: u32,
    /// Drawn in the second pass ([`EMITTER_OVER`]).
    pub over: bool,
}

/// The draws of a list of emitters, in order: for each run of one kind and layer, one for
/// each level of the kind's chain down to `chain_depth`. Fields form runs too, of fields of no
/// more cells than the run's first (the title's tiles, whose edge ones are smaller): their
/// particles are drawn in the same order as one draw a field would draw them, at each level.
/// A run is drawn level by level, so with a `then` chain the fields' levels interleave (all
/// first particles, then all followers), as a run of point emitters' always have.
pub fn draws(kinds: &[KindRow], emitters: &[EmitterRow], chain_depth: u32) -> Vec<ParticleDraw> {
    let mut out = Vec::new();
    let mut first = 0;
    while first < emitters.len() {
        let e = &emitters[first];
        let cells = cells_of(e);
        let run = |o: &&EmitterRow| {
            o.kind == e.kind && o.flags & RUN == e.flags & RUN && cells_of(o) <= cells
        };
        let len = 1 + emitters[first + 1..].iter().take_while(run).count();
        let mut kind = kinds.get(e.kind as usize);
        let root = kind;
        let (mut seconds, mut counts) = (0.0, 1u64);
        for level in 0..=chain_depth.min(LEVELS as u32 - 1) {
            let (Some(k), Some(root)) = (kind, root) else {
                break;
            };
            if level > 0 {
                counts *= k.emission[1].max(0.0) as u64;
            }
            seconds += k.emission[3] + k.look[3];
            let slots = if root.emission[1] > 0.0 {
                root.emission[1] as u64
            } else {
                (root.emission[0] * seconds).ceil().max(0.0) as u64 + 1
            };
            out.push(ParticleDraw {
                first: first as u32,
                emitters: len as u32,
                cells: cells as u32,
                slots: slots as u32,
                level,
                counts: counts as u32,
                instances: (len as u64 * cells * slots * counts).min(u64::from(u32::MAX)) as u32,
                over: e.flags & EMITTER_OVER != 0,
            });
            kind = (k.flags[2].checked_sub(1)).and_then(|then| kinds.get(then as usize));
        }
        first += len;
    }
    out
}

/// The flags two emitters of one run share.
const RUN: u32 = EMITTER_FIELD | EMITTER_OVER;

/// An emitter's cells: a field's columns × rows, 1 for any other.
fn cells_of(e: &EmitterRow) -> u64 {
    if e.flags & EMITTER_FIELD == 0 {
        return 1;
    }
    (e.field[0].max(0.0) as u64) * (e.field[1].max(0.0) as u64)
}
