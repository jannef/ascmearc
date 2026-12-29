//! What a stream's networks make of its piece, breath by breath and player by player ([`Sounding`]): for a tool that
//! asks what a moment was made of. The breaths are met as a playing stream meets them, so each is asked for the very
//! same; made again by [`crate::sing`], it is the same samples, which [`Cast::told_sounds`] lets one check.

use super::{Cast, Chorus, Coming, TimedScore};
use crate::networks::Breath;
use crate::resample::Resampler;
use crate::sing::{Artist, Line};
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use ascmearc_neural::{Breath as Words, Limiter, RATE, Voice};
use core::ops::Range;

/// Which breath of a stream, and which of its players: the stream's sample of its pass's first beat, the breath's
/// [seed](Breath::seed), and the player's number.
pub type SoundingId = (i64, u64, u16);

/// A player's breath in a stream.
#[derive(Debug)]
#[non_exhaustive]
pub struct Sounding {
    /// Its artist's name, and which of those of that name.
    pub artist: (String, usize),
    /// What the artist is asked for.
    pub line: Line,
    /// The breath, for [`TimedScore::written`] and [`TimedScore::sounds`].
    pub breath: Breath,
    /// The stream's sample where it begins: the `line`'s second 0.
    pub at: i64,
    coming: Coming,
}

impl Sounding {
    /// Its name among all of its stream.
    pub fn id(&self) -> SoundingId {
        self.coming.id()
    }

    /// The stream's sample of the piece's or the pass's first beat.
    pub fn origin(&self) -> i64 {
        self.coming.origin
    }

    /// Itself, and its copies ([`crate::section`]), as they are laid into the mix at the stream's sample `at`: how
    /// strong on either side, and how many samples late.
    pub fn seats<B: AsRef<[u8]>>(&self, timed: &TimedScore<B>, at: i64) -> Vec<[f64; 3]> {
        let coming = &self.coming;
        let copies = coming
            .player
            .copies
            .iter()
            .map(|copy| (copy.seat, Some(copy)));
        core::iter::once((coming.player.seat, None))
            .chain(copies)
            .map(|who| coming.sides(timed, who, at, false))
            .collect()
    }
}

/// How far about a moment the stages of a breath listen to make its sample, at the most, in samples of [`RATE`] before it
/// and after it. The performer, and the mouth's network, listen to all of their breath.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Reach {
    /// The voice's network, to what it is asked for, but the pitch: its turns are counted from the beginning.
    pub voice: [usize; 2],
    /// The consonants and the air, to the voice.
    pub words: [usize; 2],
    /// The limiter, to what they make.
    pub limiter: [usize; 2],
    /// From the networks' rate to a piece's, to what the limiter lets through.
    pub resampler: [usize; 2],
}

impl Reach {
    /// Of an artist's breaths in a piece timed for `rate`.
    pub fn new(artist: &Artist, rate: u32) -> Reach {
        Reach {
            voice: [Voice::late(&artist.voice, &artist.singer); 2],
            words: [Words::LATE + Words::STEP; 2],
            limiter: [Limiter::LATE; 2],
            resampler: [Resampler::new(RATE, rate).needs(0) as usize; 2],
        }
    }
}

/// The breaths and the notes that are written, by [`MusicStream::written`](crate::MusicStream::written).
pub type Laid = (Vec<(i64, Breath)>, Vec<Struck>);

/// All that a stream sounds with, up to one of its samples ([`MusicStream::soundings`](crate::MusicStream::soundings)).
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct Soundings {
    /// The breaths of its networks, each player's by itself.
    pub sung: Vec<Sounding>,
    /// The breaths that nobody could begin, once for each player, by the stream's sample of their beginning.
    pub unsung: Vec<(i64, Breath)>,
    /// The notes of its synthesiser.
    pub struck: Vec<Struck>,
}

/// A note of the synthesiser in a stream.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Struck {
    /// Its number among the timed score's.
    pub note: u32,
    /// Its voice: an index into the score's channels.
    pub channel: u16,
    /// Its patch, among those of [`TimedScore::setup`].
    pub patch: u16,
    /// The stream's sample where it begins, and how many samples it is held, and sounds in all.
    pub at: i64,
    /// See `at`.
    pub held: u64,
    /// See `at`.
    pub life: u64,
    /// The stream's sample of its pass's first beat.
    pub origin: i64,
    /// Semitones, 60 the middle C.
    pub key: f64,
    /// dB.
    pub gain: f64,
}

