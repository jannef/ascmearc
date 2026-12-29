//! The voices of a piece that networks sing or play (`[[voice]].network`), and not the synthesiser:
//! what a program that runs the networks reads of a piece. The synth's own tables hold nothing of
//! them, and the voice count and the work of [`pack`](crate::pack()) leave them out.
//!
//! A packed piece and a timed score hold their notes after the synth's, each a **breath**: of a voice
//! that sings words the notes up to a rest or a breath mark, of any other what one player of it plays
//! with no long rest (`passages.rs`). In it are
//!
//! - the notes as they are written ([`Written`]): each on its beat, with its own key, loudness,
//!   marks, and stress;
//! - the swells inside them ([`Swell`]), where a hairpin rises or falls under a held note;
//! - its sounds ([`Sung`]), if it has words: which of the piece's signs is sung when. A breath begins
//!   as early as its first consonants need, and lasts as long as its last do.
//!
//! The signs ([`Networks::signs`]) are the rows of the table of the phonetic alphabet that the piece
//! uses, as the table has them: a consonant's numbers are not moved into any singer's mouth, and a
//! vowel is shares of ah, ooh, oh, eh, and ee, by name and in this order.

use core::ops::Range;

use alloc::borrow::ToOwned;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use ascmearc_score::fixed::Fixed;
use ascmearc_score::score::{Marks, Note, NoteParam, NoteRamp, Score};
use ascmearc_score::time::Time;
use ascmearc_synth::phone::within;
use ascmearc_synth::{Formant, Phone};

use crate::Error;
use crate::bytes::{In, Out};
use crate::packed::{ONE, Ramp, RampParam, write_phone};
use crate::timed::TimedScore;
use crate::tones;
use crate::words::{Language, Mix, Sign, WeakStop};

/// The most letters (bytes) of a network's name.
pub const NAME: usize = 64;

/// The networks a piece names, and the signs of their words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Networks {
    /// Each once, in the order of their first use.
    pub names: Vec<String>,
    /// Each once: the vowel a mouth relaxes to ([`Alphabet::weak`](crate::words::Alphabet::weak)),
    /// then in the order of their first use. None without words.
    pub signs: Vec<Sign>,
    /// [`Alphabet::beside`](crate::words::Alphabet::beside).
    pub beside: f64,
    /// Where in the consonants' time the pitch leaves for a lower note, and for a higher one
    /// ([`Alphabet::falls`](crate::words::Alphabet::falls)).
    pub turns: [f64; 2],
    /// How the piece's language says its consonants.
    pub language: Language,
    /// The tones its notes have, each the filters of one instrument ([`crate::tones`]).
    pub tones: Vec<Vec<Formant>>,
}

impl Networks {
    pub(crate) fn write(&self, out: &mut Out) {
        let text = |out: &mut Out, text: &str| {
            out.len(text.len());
            out.0.extend_from_slice(text.as_bytes());
        };
        out.len(self.names.len());
        self.names.iter().for_each(|name| text(out, name));
        out.len(self.signs.len());
        for sign in &self.signs {
            text(out, &sign.ipa);
            out.f64(sign.hold);
            out.f64(sign.sag);
            out.u8(u8::from(sign.vowel.is_some()));
            let mix = sign.vowel.unwrap_or_default();
            [mix.ah, mix.ooh, mix.oh, mix.eh, mix.ee]
                .into_iter()
                .for_each(|share| out.f64(share));
            write_phone(out, sign.consonant);
            // What a sign lacks: a hiss grows as its vowel does, and none ends in no time.
            let [share, middle] = sign.follows.unwrap_or([1.0, 0.0]);
            [share, middle, sign.ends.unwrap_or(0.0)]
                .into_iter()
                .for_each(|x| out.f64(x));
        }
        if !self.signs.is_empty() {
            out.f64(self.beside);
            self.turns.into_iter().for_each(|x| out.f64(x));
            out.f64(self.language.gone);
            out.u8(u8::from(self.language.weak_stop.is_some()));
            let mut rule = self.language.weak_stop.unwrap_or_default();
            rule.numbers().into_iter().for_each(|x| out.f64(*x));
        }
        out.len(self.tones.len());
        for bells in &self.tones {
            out.len(bells.len());
            (bells.iter().flat_map(|b| [b.freq, b.gain, b.q])).for_each(|x| out.f64(x));
        }
    }

