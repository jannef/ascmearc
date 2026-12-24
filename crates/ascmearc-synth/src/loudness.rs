//! Loudness, as Recommendation ITU-R BS.1770-5 (11/2023) measures it: the K-weighting, the mean
//! square, and the gate.
//!
//! **The K-weighting** is the standard's two second-order filters, one after the other (its
//! Annex 1): a shelf that lifts the top by 4 dB, for the head, and a high-pass. The standard
//! gives their coefficients for 48 kHz only (`TABLE_1` and `TABLE_2`, copied here digit
//! for digit) and says of both: "Implementations at other sampling rates will require
//! different coefficient values, which should be chosen to provide the same frequency
//! response that the specified filter provides at 48 kHz."
//!
//! So at 48 kHz the filters are the tables, and at any other rate their coefficients are
//! fitted to the tables' response (`KWeight::new`):
//!
//! 1. Each table is taken back through the bilinear transform to the analog section it is the
//!    transform of. In that form its power at a frequency is a ratio of two quadratics in
//!    `x = tan²(π f / 48000)`, and so is the power of any section at another rate, in its own
//!    `x = tan²(π f / rate)`.
//! 2. The new section's quadratics are solved for, so that its power equals the table's at
//!    frequencies both rates carry: at the new rate's top (half of it; for a rate above
//!    48 kHz, where the table's own response ends, at what the table has at 24 kHz), and by
//!    least squares over the band between (the shelf), or at two points on the slope (the
//!    high-pass). The equations are linear in the quadratics' coefficients.
//! 3. The result goes forward through the bilinear transform at the new rate.
//!
//! The fit is within 0.03 dB of the tables' response from 10 Hz to 20 kHz (or 0.45 of the
//! rate) at every rate from 8 to 768 kHz, and within 0.001 dB from 32 kHz up (tested). Simply
//! moving each section's corner to the new rate, which is what the usual implementations do,
//! is 0.29 dB off at 8 kHz and 0.006 dB at 96 kHz: the two rates warp the frequency axis
//! differently, and one corner cannot follow that.
//!
//! **Loudness** is `−0.691 + 10 log10(mean square)` of the weighted signal, in LKFS (the same
//! unit as LUFS). The constant cancels the weighting's gain at 997 Hz, so a full-scale sine
//! there reads −3.01 (tested, at every rate).
//!
//! Three measures are built on it:
//!
//! - [`momentary`]: the loudest window of a sliding one. This is what a sound's rendering is made
//!   equal by.
//! - [`integrated`]: the standard's gated loudness of a whole programme (400 ms blocks overlapping
//!   by 75 %, an absolute gate at −70 LKFS, a relative gate 10 below what passes the first). The
//!   tests hold it to EBU Tech 3341's test signals.
//! - [`short_term`]: a programme's loudness through its time, 3 s at a time.
//!
//! **What is public**: the three measures ([`momentary`], with [`momentary_stereo`] for two
//! ears, [`integrated`], and [`short_term`]), and the mix's numbers a rendering is made equal by
//! ([`Loudness`], with its [`range`]s). Making a rendering equal is [`render`](crate::render)'s
//! (and [`render_unlevelled`](crate::render_unlevelled) renders without it); the weighting's
//! filters, the running measure, and the scaling are this crate's own, with no contract of
//! their own.

use core::f64::consts::PI;

use crate::check::{Error, Problem, Range};
use alloc::vec::Vec;

/// BS.1770-5, Annex 1, Table 1: "Filter coefficients for stage 1 of the pre-filter to model a
/// spherical head", for a sampling rate of 48 kHz. `[b0, b1, b2, a1, a2]`.
pub(crate) const TABLE_1: [f64; 5] = [
    1.535_124_859_586_97,
    -2.691_696_189_406_38,
    1.198_392_810_852_85,
    -1.690_659_293_182_41,
    0.732_480_774_215_85,
];

/// BS.1770-5, Annex 1, Table 2: "Filter coefficients for the second stage weighting curve",
/// for a sampling rate of 48 kHz. `[b0, b1, b2, a1, a2]`.
pub(crate) const TABLE_2: [f64; 5] = [1.0, -2.0, 1.0, -1.990_047_454_833_98, 0.990_072_250_366_21];

/// The rate the standard's tables are for.
const TABLE_RATE: f64 = 48000.0;

