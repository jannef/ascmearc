//! The brass and woodwind fields' checks (docs/design/synth-orchestra/brass-winds.md):
//! `bright`, `scoop`, `breath`, and `formants`, against their ranges in `check::range`.
//! `check.rs` calls `check` for every layer, as it reads the layer (a slot's numbers, or the
//! written ones), and adds `scoop_reach` to the pitch's extremes.

use crate::check::range::{BREATH_LEVEL, BRIGHT, FORMANT_GAIN, ONSET_LEVEL, Q, SCOOP, SCOOP_OVER};
use crate::check::{Fault, Problem, Range, in_range};
use crate::sound::Layer;

/// Hz: a breath's `centre` and a formant's `freq`, the filters' corners.
const CORNER: Range = crate::check::range::CORNER;

/// The four fields of one layer.
pub(crate) fn check(layer: &Layer) -> Result<(), Fault> {
    let needs = |field, needs| Err((field, Problem::Needs { needs }));
    if let Some(bright) = layer.bright {
        if layer.lowpass.is_none() {
            return needs("bright", "`lowpass`");
        }
        in_range("bright", bright, BRIGHT)?;
    }
    if let Some(scoop) = &layer.scoop {
        if !layer.wave.pitched() {
            return needs("scoop", "a pitched wave");
        }
        in_range("scoop.semitones", scoop.semitones, SCOOP)?;
        in_range("scoop.over", scoop.over, SCOOP_OVER)?;
    }
    if let Some(breath) = &layer.breath {
        if !layer.wave.pitched() {
            return needs("breath", "a pitched wave");
        }
        in_range("breath.level", breath.level, BREATH_LEVEL)?;
        in_range("breath.centre", breath.centre, CORNER)?;
        if let Some(q) = breath.q {
            in_range("breath.q", q, Q)?;
        }
        if let Some(onset) = &breath.onset {
            in_range("breath.onset.level", onset.level, ONSET_LEVEL)?;
            in_range("breath.onset.fall", onset.fall, SCOOP_OVER)?;
        }
    }
    for formant in layer.formants.iter().flatten() {
        in_range("formants.freq", formant.freq, CORNER)?;
        in_range("formants.gain", formant.gain, FORMANT_GAIN)?;
        in_range("formants.q", formant.q, Q)?;
    }
    Ok(())
}

/// Semitones the scoop takes the pitch below and above the note: `(lowest, highest)`, each
/// 0 without one.
pub(crate) fn scoop_reach(layer: &Layer) -> (f64, f64) {
    layer.scoop.map_or((0.0, 0.0), |scoop| {
        (scoop.semitones.min(0.0), scoop.semitones.max(0.0))
    })
}