    /// [`Networks::write`] read back, each sign checked.
    pub(crate) fn read(input: &mut In<'_>) -> Result<Networks, Error> {
        let text = |input: &mut In<'_>| {
            let size = input.u32()? as usize;
            let text = core::str::from_utf8(input.slice(size)?);
            (text.ok().filter(|t| !t.is_empty() && t.len() <= NAME))
                .map(str::to_owned)
                .ok_or_else(|| Error::damaged("a network's name or a sign that is no text"))
        };
        let mut out = Networks::default();
        for _ in 0..input.count(4)? {
            out.names.push(text(input)?);
        }
        for _ in 0..input.count(4)? {
            let (ipa, hold, sag) = (text(input)?, input.f64()?, input.f64()?);
            let vowel = match input.u8()? {
                0 => false,
                1 => true,
                other => return Err(Error::damaged(format!("a vowel's byte of {other}"))),
            };
            let mix = Mix {
                ah: input.f64()?,
                ooh: input.f64()?,
                oh: input.f64()?,
                eh: input.f64()?,
                ee: input.f64()?,
            };
            let mut consonant = Phone::default();
            for x in consonant.numbers() {
                *x = input.f64()?;
            }
            let follows = [input.f64()?, input.f64()?];
            let ends = input.f64()?;
            let sign = Sign {
                follows: (follows != [1.0, 0.0]).then_some(follows),
                ends: (ends != 0.0).then_some(ends),
                ipa,
                hold,
                sag,
                rolled: None,
                after: None,
                melts: None,
                vowel: vowel.then_some(mix),
                consonant,
            };
            (sign.check())
                .map_err(|why| Error::damaged(format!("the sign \"{}\": {why}", sign.ipa)))?;
            out.signs.push(sign);
        }
        let strange = |sign: &&Sign| ascmearc_neural::Sign::of(&sign.ipa).is_none();
        if let Some(sign) = out.signs.iter().find(strange) {
            let why = format!("the sign \"{}\", which no voice says", sign.ipa);
            return Err(Error::damaged(why));
        }
        if !out.signs.is_empty() {
            if out.signs[0].vowel.is_none() {
                return Err(Error::damaged("the mouth relaxes to a consonant"));
            }
            out.beside = input.f64()?;
            within("beside", out.beside, -200.0..=0.0).map_err(Error::damaged)?;
            out.turns = [input.f64()?, input.f64()?];
            for turn in out.turns {
                within("turns", turn, 0.0..=1.0).map_err(Error::damaged)?;
            }
            out.language.gone = input.f64()?;
            let weak = input.u8()? != 0;
            let mut rule = WeakStop::default();
            for x in rule.numbers() {
                *x = input.f64()?;
            }
            out.language.weak_stop = weak.then_some(rule);
            out.language.check().map_err(Error::damaged)?;
        }
        for _ in 0..input.count(4)? {
            let mut bells = Vec::new();
            for _ in 0..input.count(24)? {
                bells.push(Formant {
                    freq: input.f64()?,
                    gain: input.f64()?,
                    q: input.f64()?,
                });
            }
            tones::check(&bells).map_err(Error::damaged)?;
            out.tones.push(bells);
        }
        Ok(out)
    }

    /// A breath's line against the range of its values, and the signs it names against their kind.
    pub(crate) fn holds(&self, param: RampParam, start: f64, end: f64) -> bool {
        let one = ONE as f64;
        let within =
            |x: f64, (low, high): (i64, i64)| x * one >= low as f64 && x * one <= high as f64;
        let Some([first, last]) = param.of_breath(self.signs.len(), self.tones.len()) else {
            return false;
        };
        let vowel = |x: f64| self.signs[x as usize].vowel.is_some();
        within(start, first)
            && within(end, last)
            && match param {
                RampParam::Vowel => vowel(start) && vowel(end),
                RampParam::Consonant | RampParam::Last => !vowel(start),
                _ => true,
            }
    }
}