/// A second-order section, `y = b0 x + b1 x' + b2 x'' − a1 y' − a2 y''` (transposed, two
/// states).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Biquad {
    pub(crate) b0: f64,
    pub(crate) b1: f64,
    pub(crate) b2: f64,
    pub(crate) a1: f64,
    pub(crate) a2: f64,
    s1: f64,
    s2: f64,
}

impl Biquad {
    fn new(c: [f64; 5]) -> Biquad {
        Biquad {
            b0: c[0],
            b1: c[1],
            b2: c[2],
            a1: c[3],
            a2: c[4],
            s1: 0.0,
            s2: 0.0,
        }
    }

    fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.s1;
        self.s1 = self.b1 * x - self.a1 * y + self.s2;
        self.s2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// A section in its analog form, `(n2 s² + n1 s + n0) / (s² + d1 s + d0)`: what the bilinear
/// transform `s = (1 − z⁻¹) / (1 + z⁻¹)` turns into a [`Biquad`], and back. At a frequency `f`
/// on a device at `rate`, `s` is `j tan(π f / rate)`.
#[derive(Clone, Copy, Debug)]
struct Analog {
    n0: f64,
    n1: f64,
    n2: f64,
    d0: f64,
    d1: f64,
}

impl Analog {
    /// The analog form of a section's coefficients `[b0, b1, b2, a1, a2]`.
    fn of(c: &[f64; 5]) -> Analog {
        let [b0, b1, b2, a1, a2] = *c;
        let lead = 4.0 / (1.0 - a1 + a2);
        Analog {
            n0: (b0 + b1 + b2) * lead / 4.0,
            n1: (b0 - b2) * lead / 2.0,
            n2: (b0 - b1 + b2) * lead / 4.0,
            d0: (1.0 + a1 + a2) / (1.0 - a1 + a2),
            d1: (1.0 - a2) * lead / 2.0,
        }
    }

    /// The section's coefficients `[b0, b1, b2, a1, a2]`.
    fn coefficients(&self) -> [f64; 5] {
        let lead = 1.0 + self.d1 + self.d0;
        [
            (self.n2 + self.n1 + self.n0) / lead,
            2.0 * (self.n0 - self.n2) / lead,
            (self.n2 - self.n1 + self.n0) / lead,
            2.0 * (self.d0 - 1.0) / lead,
            (1.0 - self.d1 + self.d0) / lead,
        ]
    }

    /// The power gain where `tan²(π f / rate)` is `x`.
    fn power(&self, x: f64) -> f64 {
        let num = (self.n0 - self.n2 * x) * (self.n0 - self.n2 * x) + self.n1 * self.n1 * x;
        let den = (self.d0 - x) * (self.d0 - x) + self.d1 * self.d1 * x;
        num / den
    }

