//! Held notes made calm: a rule on top of a network whose filters shake from frame to frame, which turns
//! the partials of a note that should stand still. Its answers for the tone are averaged over time, widely
//! where a note is held and hardly where its pitch or its loudness goes somewhere. The breath's stay as they are.
//!
//! A network that has learned to be calm needs none of it: then this file goes, with
//! [`Singer::calmed`](crate::Singer::calmed).

use alloc::collections::VecDeque;
use core::array::from_fn;

use crate::sound::{Frame, TONE};

/// Frames to either side that a held note's answer is the mean of, and one's that goes somewhere.
const WIDE: usize = 30;
const NARROW: usize = 3;
/// A pitch or a loudness goes as far as it does from so many frames before to as many after.
const FAR: usize = 10;
/// What goes somewhere does so for so many frames before and after too, and comes to it over so many.
const AROUND: usize = 12;
const SOFT: usize = 6;
/// Frames to either side that tell whether a frame goes somewhere, but for [`FAR`].
const SEEN: usize = AROUND + SOFT;
/// Semitones and dB that a held note may go, and how many more are all the way.
const KEY: [f32; 2] = [0.3, 0.3];
const LEVEL: [f32; 2] = [3.0, 5.0];

/// The shares of an average over [`WIDE`] frames to either side.
type Bell = [f32; 2 * WIDE + 1];

/// The wide average and the narrow one.
#[derive(Clone, Debug)]
pub(crate) struct Bells([Bell; 2]);

impl Bells {
    pub(crate) fn new() -> Self {
        Self([WIDE, NARROW].map(|reach| {
            from_fn(|k| {
                let off = k.abs_diff(WIDE).min(reach) as f64 / reach as f64;
                let height = 0.5 + 0.5 * libm::cos(core::f64::consts::PI * off);
                (height / reach as f64) as f32
            })
        }))
    }
}

/// The frames of a song around the one that is made calm.
#[derive(Debug, Default)]
pub(crate) struct Calm {
    /// From [`WIDE`] before it on, or from the song's first, to the newest.
    frames: VecDeque<Frame>,
    /// The place in the song of the first of them, and of the one that is made calm next.
    first: usize,
    next: usize,
}

impl Calm {
    /// How many frames later a frame comes out.
    pub(crate) const LATE: usize = WIDE;

    /// Takes the next frame of a song of `song` frames, and gives the one [`Calm::LATE`] before it. What the
    /// answers after the song say counts for nothing.
    pub(crate) fn pass(&mut self, bells: &Bells, song: usize, frame: Frame) -> Option<Frame> {
        self.frames.push_back(frame);
        if self.first + self.frames.len() <= self.next + WIDE {
            return None;
        }
        let at = self.next;
        self.next += 1;
        let mut calm = self.frames[at - self.first];
        if at < song {
            let goes = self.goes(at, song);
            for part in TONE {
                calm.answer[part].fill(0.0);
            }
            let Bells([wide, narrow]) = bells;
            for (k, (wide, narrow)) in wide.iter().zip(narrow).enumerate() {
                let share = wide + (narrow - wide) * goes;
                // Outside the song its first and its last frame go on.
                let near = (at + k).saturating_sub(WIDE).min(song - 1);
                let near = &self.frames[near - self.first].answer;
                for part in TONE {
                    let sums = calm.answer[part.clone()].iter_mut();
                    sums.zip(&near[part]).for_each(|(sum, a)| *sum += share * a);
                }
            }
        } else {
            // The song is over, and the network was not asked.
            calm.answer.fill(0.0);
        }
        if self.next > self.first + WIDE {
            self.frames.pop_front();
            self.first += 1;
        }
        Some(calm)
    }

    /// 0 where the note of the frame `at` is held, to 1 where its pitch or its loudness goes somewhere.
    fn goes(&self, at: usize, song: usize) -> f32 {
        let far: [f32; 2 * SEEN + 1] = from_fn(|k| self.far((at + k).saturating_sub(SEEN), song));
        let most = |around: &[f32]| around.iter().fold(0.0_f32, |most, far| most.max(*far));
        // At the song's ends the mean is over what the first and the last frame have around them.
        let around = |k: usize| {
            let middle = (at + k).saturating_sub(SOFT).min(song - 1) + SEEN - at;
            &far[middle - AROUND..=middle + AROUND]
        };
        (0..=2 * SOFT).map(|k| most(around(k))).sum::<f32>() / (2 * SOFT + 1) as f32
    }

