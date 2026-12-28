//! A filter that changes 800 times a second, laid on a voice after it is made: what a consonant
//! does to it is too quick for the voice's own frames.

use alloc::vec;
use alloc::vec::Vec;

use crate::sound::{HOP, bells};
use crate::transform::Halves;

const STEP: usize = HOP / 4;
const GAINS: usize = HALF + 1;
const HALF: usize = 256;
/// Samples a filter is laid over.
const SPAN: usize = 2 * HALF;
/// Steps from the middle of a filter to the newest sample: the least whole number that covers half
/// a span.
const AFTER: usize = HALF.div_ceil(STEP);
/// Samples kept.
const KEPT: usize = HALF + AFTER * STEP;

/// Tables, and room for a step's work: one for each thread, for any voice's [`Filter`].
#[derive(Debug)]
pub struct Sieve {
    transform: Halves<HALF>,
    window: Vec<f32>,
    lap: Vec<f32>,
    samples: [f32; SPAN],
    re: [f32; GAINS],
    im: [f32; GAINS],
}

impl Default for Sieve {
    fn default() -> Self {
        Self::new()
    }
}

impl Sieve {
    /// Makes the tables.
    #[must_use]
    pub fn new() -> Self {
        let (window, lap) = bells(SPAN, STEP);
        Self {
            transform: Halves::new(),
            window,
            lap,
            samples: [0.0; SPAN],
            re: [0.0; GAINS],
            im: [0.0; GAINS],
        }
    }
}

/// One voice on its way through a filter.
#[derive(Debug)]
pub struct Filter {
    /// The newest sample last.
    past: Vec<f32>,
    /// What sounds already of the samples to come.
    out: Vec<f32>,
}

impl Default for Filter {
    fn default() -> Self {
        Self::new()
    }
}

impl Filter {
    /// Samples from one filter to the next.
    pub const STEP: usize = STEP;
    /// Frequencies of a filter, even from 0 to half the rate.
    pub const GAINS: usize = GAINS;
    /// How many samples behind it gives them.
    pub const LATE: usize = KEPT - STEP;
    /// How many samples the middle of a filter lies before the end of the step it is given with.
    pub const MIDDLE: usize = AFTER * STEP;

    /// Before the first sample.
    #[must_use]
    pub fn new() -> Self {
        Self {
            past: vec![0.0; KEPT],
            out: vec![0.0; SPAN],
        }
    }

    /// Forgets what sounds already of the samples to come.
    pub(crate) fn silence(&mut self) {
        self.out.fill(0.0);
    }

