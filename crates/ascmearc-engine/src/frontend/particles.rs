//! The particles a [`Frame`](super::Frame) carries (docs/design/particles.md, #2268): a table
//! of **kinds** (how one sort of particle is born, moves, and looks: a row of numbers), a list
//! of **emitters** (one placed source right now), and a **cell mask** (where particles may
//! spawn and show). A host draws every particle from these and the frame's visual time alone:
//! a particle is a pure function of its rows, its place in its emitter (an [`Instance`]), and
//! the time. Nothing is kept from frame to frame.
//!
//! [`evaluate`] is that function in plain Rust: **the reference**. The renderer's shader
//! (`renderer/particles.wgsl`) computes the same thing, line for line, and a test holds the two
//! together on a real device; a client that wants a particle on the CPU calls it.
//!
//! As in [`layers`](super::layers), what changes rarely is an `Option`, sent only when it
//! changed. Units are **level cells** (x in cell widths, y in cell heights, y down; a position
//! is the top-left corner of the particle's glyph cell) and **seconds** of visual time.
//!
//! A host validates nothing and trusts nothing: a kind index past the table draws nothing, a
//! mask read outside the texture is clear. The client's loader has checked every number.

use std::f32::consts::TAU;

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
    /// ([`LightGrid::flags`](super::LightGrid::flags)). Any other emitter: its source's last move (where it came from, and when the slide began and ended).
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

/// The hash's one step (`lowbias32`): integer multiply, shift, and exclusive-or wrap the same
/// way here and in WGSL.
pub const fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

const GOLDEN: u32 = 0x9e37_79b9;

/// Random draw `n` of slot `slot` of the emitter `key`: each is computed by itself, so a new
/// draw takes the next number and no existing particle changes.
pub const fn draw(key: [u32; 2], slot: u32, n: u32) -> u32 {
    mix(mix(mix(mix(key[0]) ^ key[1]) ^ slot) ^ n.wrapping_mul(GOLDEN))
}

/// A draw as a number in `[0, 1)`.
pub fn unit(key: [u32; 2], slot: u32, n: u32) -> f32 {
    (draw(key, slot, n) >> 8) as f32 / 16_777_216.0
}

fn signed(key: [u32; 2], slot: u32, n: u32) -> f32 {
    unit(key, slot, n) * 2.0 - 1.0
}

/// The draws, each numbered for good. `DRAW_BIRTH` is a continuous birth's moment in its slot,
/// and a burst's in its `stagger`.
pub const DRAW_BIRTH: u32 = 0;
pub const DRAW_LIFE: u32 = 1;
pub const DRAW_GLYPH: u32 = 2;
/// The place in the box, or the ring's angle and distance.
pub const DRAW_PLACE: [u32; 2] = [3, 4];
pub const DRAW_SPEED: [u32; 2] = [5, 6];
pub const DRAW_RADIAL: u32 = 7;
pub const DRAW_WANDER: [u32; 2] = [8, 9];
pub const DRAW_SHADE: u32 = 10;
pub const DRAW_DENSITY: u32 = 11;
/// An emitter's own phase: drawn once, for [`PHASE_SLOT`].
pub const DRAW_PHASE: u32 = 12;
pub const PHASE_SLOT: u32 = 0x5bd1_e995;

/// The y axis of `wander` runs at this share of the rate, so the two are out of step.
const WANDER_Y: f32 = 0.73;
/// Below this `drag` is none: its closed form loses its precision there.
const NO_DRAG: f32 = 1e-3;

/// A field cell's key: the emitter's, mixed with the cell's level position, so the particles
/// stay with the level as the camera scrolls.
pub const fn cell_key(key: [u32; 2], cell: [i32; 2]) -> [u32; 2] {
    [
        mix(key[0] ^ cell[0].cast_unsigned()),
        mix(key[1] ^ cell[1].cast_unsigned()),
    ]
}

/// The newest time slot of a continuous kind's emitter at `time`: its particle is the last
/// that may have been born. The slots before it, [`ParticleDraw::slots`] in all, are the ones
/// that may be alive.
pub fn newest_slot(kind: &KindRow, key: [u32; 2], time: f32) -> i32 {
    (time * kind.emission[0] - unit(key, PHASE_SLOT, DRAW_PHASE)).floor() as i32
}

