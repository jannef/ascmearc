//! What the networks are told of a breath, worked out from the piece alone: the performer its notes
//! and how each is meant ([`TimedScore::told`]), the voice its vowels ([`TimedScore::vowels`]) and its
//! consonants ([`TimedScore::consonants`]).
//!
//! The numbers are those the lessons measured on recordings, taken here from what is written, and
//! the constants are the lessons' own.

use alloc::vec::Vec;
use core::array::from_fn;

use ascmearc_neural::{Consonant, HOP, Held, Note, RATE, VOWELS};
use ascmearc_synth::Phone;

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
/// dB that are 1 to a performer.
const DB: f64 = 8.0;
/// Seconds before a breath's end where the mouth begins to relax, and how long that takes.
const RELAX: [f64; 2] = [0.03, 0.2];

/// Seconds before the end of a breath's last sound with a voice where its last note ends, and into its
/// first last one where none has a voice.
const DONE: [f64; 2] = [0.02, 0.03];
/// dB of the third resonance from which on a consonant shuts the voice off or hisses.
const SHUT: f64 = 25.0;

/// What a performer is told that the score does not say.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usual {
    /// The dB of [`Written::gain`] that count as 0: what its lessons had there.
    pub loud: f64,
    /// dB between a long note's loudest and softest moment.
    pub swing: f64,
}

/// A written note, as a performer is told of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Told {
    /// Its times in seconds from the breath's beginning, as the voice meets it: with words it begins
    /// where the voice leaves for it, the first with the first of its consonants that has a voice, and
    /// the last ends as the voice does.
    pub note: Note,
    /// The network's own inputs, dB as eighths: its loudness, 1 for a loudness that is known, its rise
    /// from the first third to the last, its swing, and 1 for a long note, whose rise and swing are
    /// known.
    pub manner: [f32; MANNER],
}

