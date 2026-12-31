//! How sung words are said, as people say them: two small networks that learned it from recordings.
//!
//! One shares the time from one vowel to the next among the sounds between them and the vowel
//! ([`Speech::share`]). The other moves the mouth through them: over the vowels that a voice sings through, it
//! gives by frequency how the voice changes and how strong its noise is beside the singer's usual loudness, 200
//! times a second. Both know the sounds by the same list, [`SIGNS`]. [`crate::Breath`] lays what comes of it on
//! the voice.

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::beside::BESIDE;
use crate::curves::exp;
use crate::network::{Hearing, MOST_FRAMES, Network, Room, Sizes};

/// The sounds that the networks know, by the phonetic alphabet: silence, the vowels, the ends of diphthongs,
/// the consonants.
pub const SIGNS: [&str; 43] = [
    "", "a", "ɛ", "ə", "i", "o", "u", "ʊ", "e", "ɪ", "ɔ", "y", "ʏ", "ø", "œ", "ɐ", "e̯", "o̯", "ø̯",
    "ɐ̯", "b", "d", "f", "h", "j", "k", "l", "m", "n", "p", "s", "t", "v", "x", "z", "ç", "ŋ", "ɡ",
    "ʁ", "ʃ", "ʒ", "ʔ", "ʰ",
];
/// The first of them that is the end of a diphthong, and the first consonant.
const ENDS: u8 = 16;
const CONSONANTS: u8 = 19;
/// The r of the back.
const BACK: usize = 38;
/// The r of the tongue's tip, the rolled one, and the one after its syllable's vowel: no sounds of the networks',
/// which are told of the back one, and of its end where no vowel follows ([`Sign::closes`]).
pub(crate) const ROLLS: [&str; 3] = ["r", "rː", "ɾ"];
const ROLLED: u8 = SIGNS.len() as u8;
/// [`Sign::ER`] that ends with a beat of the last of them.
const BEATEN: u8 = ROLLED + 2 * ROLLS.len() as u8;
/// Those that the voice does not sound in.
const MUTE: [&str; 11] = ["f", "h", "k", "p", "s", "t", "x", "ç", "ʃ", "ʔ", "ʰ"];

/// Bands even to the ear, from 80 to 7600 Hz.
pub(crate) const BANDS: usize = 48;
/// Those of a noise: the same, and on in their steps to 16 kHz.
pub(crate) const NOISES: usize = 62;
/// What the mouth's network answers for a frame: what the voice does by band, and how strong its noise is.
pub(crate) const ANSWERS: usize = BANDS + NOISES;
/// Frames a second of the mouth's network.
pub(crate) const FRAMES: f32 = 200.0;
/// What it is told of a frame: the sound, five numbers of where in it one is, the vowel under it, how loud
/// that is beside the singer's usual, how he goes on around it ([`crate::beside`]), and its chance.
pub(crate) const TOLD: usize = AROUND + BESIDE + DRAWN;
/// Where the loudness stands among them, and where what is around.
const LOUD: usize = SIGNS.len() + 5 + BANDS / 2;
pub(crate) const AROUND: usize = LOUD + 1;
/// Numbers of chance among them, drawn once for each sound.
pub(crate) const DRAWN: usize = 8;
/// What the lengths' network is told of a sound.
const ASKED: usize = SIGNS.len() + 6;
/// Sounds it hears at once: the one before, those that share the time, and the vowel after.
const MOST: usize = 14;

/// One of [`SIGNS`], or an r.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sign(u8);

impl Sign {
    /// Nothing is said.
    pub const SILENCE: Self = Self(0);
    /// The end of "Mutter".
    pub const ER: Self = Self(15);

    /// The sound of a sign of the alphabet, `None` for one that the networks never heard. The end of "pfui" is
    /// that of "Mai", and Old English borrows the nearest: its þ, ð, w, æ, dark a, and the end of "ea" were never heard.
    #[must_use]
    pub fn of(ipa: &str) -> Option<Self> {
        if let Some(at) = ROLLS.iter().position(|sign| *sign == ipa) {
            return Some(Self(ROLLED + at as u8));
        }
        let ipa = match ipa {
            "ɪ̯" => "e̯",
            "θ" => "f",
            "ð" | "w" => "v",
            "æ" => "ɛ",
            "ə̯" => "ø̯",
            "ɑ" => "a",
            _ => ipa,
        };
        let at = SIGNS.iter().position(|sign| *sign == ipa)?;
        (at > 0).then_some(Self(at as u8))
    }