    /// The power gain at half the rate, where `x` is without end.
    fn top(&self) -> f64 {
        self.n2 * self.n2
    }
}

/// `tan²(π freq / rate)`: the bilinear transform's frequency, squared.
fn warped(freq: f64, rate: f64) -> f64 {
    let tan = libm::tan(PI * freq / rate);
    tan * tan
}

/// The power gain of a table's section at `freq` Hz: its response at 48 kHz, and above
/// 24 kHz, where that ends, what it has there.
fn table_power(table: &Analog, freq: f64) -> f64 {
    if freq < TABLE_RATE / 2.0 {
        table.power(warped(freq, TABLE_RATE))
    } else {
        table.top()
    }
}

/// Solves three linear equations, `rows[i] · unknowns = rows[i][3]`, by elimination with
/// pivoting.
fn solve(mut rows: [[f64; 4]; 3]) -> [f64; 3] {
    for column in 0..3 {
        let mut pivot = column;
        for row in column + 1..3 {
            if rows[row][column].abs() > rows[pivot][column].abs() {
                pivot = row;
            }
        }
        rows.swap(column, pivot);
        for row in 0..3 {
            if row != column {
                let factor = rows[row][column] / rows[column][column];
                for entry in column..4 {
                    rows[row][entry] -= factor * rows[column][entry];
                }
            }
        }
    }
    [
        rows[0][3] / rows[0][0],
        rows[1][3] / rows[1][1],
        rows[2][3] / rows[2][2],
    ]
}

/// The band the shelf is fitted over, in Hz (its top is at most 0.9 of half the rate), and in
/// how many points, spaced by ratio.
const FIT_BAND: [f64; 2] = [100.0, 10000.0];
const FIT_POINTS: usize = 40;
/// Roughly where the shelf turns, in Hz: it scales the fit's weights.
const FIT_TURN: f64 = 1682.0;
/// The two frequencies the high-pass is matched at, in Hz: either side of its corner.
const FIT_SLOPE: [f64; 2] = [20.0, 60.0];

/// The shelf for a device at `rate`: a section with a gain of one at 0 Hz whose power is the
/// table's at half the rate and, by least squares, over [`FIT_BAND`].
///
/// With `x = tan²(π f / rate)` such a section's power is `(V x² + b x + k) / (x² + c x + k)`,
/// and `V` is the power at half the rate. Setting that equal to the table's power `m` at a
/// frequency gives `−x b + m x c + (m − 1) k = (V − m) x²`: linear in `b`, `c`, and `k`.
fn fit_shelf(table: &Analog, rate: f64) -> Analog {
    let top = table_power(table, rate / 2.0);
    let low = FIT_BAND[0];
    let high = FIT_BAND[1].min(0.9 * rate / 2.0);
    let turn = warped(FIT_TURN, rate);
    let mut normal = [[0.0; 4]; 3];
    for point in 0..FIT_POINTS {
        let share = point as f64 / (FIT_POINTS - 1) as f64;
        let freq = low * libm::pow(high / low, share);
        let x = warped(freq, rate);
        let m = table_power(table, freq);
        let row = [-x, m * x, m - 1.0, (top - m) * x * x];
        // Each equation is of the size of x² + turn²: weighted so that every point counts
        // alike, low or high.
        let size = x * x + turn * turn;
        let weight = 1.0 / (size * size);
        for (line, &factor) in normal.iter_mut().zip(&row[..3]) {
            for (entry, &value) in line.iter_mut().zip(&row) {
                *entry += weight * factor * value;
            }
        }
    }
    let [b, c, k] = solve(normal);
    // Back to a section: |s² + d1 s + d0|² at s = j√x is x² + (d1² − 2 d0) x + d0², and
    // |n2 s² + n1 s + n0|² is n2² x² + (n1² − 2 n2 n0) x + n0².
    let d0 = libm::sqrt(k);
    let n2 = libm::sqrt(top);
    Analog {
        n0: d0,
        n1: libm::sqrt(b + 2.0 * n2 * d0),
        n2,
        d0,
        d1: libm::sqrt(c + 2.0 * d0),
    }
}

/// The high-pass for a device at `rate`: a section `n2 s² / (s² + d1 s + d0)` whose power is
/// the table's at half the rate and at the two frequencies of [`FIT_SLOPE`].
///
/// Its power is `G x² / (x² + c x + k)`, with `G` the power at half the rate; equal to the
/// table's `m` at a frequency, that is `m x c + m k = (G − m) x²`: two equations, two unknowns.
fn fit_high(table: &Analog, rate: f64) -> Analog {
    let top = table_power(table, rate / 2.0);
    let at = |freq: f64| {
        let x = warped(freq, rate);
        let m = table_power(table, freq);
        (x, m, (top - m) * x * x)
    };
    let (x1, m1, r1) = at(FIT_SLOPE[0]);
    let (x2, m2, r2) = at(FIT_SLOPE[1]);
    let det = m1 * m2 * (x1 - x2);
    let c = (r1 * m2 - r2 * m1) / det;
    let k = (m1 * x1 * r2 - m2 * x2 * r1) / det;
    let d0 = libm::sqrt(k);
    Analog {
        n0: 0.0,
        n1: 0.0,
        n2: libm::sqrt(top),
        d0,
        d1: libm::sqrt(c + 2.0 * d0),
    }
}

/// The K-weighting for one channel on a device at one rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KWeight {
    pub(crate) shelf: Biquad,
    pub(crate) high: Biquad,
}

impl KWeight {
    /// The weighting for a device at `rate` Hz (8 to 768 kHz): the standard's tables at
    /// 48 kHz, and sections fitted to their response at any other rate.
    pub(crate) fn new(rate: f64) -> KWeight {
        if rate == TABLE_RATE {
            return KWeight {
                shelf: Biquad::new(TABLE_1),
                high: Biquad::new(TABLE_2),
            };
        }
        KWeight {
            shelf: Biquad::new(fit_shelf(&Analog::of(&TABLE_1), rate).coefficients()),
            high: Biquad::new(fit_high(&Analog::of(&TABLE_2), rate).coefficients()),
        }
    }