/// One particle's place in its emitter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Instance {
    /// A field: the cell, row-major in the field's rectangle. Otherwise 0.
    pub cell: u32,
    /// The time slot of the chain's root (any whole number, also below 0); a burst: which of
    /// its `count`.
    pub slot: i32,
    /// The level of the chain: 0 is the emitted kind.
    pub level: u32,
    /// Which follow-up at each level down to this one, two bits a level, the first level's in
    /// the lowest bits.
    pub path: u32,
}

/// The instance a draw's `index` names at `time`, and its emitter's row: the shader's own
/// decoding. The instances run emitter by emitter, and in each (a field's: cell by cell, over
/// the draw's `cells`) the slots run from the newest back, and in each slot the paths in mixed
/// radix, the last level's count fastest. `None` for rows that are not there, and for a cell
/// past a field's own.
pub fn instance(
    kinds: &[KindRow],
    emitters: &[EmitterRow],
    draw: &ParticleDraw,
    index: u32,
    time: f32,
) -> Option<(usize, Instance)> {
    let per = draw.slots.checked_mul(draw.counts).filter(|per| *per > 0)?;
    let whole = per.checked_mul(draw.cells).filter(|whole| *whole > 0)?;
    let row = draw.first + index / whole;
    let (cell, rest) = ((index % whole) / per, index % per);
    let emitter = emitters.get(row as usize)?;
    if u64::from(cell) >= cells_of(emitter) {
        return None;
    }
    let root = kinds.get(emitter.kind as usize)?;
    let back = (rest / draw.counts) as i32;
    let slot = if root.emission[1] > 0.0 {
        back
    } else {
        let key = field_key(emitter, cell);
        newest_slot(root, key, time) - back
    };
    // The counts of the levels, to read the path's digits from the last level up.
    let mut counts = [1u32; LEVELS];
    let mut kind = root;
    for count in counts.iter_mut().take(draw.level as usize + 1).skip(1) {
        kind = kinds.get(kind.flags[2].checked_sub(1)? as usize)?;
        *count = kind.emission[1] as u32;
    }
    let (mut digits, mut path) = (rest % draw.counts, 0);
    for level in (1..=(draw.level as usize).min(LEVELS - 1)).rev() {
        let count = counts[level].max(1);
        path |= (digits % count) << (2 * (level - 1));
        digits /= count;
    }
    let at = Instance {
        cell,
        slot,
        level: draw.level,
        path,
    };
    Some((row as usize, at))
}

/// The key of an emitter's instance: a field's cell has its own.
fn field_key(emitter: &EmitterRow, cell: u32) -> [u32; 2] {
    if emitter.flags & EMITTER_FIELD == 0 {
        return emitter.key;
    }
    cell_key(emitter.key, field_cell(emitter, cell))
}

/// The level position of a field's cell.
fn field_cell(emitter: &EmitterRow, cell: u32) -> [i32; 2] {
    let columns = (emitter.field[0] as u32).max(1);
    [
        emitter.origin[0] as i32 + (cell % columns) as i32,
        emitter.origin[1] as i32 + (cell / columns) as i32,
    ]
}

/// One particle at one moment, before anything of the frame's is done to it: no light, no
/// glow, no darkening, no mask.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    /// The top-left corner of its glyph cell, in level cells.
    pub place: [f32; 2],
    /// Linear RGB (the stops, the shade, the tint) and its opacity.
    pub color: [f32; 4],
    /// The atlas slot.
    pub glyph: u32,
    /// Glyph size against a cell, about the cell's centre.
    pub scale: f32,
    /// Shear about the cell's centre: pixels to the right for each pixel down.
    pub slant: f32,
    /// Its turn about the cell's centre as a cosine and a sine, clockwise on screen (upright:
    /// `[1, 0]`).
    pub turn: [f32; 2],
    /// When it was born, and how long it lives.
    pub birth: f32,
    pub life: f32,
    /// Where its emitter's source is for it (now, where it was when the particle was born, or
    /// where it was when a follow-up's first ancestor died): its light's second choice is that
    /// cell's.
    pub source: [f32; 2],
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

