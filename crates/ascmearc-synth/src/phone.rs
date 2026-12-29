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

use crate::filter::{Coeffs, Svf, near_top};
use crate::noise::Rng;
use crate::singer::{GRID, hump};
use crate::sound::{FORMANTS, Formants};

/// The dB of the first formant's loss from which on there is no voice under a consonant. The signs' own lie well to either
/// side: 15 at most under a v or a b, 40 and more under an s or a t.
pub const VOICELESS: f64 = 30.0;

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
    /// The breath's hiss at the narrow place: hertz, the share it leans on the vowel's second
    /// formant, dB of its loudness against a full wave's peak, and hertz of width (0: none).
    pub noise: [f64; 4],
    /// Seconds: 0, the hiss swells and falls over the consonant; else it is a burst so long, as that
    /// lets go.
    pub burst: f64,
    /// The tongue's tip beating: times a second, dB lost at each beat, the share by which they
    /// differ, and the share of each that the tip is up.
    pub beats: [f64; 4],
    /// The breath through the open glottis, sounding in the vowel's mouth as an h does: dB of white
    /// noise against a full wave, and the share of the voice it takes the place of (0: none).
    pub breath: [f64; 2],
    /// dB of each formant against the first that a singer dark by nature still brings to a consonant,
    /// which is told by where the upper ones move: one for all, so not written in a sign's row.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub clear: [f64; FORMANTS],
}

impl Phone {
    /// How many numbers it is.
    pub const NUMBERS: usize = 4 * FORMANTS + 19;

    /// Every number, in the order of the fields.
    pub fn numbers(&mut self) -> impl Iterator<Item = &mut f64> {
        (self.mouth.iter_mut().flatten())
            .chain([&mut self.into, &mut self.out, &mut self.shut])
            .chain(&mut self.nose)
            .chain(&mut self.dip)
            .chain(&mut self.noise)
            .chain([&mut self.burst])
            .chain(&mut self.beats)
            .chain(&mut self.breath)
            .chain(&mut self.clear)
    }

    /// Whether the folds sound under it, as under a b or an m; under an h they do not.
    pub fn voiced(&self) -> bool {
        self.mouth[0][2] < VOICELESS && self.breath[1] < 0.5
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
        let [place, lean, db, width] = self.noise;
        if self.noise != [0.0; 4] {
            within("the noise's place", place, HERTZ)?;
            within("the noise's lean", lean, 0.0..=1.0)?;
            within("the noise's dB", db, UNDER)?;
            within("the noise's width", width, HERTZ)?;
        }
        within("burst", self.burst, 0.0..=0.5)?;
        let [times, db, differ, up] = self.beats;
        if self.beats != [0.0; 4] {
            within("the beats a second", times, 5.0..=100.0)?;
            within("the beats' dB", db, 0.0..=100.0)?;
            within("the beats' share of difference", differ, 0.0..=0.9)?;
            within("the beats' share up", up, 0.05..=1.0)?;
        }
        let [db, share] = self.breath;
        within("the breath's dB", db, UNDER)?;
        within("the breath's share", share, 0.0..=1.0)?;
        (self.clear.iter()).try_for_each(|x| within("the least level", *x, UNDER))
    }
}

/// What a number of a sound may be, in hertz and in dB.
const HERTZ: RangeInclusive<f64> = 5.0..=40000.0;
const DB: RangeInclusive<f64> = -100.0..=100.0;
/// Against what is as loud as it can be.
const UNDER: RangeInclusive<f64> = -100.0..=0.0;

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
    /// The breath ends with it: the mouth stays there while the voice dies away.
    pub(crate) last: bool,
    pub(crate) phone: Phone,
}

impl Held {
    /// 0 to 1, how near it is at `time`, when it comes within `into` seconds and goes in `out`; it
    /// begins to come no earlier than `after`.
    fn near(&self, time: f64, (into, out): (f64, f64), after: f64) -> f64 {
        let into = (into * self.pace).min(self.from - after);
        let away = if time < self.from {
            (self.from - time) / into
        } else if time > self.to && !self.last {
            (time - self.to) / (out * self.pace)
        } else {
            0.0
        };
        smooth(1.0 - away)
    }

