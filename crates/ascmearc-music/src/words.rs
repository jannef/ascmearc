//! Words, written in the phonetic alphabet: the table of its signs, the reader of a syllable, and
//! where each sound begins and ends.
//!
//! **The vowel is on the beat.** A syllable's vowel begins where its note does. The consonants
//! before it, and those that end the syllable before, take their time from the note before: at most
//! [`Alphabet::share`] of it, and when they need more all are shortened alike, so none is lost. The
//! consonants that begin a breath begin before the beat, in the rest; with no rest there they push
//! into their own note. A held syllable and a skipped note keep the vowel, and a breath with no
//! syllable at all is sung on the patch's own. The last consonants of a breath are longer and go on into
//! the rest. The pitch steps within the consonants.
//!
//! What a vowel is, is the singer's: a sign says how much of each of the five vowels every kind of
//! voice has it is ([`Mix`]). A consonant's places are the [`REFERENCE`]'s, and are moved by how
//! much shorter the singer's throat is ([`Singer::shorter`]). Who sings is apart from what is sung.

use alloc::string::String;
use alloc::vec::Vec;
use core::ops::{Range, RangeInclusive};

use ascmearc_score::fixed::Fixed;
use ascmearc_score::score::{NoteParam, Score, Word};
use ascmearc_score::time::{TempoMap, Time};
use ascmearc_synth::Phone;
use ascmearc_synth::sound::{Formants, Part, Singer, Vowel, VowelRow};

use crate::Error;
use crate::packed::{ONE, Ramp, RampParam};
use crate::playback::Refusal;

/// Whose mouth, at size 1, the table's consonants are written for.
const REFERENCE: Part = Part::Alto;

/// The vowel of a syllable with no stress.
const WEAK: &str = "ə";

/// The signs a piece's words may use, and what all of them share.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Alphabet {
    /// The most of a note the consonants after it may take.
    pub share: f64,
    /// Where they need more, all but the stops shrink to this share of their length first.
    pub least: f64,
    /// Seconds from a vowel to one that follows with no consonant between.
    pub glide: f64,
    /// A breath's last consonants are so much longer: hums, hisses, and stops,
    pub last: [f64; 3],
    /// and this share of them lies before its written end.
    pub before: f64,
    /// The rest go on into the rest after it, over this share of it at most,
    pub spill: f64,
    /// and leave so many seconds free before the next breath.
    pub free: f64,
    /// Two consonants of one place are one, so much longer.
    pub held: f64,
    /// Where in the consonants' time the pitch leaves for a lower note, and for a higher one.
    pub falls: f64,
    /// See `falls`.
    pub rises: f64,
    /// The signs.
    pub sign: Vec<Sign>,
    /// The five vowels of each kind of voice: given by the program, from the synthesiser's own rows.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub vowels: Vec<VowelRow>,
}

/// A sign of the phonetic alphabet, a vowel or a consonant.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Sign {
    /// As written, its marks with it.
    pub ipa: String,
    /// Seconds a consonant is held, or the end of a diphthong takes to come; 0 for a full vowel,
    /// which lasts as long as its note.
    #[cfg_attr(feature = "serde", serde(default))]
    pub hold: f64,
    /// The sign it is sung as before a full vowel, at a breath's beginning and after a consonant.
    #[cfg_attr(feature = "serde", serde(default))]
    pub rolled: Option<String>,
    /// A vowel's place among the singer's own.
    #[cfg_attr(feature = "serde", serde(default))]
    pub vowel: Option<Mix>,
    /// A consonant's place.
    #[cfg_attr(feature = "serde", serde(default))]
    pub consonant: Phone,
}

/// How a consonant sounds.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Hum,
    Hiss,
    Stop,
}

impl Sign {
    fn kind(&self) -> Kind {
        match &self.consonant {
            phone if phone.burst > 0.0 => Kind::Stop,
            phone if phone.noise[3] > 0.0 => Kind::Hiss,
            _ => Kind::Hum,
        }
    }
}

