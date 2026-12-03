//! The game's engine seam over a [`MusicStream`]: its controls as numbers and its [`Mark`] as
//! two words, as the engine's `Stream` carries them. Not the library's API (hidden from its
//! documentation): it is here because the two adapters that must agree on it, the client's
//! desktop maker and the web's worklet, share no other crate. A program of its own calls the
//! stream's setters and keeps the mark as it is.

use ascmearc_synth::Crew;

use crate::cursor::{Mark, Part};
use crate::stream::MusicStream;
use crate::timed::TimedScore;

/// The control that reads every pan as 0: any value but 0 is on ([`MusicStream::set_mono`]).
pub const MONO: u16 = 0;

/// The control that places the stream left or right ([`MusicStream::set_pan`]).
pub const PAN: u16 = 1;

/// The control that muffles the stream ([`MusicStream::set_muffle`]).
pub const MUFFLE: u16 = 2;

/// Control `control` of `stream` set to `value`, from its next block: [`MONO`], [`PAN`],
/// [`MUFFLE`]. Others do nothing.
pub fn set<B: AsRef<[u8]>, C: Crew<TimedScore<B>>>(
    stream: &mut MusicStream<B, C>,
    control: u16,
    value: f32,
) {
    match control {
        MONO => stream.set_mono(value != 0.0),
        PAN => stream.set_pan(f64::from(value)),
        MUFFLE => stream.set_muffle(f64::from(value)),
        _ => {}
    }
}

/// `mark` as the seam's two words (design §11.1): the frames, then the rate with the part
/// above it.
pub fn words(mark: Mark) -> [u64; 2] {
    let later = u64::from(mark.part == Part::Later);
    [mark.frames, u64::from(mark.rate) | later << 32]
}

/// The mark of [`words`]; `None` for words no mark has.
pub fn mark(words: [u64; 2]) -> Option<Mark> {
    let part = match words[1] >> 32 {
        0 => Part::First,
        1 => Part::Later,
        _ => return None,
    };
    Some(Mark {
        part,
        frames: words[0],
        rate: u32::try_from(words[1] & u64::from(u32::MAX)).ok()?,
    })
}