    /// How far the pitch or the loudness goes around a frame, 1 where it is all the way.
    fn far(&self, at: usize, song: usize) -> f32 {
        let last = (song - 1).saturating_sub(FAR);
        let middle = at.min(last).max(FAR);
        let frame = |at: usize| &self.frames[at.min(song - 1) - self.first];
        let (a, b) = (frame(middle - FAR), frame(middle + FAR));
        let key = 12.0 * libm::fabsf(libm::log2f(b.hertz / a.hertz));
        let level = libm::fabsf(b.level - a.level);
        let over = |way: f32, [free, more]: [f32; 2]| (way - free) / more;
        over(key, KEY).max(over(level, LEVEL)).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::*;
    use crate::sound::OUTPUTS;
    use crate::test_support::made_up;

    /// A song of so many frames made calm, its answers of no meaning.
    fn calmed(song: usize, wish: impl Fn(usize) -> [f32; 2]) -> [Vec<Frame>; 2] {
        let answers = made_up((song + Calm::LATE) * OUTPUTS, 3);
        let frame = |(at, answer): (usize, &[f32; OUTPUTS])| Frame {
            hertz: wish(at)[0],
            level: wish(at)[1],
            breath: 0.0,
            answer: *answer,
        };
        let given: Vec<Frame> = (answers.as_chunks().0.iter().enumerate())
            .map(frame)
            .collect();
        let (bells, mut calm) = (Bells::new(), Calm::default());
        let out = (given.iter()).filter_map(|frame| calm.pass(&bells, song, *frame));
        let out = out.collect();
        [given, out]
    }

    /// How far a number of the answers goes from one frame to the next at most, away from the song's ends.
    fn shakes(frames: &[Frame], number: usize) -> f32 {
        let pairs = frames[WIDE..frames.len() - 2 * WIDE].windows(2);
        let steps = pairs.map(|two| (two[1].answer[number] - two[0].answer[number]).abs());
        steps.fold(0.0, f32::max)
    }

    #[test]
    fn a_held_note_stands_still_and_one_that_goes_does_not() {
        let [tone, breath] = [TONE[0].start, TONE[0].end];
        let [given, held] = calmed(300, |_| [440.0, 22.0]);
        assert!(shakes(&given, tone) > 1.0, "it shook");
        assert!(shakes(&held, tone) < 0.1, "calm");
        let [_, louder] = calmed(300, |at| [440.0, 0.5 * at as f32]);
        let [_, higher] = calmed(300, |at| [440.0 + at as f32, 22.0]);
        for goes in [&louder, &higher] {
            let step = shakes(goes, tone);
            assert!((0.3..1.5).contains(&step), "hardly calmer: {step}");
        }
        for (given, held) in given.iter().zip(&held) {
            assert_eq!(given.answer[breath], held.answer[breath], "the breath's");
        }
    }

    #[test]
    fn a_song_of_any_length_keeps_its_place_and_an_answer_that_never_moves() {
        for song in [1, 12, 25, 90] {
            let wish = |at: usize| [440.0 + 9.0 * at as f32, 22.0];
            let [given, out] = calmed(song, wish);
            assert_eq!(out.len(), song);
            assert!(given.iter().zip(&out).all(|(a, b)| a.hertz == b.hertz));
            let (bells, mut calm) = (Bells::new(), Calm::default());
            let still = given.iter().map(|frame| Frame {
                answer: [0.7; OUTPUTS],
                ..*frame
            });
            for frame in still.filter_map(|frame| calm.pass(&bells, song, frame)) {
                let off = frame.answer.iter().map(|a| (a - 0.7).abs());
                assert!(off.fold(0.0, f32::max) < 1e-6, "of {song} frames");
            }
        }
    }
}
