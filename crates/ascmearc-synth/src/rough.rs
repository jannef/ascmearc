//! Rough on purpose (docs/design/audio.md §4.5): the stages after a layer's filter, each asked
//! for by a field. The clean signal is made first, so the only dirt in a rendering is the dirt
//! a sound asked for.
//!
//! - [`Crush`] (`crush_rate`): the layer's value is taken at each tick of a clock and held.
//!   Deliberately naive: the fold-over of an old sound chip is the sound.
//! - [`bits`] (`crush_bits`): rounding to a few bits. Zero is a level, so silence stays silence.
//! - [`Drive`] (`drive`): a soft curve, made so that less of what it adds folds back than a
//!   curve applied sample by sample folds: 6 to 15 dB less, not none.
//!
//! **The drive's curve** is a cubic soft clip: `u − 4u³/27` up to `|u| = 3/2`, and ±1 beyond.
//! Its slope is one at zero (so `drive` is the gain a quiet signal gets, as with a `tanh`), it
//! flattens smoothly (its slope is zero where it meets ±1), and it never passes ±1. It is a
//! polynomial because its antiderivative is then a polynomial too, which is what the next
//! paragraph needs, and no transcendental function has to be the same on every platform.
//!
//! **Antiderivative anti-aliasing** (Parker, Zavalishin, and Le Bivic, "Reducing the Aliasing of
//! Nonlinear Waveshaping Using Continuous-Time Convolution", DAFx-16, 2016; first order). A
//! curve applied sample by sample makes harmonics above half the rate, which fold back. Instead
//! the input is taken as a straight line between two samples, the curve is applied to the line,
//! and the sample is that curve's mean over the line: `(F(u₁) − F(u₀)) / (u₁ − u₀)`, with `F`
//! the curve's antiderivative. Where the two samples are too close for that division, the
//! curve at their midpoint is the same thing to within 10⁻⁹.
//!
//! **What that does to the aliasing: it is reduced, not removed.** The mean is a low-pass
//! one sample wide over the curve as it runs along the line, so a harmonic at `F` is smaller
//! by `sinc(F / rate)` when it folds: by 4 dB just above half the rate, by 13 dB or more past
//! the rate, and gone at the rate itself. How much less folds back in all therefore depends on
//! where the harmonics fall. For a sine pushed 24 dB into the curve at 44.1 kHz, all that
//! folds back, in dB under the fundamental (`rough_tests.rs`):
//!
//! | Sine | The curve alone | The drive | Less by |
//! |---|---|---|---|
//! | 311 Hz | 56.0 | 61.6 | 5.6 |
//! | 1245 Hz | 23.5 | 30.1 | 6.6 |
//! | 3.1 kHz | 15.1 | 25.4 | 10.3 |
//! | 7 kHz | 10.6 | 25.1 | 14.5 |
//! | 9 kHz | 7.0 | 15.8 | 8.8 |
//!
//! Six to fifteen decibels: a hard-driven high note still folds audibly.
//!
//! **Its price: a driven layer's top, which follows the rate.** Where the curve is straight
//! (a quiet signal), that mean is the mean of the two samples: the layer is delayed by half a
//! sample and loses its top by `cos(π f / rate)`. Every driven layer pays it, however lightly
//! driven: at the least `drive`, 1 dB, a layer is mostly this high cut. In dB down (tested):
//!
//! | Device | 7 kHz | 12 kHz | 14 kHz | 20 kHz |
//! |---|---|---|---|---|
//! | 44.1 kHz | 1.13 | 3.66 | 5.31 | 16.74 |
//! | 48 kHz | 0.95 | 3.01 | 4.31 | 11.74 |
//! | 96 kHz | 0.23 | 0.69 | 0.95 | 2.01 |
//! | 192 kHz | 0.06 | 0.17 | 0.23 | 0.47 |
//!
//! The loss is a matter of the rate, not of the frequency: a device twice as fast has the
//! same loss an octave up (1 dB at 7 kHz on a 48 kHz device and at 14 kHz on a 96 kHz one).
//! So a driven layer is thicker and duller, which is what a drive is asked for, but how much
//! duller is not the same at every rate. What that comes to depends on what the layer has up
//! there. A layer driven after a low-pass (the design's two uses, §9.2) has nothing there to
//! lose. A full-band noise shows it most: driven, it keeps 1 to 2 dB more between 8 and
//! 16 kHz on a 96 kHz device than on a 48 kHz one, and reads 0.5 to 1.2 dB louder as its layer
//! makes it (`rate_tests.rs`).
//!
//! **Planned** (§4.5): this stage at twice the device's rate, the mean kept, designed
//! together with the band limit a full-band noise is given before it.

