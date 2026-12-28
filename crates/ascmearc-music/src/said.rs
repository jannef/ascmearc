//! The words of a breath as a singer says them ([`TimedScore::words`]): how long each sound takes, by the
//! network that learned it from people ([`Speech::share`]).
//!
//! **The vowel is on the beat.** From one vowel's beat to the next that vowel shares the time with all that is
//! said between them; the consonants that begin a breath come before its first beat, out of the rest that is
//! there; and the last ones are over when the last note is. The piece tells which sounds there are and on which
//! notes, and nothing of their lengths.

use alloc::vec::Vec;
use core::iter;

use ascmearc_neural::{Said, Sign, Speech};

use crate::networks::{Breath, Networks, Stress, Sung, Written};
use crate::timed::TimedScore;

/// Seconds before a breath's first beat that its first consonants and the silence before them share: at least,
/// however soon it follows the breath before, and at most.
const FREE: [f64; 2] = [0.12, 1.0];

/// The words of a breath. None of what plays, or hums.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    /// Every sound, in seconds from the breath's beginning; the first may begin before it.
    pub said: Vec<Said>,
    /// For each the piece's own sign, an index into [`Networks::signs`].
    pub signs: Vec<u16>,
}

impl Words {
    /// When the last sound ends.
    #[must_use]
    pub fn end(&self) -> Option<f32> {
        self.said.last().map(|said| said.to)
    }

    /// How many semitones the pitch sags under each of them.
    #[must_use]
    pub fn sags(&self, networks: &Networks) -> Vec<f32> {
        let sag = |(said, sign): (&Said, &u16)| {
            networks.signs.get(usize::from(*sign)).map_or(0.0, |sign| {
                // A quick one has no time for all of it.
                let short = f64::from(said.to - said.from) / sign.hold.max(1e-3);
                (sign.sag * short.min(1.0)) as f32
            })
        };
        self.said.iter().zip(&self.signs).map(sag).collect()
    }
}

/// A sound in its order, before it has its times.
#[derive(Clone, Copy, Debug)]
struct Sound {
    sign: Sign,
    row: u16,
    strong: bool,
    /// Seconds the piece gives an r, whose length the network does not know.
    long: Option<f32>,
}

/// Gives those that have their own `longs` these, up to half of the time together, and the others the rest as they
/// share it.
fn lengthen(longs: impl Iterator<Item = Option<f32>> + Clone, shares: &mut [f32]) {
    let all: f32 = shares.iter().sum();
    let own: f32 = longs.clone().flatten().sum();
    let free = longs
        .clone()
        .zip(&*shares)
        .filter(|(long, _)| long.is_none());
    let free: f32 = free.map(|(_, share)| share).sum();
    if own <= 0.0 || free <= 0.0 {
        return;
    }
    let own_scale = (0.5 * all / own).min(1.0);
    let scale = (all - own * own_scale) / free;
    for (share, long) in shares.iter_mut().zip(longs) {
        *share = long.map_or(*share * scale, |long| long * own_scale);
    }
}

impl<B: AsRef<[u8]>> TimedScore<B> {
    /// `breath`'s words, said by `speech`; none without any. It allocates. `networks` are the piece's own.
    pub fn words(&self, networks: &Networks, speech: &Speech, breath: &Breath) -> Words {
        let rate = f64::from(self.rate());
        let written: Vec<Written> = self.written(breath).collect();
        let Some(end) = written.last().map(|note| note.to as f64 / rate) else {
            return Words::default();
        };
        let (mut sounds, places) = self.order(networks, breath);
        let vowels: Vec<usize> = (0..sounds.len())
            .filter(|k| sounds[*k].sign.is_vowel())
            .collect();
        let Some(first) = vowels.first() else {
            return Words::default();
        };
        // Each vowel is on the beat of the note it was laid to.
        let mut beats = Vec::with_capacity(vowels.len());
        let mut left = &written[..];
        for (vowel, place) in vowels.iter().zip(places) {
            let near = |note: &&Written| note.from.abs_diff(place);
            let note = left.iter().min_by_key(near);
            let (from, stress) = note.map_or((place, Stress::None), |n| (n.from, n.stress));
            left = &left[left.partition_point(|n| n.from <= from)..];
            sounds[*vowel].strong = stress != Stress::None;
            beats.push(from as f64 / rate);
        }

        let mut words = Words::default();
        let told = |sounds: &[Sound]| -> Vec<(Sign, bool)> {
            sounds.iter().map(|s| (s.sign, s.strong)).collect()
        };
        let mut say = |sounds: &[Sound], shares: &[f32], from: f64| {
            let mut at = from as f32;
            for (sound, long) in sounds.iter().zip(shares) {
                words.said.push(Said {
                    sign: sound.sign,
                    from: at,
                    to: at + long,
                    strong: sound.strong,
                });
                words.signs.push(sound.row);
                at += long;
            }
        };
        if *first > 0 {
            let before = &sounds[..*first];
            let free = beats[0] - self.ended(breath);
            let free = free.clamp(FREE[0], FREE[1]) as f32;
            let all: Vec<_> = [(Sign::SILENCE, false)]
                .into_iter()
                .chain(told(before))
                .collect();
            let after = (sounds[*first].sign, sounds[*first].strong);
            let mut shares = speech.share(None, &all, after, free);
            let longs = before.iter().map(|sound| sound.long);
            lengthen(iter::once(None).chain(longs), &mut shares);
            let long: f32 = shares[1..].iter().sum();
            say(before, &shares[1..], beats[0] - f64::from(long));
        }
        for (k, vowel) in vowels.iter().enumerate() {
            let next = vowels.get(k + 1).copied().unwrap_or(sounds.len());
            let until = beats.get(k + 1).copied().unwrap_or(end);
            let own = &sounds[*vowel..next];
            let before = vowel.checked_sub(1).map(|k| sounds[k].sign);
            let after = sounds
                .get(next)
                .map_or((Sign::SILENCE, false), |s| (s.sign, s.strong));
            let long = (until - beats[k]).max(0.0) as f32;
            let mut shares = speech.share(before, &told(own), after, long);
            lengthen(own.iter().map(|sound| sound.long), &mut shares);
            say(own, &shares, beats[k]);
        }
        words
    }