impl Sign {
    fn check(&self) -> Result<(), String> {
        let consonant = &self.consonant;
        let Some(mix) = &self.vowel else {
            if *consonant == Phone::default() {
                return Err("neither a vowel nor a consonant".into());
            }
            within("hold", self.hold, &(0.005..=1.0))?;
            for [place, lean, loss] in consonant.mouth {
                within("a place", place, &HERTZ)?;
                within("a lean", lean, &(0.0..=1.0))?;
                within("a loss", loss, &DB)?;
            }
            let Phone {
                into, out, shut, ..
            } = *consonant;
            for (name, x) in [("into", into), ("out", out), ("shut", shut)] {
                within(name, x, &(0.001..=1.0))?;
            }
            let ([place, db, width], [dip, swallowed]) = (consonant.nose, consonant.dip);
            within("the nose's dB", db, &DB)?;
            for (name, place, width) in [("nose", place, width), ("dip", dip, swallowed)] {
                if [place, width] != [0.0; 2] {
                    within(name, place, &HERTZ)?;
                    within(name, width, &HERTZ)?;
                }
            }
            let [place, lean, db, width] = consonant.noise;
            if consonant.noise != [0.0; 4] {
                within("the noise's place", place, &HERTZ)?;
                within("the noise's lean", lean, &(0.0..=1.0))?;
                within("the noise's dB", db, &DB)?;
                within("the noise's width", width, &HERTZ)?;
            }
            within("burst", consonant.burst, &(0.0..=0.5))?;
            let [times, db, differ, up] = consonant.beats;
            if consonant.beats != [0.0; 4] {
                within("the beats a second", times, &(5.0..=100.0))?;
                within("the beats' dB", db, &DB)?;
                within("the beats' share", differ, &(0.0..=0.9))?;
                within("the beats' share", up, &(0.05..=1.0))?;
            }
            let [db, share] = consonant.breath;
            within("the breath's dB", db, &DB)?;
            within("the breath's share", share, &(0.0..=1.0))?;
            return Ok(());
        };
        if *consonant != Phone::default() {
            return Err("a vowel and a consonant".into());
        }
        within("hold", self.hold, &(0.0..=1.0))?;
        let shares = [mix.ah, mix.ooh, mix.oh, mix.eh, mix.ee];
        for share in shares {
            within("a vowel's share", share, &(0.0..=1.0))?;
        }
        within("the vowels' shares", shares.iter().sum(), &(0.9..=1.1))
    }
}

/// What a number of a sound may be, in hertz and in dB.
const HERTZ: RangeInclusive<f64> = 20.0..=20000.0;
const DB: RangeInclusive<f64> = -60.0..=60.0;

