//! Glyph animation: the curves, per-cell phases, and the table of terrain animations
//! the grid shader reads.
//!
//! Everything here is a pure function of visual time, so `--freeze-time` makes frames
//! reproducible. Animation that stays inside its cell (`wave`, `flow`, `shimmer`, `cycle`) runs in
//! the grid shader (`console.wgsl`) from per-cell data. On the
//! free-glyph layer (creatures, and `pulse` terrain, which grows beyond its cell) a glyph that
//! moves or grows (`wave`, `pulse`) carries its [`Curve`], which the free-glyph shader evaluates
//! from the frame's visual time, so the glyph's instance stays the same while it only animates;
//! what changes its colour or its glyph (`shimmer`, `cycle`) is its look
//! (`render/free_glyph.rs`), which the shader evaluates too. The curves both shaders
//! share are the engine's `anim.wgsl`.
//!
//! Water (still water is a `wave`, running water a `flow`, either may glint) is in
//! [`super::water`].

use super::console::CellAnim;
use super::water::flow_byte;
use crate::client::watch::Revision;
use crate::frontend::{GridAnim, GridAnims};
use crate::looks::{Anims, GlyphAnim};
use crate::settings::{Palette, Role};
use ascmearc_simulation::Pos;
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::{Content, Flow, TerrainId};
use glam::Vec2;

/// Shader kind of a grid animation (`GridAnim::kind`); 0 means static.
const KIND_WAVE: u32 = 1;
const KIND_SHIMMER: u32 = 2;
const KIND_CYCLE: u32 = 3;
const KIND_FLOW: u32 = 4;

/// Most animated terrain types the grid shader can tell apart.
pub const MAX_GRID_ANIMS: usize = crate::frontend::GRID_ANIMS;

/// Most frames a grid `cycle` may have (two 16-bit atlas slots per `u32`).
pub const MAX_CYCLE_FRAMES: usize = 8;

/// Cycles the wave phase advances per cell along x and y, so crests travel across a pool.
const WAVE_TRAVEL: Vec2 = Vec2::new(0.13, 0.06);

/// How far (in cycles) a cell's wave phase may stray from the travelling front.
const WAVE_JITTER: f32 = 0.15;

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

/// Quantizes a phase to the byte stored in the cell's animation bytes.
pub fn phase_byte(phase: f32) -> u8 {
    ((phase.rem_euclid(1.0) * 256.0) as u32).min(255) as u8
}

/// A free glyph's motion, which the free-glyph shader evaluates from the frame's visual time
/// (`frontend::CURVE_WAVE`, `frontend::CURVE_PULSE`; `anim.wgsl`): the glyph's instance carries
/// it unchanged while the glyph only animates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    /// `wave_offset`: a bob with a sideways sway, `amount` cell widths, `speed` a second.
    Wave { speed: f32, amount: f32, phase: f32 },
    /// `pulse_scale`: a heartbeat of `amount` at `bpm` beats a minute.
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
        (content, anims): (&Content, &Anims),
        slot: impl Fn(char) -> u16,
        enabled: bool,
        palette: Palette,
    ) -> Self {
        let mut table = Self::default();
        let mut next = 0;
        for (id, def) in (0..).map(TerrainId).zip(content.terrain_defs()) {
            let anim = anims.terrain(id).filter(|_| enabled);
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
        table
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
    let l = super::particles::linear(c);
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
    use crate::test_support::LOOKS;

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

    #[test]
    fn hash_is_stable_and_neighbors_differ() {
        assert_eq!(cell_hash(Pos::new(3, 7)), cell_hash(Pos::new(3, 7)));
        let h = cell_hash(Pos::new(10, 10));
        for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1)] {
            assert_ne!(h, cell_hash(Pos::new(10 + dx, 10 + dy)));
        }
        assert_ne!(cell_hash(Pos::new(1, 2)), cell_hash(Pos::new(2, 1)));
    }

    /// A cell's phase is its hash's top 24 bits over 2²⁴: in `[0, 1)`, as even as the hash.
    #[test]
    fn a_cells_phase_is_its_hashs_top_24_bits_over_two_to_the_24() {
        assert_eq!(hash_phase(0), 0.0);
        assert_eq!(hash_phase(0x8000_0000), 0.5);
        assert_eq!(hash_phase(u32::MAX), 16_777_215.0 / 16_777_216.0);
        let p = Pos::new(3, -7);
        assert_eq!(cell_phase(p), hash_phase(cell_hash(p)));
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
    fn phase_bytes_round_trip() {
        assert_eq!(phase_byte(0.0), 0);
        assert_eq!(phase_byte(0.5), 128);
        assert_eq!(phase_byte(0.999_999), 255);
        assert_eq!(phase_byte(1.25), 64);
        assert_eq!(phase_byte(-0.25), 192);
    }

    #[test]
    fn only_a_wave_and_a_pulse_are_curves() {
        let wave = GlyphAnim::Wave {
            speed: 1.0,
            amount: 0.2,
            glint: 0.0,
        };
        assert!(Curve::of(&wave, 0.0).is_some());
        let flow = GlyphAnim::Flow {
            speed: 1.0,
            glint: 0.0,
        };
        assert_eq!(Curve::of(&flow, 0.0), None);
        let shimmer = GlyphAnim::Shimmer {
            color: Rgb::WHITE,
            speed: 1.0,
        };
        assert_eq!(Curve::of(&shimmer, 0.0), None);
        let pulse = GlyphAnim::Pulse {
            bpm: 60.0,
            amount: 0.5,
        };
        assert!(Curve::of(&pulse, 0.0).is_some());
    }

    #[test]
    fn table_assigns_grid_entries_and_free_pulses() {
        let content = crate::test_support::CONTENT.clone();
        let water = content.terrain_id("water").expect("water exists");
        let altar = content.terrain_id("altar").expect("altar exists");
        let floor = content.terrain_id("floor").expect("floor exists");
        let table = AnimTable::new((&content, &LOOKS.anims), |_| 7, true, Palette::Default);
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

        let reduced = AnimTable::new((&content, &LOOKS.anims), |_| 7, false, Palette::Default);
        assert_eq!(reduced.terrain(water), None);
        assert_eq!(reduced.terrain(altar), None);
    }

    #[test]
    fn running_water_cells_carry_their_flow() {
        let content = crate::test_support::CONTENT.clone();
        let running = content.terrain_id("running_water").expect("running water");
        let water = content.terrain_id("water").expect("still water");
        let table = AnimTable::new((&content, &LOOKS.anims), |_| 7, true, Palette::Default);
        assert!(matches!(
            table.terrain(running),
            Some(TerrainAnim::Grid { flows: true, .. })
        ));
        let south = Flow::new(ascmearc_simulation::Dir::S, 100);
        let cell = table.cell(running, Pos::new(4, 2), Some(south));
        assert_eq!(table.gpu[usize::from(cell.entry) - 1].kind, KIND_FLOW);
        assert_eq!(cell.flow, flow_byte(south));
        // Without a flow the water lies still; still water never carries one.
        assert_eq!(table.cell(running, Pos::new(4, 2), None).flow, 0);
        assert_eq!(table.cell(water, Pos::new(4, 2), Some(south)).flow, 0);
        // Reduced effects: nothing animates, so no flow either.
        let reduced = AnimTable::new((&content, &LOOKS.anims), |_| 7, false, Palette::Default);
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