    /// The same fit at the tables' own rate, where it must give the tables back: the tests'
    /// check of the method.
    #[cfg(test)]
    pub(crate) fn fitted_at_table_rate() -> KWeight {
        KWeight {
            shelf: Biquad::new(fit_shelf(&Analog::of(&TABLE_1), TABLE_RATE).coefficients()),
            high: Biquad::new(fit_high(&Analog::of(&TABLE_2), TABLE_RATE).coefficients()),
        }
    }

    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        self.high.tick(self.shelf.tick(x))
    }
}

/// The constant of the standard's equation (2).
const OFFSET: f64 = -0.691;

/// The loudness of a mean square, in LKFS. The mean square must be above zero.
pub(crate) fn lkfs(mean_square: f64) -> f64 {
    OFFSET + 10.0 * libm::log10(mean_square)
}

/// The mean square below which a rendering is silence: 120 dB under full scale. No logarithm
/// is taken below it.
pub(crate) const SILENCE: f64 = 1.0e-12;

/// The squares of `samples` after the K-weighting, each added to all before it: entry `n` is
/// the sum of the first `n`. A window's sum is then one subtraction, with no error that grows
/// along the buffer.
fn weighted_sums(samples: &[f32], rate: u32) -> Vec<f64> {
    let mut weight = KWeight::new(f64::from(rate));
    let mut sums = Vec::with_capacity(samples.len() + 1);
    let mut sum = 0.0;
    sums.push(sum);
    for &sample in samples {
        let weighted = weight.tick(f64::from(sample));
        sum += weighted * weighted;
        sums.push(sum);
    }
    sums
}

/// One channel's K-weighted squares, added as its samples come: after `n` samples, the sum of
/// the first `n` ([`weighted_sums`]' entry `n`, to the bit).
#[derive(Clone, Copy, Debug)]
struct Running {
    weight: KWeight,
    sum: f64,
}

impl Running {
    fn add(&mut self, sample: f32) {
        let weighted = self.weight.tick(f64::from(sample));
        self.sum += weighted * weighted;
    }
}

/// [`momentary`] (one channel) or [`momentary_stereo`] (two) measured a stretch of frames at a
/// time, to the same bits, with nothing stored but its own few numbers.
///
/// A window's sum is the running sum at its end less the running sum at its start. In place of
/// keeping every running sum, a second weighting runs a window behind the first, over the same
/// samples: the same operations on the same numbers, so it reaches the same sums. The cost is
/// each sample weighted twice.
#[derive(Clone, Debug)]
pub(crate) struct Momentary {
    channels: usize,
    frames: usize,
    width: usize,
    measured: usize,
    lead: [Running; 2],
    lag: [Running; 2],
    loudest: f64,
}

impl Momentary {
    /// A measure of `frames` frames of `channels` channels (1 or 2) at `rate`, over a window of
    /// `window` seconds.
    ///
    /// # Panics
    ///
    /// If `channels` is neither 1 nor 2.
    pub(crate) fn new(channels: usize, frames: usize, rate: u32, window: f64) -> Momentary {
        assert!(
            channels == 1 || channels == 2,
            "a rendering has one channel or two"
        );
        let running = Running {
            weight: KWeight::new(f64::from(rate)),
            sum: 0.0,
        };
        Momentary {
            channels,
            frames,
            width: (libm::round(window * f64::from(rate)) as usize).max(1),
            measured: 0,
            lead: [running; 2],
            lag: [running; 2],
            loudest: 0.0,
        }
    }

    /// How many frames are measured.
    pub(crate) fn measured(&self) -> usize {
        self.measured
    }

    /// Measures the next `count` frames (at most those left). `heard(channel, frame)` gives a
    /// sample of any frame: the weighting behind reads those a window back.
    pub(crate) fn measure(&mut self, count: usize, heard: impl Fn(usize, usize) -> f32) {
        let end = self.measured.saturating_add(count).min(self.frames);
        let sliding = self.frames > self.width;
        for frame in self.measured..end {
            for channel in 0..self.channels {
                self.lead[channel].add(heard(channel, frame));
            }
            let measured = frame + 1;
            if sliding && measured >= self.width {
                if measured > self.width {
                    for channel in 0..self.channels {
                        self.lag[channel].add(heard(channel, measured - self.width - 1));
                    }
                }
                let window = self.sum(&self.lead) - self.sum(&self.lag);
                self.loudest = self.loudest.max(window);
            }
        }
        self.measured = end;
    }