fn within(what: &str, x: f64, range: &RangeInclusive<f64>) -> Result<(), String> {
    if range.contains(&x) {
        return Ok(());
    }
    let (from, to) = (range.start(), range.end());
    Err(format!("{what}: {x} is not from {from} to {to}"))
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
    /// Whether every number is in its range, so that what is packed from it is a sound. The error
    /// names the sign.
    pub fn check(&self) -> Result<(), String> {
        let share = 0.0..=1.0;
        // A consonant is packed as at most twice its own length.
        let times = 0.5..=2.0;
        for (name, x, range) in [
            ("share", self.share, &share),
            ("least", self.least, &share),
            ("glide", self.glide, &share),
            ("last", self.last[0], &times),
            ("last", self.last[1], &times),
            ("last", self.last[2], &times),
            ("before", self.before, &share),
            ("spill", self.spill, &share),
            ("free", self.free, &share),
            ("held", self.held, &times),
            ("falls", self.falls, &share),
            ("rises", self.rises, &share),
        ] {
            within(name, x, range)?;
        }
        for (k, sign) in self.sign.iter().enumerate() {
            let ipa = &sign.ipa;
            if ipa.is_empty() {
                return Err(format!("the {}. sign is empty", k + 1));
            }
            if self.sign[..k].iter().any(|other| other.ipa == *ipa) {
                return Err(format!("a second row for the sign \"{ipa}\""));
            }
            (sign.check()).map_err(|why| format!("the sign \"{ipa}\": {why}"))?;
            if let Some(rolled) = &sign.rolled
                && !self.sign.iter().any(|other| other.ipa == *rolled)
            {
                return Err(format!("the sign \"{ipa}\": no sign \"{rolled}\" to roll as"));
            }
        }
        Ok(())
    }

    /// Whether two signs are consonants of one kind made at one place, both with a voice or neither.
    fn same(&self, one: usize, two: usize) -> bool {
        let [one, two] = [one, two].map(|k| &self.sign[k]);
        let place = |sign: &Sign| [1, 2].map(|k| [0, 1].map(|x| sign.consonant.mouth[k][x]));
        let alike = one.kind() == two.kind() && one.consonant.voiced() == two.consonant.voiced();
        one.vowel.is_none() && two.vowel.is_none() && alike && place(one) == place(two)
    }

    /// The sign `sound` is sung as where it rolls, before the vowel `before`.
    fn rolled(&self, sound: usize, before: usize) -> usize {
        let name = self.sign[sound].rolled.as_ref();
        let long = name.and_then(|name| self.sign.iter().position(|sign| sign.ipa == *name));
        long.filter(|_| self.sign[before].ipa != WEAK)
            .unwrap_or(sound)
    }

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
        let (mut onset, end) = (self.ticks(note.onset)?, self.ticks(note.end())?);
        // What is free before it: up to the voice's last note, or where the piece or its loop begins.
        let turn = score.looped.map_or(Ok(0), |l| self.ticks(l.from))?;
        let mut free = if onset >= turn { turn } else { 0 };
        let before = score.notes[..self.note as usize].iter();
        if let Some(last) = before.rev().find(|n| n.channel == note.channel) {
            free = free.max(self.ticks(last.end())?);
        }
        // And after it: up to the voice's next note, or where the piece ends.
        let mut until = self.ticks(score.length)?;
        let after = score.notes[self.note as usize + 1..].iter();
        for next in after.filter(|n| n.channel == note.channel).take(1) {
            let onset = self.ticks(next.onset)?;
            until = until.min(onset.saturating_sub(self.length(self.ipa.free, onset)));
        }
        let rest = (self.ipa.spill * until.saturating_sub(end) as f64) as u64;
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
            let ends = ending.map_or(&[][..], |s| &s.signs[s.vowel + 1..]);
            let begins = next.map_or(&[][..], |(_, s)| &s.signs[..s.vowel]);
            let (mut sounds, mut ended) = (Vec::<(usize, f64)>::new(), ends.len());
            for (i, &sound) in ends.iter().chain(begins).enumerate() {
                let starts = k == 0 || ends.len() + begins.len() > 1;
                let sound = match next {
                    Some((_, s)) if starts && i + 1 == ends.len() + s.vowel => {
                        self.ipa.rolled(sound, s.signs[s.vowel])
                    }
                    _ => sound,
                };
                let sign = &self.ipa.sign[sound];
                let hold = sign.hold;
                let longer = if next.is_none() {
                    self.ipa.last[sign.kind() as usize]
                } else {
                    1.0
                };
                match sounds.last_mut() {
                    // The mouth shuts once and lets go once.
                    Some(last) if self.ipa.same(last.0, sound) => {
                        *last = (sound, hold * self.ipa.held.max(longer));
                        // One that both syllables share is the second's, whose pitch it takes.
                        ended -= usize::from(i <= ends.len());
                    }
                    _ => sounds.push((sound, hold * longer)),
                }
            }
            let place = next.map_or(end, |(at, _)| *at);
            let need: f64 = sounds.iter().map(|&(_, hold)| hold).sum();
            // A vowel straight after a vowel is glided to.
            let open = (sounds.last()).is_none_or(|&(s, _)| self.ipa.sign[s].vowel.is_some());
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
                // The last go on into the rest.
                let after = if next.is_none() { rest } else { 0 };
                let need = need.min(most + after);
                let before = ((need as f64 * self.ipa.before) as u64).min(most);
                let before = before.max(need.saturating_sub(after));
                let from = place - if next.is_none() { before } else { need };
                (from, from + need)
            };
            if from < onset || to > end {
                onset = onset.min(from);
                self.sound(onset, to.max(end))?;
            }
            let firm = |s: usize| self.ipa.sign[s].kind() == Kind::Stop;
            let stops: f64 = (sounds.iter().filter(|(s, _)| firm(*s)))
                .map(|&(_, hold)| self.length(hold, place) as f64)
                .sum();
            let (room, others) = ((to - from) as f64, (need as f64 - stops).max(1.0));
            let soft = ((room - stops) / others).max(self.ipa.least).min(1.0);
            let pace = (room / (stops + soft * others)).min(1.0);
            // One after another; `run` is where the vowels' glide has got to.
            let (mut at, mut run) = (from, from);
            for (i, &(sound, hold)) in sounds.iter().enumerate() {
                if i == ended {
                    self.step(place, (at, to))?;
                }
                let sign = &self.ipa.sign[sound];
                let pace = pace * if firm(sound) { 1.0 } else { soft };
                let until = (at + (pace * self.length(hold, place) as f64) as u64).min(to);
                let phone = self.phone(singer, sound)?;
                if sign.vowel.is_some() {
                    self.record(RampParam::Vowel, at..until, vowel, i64::from(phone) * ONE);
                    (vowel, run) = (phone, until);
                } else {
                    let pace = (pace * (hold / sign.hold) * ONE as f64) as i64;
                    self.record(RampParam::Consonant, at..until, phone, pace);
                }
                at = until;
            }
            if ended == sounds.len() {
                self.step(place, (at, at))?;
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

    /// The breath sounds from `from` to `to`: from before its first beat, and past its written end.
    fn sound(&mut self, from: u64, to: u64) -> Result<(), Error> {
        let onset = self.time(from)?;
        let length = self.time(to)?.checked_sub(onset);
        let note = &mut self.out.score.notes[self.note as usize];
        note.onset = onset;
        note.length = length.ok_or_else(|| Error::invalid("a breath past the arithmetic"))?;
        Ok(())
    }

    /// The note's pitch that steps at `beat` steps while its consonants are sung, `from` to `to`, but
    /// no sooner than half way from the step in front of it: a short note held there is heard.
    fn step(&mut self, beat: u64, (from, to): (u64, u64)) -> Result<(), Error> {
        let at = self.time(beat)?;
        let ramps = &self.out.score.note_ramps;
        let (mut before, mut last) = (Fixed::ZERO, None);
        let first = ramps.partition_point(|r| r.note < self.note);
        let own = ramps[first..].iter().take_while(|r| r.note == self.note);
        for (k, r) in (first..).zip(own) {
            if r.param != NoteParam::Pitch {
                continue;
            }
            if r.from == at {
                let leaves = if r.start > before {
                    self.ipa.rises
                } else {
                    self.ipa.falls
                };
                let mut place = from + ((to - from) as f64 * leaves) as u64;
                if let Some(last) = last {
                    place = place.max(self.ticks(last)?.midpoint(beat));
                }
                self.out.score.note_ramps[k].from = self.time(place)?;
                break;
            }
            (before, last) = (r.end, Some(r.from));
        }
        Ok(())
    }

    /// `ticks` as the score counts.
    fn time(&self, ticks: u64) -> Result<Time, Error> {
        let grid = i64::try_from(self.tempo.grid()).ok();
        (i64::try_from(ticks).ok().zip(grid))
            .and_then(|(t, grid)| Time::new(t, grid))
            .ok_or_else(|| Error::invalid("a word past the arithmetic"))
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
