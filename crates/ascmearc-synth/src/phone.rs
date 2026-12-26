//! The sounds of sung words: where the mouth is between and on them.
//!
//! The vowels run on underneath, one gliding to the next; each consonant bends the mouth toward its
//! own place and lets go (Öhman, "Numerical model of coarticulation", JASA 41(2), 1967):
//! `formant = vowel + near × (1 − lean) × (place − vowel)`. `near` goes from 0 to 1 as the consonant
//! comes and back as it goes. `lean` is the slope of the consonant's locus equation, so a formant
//! where the vowel sets in is that equation's: `lean × vowel + (1 − lean) × place` (Sussman,
//! McCaffrey, and Matthews, "An investigation of locus equations as a source of relational
//! invariance for stop place categorization", JASA 90(3), 1991).
//!
//! The mouth is a closed form of the time, worked every few samples (`singer.rs`), and only for a
//! note with words.

use alloc::format;
use alloc::string::String;
use core::ops::RangeInclusive;

use crate::filter::{Coeffs, Svf};
use crate::singer::GRID;
use crate::sound::{FORMANTS, Formants};

/// One sound of the phonetic alphabet, as a mouth of size 1 makes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields, default))]
pub struct Phone {
    /// A vowel's formants. A consonant's: each its place in hertz, its lean, and the dB it loses.
    pub mouth: Formants,
    /// Seconds: how long the mouth takes to a consonant's place and from it again.
    pub into: f64,
    /// See `into`.
    pub out: f64,
    /// Seconds: how long what it loses takes to go and to come again, and its nose to open.
    pub shut: f64,
    /// The nose's resonance: hertz, dB against the vowel's first formant, and hertz of width (0: the
    /// nose is shut).
    pub nose: [f64; 3],
    /// The dip the shut mouth behind it makes: hertz, and hertz of width (0: none).
    pub dip: [f64; 2],
}

impl Phone {
    /// How many numbers it is.
    pub const NUMBERS: usize = 3 * FORMANTS + 8;

    /// Every number, in the order of the fields.
    pub fn numbers(&mut self) -> impl Iterator<Item = &mut f64> {
        (self.mouth.iter_mut().flatten())
            .chain([&mut self.into, &mut self.out, &mut self.shut])
            .chain(&mut self.nose)
            .chain(&mut self.dip)
    }

    /// Whether a mouth can make it, as a vowel or as a consonant, or which number is out of its range.
    pub fn check(&self, vowel: bool) -> Result<(), String> {
        for [place, lean, loss] in self.mouth {
            within("a place", place, HERTZ)?;
            if vowel {
                within("a level", lean, DB)?;
                within("a width", loss, HERTZ)?;
            } else {
                within("a lean", lean, 0.0..=1.0)?;
                within("a loss", loss, DB)?;
            }
        }
        if vowel {
            return Ok(());
        }
        for (name, x) in [("into", self.into), ("out", self.out), ("shut", self.shut)] {
            within(name, x, 0.001..=1.0)?;
        }
        let ([place, db, width], [dip, swallowed]) = (self.nose, self.dip);
        within("the nose's dB", db, DB)?;
        for (name, place, width) in [("nose", place, width), ("dip", dip, swallowed)] {
            if [place, width] != [0.0; 2] {
                within(name, place, HERTZ)?;
                within(name, width, HERTZ)?;
            }
        }
        Ok(())
    }
}

/// What a number of a sound may be, in hertz and in dB.
const HERTZ: RangeInclusive<f64> = 5.0..=40000.0;
const DB: RangeInclusive<f64> = -100.0..=100.0;

/// Whether `x` is in `range`; the error says what it is.
pub fn within(what: &str, x: f64, range: RangeInclusive<f64>) -> Result<(), String> {
    if range.contains(&x) {
        return Ok(());
    }
    let (from, to) = (range.start(), range.end());
    Err(format!("{what}: {x} is not from {from} to {to}"))
}

/// A consonant in its place: held from `from` to `to` seconds, its times `pace` times its own.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Held {
    pub(crate) from: f64,
    pub(crate) to: f64,
    pub(crate) pace: f64,
    pub(crate) phone: Phone,
}

impl Held {
    /// 0 to 1, how near it is at `time`, when it comes within `into` seconds and goes in `out`; it
    /// begins to come no earlier than `after`.
    fn near(&self, time: f64, (into, out): (f64, f64), after: f64) -> f64 {
        let into = (into * self.pace).min(self.from - after);
        let away = if time < self.from {
            (self.from - time) / into
        } else if time > self.to {
            (time - self.to) / (out * self.pace)
        } else {
            0.0
        };
        smooth(1.0 - away)
    }
}

