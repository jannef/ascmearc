//! Glyph animation: the curves, per-cell phases, and the table of terrain animations
//! the grid shader reads.
//!
//! Everything here is a pure function of visual time, so `--freeze-time` makes frames
//! reproducible. Animation that stays inside its cell (`wave`, `flow`, `shimmer`, `cycle`) runs in
//! the grid shader (`console.wgsl`, which mirrors the curves below) from per-cell data. On the
//! free-glyph layer (creatures, and `pulse` terrain, which grows beyond its cell) a glyph that
//! moves or grows (`wave`, `pulse`) carries its [`Curve`], which the free-glyph shader evaluates
//! from the frame's visual time, so the glyph's instance stays the same while it only animates;
//! what changes its colour or its glyph (`shimmer`, `cycle`) is evaluated here ([`evaluate`]).
//! The curves both shaders share are the engine's `anim.wgsl`; `shader_constants_match` holds its
//! numbers against these.
//!
//! Water (still water is a `wave`, running water a `flow`, either may glint) is in
//! [`super::water`].

use super::console::CellAnim;
use super::water::flow_byte;
use crate::client::watch::Revision;
use crate::frontend::{GridAnim, GridAnims};
use crate::render::color::LinearRgba;
use crate::settings::{Palette, Role};
use ascmearc_core::Pos;
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{Content, Flow, GlyphAnim, RoomEffectDef, TerrainId};
use glam::Vec2;
use std::f32::consts::{PI, TAU};

/// Shader kind of a grid animation (`GridAnim::kind`); 0 means static: the glyph stays as it
/// is, though it may still glint (a room's frost, [`AnimTable::room`]).
const KIND_STILL: u32 = 0;
const KIND_WAVE: u32 = 1;
const KIND_SHIMMER: u32 = 2;
const KIND_CYCLE: u32 = 3;
const KIND_FLOW: u32 = 4;

/// Most animated terrain types the grid shader can tell apart.
pub const MAX_GRID_ANIMS: usize = crate::frontend::GRID_ANIMS;

/// One floor cell in this many of a glinting room glints (`AnimTable::room`): with the glint's
/// own pace (a chance in each cycle of about nine seconds), about the design's "one floor glyph
/// in twelve, once in five to eight seconds" (docs/design/fx-eye-candy.md 4.16).
pub const ROOM_GLINT_ONE_IN: u32 = 4;

/// Keeps the choice of a room's glinting cells apart from the glint's own hash of the cell.
const ROOM_GLINT_SALT: u32 = 0x5f6c_7a31;

/// Most frames a grid `cycle` may have (two 16-bit atlas slots per `u32`).
pub const MAX_CYCLE_FRAMES: usize = 8;

/// Sideways sway of a wave relative to its vertical bob: together they trace an ellipse, the way
/// water moves under a passing wave. Mostly vertical, because wide glyphs like `~` have room to
/// move up and down in their cell but not sideways.
const WAVE_SWAY: f32 = 0.35;

/// Cycles the wave phase advances per cell along x and y, so crests travel across a pool.
const WAVE_TRAVEL: Vec2 = Vec2::new(0.13, 0.06);

/// How far (in cycles) a cell's wave phase may stray from the travelling front.
const WAVE_JITTER: f32 = 0.15;

/// Heartbeat bumps as (center, half width) in beats; the "dub" is smaller than the "lub".
const LUB: (f32, f32) = (0.10, 0.10);
const DUB: (f32, f32) = (0.32, 0.10);
const DUB_HEIGHT: f32 = 0.6;

/// A well-mixed 32-bit hash of a grid position, identical on every platform. Mirrored in
/// `console.wgsl`.
pub fn cell_hash(p: Pos) -> u32 {
    scramble((p.x as u32).wrapping_mul(0x8da6_b343) ^ (p.y as u32).wrapping_mul(0xd816_3841))
}

/// The MurmurHash3 finalizer: mixes every bit of `h` into every bit of the result. Mirrored in
/// `console.wgsl`.
pub fn scramble(mut h: u32) -> u32 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}