/// The written notes of `note`, a breath that is written to end at `end`, and their swells: each note
/// from where its pitch steps to where the next one's does. One that is slid into is written where the
/// slide ends.
pub(crate) fn written(
    score: &Score,
    note: &Note,
    end: Time,
    ticks: impl Fn(Time) -> Result<u64, Error>,
    toned: &BTreeMap<(u16, u16), u16>,
) -> Result<Vec<Ramp>, Error> {
    let own = |param| {
        let ramps = score.ramps_of(note.id).iter();
        ramps.filter(|r| r.param == param).collect::<Vec<_>>()
    };
    let (steps, levels) = (own(NoteParam::Pitch), own(NoteParam::Gain));
    let mixes = own(NoteParam::Mix);
    let line = |param, (from, to), start, end| {
        Ok::<Ramp, Error>(Ramp {
            owner: note.id,
            param,
            from: ticks(from)?,
            to: ticks(to)?,
            start,
            end,
        })
    };
    let mut out = Vec::with_capacity(steps.len().max(1));
    // How loud it is played: its level without what the mix has of it. `after`: just after `at`.
    let level = |at: Time, after: bool| {
        let own = note.gain.raw().saturating_sub(note.mix.raw());
        let moved = value(&levels, at, after)?.saturating_sub(value(&mixes, at, after)?);
        Ok::<i32, Error>(own.saturating_add(moved))
    };
    let marks = score.marks_of(note.id);
    let words = score.words_of(note.id);
    let mut write = |from: Time, to: Time, key| {
        out.push(line(
            RampParam::Written,
            (from, to),
            key,
            level(from, true)?,
        )?);
        let marked = marks.iter().find(|m| m.at == from);
        let marks = marked.map_or(0, |m| m.marks.bits());
        let begun = words.iter().find(|w| from <= w.at && w.at < to);
        let stress = begun.map_or(Stress::None, |w| Stress::of(&w.text));
        if marks != 0 || stress != Stress::None {
            let raw = |n: u8| Fixed::int(n.into()).map_or(0, Fixed::raw);
            let (marks, stress) = (raw(marks), raw(stress as u8));
            out.push(line(RampParam::Marks, (from, to), marks, stress)?);
        }
        if let Some(m) = marked.filter(|m| m.vibrato != Fixed::ONE) {
            out.push(line(RampParam::Vibrato, (from, to), m.vibrato.raw(), 0)?);
        }
        let tone = marked.and_then(|m| toned.get(&(note.channel, m.tone?)));
        if let Some(tone) = tone {
            let tone = i32::from(*tone) * ONE as i32;
            out.push(line(RampParam::Tone, (from, to), tone, 0)?);
        }
        Ok::<(), Error>(())
    };
    if steps.is_empty() {
        write(note.onset, end, 0)?;
    }
    for (k, step) in steps.iter().enumerate() {
        let to = steps.get(k + 1).map_or(end, |next| next.from);
        write(step.from, to, step.end.raw())?;
    }
    for r in levels.iter().filter(|r| !r.eased) {
        let (start, end) = (level(r.from, true)?, level(r.to, false)?);
        out.push(line(RampParam::Gain, (r.from, r.to), start, end)?);
    }
    for r in &mixes {
        out.push(line(
            RampParam::Mix,
            (r.from, r.to),
            r.start.raw(),
            r.end.raw(),
        )?);
    }
    Ok(out)
}

/// The value of `lines` at `at`, or just after it, as the player reads them: the first one's holds
/// before it, and each one's end after it.
fn value(lines: &[&NoteRamp], at: Time, after: bool) -> Result<i32, Error> {
    let begun = |r: &&&NoteRamp| r.from < at || (after && r.from == at);
    let Some(r) = lines.iter().rfind(begun) else {
        return Ok(lines.first().map_or(0, |r| r.start.raw()));
    };
    if r.to <= at {
        return Ok(r.end.raw());
    }
    let inside = || {
        let share = (at.checked_sub(r.from)?).checked_div(r.to.checked_sub(r.from)?)?;
        let moved = r.end.checked_sub(r.start)?.ratio().checked_mul(share)?;
        Fixed::nearest(r.start.ratio().checked_add(moved)?)
    };
    (inside().map(Fixed::raw)).ok_or_else(|| Error::invalid("a level past the arithmetic"))
}

/// A breath of a voice a network sings, or a passage of one it plays. Its samples are at
/// [`TimedScore::rate`]; `at` counts from its pass's origin, as a note's of the synth does.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Breath {
    /// Where its first sound begins, before the beat when that is a consonant.
    pub at: i64,
    /// Its samples, up to the end of its last consonant.
    pub length: u64,
    /// An index into [`Networks::names`].
    pub network: u16,
    /// Its voice: an index into the score's channels.
    pub channel: u16,
    /// How many sing it.
    pub players: u16,
    /// A seed of its own.
    pub seed: u64,
    /// dB of its voice in the mix, the piece's with it: how loud it is heard, not how it is sung.
    pub mix: f64,
    /// Its voice's gain, in dB, over the piece, to add to `mix`: the curves of the timed score
    /// ([`Tables::curve`](ascmearc_synth::Tables::curve)); none, 0 dB.
    pub gain: Range<u32>,
    /// Its voice's pan, −1 to 1, likewise.
    pub pan: Range<u32>,
    key: f64,
    lines: Range<u32>,
}