impl Cast {
    /// The one of its artists that a breath is given to ([`Sounding::artist`]).
    pub fn artist(&self, (name, which): &(String, usize)) -> Option<&Artist> {
        self.artists.get(name)?.get(*which)
    }

    /// The cast with `tell` told of every breath once all of its sound is made, and a number of exactly those samples
    /// ([`hashed`]).
    #[must_use]
    pub fn told_sounds(mut self, tell: impl Fn(SoundingId, u64) + Send + Sync + 'static) -> Self {
        self.sounds = Some(super::Sounds(Arc::new(tell)));
        self
    }

    /// The same, each of whose sounds is made without some stages.
    #[must_use]
    pub fn without(mut self, off: crate::sing::Off) -> Self {
        self.off = off;
        self
    }
}

/// `hash`, and the bits of these samples after it (FNV-1a); it begins with [`UNHEARD`].
pub fn hashed(hash: u64, sound: &[f32]) -> u64 {
    sound.iter().fold(hash, |hash, sample| {
        (hash ^ u64::from(sample.to_bits())).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The number of no samples.
pub const UNHEARD: u64 = 0xcbf2_9ce4_8422_2325;

impl Coming {
    pub(super) fn id(&self) -> SoundingId {
        (self.origin, self.breath.seed, self.player.number)
    }
}

impl Chorus {
    /// The breaths that begin before the stream's sample `to`, of a chorus that has played nothing yet.
    pub(crate) fn soundings<B: AsRef<[u8]>>(mut self, timed: &TimedScore<B>, to: u64) -> Soundings {
        let mut out = Vec::new();
        self.unsung = Some(Vec::new());
        // Not all at once: each has a studio of its own until it is taken out.
        for to in (0..=to as i64).step_by(self.rate as usize) {
            self.meet(timed, to);
            let sounding = |mut coming: Coming| {
                let making = coming.making.take()?;
                Some(Sounding {
                    artist: making.artist(),
                    line: making.line().clone(),
                    breath: coming.breath.clone(),
                    at: coming.at,
                    coming,
                })
            };
            out.extend(self.coming.drain(..).filter_map(sounding));
        }
        // It meets them ahead of their time.
        out.retain(|sounding| sounding.at < to as i64);
        let mut unsung = self.unsung.unwrap_or_default();
        unsung.retain(|(at, _)| *at < to as i64);
        Soundings {
            sung: out,
            unsung,
            struck: Vec::new(),
        }
    }
}

/// Where each pass begins of a stream whose first beat is `opening` samples in, up to `end`, and whether it is a later one.
fn passes<B: AsRef<[u8]>>(timed: &TimedScore<B>, opening: u64, end: i64) -> Vec<(i64, bool)> {
    let origins = timed.origins();
    let (mut origin, mut carry) = (origins.origin, origins.carry);
    let mut out = Vec::from([((origin + opening) as i64, false)]);
    while timed.looped() {
        (origin, carry) = origins.turn(origin, carry);
        let start = (origin + opening) as i64;
        if start >= end {
            break;
        }
        out.push((start, true));
    }
    out
}

/// The notes of the synthesiser that sound in `span` of a stream whose first beat is `opening` samples in.
pub(crate) fn struck<B: AsRef<[u8]>>(
    timed: &TimedScore<B>,
    opening: u64,
    span: Range<i64>,
) -> Vec<Struck> {
    let mut out = Vec::new();
    for (start, later) in passes(timed, opening, span.end) {
        let from = if later { timed.body() } else { 0 };
        for k in from..timed.notes() {
            let (note, life) = (timed.note(k), timed.life(k));
            let at = start + note.at;
            if at < span.end && span.start < at + life as i64 {
                out.push(Struck {
                    note: k,
                    channel: note.channel,
                    patch: note.patch,
                    at,
                    held: note.length,
                    life,
                    origin: start,
                    key: note.pitch,
                    gain: note.gain,
                });
            }
        }
    }
    out
}

/// The breaths that begin before the sample `end` of such a stream, each by where it begins, as they are written.
pub(crate) fn breaths<B: AsRef<[u8]>>(
    timed: &TimedScore<B>,
    opening: u64,
    end: i64,
) -> Vec<(i64, Breath)> {
    let of = |(start, later): (i64, bool)| {
        let from = if later { timed.breaths_body() } else { 0 };
        let all = (from..timed.breaths()).filter_map(|k| timed.breath(k));
        all.map(move |breath| (start + breath.at, breath))
    };
    let all = passes(timed, opening, end).into_iter().flat_map(of);
    all.filter(|(at, _)| *at < end).collect()
}

#[cfg(test)]
#[path = "soundings_tests.rs"]
mod tests;