/// A phase in `[0, 1)` cycles from a hash.
pub fn hash_phase(hash: u32) -> f32 {
    (hash >> 8) as f32 / (1u32 << 24) as f32
}

/// The phase of a `wave` at `p`: a front travelling across the level, plus per-cell jitter so
/// neighbors never move in lockstep.
pub fn wave_phase(p: Pos) -> f32 {
    let front = p.x as f32 * WAVE_TRAVEL.x + p.y as f32 * WAVE_TRAVEL.y;
    (front + WAVE_JITTER * hash_phase(cell_hash(p))).rem_euclid(1.0)
}

/// The phase of a non-travelling animation at `p` (independent per cell).
pub fn cell_phase(p: Pos) -> f32 {
    hash_phase(cell_hash(p))
}

/// Quantizes a phase to the byte stored in the per-cell animation texture.
pub fn phase_byte(phase: f32) -> u8 {
    ((phase.rem_euclid(1.0) * 256.0) as u32).min(255) as u8
}

/// Offset of a `wave` glyph at `time`, in cell widths (x right, y down): a bob of `amount` with
/// a smaller sideways sway.
pub fn wave_offset(time: f32, speed: f32, amount: f32, phase: f32) -> Vec2 {
    let a = TAU * (time * speed - phase);
    Vec2::new(WAVE_SWAY * a.cos(), a.sin()) * amount
}

/// How far a `shimmer` has moved toward its color at `time`, in `[0, 1]`.
pub fn shimmer_mix(time: f32, speed: f32, phase: f32) -> f32 {
    0.5 - 0.5 * (TAU * (time * speed + phase)).cos()
}

/// A slow breath at `time`, in `[0, 1]`: 0 at the start of each `period` seconds (shifted by
/// `phase`, in periods), 1 halfway through. CPU only (the unaware mark, `ui/glyphs.rs`): no
/// shader mirrors it.
pub fn breathe(time: f32, period: f32, phase: f32) -> f32 {
    0.5 - 0.5 * (TAU * (time / period + phase)).cos()
}

/// The frame a `cycle` of `frames` frames shows at `time`.
pub fn cycle_frame(time: f32, fps: f32, phase: f32, frames: usize) -> usize {
    if frames == 0 {
        return 0;
    }
    let n = frames as f32;
    ((time * fps + phase * n).floor().rem_euclid(n) as usize).min(frames - 1)
}

/// A raised-cosine bump: 1 at `center`, falling smoothly to 0 at `center ± half_width`.
fn bump(x: f32, (center, half_width): (f32, f32)) -> f32 {
    let d = (x - center).abs() / half_width;
    if d >= 1.0 {
        0.0
    } else {
        0.5 + 0.5 * (PI * d).cos()
    }
}

/// The "lub-dub" heartbeat envelope over one beat, in `[0, 1]`: a strong beat, a softer echo,
/// then rest.
pub fn heartbeat(beat: f32) -> f32 {
    let x = beat.rem_euclid(1.0);
    bump(x, LUB) + DUB_HEIGHT * bump(x, DUB)
}

/// Scale of a `pulse` glyph at `time` (1 at rest).
pub fn pulse_scale(time: f32, bpm: f32, amount: f32, phase: f32) -> f32 {
    1.0 + amount * heartbeat(time * bpm / 60.0 + phase)
}

/// A free glyph's motion, which the free-glyph shader evaluates from the frame's visual time
/// (`frontend::CURVE_WAVE`, `frontend::CURVE_PULSE`; `anim.wgsl`): the glyph's instance carries
/// it unchanged while the glyph only animates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    /// [`wave_offset`]: a bob with a sideways sway, `amount` cell widths, `speed` a second.
    Wave { speed: f32, amount: f32, phase: f32 },
    /// [`pulse_scale`]: a heartbeat of `amount` at `bpm` beats a minute.
    Pulse { bpm: f32, amount: f32, phase: f32 },
}

impl Curve {
    /// The curve of `anim` for a glyph whose phase is `phase` (in cycles), if it moves or grows
    /// the glyph (`wave`, `pulse`).
    pub fn of(anim: &GlyphAnim, phase: f32) -> Option<Curve> {
        match *anim {
            GlyphAnim::Wave { speed, amount, .. } => Some(Curve::Wave {
                speed,
                amount,
                phase,
            }),
            GlyphAnim::Pulse { bpm, amount } => Some(Curve::Pulse { bpm, amount, phase }),
            _ => None,
        }
    }

