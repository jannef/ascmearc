//! The filters (docs/design/audio.md §4.3, §4.6): a layer's low-pass and high-pass, and the
//! sound's two: the band's top (a full-band noise's too, before a rough stage) and the DC
//! blocker.
//!
//! **The state-variable filter** is Andrew Simper's linear trapezoidal one ("Linear Trapezoidal
//! Integrated State Variable Filter With Low Noise Optimisation", Cytomic, 2013,
//! `SvfLinearTrapOptimised2.pdf`). Its page 6, "Algorithm: bounded scaling terms", reads
//!
//! ```text
//! g = tan(π * cutoff / samplerate);  k = 1/Q;
//! a1 = 1 / (1 + g*(g + k));  a2 = g*a1;  a3 = g*a2;
//! v3 = v0 - ic2eq;
//! v1 = a1*ic1eq + a2*v3;
//! v2 = ic2eq + a2*ic1eq + a3*v3;
//! ic1eq = 2*v1 - ic1eq;  ic2eq = 2*v2 - ic2eq;
//! low = v2;  band = v1;  high = v0 - k*v1 - v2;
//! ```
//!
//! and [`Svf::tick`] is those lines. With a fixed corner it is the bilinear transform of the
//! analog `1 / (s² + k s + 1)`, so its response is the textbook two-pole one with the corner
//! where it was written (the tests hold it to that, and to a biquad of another form).
//!
//! **Why it cannot blow up while its corner moves.** Without input, one tick takes the state
//! `(ic1eq, ic2eq)` to `(I + gA)(I − gA)⁻¹` times itself, with `A = [[−k, −1], [1, 0]]`: the
//! Cayley transform of `gA`. `A + Aᵀ` is `[[−2k, 0], [0, 0]]`, never positive, so that
//! transform shrinks or keeps the state's length for every `g ≥ 0`, and so does any product of
//! them: whatever the corner does from sample to sample, the state's length never grows on its
//! own. (A textbook biquad's states are scaled by its coefficients, and a moving corner pumps
//! them.)
//!
//! **No subnormal numbers** are left to slow the processor: a state under 10⁻²⁰ is set to zero.

use std::f64::consts::{FRAC_1_SQRT_2, PI};

use crate::control::Sweep;
use crate::sound::{Layer, Move};

/// The highest corner a filter takes, as a share of the device's rate: a corner written above
/// what the rate can carry is this one, and passes (or stops) all the rate can carry.
pub(crate) const TOP: f64 = 0.45;

/// Where a peak's or a band's fade begins, as a share of the device's rate (see [`near_top`]).
pub(crate) const FADE_FROM: f64 = 0.35;

/// How much of a formant's gain, or of a breath's level, a centre at `centre` Hz keeps on a
/// device at `rate`: 1 up to [`FADE_FROM`] of the rate, falling in a straight line to 0 at
/// [`TOP`], and 0 above it.
///
/// **Why.** [`warp`] holds a corner to `TOP` of the rate, which is right for a low-pass or a
/// high-pass (a corner past what the rate carries passes, or stops, all of it), and wrong for a
/// peak or a band: a formant written at 12 kHz would be clamped to 3.6 kHz on an 8 kHz device at
/// its full strength, a loud bell in the middle of what the device does carry, and a breath's
/// hiss would land there too. A centre a device cannot carry is the part of the sound the device
/// cannot play, so it fades out instead (#2404's review). Every rate from 44.1 kHz on carries
/// 15.4 kHz whole, so the patches, whose centres are under that, sound the same at every common
/// rate; at 8 to 32 kHz the top centres fade.
pub(crate) fn near_top(centre: f64, rate: f64) -> f64 {
    let share = centre / rate;
    if share <= FADE_FROM {
        1.0
    } else if share >= TOP {
        0.0
    } else {
        (TOP - share) / (TOP - FADE_FROM)
    }
}

/// A state smaller than this is zero.
pub(crate) const TINY: f64 = 1.0e-20;

/// `value`, or zero when it is too small to be anything but a slow subnormal on its way.
pub(crate) fn flush(value: f64) -> f64 {
    if value.abs() < TINY { 0.0 } else { value }
}

/// `tan(π corner / rate)` for a corner in Hz, held to [`TOP`]: the trapezoidal integrator's
/// gain. The angle is at most 0.45 π, well short of the quarter turn where a tangent ends.
pub(crate) fn warp(corner: f64, rate: f64) -> f64 {
    libm::tan(PI * corner.min(TOP * rate) / rate)
}

