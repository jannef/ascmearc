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
    /// [from, to]: the first cell catches fire, and the last is gone.
    pub burn: [f32; 2],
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
    /// Seconds a cell browns before it catches.
    pub scorch: f32,
    /// Seconds a cell burns before it is gone.
    pub burning: f32,
    /// The noise's share in where the fire runs.
    pub ragged: f32,
    /// How many fires start inside the sheet.
    pub holes: u32,
    pub char: Rgb,
    /// A burning cell's glyph, hot to cooling.
    pub flame: Vec<Rgb>,
    pub flame_glyphs: String,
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
    c.range("death.burn", death.burn, 0.0, 120.0)?;
    c.within("death.still", death.still, 0.0, 120.0)?;
    c.within("death.stain_reach", death.stain_reach, 0.0, 64.0)?;
    c.within("death.grain", death.grain, 0.0, 1.0)?;
    c.within("death.hue", death.hue, 0.0, 1.0)?;
    c.within("death.faint", death.faint, 0.0, 1.0)?;
    c.within("death.patchy", death.patchy, 0.0, 1.0)?;
    c.within("death.scorch", death.scorch, 0.0, 10.0)?;
    c.within("death.burning", death.burning, 0.05, 10.0)?;
    c.within("death.ragged", death.ragged, 0.0, 1.0)?;
    c.within("death.holes", death.holes as f32, 0.0, 16.0)?;
    c.colors("death.flame", &death.flame, 4)?;
    c.glyphs("death.flame_glyphs", &death.flame_glyphs, 16)?;
    c.within("death.glow", death.glow, 0.0, 1.0)?;
    c.within("death.embers_share", death.embers_share, 0.0, 1.0)?;
    death.embers = c.kind(content, &death.embers_name)?;
    Ok(())
}