    /// Running sums of the channels as one: the one channel's, or the two ears' mean.
    fn sum(&self, running: &[Running; 2]) -> f64 {
        match self.channels {
            1 => running[0].sum,
            _ => 0.5 * (running[0].sum + running[1].sum),
        }
    }

    /// The loudest window's loudness once every frame is measured, in LKFS; `None` for
    /// silence, as [`momentary`].
    pub(crate) fn loudness(&self) -> Option<f64> {
        let loudest = if self.frames <= self.width {
            self.sum(&self.lead)
        } else {
            self.loudest
        };
        let mean = loudest / self.width as f64;
        (mean >= SILENCE).then(|| lkfs(mean))
    }
}

/// The loudest stretch of `window` seconds in `samples` (mono, at `rate`): the mean square of
/// the K-weighted signal over a window that slides a sample at a time, at its largest. A
/// buffer shorter than the window is one window, the rest of it silence.
///
/// `None` is silence: the loudest window's mean square is under `1e-12` (120 dB under full
/// scale).
pub fn momentary(samples: &[f32], rate: u32, window: f64) -> Option<f64> {
    let width = (libm::round(window * f64::from(rate)) as usize).max(1);
    let sums = weighted_sums(samples, rate);
    let mut loudest = 0.0_f64;
    if samples.len() <= width {
        loudest = sums[samples.len()];
    } else {
        for end in width..sums.len() {
            loudest = loudest.max(sums[end] - sums[end - width]);
        }
    }
    let mean = loudest / width as f64;
    (mean >= SILENCE).then(|| lkfs(mean))
}

/// The gate's block and how far it steps, in seconds: 400 ms, overlapping by 75 %.
const BLOCK: f64 = 0.4;
const STEP: f64 = 0.1;
/// The short-term measure's window, in seconds.
const SHORT_TERM: f64 = 3.0;
/// The absolute gate, in LKFS, and how far under the first pass's loudness the relative one is.
const ABSOLUTE: f64 = -70.0;
const RELATIVE: f64 = 10.0;

/// The power of each window of `window` seconds, a [`STEP`] apart: the channels' mean squares,
/// added. Incomplete windows are not used.
fn powers(channels: &[&[f32]], rate: u32, window: f64) -> Vec<f64> {
    let width = libm::round(window * f64::from(rate)) as usize;
    let step = libm::round(STEP * f64::from(rate)) as usize;
    let length = channels.iter().map(|c| c.len()).min().unwrap_or(0);
    let sums: Vec<Vec<f64>> = (channels.iter())
        .map(|channel| weighted_sums(&channel[..length], rate))
        .collect();
    (width..=length)
        .step_by(step)
        .map(|end| {
            (sums
                .iter()
                .map(|sums| (sums[end] - sums[end - width]) / width as f64))
            .sum()
        })
        .collect()
}

/// The short-term loudness of a programme through its time, in LKFS (EBU Tech 3341): that of each
/// 3 s window, 0.1 s apart, not gated. A silent window is minus infinity. `channels` as
/// [`integrated`]'s.
pub fn short_term(channels: &[&[f32]], rate: u32) -> Vec<f64> {
    let loudness = |power| {
        if power < SILENCE {
            f64::NEG_INFINITY
        } else {
            lkfs(power)
        }
    };
    (powers(channels, rate, SHORT_TERM).into_iter())
        .map(loudness)
        .collect()
}

/// The gated loudness of a whole programme, in LKFS: BS.1770-5's equations (3) to (7).
/// `channels` are the left, right, and centre channels in any number (each weighs 1; the
/// surround channels' 1.41 is not here), all of one length.
///
/// `None` when no block passes the absolute gate.
pub fn integrated(channels: &[&[f32]], rate: u32) -> Option<f64> {
    let blocks = powers(channels, rate, BLOCK);
    // The loudness of the blocks that pass `gate`, a power.
    let gated = |gate: f64| {
        let (mut sum, mut count) = (0.0, 0_usize);
        for &power in &blocks {
            if power > gate {
                sum += power;
                count += 1;
            }
        }
        (count > 0).then(|| sum / count as f64)
    };
    let power_of = |loudness: f64| libm::pow(10.0, (loudness - OFFSET) / 10.0);
    let absolute = power_of(ABSOLUTE);
    let first = gated(absolute)?;
    let relative = power_of(lkfs(first) - RELATIVE);
    gated(relative.max(absolute)).map(lkfs)
}