/// The words around a moment.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Said {
    /// The vowels' glide: when it begins, how long it takes, and its ends.
    pub(crate) glide: (f64, f64, [Formants; 2]),
    /// The last consonant to begin and the next; before the first, that one and its next.
    pub(crate) held: [Option<Held>; 2],
}

/// A singer's mouth as the words have it, and the resonance and the dip of the nose.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Words {
    said: Said,
    time: f64,
    nose: Part,
    dip: Part,
}

/// A filter whose gain is drawn straight from one reading of the mouth to the next.
#[derive(Clone, Copy, Debug)]
struct Part {
    filter: Option<Coeffs>,
    gain: f64,
    step: f64,
    svf: [Svf; 2],
}

impl Part {
    const REST: Part = Part {
        filter: None,
        gain: 0.0,
        step: 0.0,
        svf: [Svf::REST; 2],
    };

    fn set(&mut self, hertz: f64, q: f64, gain: f64, rate: f64) {
        if gain > 0.0 {
            self.filter = Some(Coeffs::new(hertz, q, rate));
        } else if self.gain <= 0.0 {
            *self = Part::REST;
        }
        self.step = (gain - self.gain) / f64::from(GRID);
    }
}

impl Words {
    pub(crate) fn new(said: Said) -> Words {
        Words {
            said,
            time: 0.0,
            nose: Part::REST,
            dip: Part::REST,
        }
    }

    pub(crate) fn say(&mut self, said: Said) {
        self.said = said;
    }

    /// The vowel at `time`, which the consonants are read at too.
    pub(crate) fn vowel(&mut self, time: f64) -> Formants {
        self.time = time;
        let (from, over, [mut shape, to]) = self.said.glide;
        let share = if over > 0.0 {
            smooth((time - from) / over)
        } else {
            f64::from(u8::from(time >= from))
        };
        for (from, to) in shape.iter_mut().flatten().zip(to.iter().flatten()) {
            *from += (to - *from) * share;
        }
        shape
    }

    /// The consonants bend `shape`, a mouth `size` times the usual on a note of `pitch` Hz, and set
    /// the nose against `first`, the vowel's first formant. No sounding consonant's first formant is
    /// under the note: a singer hums and holds an l at any height.
    pub(crate) fn bend(
        &mut self,
        shape: &mut Formants,
        size: (f64, f64),
        (first, pitch, rate): (f64, f64, f64),
    ) {
        let vowel = *shape;
        let (mut lost, mut nose, mut dip) = ([0.0; FORMANTS], [0.0; 3], [0.0; 2]);
        let mut open = 0.0;
        let mut after = f64::NEG_INFINITY;
        for held in self.said.held.iter().flatten() {
            let phone = &held.phone;
            let near = held.near(self.time, (phone.into, phone.out), after);
            let shut = held.near(self.time, (phone.shut, phone.shut), after);
            after = held.from;
            for (k, [place, lean, loss]) in phone.mouth.into_iter().enumerate() {
                let place = place * if k == 0 { size.0 } else { size.1 };
                let target = place + lean * (vowel[k][0] - place);
                shape[k][0] += near * (target - shape[k][0]);
                lost[k] += shut * (loss - lost[k]);
            }
            let nasal = phone.nose[2] > 0.0;
            open += shut * (f64::from(u8::from(nasal)) - open);
            if nasal && shut > 0.0 {
                (nose, dip) = (phone.nose, phone.dip);
            }
        }
        shape[0][0] = shape[0][0].max(pitch.min(vowel[0][0]));
        for (peak, lost) in shape.iter_mut().zip(lost) {
            peak[1] -= lost;
        }
        let [hertz, db, width] = nose;
        let hertz = (hertz * size.0).max(pitch);
        let gain = open * libm::pow(10.0, db / 20.0) * width / first;
        self.nose.set(hertz, hertz / width, gain, rate);
        let (hertz, q) = (dip[0] * size.1, dip[0] * size.1 / dip[1]);
        let gain = if dip[1] > 0.0 { open / q } else { 0.0 };
        self.dip.set(hertz, q, gain, rate);
    }

    /// What the nose adds to `out`, the mouth's sound of `given`, and takes from it.
    #[inline(always)]
    pub(crate) fn lanes<const N: usize>(&mut self, given: &[f64; N], out: &mut [f64; N]) {
        if let Some(coeffs) = &self.nose.filter {
            self.nose.gain += self.nose.step;
            for ((out, x), svf) in out.iter_mut().zip(given).zip(&mut self.nose.svf) {
                *out += self.nose.gain * svf.tick(coeffs, *x).0;
            }
        }
        if let Some(coeffs) = &self.dip.filter {
            self.dip.gain += self.dip.step;
            for (out, svf) in out.iter_mut().zip(&mut self.dip.svf) {
                *out -= self.dip.gain * svf.band(coeffs, *out);
            }
        }
    }
}

/// From 0 to 1 with no corner, `x` held within them.
pub(crate) fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