/// `m` turned so its y points `down` (its x stays to the right of it), and scaled by `down`'s
/// length: a linear map, so a sum of displacements is turned and scaled as one.
fn turned(down: [f32; 2], m: [f32; 2]) -> [f32; 2] {
    [
        down[1] * m[0] + down[0] * m[1],
        down[1] * m[1] - down[0] * m[0],
    ]
}

/// Where an emitter's source is at `t`: a trail's along its flight, eased; a field's cell;
/// any other's along its last move, by the slide's curve.
fn source_at(emitter: &EmitterRow, cell: u32, t: f32) -> [f32; 2] {
    let lerp = |from: [f32; 2], to: [f32; 2], x: f32| {
        [
            from[0] + (to[0] - from[0]) * x,
            from[1] + (to[1] - from[1]) * x,
        ]
    };
    // How far along `[began, ended]` the moment is: before it 0, after it 1.
    let along = |began: f32, ended: f32| {
        if ended > began {
            ((t - began) / (ended - began)).clamp(0.0, 1.0)
        } else if t >= ended {
            1.0
        } else {
            0.0
        }
    };
    if emitter.flags & EMITTER_FIELD != 0 {
        let [x, y] = field_cell(emitter, cell);
        [x as f32, y as f32]
    } else if emitter.flags & EMITTER_TRAIL != 0 {
        let x = along(emitter.span[0], emitter.span[1]);
        lerp(
            emitter.origin,
            emitter.to,
            x + emitter.tint[3] * x * (1.0 - x),
        )
    } else {
        let x = 1.0 - along(emitter.field[2], emitter.field[3]);
        let from = [emitter.field[0], emitter.field[1]];
        lerp(from, emitter.origin, 1.0 - x * x * x)
    }
}

/// How long the particle of `slot` lives.
fn life_of(kind: &KindRow, key: [u32; 2], slot: u32) -> f32 {
    let [_, _, min, max] = kind.emission;
    min + unit(key, slot, DRAW_LIFE) * (max - min)
}

/// Where a particle is from its source at `age`, before the emitter's turn, and the way it
/// is moving then (cells a second; `wander` left out). `aspect` is a cell's width against
/// its height: the ring, `radial`, and `orbit` are measured on screen, in cell heights.
fn motion(kind: &KindRow, key: [u32; 2], slot: u32, aspect: f32, age: f32) -> ([f32; 2], [f32; 2]) {
    let pair = |n: [u32; 2]| [signed(key, slot, n[0]), signed(key, slot, n[1])];
    let [gravity, drag, wander_rate, _] = kind.forces;
    // The arm from `offset` to where it was born, on screen.
    let arm = if kind.flags[0] & KIND_RING != 0 {
        let angle = TAU * unit(key, slot, DRAW_PLACE[0]);
        let distance =
            kind.ring[0] + unit(key, slot, DRAW_PLACE[1]) * (kind.ring[1] - kind.ring[0]);
        [distance * angle.cos(), distance * angle.sin()]
    } else {
        let s = pair(DRAW_PLACE);
        [s[0] * kind.spawn[2] * aspect, s[1] * kind.spawn[3]]
    };
    let s = pair(DRAW_SPEED);
    let v = [
        kind.velocity[0] + s[0] * kind.velocity[2],
        kind.velocity[1] + s[1] * kind.velocity[3],
    ];
    // With drag the age runs out: `slowed` is the age a speed has covered, `left` the share
    // of a speed still there.
    let (slowed, left) = if drag > NO_DRAG {
        let left = (-drag * age).exp();
        ((1.0 - left) / drag, left)
    } else {
        (age, 1.0)
    };
    let radial = kind.ring[2] + unit(key, slot, DRAW_RADIAL) * (kind.ring[3] - kind.ring[2]);
    let length = (arm[0] * arm[0] + arm[1] * arm[1]).sqrt();
    let dir = if length > 0.0 {
        [arm[0] / length, arm[1] / length]
    } else {
        [0.0, 0.0]
    };
    let out = [
        arm[0] + radial * dir[0] * slowed,
        arm[1] + radial * dir[1] * slowed,
    ];
    let spin = TAU * kind.look[1];
    let (sin, cos) = (spin * age).sin_cos();
    let turn = |v: [f32; 2]| [v[0] * cos - v[1] * sin, v[0] * sin + v[1] * cos];
    let arm = turn(out);
    // The arm's own speed: its lengthening along it, and its turning across it.
    let swing = turn([
        radial * dir[0] * left - spin * out[1],
        radial * dir[1] * left + spin * out[0],
    ]);
    let (moved_y, fall) = if drag > NO_DRAG {
        let terminal = gravity / drag;
        (
            (v[1] - terminal) * slowed + terminal * age,
            v[1] * left + terminal * (1.0 - left),
        )
    } else {
        (v[1] * age + 0.5 * gravity * age * age, v[1] + gravity * age)
    };
    let phase = [
        unit(key, slot, DRAW_WANDER[0]),
        unit(key, slot, DRAW_WANDER[1]),
    ];
    let drift = [
        kind.shape[0] * (TAU * (wander_rate * age + phase[0])).sin(),
        kind.shape[1] * (TAU * (WANDER_Y * wander_rate * age + phase[1])).sin(),
    ];
    let place = [
        kind.spawn[0] + arm[0] / aspect + v[0] * slowed + drift[0],
        kind.spawn[1] + arm[1] + moved_y + drift[1],
    ];
    let heading = [v[0] * left + swing[0] / aspect, fall + swing[1]];
    (place, heading)
}