/// The mix's numbers a rendering is made with: how a rendering is made equal to the others,
/// where its silent end is cut, and the corner of a sound's feed for the subwoofer.
///
/// More numbers may be added: a caller starts from [`Loudness::DEFAULT`] and sets the ones it
/// reads (`let mut mix = Loudness::DEFAULT; mix.reference = -23.0;`).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Loudness {
    /// LUFS every rendering is brought to, before its `gain`.
    pub reference: f64,
    /// dBFS no rendering's peak passes, before its `gain`.
    pub ceiling: f64,
    /// Seconds: the shortest and the longest stretch loudness is measured over. The window is
    /// the sound's length, held between the two.
    pub window: [f64; 2],
    /// dB under the rendering's peak: a sound with an echo or a room is cut where it stays quieter
    /// than this.
    pub trim: f64,
    /// Hz: what is below it goes to a sound's LFE feed.
    pub crossover: f64,
}

/// The ranges of [`Loudness`]'s numbers.
pub mod range {
    use crate::check::Range;

    /// LUFS.
    pub const REFERENCE: Range = Range::new(-40.0, -6.0);
    /// dBFS.
    pub const CEILING: Range = Range::new(-24.0, 0.0);
    /// Seconds.
    pub const WINDOW: Range = Range::new(0.05, 1.0);
    /// dB under the peak: never so high that what is cut could move the loudness.
    pub const TRIM: Range = Range::new(-120.0, -60.0);
    /// Hz.
    pub const CROSSOVER: Range = Range::new(40.0, 250.0);
}

impl Loudness {
    /// The starting numbers.
    pub const DEFAULT: Loudness = Loudness {
        reference: -18.0,
        ceiling: -6.0,
        window: [0.1, 0.4],
        trim: -66.0,
        crossover: 120.0,
    };

    /// Checks the numbers against their ranges; the window's two ends must not cross.
    pub fn validate(&self) -> Result<(), Error> {
        let [shortest, longest] = self.window;
        let checks = [
            ("loudness.reference", self.reference, range::REFERENCE),
            ("loudness.ceiling", self.ceiling, range::CEILING),
            ("loudness.window", shortest, range::WINDOW),
            (
                "loudness.window",
                longest,
                Range::new(shortest, range::WINDOW.max),
            ),
            ("loudness.trim", self.trim, range::TRIM),
            ("lfe.crossover", self.crossover, range::CROSSOVER),
        ];
        for (field, value, range) in checks {
            if !range.holds(value) {
                return Err(Error {
                    layer: None,
                    field,
                    problem: Problem::OutOfRange { value, range },
                });
            }
        }
        Ok(())
    }

    /// The window a sound of `length` seconds is measured over.
    pub fn window_for(&self, length: f64) -> f64 {
        length.clamp(self.window[0], self.window[1])
    }
}

/// What [`level`] did to a rendering.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Levelled {
    /// The rendering's loudness as the layers made it, in LUFS; `None` for silence.
    pub(crate) loudness: Option<f64>,
    /// What every sample was multiplied by: 0 for silence.
    pub(crate) scale: f64,
}

/// Makes a rendering as loud as every other: its loudest window is brought to the reference, its
/// peak is then held under the ceiling, and the sound's own `gain` (decibels) is applied. `length`
/// is the sound's length in seconds, which sets the window.
///
/// A silent rendering stays silent: its scale is 0, not a division by its loudness.
pub(crate) fn level(
    samples: &mut [f32],
    rate: u32,
    length: f64,
    gain: f64,
    mix: &Loudness,
) -> Levelled {
    let Some(loudness) = momentary(samples, rate, mix.window_for(length)) else {
        samples.fill(0.0);
        return Levelled {
            loudness: None,
            scale: 0.0,
        };
    };
    let peak = samples
        .iter()
        .fold(0.0_f64, |peak, &sample| peak.max(f64::from(sample).abs()));
    let scale = scale_for(loudness, peak, gain, mix);
    apply(samples, scale);
    Levelled {
        loudness: Some(loudness),
        scale,
    }
}