use crate::control::Sweep;
use crate::noise::TURN;

/// A layer's `crush_rate`: sample and hold at a clock that may move.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Crush {
    clock: Sweep,
    /// The clock's phase, as a share of 2³² of a tick.
    phase: u32,
    held: f64,
    /// Whether a tick fell since the last sample: this sample's value is taken.
    due: bool,
    started: bool,
}

impl Crush {
    pub(crate) fn new(clock: Sweep) -> Crush {
        Crush {
            clock,
            phase: 0,
            held: 0.0,
            due: true,
            started: false,
        }
    }

    /// The held value, `time` seconds into the layer, with `x` the layer's value now.
    pub(crate) fn tick(&mut self, x: f64, time: f64, rate: f64) -> f64 {
        if !self.started {
            // The clock ticks at the layer's start, and the layer's first sample falls a little
            // after it: the phase begins where it would be by then, so the ticks fall at the
            // same moments at every device rate.
            self.started = true;
            let turns = self.clock.at(0.0) * time;
            self.phase = ((turns - libm::floor(turns)) * TURN) as u32;
        }
        if self.due {
            self.held = x;
            self.due = false;
        }
        let step = self.clock.at(time) / rate;
        if step >= 1.0 {
            // A clock as fast as the device takes every sample: nothing is held.
            self.due = true;
        } else {
            let (phase, ticked) = self.phase.overflowing_add((step * TURN) as u32);
            self.phase = phase;
            self.due = ticked;
        }
        self.held
    }

    pub(crate) fn quiet(&self) -> bool {
        self.held == 0.0
    }
}

/// How many steps a `crush_bits` of `bits` has on each side of zero: `2^(bits − 1)`.
pub(crate) fn levels(bits: u32) -> f64 {
    f64::from(1_u32 << (bits - 1))
}

/// `x` rounded to a multiple of `1 / levels`, halves away from zero: zero is a level and the
/// two sides mirror each other, so a layer that has faded to silence is silent and the
/// rounding adds no DC.
pub(crate) fn bits(x: f64, levels: f64) -> f64 {
    libm::round(x * levels) / levels
}

/// Where the drive's curve meets ±1.
const KNEE: f64 = 1.5;

/// The drive's curve: `u − 4u³/27` up to the knee, ±1 beyond.
pub(crate) fn curve(u: f64) -> f64 {
    if u >= KNEE {
        1.0
    } else if u <= -KNEE {
        -1.0
    } else {
        u - 4.0 / 27.0 * u * u * u
    }
}

/// The curve's antiderivative: `u²/2 − u⁴/27` up to the knee, and `|u| − 9/16` beyond (the two
/// meet at the knee: `9/8 − 3/16 = 3/2 − 9/16`).
pub(crate) fn antiderivative(u: f64) -> f64 {
    let size = u.abs();
    if size >= KNEE {
        size - 0.5625
    } else {
        let square = u * u;
        0.5 * square - square * square / 27.0
    }
}

/// Two samples closer than this take the curve at their midpoint. The midpoint is off the mean
/// by at most `step² / 18` (the curve's second derivative is at most 4/3), and the division's
/// rounding error grows as `1 / step`: both are under 10⁻⁹ here.
const CLOSE: f64 = 1.0e-4;

/// A layer's `drive`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Drive {
    /// The drive as a linear gain.
    gain: f64,
    /// The last sample, after the gain, and the antiderivative there.
    before: f64,
    before_anti: f64,
}

impl Drive {
    pub(crate) fn new(decibels: f64) -> Drive {
        Drive {
            gain: libm::pow(10.0, decibels / 20.0),
            before: 0.0,
            before_anti: 0.0,
        }
    }

    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        let u = self.gain * x;
        let anti = antiderivative(u);
        let step = u - self.before;
        let out = if step.abs() < CLOSE {
            curve(0.5 * (u + self.before))
        } else {
            (anti - self.before_anti) / step
        };
        self.before = u;
        self.before_anti = anti;
        out
    }

    pub(crate) fn quiet(&self) -> bool {
        self.before == 0.0
    }
}
