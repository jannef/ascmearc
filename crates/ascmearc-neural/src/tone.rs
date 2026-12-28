//! What is put on an instrument to change its tone, as a mute on the strings' bridge: how much less, or
//! more, of each frequency comes out of it.

use alloc::vec::Vec;

use crate::sound::{DB, RATE};
use crate::transform::{BINS, SIZE};

/// A change of an instrument's tone: a strength for each frequency, laid on the partials and on the
/// breath alike before they sound ([`Voice::toned`](crate::Voice::toned)).
#[derive(Clone, Debug, PartialEq)]
pub struct Tone(Vec<f32>);

impl Tone {
    /// Of peaking filters, each its hertz, its dB there, and its Q: the strengths of
    /// `(s² + s A / Q + 1) / (s² + s / (A Q) + 1)` with `A = 10^(dB / 40)`, one on the other.
    #[must_use]
    pub fn new(bells: impl IntoIterator<Item = [f64; 3]>) -> Self {
        let mut curve = [0.0; BINS];
        for [hertz, gain, q] in bells {
            let a = libm::pow(10.0, gain / 40.0);
            for (bin, curve) in curve.iter_mut().enumerate() {
                let x = bin as f64 * f64::from(RATE) / SIZE as f64 / hertz;
                let (off, wide) = ((1.0 - x * x) * (1.0 - x * x), x * x / (q * q));
                *curve += 0.5 * libm::log((off + wide * a * a) / (off + wide / (a * a)));
            }
        }
        Self(curve.iter().map(|x| *x as f32).collect())
    }

    /// dB at `hertz`.
    #[must_use]
    pub fn at(&self, hertz: f32) -> f32 {
        let bin = libm::roundf(hertz * SIZE as f32 / RATE as f32) as usize;
        self.0[bin.min(BINS - 1)] / DB
    }

    /// Adds it to a curve, for each bin a logarithm.
    pub(crate) fn draw(&self, curve: &mut [f32; BINS]) {
        curve
            .iter_mut()
            .zip(&self.0)
            .for_each(|(curve, tone)| *curve += tone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bell_is_its_gain_at_its_middle_and_nothing_far_away() {
        let one = Tone::new([[2700.0, -12.0, 1.0]]);
        assert!((one.at(2700.0) + 12.0).abs() < 0.01);
        assert!(one.at(100.0).abs() < 0.05 && one.at(20_000.0).abs() < 0.5);
        let two = Tone::new([[2700.0, -12.0, 1.0], [900.0, 4.0, 2.0]]);
        let more = two.at(900.0) - one.at(900.0);
        assert!((more - 4.0).abs() < 0.02, "{more}");
    }
}
