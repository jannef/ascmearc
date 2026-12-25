//! Words, written in the phonetic alphabet: the table of its signs, the reader of a syllable, and
//! where each sound begins and ends.
//!
//! **The vowel is on the beat.** A syllable's vowel begins where its note does. The consonants
//! before it, and those that end the syllable before, take their time from the note before: at most
//! [`Alphabet::share`] of it, and when they need more all are shortened alike, so none is lost. The
//! consonants that begin a breath begin before the beat, in the rest; with no rest there they push
//! into their own note. A held syllable and a skipped note keep the vowel, and a breath with no
//! syllable at all is sung on the patch's own. The pitch steps where its note's consonants begin.
//!
//! What a vowel is, is the singer's: a sign says how much of each of the five vowels every kind of
//! voice has it is ([`Mix`]). A consonant's places are the [`REFERENCE`]'s, and are moved by how
//! much shorter the singer's throat is ([`Singer::shorter`]). Who sings is apart from what is sung.

use alloc::string::String;
use alloc::vec::Vec;
use core::ops::Range;

use ascmearc_score::score::{NoteParam, Score, Word};
use ascmearc_score::time::{TempoMap, Time};
use ascmearc_synth::Phone;
use ascmearc_synth::sound::{Formants, Part, Singer, Vowel, VowelRow};

use crate::Error;
use crate::packed::{ONE, Ramp, RampParam};
use crate::playback::Refusal;

/// Whose mouth, at size 1, the table's consonants are written for.
const REFERENCE: Part = Part::Alto;

/// The signs a piece's words may use, and what all of them share.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Alphabet {
    /// The most of a note the consonants after it may take.
    pub share: f64,
    /// Seconds from a vowel to one that follows with no consonant between.
    pub glide: f64,
    /// The signs.
    pub sign: Vec<Sign>,
    /// The five vowels of each kind of voice: given by the program, from the synthesiser's own rows.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub vowels: Vec<VowelRow>,
}

/// A sign of the phonetic alphabet, a vowel or a consonant.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Sign {
    /// As written, its marks with it.
    pub ipa: String,
    /// Seconds a consonant is held, or the end of a diphthong takes to come; 0 for a full vowel,
    /// which lasts as long as its note.
    #[cfg_attr(feature = "serde", serde(default))]
    pub hold: f64,
    /// A vowel's place among the singer's own.
    #[cfg_attr(feature = "serde", serde(default))]
    pub vowel: Option<Mix>,
    /// A consonant's place.
    #[cfg_attr(feature = "serde", serde(default))]
    pub consonant: Phone,
}

/// Shares of a voice's five vowels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields, default))]
#[allow(missing_docs)]
pub struct Mix {
    pub ah: f64,
    pub ooh: f64,
    pub oh: f64,
    pub eh: f64,
    pub ee: f64,
}

impl Mix {
    /// The vowel as the singer whose vowels are `rows` sings it.
    fn formants(&self, rows: &[VowelRow]) -> Option<Formants> {
        let mut out = Formants::default();
        for (vowel, share) in [
            (Vowel::Ah, self.ah),
            (Vowel::Ooh, self.ooh),
            (Vowel::Oh, self.oh),
            (Vowel::Eh, self.eh),
            (Vowel::Ee, self.ee),
        ] {
            if share != 0.0 {
                let row = (rows.iter()).find(|row| row.vowel == vowel)?;
                for (out, x) in out.iter_mut().flatten().zip(row.formants.iter().flatten()) {
                    *out += share * x;
                }
            }
        }
        Some(out)
    }
}

/// A syllable read: its signs, and which of them is its vowel.
struct Syllable {
    signs: Vec<usize>,
    vowel: usize,
}

impl Alphabet {
    /// `text` read, the longest sign first; the marks of stress and length say nothing here, where
    /// the notes do. The error names the sign.
    fn read(&self, text: &str) -> Result<Syllable, String> {
        let mut signs = Vec::new();
        let mut rest = text;
        while let Some(first) = rest.chars().next() {
            if matches!(first, 'ˈ' | 'ˌ' | 'ː' | '~') {
                rest = &rest[first.len_utf8()..];
                continue;
            }
            let found = (self.sign.iter().enumerate())
                .filter(|(_, sign)| !sign.ipa.is_empty() && rest.starts_with(&*sign.ipa))
                .max_by_key(|(_, sign)| sign.ipa.len());
            let Some((index, sign)) = found else {
                let at = text[..text.len() - rest.len()].chars().count() + 1;
                return Err(format!(
                    "\"{text}\": the sign \"{first}\" (its {at}.) is not in the table of sounds"
                ));
            };
            signs.push(index);
            rest = &rest[sign.ipa.len()..];
        }
        let full = |&k: &usize| self.sign[k].vowel.is_some() && self.sign[k].hold == 0.0;
        let mut vowels = (0..signs.len()).filter(|&k| full(&signs[k]));
        match (vowels.next(), vowels.next()) {
            (Some(vowel), None) => Ok(Syllable { signs, vowel }),
            (None, _) => Err(format!("\"{text}\": a syllable with no vowel")),
            _ => Err(format!("\"{text}\": a syllable with two vowels")),
        }
    }
}

