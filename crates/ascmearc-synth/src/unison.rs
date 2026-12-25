//! A layer's oscillator in unison: `voices` copies of the same band-limited wave (`osc.rs`), a
//! little apart in pitch, added.
//!
//! - **The pitches** are spread evenly over `detune` cents around the written one, the
//!   lowest copy `detune / 2` under it and the highest as far over: `2^(c / 1200)` times the
//!   layer's pitch, `c` from `−detune / 2` to `detune / 2`. Their mean in cents is the written
//!   pitch, so the section is in tune.
//! - **The starts** are drawn from the layer's seed: each copy begins at its own share of a
//!   cycle, up to `phase` (0: all at zero, together, a swell of beating at the start).
//! - **The sum is as loud as one copy**: each is times `1 / √voices`, since copies at drawn
//!   phases and other pitches add in power.
//! - **The spread** gives copy `k` the pan `spread × (2k / (voices − 1) − 1)`, the lowest to
//!   the left, at constant power (the layer's own pan's law, `voice.rs`). A spread layer has
//!   two lanes (`lanes.rs`): each copy is made once and added into each lane at its pan's gain
//!   there, and the layer's filters and rough stages run on each lane's sum. A layer with no
//!   spread has one lane, every copy at its plain share.
//!
//! Each copy is the oscillator's own code, its own phase accumulator and its own correction's
//! reach and fade, so a copy is bit for bit the wave a layer of its pitch would make. The
//! cost is the oscillator's, times `voices`.

use crate::noise::{Rng, TURN};
use crate::osc;
use crate::sound::{Layer, Unison, Wave};

/// Whether `layer`'s copies are spread across the two ears: it renders two lanes.
pub(crate) fn spread(layer: &Layer) -> bool {
    layer.unison.is_some_and(|unison| unison.spread != 0.0)
}

/// The copies of a layer's oscillator.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Copies {
    count: usize,
    /// Each copy's pitch over the layer's.
    ratios: [f64; Unison::MOST],
    /// Each copy's start, as a share of a cycle.
    starts: [f64; Unison::MOST],
    /// Each copy's phase, as a share of 2³².
    phases: [u32; Unison::MOST],
    /// Each copy's gain in one lane: `1 / √voices`.
    gains: [f64; Unison::MOST],
    /// Each copy's gains in two lanes, left and right: `1 / √voices` times its pan's.
    sides: [[f64; 2]; Unison::MOST],
}

impl Copies {
    /// The copies `unison` asks for, their starts drawn from `rng`.
    pub(crate) fn new(unison: &Unison, mut rng: Rng) -> Copies {
        let count = (unison.voices as usize).clamp(1, Unison::MOST);
        let mut copies = Copies {
            count,
            ratios: [1.0; Unison::MOST],
            starts: [0.0; Unison::MOST],
            phases: [0; Unison::MOST],
            gains: [0.0; Unison::MOST],
            sides: [[0.0; 2]; Unison::MOST],
        };
        let last = (count - 1).max(1) as f64;
        let scale = 1.0 / libm::sqrt(count as f64);
        for copy in 0..count {
            // −1 for the lowest copy, 1 for the highest.
            let place = if count == 1 {
                0.0
            } else {
                2.0 * copy as f64 / last - 1.0
            };
            copies.ratios[copy] = libm::exp2(place * unison.detune / 2400.0);
            // `unit` is −1 to 1: a share of 0 to `phase`.
            copies.starts[copy] = 0.5 * (rng.unit() + 1.0) * unison.phase;
            let (left, right) = crate::voice::pan_gains(place * unison.spread);
            copies.gains[copy] = scale;
            copies.sides[copy] = [scale * left, scale * right];
        }
        copies
    }

    /// Copy `copy`'s gain in lane `lane` of `N`.
    fn gain<const N: usize>(&self, copy: usize, lane: usize) -> f64 {
        if N == 1 {
            self.gains[copy]
        } else {
            self.sides[copy][lane]
        }
    }

    /// Each copy begins where it would be `turns` cycles of the layer's opening pitch in, from
    /// its start.
    pub(crate) fn start(&mut self, turns: f64) {
        for copy in 0..self.count {
            let turns = turns * self.ratios[copy] + self.starts[copy];
            self.phases[copy] = ((turns - libm::floor(turns)) * TURN) as u32;
        }
    }

    /// The copies' sum in each of `N` lanes (one, or left and right) at the layer's step `step`
    /// (its pitch over `rate`), a pulse at `duty`, a
    /// glottal one also as round as `round`.
    #[inline(always)]
    pub(crate) fn lanes<const N: usize>(
        &mut self,
        wave: Wave,
        step: f64,
        rate: f64,
        (duty, round): (f64, f64),
    ) -> [f64; N] {
        let mut sum = [0.0; N];
        for copy in 0..self.count {
            let step = step * self.ratios[copy];
            let reach = osc::reach(step, rate);
            let fade = osc::fade(step);
            let phase = f64::from(self.phases[copy]) / TURN;
            self.phases[copy] = self.phases[copy].wrapping_add((step * TURN) as u32);
            if fade == 0.0 {
                continue;
            }
            let width = reach * step;
            let value = match wave {
                Wave::Sine => osc::sine(phase),
                Wave::Triangle => osc::triangle(phase, width),
                Wave::Saw => osc::saw(phase, width),
                Wave::Glottal => osc::glottal(phase, width, (duty, round)),
                _ => osc::pulse(phase, width, duty),
            };
            for (lane, sum) in sum.iter_mut().enumerate() {
                *sum += self.gain::<N>(copy, lane) * fade * value;
            }
        }
        sum
    }
}
