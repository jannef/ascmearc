//! Rough on purpose (docs/design/audio.md §4.5): the stages after a layer's filter, each asked
//! for by a field. The clean signal is made first, so the only dirt in a rendering is the dirt
//! a sound asked for.
//!
//! - [`Crush`] (`crush_rate`): the layer's value is taken at each tick of a clock and held.
//!   Deliberately naive: the fold-over of an old sound chip is the sound.
//! - [`bits`] (`crush_bits`): rounding to a few bits. Zero is a level, so silence stays silence.
//! - [`Drive`] (`drive`): a soft curve, made so that less of what it adds folds back than a
//!   curve applied sample by sample folds: 5 to 13 dB less, not none.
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
//! the input is taken as a straight line between two moments, the curve is applied to the
//! line, and the sample is that curve's mean over the line: `(F(u₁) − F(u₀)) / (u₁ − u₀)`, with
//! `F` the curve's antiderivative. Where the two ends are too close for that division, the
//! curve at their midpoint is the same thing to within 10⁻⁹.
//!
//! **The line spans a fixed time, not a sample**: from the input as it was 1/48 000 s ago
//! (`osc::SMOOTHING_RATE`) to the input now. On a 48 kHz device that is the sample before, the
//! paper's stage exactly; on a 96 kHz one two samples back; between two samples (44.1 or
//! 88.2 kHz) it is read by the cubic through the four around it (Lagrange). So the stage's
//! output is one wave of time, drawn more or less finely: the same stage at every rate. (A
//! line one sample long, as the paper has it, made a driven layer brighter on a faster device:
//! the lightning's driven crack was 26 % brighter and 1 dB louder at 96 kHz than at 48 kHz.)
//!
//! **What that does to the aliasing: it is reduced, not removed.** The mean is a low-pass one
//! span wide over the curve as it runs along the line, so a harmonic at `F` is smaller by
//! `sinc(F / 48 000)` when it folds. How much less folds back in all therefore depends on
//! where the harmonics fall. For a sine pushed 24 dB into the curve at 44.1 kHz (where the span
//! is 0.92 of a sample), all that folds back, in dB under the fundamental (`rough_tests.rs`):
//!
//! | Sine | The curve alone | The drive | Less by |
//! |---|---|---|---|
//! | 311 Hz | 56.0 | 60.7 | 4.7 |
//! | 1245 Hz | 23.5 | 29.1 | 5.6 |
//! | 3.1 kHz | 15.1 | 23.9 | 8.8 |
//! | 7 kHz | 10.6 | 23.4 | 12.8 |
//! | 9 kHz | 7.0 | 14.7 | 7.7 |
//!
//! Five to thirteen decibels: a hard-driven high note still folds audibly.
//!
//! **Its price: a driven layer's top.** Where the curve is straight (a quiet signal), the
//! mean is the mean of the line's two ends: the layer is delayed by half the span and loses
//! its top by `cos(π f / 48 000)`. Every driven layer pays it, however lightly driven: at the
//! least `drive`, 1 dB, a layer is mostly this high cut. In dB down, on every device (tested:
//! to the digit where the span is whole samples, within 0.5 dB to 16 kHz where it is read
//! between two):
//!
//! | 7 kHz | 12 kHz | 14 kHz | 16 kHz | 20 kHz |
//! |---|---|---|---|---|
//! | 0.95 | 3.01 | 4.31 | 6.02 | 11.74 |
//!
//! So a driven layer is thicker and duller, which is what a drive is asked for, by the same
//! at every rate. A layer driven after a low-pass has nothing up there to lose; a driven
//! full-band noise shows it most.
//!
//! **Planned** (§4.5): this stage at twice the rate, the mean kept, for less loss at the top
//! and less folded back; designed together with the band limit a full-band noise is given
//! before it, when a bright driven layer needs it.

use crate::control::Sweep;
use crate::noise::TURN;
use crate::osc::SMOOTHING_RATE;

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
    /// The driven input's last samples, the newest at `head`.
    history: [f64; HISTORY],
    head: usize,
    reach: Reach,
}

/// The driven samples a drive keeps: the span is 16 samples at 768 000 Hz, and the cubic that
/// reads between two samples reaches two past it.
const HISTORY: usize = 20;

/// Where the span's far end falls among the samples before: on one of them, or between two,
/// read by the cubic through the four around it (Lagrange).
#[derive(Clone, Copy, Debug)]
enum Reach {
    /// So many samples back from the new one.
    Whole(usize),
    /// The four samples from `first` back (0: the new one), and their weights.
    Between { first: usize, weights: [f64; 4] },
}

impl Reach {
    /// The far end of a span of `span` samples.
    fn new(span: f64) -> Reach {
        let whole = libm::floor(span);
        if span == whole {
            return Reach::Whole(whole as usize);
        }
        // The four nodes around the span's end; under one sample, the four newest.
        let first = if whole < 1.0 { 0.0 } else { whole - 1.0 };
        let mut weights = [1.0; 4];
        for (i, weight) in weights.iter_mut().enumerate() {
            let node = first + i as f64;
            for j in 0..4 {
                if j != i {
                    let other = first + j as f64;
                    *weight *= (span - other) / (node - other);
                }
            }
        }
        Reach::Between {
            first: first as usize,
            weights,
        }
    }
}

impl Drive {
    pub(crate) fn new(decibels: f64, rate: f64) -> Drive {
        Drive {
            gain: libm::pow(10.0, decibels / 20.0),
            history: [0.0; HISTORY],
            head: 0,
            reach: Reach::new(rate / SMOOTHING_RATE),
        }
    }

    /// The driven input `back` samples before the new one (at least 1).
    fn back(&self, back: usize) -> f64 {
        self.history[(self.head + HISTORY + 1 - back) % HISTORY]
    }

    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        let u = self.gain * x;
        let before = match self.reach {
            Reach::Whole(back) => self.back(back),
            Reach::Between { first, weights } => {
                let mut sum = 0.0;
                for (i, weight) in weights.iter().enumerate() {
                    let back = first + i;
                    sum += weight * if back == 0 { u } else { self.back(back) };
                }
                sum
            }
        };
        let step = u - before;
        let out = if step.abs() < CLOSE {
            curve(0.5 * (u + before))
        } else {
            (antiderivative(u) - antiderivative(before)) / step
        };
        self.head = (self.head + 1) % HISTORY;
        self.history[self.head] = u;
        out
    }

    pub(crate) fn quiet(&self) -> bool {
        self.history.iter().all(|&u| u == 0.0)
    }
}
