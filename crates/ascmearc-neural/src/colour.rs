//! Clearer vowels, laid on a voice by hand until its network has learned them: then this file goes.
//!
//! The voices' network is dull on the vowels between the ones its lessons were sung on, and lacks
//! the second resonance of ö, ü, and ə, which the lessons had none of. A [`crate::Poser`]'s mouth
//! has them clear. So a voice's partials are moved a share of the way to that mouth's, and what
//! lies between two partials goes with them. Each frame stays as loud as it was.

use alloc::collections::VecDeque;
use alloc::vec;
use alloc::vec::Vec;

use crate::curves::{exp, sin_cos};
use crate::poser::Pose;
use crate::sound::{DB, Flow, RATE, soft};
use crate::tract::{PARTIALS, partials};
use crate::transform::{BINS, SIZE};
use crate::voice::{VOWELS, held};

/// Up to here all of it is moved, and from `NONE` on nothing, in Hz.
const ALL: f32 = 5500.0;
const NONE: f32 = 6000.0;
/// The two mouths may differ by so much, in dB.
const MOST: f32 = 20.0;
/// Frames to either side that what differs is smoothed over.
pub(crate) const SLOW: usize = 5;

/// Where a frame's vowel is moved to, and how far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colour {
    /// The clear mouth on this vowel.
    pub pose: Pose,
    /// The share of the way, 0 to 1.
    pub share: f32,
}

impl Colour {
    /// The share of the way for a mixture of vowels ([`crate::Wish::vowels`]): `mixed` where the
    /// front ones (eh, ee) and the back ones (oh, ooh) are even, `learned` where only one of the
    /// two is there, and in between as even as they are.
    #[must_use]
    pub fn share(vowels: &[f32; VOWELS], learned: f32, mixed: f32) -> f32 {
        let [_, eh, ee, oh, ooh] = vowels;
        let even = 2.0 * (eh + ee).min(oh + ooh).min(0.5);
        learned + (mixed - learned) * even
    }
}

type Partials = [f32; PARTIALS];

/// What is known of a frame.
#[derive(Clone, Copy, Debug)]
struct Seen {
    share: f32,
    /// The voice's partials, in dB.
    own: Partials,
    /// dB from them to the clear mouth's, both as loud.
    apart: Partials,
}

/// The colours of a voice's frames.
#[derive(Debug)]
pub(crate) struct Tint {
    /// Of the frames whose answers have not been looked at yet.
    pub(crate) coming: VecDeque<Colour>,
    last: Option<Colour>,
    /// Those around the frame that sounds, the newest last; none before the first.
    seen: Vec<Seen>,
    bell: [f32; 2 * SLOW + 1],
}

/// How loud the partials are that count, as a strength.
fn loud(hertz: f32, db: impl Fn(usize) -> f32) -> f32 {
    let here = (0..PARTIALS).take_while(|n| (n + 1) as f32 * hertz < NONE);
    here.map(|n| exp(2.0 * DB * db(n))).sum::<f32>() + 1e-14
}

/// A power in dB.
fn db(power: f32) -> f32 {
    10.0 * libm::log10f(power.max(1e-14))
}

impl Tint {
    pub(crate) fn new() -> Self {
        let turn = |k: usize| (k + 1) as f32 / (2 * SLOW + 2) as f32;
        Self {
            coming: VecDeque::new(),
            last: None,
            seen: vec![],
            // Its sum is half its steps.
            bell: core::array::from_fn(|k| (0.5 - 0.5 * sin_cos(turn(k)).1) / (SLOW + 1) as f32),
        }
    }

    /// The next frame's colour: after the last one it goes on.
    pub(crate) fn next(&mut self) -> Option<Colour> {
        self.last = self.coming.pop_front().or(self.last);
        self.last
    }

