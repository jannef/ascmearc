//! The last guard before a voice is mixed: no moment far louder than the singer's middle.

use alloc::collections::VecDeque;

use crate::sound::RATE;

/// dB over the middle that the mean of 0.1 s may have. Real singers' loudest lies 9.5 over it in
/// half of their recordings and 18 in one of twenty.
const LOUD: f32 = 16.0;
/// dB over the middle that a sample may have; real ones' 17 and 25.
const PEAK: f32 = 23.0;
/// Samples to either side of one whose mean power is its loudness.
const ABOUT: usize = RATE as usize / 20;
/// Samples the gain takes to come down before a moment that is too loud.
const NEAR: usize = RATE as usize / 200;
/// Samples the gain's least and its mean are taken over.
const SPAN: usize = 2 * NEAR + 1;

/// Turns a voice down where it is too loud, and nowhere else.
#[derive(Clone, Debug)]
pub struct Limiter {
    /// The mean power allowed, and the height of a sample.
    most: (f32, f32),
    /// The newest last.
    samples: VecDeque<f32>,
    power: f64,
    /// Samples that have come.
    count: usize,
    /// The gains that may yet be the least of [`SPAN`], and when they came, falling.
    gains: VecDeque<(usize, f32)>,
    /// The last [`SPAN`] leasts, and their sum.
    leasts: VecDeque<f32>,
    sum: f64,
}

impl Limiter {
    /// How many samples behind it gives them.
    pub const LATE: usize = ABOUT + 2 * NEAR;

    /// For a singer whose notes' middle loudness is `middle`: ten times the logarithm of the
    /// samples' mean square.
    #[must_use]
    pub fn new(middle: f32) -> Self {
        let power = |db: f32| libm::powf(10.0, (middle + db) / 10.0);
        Self {
            most: (power(LOUD), libm::sqrtf(power(PEAK))),
            samples: core::iter::repeat_n(0.0, 2 * ABOUT + 1).collect(),
            power: 0.0,
            count: 0,
            gains: VecDeque::with_capacity(SPAN + 1),
            leasts: core::iter::repeat_n(1.0, SPAN).collect(),
            sum: SPAN as f64,
        }
    }

    /// Gives the samples [`Limiter::LATE`] behind in the place of the next ones.
    pub fn limit(&mut self, sound: &mut [f32]) {
        for sample in sound {
            // A greater one would leave its rounding in the sum of the powers for good.
            let sane = sample.clamp(-16.0, 16.0);
            *sample = self.next(if sane.is_nan() { 0.0 } else { sane });
        }
    }

    fn next(&mut self, new: f32) -> f32 {
        let square = |x: f32| f64::from(x) * f64::from(x);
        self.samples.push_back(new);
        let old = self.samples.pop_front().unwrap_or(0.0);
        self.power += square(new) - square(old);

        let mean = (self.power / self.samples.len() as f64) as f32;
        let height = self.samples[ABOUT].abs();
        let mut gain = 1.0_f32;
        if mean > self.most.0 {
            gain = libm::sqrtf(self.most.0 / mean);
        }
        if height * gain > self.most.1 {
            gain = self.most.1 / height;
        }

        while self.gains.back().is_some_and(|(_, last)| *last >= gain) {
            self.gains.pop_back();
        }
        self.gains.push_back((self.count, gain));
        if self.gains[0].0 + SPAN <= self.count {
            self.gains.pop_front();
        }
        self.count += 1;
        let least = self.gains[0].1;
        self.leasts.push_back(least);
        let last = self.leasts.pop_front().unwrap_or(1.0);
        self.sum += f64::from(least) - f64::from(last);
        self.samples[ABOUT - 2 * NEAR] * (self.sum / SPAN as f64) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{hash, made_up};
    use alloc::vec::Vec;

    /// Noise around −40 dB with a second of it `over` dB louder, and one click.
    fn sound(over: f32) -> Vec<f32> {
        let mut sound = made_up(3 * RATE as usize, 1);
        for (i, x) in sound.iter_mut().enumerate() {
            let loud = (RATE as usize..2 * RATE as usize).contains(&i);
            *x *= 0.017_32
                * if loud {
                    10.0_f32.powf(over / 20.0)
                } else {
                    1.0
                };
        }
        sound
    }

    fn limited(mut sound: Vec<f32>, some: usize) -> Vec<f32> {
        sound.resize(sound.len() + Limiter::LATE, 0.0);
        let mut limiter = Limiter::new(-40.0);
        sound.chunks_mut(some).for_each(|some| limiter.limit(some));
        sound.split_off(Limiter::LATE)
    }

    #[test]
    fn what_is_not_too_loud_passes_untouched() {
        assert_eq!(limited(sound(15.0), 220), sound(15.0));
    }

    #[test]
    fn what_is_too_loud_is_held_to_the_bounds_and_the_rest_is_left() {
        let mut given = sound(30.0);
        given[RATE as usize / 2] = 1.0;
        let held = limited(given.clone(), 220);
        let loudest = held.windows(2 * ABOUT + 1).step_by(100);
        let loudest = loudest.map(|x| x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32);
        let loudest = 10.0 * loudest.fold(0.0, f32::max).log10() + 40.0;
        // A little over the bound where it leaps up: the gain is still on its way down.
        assert!(
            (15.5..17.0).contains(&loudest),
            "{loudest} dB over the middle"
        );
        let click = 20.0 * held[RATE as usize / 2].log10() + 40.0;
        assert!((22.9..23.01).contains(&click), "{click} dB over the middle");
        assert_eq!(held[..RATE as usize / 4], given[..RATE as usize / 4]);
        let end = 5 * RATE as usize / 2;
        assert_eq!(held[end..], given[end..]);
    }

    #[test]
    fn after_a_sample_that_makes_no_sense_it_holds_as_before() {
        let sure = limited(sound(30.0), 220);
        for wrong in [f32::NAN, f32::INFINITY, f32::MAX] {
            let mut given = sound(30.0);
            given[RATE as usize / 2] = wrong;
            let held = limited(given, 220);
            assert!(held.iter().all(|x| x.abs() < 1.0), "{wrong}");
            let mut later = held.iter().zip(&sure).skip(RATE as usize);
            assert!(later.all(|(a, b)| (a - b).abs() < 1e-6), "{wrong}");
        }
    }

    #[test]
    fn the_same_bits_however_many_samples_come_at_once() {
        for some in [1, 220, 5000] {
            let hash = hash(&limited(sound(25.0), some));
            assert_eq!(
                hash, 0xabbf_e6f2_e5df_c00d,
                "{some} samples at once: {hash:#x}"
            );
        }
    }
}