    /// Where the curve has the glyph at `time`: its offset from its cell, in cell widths, and
    /// its scale about the cell centre. What the shader draws, here for the tests and for the
    /// glyphs a picture holds still.
    pub fn at(self, time: f32) -> (Vec2, f32) {
        match self {
            Curve::Wave {
                speed,
                amount,
                phase,
            } => (wave_offset(time, speed, amount, phase), 1.0),
            Curve::Pulse { bpm, amount, phase } => {
                (Vec2::ZERO, pulse_scale(time, bpm, amount, phase))
            }
        }
    }
}

/// An animation evaluated at one moment, for the free-glyph layer: what changes the glyph's
/// colour or the glyph itself. Its motion is a [`Curve`], which the shader evaluates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimFrame {
    /// The glyph to show instead of the base glyph (`cycle`).
    pub glyph: Option<char>,
    /// Blend of the foreground toward a color (`shimmer`): the color and its weight.
    pub tint: Option<(Rgb, f32)>,
}

impl AnimFrame {
    /// No animation.
    pub const STILL: AnimFrame = AnimFrame {
        glyph: None,
        tint: None,
    };
}

/// Evaluates `anim` at `time` for a glyph whose phase is `phase` (in cycles): its colour and
/// its glyph. A `wave` or a `pulse` is still here: it is the glyph's [`Curve`].
pub fn evaluate(anim: &GlyphAnim, time: f32, phase: f32) -> AnimFrame {
    let mut frame = AnimFrame::STILL;
    match anim {
        // The shader's ([`Curve`]). Running water is terrain in the grid; a free glyph has no
        // flow to follow.
        GlyphAnim::Wave { .. } | GlyphAnim::Pulse { .. } | GlyphAnim::Flow { .. } => {}
        GlyphAnim::Shimmer { color, speed } => {
            frame.tint = Some((*color, shimmer_mix(time, *speed, phase)));
        }
        GlyphAnim::Cycle { frames, fps } => {
            let n = frames.chars().count();
            frame.glyph = frames.chars().nth(cycle_frame(time, *fps, phase, n));
        }
    }
    frame
}

/// Where a terrain type's animation runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainAnim {
    /// In the grid shader; `entry` is the table entry plus one (as stored per cell). A
    /// `travelling` phase follows a front across the level (`wave`); a `flows` cell carries its
    /// flow (`flow`).
    Grid {
        entry: u8,
        travelling: bool,
        flows: bool,
    },
    /// On the free-glyph layer, because it grows beyond its cell (`pulse`).
    Free,
}

/// How each terrain type animates, and the shader table for those animated in the grid. Rebuilt
/// when the atlas or palette changes (cycle frames are atlas slots; shimmer colors go through the
/// palette). Empty with glyph animation off.
#[derive(Debug, Default)]
pub struct AnimTable {
    /// Which table this is: each one built is another (`client/watch.rs`), so what was drawn
    /// from the last one knows to draw again.
    revision: Revision,
    terrain: Vec<Option<TerrainAnim>>,
    /// The special rooms whose bare floor glints (`RoomEffectDef::glint`): the effect's id and
    /// its table entry plus one.
    rooms: Vec<(String, u8)>,
    /// The grid shader's table, as the frame carries it (`Frame::anims`).
    pub gpu: GridAnims,
}