/// The filter's coefficients for one corner and one Q.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Coeffs {
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
}

impl Coeffs {
    pub(crate) fn new(corner: f64, q: f64, rate: f64) -> Coeffs {
        let g = warp(corner, rate);
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Coeffs { k, a1, a2, a3 }
    }
}

/// The filter's two states: Simper's `ic1eq` and `ic2eq`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Svf {
    s1: f64,
    s2: f64,
}

impl Svf {
    /// One sample in; the low-pass and the high-pass outputs.
    pub(crate) fn tick(&mut self, c: &Coeffs, x: f64) -> (f64, f64) {
        let v3 = x - self.s2;
        let v1 = c.a1 * self.s1 + c.a2 * v3;
        let v2 = self.s2 + c.a2 * self.s1 + c.a3 * v3;
        self.s1 = flush(2.0 * v1 - self.s1);
        self.s2 = flush(2.0 * v2 - self.s2);
        (v2, x - c.k * v1 - v2)
    }

    pub(crate) fn quiet(&self) -> bool {
        self.s1 == 0.0 && self.s2 == 0.0
    }

    /// One sample in; the band output, Simper's `v1`: `s / (s² + k s + 1)`, whose peak at
    /// the corner is `1 / k`, the Q. The same lines as [`Svf::tick`].
    pub(crate) fn band(&mut self, c: &Coeffs, x: f64) -> f64 {
        let v3 = x - self.s2;
        let v1 = c.a1 * self.s1 + c.a2 * v3;
        let v2 = self.s2 + c.a2 * self.s1 + c.a3 * v3;
        self.s1 = flush(2.0 * v1 - self.s1);
        self.s2 = flush(2.0 * v2 - self.s2);
        v1
    }

    #[cfg(test)]
    pub(crate) fn with_state(s1: f64, s2: f64) -> Svf {
        Svf { s1, s2 }
    }

    /// The state's length, squared.
    #[cfg(test)]
    pub(crate) fn energy(&self) -> f64 {
        self.s1 * self.s1 + self.s2 * self.s2
    }
}

/// Which of the filter's outputs a layer's filter is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pass {
    Low,
    High,
}

/// One of a layer's two filters: a corner that may move, and a state for each of its `N` lanes
/// (`lanes.rs`). A moving corner's coefficients are worked once a sample, for every lane.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Filter<const N: usize = 1> {
    pass: Pass,
    corner: Sweep,
    q: f64,
    /// The coefficients, when the corner does not move: no tangent is worked each sample then.
    fixed: Option<Coeffs>,
    svf: [Svf; N],
}

impl<const N: usize> Filter<N> {
    /// The layer's low-pass, with its `resonance` (none written is `1 / sqrt(2)`: no peak).
    pub(crate) fn low(layer: &Layer, corner: &Move, rate: f64) -> Filter<N> {
        let q = layer.resonance.unwrap_or(FRAC_1_SQRT_2);
        Filter::new(Pass::Low, layer, corner, q, rate)
    }

    /// The layer's high-pass: no peak.
    pub(crate) fn high(layer: &Layer, corner: &Move, rate: f64) -> Filter<N> {
        Filter::new(Pass::High, layer, corner, FRAC_1_SQRT_2, rate)
    }

    fn new(pass: Pass, layer: &Layer, corner: &Move, q: f64, rate: f64) -> Filter<N> {
        let corner = Sweep::new(layer, corner);
        Filter {
            pass,
            corner,
            q,
            fixed: corner.fixed().map(|corner| Coeffs::new(corner, q, rate)),
            svf: [Svf::default(); N],
        }
    }

    /// Each lane filtered in place, `time` seconds into the layer. In place, not by value: a
    /// small array crosses a call in integer registers (#2459).
    pub(crate) fn lanes(&mut self, x: &mut [f64; N], time: f64, rate: f64) {
        let coeffs = match self.fixed {
            Some(coeffs) => coeffs,
            None => Coeffs::new(self.corner.at(time), self.q, rate),
        };
        for (lane, svf) in x.iter_mut().zip(&mut self.svf) {
            let (low, high) = svf.tick(&coeffs, *lane);
            *lane = match self.pass {
                Pass::Low => low,
                Pass::High => high,
            };
        }
    }

    pub(crate) fn quiet(&self) -> bool {
        self.svf.iter().all(Svf::quiet)
    }
}