/// A score with its words laid out: its breaths begun as early as their first consonants need, its
/// sounds' numbers, and their records, one note's after another's.
pub(crate) struct Sung {
    pub(crate) score: Score,
    pub(crate) phones: Vec<Phone>,
    pub(crate) sounds: Vec<Ramp>,
}

/// `score`'s words laid out, channel `c`'s as `singers[c]` sings them.
pub(crate) fn lay(
    score: &Score,
    singers: &[Option<&Singer>],
    ipa: &Alphabet,
) -> Result<Sung, Refusal> {
    let mut sung = Sung {
        score: score.clone(),
        phones: Vec::new(),
        sounds: Vec::new(),
    };
    let mut layer = Layer {
        ipa,
        tempo: &score.tempo,
        made: Vec::new(),
        out: &mut sung,
        note: 0,
    };
    let mut first = 0;
    while let Some(word) = score.words.get(first) {
        let words = &score.words[first..];
        let count = words.partition_point(|w| w.note == word.note);
        let channel = score.notes[word.note as usize].channel;
        let Some(singer) = singers[usize::from(channel)] else {
            return Err(Refusal::NoSinger { channel });
        };
        layer.note = word.note;
        layer.breath(singer, &words[..count], first)?;
        first += count;
    }
    sung.sort();
    Ok(sung)
}

/// The work of laying a breath's words out.
struct Layer<'a> {
    ipa: &'a Alphabet,
    tempo: &'a TempoMap,
    /// The phones made: whose, of which sign.
    made: Vec<(&'a Singer, usize)>,
    out: &'a mut Sung,
    note: u32,
}

impl<'a> Layer<'a> {
    /// The words of one breath, `first` the index of the first.
    fn breath(&mut self, singer: &'a Singer, words: &[Word], first: usize) -> Result<(), Refusal> {
        let score = &self.out.score;
        let note = score.notes[self.note as usize];
        let (onset, end) = (self.ticks(note.onset)?, self.ticks(note.end())?);
        // What is free before it: up to the voice's last note, or where the piece or its loop begins.
        let turn = score.looped.map_or(Ok(0), |l| self.ticks(l.from))?;
        let mut free = if onset >= turn { turn } else { 0 };
        let before = score.notes[..self.note as usize].iter();
        if let Some(last) = before.rev().find(|n| n.channel == note.channel) {
            free = free.max(self.ticks(last.end())?);
        }
        let mut read = Vec::with_capacity(words.len());
        for (k, word) in words.iter().enumerate() {
            let syllable = self.ipa.read(&word.text).map_err(|why| Refusal::Word {
                word: first + k,
                why,
            })?;
            read.push((self.ticks(word.at)?, syllable));
        }
        let start = read[0].1.signs[read[0].1.vowel];
        let mut vowel = self.phone(singer, start)?;
        self.record(
            RampParam::Vowel,
            onset..onset,
            vowel,
            i64::from(vowel) * ONE,
        );
        for k in 0..=read.len() {
            // The sounds between two vowels: how the last syllable ends and the next begins.
            let ending = (k.checked_sub(1)).map(|k| &read[k].1);
            let next = read.get(k);
            let mut sounds: Vec<usize> = Vec::new();
            sounds.extend(ending.iter().flat_map(|s| &s.signs[s.vowel + 1..]));
            sounds.extend(next.iter().flat_map(|(_, s)| &s.signs[..s.vowel]));
            let place = next.map_or(end, |(at, _)| *at);
            let need: f64 = sounds.iter().map(|&s| self.ipa.sign[s].hold).sum();
            // A vowel straight after a vowel is glided to.
            let open = (sounds.last()).is_none_or(|&s| self.ipa.sign[s].vowel.is_some());
            let glide = if open && ending.is_some() && next.is_some() {
                self.ipa.glide
            } else {
                0.0
            };
            let need = self.length(need + glide, place);
            let (from, to) = if k == 0 {
                let from = place.saturating_sub(need).max(free.min(place));
                let own = read.get(1).map_or(end, |(at, _)| *at) - place;
                let most = (own as f64 * self.ipa.share) as u64;
                (from, place + (need - (place - from)).min(most))
            } else {
                let most = ((place - read[k - 1].0) as f64 * self.ipa.share) as u64;
                (place - need.min(most), place)
            };
            if k == 0 && from < onset {
                self.begin(from, note.end())?;
            }
            let pace = (to - from) as f64 / need.max(1) as f64;
            // One after another; `run` is where the vowels' glide has got to.
            let (mut at, mut run) = (from, from);
            let ended = ending.map_or(0, |s| s.signs.len() - s.vowel - 1);
            for (i, &sound) in sounds.iter().enumerate() {
                if i == ended {
                    self.step(place, at)?;
                }
                let sign = &self.ipa.sign[sound];
                let until = (at + (pace * self.length(sign.hold, place) as f64) as u64).min(to);
                let phone = self.phone(singer, sound)?;
                if sign.vowel.is_some() {
                    self.record(RampParam::Vowel, at..until, vowel, i64::from(phone) * ONE);
                    (vowel, run) = (phone, until);
                } else {
                    let pace = (pace * ONE as f64) as i64;
                    self.record(RampParam::Consonant, at..until, phone, pace);
                }
                at = until;
            }
            if ended == sounds.len() {
                self.step(place, at)?;
            }
            if let Some((_, syllable)) = next
                && k > 0
            {
                let phone = self.phone(singer, syllable.signs[syllable.vowel])?;
                self.record(RampParam::Vowel, run..to, vowel, i64::from(phone) * ONE);
                vowel = phone;
            }
        }
        Ok(())
    }

