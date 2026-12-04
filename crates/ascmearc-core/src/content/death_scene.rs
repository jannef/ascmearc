//! The death scene (`[death]` in `assets/data/title.toml`, whose header has every field; #2391):
//! behind the death screen, the world where the run ended drains of colour, turns to an old
//! map drawn on parchment, and burns away from its edges into the title's night. Drawn by the
//! client (`crates/ascmearc/src/ui/death_scene.rs`, docs/dev/rendering.md "The death scene").
//! Presentation only, as the rest of the file.
//!
//! Times are seconds after the death screen opened. Load-time checks: the particle kind exists
//! and is a continuous one, the glyphs are glyphs, and every number is in its range (the ranges
//! are here, in [`check`]).

use super::title::Check;
use super::{Content, ContentError, ParticleKindId};
use crate::color::Rgb;
use serde::Deserialize;

/// The death scene.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathScene {
    /// How long the world is shown as it was before it stands still.
    pub settle: f32,
    /// [from, to]: its colour drains away.
    pub drain: [f32; 2],
    /// [from, to]: it turns to ink on parchment.
    pub paper: [f32; 2],
    /// [from, to]: the night comes up where there is no paper.
    pub night: [f32; 2],
    /// When the first cell catches fire.
    pub burn: f32,
    /// The window as a sheet of paper this wide, in cm.
    pub sheet_width: f32,
    /// How fast the flame front spreads, in cm a second.
    pub spread: f32,
    /// The seconds the burn may take at most: the fronts are sped up to end within it.
    pub burn_most: f32,
    /// The moment shown, still, with the `motion` effect off.
    pub still: f32,
    pub ink: Rgb,
    pub parchment: Rgb,
    /// The browned edges of the sheet and its blotches.
    pub stain: Rgb,
    /// How far in from the sheet's edge it browns, in cells.
    pub stain_reach: f32,
    /// How much the parchment is mottled.
    pub grain: f32,
    /// How much of a glyph's own colour its ink keeps.
    pub hue: f32,
    /// The ink of the dimmest glyph, a share of the darkest.
    pub faint: f32,
    /// How unevenly the cells turn to paper, a share of `paper`'s length.
    pub patchy: f32,
    /// How much darker the sheet's very edge is than its browning.
    pub edge_dark: f32,
    /// How much the parchment's tone wanders from warm to cool.
    pub warmth: f32,
    /// The paper's fibres: the share of the dabs that are one, and their glyphs.
    pub fibre: f32,
    pub fibre_glyphs: String,
    /// Foxing: how much of the paper is spotted, and the spots' glyphs.
    pub foxing: f32,
    pub fox_glyphs: String,
    /// How many folds cross the sheet, their creases' glyphs (an across fold's, then a down
    /// fold's), and how dark their creases are.
    pub creases: u32,
    pub crease_glyphs: String,
    pub crease: f32,
    /// How unevenly the ink lies, and how much of it bleeds into the paper about a glyph.
    pub ink_vary: f32,
    pub bleed: f32,
    /// The band of charring ahead of the flames, in cm.
    pub scorch: f32,
    /// What the paper chars through ahead of the flames: brown to scorched black.
    pub scorched: Vec<Rgb>,
    /// The flame rim behind the front, in cm.
    pub flame_band: f32,
    /// How ragged the front is, in cm; `fray`: how ragged within a cell, in cm.
    pub ragged: f32,
    pub fray: f32,
    /// The dabs of the charring, light to heavy.
    pub scorch_glyphs: String,
    /// How large the pieces are that the ash crumbles away in, in cm.
    pub pieces: f32,
    /// How many more fires are lit on the window's edge, how many seconds after the first,
    /// and how far from the death at least (a share of the farthest distance).
    pub edge_fires: u32,
    pub edge_fire: f32,
    pub edge_far: f32,
    /// How many times a second a flame changes its glyph.
    pub flicker: f32,
    pub char: Rgb,
    /// The char behind the flame rim, in cm; its dabs' glyphs; the share of them still
    /// smouldering.
    pub char_band: f32,
    pub char_glyphs: String,
    pub smoulder: f32,
    /// A burning cell's glyph, hot to cooling.
    pub flame: Vec<Rgb>,
    pub flame_glyphs: String,
    /// How many flames' dabs to a dab of the paper (1 to 4, on average): past 1, dabs that
    /// show only as flames, between the others (#2606).
    pub flame_dabs: f32,
    /// A burning cell's glow (1: the most a cell glows).
    pub glow: f32,
    /// The light a burning cell throws on the paper about it.
    pub heat: Rgb,
    /// The particle kind that rises from a burning cell.
    #[serde(rename = "embers")]
    pub embers_name: String,
    #[serde(skip)]
    pub embers: ParticleKindId,
    /// The share of the burning cells embers rise from.
    pub embers_share: f32,
    /// Seconds a burnt cell lies as ash, its glyphs, and their colour.
    pub ash: f32,
    pub ash_glyphs: String,
    pub ash_color: Rgb,
    /// The share of the dabs that lie as ash.
    pub ash_dabs: f32,
    /// The particle kind that lifts off the ash.
    #[serde(rename = "ash_flakes")]
    pub ash_flakes_name: String,
    #[serde(skip)]
    pub ash_flakes: ParticleKindId,
    /// The share of the ash cells flakes lift off.
    pub ash_share: f32,
}