/// A note as it is written.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Written {
    /// Samples from the breath's beginning: its beat.
    pub from: i64,
    /// Where it ends: with words where the next begins, else as its gate has it.
    pub to: i64,
    /// Where the voice leaves for its pitch: before its beat, while its consonants are sung.
    pub leaves: i64,
    /// Semitones, 60 the middle C.
    pub key: f64,
    /// dB where it begins: its dynamic, its marks, and its expression, which are how it is sung.
    /// Nothing of the mix is in it, after a seam neither. **0 dB is the 0 of the piece's
    /// `[dynamics]`**, for whoever is told a loudness, and not a voice's usual level: one with no
    /// mark is at their `start`, which is their `mf` unless the piece says otherwise.
    pub gain: f64,
    /// How it is played. Its accent and its sfz are in its loudness too.
    pub marks: Marks,
    /// How much of the vibrato is left that its artist has by nature, 0 to 1.
    pub vibrato: f64,
    /// Its tone, an index into [`Networks::tones`]; `None`, its instrument's own.
    pub tone: Option<u16>,
    /// The stress of the syllable that begins on it; none on a note that one goes on over. After a
    /// rest a grace is on the beat, and so is what it is sung on.
    pub stress: Stress,
}

/// How much a syllable is stressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stress {
    /// No sign.
    #[default]
    None,
    /// `ˌ`, as a compound's second part is.
    Second,
    /// `ˈ`.
    Main,
}

impl Stress {
    fn of(syllable: &str) -> Stress {
        let has = |sign, stress| syllable.contains(sign).then_some(stress);
        has('ˈ', Stress::Main)
            .or(has('ˌ', Stress::Second))
            .unwrap_or_default()
    }

    fn of_number(number: f64) -> Stress {
        [Stress::None, Stress::Second, Stress::Main][(number as usize).min(2)]
    }
}

/// A hairpin under a held note: its loudness goes from one to the other in a straight line. A turn of
/// the tempo parts it in two.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Swell {
    /// Samples from the breath's beginning.
    pub from: i64,
    /// Where it ends.
    pub to: i64,
    /// dB at `from`, as [`Written::gain`] is.
    pub start: f64,
    /// dB at `to`.
    pub end: f64,
}

impl Swell {
    /// The dB at a sample of the breath from `from` on.
    pub(crate) fn value(&self, at: f64) -> f64 {
        let share = (at - self.from as f64) / (self.to - self.from).max(1) as f64;
        self.start + (self.end - self.start) * share.min(1.0)
    }
}

/// A sound of the words, from `from` to `to` in samples from the breath's beginning. A sign is an
/// index into [`Networks::signs`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sung {
    /// The vowel glides from one sign's to another's.
    Vowel {
        /// Where it leaves.
        from: i64,
        /// Where it has come.
        to: i64,
        /// The sign it leaves.
        leaves: u16,
        /// The sign it comes to, and stays at.
        comes: u16,
    },
    /// A consonant.
    Consonant {
        /// Where it begins.
        from: i64,
        /// Where it ends.
        to: i64,
        /// Its sign.
        sign: u16,
        /// How long its times are against its row's.
        pace: f64,
        /// Whether it comes after the breath's last vowel.
        last: bool,
        /// How much of a weak stop it is ([`Language::weak_stop`]), 0 to 1: as short as that
        /// already.
        weak: f64,
    },
}

impl<B: AsRef<[u8]>> TimedScore<B> {
    /// The networks' names and the signs of their words, read anew at each call, which allocates: to
    /// be asked once, and not on the thread that makes sound.
    pub fn networks(&self) -> Result<Networks, Error> {
        let mut input = In::at(self.cast(), 0);
        let networks = Networks::read(&mut input)?;
        input.done()?;
        Ok(networks)
    }

    /// How many breaths the networks have, all their voices' together, in the order they begin.
    pub fn breaths(&self) -> u32 {
        self.breath_counts().0
    }