impl AnimTable {
    /// Which table this is: another for every one built.
    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// Builds the table for `content`; `slot` maps a glyph to its atlas slot. With `enabled`
    /// false (glyph animation off) nothing animates.
    pub fn new(
        content: &Content,
        slot: impl Fn(char) -> u16,
        enabled: bool,
        palette: Palette,
    ) -> Self {
        let mut table = Self::default();
        let mut next = 0;
        for def in content.terrain_defs() {
            let anim = def.anim.as_ref().filter(|_| enabled);
            let entry = match anim {
                None => None,
                Some(GlyphAnim::Pulse { .. }) => Some(TerrainAnim::Free),
                Some(_) if next >= MAX_GRID_ANIMS => {
                    tracing::warn!("too many animated terrain types; `{}` stays still", def.id);
                    None
                }
                Some(anim) => grid_anim(anim, &slot, palette).map(|gpu| {
                    table.gpu[next] = gpu;
                    next += 1;
                    TerrainAnim::Grid {
                        entry: next as u8,
                        travelling: gpu.kind == KIND_WAVE,
                        flows: gpu.kind == KIND_FLOW,
                    }
                }),
            };
            table.terrain.push(entry);
        }
        for def in content.room_effects().defs() {
            if !enabled || def.glint == 0 {
                continue;
            }
            if next >= MAX_GRID_ANIMS {
                tracing::warn!(
                    "too many grid animations; the room `{}` does not glint",
                    def.id
                );
                continue;
            }
            table.gpu[next] = GridAnim {
                kind: KIND_STILL,
                glint: f32::from(def.glint) / 100.0,
                ..Default::default()
            };
            next += 1;
            table.rooms.push((def.id.clone(), next as u8));
        }
        table
    }

    /// Per-cell animation data for a bare floor cell of the special room `room` at level
    /// position `p` that glints (one in [`ROOM_GLINT_ONE_IN`], picked by the position), or `None`.
    /// The shader's glint is the water's (`water::glint`): now and then, brief, in the light on
    /// the cell, so a cell in the dark never glints.
    pub fn room(&self, room: &RoomEffectDef, p: Pos) -> Option<CellAnim> {
        let (_, entry) = self.rooms.iter().find(|(id, _)| *id == room.id)?;
        let picked = scramble(cell_hash(p) ^ ROOM_GLINT_SALT).is_multiple_of(ROOM_GLINT_ONE_IN);
        picked.then_some(CellAnim {
            entry: *entry,
            ..CellAnim::STILL
        })
    }

    /// How terrain `t` animates, if at all.
    pub fn terrain(&self, t: TerrainId) -> Option<TerrainAnim> {
        self.terrain.get(usize::from(t.0)).copied().flatten()
    }

    /// Per-cell animation data for visible terrain `t` at level position `p`, where running water
    /// flows as `flow`.
    pub fn cell(&self, t: TerrainId, p: Pos, flow: Option<Flow>) -> CellAnim {
        match self.terrain(t) {
            Some(TerrainAnim::Grid {
                entry,
                travelling,
                flows,
            }) => CellAnim {
                entry,
                phase: phase_byte(if travelling {
                    wave_phase(p)
                } else {
                    cell_phase(p)
                }),
                flow: flow.filter(|_| flows).map_or(0, flow_byte),
            },
            _ => CellAnim::STILL,
        }
    }
}

fn linear(c: Rgb) -> [f32; 4] {
    let l = LinearRgba::from_srgb_u8(c.r, c.g, c.b);
    [l.red, l.green, l.blue, 1.0]
}

