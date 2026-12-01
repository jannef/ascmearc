//! The pitched waves, band-limited (docs/design/audio.md §4.2).
//!
//! A naive saw or pulse has steps, and a step holds every frequency: those above half the rate
//! fold back as tones that were never written. Each wave here is the naive one plus a
//! two-sample polynomial correction at each step (PolyBLEP: Välimäki and Huovilainen,
//! "Antialiasing Oscillators in Subtractive Synthesis", IEEE Signal Processing Magazine 24(2),
//! 2007), or at each corner for the triangle (PolyBLAMP, the same residual one integral up:
//! Esqueda, Välimäki, and Bilbao, "Rounding Corners with BLAMP", DAFx-16, 2016).
//!
//! Each is a pure function of the phase (a share of the cycle, 0 to 1) and of `step`, the phase
//! one sample advances by (`freq / rate`, under one half). All start at zero, rising, but the
//! pulse, whose first edge is its start.

use std::f64::consts::{FRAC_1_SQRT_2, TAU};

/// A triangle's or a saw's peak for the RMS of a full-scale sine: `sqrt(3 / 2)`.
const SINE_RMS_PEAK: f64 = 1.224_744_871_391_589;

/// A step of the phase above which a pitched wave starts to fade, and at which it is silent: a
/// pitch nearing half the rate. Not a clamp of the data: with the vocabulary's 16 kHz and a
/// 44.1 kHz device it is never reached.
const FADE_FROM: f64 = 0.40;
const FADE_TO: f64 = 0.45;

/// The gain of a pitched wave whose phase advances `step` a sample: 1 up to 0.40 of the rate,
/// a straight fall to 0 at 0.45, silent above.
pub(crate) fn fade(step: f64) -> f64 {
    ((FADE_TO - step) / (FADE_TO - FADE_FROM)).clamp(0.0, 1.0)
}

/// The fractional part of a phase that is at most one cycle out.
fn wrap(phase: f64) -> f64 {
    if phase >= 1.0 {
        phase - 1.0
    } else if phase < 0.0 {
        phase + 1.0
    } else {
        phase
    }
}

/// The PolyBLEP residual of a step up by 2 at phase 0: what is added to the naive wave on the
/// sample before the step (`phase` within `step` of 1) and the sample after (within `step` of
/// 0), so the two samples sit where a band-limited step would put them.
fn blep(phase: f64, step: f64) -> f64 {
    if phase < step {
        let x = phase / step;
        x + x - x * x - 1.0
    } else if phase > 1.0 - step {
        let x = (phase - 1.0) / step;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// The PolyBLAMP residual of a corner at phase 0 where the slope rises by one a sample: the
/// integral of the step's residual, `(1 − |x|)³ / 6` over the two samples around the corner.
fn blamp(phase: f64, step: f64) -> f64 {
    let x = if phase < step {
        1.0 - phase / step
    } else if phase > 1.0 - step {
        1.0 + (phase - 1.0) / step
    } else {
        return 0.0;
    };
    x * x * x / 6.0
}

pub(crate) fn sine(phase: f64) -> f64 {
    libm::sin(TAU * phase)
}

/// A rising sawtooth with a sine's RMS. Its fall is half a cycle in, so it starts at zero.
pub(crate) fn saw(phase: f64, step: f64) -> f64 {
    let phase = wrap(phase + 0.5);
    SINE_RMS_PEAK * (2.0 * phase - 1.0 - blep(phase, step))
}

/// A pulse high for the share `duty` of its cycle, its mean (`2 duty − 1`) taken off, at the
/// height that gives a square a sine's RMS. Two corrections a cycle, one at each edge.
pub(crate) fn pulse(phase: f64, step: f64, duty: f64) -> f64 {
    let naive = if phase < duty { 1.0 } else { -1.0 };
    let edges = blep(phase, step) - blep(wrap(phase - duty), step);
    FRAC_1_SQRT_2 * (naive + edges - (2.0 * duty - 1.0))
}

/// A triangle with a sine's RMS: up to its peak a quarter of a cycle in, down to its trough at
/// three quarters. The slope turns by 8 a cycle at each, which is `8 step` a sample.
pub(crate) fn triangle(phase: f64, step: f64) -> f64 {
    let naive = if phase < 0.25 {
        4.0 * phase
    } else if phase < 0.75 {
        2.0 - 4.0 * phase
    } else {
        4.0 * phase - 4.0
    };
    let corners = blamp(wrap(phase - 0.75), step) - blamp(wrap(phase - 0.25), step);
    SINE_RMS_PEAK * (naive + 8.0 * step * corners)
}
