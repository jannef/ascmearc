//! From the networks' sample rate to a piece's: each new sample a sum over the old ones about it,
//! under a windowed sinc.

use alloc::vec::Vec;
use core::f64::consts::PI;

/// Zeros of the sinc to either side.
const ZEROS: f64 = 16.0;
/// What is kept of the narrower rate's band: up to here half the strength.
const KEPT: f64 = 0.95;
/// The most places between two old samples for which weights are worked out; others take the nearest
/// before them.
const PLACES: i64 = 1024;

/// The weights for a change from one rate to another. Places in the old sound are counted in
/// **steps**, of which an old sample is as many as [`Resampler::whole`] and a new one
/// [`Resampler::stride`]: both whole, so nothing drifts.
#[derive(Clone, Debug)]
pub(crate) struct Resampler {
    from: u32,
    whole: i64,
    stride: i64,
    /// Old samples to either side.
    half: usize,
    places: i64,
    /// `2 * half` for each place.
    weights: Vec<f32>,
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        let (mut a, mut b) = (from, to);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let (whole, stride) = (i64::from(to / a), i64::from(from / a));
        let band = KEPT * f64::from(to).min(from.into()) / f64::from(from);
        let half = libm::ceil(ZEROS / band) as usize;
        let places = whole.min(PLACES);
        let mut weights = Vec::with_capacity(places as usize * 2 * half);
        for place in 0..places {
            let one = |k: usize| {
                let away = k as f64 + 1.0 - half as f64 - place as f64 / places as f64;
                let x = PI * band * away;
                let sinc = if x == 0.0 { 1.0 } else { libm::sin(x) / x };
                sinc * (0.5 + 0.5 * libm::cos(PI * away / half as f64))
            };
            let row: Vec<f64> = (0..2 * half).map(one).collect();
            let sum: f64 = row.iter().sum();
            weights.extend(row.iter().map(|w| (w / sum) as f32));
        }
        Self {
            from,
            whole,
            stride,
            half,
            places,
            weights,
        }
    }

    /// Steps from one new sample to the next.
    pub fn stride(&self) -> i64 {
        self.stride
    }

    /// The steps nearest to so many seconds.
    pub fn steps(&self, seconds: f64) -> i64 {
        libm::round(seconds * f64::from(self.from) * self.whole as f64) as i64
    }

    /// How many old samples the new one at `step` needs.
    pub fn needs(&self, step: i64) -> i64 {
        step.div_euclid(self.whole) + self.half as i64 + 1
    }

    /// The steps of so many old samples.
    pub fn old(&self, samples: usize) -> i64 {
        samples as i64 * self.whole
    }

    /// How many old samples from the first on no new one at `step` or later needs.
    pub fn passed(&self, step: i64) -> usize {
        (step.div_euclid(self.whole) + 1 - self.half as i64).max(0) as usize
    }

    /// The first new sample that hears nothing of a sound of so many old ones, whose first lies `first`
    /// steps from the new ones' own.
    pub fn after(&self, first: i64, samples: usize) -> i64 {
        (first + (samples + self.half) as i64 * self.whole).div_euclid(self.stride) + 1
    }

    /// The new sample at `step` of `sound`, which is silence before its beginning and after its end.
    pub fn sample(&self, sound: &[f32], step: i64) -> f32 {
        let place = step.rem_euclid(self.whole) * self.places / self.whole;
        let row = &self.weights[place as usize * 2 * self.half..][..2 * self.half];
        let begin = step.div_euclid(self.whole) + 1 - self.half as i64;
        if let Ok(begin) = usize::try_from(begin)
            && let Some(old) = sound.get(begin..begin + row.len())
        {
            return old.iter().zip(row).map(|(old, weight)| old * weight).sum();
        }
        let old = |k: usize| {
            usize::try_from(begin + k as i64)
                .ok()
                .and_then(|k| sound.get(k))
        };
        let each = row.iter().enumerate();
        each.map(|(k, weight)| old(k).map_or(0.0, |old| old * weight))
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tone keeps its pitch, its strength, and its place, whatever the two rates.
    #[test]
    fn a_tone_stays_what_it_is() {
        let tone = |hertz: f64, seconds: f64| libm::sin(2.0 * PI * hertz * seconds);
        for to in [48_000, 44_100, 96_000, 24_000, 11_025, 44_099] {
            let resampler = Resampler::new(44_100, to);
            for hertz in [100.0, 3000.0, 0.4 * f64::from(to.min(40_000))] {
                let old: Vec<f32> = (0..44_100)
                    .map(|k| tone(hertz, f64::from(k) / 44_100.0) as f32)
                    .collect();
                // From a tenth of a second in.
                let first = resampler.steps(0.1);
                for k in 0..to / 2 {
                    let step = first + i64::from(k) * resampler.stride();
                    let sure = tone(hertz, step as f64 / resampler.steps(1.0) as f64);
                    let off = (f64::from(resampler.sample(&old, step)) - sure).abs();
                    assert!(off < 3e-3, "{hertz} Hz at {to}, {k}: {off}");
                }
            }
        }
    }

    /// What lies above the new rate's band does not come back as another tone.
    #[test]
    fn what_a_lower_rate_cannot_hold_is_gone() {
        let resampler = Resampler::new(44_100, 24_000);
        let old: Vec<f32> = (0..8000)
            .map(|k| libm::sin(2.0 * PI * 15_000.0 * f64::from(k) / 44_100.0) as f32)
            .collect();
        for k in 100..4000 {
            assert!(resampler.sample(&old, k * resampler.stride()).abs() < 3e-3);
        }
    }

    /// What it says it needs is all it looks at, and after what it says is the end all is silent.
    #[test]
    fn it_knows_what_it_needs() {
        for to in [48_000, 44_100, 22_050] {
            let resampler = Resampler::new(44_100, to);
            let (old, first) = (vec![1.0; 500], resampler.steps(0.001));
            for k in 0..400 {
                let step = first + k * resampler.stride();
                let needs = resampler.needs(step).clamp(0, 500) as usize;
                assert_eq!(
                    resampler.sample(&old[..needs], step),
                    resampler.sample(&old, step)
                );
            }
            let end = resampler.after(-first, 500);
            let at = |k: i64| resampler.sample(&old, k * resampler.stride() + first);
            assert_eq!(at(end), 0.0);
            assert_ne!(at(end - 3), 0.0);
        }
    }
}