    /// The next frame, [`SLOW`] before it sounds: its pitch, and its mouth's strength by frequency
    /// as a logarithm, the first partials' own with it; and its pulse.
    pub(crate) fn see(&mut self, colour: Colour, hertz: f32, mouth: &[f32; BINS], pulse: &Flow) {
        let Colour { pose, share } = colour;
        let aim = partials(&pose, hertz).map(db);
        let own: Partials = core::array::from_fn(|n| {
            let at = (n + 1) as f32 * hertz;
            let place = (at * (SIZE as f32 / RATE as f32)).min((BINS - 2) as f32);
            let bin = place as usize;
            let mouth = mouth[bin] + (mouth[bin + 1] - mouth[bin]) * (place - bin as f32);
            db(pulse.power(n, soft(at.into()))) + mouth / DB
        });
        let level = |partials: &Partials| db(loud(hertz, |n| partials[n]));
        let (ours, theirs) = (level(&own), level(&aim));
        let seen = Seen {
            share: held(share, 0.0, 1.0),
            own,
            apart: core::array::from_fn(|n| held((aim[n] - theirs) - (own[n] - ours), -MOST, MOST)),
        };
        if self.seen.is_empty() {
            // Before the first frame it was as in it.
            self.seen = vec![seen; 2 * SLOW + 1];
        } else {
            self.seen.rotate_left(1);
            self.seen[2 * SLOW] = seen;
        }
    }

