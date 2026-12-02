//! The brass and woodwind fields' ranges and checks (docs/design/synth-orchestra/brass-winds.md):
//! `bright`, `scoop`, `breath`, and `formants`. `check.rs` calls [`check`] for every layer,
//! as it reads the layer (a slot's numbers, or the written ones), and adds [`scoop_reach`] to
//! the pitch's extremes.

use crate::check::{Fault, Problem, Range, in_range};
use crate::sound::Layer;

/// The fields' ranges.
pub mod range {
    use crate::check::Range;

    /// Octaves a decibel: `bright`. At 0.5 a note 25 dB down (`pppp`) is 12.5 octaves darker,
    /// which the corner's range stops at 20 Hz.
    pub const BRIGHT: Range = Range::new(0.0, 0.5);
    /// Semitones: `scoop.semitones`.
    pub const SCOOP: Range = Range::new(-12.0, 12.0);
    /// Seconds: `scoop.over` and `breath.onset.fall`. The least is the least attack.
    pub const SCOOP_OVER: Range = Range::new(0.0005, 1.0);
    /// dB: `breath.level`, against the tone's full scale.
    pub const BREATH_LEVEL: Range = Range::new(-60.0, 0.0);
    /// dB: `breath.onset.level`. A burst may stand above the tone.
    pub const ONSET_LEVEL: Range = Range::new(-60.0, 12.0);
    /// A Q: `breath.q` and a formant's `q`.
    pub const Q: Range = Range::new(0.5, 16.0);
    /// dB: a formant's `gain`, a peak above 0 and a dip below.
    pub const FORMANT_GAIN: Range = Range::new(-24.0, 24.0);
}

/// Hz: a breath's `centre` and a formant's `freq`, the filters' corners.
const CORNER: Range = crate::check::range::CORNER;

/// The four fields of one layer.
pub(crate) fn check(layer: &Layer) -> Result<(), Fault> {
    let needs = |field, needs| Err((field, Problem::Needs { needs }));
    if let Some(bright) = layer.bright {
        if layer.lowpass.is_none() {
            return needs("bright", "`lowpass`");
        }
        in_range("bright", bright, range::BRIGHT)?;
    }
    if let Some(scoop) = &layer.scoop {
        if !layer.wave.pitched() {
            return needs("scoop", "a pitched wave");
        }
        in_range("scoop.semitones", scoop.semitones, range::SCOOP)?;
        in_range("scoop.over", scoop.over, range::SCOOP_OVER)?;
    }
    if let Some(breath) = &layer.breath {
        if !layer.wave.pitched() {
            return needs("breath", "a pitched wave");
        }
        in_range("breath.level", breath.level, range::BREATH_LEVEL)?;
        in_range("breath.centre", breath.centre, CORNER)?;
        if let Some(q) = breath.q {
            in_range("breath.q", q, range::Q)?;
        }
        if let Some(onset) = &breath.onset {
            in_range("breath.onset.level", onset.level, range::ONSET_LEVEL)?;
            in_range("breath.onset.fall", onset.fall, range::SCOOP_OVER)?;
        }
    }
    for formant in layer.formants.iter().flatten() {
        in_range("formants.freq", formant.freq, CORNER)?;
        in_range("formants.gain", formant.gain, range::FORMANT_GAIN)?;
        in_range("formants.q", formant.q, range::Q)?;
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