    /// 0 to 1, how much it hisses at `time`: within its own time alone, so that a stop beside it
    /// is silent. The breath takes two thirds of that to rise and one to fall.
    fn hiss(&self, time: f64) -> f64 {
        let long = self.to - self.from;
        let (since, left) = (time - self.from, self.to - time);
        match self.phone.burst * self.pace.min(1.0) {
            _ if since <= 0.0 || left <= 0.0 => 0.0,
            0.0 => smooth(1.5 * since / long) * smooth(3.0 * left / long),
            burst if left < burst => left / burst,
            _ => 0.0,
        }
    }

    /// dB lost to the tongue's beats at `time`: as many as there is time for, at least one, about
    /// the consonant's middle, each shut in its own.
    fn beaten(&self, time: f64, seed: u64) -> f64 {
        let [rate, depth, uneven, up] = self.phone.beats;
        if rate == 0.0 || time < self.from || time >= self.to {
            return 0.0;
        }
        let long = self.to - self.from;
        let count = libm::floor(rate * long).max(1.0);
        let at = (time - self.from - long / 2.0) * rate.max(1.0 / long) + count / 2.0;
        let beat = libm::floor(at).clamp(0.0, count - 1.0);
        let seed = seed.wrapping_add((self.from * 1000.0) as u64);
        // One r differs from the next more than its own beats do.
        let one = |uneven: f64, k| 1.0 + uneven * Rng::new(seed, k).unit();
        let one = one(uneven, usize::MAX) * one(0.5 * uneven, beat as usize);
        let up = ((at - beat - 0.5) / up + 0.5).clamp(0.0, 1.0);
        depth * one * hump(up)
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
    noise: Part,
    /// Whether the folds beat under the consonant, and so on its hiss.
    voiced: bool,
    /// How near a consonant is, and what a sample adds: the voice is as much clearer.
    clear: [f64; 2],
    /// The shares of the voice and of white noise the mouth is given, and what a sample adds.
    source: [f64; 2],
    step: [f64; 2],
    /// The singer's own: no two of a choir hiss or roll the same.
    seed: u64,
    rng: Rng,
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
    pub(crate) fn new(said: Said, seed: u64) -> Words {
        Words {
            said,
            time: 0.0,
            nose: Part::REST,
            dip: Part::REST,
            noise: Part::REST,
            voiced: false,
            clear: [0.0; 2],
            source: [1.0, 0.0],
            step: [0.0; 2],
            seed,
            rng: Rng::new(seed, 0),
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
    /// the nose against `first`, the vowel's first formant. dB lost above them all. No sounding consonant's first formant is
    /// under the note: a singer hums and holds an l at any height.
    pub(crate) fn bend(
        &mut self,
        shape: &mut Formants,
        size: (f64, f64),
        (first, pitch, rate): (f64, f64, f64),
    ) -> f64 {
        let vowel = *shape;
        let (mut lost, mut nose, mut dip) = ([0.0; FORMANTS], [0.0; 3], [0.0; 2]);
        let (mut open, mut beaten) = (0.0, 0.0);
        let (mut noise, mut hiss) = ([0.0; 4], 0.0);
        let mut source = [1.0, 0.0];
        let mut least = [0.0; FORMANTS];
        let (mut after, mut quick, mut clear) = (f64::NEG_INFINITY, f64::INFINITY, 0.0);
        for held in self.said.held.iter().flatten() {
            let phone = &held.phone;
            let near = held.near(self.time, (phone.into, phone.out), after);
            // A mouth still shut on the last one opens no sooner than that lets go.
            let shut = held.near(self.time, (phone.shut.min(quick), phone.shut), after);
            (after, quick) = (held.from, phone.shut);
            clear = f64::max(clear, near);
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
            let hisses = held.hiss(self.time);
            if hisses > 0.0 && phone.noise[3] > 0.0 {
                (noise, hiss) = (phone.noise, hisses);
            }
            beaten += held.beaten(self.time, self.seed);
            let [db, share] = phone.breath;
            let air = share * libm::pow(10.0, db / 20.0);
            for (source, own) in source.iter_mut().zip([1.0 - share, air]) {
                *source += shut * (own - *source);
            }
            least = phone.clear;
        }
        // White noise carries as much in each hertz at every rate.
        source[1] *= libm::sqrt(rate / 48000.0);
        self.step = core::array::from_fn(|k| (source[k] - self.source[k]) / f64::from(GRID));
        shape[0][0] = shape[0][0].max(pitch.min(vowel[0][0]));
        for ((peak, lost), least) in shape.iter_mut().zip(lost).zip(least) {
            peak[1] += clear * (least - peak[1]).max(0.0) - lost - beaten;
        }
        self.clear[1] = (clear - self.clear[0]) / f64::from(GRID);
        let [hertz, db, width] = nose;
        let hertz = (hertz * size.0).max(pitch);
        let gain = open * libm::pow(10.0, db / 20.0) * width / first;
        self.nose.set(hertz, hertz / width, gain, rate);
        let (hertz, q) = (dip[0] * size.1, dip[0] * size.1 / dip[1]);
        let gain = if dip[1] > 0.0 { open / q } else { 0.0 };
        self.dip.set(hertz, q, gain, rate);
        let [place, lean, db, width] = noise;
        let place = place * size.1;
        let hertz = place + lean * (vowel[1][0] - place);
        // A band of white noise is as strong as its width, a share of all the device carries; twice
        // through the band, half of that.
        let full = libm::sqrt(core::f64::consts::PI / 6.0 * width / rate);
        let peak = hertz / width;
        let gain = hiss * libm::pow(10.0, db / 20.0) / (peak * peak) / full;
        let gain = if hiss > 0.0 {
            gain * near_top(hertz, rate)
        } else {
            0.0
        };
        self.noise.set(hertz, hertz / width, gain, rate);
        self.voiced = lost[0] < VOICELESS;
        lost[FORMANTS - 1] + beaten
    }

    /// The voice, darkened to `dark`, as clear as the consonants beside it ask.
    #[inline(always)]
    pub(crate) fn clear<const N: usize>(&mut self, voice: [f64; N], dark: &mut [f64; N]) {
        self.clear[0] += self.clear[1];
        for (dark, voice) in dark.iter_mut().zip(voice) {
            *dark += self.clear[0] * (voice - *dark);
        }
    }

    /// `voice`, or the breath in its place.
    #[inline(always)]
    pub(crate) fn breathe<const N: usize>(&mut self, voice: [f64; N]) -> [f64; N] {
        for (source, step) in self.source.iter_mut().zip(self.step) {
            *source += step;
        }
        let [voiced, air] = self.source;
        let air = if air > 1e-9 {
            air * self.rng.unit()
        } else {
            0.0
        };
        voice.map(|voice| voiced * voice + air)
    }

    /// What the nose and the hiss add to `out`, the mouth's sound of `given`, and the dip takes. Under
    /// a voice the hiss is `puff` as strong.
    #[inline(always)]
    pub(crate) fn lanes<const N: usize>(
        &mut self,
        given: &[f64; N],
        out: &mut [f64; N],
        puff: f64,
    ) {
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
        if let Some(coeffs) = &self.noise.filter {
            self.noise.gain += self.noise.step;
            let [first, second] = &mut self.noise.svf;
            let puff = if self.voiced { puff } else { 1.0 };
            let hiss =
                puff * self.noise.gain * second.band(coeffs, first.band(coeffs, self.rng.unit()));
            out.iter_mut().for_each(|out| *out += hiss);
        }
    }
}

/// From 0 to 1 with no corner, `x` held within them.
pub(crate) fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