    /// Takes the next samples and gives those [`Filter::LATE`] before them in their place. `gains`
    /// is the filter whose middle lies [`Filter::MIDDLE`] before the end of the new ones, or `None`
    /// where it changes nothing, which costs less than a tenth as much.
    ///
    /// It checks no number: one that is none sounds on for 12 ms, so a [`crate::Limiter`] belongs
    /// behind it.
    pub fn pass(
        &mut self,
        sound: &mut [f32; STEP],
        gains: Option<&[f32; GAINS]>,
        sieve: &mut Sieve,
    ) {
        self.past.copy_within(STEP.., 0);
        self.past[KEPT - STEP..].copy_from_slice(sound);
        let Sieve {
            transform,
            window,
            lap,
            samples,
            re,
            im,
        } = sieve;
        let span = samples.iter_mut().zip(&self.past).zip(&*window);
        span.for_each(|((x, past), w)| *x = past * w);
        if let Some(gains) = gains {
            transform.forward(samples, re, im);
            for ((re, im), gain) in re.iter_mut().zip(&mut *im).zip(gains) {
                *re *= gain;
                *im *= gain;
            }
            transform.back(re, im, samples);
        }
        let span = self.out.iter_mut().zip(&*samples).zip(&*lap);
        span.for_each(|((out, x), lap)| *out += x * lap);
        sound.copy_from_slice(&self.out[..STEP]);
        self.out.copy_within(STEP.., 0);
        self.out[SPAN - STEP..].fill(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curves::sin_cos;
    use crate::sound::RATE;
    use crate::test_support::{hash, made_up};

    type Gains = [f32; GAINS];

    /// A sound through filters, one for each step, the first with its middle on the first sample;
    /// not late.
    fn filtered(sound: &[f32], gains: impl Fn(usize) -> Option<Gains>) -> Vec<f32> {
        let (mut filter, mut sieve) = (Filter::new(), Sieve::new());
        let mut all = sound.to_vec();
        all.resize((sound.len() + Filter::LATE).next_multiple_of(STEP), 0.0);
        let (steps, _) = all.as_chunks_mut::<STEP>();
        for (k, step) in steps.iter_mut().enumerate() {
            let gains = (k + 1).checked_sub(AFTER).and_then(&gains);
            filter.pass(step, gains.as_ref(), &mut sieve);
        }
        all[Filter::LATE..][..sound.len()].to_vec()
    }

    #[test]
    fn a_filter_of_ones_changes_nothing_nor_does_none() {
        let sound = made_up(3000, 1);
        for gains in [None, Some([1.0; GAINS])] {
            let same = filtered(&sound, |_| gains);
            let off = same.iter().zip(&sound).map(|(a, b)| (a - b).abs());
            assert!(off.fold(0.0, f32::max) < 1e-6);
        }
    }

    #[test]
    fn it_does_what_the_sums_written_out_do() {
        // Every filter another, none of it 0 or 1, and at every fourth step none.
        let gains = |step: usize| {
            let gain = |k| 0.3 + ((k + 3 * step) % 100) as f32 / 50.0;
            (step % 4 != 3).then(|| core::array::from_fn(gain))
        };
        let sound = made_up(500, 1);
        let turn = |i: usize| (core::f64::consts::TAU * (i % SPAN) as f64 / SPAN as f64).sin_cos();
        let bell = |i: usize| 0.5 - 0.5 * turn(i).1;
        let (mut sure, mut over) = (vec![0.0; sound.len()], vec![0.0; sound.len()]);
        // The first middles lie before the sound, where no filter was given.
        for step in 0..20 {
            let gains: Gains = (step >= AFTER)
                .then(|| gains(step - AFTER))
                .flatten()
                .unwrap_or([1.0; GAINS]);
            // The place in the sound of a place in the span.
            let place = |i: usize| (step * STEP + i).checked_sub(AFTER * STEP + HALF);
            let given = |i| {
                place(i)
                    .and_then(|at| sound.get(at))
                    .map_or(0.0, |x| f64::from(*x))
            };
            let mut made = [0.0; SPAN];
            for (k, gain) in gains.iter().enumerate() {
                let (mut re, mut im) = (0.0, 0.0);
                for i in 0..SPAN {
                    let (s, c) = turn(i * k);
                    re += given(i) * bell(i) * c;
                    im -= given(i) * bell(i) * s;
                }
                // All but the first and the last frequency stand for two.
                let count = if k % HALF == 0 { 1.0 } else { 2.0 };
                let gain = f64::from(*gain) * count / SPAN as f64;
                for (i, made) in made.iter_mut().enumerate() {
                    let (s, c) = turn(i * k);
                    *made += gain * (re * c - im * s);
                }
            }
            for (i, made) in made.iter().enumerate() {
                if let Some(at) = place(i).filter(|at| *at < sound.len()) {
                    sure[at] += made * bell(i);
                    over[at] += bell(i) * bell(i);
                }
            }
        }
        for (i, made) in filtered(&sound, gains).iter().enumerate() {
            let sure = sure[i] / over[i];
            assert!(
                (f64::from(*made) - sure).abs() < 1e-5,
                "{i}: {made} for {sure}"
            );
        }
    }

    #[test]
    fn it_acts_at_its_time_and_on_its_frequencies() {
        // Two sines; from the middle on the higher one goes.
        let turns = |hertz: f32, i: usize| sin_cos(hertz * i as f32 / RATE as f32).0;
        let bin = RATE as f32 / SPAN as f32;
        let (low, high) = (10.0 * bin, 100.0 * bin);
        let sound: Vec<f32> = (0..8800).map(|i| turns(low, i) + turns(high, i)).collect();
        let dark = core::array::from_fn(|k| if k < 50 { 1.0 } else { 0.0 });
        let made = filtered(&sound, |step| (step >= 80).then_some(dark));
        for (i, made) in made.iter().enumerate() {
            let sure = match i {
                0..4100 => sound[i],
                // Not to the end, where the sound breaks off.
                4700..8500 => turns(low, i),
                _ => continue,
            };
            assert!((made - sure).abs() < 1e-3, "{i}: {made} for {sure}");
        }
        // Half way at the first dark filter's middle, less half a step.
        let left = |i: usize| (made[i] - turns(low, i)).abs();
        let height = |at: usize| (at - 20..at + 20).map(left).fold(0.0, f32::max);
        let half = height(80 * STEP - STEP / 2);
        assert!((0.4..0.6).contains(&half), "{half}");
    }

    #[test]
    fn the_same_bits_everywhere() {
        let gains = |step: usize| core::array::from_fn(|k| ((k + 3 * step) % 100) as f32 / 50.0);
        let hash = hash(&filtered(&made_up(3000, 1), |step| Some(gains(step))));
        assert_eq!(hash, 0xff1c_9312_7898_8583, "{hash:#x}");
    }
}