/// Every number in its range, and the particle kind as it must be.
pub(super) fn check(
    c: &Check,
    death: &mut DeathScene,
    content: &Content,
) -> Result<(), ContentError> {
    c.within("death.settle", death.settle, 0.0, 10.0)?;
    c.range("death.drain", death.drain, 0.0, 120.0)?;
    c.range("death.paper", death.paper, 0.0, 120.0)?;
    c.range("death.night", death.night, 0.0, 120.0)?;
    c.within("death.burn", death.burn, 0.0, 60.0)?;
    c.within("death.sheet_width", death.sheet_width, 1.0, 200.0)?;
    c.within("death.spread", death.spread, 0.1, 20.0)?;
    c.within("death.burn_most", death.burn_most, 10.0, 300.0)?;
    c.within("death.still", death.still, 0.0, 120.0)?;
    c.within("death.stain_reach", death.stain_reach, 0.0, 64.0)?;
    c.within("death.grain", death.grain, 0.0, 1.0)?;
    c.within("death.hue", death.hue, 0.0, 1.0)?;
    c.within("death.faint", death.faint, 0.0, 1.0)?;
    c.within("death.patchy", death.patchy, 0.0, 1.0)?;
    c.within("death.edge_dark", death.edge_dark, 0.0, 1.0)?;
    c.within("death.warmth", death.warmth, 0.0, 1.0)?;
    c.within("death.fibre", death.fibre, 0.0, 1.0)?;
    c.glyphs("death.fibre_glyphs", &death.fibre_glyphs, 16)?;
    c.within("death.foxing", death.foxing, 0.0, 1.0)?;
    c.glyphs("death.fox_glyphs", &death.fox_glyphs, 16)?;
    c.within("death.creases", death.creases as f32, 0.0, 4.0)?;
    c.glyphs("death.crease_glyphs", &death.crease_glyphs, 2)?;
    c.within("death.crease", death.crease, 0.0, 1.0)?;
    c.within("death.ink_vary", death.ink_vary, 0.0, 1.0)?;
    c.within("death.bleed", death.bleed, 0.0, 1.0)?;
    c.within("death.scorch", death.scorch, 0.0, 10.0)?;
    c.colors("death.scorched", &death.scorched, 4)?;
    c.within("death.flame_band", death.flame_band, 0.05, 5.0)?;
    c.within("death.ragged", death.ragged, 0.0, 20.0)?;
    c.within("death.fray", death.fray, 0.0, 5.0)?;
    c.glyphs("death.scorch_glyphs", &death.scorch_glyphs, 16)?;
    c.within("death.pieces", death.pieces, 0.01, 5.0)?;
    c.within("death.edge_fires", death.edge_fires as f32, 0.0, 4.0)?;
    c.within("death.edge_fire", death.edge_fire, 0.0, 60.0)?;
    c.within("death.edge_far", death.edge_far, 0.0, 1.0)?;
    c.within("death.flicker", death.flicker, 0.0, 30.0)?;
    c.within("death.char_band", death.char_band, 0.0, 5.0)?;
    c.glyphs("death.char_glyphs", &death.char_glyphs, 16)?;
    c.within("death.smoulder", death.smoulder, 0.0, 1.0)?;
    c.colors("death.flame", &death.flame, 4)?;
    c.glyphs("death.flame_glyphs", &death.flame_glyphs, 16)?;
    c.within("death.flame_dabs", death.flame_dabs, 1.0, 4.0)?;
    c.within("death.glow", death.glow, 0.0, 1.0)?;
    c.within("death.embers_share", death.embers_share, 0.0, 1.0)?;
    death.embers = c.kind(content, &death.embers_name)?;
    c.within("death.ash", death.ash, 0.0, 10.0)?;
    c.glyphs("death.ash_glyphs", &death.ash_glyphs, 16)?;
    c.within("death.ash_share", death.ash_share, 0.0, 1.0)?;
    c.within("death.ash_dabs", death.ash_dabs, 0.0, 1.0)?;
    death.ash_flakes = c.kind(content, &death.ash_flakes_name)?;
    Ok(())
}
