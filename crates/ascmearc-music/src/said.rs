//! The words of a breath as a singer says them ([`TimedScore::words`]): how long each sound takes, by the
//! network that learned it from people ([`Speech::share`]).
//!
//! **The vowel is on the beat**, or where [`Quick`](crate::quick::Quick) has moved it, and its note with it. From
//! one vowel's beat to the next that vowel shares the time with all that is said between them; the consonants that
//! begin a breath come before its first beat, out of the rest that is there; and the last vowel and what follows it
//! share its note and as much of the rest after it as the piece's last consonants reach into. The piece tells which
//! sounds there are and on which notes, and nothing of their lengths.

use alloc::vec::Vec;

use ascmearc_neural::{Said, Sign, Speech};

use crate::networks::{Breath, Networks, Stress, Sung, Written};
use crate::packed::LEAD;
use crate::timed::TimedScore;

/// Seconds before a breath's first beat that its first consonants and the silence before them share: at least,
/// however soon it follows the breath before, and at most.
const FREE: [f64; 2] = [0.12, 1.0];

/// The most of them that the consonants take: a scene that begins looks [`LEAD`] ahead, and the voice sounds a
/// tenth of a second before its first consonant.
const MOST: f32 = LEAD as f32 - 0.1;

/// The words of a breath. None of what plays, or hums.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    /// Every sound, in seconds from the breath's beginning; the first may begin before it.
    pub said: Vec<Said>,
    /// For each the piece's own sign, an index into [`Networks::signs`].
    pub signs: Vec<u16>,
}

impl Words {
    /// Two stops of one sign, and a t before a d, are one sound: people hold the first and let go once. It has the
    /// time of both, and is the first or the last of a word if one of them is.
    fn join(&mut self) {
        let mut joined = Self::default();
        for (said, sign) in self.said.iter().zip(&self.signs) {
            match joined.said.last_mut() {
                Some(last) if is_one([last.sign, said.sign]) => {
                    last.to = said.to;
                    let edges = last.edges.zip(said.edges);
                    last.edges = edges.map(|([a, b], [c, d])| [a || c, b || d]);
                }
                _ => {
                    joined.said.push(*said);
                    joined.signs.push(*sign);
                }
            }
        }
        *self = joined;
    }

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

/// Whether two sounds after one another are said as one.
fn is_one(pair: [Sign; 2]) -> bool {
    match pair.map(Sign::ipa) {
        ["t", "d"] => true,
        [one, two] => one == two && ["p", "b", "t", "d", "k", "ɡ"].contains(&one),
    }
}

/// A sound in its order, before it has its times.
#[derive(Clone, Copy, Debug)]
struct Sound {
    sign: Sign,
    row: u16,
    strong: bool,
}

impl<B: AsRef<[u8]>> TimedScore<B> {
    /// `breath`'s words, said by `speech`; none without any. It allocates. `networks` are the piece's own.
    pub fn words(&self, networks: &Networks, speech: &Speech, breath: &Breath) -> Words {
        let rate = f64::from(self.rate());
        let written: Vec<Written> = self.written(breath).collect();
        let Some(end) = written.last().map(|note| note.to) else {
            return Words::default();
        };
        let last = self.sounds(breath).filter_map(|sound| match sound {
            Sung::Consonant { to, last, .. } => last.then_some(to),
            Sung::Vowel { .. } => None,
        });
        let end = last.fold(end, i64::max) as f64 / rate;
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
                    // The piece does not tell yet.
                    edges: None,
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
            let shares = speech.share(None, &all, after, free);
            let long: f32 = shares[1..].iter().sum();
            // No sooner than the breath is looked for. In three whole pieces they took a quarter of a second at most.
            let less = (MOST / long).min(1.0);
            let shares: Vec<f32> = shares[1..].iter().map(|share| share * less).collect();
            say(before, &shares, beats[0] - f64::from(long * less));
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
            let shares = speech.share(before, &told(own), after, long);
            say(own, &shares, beats[k]);
        }
        words.join();
        words
    }

