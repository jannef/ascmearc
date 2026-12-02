//! A plucked string (docs/design/synth-orchestra/strings.md): Karplus and Strong's delay line
//! (Karplus and Strong, "Digital Synthesis of Plucked-String and Drum Timbres", Computer Music
//! Journal 7(2), 1983), with Jaffe and Smith's tuning and loss (Jaffe and Smith, "Extensions of
//! the Karplus-Strong Plucked-String Algorithm", Computer Music Journal 7(2), 1983).
//!
//! **The loop.** A delay line holds one period of the string. Each sample the oldest value is
//! read, goes through a first-order allpass (the fraction of a sample the whole samples miss)
//! and a one-pole low-pass (the loss, more at higher partials), times a gain (the loss of every
//! partial), and is written back as the newest. What goes round is what is heard.
//!
//! **Tuned in seconds, not samples.** The loop's delay is the period, `rate / f`, to a
//! fraction of a sample: the whole samples of the line, the allpass's fraction (kept between
//! one half and three halves, where its pole is far from the unit circle, and made exact at
//! the fundamental), and the low-pass's own delay at the fundamental, which is taken off (its
//! phase over its frequency, by `libm::atan`). So the pitch is the written one at every rate
//! (`strings_tests.rs` holds it to a quarter of a cent from 41 Hz to 3.5 kHz).
//!
//! **The loss is in seconds and hertz** (the #2357 rule: nothing spans a number of samples):
//!
//! - the gain each time round is `10^(−3 / (ring × f))`: a partial far below `damp` falls
//!   60 dB in `ring` seconds at any pitch and any rate;
//! - the low-pass is made so that a partial at `damp` Hz loses exactly as much again each time
//!   round (it dies twice as fast), solved for the pole at the device's rate: what a pass loses
//!   above and below follows the one-pole's curve, nearly the same at every rate that carries
//!   the band.
//!
//! **The burst** is noise, one period long, as a function of the phase: `K` values drawn from
//! the seed at even phases and drawn straight between, `K` from the pitch and `bright` alone
//! (twice the burst's top over the pitch), so a faster device samples the same burst more
//! finely and draws no other numbers. Its mean is taken off and it is scaled to a full-scale
//! sine's RMS.
//!
//! **No allocation, no subnormal.** The line is not the loop's: whoever owns the voice holds
//! it, sized when the voice is made from `lowest` and the rate ([`line_len`]), and hands it to
//! each sample. A pitch below `lowest` is played at `lowest`; one above 0.4 of the rate at 0.4
//! of it (where a pitched wave starts to fade, `osc.rs`). Every state and every value written
//! back under 10⁻²⁰ is written as zero.

use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use crate::filter::flush;
use crate::noise::Rng;
use crate::sound::Pluck;

/// `ln(1000)`: 60 dB as a natural log of an amplitude.
const LN_1000: f64 = 6.907_755_278_982_137;

/// The highest step of the phase the loop is tuned to: 0.4 of the rate, where a pitched wave
/// starts to fade (`osc::fade`). The line is then 2.5 samples, the least the tuning needs.
const STEP_MOST: f64 = 0.4;

/// The highest corner a loss is solved at, as a share of the rate: under the Nyquist frequency.
const DAMP_MOST: f64 = 0.45;

/// Hz: the burst's top at `bright` 0 and 1.
const BURST_LOW: f64 = 200.0;
const BURST_HIGH: f64 = 20000.0;

/// The samples of a pluck's line for a string played no lower than `lowest` Hz at `rate`: its
/// longest period, and room for the tuning's rounding.
pub(crate) fn line_len(lowest: f64, rate: f64) -> usize {
    libm::ceil(rate / lowest) as usize + 4
}

/// A pluck's loop: everything but its line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Loop {
    pluck: Pluck,
    rng: Rng,
    /// Where its line starts in the lines it is handed.
    offset: usize,
    /// Its line's length.
    len: usize,
    /// The newest value's place in the line.
    write: usize,
    started: bool,
    /// The step the coefficients below were made for.
    step: f64,
    /// Whole samples from the newest value to the one read.
    delay: usize,
    /// The allpass's coefficient.
    allpass: f64,
    /// The low-pass's pole.
    pole: f64,
    /// The gain each time round, times the low-pass's `1 − pole`.
    gain: f64,
    /// The allpass's last input and output.
    last_in: f64,
    last_out: f64,
    /// The low-pass's state.
    low: f64,
}

impl Loop {
    /// A pluck's loop on a device at `rate`, its burst drawn from `rng`, with no line yet: see
    /// [`Loop::place`].
    pub(crate) fn new(pluck: &Pluck, rate: f64, rng: Rng) -> Loop {
        Loop {
            pluck: *pluck,
            rng,
            offset: 0,
            len: line_len(pluck.lowest, rate),
            write: 0,
            started: false,
            step: f64::NAN,
            delay: 1,
            allpass: 0.0,
            pole: 0.0,
            gain: 0.0,
            last_in: 0.0,
            last_out: 0.0,
            low: 0.0,
        }
    }

