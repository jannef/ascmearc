//! The voices of a piece as they are written: who sings or plays which notes when. All of it is there as soon as the
//! piece is open, before any of it is made.

use crate::staff::Head;
use crate::trace::Made;
use ascmearc_music::networks::Sung;
use ascmearc_music::soundings::Laid;
use ascmearc_score::expand::Signature;

/// A written note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// The seconds of the track from which to which it is held.
    pub ends: [f64; 2],
    /// Semitones, 60 the middle C.
    pub key: f64,
    /// dB, as it is written and as its voice is set.
    pub loud: f64,
    /// How it is written, and under which key.
    pub head: Head,
    pub signature: Signature,
    /// The syllable that begins on it, among the piece's words.
    pub word: Option<usize>,
}

/// A sound of the words, where it is laid.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    /// The seconds of the track: a vowel's are up to the next one, with the consonants over it.
    pub ends: [f64; 2],
    /// In the phonetic alphabet.
    pub name: String,
    pub vowel: bool,
}

/// One of the score's voices: a singer, or an instrument or its section.
#[derive(Clone, Debug)]
pub struct Voice {
    /// Its number among the score's.
    pub channel: u16,
    pub name: String,
    pub sings: bool,
    /// By where they begin.
    pub notes: Vec<Note>,
    /// Of a singer, by where they begin.
    pub sounds: Vec<Sound>,
    /// Its staff's lowest line and its clef ([`Text::clef`](crate::staff::Text::clef)).
    pub clef: (i32, &'static str),
    /// Its lowest key and its highest.
    pub keys: [f64; 2],
    /// The seconds that its longest note is held.
    longest: f64,
}

impl Voice {
    /// The notes that are held in these seconds.
    pub fn within(&self, [from, to]: [f64; 2]) -> impl Iterator<Item = &Note> {
        let early = from - self.longest;
        let first = self.notes.partition_point(|note| note.ends[0] < early);
        let notes = self.notes[first..].iter();
        let notes = notes.take_while(move |note| note.ends[0] <= to);
        notes.filter(move |note| from < note.ends[1])
    }

    pub fn sounds(&self, ends: [f64; 2]) -> bool {
        self.within(ends).next().is_some()
    }
}

/// Every voice of the piece that has a note, in the score's order.
pub fn voices(made: &Made, (breaths, struck): &Laid) -> Vec<Voice> {
    let channels = (0..).zip(&made.compiled.score.channels);
    let mut all: Vec<_> = channels
        .map(|(channel, one)| Voice {
            channel,
            name: one.name.clone(),
            sings: made.words.iter().any(|word| word.channel == channel),
            notes: Vec::new(),
            sounds: Vec::new(),
            clef: (0, ""),
            keys: [f64::INFINITY, f64::NEG_INFINITY],
            longest: 0.0,
        })
        .collect();
    let rate = f64::from(made.timed.rate());
    // `seconds` into the piece it is written.
    let mut note = |channel: u16, ends: [i64; 2], seconds: f64, key: f64, loud| {
        if let Some(voice) = all.get_mut(usize::from(channel)) {
            let ends = ends.map(|at| made.second(at as f64));
            voice.keys = [voice.keys[0].min(key), voice.keys[1].max(key)];
            voice.longest = voice.longest.max(ends[1] - ends[0]);
            let span = made.text.note(channel, seconds, key);
            let signature = span.map_or([0; 7], |span| made.text.signature(channel, span));
            let text = span.and_then(|s| made.abc.get(s.start as usize..s.end as usize));
            let word = made.syllable(channel, seconds);
            voice.notes.push(Note {
                ends,
                key,
                loud,
                head: Head::new(text.unwrap_or_default(), signature, key),
                signature,
                word: word.filter(|k| (made.words[*k].at - seconds).abs() < 0.002),
            });
        }
    };
    for (at, breath) in breaths {
        for one in made.timed.written(breath) {
            let ends = [at + one.from, at + one.to];
            let seconds = (breath.at + one.from) as f64 / rate;
            note(
                breath.channel,
                ends,
                seconds,
                one.key,
                one.gain + breath.mix,
            );
        }
    }
    for one in struck {
        note(
            one.channel,
            [one.at, one.at + one.held as i64],
            (one.at - one.origin) as f64 / rate,
            one.key,
            one.gain,
        );
    }
    let signs = made.timed.networks().map(|networks| networks.signs);
    let signs = signs.unwrap_or_default();
    let name = |sign: u16| {
        let sign = signs.get(usize::from(sign));
        sign.map_or("?".into(), |sign| sign.ipa.to_string())
    };
    for (at, breath) in breaths {
        let mut sounds: Vec<_> = (made.timed.sounds(breath))
            .map(|sound| match sound {
                Sung::Vowel { from, comes, .. } => (from, breath.length as i64, comes, true),
                Sung::Consonant { from, to, sign, .. } => (from, to, sign, false),
            })
            .collect();
        sounds.sort_by_key(|sound| sound.0);
        // A vowel stays until the next one.
        let mut until = breath.length as i64;
        for sound in sounds.iter_mut().rev().filter(|sound| sound.3) {
            sound.1 = std::mem::replace(&mut until, sound.0);
        }
        let own = sounds.into_iter().map(|(from, to, sign, vowel)| Sound {
            ends: [from, to].map(|k| made.second((at + k) as f64)),
            name: name(sign),
            vowel,
        });
        if let Some(voice) = all.get_mut(usize::from(breath.channel)) {
            voice.sounds.extend(own);
        }
    }
    all.retain(|voice| !voice.notes.is_empty());
    for voice in &mut all {
        voice.notes.sort_by(|a, b| a.ends[0].total_cmp(&b.ends[0]));
        let mut keys: Vec<_> = voice.notes.iter().map(|note| note.key).collect();
        keys.sort_by(f64::total_cmp);
        voice.clef = made.text.clef(voice.channel, keys[keys.len() / 2]);
    }
    all
}

/// Who is looked at first in these seconds: who sings, else the loudest as it is written; the piece's first if all rest.
pub fn first(all: &[Voice], ends: [f64; 2]) -> Option<u16> {
    let singers = all.iter().filter(|voice| voice.sings);
    let voice = loudest(singers, ends).or_else(|| loudest(all, ends));
    voice.or(all.first()).map(|voice| voice.channel)
}

/// The loudest of `all` in these seconds, as it is written.
pub fn loudest<'a>(all: impl IntoIterator<Item = &'a Voice>, ends: [f64; 2]) -> Option<&'a Voice> {
    let loud = |voice: &Voice| {
        let loud = voice.within(ends).map(|note| note.loud);
        loud.reduce(f64::max)
    };
    let sounding = all
        .into_iter()
        .filter_map(|voice| Some((voice, loud(voice)?)));
    let most = sounding.max_by(|(_, a), (_, b)| a.total_cmp(b));
    most.map(|(voice, _)| voice)
}