/// A row of the table of sounds as the voice of a network takes it.
fn made(phone: &Phone) -> Consonant {
    fn some<const N: usize>(numbers: [f64; N]) -> Option<[f32; N]> {
        (numbers != [0.0; N]).then(|| numbers.map(|x| x as f32))
    }
    Consonant {
        mouth: phone.mouth.map(|row| row.map(|x| x as f32)),
        into: phone.into as f32,
        out: phone.out as f32,
        shut: phone.shut as f32,
        // A nose of no width is shut.
        nose: some(phone.nose).filter(|nose| nose[2] != 0.0),
        dip: phone.dip.map(|x| x as f32),
        breath: some(phone.breath),
        beats: some(phone.beats),
    }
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
    /// `breath`'s notes and how each is meant, in order. It allocates. `networks` are the piece's own.
    pub fn told(&self, networks: &Networks, breath: &Breath, usual: Usual) -> Vec<Told> {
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
            let known = f64::from(u8::from(long));
            let loud = loud - usual.loud;
            Told {
                note: Note {
                    on: (note.leaves as f64 / rate) as f32,
                    off: (to / rate) as f32,
                    key: note.key as f32,
                },
                manner: [loud / DB, 1.0, rise / DB, swing / DB, known].map(|x| x as f32),
            }
        };
        let mut told: Vec<Told> = self.written(breath).map(one).collect();
        for k in 1..told.len() {
            told[k - 1].note.off = told[k].note.on;
        }
        // The breath's consonants: from, to, whether after its last vowel, and how each is made.
        let consonants: Vec<_> = (self.sounds(breath))
            .filter_map(|sound| match sound {
                Sung::Consonant {
                    from,
                    to,
                    sign,
                    last,
                    ..
                } => {
                    let made = networks.signs.get(usize::from(sign))?.consonant;
                    Some((from as f64 / rate, to as f64 / rate, last, made))
                }
                Sung::Vowel { .. } => None,
            })
            .collect();
        let (Some(beat), true) = (
            self.written(breath).next(),
            self.sounds(breath).next().is_some(),
        ) else {
            return told;
        };
        let beat = beat.from as f64 / rate;
        let before = consonants.iter().filter(|c| c.0 < beat).rev();
        let first = before.take_while(|c| c.3.voiced()).last();
        if let (Some(first), Some(told)) = (first, told.first_mut()) {
            told.note.on = first.0 as f32;
        }
        let mut lasts = consonants.iter().filter(|c| c.2);
        let shuts = |made: &Phone| made.mouth[2][2] >= SHUT || made.breath != [0.0; 2];
        let end = match (lasts.clone().rfind(|c| !shuts(&c.3)), lasts.next()) {
            (Some(voiced), _) => voiced.1 - DONE[0],
            (None, Some(first)) => first.0 + DONE[1],
            (None, None) => breath.length as f64 / rate,
        };
        if let Some(told) = told.last_mut() {
            told.note.off = end as f32;
        }
        told
    }

    /// `breath`'s consonants in their places, in seconds from its beginning, and how many semitones the
    /// pitch sags under each. It allocates. `networks` are the piece's own.
    pub fn consonants(&self, networks: &Networks, breath: &Breath) -> Vec<(Held, f32)> {
        let rate = f64::from(self.rate());
        let one = |sound| {
            let Sung::Consonant {
                from,
                to,
                sign,
                pace,
                last,
                weak,
            } = sound
            else {
                return None;
            };
            let sign = networks.signs.get(usize::from(sign))?;
            let held = Held {
                made: made(&sign.consonant),
                at: (from as f64 / rate) as f32,
                to: (to as f64 / rate) as f32,
                pace: pace as f32,
                last: last.then_some(networks.gone as f32),
                // A closure of 40 dB more is one that lets nothing through.
                leak: (weak > 0.0)
                    .then_some((networks.weak_stop.leak - 40.0 * (1.0 - weak)) as f32),
            };
            Some((held, sign.sag as f32))
        };
        self.sounds(breath).filter_map(one).collect()
    }

    /// The shares of the voice's vowels ([`Wish::vowels`](ascmearc_neural::Wish::vowels)) where each
    /// of `frames` frames begins, [`HOP`] samples at [`RATE`] apart from `breath`'s beginning on; none
    /// without words. Past its end the mouth relaxes. It allocates. `networks` are the piece's own.
    pub fn vowels(
        &self,
        networks: &Networks,
        breath: &Breath,
        frames: usize,
    ) -> Vec<[f32; VOWELS]> {
        let shares = |sign: u16| {
            let mix = networks.signs.get(usize::from(sign)).and_then(|s| s.vowel);
            let mix = mix.unwrap_or_default();
            // In the voice's order, which is not the table's.
            [mix.ah, mix.eh, mix.ee, mix.oh, mix.ooh]
        };
        let mut glides: Vec<_> = (self.sounds(breath))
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
        let Some(&(_, done, _, last)) = glides.last() else {
            return Vec::new();
        };
        let rate = f64::from(self.rate());
        let [before, over] = RELAX.map(|seconds| (seconds * rate) as i64);
        // Not before the last vowel has come.
        let from = (breath.length as i64 - before).max(done);
        glides.push((from, from + over, last, shares(0)));
        let hop = HOP as f64 / f64::from(RATE) * rate;
        let (mut next, mut now) = (0, &glides[0]);
        let one = |k| {
            let at = k as f64 * hop;
            while let Some(glide) = glides.get(next).filter(|g| g.0 as f64 <= at) {
                (now, next) = (glide, next + 1);
            }
            let (from, to, leaves, comes) = now;
            let x = ((at - *from as f64) / (to - from).max(1) as f64).clamp(0.0, 1.0);
            // A mouth starts and stops softly.
            let x = x * x * (3.0 - 2.0 * x);
            from_fn(|k| (leaves[k] + (comes[k] - leaves[k]) * x) as f32)
        };
        (0..frames).map(one).collect()
    }
}