    /// Its line's length.
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// Its line starts at `offset` in the lines it is handed.
    pub(crate) fn place(&mut self, offset: usize) {
        self.offset = offset;
    }

    /// The next sample, the phase advancing `step` a sample (the pitch over the rate); `lines`
    /// holds its line at its offset.
    #[inline(always)]
    pub(crate) fn tick(&mut self, step: f64, rate: f64, lines: &mut [f32]) -> f64 {
        let step = step.clamp(self.pluck.lowest / rate, STEP_MOST);
        let line = &mut lines[self.offset..self.offset + self.len];
        if step != self.step {
            self.tune(step, rate);
        }
        if !self.started {
            self.started = true;
            self.excite(step, rate, line);
        }
        self.write += 1;
        if self.write == self.len {
            self.write = 0;
        }
        // The value written `delay` samples ago.
        let read = if self.write >= self.delay {
            self.write - self.delay
        } else {
            self.write + self.len - self.delay
        };
        let x = f64::from(line[read]);
        let y = self.allpass * (x - self.last_out) + self.last_in;
        self.last_in = x;
        self.last_out = flush(y);
        self.low = flush(self.gain * y + self.pole * self.low);
        line[self.write] = self.low as f32;
        self.low
    }

    /// The coefficients for a pitch of `step` a sample.
    fn tune(&mut self, step: f64, rate: f64) {
        self.step = step;
        let period = 1.0 / step;
        let freq = step * rate;
        let round = libm::exp(-LN_1000 / (self.pluck.ring * freq));
        // The pole whose low-pass passes `round` of a partial at `damp`: the smaller root of
        // `(1 − a)² = round² (1 − 2a cos w + a²)`, written so that a `round` near 1 loses no
        // digits (the roots' product is 1).
        let damp = TAU * self.pluck.damp.min(DAMP_MOST * rate) / rate;
        let square = round * round;
        let a = 1.0 - square;
        let b = 1.0 - square * libm::cos(damp);
        let pole = if a > 0.0 {
            a / (b + libm::sqrt((b - a) * (b + a)))
        } else {
            0.0
        };
        // The low-pass's delay at the fundamental, in samples: its phase over its frequency.
        let w = TAU * step;
        let lag = libm::atan(pole * libm::sin(w) / (1.0 - pole * libm::cos(w))) / w;
        let rest = period - lag;
        let whole = libm::floor(rest - 0.5);
        let fraction = rest - whole;
        self.delay = (whole as usize).clamp(1, self.len - 1);
        // The allpass whose delay at the fundamental is exactly `fraction`: its phase there is
        // `−w + 2 atan(C sin w / (1 + C cos w))`, which is `−fraction × w` for this `C`. (At low
        // pitches it is Thiran's `(1 − d) / (1 + d)`; at high ones that is a cent flat.)
        self.allpass =
            libm::sin(0.5 * w * (1.0 - fraction)) / libm::sin(0.5 * w * (1.0 + fraction));
        self.pole = pole;
        self.gain = round * (1.0 - pole);
    }

    /// The burst, one period at `step`, as the next `delay` values read from a cleared line.
    fn excite(&mut self, step: f64, rate: f64, line: &mut [f32]) {
        line.fill(0.0);
        let top = BURST_LOW * libm::pow(BURST_HIGH / BURST_LOW, self.pluck.bright);
        // Points a period: twice the burst's top over the pitch, in hertz alone.
        let points = libm::ceil(2.0 * top / (step * rate)).max(2.0);
        let count = self.delay;
        // The first value read is `delay` before the next one written.
        let start = self.write + 1 + self.len - count;
        let first = self.rng.unit();
        let (mut at, mut here) = (0.0, first);
        let mut next = self.draw(1.0, points, first);
        let mut sum = 0.0;
        for index in 0..count {
            let point = index as f64 * step * points;
            while at + 1.0 <= point {
                at += 1.0;
                here = next;
                next = self.draw(at + 1.0, points, first);
            }
            let value = here + (next - here) * (point - at);
            line[(start + index) % self.len] = value as f32;
            sum += value;
        }
        let mean = sum / count as f64;
        let mut squares = 0.0;
        for index in 0..count {
            let place = (start + index) % self.len;
            let value = f64::from(line[place]) - mean;
            squares += value * value;
            line[place] = value as f32;
        }
        let rms = libm::sqrt(squares / count as f64);
        if rms > 0.0 {
            let scale = FRAC_1_SQRT_2 / rms;
            for index in 0..count {
                let place = (start + index) % self.len;
                line[place] = (f64::from(line[place]) * scale) as f32;
            }
        }
    }

    /// Point `index` of the burst's `points`: the first again at the period's end.
    fn draw(&mut self, index: f64, points: f64, first: f64) -> f64 {
        if index >= points {
            first
        } else {
            self.rng.unit()
        }
    }
}
