//! The voices of a piece that networks sing or play (`[[voice]].network`), and not the synthesiser:
//! what a program that runs the networks reads of a piece. The synth's own tables hold nothing of
//! them, and the voice count and the work of [`pack`](crate::pack()) leave them out.
//!
//! A packed piece and a timed score hold their notes after the synth's, each a **breath**: of a voice
//! that sings words the notes up to a rest or a breath mark, of any other one note. In it are
//!
//! - the notes as they are written ([`Written`]): each on its beat, with its own key and loudness;
//! - its sounds ([`Sung`]), if it has words: which of the piece's signs is sung when. A breath begins
//!   as early as its first consonants need, and lasts as long as its last do.
//!
//! The signs ([`Networks::signs`]) are the rows of the table of the phonetic alphabet that the piece
//! uses, as the table has them: a consonant's numbers are not moved into any singer's mouth, and a
//! vowel is shares of ah, ooh, oh, eh, and ee, by name and in this order.

use core::ops::Range;

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;
use ascmearc_score::score::{Note, NoteParam, NoteRamp, Score};
use ascmearc_synth::Phone;

use crate::Error;
use crate::bytes::{In, Out};
use crate::packed::{ONE, Ramp, RampParam, write_phone};
use crate::timed::TimedScore;
use crate::words::{Mix, Sign};

/// The most letters (bytes) of a network's name.
pub const NAME: usize = 64;

/// The networks a piece names, and the signs of their words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Networks {
    /// Each once, in the order of their first use.
    pub names: Vec<String>,
    /// Each once, in the order of their first use.
    pub signs: Vec<Sign>,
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
            out.u8(u8::from(sign.vowel.is_some()));
            let mix = sign.vowel.unwrap_or_default();
            [mix.ah, mix.ooh, mix.oh, mix.eh, mix.ee]
                .into_iter()
                .for_each(|share| out.f64(share));
            write_phone(out, sign.consonant);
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
            let (ipa, hold) = (text(input)?, input.f64()?);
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
            let sign = Sign {
                ipa,
                hold,
                rolled: None,
                vowel: vowel.then_some(mix),
                consonant,
            };
            (sign.check())
                .map_err(|why| Error::damaged(format!("the sign \"{}\": {why}", sign.ipa)))?;
            out.signs.push(sign);
        }
        Ok(out)
    }

    /// A breath's line against the range of its values, and the signs it names against their kind.
    pub(crate) fn holds(&self, param: RampParam, start: f64, end: f64) -> bool {
        let one = ONE as f64;
        let within =
            |x: f64, (low, high): (i64, i64)| x * one >= low as f64 && x * one <= high as f64;
        let Some([first, last]) = param.of_breath(self.signs.len()) else {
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

/// The written notes of `note`, a breath: each from where its pitch steps to where the next one's
/// does. One that is slid into is written where the slide ends.
pub(crate) fn written(
    score: &Score,
    note: &Note,
    ticks: impl Fn(ascmearc_score::time::Time) -> Result<u64, Error>,
) -> Result<Vec<Ramp>, Error> {
    let first = score.note_ramps.partition_point(|r| r.note < note.id);
    let own = score.note_ramps[first..].iter();
    let own = own.take_while(|r| r.note == note.id);
    let (steps, levels): (Vec<&NoteRamp>, Vec<&NoteRamp>) =
        own.partition(|r| r.param == NoteParam::Pitch);
    let line = |from, to, start, end| Ramp {
        owner: note.id,
        param: RampParam::Written,
        from,
        to,
        start,
        end,
    };
    let level = |at| {
        let level = levels.iter().find(|r| r.from == at);
        level
            .map_or(0, |r| r.start.raw())
            .saturating_add(note.gain.raw())
    };
    let end = ticks(note.end())?;
    if steps.is_empty() {
        return Ok(vec![line(ticks(note.onset)?, end, 0, level(note.onset))]);
    }
    let mut out = Vec::with_capacity(steps.len());
    for (k, step) in steps.iter().enumerate() {
        let to = match steps.get(k + 1) {
            Some(next) => ticks(next.from)?,
            // The words may have made the breath longer than its last note.
            None if step.to > step.from && step.start == step.end => ticks(step.to)?,
            None => end,
        };
        out.push(line(
            ticks(step.from)?,
            to,
            step.end.raw(),
            level(step.from),
        ));
    }
    Ok(out)
}

/// A breath of a voice a network sings, or a note of one it plays. Its samples are at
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
    /// Where it ends: where the next begins, or as its gate has it.
    pub to: i64,
    /// Semitones, 60 the middle C.
    pub key: f64,
    /// dB where it begins: its dynamic, its marks, and its expression, which are how it is sung.
    /// Nothing of the mix is in it.
    pub gain: f64,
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
    },
}

impl<B: AsRef<[u8]>> TimedScore<B> {
    /// The networks' names and the signs of their words.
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
        let lines = breath.lines.clone().map(|k| self.line(k));
        lines.filter_map(move |(param, line)| {
            (param == Some(RampParam::Written)).then_some(Written {
                from: line.from,
                to: line.to,
                key: key + line.start,
                gain: line.end,
            })
        })
    }

    /// `breath`'s sounds, by where they begin; none without words.
    pub fn sounds<'a>(&'a self, breath: &Breath) -> impl Iterator<Item = Sung> + 'a {
        breath.lines.clone().filter_map(|k| {
            let (param, line) = self.line(k);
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
                }),
                _ => None,
            }
        })
    }
}