    /// The same where no vowel follows: speakers' r is nearly a vowel there.
    #[must_use]
    pub fn closes(self) -> Self {
        if self.is_taught() {
            self
        } else {
            Self(self.0 + ROLLS.len() as u8)
        }
    }

    /// The one sound that this weak vowel makes with `next`, an r that no vowel follows: [`Sign::ER`], with the
    /// tongue's beat at its end if that r has one.
    #[must_use]
    pub fn with(self, next: Self) -> Option<Self> {
        let one = self.ipa() == "ə" && next.told() == usize::from(CONSONANTS);
        one.then_some(match next.rolls() {
            Some(_) => Self(BEATEN),
            None => Self::ER,
        })
    }

    /// The sign.
    #[must_use]
    pub fn ipa(self) -> &'static str {
        match self.0.checked_sub(ROLLED) {
            Some(_) if self.0 == BEATEN => Self::ER.ipa(),
            Some(at) => ROLLS[usize::from(at) % ROLLS.len()],
            None => SIGNS[usize::from(self.0)],
        }
    }

    /// Which of [`ROLLS`] it is or ends with, if any.
    pub(crate) fn rolls(self) -> Option<usize> {
        if self.0 == BEATEN {
            return Some(ROLLS.len() - 1);
        }
        let at = self.0.checked_sub(ROLLED)?;
        Some(usize::from(at) % ROLLS.len())
    }

    /// Whether the networks know how the mouth says it: all but an r before a vowel, which they know from the back
    /// alone. Of one that no vowel follows only the tongue's beat is not theirs.
    pub(crate) fn is_taught(self) -> bool {
        !(ROLLED..ROLLED + ROLLS.len() as u8).contains(&self.0)
    }

    /// Which of [`SIGNS`] the networks are told.
    pub(crate) fn told(self) -> usize {
        match self.0.checked_sub(ROLLED) {
            Some(_) if !self.is_taught() => BACK,
            Some(_) if self.0 == BEATEN => usize::from(Self::ER.0),
            Some(_) => usize::from(CONSONANTS),
            None => usize::from(self.0),
        }
    }

    /// The sign of the one that the networks are told.
    pub(crate) fn told_as(self) -> &'static str {
        SIGNS[self.told()]
    }

    /// A full vowel, which a note is sung on.
    #[must_use]
    pub fn is_vowel(self) -> bool {
        (1..ENDS).contains(&self.0) || self.0 == BEATEN
    }

    /// The end of a diphthong.
    #[must_use]
    pub fn is_end(self) -> bool {
        (ENDS..CONSONANTS).contains(&self.0)
    }

    /// Whether the voice sounds in it.
    #[must_use]
    pub fn is_voiced(self) -> bool {
        self != Self::SILENCE && !MUTE.contains(&self.ipa())
    }
}

/// A sound in its place in a breath.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Said {
    /// Which it is.
    pub sign: Sign,
    /// When it begins, in seconds of the breath.
    pub from: f32,
    /// When it ends.
    pub to: f32,
    /// For a vowel: whether its syllable is stressed.
    pub strong: bool,
    /// Whether it is the first of its word, and the last; `None` where that is not known.
    pub edges: Option<[bool; 2]>,
}

/// The same in the frames of the mouth's network.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    pub sign: Sign,
    pub strong: bool,
    pub edges: Option<[bool; 2]>,
    pub from: i32,
    pub to: i32,
}

impl Place {
    /// A vowel, or the end of a diphthong.
    pub(crate) fn is_sung(&self) -> bool {
        self.sign.is_vowel() || self.sign.is_end()
    }
}

/// The two networks. Singers share them.
#[derive(Debug)]
pub struct Speech {
    lengths: Arc<Network>,
    pub(crate) moves: Arc<Network>,
    pub(crate) varied: f32,
}

impl Speech {
    /// Of the lengths' network and the mouth's; `None` where one is not of the size of its kind. `varied` is how
    /// much of the chance of the lessons the mouth's has, from 0, where it says a sound in its place always
    /// alike, to 1, where it is as uneven as those it learned from.
    #[must_use]
    pub fn new(lengths: Arc<Network>, moves: Arc<Network>, varied: f32) -> Option<Self> {
        let outside = |network: &Network| [network.sizes().inputs, network.sizes().outputs];
        let fit = outside(&lengths) == [ASKED, 1]
            && lengths.ahead() + MOST <= MOST_FRAMES
            && outside(&moves) == [TOLD, ANSWERS];
        fit.then_some(Self {
            lengths,
            moves,
            varied,
        })
    }