    /// What is laid on the frame that sounds, tone and breath, by frequency, as a logarithm; 0
    /// where no colour was asked for.
    pub(crate) fn draw(&self, hertz: f32, gain: &mut [f32; BINS]) {
        gain.fill(0.0);
        let Some(Seen { share, own, .. }) = self.seen.get(SLOW) else {
            return;
        };
        let fade = |hertz: f32| ((NONE - hertz) / (NONE - ALL)).clamp(0.0, 1.0);
        let slow = |n: usize| {
            let each = self.seen.iter().zip(&self.bell);
            share * each.map(|(seen, bell)| seen.apart[n] * bell).sum::<f32>()
        };
        let moved: Partials = core::array::from_fn(slow);
        let after = |n: usize| own[n] + moved[n] * fade((n + 1) as f32 * hertz);
        let same = db(loud(hertz, |n| own[n])) - db(loud(hertz, after));
        for (bin, gain) in gain.iter_mut().enumerate() {
            let at = bin as f32 * (RATE as f32 / SIZE as f32);
            let mut one = 0.0;
            if at < NONE {
                let turn = (at / hertz).clamp(1.0, PARTIALS as f32 - 1.001);
                let k = turn as usize;
                let (low, high) = (moved[k - 1], moved[k]);
                let way = libm::logf(turn / k as f32) / libm::logf((k + 1) as f32 / k as f32);
                one = (low + (high - low) * way) * fade(at);
            }
            *gain = (one + same) * DB;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::poser::{Dip, Peak};
    use crate::test_support::hash;

    fn pose(frame: f32) -> Pose {
        let peak = |hertz: f32, width, level| Peak {
            hertz: hertz * (1.0 + 0.05 * (frame / 5.0).sin()),
            width,
            level,
        };
        let dip = |hertz| Dip {
            hertz,
            gain: -1.0,
            q: 2.0,
        };
        Pose {
            open: 0.6,
            round: 0.3,
            tilt: 6.0,
            lowpass: 9000.0,
            highpass: 40.0,
            peaks: [
                peak(700.0, 150.0, 0.0),
                peak(1250.0, 200.0, -6.0),
                peak(2900.0, 300.0, -15.0),
                peak(3900.0, 300.0, -18.0),
                peak(5000.0, 400.0, -25.0),
                peak(8000.0, 5000.0, -35.0),
            ],
            dips: [dip(1800.0), dip(4500.0), dip(7000.0)],
            ..Pose::default()
        }
    }

    /// What is laid on each of 25 frames, from a learned vowel to a mixed one.
    fn laid() -> Vec<[f32; BINS]> {
        let mut tint = Tint::new();
        let pulse = Flow::new(0.55, 0.2);
        let hertz = |k: usize| 300.0 + 60.0 * (k as f32 / 4.0).sin();
        let mut all = vec![];
        for k in 0..30 {
            let mixed = [0.1, 0.5, 0.0, 0.0, 0.4];
            let learned = [1.0, 0.0, 0.0, 0.0, 0.0];
            let vowels = if k < 15 { learned } else { mixed };
            let mouth = core::array::from_fn(|bin| {
                let hertz = (bin as f32 * RATE as f32 / SIZE as f32).max(20.0);
                0.8 * (hertz / 700.0 + k as f32 / 9.0).sin() - (1.0 + hertz / 1500.0).ln()
            });
            let colour = Colour {
                pose: pose(k as f32),
                share: Colour::share(&vowels, 0.5, 1.0),
            };
            tint.see(colour, hertz(k), &mouth, &pulse);
            if k >= SLOW {
                let mut gain = [0.0; BINS];
                tint.draw(hertz(k - SLOW), &mut gain);
                all.push(gain);
            }
        }
        all
    }

    #[test]
    fn it_lays_on_what_the_original_did() {
        // By that one's own code, in dB.
        const AT: [usize; 9] = [3, 14, 40, 77, 120, 200, 262, 270, 500];
        #[rustfmt::skip]
        let sure = [
            (10, [-2.3726, -2.3726, 2.2053, 3.7122, 4.1195, -1.2268, -1.083, -0.029_475, 0.807_67]),
            (14, [-1.689, -1.2697, 4.6061, 3.8156, 5.3905, -1.1563, 0.611_28, 0.757_11, 0.748_91]),
            (15, [-3.7344, -2.5996, 8.3042, 6.7287, 8.8669, -3.4433, 0.428_74, 0.676_69, 0.499_04]),
            (22, [-3.9557, -2.2729, 8.3185, 3.0245, 2.0055, -6.1736, -1.651, -0.597_17, 0.585]),
        ];
        let laid = laid();
        for (frame, sure) in sure {
            for (bin, sure) in AT.into_iter().zip(sure) {
                let ours = laid[frame][bin] / DB;
                assert!(
                    (ours - sure).abs() < 0.05,
                    "{frame}, {bin}: {ours} for {sure}"
                );
            }
        }
    }

    #[test]
    fn with_no_colour_nothing_is_laid_on_and_the_last_colour_goes_on() {
        let mut tint = Tint::new();
        assert!(tint.next().is_none());
        let mut gain = [1.0; BINS];
        tint.draw(300.0, &mut gain);
        assert_eq!(gain, [0.0; BINS]);

        let colour = Colour {
            pose: pose(0.0),
            share: 0.5,
        };
        tint.coming.push_back(colour);
        assert_eq!([tint.next(), tint.next()], [Some(colour); 2]);
    }

    #[test]
    fn whatever_the_numbers_what_is_laid_on_is_one() {
        for x in [f32::NAN, f32::INFINITY, -f32::INFINITY, 0.0, -1.0, 1e30] {
            let peak = Peak {
                hertz: x,
                width: x,
                level: x,
            };
            let wrong = Pose {
                open: x,
                tilt: x,
                peaks: [peak; 6],
                ..pose(0.0)
            };
            for (pose, share) in [(wrong, 0.5), (pose(0.0), x)] {
                let mut tint = Tint::new();
                let colour = Colour { pose, share };
                tint.see(colour, 300.0, &[0.0; BINS], &Flow::new(0.55, 0.2));
                let mut gain = [0.0; BINS];
                tint.draw(300.0, &mut gain);
                let most = 2.0 * MOST + 1.0;
                assert!(gain.iter().all(|gain| (gain / DB).abs() < most), "{x}");
            }
        }
    }

    #[test]
    fn the_same_bits_everywhere() {
        let mut tint = Tint::new();
        let colour = Colour {
            pose: pose(0.0),
            share: 0.75,
        };
        let mouth = core::array::from_fn(|bin| (bin % 50) as f32 / -25.0);
        tint.see(colour, 250.0, &mouth, &Flow::new(0.5, 0.25));
        let mut gain = [0.0; BINS];
        tint.draw(250.0, &mut gain);
        let hash = hash(&gain);
        assert_eq!(hash, 0x298e_81a2_edf6_2219, "{hash:#x}");
    }
}
