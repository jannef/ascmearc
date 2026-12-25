//! The pitched waves, band-limited.
//!
//! A naive saw or pulse has steps, and a step holds every frequency: those above half the rate
//! fold back as tones that were never written. Each wave here is the naive one plus a
//! two-sample polynomial correction at each step (PolyBLEP: Välimäki and Huovilainen,
//! "Antialiasing Oscillators in Subtractive Synthesis", IEEE Signal Processing Magazine 24(2),
//! 2007), or at each corner for the triangle (PolyBLAMP, the same residual one integral up:
//! Esqueda, Välimäki, and Bilbao, "Rounding Corners with BLAMP", DAFx-16, 2016).
//!
//! Each is a pure function of the phase (a share of the cycle, 0 to 1) and of `width`, the
//! share of the cycle each correction reaches either side of its step: `reach` samples of the
//! phase's `step` (`freq / rate`, under one half). All start at zero, rising, but the pulse,
//! whose first edge is its start.
//!
//! **The correction spans a fixed time, not a sample**: one sample of a 48 kHz device,
//! [`SMOOTHING_RATE`], either side of a step, on every device that fast or faster, so a step is
//! smoothed by the same triangle at every such rate and a stepped wave is the same wave, sampled
//! more or less finely. A slower device keeps one sample, the least the correction band-limits
//! with; and no correction reaches past half a cycle, so a high pitch on a fast device is smoothed
//! as at that limit.

use core::f64::consts::FRAC_1_SQRT_2;

/// The rate whose one sample a step's correction and the drive's mean (`rough.rs`) span, at every
/// rate: the rate sounds are judged at.
pub(crate) const SMOOTHING_RATE: f64 = 48000.0;

/// How many samples a step's correction reaches either side of it on a device at `rate`, for
/// a wave whose phase advances `step` a sample: one sample at [`SMOOTHING_RATE`] in time, at
/// least one, and at most half a cycle.
pub(crate) fn reach(step: f64, rate: f64) -> f64 {
    (rate / SMOOTHING_RATE).min(0.5 / step).max(1.0)
}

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
/// samples before the step (`phase` within `width` of 1) and after it (within `width` of 0),
/// so they sit where a step smoothed by a triangle `width` either side would put them.
fn blep(phase: f64, width: f64) -> f64 {
    if phase < width {
        let x = phase / width;
        x + x - x * x - 1.0
    } else if phase > 1.0 - width {
        let x = (phase - 1.0) / width;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// The PolyBLAMP residual of a corner at phase 0 where the slope rises by one over `width`: the
/// integral of the step's residual, `(1 − |x|)³ / 6` either side of the corner.
fn blamp(phase: f64, width: f64) -> f64 {
    let x = if phase < width {
        1.0 - phase / width
    } else if phase > 1.0 - width {
        1.0 + (phase - 1.0) / width
    } else {
        return 0.0;
    };
    x * x * x / 6.0
}

/// The steps of [`QUARTER`] in a quarter turn.
const STEPS: usize = 1024;

/// `sin` from 0 to a quarter turn at [`STEPS`] equal steps and the end: `libm::sin`'s bits, made
/// by `build.rs`.
const QUARTER: [f64; STEPS + 1] = include!(concat!(env!("OUT_DIR"), "/quarter.rs"));

/// The synthesiser's one sine, of a phase in turns of any size: `sin(2π turns)`. The turns times
/// the table's steps a cycle is exact (a power of two), so a large phase (a vibrato hours in)
/// loses nothing but the bits its turns had, and its whole steps wrap. The quarter-wave table is
/// read straight in the first and third quarters and backwards in the second and fourth, negated
/// in the second half, and a straight line between its two nearest points: off `libm::sin` by at
/// most 2.9e-7 (−131 dB), and the same bits everywhere, as the table is and the rest is `+ − ×`.
pub(crate) fn sine(turns: f64) -> f64 {
    let at = turns * (4 * STEPS) as f64;
    // The floor: a conversion cuts toward zero.
    let mut whole = at as i64;
    if whole as f64 > at {
        whole -= 1;
    }
    let fraction = at - whole as f64;
    // The steps into the cycle: the low bits, which wrap a negative phase too.
    let step = whole as usize & (4 * STEPS - 1);
    let (quarter, step) = (step / STEPS, step % STEPS);
    let (a, b) = if quarter % 2 == 0 {
        (QUARTER[step], QUARTER[step + 1])
    } else {
        (QUARTER[STEPS - step], QUARTER[STEPS - 1 - step])
    };
    let value = a + fraction * (b - a);
    if quarter < 2 { value } else { -value }
}

/// A rising sawtooth with a sine's RMS. Its fall is half a cycle in, so it starts at zero.
pub(crate) fn saw(phase: f64, width: f64) -> f64 {
    let phase = wrap(phase + 0.5);
    SINE_RMS_PEAK * (2.0 * phase - 1.0 - blep(phase, width))
}

/// A pulse high for the share `duty` of its cycle, its mean (`2 duty − 1`) taken off, at the
/// height that gives a square a sine's RMS. Two corrections a cycle, one at each edge.
pub(crate) fn pulse(phase: f64, width: f64, duty: f64) -> f64 {
    let naive = if phase < duty { 1.0 } else { -1.0 };
    let edges = blep(phase, width) - blep(wrap(phase - duty), width);
    FRAC_1_SQRT_2 * (naive + edges - (2.0 * duty - 1.0))
}

/// The glottal pulse as the lips radiate it, the derivative of the air's flow (KLGLOTT88: Klatt and
/// Klatt, "Analysis, synthesis, and perception of voice quality variations", JASA 87(2), 1990):
/// `x (2 - 3x)` over the share `open` of the cycle the glottis is open, then shut at once, a step
/// up of 1, and still. Its mean is zero and its partials fall 6 dB an octave. At one height at
/// every `open`, which gives an `open` of 0.6 a sine's RMS. `round` adds that much of `x² (1 - x)²`
/// to the flow, which moves its top sooner and leaves its ends as they are.
pub(crate) fn glottal(phase: f64, width: f64, (open, round): (f64, f64)) -> f64 {
    let x = phase / open;
    let flow = if x < 1.0 {
        x * (2.0 - 3.0 * x) + round * (2.0 * x * (1.0 - x) * (1.0 - 2.0 * x))
    } else {
        0.0
    };
    2.5 * (flow + 0.5 * blep(wrap(phase - open), width))
}

/// A triangle with a sine's RMS: up to its peak a quarter of a cycle in, down to its trough at
/// three quarters. The slope turns by 8 a cycle at each: `8 width` over the correction's width.
pub(crate) fn triangle(phase: f64, width: f64) -> f64 {
    let naive = if phase < 0.25 {
        4.0 * phase
    } else if phase < 0.75 {
        2.0 - 4.0 * phase
    } else {
        4.0 * phase - 4.0
    };
    let corners = blamp(wrap(phase - 0.75), width) - blamp(wrap(phase - 0.25), width);
    SINE_RMS_PEAK * (naive + 8.0 * width * corners)
}
