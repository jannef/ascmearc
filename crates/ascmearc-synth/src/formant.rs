//! A layer's formants: up to [`FORMANT_PLACES`] peaking filters in a row, after the layer's low-pass
//! and high-pass. Each is the state-variable filter's bell (Simper, "Linear Trapezoidal Integrated
//! State Variable Filter With Low Noise Optimisation", Cytomic, 2013: the bell's `m` terms):
//!
//! ```text
//! A = 10^(gain / 40);  k = 1 / (Q A);  out = x + k (A² − 1) v1
//! ```
//!
//! which is `x` far from `freq` and `A²` (`gain` dB) at it, a dip for a gain below 0. A formant's
//! frequency is written in hertz and stays there, whatever note plays: it is the instrument's body,
//! not its pitch. Its coefficients are worked once.
//!
//! A formant whose frequency is near the top of what the device's rate carries is faded toward
//! 0 dB, and one past it is flat ([`near_top`]): it is never moved down into the band at its
//! full strength.

use crate::filter::{Coeffs, Svf, near_top};
use crate::sound::{FORMANT_PLACES, Formant};

/// One peak: its coefficients, its `k (A² − 1)`, and a state for each of `N` lanes.
#[derive(Clone, Copy, Debug)]
struct Peak<const N: usize> {
    coeffs: Coeffs,
    m1: f64,
    svf: [Svf; N],
}

impl<const N: usize> Peak<N> {
    fn new(formant: &Formant, rate: f64) -> Peak<N> {
        let gain = formant.gain * near_top(formant.freq, rate);
        let a = libm::pow(10.0, gain / 40.0);
        let q = formant.q * a;
        Peak {
            coeffs: Coeffs::new(formant.freq, q, rate),
            m1: (1.0 / q) * (a * a - 1.0),
            svf: [Svf::default(); N],
        }
    }
}

/// A layer's formants, sounding, over `N` lanes (`lanes.rs`), the first `count` places.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Formants<const N: usize = 1> {
    peaks: [Option<Peak<N>>; FORMANT_PLACES],
    count: usize,
}

impl<const N: usize> Formants<N> {
    /// The layer's `formants` on a device at `rate`; `None` when it has none.
    pub(crate) fn new(
        formants: &[Option<Formant>; FORMANT_PLACES],
        rate: f64,
    ) -> Option<Formants<N>> {
        let count = formants.iter().rposition(Option::is_some)? + 1;
        Some(Formants {
            count,
            peaks: formants.map(|formant| formant.map(|formant| Peak::new(&formant, rate))),
        })
    }

    /// Each lane through every peak in place (`Filter::lanes`), in the written order.
    pub(crate) fn lanes(&mut self, x: &mut [f64; N]) {
        for peak in self.peaks[..self.count].iter_mut().flatten() {
            for (lane, svf) in x.iter_mut().zip(&mut peak.svf) {
                *lane += peak.m1 * svf.band(&peak.coeffs, *lane);
            }
        }
    }

    pub(crate) fn quiet(&self) -> bool {
        (self.peaks.iter().flatten()).all(|peak| peak.svf.iter().all(Svf::quiet))
    }
}

#[cfg(test)]
impl Formants {
    /// `x` through every peak: the one lane's [`Formants::lanes`].
    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        let mut lanes = [x];
        self.lanes(&mut lanes);
        lanes[0]
    }
}
