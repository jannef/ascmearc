//! What the networks are told of a breath, worked out from the piece alone: the performer its notes
//! and how each is meant ([`TimedScore::told`]), the voice its vowels ([`TimedScore::vowels`]).
//!
//! The numbers are those the lessons measured on recordings, taken here from what is written.

use alloc::vec::Vec;
use core::array::from_fn;

use ascmearc_neural::{HOP, Note, RATE, VOWELS};

use crate::networks::{Breath, Networks, Sung, Swell, Written};
use crate::timed::TimedScore;

/// How many numbers say how a note is meant ([`Told::manner`]).
pub const MANNER: usize = 5;
/// Where a note is looked at, evenly from its beginning to its end.
const LOOKS: usize = 21;
/// Seconds from which a note is long: only such a one is said to rise or to swing.
const LONG: f64 = 1.0;
/// Seconds at either end of a long note that say nothing of its rise.
const ENDS: f64 = 0.3;
/// Seconds up to which a note is as loud as its loudest moment; a longer one is as its upper quarter.
const SHORT: f64 = 0.3;

/// What a performer is told that the score does not say.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usual {
    /// The dB of [`Written::gain`] that count as 0: what its lessons had there.
    pub loud: f64,
    /// dB between a long note's loudest and softest moment.
    pub swing: f32,
}

/// A written note, as a performer is told of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Told {
    /// Its times in seconds from the breath's beginning.
    pub note: Note,
    /// Its loudness in dB, 1 for a loudness that is known, its rise from the first third to the last
    /// and its swing in dB, and 1 for a long note, whose rise and swing are known.
    pub manner: [f32; MANNER],
}

/// Places from 0 to 1.
fn looks() -> [f64; LOOKS] {
    from_fn(|k| k as f64 / (LOOKS - 1) as f64)
}

/// The dB of `note` at the sample `at`: its own up to its first swell, then where each has come.
fn level(note: &Written, swells: &[Swell], at: f64) -> f64 {
    let begun = |s: &&Swell| s.from >= note.from && s.from as f64 <= at;
    swells.iter().rfind(begun).map_or(note.gain, |s| {
        let share = (at - s.from as f64) / (s.to - s.from).max(1) as f64;
        s.start + (s.end - s.start) * share.min(1.0)
    })
}

impl<B: AsRef<[u8]>> TimedScore<B> {
    /// `breath`'s notes and how each is meant, in order. It allocates.
    pub fn told(&self, breath: &Breath, usual: Usual) -> Vec<Told> {
        let rate = f64::from(self.rate());
        let swells: Vec<Swell> = self.swells(breath).collect();
        let one = |note: Written| {
            let (from, to) = (note.from as f64, note.to as f64);
            let seconds = (to - from) / rate;
            let mut levels = looks().map(|x| level(&note, &swells, from + (to - from) * x));
            levels.sort_unstable_by(f64::total_cmp);
            let loud = levels[if seconds > SHORT {
                LOOKS * 3 / 4
            } else {
                LOOKS - 1
            }];
            let long = seconds >= LONG;
            let mut rise = 0.0;
            if long {
                let (from, to) = (from + ENDS * rate, to - ENDS * rate);
                let inner = looks().map(|x| level(&note, &swells, from + (to - from) * x));
                let third = LOOKS / 3;
                let mean = |some: &[f64]| some.iter().sum::<f64>() / third as f64;
                rise = mean(&inner[LOOKS - third..]) - mean(&inner[..third]);
            }
            let swing = if long { usual.swing } else { 0.0 };
            let known = f32::from(u8::from(long));
            Told {
                note: Note {
                    on: (from / rate) as f32,
                    off: (to / rate) as f32,
                    key: note.key as f32,
                },
                manner: [(loud - usual.loud) as f32, 1.0, rise as f32, swing, known],
            }
        };
        self.written(breath).map(one).collect()
    }

    /// The shares of the voice's vowels ([`Wish::vowels`](ascmearc_neural::Wish::vowels)) where each
    /// of `breath`'s frames begins, [`HOP`] samples at [`RATE`] apart from the breath's beginning on;
    /// none without words. It allocates. `networks` are the piece's own.
    pub fn vowels(&self, networks: &Networks, breath: &Breath) -> Vec<[f32; VOWELS]> {
        let shares = |sign: u16| {
            let mix = networks.signs.get(usize::from(sign)).and_then(|s| s.vowel);
            let mix = mix.unwrap_or_default();
            // In the voice's order, which is not the table's.
            [mix.ah, mix.eh, mix.ee, mix.oh, mix.ooh]
        };
        let glides: Vec<_> = (self.sounds(breath))
            .filter_map(|sound| match sound {
                Sung::Vowel {
                    from,
                    to,
                    leaves,
                    comes,
                } => Some((from, to, shares(leaves), shares(comes))),
                Sung::Consonant { .. } => None,
            })
            .collect();
        let Some(first) = glides.first() else {
            return Vec::new();
        };
        let hop = HOP as f64 / f64::from(RATE) * f64::from(self.rate());
        let (mut next, mut now) = (0, first);
        let mut frames = Vec::new();
        let mut at = 0.0;
        while at < breath.length as f64 {
            while let Some(glide) = glides.get(next).filter(|g| g.0 as f64 <= at) {
                (now, next) = (glide, next + 1);
            }
            let (from, to, leaves, comes) = now;
            let x = ((at - *from as f64) / (to - from).max(1) as f64).clamp(0.0, 1.0);
            // A mouth starts and stops softly.
            let x = x * x * (3.0 - 2.0 * x);
            frames.push(from_fn(|k| (leaves[k] + (comes[k] - leaves[k]) * x) as f32));
            at = frames.len() as f64 * hop;
        }
        frames
    }
}
