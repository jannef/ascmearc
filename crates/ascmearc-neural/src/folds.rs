//! How the noise of a voice's breath swells with its folds, once a turn: as in trained singers' held and
//! sung notes, where what does not come again from one turn to the next is strongest as the folds shut, in every
//! band from 1.4 to 13 kHz. A noise that does not is heard beside the voice, as a hiss of its own.
//!
//! A network that is taught by the strengths of its sound cannot learn it: they are the same without. One that
//! has learned it needs none of this: then this file goes, with [`Singer::beating`](crate::Singer::beating).

use crate::chance::Chance;
use crate::curves::{exp, sin_cos, smooth};

/// Of a turn from its beginning on, where the noise is strongest: with the pulse that the voice's own sound has.
const SHUT: f32 = 0.71;
/// How deep it swells at so many hertz, 2 for one sharp pulse a turn: less by so much with each octave, and
/// from the least on to the most.
const AT: f32 = 130.0;
const DEEP: [f32; 2] = [1.25, 0.34];
const BOUNDS: [f32; 2] = [0.3, 1.25];
/// The most of these that are the depth of the curve in [`swell`] alone.
const ALONE: f32 = 1.395;
/// The depth goes this share up and down, and is another after so many turns: people's is, from note to note.
const WANDERS: f32 = 0.45;
const TURNS: f32 = 40.0;

/// The strength of a noise at a place in the turn, against its mean: `depth` of [`deep`].
pub(crate) fn swell(turn: f32, depth: f32) -> f32 {
    let from = turn - SHUT;
    let (_, cos) = sin_cos(from - libm::roundf(from));
    // Over a turn the mean of exp(2 cos) is 2.2796: the power stays.
    libm::sqrtf(1.0 - depth + depth * exp(2.0 * cos) * (1.0 / 2.279_585))
}

/// The share of the noise that comes in the swelling, 0 to 1, at a pitch.
pub(crate) fn deep(hertz: f32, wander: f32) -> f32 {
    let deep = DEEP[0] - DEEP[1] * libm::log2f(hertz / AT);
    (deep.clamp(BOUNDS[0], BOUNDS[1]) * wander / ALONE).clamp(0.0, 1.0)
}

/// How the depth wanders.
#[derive(Clone, Debug)]
pub(crate) struct Wander {
    chance: Chance,
    /// From one value to the next, and how far it has come.
    from: f32,
    to: f32,
    come: f32,
}

impl Wander {
    pub(crate) fn new(mut chance: Chance) -> Self {
        let [from, to] = [(); 2].map(|()| chance.even());
        Self {
            chance,
            from,
            to,
            come: 0.0,
        }
    }

    /// What the depth is times, so many turns further on.
    pub(crate) fn next(&mut self, turns: f32) -> f32 {
        self.come += turns / TURNS;
        if self.come >= 1.0 {
            self.come = 0.0;
            self.from = self.to;
            self.to = self.chance.even();
        }
        let now = self.from + (self.to - self.from) * smooth(self.come);
        1.0 + WANDERS * (2.0 * now - 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARTS: usize = 1000;

    #[test]
    fn a_noise_keeps_its_power_and_is_strongest_as_the_folds_shut() {
        for depth in [0.0, 0.3, 0.7, 1.0] {
            let power = |k: usize| swell(k as f32 / PARTS as f32, depth).powi(2);
            let mean = (0..PARTS).map(power).sum::<f32>() / PARTS as f32;
            assert!((mean - 1.0).abs() < 1e-3, "{depth}: {mean}");
            if depth > 0.0 {
                let top = (0..PARTS).max_by(|a, b| power(*a).total_cmp(&power(*b)));
                assert_eq!(top, Some(710));
            }
        }
    }

    #[test]
    fn it_swells_as_deep_as_peoples() {
        // The middle of what singers have over 6 kHz, by pitch.
        for (hertz, people) in [
            (130.0, 1.23),
            (175.0, 1.12),
            (235.0, 0.88),
            (315.0, 0.8),
            (420.0, 0.64),
            (560.0, 0.45),
        ] {
            let depth = deep(hertz, 1.0);
            let part = |k: usize| {
                let turn = k as f32 / PARTS as f32;
                swell(turn, depth).powi(2) * sin_cos(turn - 0.71).1
            };
            let ours = 2.0 * (0..PARTS).map(part).sum::<f32>() / PARTS as f32;
            assert!((ours - people).abs() < 0.12, "{hertz}: {ours} for {people}");
        }
    }

    #[test]
    fn its_depth_wanders_without_a_jump() {
        let mut wander = Wander::new(Chance(3));
        let all: Vec<f32> = (0..5000).map(|_| wander.next(0.7)).collect();
        let [least, most] = [f32::min, f32::max].map(|of| all.iter().copied().fold(1.0, of));
        assert!(
            least > 0.55 && least < 0.65 && most > 1.35 && most < 1.45,
            "{least} to {most}"
        );
        assert!(all.windows(2).all(|two| (two[0] - two[1]).abs() < 0.03));
    }
}