    /// The first breath of the loop's body, those before it being the lead's; 0 without a loop.
    pub fn breaths_body(&self) -> u32 {
        self.breath_counts().1
    }

    /// Breath `k` of [`TimedScore::breaths`]; `None` past them.
    pub fn breath(&self, k: u32) -> Option<Breath> {
        (k < self.breaths()).then(|| {
            let note = self.note(self.notes() + k);
            let voice = self.channel(note.channel);
            Breath {
                at: note.at,
                length: note.length,
                network: note.patch,
                channel: note.channel,
                players: voice.players,
                seed: note.seed,
                gain: voice.gain,
                pan: voice.pan,
                mix: note.gain,
                key: note.pitch,
                lines: note.ramps,
            }
        })
    }

    /// `breath`'s notes as written, in order.
    pub fn written<'a>(&'a self, breath: &Breath) -> impl Iterator<Item = Written> + 'a {
        let key = breath.key;
        let lines = breath.lines.clone();
        let of = move |param| {
            let lines = lines.clone().map(|k| self.line(k));
            lines.filter_map(move |(p, line)| (p == Some(param)).then_some(line))
        };
        let mut marks = of(RampParam::Marks).peekable();
        let mut leaves = of(RampParam::Leaves).peekable();
        let mut vibrato = of(RampParam::Vibrato).peekable();
        let mut tone = of(RampParam::Tone).peekable();
        of(RampParam::Written).map(move |line| {
            while marks.next_if(|m| m.from < line.from).is_some() {}
            let marks = marks.next_if(|m| m.from == line.from);
            while leaves.next_if(|l| l.to < line.from).is_some() {}
            let leaves = leaves.next_if(|l| l.to == line.from);
            while vibrato.next_if(|v| v.from < line.from).is_some() {}
            let vibrato = vibrato.next_if(|v| v.from == line.from);
            while tone.next_if(|t| t.from < line.from).is_some() {}
            let tone = tone.next_if(|t| t.from == line.from);
            Written {
                leaves: leaves.map_or(line.from, |l| l.from),
                from: line.from,
                to: line.to,
                key: key + line.start,
                gain: line.end,
                marks: (marks.as_ref()).map_or(Marks::default(), |m| Marks::of_bits(m.start as u8)),
                stress: marks.map_or(Stress::None, |m| Stress::of_number(m.end)),
                vibrato: vibrato.map_or(1.0, |v| v.start),
                tone: tone.map(|t| t.start as u16),
            }
        })
    }

    /// `breath`'s swells, in order.
    pub fn swells<'a>(&'a self, breath: &Breath) -> impl Iterator<Item = Swell> + 'a {
        self.moves(breath, RampParam::Gain)
    }

    /// What the mix moves under `breath`, in dB over [`Breath::mix`], which a breath held over a seam
    /// alone has: nothing before the first of them, and after each what it ended with.
    pub fn mixes<'a>(&'a self, breath: &Breath) -> impl Iterator<Item = Swell> + 'a {
        self.moves(breath, RampParam::Mix)
    }

    fn moves<'a>(&'a self, breath: &Breath, of: RampParam) -> impl Iterator<Item = Swell> + 'a {
        let lines = breath.lines.clone().map(|k| self.line(k));
        lines.filter_map(move |(param, line)| {
            (param == Some(of)).then_some(Swell {
                from: line.from,
                to: line.to,
                start: line.start,
                end: line.end,
            })
        })
    }

    /// `breath`'s sounds, by where they begin; none without words.
    pub fn sounds<'a>(&'a self, breath: &Breath) -> impl Iterator<Item = Sung> + 'a {
        let lines = breath.lines.clone().map(|k| self.line(k));
        let mut weak = lines
            .clone()
            .filter(|(p, _)| *p == Some(RampParam::Weak))
            .peekable();
        lines.filter_map(move |(param, line)| {
            let (from, to) = (line.from, line.to);
            match param? {
                RampParam::Vowel => Some(Sung::Vowel {
                    from,
                    to,
                    leaves: line.start as u16,
                    comes: line.end as u16,
                }),
                param @ (RampParam::Consonant | RampParam::Last) => Some(Sung::Consonant {
                    from,
                    to,
                    sign: line.start as u16,
                    pace: line.end,
                    last: param == RampParam::Last,
                    weak: weak
                        .next_if(|(_, w)| w.from == from)
                        .map_or(0.0, |(_, w)| w.end),
                }),
                _ => None,
            }
        })
    }
}