#[cfg(test)]
impl Filter {
    /// The filtered sample, `time` seconds into the layer: the one lane's.
    pub(crate) fn tick(&mut self, x: f64, time: f64, rate: f64) -> f64 {
        let mut lanes = [x];
        self.lanes(&mut lanes, time, rate);
        lanes[0]
    }
}

/// The top of the band a rendering keeps, in Hz: the top of what is heard.
pub(crate) const BAND_TOP: f64 = crate::stats::HEARD;

/// The Qs of an eighth-order Butterworth low-pass's four sections: `1 / (2 cos(k π / 16))`
/// for `k` = 1, 3, 5, 7.
const BAND_QS: [f64; 4] = [
    0.509_795_579_104_159_2,
    0.601_344_886_935_045_3,
    0.899_976_223_136_415_6,
    2.562_915_447_741_505_5,
];

/// The band's top: an eighth-order Butterworth low-pass at [`BAND_TOP`], four of the filter
/// above in a row: 3 dB down at 20 kHz and 48 dB an octave above. The whole sound goes through
/// one, and before that a full-band noise on its way into `crush_rate` or `drive` goes through
/// one of its own (`voice.rs`).
///
/// **Why.** What a device at 96 kHz carries above 20 kHz is not heard, yet it is measured: a
/// full-band noise has twice the power on such a device, so its rendering read 3 dB louder,
/// was turned down by as much, and its peak met the ceiling sooner. With everything above
/// what is heard taken off, a full-band noise that is only filtered is as loud at every rate
/// that carries the whole band (within 0.1 dB: tested). A stage that is not linear is another
/// matter: what it is given above the band comes back as something heard, which is why such
/// a noise is band-limited before its rough stages too, and `rough.rs` says what those
/// stages still owe the rate. A device at 40 kHz or under carries less than the band, and
/// nothing is taken from it.
///
/// **The knee is sharper the nearer half the rate is to it.** Like every corner here it is
/// held to [`TOP`] of the rate, and the bilinear transform bends the frequency axis towards
/// half the rate. In dB down (tested):
///
/// | Device | 16 kHz | 18 kHz | 19 kHz | 20 kHz |
/// |---|---|---|---|---|
/// | 44.1 kHz | 0.00 | 0.00 | 0.02 | 6.30 |
/// | 48 kHz | 0.00 | 0.00 | 0.10 | 3.01 |
/// | 96 kHz | 0.05 | 0.45 | 1.25 | 3.01 |
/// | 192 kHz | 0.10 | 0.67 | 1.51 | 3.01 |
///
/// So every rate is within 0.1 dB of the others up to 16 kHz, and above that a faster device
/// keeps up to 1.4 dB less (at 19 kHz). On a 44.1 kHz device the corner is 0.45 of the rate,
/// 19 845 Hz: 3 dB down there, not at 20 kHz. A rate just above 40 kHz would have its corner
/// at 0.45 of it too (18 kHz at 40 001 Hz, and no filter at all at 40 000 Hz); no device
/// opens at one, the nearest being 32 and 44.1 kHz.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BandTop {
    sections: [(Coeffs, Svf); 4],
}

impl BandTop {
    /// The low-pass for a device at `rate`; `None` where half the rate is the band's top or
    /// under it.
    pub(crate) fn new(rate: f64) -> Option<BandTop> {
        (rate / 2.0 > BAND_TOP).then(|| BandTop {
            sections: BAND_QS.map(|q| (Coeffs::new(BAND_TOP, q, rate), Svf::default())),
        })
    }

    pub(crate) fn tick(&mut self, mut x: f64) -> f64 {
        for (coeffs, svf) in &mut self.sections {
            x = svf.tick(coeffs, x).0;
        }
        x
    }
}

/// The DC blocker's corner, in Hz.
pub(crate) const DC_HZ: f64 = 30.0;

/// The sound's DC blocker: a one-pole high-pass at [`DC_HZ`], the trapezoidal integrator again
/// (Zavalishin, *The Art of VA Filter Design*, the one-pole section), so it is 3 dB down at
/// 30 Hz at every device rate and passes the top of the band untouched.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DcBlocker {
    /// `g / (1 + g)`.
    share: f64,
    state: f64,
}

impl DcBlocker {
    pub(crate) fn new(rate: f64) -> DcBlocker {
        let g = warp(DC_HZ, rate);
        DcBlocker {
            share: g / (1.0 + g),
            state: 0.0,
        }
    }

    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        let v = (x - self.state) * self.share;
        let low = v + self.state;
        self.state = flush(low + v);
        x - low
    }
}