/// The alpha curve at the moment `x` of the life: straight lines between its four points,
/// their values held before the first and after the last.
fn alpha_at(kind: &KindRow, x: f32) -> f32 {
    let (t, a) = (&kind.alpha_t, &kind.alpha_a);
    if x <= t[0] {
        return a[0];
    }
    for i in 0..3 {
        if x < t[i + 1] {
            // From the fainter end, where the precision is.
            return if a[i + 1] < a[i] {
                a[i + 1] + (a[i] - a[i + 1]) * ((t[i + 1] - x) / (t[i + 1] - t[i]))
            } else {
                a[i] + (a[i + 1] - a[i]) * ((x - t[i]) / (t[i + 1] - t[i]))
            };
        }
    }
    a[3]
}

/// The particle of `at` in `emitter` at `time`, or `None` if nothing is drawn for it: it is
/// not alive, its slot is dropped by the emitter's density, an ancestor of it never was, or a
/// row it names is not there.
pub fn evaluate(
    params: &ParticleParams,
    kinds: &[KindRow],
    emitter: &EmitterRow,
    at: Instance,
    time: f32,
) -> Option<Particle> {
    let mut kind = kinds.get(emitter.kind as usize)?;
    let key = field_key(emitter, at.cell);
    let root = at.slot.cast_unsigned();
    let density = (emitter.flags >> EMITTER_DENSITY_SHIFT) & 0xff;
    if density < 255 && unit(key, root, DRAW_DENSITY) * 255.0 >= density as f32 {
        return None;
    }
    let burst = kind.emission[1] > 0.0;
    let mut birth = if burst {
        if at.slot < 0 || at.slot as f32 >= kind.emission[1] {
            return None;
        }
        emitter.span[0] + unit(key, root, DRAW_BIRTH) * kind.look[3]
    } else {
        if kind.emission[0] <= 0.0 {
            return None;
        }
        let phase = unit(key, PHASE_SLOT, DRAW_PHASE);
        let jitter = unit(key, root, DRAW_BIRTH) * kind.forces[3];
        let birth = (at.slot as f32 + phase + jitter) / kind.emission[0];
        if !(emitter.span[0] <= birth && birth <= emitter.span[1]) {
            return None;
        }
        birth
    };
    let aspect = if params.cell_size[1] > 0.0 && params.cell_size[0] > 0.0 {
        params.cell_size[0] / params.cell_size[1]
    } else {
        1.0
    };
    // The chain, from the root down: each ancestor at one age, its death.
    let follows = kind.flags[0] & KIND_FOLLOW != 0;
    let moves = emitter.flags & (EMITTER_FIELD | EMITTER_TRAIL) == 0;
    let mut source = if moves && follows {
        source_at(emitter, at.cell, time)
    } else {
        source_at(emitter, at.cell, birth)
    };
    let mut from = source;
    let mut slot = root;
    for level in 1..=at.level {
        if level > params.chain_depth || level as usize >= LEVELS {
            return None;
        }
        let death = birth + life_of(kind, key, slot);
        if !burst && death > emitter.span[1] {
            return None;
        }
        if level == 1 && moves && follows {
            // A follow-up is left where it is born: where the source was at that death.
            source = source_at(emitter, at.cell, death);
            from = source;
        }
        let end = motion(kind, key, slot, aspect, death - birth).0;
        from = add(from, turned(emitter.down, end));
        kind = kinds.get(kind.flags[2].checked_sub(1)? as usize)?;
        if (at.path >> (2 * (level - 1))) & 3 >= kind.emission[1] as u32 {
            return None;
        }
        let path = at.path & ((1u32 << (2 * level)) - 1);
        slot = mix(root ^ mix(level ^ path.wrapping_mul(GOLDEN)));
        birth = death + unit(key, slot, DRAW_BIRTH) * kind.look[3];
    }
    let life = life_of(kind, key, slot);
    let age = time - birth;
    if !(0.0 <= age && age < life) {
        return None;
    }
    let x = age / life;
    let (moved, heading) = motion(kind, key, slot, aspect, age);
    let place = add(from, turned(emitter.down, moved));

    let flags = kind.flags[0];
    let glyphs = (flags & KIND_GLYPHS).max(1);
    let pick = if flags & KIND_PICK_LIFE != 0 {
        x
    } else {
        unit(key, slot, DRAW_GLYPH)
    };
    let glyph = ((pick * glyphs as f32) as u32).min(glyphs - 1);
    let glyph = (kind.glyphs[(glyph / 2) as usize] >> (16 * (glyph % 2))) & 0xffff;

    let stops = ((flags >> KIND_COLORS_SHIFT) & KIND_COLORS).max(1);
    let mut rgb = [0.0; 3];
    if stops == 1 {
        rgb.copy_from_slice(&kind.colors[0][..3]);
    } else {
        let t = x * (stops - 1) as f32;
        let i = (t as u32).min(stops - 2) as usize;
        let f = t - i as f32;
        for (c, out) in rgb.iter_mut().enumerate() {
            *out = kind.colors[i][c] + (kind.colors[i + 1][c] - kind.colors[i][c]) * f;
        }
    }
    let shade = 1.0 + kind.look[2] * signed(key, slot, DRAW_SHADE);
    let color = [
        rgb[0] * shade * emitter.tint[0],
        rgb[1] * shade * emitter.tint[1],
        rgb[2] * shade * emitter.tint[2],
        alpha_at(kind, x),
    ];

    let cell = params.cell_size;
    let mut slant = 0.0;
    let mut turn = [1.0, 0.0];
    if flags & KIND_SHEAR != 0 {
        let along = turned(emitter.down, [kind.velocity[0], kind.velocity[1]]);
        if along[1] != 0.0 {
            slant = along[0] * cell[0] / (along[1] * cell[1]);
        }
    } else if flags & KIND_TURN != 0 {
        let way = turned(emitter.down, heading);
        let way = [way[0] * cell[0], way[1] * cell[1]];
        let speed = (way[0] * way[0] + way[1] * way[1]).sqrt();
        if speed > 0.0 {
            turn = [way[0] / speed, way[1] / speed];
        }
    }
    Some(Particle {
        place,
        color,
        glyph,
        scale: kind.shape[2] + x * (kind.shape[3] - kind.shape[2]),
        slant,
        turn,
        birth,
        life,
        source,
    })
}

/// Every particle the rows draw at `time`, in the order of the draws (which is the order a
/// host draws them in), each with its emitter's row: before the mask, a field's `where` and
/// light, and everything [`Particle`] leaves to the frame.
pub fn alive(
    params: &ParticleParams,
    kinds: &[KindRow],
    emitters: &[EmitterRow],
    time: f32,
) -> Vec<(usize, Particle)> {
    let mut out = Vec::new();
    for draw in draws(kinds, emitters, params.chain_depth) {
        for index in 0..draw.instances {
            let Some((row, at)) = instance(kinds, emitters, &draw, index, time) else {
                continue;
            };
            if let Some(particle) = evaluate(params, kinds, &emitters[row], at, time) {
                out.push((row, particle));
            }
        }
    }
    out
}