    /// For tests: networks of the right sizes that learned nothing. They share a time evenly, and add noise to all
    /// that is said.
    #[doc(hidden)]
    #[must_use]
    pub fn blank(varied: f32) -> Option<Self> {
        let network = |inputs, outputs| {
            let sizes = Sizes {
                inputs,
                nodes: 1,
                layers: 0,
                outputs,
            };
            Network::new(sizes, &vec![0.0; sizes.weights()]).map(Arc::new)
        };
        Self::new(network(ASKED, 1)?, network(TOLD, ANSWERS)?, varied)
    }

    /// Room for a [`crate::Breath`]'s work: one for each thread.
    #[must_use]
    pub fn room(&self) -> Room {
        Room::new(&self.moves)
    }

    /// The seconds of each of `sounds`, which share `long` seconds: a vowel and what follows it up to the
    /// next, or a silence and the consonants after it. `before` is the sound before them, `after` the one after;
    /// with each vowel stands whether it is stressed. It allocates.
    #[must_use]
    pub fn share(
        &self,
        before: Option<Sign>,
        sounds: &[(Sign, bool)],
        after: (Sign, bool),
        long: f32,
    ) -> Vec<f32> {
        let count = sounds.len() as f32;
        let numbers = [
            libm::logf(long.max(1e-3) / 0.2),
            count / 4.0,
            libm::logf(long.max(1e-3) / count.max(1.0) / 0.06),
        ];
        let mut told = [0.0; MOST * ASKED];
        let all = (sounds.iter().copied())
            .chain([after])
            .map(|(sign, strong)| (Some(sign), strong));
        let all = [(before, false)].into_iter().chain(all).enumerate();
        for ((k, (sign, strong)), row) in all.zip(told.as_chunks_mut::<ASKED>().0) {
            if let Some(sign) = sign {
                row[sign.told()] = 1.0;
                row[SIGNS.len()] = match (sign.is_vowel() && k > 0, strong) {
                    (false, _) => 0.0,
                    (true, false) => -1.0,
                    (true, true) => 1.0,
                };
            }
            row[SIGNS.len() + 1..][..3].copy_from_slice(&numbers);
            row[SIGNS.len() + 4] = f32::from(u8::from((1..=sounds.len()).contains(&k)));
            row[SIGNS.len() + 5] = f32::from(u8::from(k == sounds.len()));
        }
        let ahead = self.lengths.ahead();
        let mut controls = told.to_vec();
        controls.resize((MOST + ahead) * ASKED, 0.0);
        let mut answer = vec![0.0; MOST + ahead];
        let (mut hearing, mut room) = (Hearing::new(&self.lengths), Room::new(&self.lengths));
        hearing.step(&self.lengths, MOST, &controls, &mut answer, &mut room);
        let own = &answer[ahead + 1..][..sounds.len().min(MOST - 1)];
        let most = own.iter().copied().fold(f32::MIN, f32::max);
        // What the network does not hear for want of room gets no time.
        let mut parts: Vec<f32> = own.iter().map(|x| exp(x - most)).collect();
        let all: f32 = parts.iter().sum();
        parts.iter_mut().for_each(|part| *part *= long / all);
        parts.resize(sounds.len(), 0.0);
        parts
    }
}

/// A row of what the mouth's network is told: `into` frames into a sound of `long`, over a vowel of `shape`
/// (its strength by band, as a logarithm), whose singer is `usual`ly so loud. `drawn` are
/// the sound's numbers of chance. What is around it is still to be told.
pub(crate) fn told(
    sign: Sign,
    strong: bool,
    into: f32,
    long: f32,
    shape: &[f32; BANDS],
    usual: f32,
    drawn: &[f32; DRAWN],
) -> [f32; TOLD] {
    let mut row = [0.0; TOLD];
    row[sign.told()] = 1.0;
    let place = &mut row[SIGNS.len()..];
    place[0] = libm::logf(long.max(1.0) / 14.0).clamp(-2.0, 1.5);
    place[1] = into / long.max(1.0);
    place[2] = exp(-into / 6.0);
    place[3] = exp(-(long - into) / 6.0);
    if sign.is_vowel() {
        place[4] = if strong { 1.0 } else { -1.0 };
    }
    let loud = loud(shape);
    for (row, pair) in row[SIGNS.len() + 5..]
        .iter_mut()
        .zip(shape.as_chunks::<2>().0)
    {
        *row = 0.5 * (0.5 * (pair[0] + pair[1]) - loud);
    }
    row[LOUD] = (loud - usual).clamp(-3.0, 3.0);
    row[TOLD - DRAWN..].copy_from_slice(drawn);
    row
}