    /// `breath`'s sounds in their order, and for each full vowel the sample where the piece has it.
    fn order(&self, networks: &Networks, breath: &Breath) -> (Vec<Sound>, Vec<i64>) {
        let sign = |row: u16| {
            let ipa = networks.signs.get(usize::from(row)).map(|sign| &*sign.ipa);
            ipa.and_then(Sign::of)
        };
        // A vowel stands where it has come, after the consonants that end there.
        let mut all: Vec<(i64, bool, i64, u16)> = Vec::new();
        for sound in self.sounds(breath) {
            let (at, full, row) = match sound {
                Sung::Consonant { from, sign, .. } => (from, false, sign),
                Sung::Vowel {
                    from, to, comes, ..
                } => match sign(comes).is_some_and(Sign::is_end) {
                    true => (from, false, comes),
                    false => (to, true, comes),
                },
            };
            all.push((at, !full, at, row));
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
        let places = vowels.map(|(_, _, place, _)| *place).collect();
        let one = |&(_, _, _, row): &(i64, bool, i64, u16)| {
            let sign = sign(row)?;
            Some(Sound {
                sign,
                row,
                strong: false,
            })
        };
        let mut sounds: Vec<Sound> = all.iter().filter_map(one).collect();
        for k in 0..sounds.len() {
            if !sounds.get(k + 1).is_some_and(|next| next.sign.is_vowel()) {
                sounds[k].sign = sounds[k].sign.closes();
            }
        }
        // An unstressed "-er" is one sound to the networks, as people sing it. The voice's vowel stays the piece's.
        let mut one: Vec<Sound> = Vec::with_capacity(sounds.len());
        for sound in sounds {
            let last = one.last_mut();
            match last.and_then(|last| Some((last.sign.with(sound.sign)?, last))) {
                Some((sign, last)) => last.sign = sign,
                None => one.push(sound),
            }
        }
        let sounds = one;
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The cases by which the networks' lessons are checked too.
    #[test]
    fn stops_are_joined_as_in_the_lessons() {
        let of = |ipa: &str| match ipa {
            "SIL" => Sign::SILENCE,
            _ => Sign::of(ipa).expect("a sign"),
        };
        let edge = |mark: &str| match mark {
            "--" => None,
            _ => Some([mark.starts_with('1'), mark.ends_with('1')]),
        };
        let cases = include_str!("joined.tsv").lines().skip(1);
        assert!(cases.clone().count() > 9);
        for case in cases {
            let [name, sounds, told, takes] =
                <[&str; 4]>::try_from(case.split('\t').collect::<Vec<_>>()).expect("four");
            let sounds: Vec<_> = sounds
                .split(' ')
                .map(|s| s.split_once(':').unwrap())
                .collect();
            let word = |k: usize| sounds.get(k).map(|(_, word)| *word);
            let one = |(k, (ipa, own)): (usize, &(&str, &str))| Said {
                sign: of(ipa),
                from: k as f32,
                to: k as f32 + 1.0,
                strong: false,
                edges: (*own != "-").then(|| {
                    let first = k.checked_sub(1).and_then(word) != Some(own);
                    [first, word(k + 1) != Some(own)]
                }),
            };
            let said: Vec<_> = sounds.iter().enumerate().map(one).collect();
            let signs = (0..said.len() as u16).collect();
            let mut words = Words { said, signs };
            words.join();
            let told = told.split(' ').map(|told| told.split_once(':').unwrap());
            let takes = takes.split(' ').map(|takes| takes.parse::<f32>().unwrap());
            let mut at = 0.0;
            let wanted: Vec<_> = (told.zip(takes))
                .map(|((ipa, mark), long)| {
                    at += long;
                    (of(ipa), at - long, at, edge(mark))
                })
                .collect();
            let own = words.said.iter().map(|s| (s.sign, s.from, s.to, s.edges));
            assert_eq!(own.collect::<Vec<_>>(), wanted, "{name}");
            assert_eq!(words.signs.len(), words.said.len());
        }
    }
}