    /// `breath`'s sounds in their order, and for each full vowel the sample where the piece has it.
    fn order(&self, networks: &Networks, breath: &Breath) -> (Vec<Sound>, Vec<i64>) {
        let sign = |row: u16| {
            let ipa = networks.signs.get(usize::from(row)).map(|sign| &*sign.ipa);
            ipa.and_then(Sign::of)
        };
        // A vowel stands where it has come, after the consonants that end there.
        let mut all: Vec<(i64, bool, i64, u16, i64)> = Vec::new();
        for sound in self.sounds(breath) {
            let (at, full, row, to) = match sound {
                Sung::Consonant { from, to, sign, .. } => (from, false, sign, to),
                Sung::Vowel {
                    from, to, comes, ..
                } => match sign(comes).is_some_and(Sign::is_end) {
                    true => (from, false, comes, to),
                    false => (to, true, comes, to),
                },
            };
            all.push((at, !full, at, row, to));
        }
        // With no rest before a breath its first consonants push into its first note: its vowel follows them,
        // however soon the mouth leaves it again for the next one's.
        let left = self.sounds(breath).filter_map(|sound| match sound {
            Sung::Vowel { from, .. } => Some(from),
            Sung::Consonant { .. } => None,
        });
        let left = left.skip(1).min().unwrap_or(i64::MAX);
        let vowels = all.iter_mut().filter(|(_, other, ..)| !other);
        if let Some((first, ..)) = vowels.min_by_key(|(at, ..)| *at) {
            for sound in self.sounds(breath) {
                if let Sung::Consonant { from, to, .. } = sound
                    && from <= *first
                    && from < left
                {
                    *first = to.max(*first).min(left);
                }
            }
        }
        all.sort_by_key(|(at, other, ..)| (*at, *other));
        let vowels = all.iter().filter(|(_, other, ..)| !other);
        let places = vowels.map(|(_, _, place, ..)| *place).collect();
        let rate = self.rate() as f32;
        let one = |&(from, _, _, row, to): &(i64, bool, i64, u16, i64)| {
            let sign = sign(row)?;
            Some(Sound {
                sign,
                row,
                strong: false,
                long: sign.rolls().map(|_| (to - from).max(0) as f32 / rate),
            })
        };
        let mut sounds: Vec<Sound> = all.iter().filter_map(one).collect();
        for k in 0..sounds.len() {
            if !sounds.get(k + 1).is_some_and(|next| next.sign.is_vowel()) {
                sounds[k].sign = sounds[k].sign.closes();
            }
        }
        (sounds, places)
    }

    /// When the breath of its voice that came before `breath` has ended, or the piece begins, in seconds from
    /// `breath`'s beginning.
    fn ended(&self, breath: &Breath) -> f64 {
        let own = (0..self.breaths()).filter_map(|k| self.breath(k));
        let before = own.filter(|b| b.channel == breath.channel && b.at < breath.at);
        let ends = before.filter_map(|b| Some(b.at + self.written(&b).last()?.to));
        let from = ends.max().unwrap_or(-(self.origins().origin as i64));
        (from - breath.at) as f64 / f64::from(self.rate())
    }
}
