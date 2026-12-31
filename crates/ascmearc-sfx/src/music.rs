//! A piece of music as the engine's `Stream` carries it: a [`MusicStream`]'s controls as
//! numbers, and its [`Mark`] as two words. The client's desktop maker and the web's worklet
//! both wrap a stream in the seam's `Stream`, and must agree on these; `ascmearc-music` keeps
//! its own API in its own types (the stream's setters, the mark's fields).

use ascmearc_music::scenes::Timed;
use ascmearc_music::{Mark, MusicStream, Part, Scenes, TimedScore};
use ascmearc_synth::Crew;

/// The control that reads every pan as 0: any value but 0 is on ([`MusicStream::set_mono`]).
pub const MONO: u16 = 0;

/// The control that places the stream left or right ([`MusicStream::set_pan`]).
pub const PAN: u16 = 1;

/// The control that muffles the stream ([`MusicStream::set_muffle`]).
pub const MUFFLE: u16 = 2;

/// The control that makes the stream quieter: a gain from 0 to 1 ([`MusicStream::set_level`]).
pub const LEVEL: u16 = 3;

/// Control `control` of `stream` set to `value`, from its next block: [`MONO`], [`PAN`],
/// [`MUFFLE`], [`LEVEL`]. Others do nothing.
pub fn set<B: AsRef<[u8]>, C: Crew<TimedScore<B>>>(
    stream: &mut MusicStream<B, C>,
    control: u16,
    value: f32,
) {
    match control {
        MONO => stream.set_mono(value != 0.0),
        PAN => stream.set_pan(f64::from(value)),
        MUFFLE => stream.set_muffle(f64::from(value)),
        LEVEL => stream.set_level(f64::from(value)),
        _ => {}
    }
}

/// [`set`] for a programme or a piece in [`Scenes`].
pub fn set_scenes<C: Crew<Timed>>(stream: &mut Scenes<C>, control: u16, value: f32) {
    match control {
        MONO => stream.set_mono(value != 0.0),
        PAN => stream.set_pan(f64::from(value)),
        MUFFLE => stream.set_muffle(f64::from(value)),
        LEVEL => stream.set_level(f64::from(value)),
        _ => {}
    }
}

/// A mark in a scene of a programme, as [`words`] with the scene's number above the part.
pub fn scene_words((scene, mark): (usize, Mark)) -> [u64; 2] {
    let [frames, rest] = words(mark);
    [frames, rest | (scene as u64) << 33]
}

/// The mark of [`scene_words`]; `None` for words no mark has.
pub fn scene_mark([frames, rest]: [u64; 2]) -> Option<(usize, Mark)> {
    let scene = usize::try_from(rest >> 33).ok()?;
    Some((scene, mark([frames, rest & ((1 << 33) - 1)])?))
}

/// `mark` as the seam's two words (docs/design/music.md §11.1): the frames, then the rate with
/// the part above it.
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

#[cfg(test)]
mod tests {
    use super::{mark, scene_mark, scene_words, words};
    use ascmearc_music::{Mark, Part};

    #[test]
    fn a_mark_round_trips_through_its_two_words() {
        for part in [Part::First, Part::Later] {
            let m = Mark {
                part,
                frames: u64::MAX - 3,
                rate: 768_000,
            };
            assert_eq!(mark(words(m)), Some(m));
            assert_eq!(scene_mark(words(m)), Some((0, m)));
            assert_eq!(scene_mark(scene_words((70_000, m))), Some((70_000, m)));
        }
        assert_eq!(mark([0, 2 << 32]), None, "no third part");
    }
}