    fn ticks(&self, at: Time) -> Result<u64, Error> {
        (self.tempo.ticks(at)).ok_or_else(|| Error::invalid(format!("{at} is off the grid")))
    }

    /// `seconds` in ticks, at the tempo just before `at`.
    fn length(&self, seconds: f64, at: u64) -> u64 {
        let segments = self.tempo.segments();
        let k = segments.partition_point(|s| s.from() < at).max(1) - 1;
        let whole = segments[k].period() as f64 / self.tempo.base() as f64;
        (seconds / whole * self.tempo.grid() as f64) as u64
    }

    /// The breath begins at `from`, before its first beat, and ends where it did.
    fn begin(&mut self, from: u64, end: Time) -> Result<(), Error> {
        let onset = (i64::try_from(from)
            .ok()
            .zip(i64::try_from(self.tempo.grid()).ok()))
        .and_then(|(from, grid)| Time::new(from, grid));
        let note = &mut self.out.score.notes[self.note as usize];
        let length = onset.and_then(|onset| end.checked_sub(onset));
        let (Some(onset), Some(length)) = (onset, length) else {
            return Err(Error::invalid("a breath past the arithmetic"));
        };
        (note.onset, note.length) = (onset, length);
        Ok(())
    }

    /// The note's pitch that steps at `at` steps at `from`.
    fn step(&mut self, at: u64, from: u64) -> Result<(), Error> {
        let grid = i64::try_from(self.tempo.grid()).unwrap_or(i64::MAX);
        let time = |t: u64| i64::try_from(t).ok().and_then(|t| Time::new(t, grid));
        let (Some(at), Some(from)) = (time(at), time(from)) else {
            return Err(Error::invalid("a word past the arithmetic"));
        };
        let ramps = &mut self.out.score.note_ramps;
        let first = ramps.partition_point(|r| r.note < self.note);
        for r in ramps[first..]
            .iter_mut()
            .take_while(|r| r.note == self.note)
        {
            if r.param == NoteParam::Pitch && r.from == at {
                r.from = from;
            }
        }
        Ok(())
    }

    /// The number of `sign`'s phone for `singer`, made the first time it is asked for.
    fn phone(&mut self, singer: &'a Singer, sign: usize) -> Result<u32, Error> {
        let same = |made: &(&Singer, usize)| core::ptr::eq(made.0, singer) && made.1 == sign;
        if let Some(k) = self.made.iter().position(same) {
            return Ok(k as u32);
        }
        let row = &self.ipa.sign[sign];
        let mut phone = row.consonant;
        if let Some(mix) = &row.vowel {
            let formants = mix.formants(&singer.sings(&self.ipa.vowels));
            phone.mouth = formants.ok_or_else(|| {
                Error::invalid(format!(
                    "no {:?} has a vowel \"{}\" is of",
                    singer.part, row.ipa
                ))
            })?;
        } else {
            // The mouth is times the singer's size as it sings.
            let shorter = singer.shorter(REFERENCE, &self.ipa.vowels) / singer.size;
            let places = phone.mouth.iter_mut().map(|formant| &mut formant[0]);
            places
                .chain([&mut phone.nose[0], &mut phone.dip[0], &mut phone.noise[0]])
                .for_each(|place| *place *= shorter);
        }
        self.made.push((singer, sign));
        self.out.phones.push(phone);
        Ok(self.made.len() as u32 - 1)
    }

    fn record(&mut self, param: RampParam, place: Range<u64>, phone: u32, end: i64) {
        self.out.sounds.push(Ramp {
            owner: self.note,
            param,
            from: place.start,
            to: place.end,
            start: (i64::from(phone) * ONE) as i32,
            end: end as i32,
        });
    }
}

impl Sung {
    /// The notes in the order of their onsets again, and what is theirs with them.
    fn sort(&mut self) {
        let notes = &mut self.score.notes;
        notes.sort_by_key(|n| (n.onset, n.channel, n.pitch));
        let mut place = vec![0; notes.len()];
        for (k, note) in notes.iter_mut().enumerate() {
            place[note.id as usize] = k as u32;
            note.id = k as u32;
        }
        let ramps = &mut self.score.note_ramps;
        ramps
            .iter_mut()
            .for_each(|r| r.note = place[r.note as usize]);
        ramps.sort_by_key(|r| (r.note, r.from, r.param));
        (self.sounds.iter_mut()).for_each(|r| r.owner = place[r.owner as usize]);
        self.sounds.sort_by_key(|r| (r.owner, r.from));
    }
}
