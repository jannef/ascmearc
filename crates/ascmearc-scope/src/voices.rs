//! The voices of a piece as they are written: who sings or plays which notes when. All of it is there as soon as the
//! piece is open, before any of it is made.

use crate::trace::Made;
use ascmearc_music::soundings::Laid;

/// A written note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// The seconds of the track from which to which it is held.
    pub ends: [f64; 2],
    /// Semitones, 60 the middle C.
    pub key: f64,
    /// dB, as it is written and as its voice is set.
    pub loud: f64,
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
            keys: [f64::INFINITY, f64::NEG_INFINITY],
            longest: 0.0,
        })
        .collect();
    let mut note = |channel: u16, ends: [i64; 2], key: f64, loud| {
        if let Some(voice) = all.get_mut(usize::from(channel)) {
            let ends = ends.map(|at| made.second(at as f64));
            voice.keys = [voice.keys[0].min(key), voice.keys[1].max(key)];
            voice.longest = voice.longest.max(ends[1] - ends[0]);
            voice.notes.push(Note { ends, key, loud });
        }
    };
    for (at, breath) in breaths {
        for one in made.timed.written(breath) {
            let ends = [at + one.from, at + one.to];
            note(breath.channel, ends, one.key, one.gain + breath.mix);
        }
    }
    for one in struck {
        note(
            one.channel,
            [one.at, one.at + one.held as i64],
            one.key,
            one.gain,
        );
    }
    all.retain(|voice| !voice.notes.is_empty());
    for voice in &mut all {
        voice.notes.sort_by(|a, b| a.ends[0].total_cmp(&b.ends[0]));
    }
    all
}

/// Who is looked at first in these seconds: who sings, else the loudest as it is written; the piece's first if all rest.
pub fn first(all: &[Voice], ends: [f64; 2]) -> Option<u16> {
    let loud = |voice: &Voice| {
        let loud = voice.within(ends).map(|note| note.loud);
        loud.reduce(f64::max).map(|loud| (voice.sings, loud))
    };
    let sounding = all.iter().filter_map(|voice| Some((voice, loud(voice)?)));
    let most = sounding.max_by(|(_, a), (_, b)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let voice = most.map(|(voice, _)| voice).or(all.first());
    voice.map(|voice| voice.channel)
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
        let made = piece::open("rheingold_loge").expect("it opens").made;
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
}