/// The next voice after `now` that sounds in these seconds, round and round.
pub fn next(all: &[Voice], now: u16, ends: [f64; 2]) -> Option<u16> {
    let after = all.partition_point(|voice| voice.channel <= now);
    let mut round = all[after..].iter().chain(&all[..after]);
    round
        .find(|voice| voice.sounds(ends))
        .map(|voice| voice.channel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece;

    #[test]
    fn who_sings_is_looked_at_first_and_the_next_that_sounds_is_next() {
        let made = piece::open("rheingold_loge", None).expect("it opens").made;
        let all = &made.voices;
        let voice = |channel: u16| all.iter().find(|voice| voice.channel == channel);
        // In "besorgt".
        let ends = [201.0, 201.3];
        let loge = first(all, ends).expect("a voice");
        assert_eq!(voice(loge).map(|voice| &*voice.name), Some("Loge"));
        let mut round = vec![loge];
        while round.len() < 2 || round.last() != round.first() {
            round.extend(next(all, round[round.len() - 1], ends));
        }
        let sounding = all.iter().filter(|voice| voice.sounds(ends)).count();
        assert_eq!(round.len() - 1, sounding);
        // Where nobody sings an instrument is.
        let rests = |at: &f64| {
            !all.iter()
                .any(|one| one.sings && one.sounds([*at, at + 0.1]))
        };
        let at = (0..900).map(f64::from).find(rests).expect("they rest");
        let instrument = first(all, [at, at + 0.1]).and_then(voice);
        assert!(instrument.is_some_and(|voice| !voice.sings));
    }

    /// "Für dich nur besorgt": the r is laid before the note's end, the k and t after it.
    #[test]
    fn a_singer_has_the_words_and_the_sounds_where_they_are_laid() {
        let made = piece::open("rheingold_loge", None).expect("it opens").made;
        let loge = made.voices.iter().find(|voice| voice.name == "Loge");
        let loge = loge.expect("he sings");
        let ends = [198.9, 201.4];
        let words = loge.within(ends).filter_map(|note| note.word);
        let words: Vec<_> = words.map(|word| &*made.words[word].text).collect();
        assert_eq!(words, ["Für", "dich", "nur", "be-", "sorgt,"]);
        let sounds = loge.sounds.iter();
        let sounds = sounds.filter(|one| 200.5 < one.ends[0] && one.ends[0] < 201.8);
        let sounds: Vec<_> = sounds.map(|one| (&*one.name, one.vowel)).collect();
        assert_eq!(
            sounds,
            [
                ("z", false),
                ("ɔ", true),
                ("ɾ", false),
                ("k", false),
                ("t", false)
            ]
        );
        assert!(loge.sounds.iter().all(|one| one.ends[0] < one.ends[1]));
        let plays = made.voices.iter().filter(|voice| !voice.sings);
        assert!(plays.clone().count() > 40 && plays.clone().all(|voice| voice.sounds.is_empty()));
    }
}