/// A stereo rendering's loudest window: as [`momentary`], over the mean of the two ears' K-weighted
/// powers (BS.1770's sum of two channels less 3.01 dB), so the same samples in both ears read what
/// they read as one channel.
pub fn momentary_stereo(left: &[f32], right: &[f32], rate: u32, window: f64) -> Option<f64> {
    let width = (libm::round(window * f64::from(rate)) as usize).max(1);
    let (a, b) = (weighted_sums(left, rate), weighted_sums(right, rate));
    let sum = |index: usize| 0.5 * (a[index] + b[index]);
    let mut loudest = 0.0_f64;
    if left.len() <= width {
        loudest = sum(left.len());
    } else {
        for end in width..a.len() {
            loudest = loudest.max(sum(end) - sum(end - width));
        }
    }
    let mean = loudest / width as f64;
    (mean >= SILENCE).then(|| lkfs(mean))
}

/// A channel with the LFE feed added: what a listener with no subwoofer hears of it.
pub(crate) fn folded(channel: &[f32], feed: Option<&[f32]>) -> Vec<f32> {
    match feed {
        Some(feed) => channel
            .iter()
            .zip(feed)
            .map(|(&sample, &low)| fold(sample, low))
            .collect(),
        None => channel.to_vec(),
    }
}

/// A sample with the LFE feed's sample added: what [`folded`] makes of one.
pub(crate) fn fold(sample: f32, low: f32) -> f32 {
    (f64::from(sample) + f64::from(low)) as f32
}

/// [`level`] for a planar rendering of `channels` channels (1 or 2) and, when `feed`, the LFE feed
/// as a last plane: the loudness and the peak are taken over what a listener with no subwoofer
/// hears, each ear with the feed added; a stereo pair is measured by [`momentary_stereo`], and its
/// ceiling is the larger ear's peak. One scale is applied to every plane.
pub(crate) fn level_planes(
    samples: &mut [f32],
    channels: usize,
    feed: bool,
    rate: u32,
    length: f64,
    gain: f64,
    mix: &Loudness,
) -> Levelled {
    let planes = channels + usize::from(feed);
    let frames = samples.len() / planes;
    let plane = |index: usize| &samples[index * frames..(index + 1) * frames];
    let low = feed.then(|| plane(channels));
    let heard: Vec<Vec<f32>> = (0..channels).map(|ear| folded(plane(ear), low)).collect();
    let window = mix.window_for(length);
    let measured = match heard.as_slice() {
        [one] => momentary(one, rate, window),
        [left, right] => momentary_stereo(left, right, rate, window),
        _ => panic!("a rendering has one channel or two"),
    };
    let Some(loudness) = measured else {
        samples.fill(0.0);
        return Levelled {
            loudness: None,
            scale: 0.0,
        };
    };
    let peak = heard
        .iter()
        .flatten()
        .fold(0.0_f64, |peak, &sample| peak.max(f64::from(sample).abs()));
    let scale = scale_for(loudness, peak, gain, mix);
    apply(samples, scale);
    Levelled {
        loudness: Some(loudness),
        scale,
    }
}

/// What a rendering of `loudness` LUFS and this `peak` is multiplied by.
pub(crate) fn scale_for(loudness: f64, peak: f64, gain: f64, mix: &Loudness) -> f64 {
    let mut scale = libm::pow(10.0, (mix.reference - loudness) / 20.0);
    let ceiling = libm::pow(10.0, mix.ceiling / 20.0);
    if peak * scale > ceiling {
        scale = ceiling / peak;
    }
    scale * libm::pow(10.0, gain / 20.0)
}

/// Multiplies every sample by `scale`. Nothing subnormal is handed to the mixer.
fn apply(samples: &mut [f32], scale: f64) {
    for sample in samples.iter_mut() {
        *sample = scaled(*sample, scale);
    }
}

/// A sample multiplied by `scale`, a subnormal written as zero.
pub(crate) fn scaled(sample: f32, scale: f64) -> f32 {
    let scaled = (f64::from(sample) * scale) as f32;
    if scaled.abs() < f32::MIN_POSITIVE {
        0.0
    } else {
        scaled
    }
}
