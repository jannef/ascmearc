//! A layer's formants (docs/design/synth-orchestra/brass-winds.md): up to
//! [`MAX_FORMANTS`] peaking filters in a row, after the layer's low-pass and high-pass. Each
//! is the state-variable filter's bell (Simper, "Linear Trapezoidal Integrated State Variable
//! Filter With Low Noise Optimisation", Cytomic, 2013: the bell's `m` terms):
//!
//! ```text
//! A = 10^(gain / 40);  k = 1 / (Q A);  out = x + k (A² − 1) v1
//! ```
//!
//! which is `x` far from `freq` and `A²` (`gain` dB) at it, a dip for a gain below 0. A
//! formant's frequency is written in hertz and stays there, whatever note plays: it is the
//! instrument's body, not its pitch (music §9.2). Its coefficients are worked once.
//!
//! A formant whose frequency is near the top of what the device's rate carries is faded toward
//! 0 dB, and one past it is flat ([`near_top`]): it is never moved down into the band at its
//! full strength.

use crate::filter::{Coeffs, Svf, near_top};
use crate::sound::{Formant, MAX_FORMANTS};

/// One peak: its coefficients, its `k (A² − 1)`, and its state.
#[derive(Clone, Copy, Debug)]
struct Peak {
    coeffs: Coeffs,
    m1: f64,
    svf: Svf,
}

impl Peak {
    fn new(formant: &Formant, rate: f64) -> Peak {
        let gain = formant.gain * near_top(formant.freq, rate);
        let a = libm::pow(10.0, gain / 40.0);
        let q = formant.q * a;
        Peak {
            coeffs: Coeffs::new(formant.freq, q, rate),
            m1: (1.0 / q) * (a * a - 1.0),
            svf: Svf::default(),
        }
    }
}

/// A layer's formants, sounding.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Formants {
    peaks: [Option<Peak>; MAX_FORMANTS],
}

impl Formants {
    /// The layer's `formants` on a device at `rate`; `None` when it has none.
    pub(crate) fn new(formants: &[Option<Formant>; MAX_FORMANTS], rate: f64) -> Option<Formants> {
        formants.iter().any(Option::is_some).then(|| Formants {
            peaks: formants.map(|formant| formant.map(|formant| Peak::new(&formant, rate))),
        })
    }

    /// `x` through every peak, in the written order.
    pub(crate) fn tick(&mut self, mut x: f64) -> f64 {
        for peak in self.peaks.iter_mut().flatten() {
            x += peak.m1 * peak.svf.band(&peak.coeffs, x);
        }
        x
    }

    pub(crate) fn quiet(&self) -> bool {
        self.peaks.iter().flatten().all(|peak| peak.svf.quiet())
    }
}