/// How loud a strength by band is, as a logarithm: the mean of its powers.
pub(crate) fn loud(shape: &[f32; BANDS]) -> f32 {
    let power: f32 = shape.iter().map(|x| exp(2.0 * x)).sum();
    0.5 * libm::logf(power / BANDS as f32 + 1e-12)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::made_up;

    fn network(inputs: usize, outputs: usize) -> Arc<Network> {
        let sizes = Sizes {
            inputs,
            nodes: 6,
            layers: 2,
            outputs,
        };
        Network::new(sizes, &made_up(sizes.weights(), 4))
            .unwrap()
            .into()
    }

    #[test]
    fn the_time_is_shared_whole() {
        let speech = Speech::new(network(ASKED, 1), network(TOLD, ANSWERS), 0.0).unwrap();
        let of = |ipa| (Sign::of(ipa).unwrap(), false);
        let sounds = [of("a"), of("s"), of("t")];
        for long in [0.0, 0.05, 0.4, 7.0] {
            let shares = speech.share(None, &sounds, of("ə"), long);
            assert_eq!(shares.len(), 3);
            assert!(shares.iter().all(|x| *x >= 0.0));
            assert!((shares.iter().sum::<f32>() - long).abs() < 1e-5);
        }
        // More than it hears at once: the last get nothing.
        let shares = speech.share(None, &[of("s"); 20], of("ə"), 1.0);
        assert!((shares.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        assert_eq!((shares.len(), shares[13]), (20, 0.0));
        assert!(Speech::new(network(ASKED, 2), network(TOLD, ANSWERS), 0.0).is_none());
        assert!(Speech::new(network(ASKED, 1), network(TOLD, BANDS), 0.0).is_none());
    }

    #[test]
    fn signs_are_known_by_their_kind() {
        let of = |ipa| Sign::of(ipa).unwrap();
        assert_eq!((of("r").told(), of("rː").told()), (BACK, BACK));
        assert_eq!(SIGNS[BACK], "ʁ");
        assert_eq!(SIGNS[of("rː").closes().told()], "ɐ̯");
        assert_eq!((of("rː").closes().ipa(), of("s").closes()), ("rː", of("s")));
        assert_eq!(Sign::ER.ipa(), "ɐ");
        let with = |vowel, r: Sign| of(vowel).with(r);
        assert_eq!(with("ə", of("ɐ̯")), Some(Sign::ER));
        let beaten = with("ə", of("ɾ").closes()).unwrap();
        assert_eq!((beaten.told(), beaten.rolls()), (Sign::ER.told(), Some(2)));
        assert!(beaten.is_vowel() && beaten.is_taught() && beaten.is_voiced());
        assert_eq!((beaten.ipa(), beaten.closes()), ("ɐ", beaten));
        let apart = [
            with("ə", of("ɾ")),
            with("ɛ", of("r").closes()),
            with("ə", of("n")),
        ];
        assert_eq!(apart, [None; 3]);
        let rolls = ["s", "r", "rː", "ɾ"].map(|ipa| (of(ipa).rolls(), of(ipa).closes().rolls()));
        let one = |k| (Some(k), Some(k));
        assert_eq!(rolls, [(None, None), one(0), one(1), one(2)]);
        // The one after its syllable's vowel too is said before the next word's as before any.
        assert_eq!(
            (of("ɾ").told(), SIGNS[of("ɾ").closes().told()]),
            (BACK, "ɐ̯")
        );
        let taught = [of("s"), of("ɾ"), of("r"), of("r").closes()].map(Sign::is_taught);
        assert_eq!(taught, [true, false, false, true]);
        assert!(of("ɐ").is_vowel() && !of("e̯").is_vowel() && !of("ɐ̯").is_end());
        assert!(of("ø̯").is_end() && of("m").is_voiced() && !of("ʔ").is_voiced());
        assert_eq!([Sign::of("ħ"), Sign::of("")], [None; 2]);
        // Old English borrows.
        assert_eq!([of("θ"), of("ð"), of("æ")], [of("f"), of("v"), of("ɛ")]);
        assert!(MUTE.iter().all(|ipa| SIGNS.contains(ipa)));
    }
}