/// The shader form of a grid animation; `None` for animations that do nothing.
fn grid_anim(anim: &GlyphAnim, slot: impl Fn(char) -> u16, palette: Palette) -> Option<GridAnim> {
    Some(match anim {
        GlyphAnim::Wave {
            speed,
            amount,
            glint,
        } => GridAnim {
            kind: KIND_WAVE,
            speed: *speed,
            amount: *amount,
            glint: *glint,
            ..Default::default()
        },
        GlyphAnim::Flow { speed, glint } => GridAnim {
            kind: KIND_FLOW,
            speed: *speed,
            glint: *glint,
            ..Default::default()
        },
        GlyphAnim::Shimmer { color, speed } => GridAnim {
            kind: KIND_SHIMMER,
            speed: *speed,
            color: linear(palette.apply(*color, Role::Fg)),
            ..Default::default()
        },
        GlyphAnim::Cycle { frames, fps } => {
            let slots: Vec<u32> = frames
                .chars()
                .take(MAX_CYCLE_FRAMES)
                .map(|c| u32::from(slot(c)))
                .collect();
            if slots.len() < 2 {
                return None;
            }
            let mut packed = [0u32; MAX_CYCLE_FRAMES / 2];
            for (i, s) in slots.iter().enumerate() {
                packed[i / 2] |= s << (16 * (i % 2));
            }
            GridAnim {
                kind: KIND_CYCLE,
                speed: *fps,
                frame_count: slots.len() as u32,
                frames: packed,
                ..Default::default()
            }
        }
        GlyphAnim::Pulse { .. } => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_constants_match() {
        let src = crate::render::shader_source!("console");
        for (name, value) in [
            ("KIND_WAVE", KIND_WAVE as f32),
            ("KIND_SHIMMER", KIND_SHIMMER as f32),
            ("KIND_CYCLE", KIND_CYCLE as f32),
            ("KIND_FLOW", KIND_FLOW as f32),
        ] {
            assert_eq!(crate::render::shader_const(src, name), value, "{name}");
        }
        assert!(src.contains(&format!("array<GridAnim, {MAX_GRID_ANIMS}>")));
        // The curves the console and the free glyphs share.
        let curves = crate::render::shader_source!("anim");
        for (name, value) in [
            ("PI", PI),
            ("TAU", TAU),
            ("WAVE_SWAY", WAVE_SWAY),
            ("LUB_CENTER", LUB.0),
            ("LUB_HALF_WIDTH", LUB.1),
            ("DUB_CENTER", DUB.0),
            ("DUB_HALF_WIDTH", DUB.1),
            ("DUB_HEIGHT", DUB_HEIGHT),
        ] {
            let shader = crate::render::shader_const(curves, name);
            assert!(
                (shader - value).abs() <= 1e-6,
                "{name}: {shader} and {value}"
            );
        }
        let free = crate::render::shader_source!("free_glyph");
        assert_eq!(
            crate::render::shader_const(free, "CURVE_WAVE"),
            crate::frontend::CURVE_WAVE as f32
        );
        assert_eq!(
            crate::render::shader_const(free, "CURVE_PULSE"),
            crate::frontend::CURVE_PULSE as f32
        );
    }

    /// The shader's curves are these functions, written as `anim.wgsl` writes them (the same
    /// operations in the same order), so on the CPU they agree to the bit.
    #[test]
    fn the_shaders_curves_are_these() {
        fn bump_wgsl(x: f32, center: f32, half_width: f32) -> f32 {
            let d = (x - center).abs() / half_width;
            if d >= 1.0 {
                return 0.0;
            }
            0.5 + 0.5 * (PI * d).cos()
        }
        fn pulse_wgsl(t: f32, bpm: f32, amount: f32, phase: f32) -> f32 {
            let beat = t * bpm / 60.0 + phase;
            let x = beat - beat.floor();
            let heartbeat = bump_wgsl(x, LUB.0, LUB.1) + DUB_HEIGHT * bump_wgsl(x, DUB.0, DUB.1);
            1.0 + amount * heartbeat
        }
        for i in 0..2000 {
            let t = i as f32 * 0.0137;
            let pulse = pulse_wgsl(t, 54.0, 0.18, 0.3);
            assert_eq!(pulse, pulse_scale(t, 54.0, 0.18, 0.3), "{t}");
            let a = TAU * (t * 0.6 - 0.3);
            let wave = Vec2::new(WAVE_SWAY * a.cos(), a.sin()) * 0.25;
            assert_eq!(wave, wave_offset(t, 0.6, 0.25, 0.3), "{t}");
        }
        // And `anim.wgsl` writes them so.
        let curves = crate::render::shader_source!("anim");
        for line in [
            "let a = TAU * (t * speed - phase);",
            "return vec2(WAVE_SWAY * cos(a), sin(a)) * amount;",
            "let d = abs(x - center) / half_width;",
            "return 0.5 + 0.5 * cos(PI * d);",
            "let x = fract(beat);",
            "return bump(x, LUB_CENTER, LUB_HALF_WIDTH) + DUB_HEIGHT * bump(x, DUB_CENTER, DUB_HALF_WIDTH);",
            "return 1.0 + amount * heartbeat(t * bpm / 60.0 + phase);",
        ] {
            assert!(curves.contains(line), "anim.wgsl: {line}");
        }
    }

    #[test]
    fn hash_is_stable_and_neighbors_differ() {
        assert_eq!(cell_hash(Pos::new(3, 7)), cell_hash(Pos::new(3, 7)));
        let h = cell_hash(Pos::new(10, 10));
        for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1)] {
            assert_ne!(h, cell_hash(Pos::new(10 + dx, 10 + dy)));
        }
        assert_ne!(cell_hash(Pos::new(1, 2)), cell_hash(Pos::new(2, 1)));
    }

    #[test]
    fn hash_phases_spread_over_the_cycle() {
        let mut buckets = [0u32; 8];
        for y in 0..40 {
            for x in 0..40 {
                let phase = cell_phase(Pos::new(x, y));
                assert!((0.0..1.0).contains(&phase));
                buckets[(phase * 8.0) as usize] += 1;
            }
        }
        // 1600 samples, 200 expected per bucket.
        assert!(
            buckets.iter().all(|&n| (140..260).contains(&n)),
            "{buckets:?}"
        );
    }

    #[test]
    fn wave_phase_travels_with_jitter() {
        let a = wave_phase(Pos::new(0, 0));
        let b = wave_phase(Pos::new(1, 0));
        let ahead = (b - a).rem_euclid(1.0);
        // The front advances by WAVE_TRAVEL.x, jitter moves it by less than WAVE_JITTER.
        assert!((ahead - WAVE_TRAVEL.x).abs() < WAVE_JITTER || ahead > 1.0 - WAVE_JITTER);
        assert!((0.0..1.0).contains(&wave_phase(Pos::new(-5, 300))));
    }

    #[test]
    fn a_frosty_room_glints_still_on_a_share_of_its_cells() {
        let content = ascmearc_assets::content().expect("builtin content");
        let effects = content.room_effects();
        let cold = effects.get(effects.id("cold").expect("cold"));
        let hot = effects.get(effects.id("hot").expect("hot"));
        let table = AnimTable::new(&content, |_| 0, true, Palette::Default);
        let cells: Vec<CellAnim> = (0..40)
            .flat_map(|y| (0..40).map(move |x| Pos::new(x, y)))
            .filter_map(|p| table.room(cold, p))
            .collect();
        // One in `ROOM_GLINT_ONE_IN` of 1600, give or take.
        let want = 1600 / ROOM_GLINT_ONE_IN as usize;
        assert!(cells.len().abs_diff(want) < want / 5, "{}", cells.len());
        let entry = table.gpu[usize::from(cells[0].entry) - 1];
        assert_eq!(entry.kind, KIND_STILL, "the glyph stays as it is");
        assert!((entry.glint - f32::from(cold.glint) / 100.0).abs() < 1e-6);
        assert!(entry.glint > 0.0);
        // A room without a glint has no entry, and without glyph animation none has.
        assert_eq!(table.room(hot, Pos::new(0, 0)), None);
        let off = AnimTable::new(&content, |_| 0, false, Palette::Default);
        assert!((0..40).all(|x| off.room(cold, Pos::new(x, 0)).is_none()));
    }

    #[test]
    fn phase_bytes_round_trip() {
        assert_eq!(phase_byte(0.0), 0);
        assert_eq!(phase_byte(0.5), 128);
        assert_eq!(phase_byte(0.999_999), 255);
        assert_eq!(phase_byte(1.25), 64);
        assert_eq!(phase_byte(-0.25), 192);
    }

    #[test]
    fn heartbeat_has_lub_then_smaller_dub_then_rest() {
        let lub = heartbeat(LUB.0);
        let dub = heartbeat(DUB.0);
        assert!((lub - 1.0).abs() < 1e-6);
        assert!((dub - DUB_HEIGHT).abs() < 1e-6);
        assert!(heartbeat(0.21) < 0.05, "a pause between lub and dub");
        assert_eq!(heartbeat(0.7), 0.0);
        // Continuous across the beat boundary.
        assert!((heartbeat(0.999) - heartbeat(1.001)).abs() < 1e-3);
        let peak = (0..1000)
            .map(|i| heartbeat(i as f32 / 1000.0))
            .fold(0.0, f32::max);
        assert!(peak <= 1.0 + 1e-6);
    }

    #[test]
    fn pulse_grows_beyond_the_cell_and_rests_at_one() {
        assert_eq!(pulse_scale(0.7, 60.0, 0.2, 0.0), 1.0);
        let peak = pulse_scale(LUB.0, 60.0, 0.2, 0.0);
        assert!((peak - 1.2).abs() < 1e-5);
        // 120 bpm beats twice as fast.
        assert!((pulse_scale(LUB.0 / 2.0, 120.0, 0.2, 0.0) - 1.2).abs() < 1e-5);
    }

    #[test]
    fn wave_bobs_within_amount() {
        for i in 0..100 {
            let o = wave_offset(i as f32 * 0.037, 0.6, 0.25, 0.3);
            assert!(o.y.abs() <= 0.25 + 1e-6 && o.x.abs() <= 0.25 * WAVE_SWAY + 1e-6);
        }
        // A quarter period apart, the glyph moves from center height to the bottom of its bob.
        let speed = 0.5;
        let a = wave_offset(0.0, speed, 0.2, 0.0);
        let b = wave_offset(0.25 / speed, speed, 0.2, 0.0);
        assert!(a.y.abs() < 1e-6 && (b.y - 0.2).abs() < 1e-5);
        // Phase shifts the wave in time: a cell further along the front lags behind.
        let ahead = wave_offset(1.0, speed, 0.2, 0.25);
        assert!((ahead - wave_offset(0.5, speed, 0.2, 0.0)).length() < 1e-5);
    }

    #[test]
    fn shimmer_oscillates_between_base_and_color() {
        assert!(shimmer_mix(0.0, 1.0, 0.0).abs() < 1e-6);
        assert!((shimmer_mix(0.5, 1.0, 0.0) - 1.0).abs() < 1e-6);
        assert!((shimmer_mix(0.0, 1.0, 0.5) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn cycle_steps_through_frames() {
        let frames: Vec<usize> = (0..6)
            .map(|i| cycle_frame(i as f32 * 0.5, 2.0, 0.0, 3))
            .collect();
        assert_eq!(frames, vec![0, 1, 2, 0, 1, 2]);
        assert_eq!(cycle_frame(0.0, 1.0, 0.5, 2), 1);
        assert_eq!(cycle_frame(3.0, 1.0, 0.0, 0), 0);
    }

    #[test]
    fn evaluate_maps_each_kind() {
        let wave = GlyphAnim::Wave {
            speed: 1.0,
            amount: 0.2,
            glint: 0.0,
        };
        // Motion is the shader's: a curve, still here.
        assert_eq!(evaluate(&wave, 0.25, 0.0), AnimFrame::STILL);
        let curve = Curve::of(&wave, 0.0).expect("a wave moves");
        assert!((curve.at(0.25).0.y - 0.2).abs() < 1e-5);
        let flow = GlyphAnim::Flow {
            speed: 1.0,
            glint: 0.0,
        };
        assert_eq!(evaluate(&flow, 0.25, 0.0), AnimFrame::STILL);
        assert_eq!(Curve::of(&flow, 0.0), None);
        let cycle = GlyphAnim::Cycle {
            frames: "~≈".into(),
            fps: 1.0,
        };
        assert_eq!(evaluate(&cycle, 1.5, 0.0).glyph, Some('≈'));
        let shimmer = GlyphAnim::Shimmer {
            color: Rgb::WHITE,
            speed: 1.0,
        };
        let (color, weight) = evaluate(&shimmer, 0.5, 0.0).tint.expect("shimmer tints");
        assert_eq!(color, Rgb::WHITE);
        assert!((weight - 1.0).abs() < 1e-5);
        assert_eq!(Curve::of(&shimmer, 0.0), None);
        let pulse = GlyphAnim::Pulse {
            bpm: 60.0,
            amount: 0.5,
        };
        assert_eq!(evaluate(&pulse, LUB.0, 0.0), AnimFrame::STILL);
        let curve = Curve::of(&pulse, 0.0).expect("a pulse grows");
        assert_eq!(
            curve.at(LUB.0),
            (Vec2::ZERO, pulse_scale(LUB.0, 60.0, 0.5, 0.0))
        );
        assert!(curve.at(LUB.0).1 > 1.4);
    }

    #[test]
    fn table_assigns_grid_entries_and_free_pulses() {
        let content = ascmearc_assets::content().expect("built-in content loads");
        let water = content.terrain_id("water").expect("water exists");
        let altar = content.terrain_id("altar").expect("altar exists");
        let floor = content.terrain_id("floor").expect("floor exists");
        let table = AnimTable::new(&content, |_| 7, true, Palette::Default);
        assert!(matches!(
            table.terrain(water),
            Some(TerrainAnim::Grid {
                travelling: true,
                ..
            })
        ));
        assert_eq!(table.terrain(altar), Some(TerrainAnim::Free));
        assert_eq!(table.terrain(floor), None);
        let cell = table.cell(water, Pos::new(4, 2), None);
        assert!(cell.entry > 0);
        let still = table.gpu[usize::from(cell.entry) - 1];
        assert_eq!(still.kind, KIND_WAVE);
        assert!(still.glint > 0.0, "still water glints");
        assert_eq!(table.cell(floor, Pos::new(4, 2), None), CellAnim::STILL);

        let reduced = AnimTable::new(&content, |_| 7, false, Palette::Default);
        assert_eq!(reduced.terrain(water), None);
        assert_eq!(reduced.terrain(altar), None);
    }

    #[test]
    fn running_water_cells_carry_their_flow() {
        let content = ascmearc_assets::content().expect("built-in content loads");
        let running = content.terrain_id("running_water").expect("running water");
        let water = content.terrain_id("water").expect("still water");
        let table = AnimTable::new(&content, |_| 7, true, Palette::Default);
        assert!(matches!(
            table.terrain(running),
            Some(TerrainAnim::Grid { flows: true, .. })
        ));
        let south = Flow::new(ascmearc_core::Dir::S, 100);
        let cell = table.cell(running, Pos::new(4, 2), Some(south));
        assert_eq!(table.gpu[usize::from(cell.entry) - 1].kind, KIND_FLOW);
        assert_eq!(cell.flow, flow_byte(south));
        // Without a flow the water lies still; still water never carries one.
        assert_eq!(table.cell(running, Pos::new(4, 2), None).flow, 0);
        assert_eq!(table.cell(water, Pos::new(4, 2), Some(south)).flow, 0);
        // Reduced effects: nothing animates, so no flow either.
        let reduced = AnimTable::new(&content, |_| 7, false, Palette::Default);
        assert_eq!(
            reduced.cell(running, Pos::new(4, 2), Some(south)),
            CellAnim::STILL
        );
    }

    #[test]
    fn shimmer_color_in_the_shader_table_uses_the_palette() {
        let shimmer = GlyphAnim::Shimmer {
            color: Rgb::new(0xff, 0xd0, 0x60),
            speed: 1.0,
        };
        let table = |palette| grid_anim(&shimmer, |_| 0, palette).expect("shimmer").color;
        assert_eq!(table(Palette::Default), linear(Rgb::new(0xff, 0xd0, 0x60)));
        let high = Palette::HighContrast.apply(Rgb::new(0xff, 0xd0, 0x60), Role::Fg);
        assert_eq!(table(Palette::HighContrast), linear(high));
        assert_ne!(table(Palette::HighContrast), table(Palette::Default));
    }

    #[test]
    fn cycle_frames_pack_two_slots_per_word() {
        let anim = GlyphAnim::Cycle {
            frames: "abc".into(),
            fps: 2.0,
        };
        let gpu = grid_anim(&anim, |c| c as u16, Palette::Default).expect("three frames animate");
        assert_eq!(gpu.frame_count, 3);
        assert_eq!(gpu.frames[0], u32::from(b'a') | (u32::from(b'b') << 16));
        assert_eq!(gpu.frames[1], u32::from(b'c'));
        let single = GlyphAnim::Cycle {
            frames: "a".into(),
            fps: 2.0,
        };
        assert_eq!(grid_anim(&single, |c| c as u16, Palette::Default), None);
    }
}
