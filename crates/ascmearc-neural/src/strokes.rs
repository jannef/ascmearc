//! Fast notes. The performer learned few of them: in a run it passes notes by, and of a tremolo's
//! strokes it loses some. A player does neither, so what it drew is put right here.

use alloc::vec::Vec;

use crate::chance::Chance;
use crate::curves::sin_cos;
use crate::performer::{Moment, Note, among, off};

/// How a player's fast notes are put right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strokes {
    /// Semitones the middle of a note may lie off its key.
    pub free: f32,
    /// Notes on one key that touch are strokes of a tremolo where each is shorter, in seconds.
    pub brief: f32,
    /// How deep the loudness dips between two strokes, at the least and at the most, dB.
    pub depth: [f32; 2],
}

impl Strokes {
    /// Puts a phrase right that [`crate::Phrase::sung`] gave for these notes; `seed` for the
    /// strokes' unevenness. The notes are in order, as they were for the phrase.
    ///
    /// It allocates, and never belongs on the thread that must not wait.
    pub fn apply(&self, notes: &[Note], sung: &mut [Moment], seed: u64) {
        self.land(notes, sung);
        self.part(notes, sung, &mut Chance(seed));
    }

    /// Brings the middle of every note of 30 ms or more to its key but for what is free, straight
    /// between the notes' middles, so that slides and vibrato stay.
    fn land(&self, notes: &[Note], sung: &mut [Moment]) {
        let free = self.free.max(0.0);
        // What moves one note moves its neighbours' slides too, so a few times.
        for _ in 0..3 {
            let off = notes.iter().filter_map(|note| {
                let off = off(note, sung, time)?;
                let middle = note.on + 0.5 * (note.off - note.on);
                Some((middle, off - off.clamp(-free, free)))
            });
            let off: Vec<(f32, f32)> = off.collect();
            for (k, moment) in sung.iter_mut().enumerate() {
                moment.key -= between(&off, time(k));
            }
        }
    }

    /// Parts a tremolo's strokes: between the middles of its first and its last the loudness goes
    /// straight from top to top, less a dip where each begins.
    fn part(&self, notes: &[Note], sung: &mut [Moment], chance: &mut Chance) {
        let brief = |note: &Note| note.off - note.on < self.brief;
        let again =
            |a: &Note, b: &Note| a.key == b.key && b.on - a.off < 0.02 && brief(a) && brief(b);
        for run in notes.chunk_by(again).filter(|run| run.len() > 1) {
            let top = |note: &Note| {
                let levels = among(sung, time, note.on, note.off).iter();
                let top = levels.map(|x| x.level).reduce(f32::max)?;
                Some((0.5 * (note.on + note.off), top))
            };
            let tops: Vec<(f32, f32)> = run.iter().filter_map(top).collect();
            let (Some((first, _)), Some((last, _))) = (tops.first(), tops.last()) else {
                continue;
            };
            let [low, high] = self.depth;
            let dip = |pair: &[Note]| {
                let half = 0.5 * (pair[0].off - pair[0].on).min(pair[1].off - pair[1].on);
                (pair[1].on, half, low + (high - low) * chance.even())
            };
            let dips: Vec<(f32, f32, f32)> = run.windows(2).map(dip).collect();
            for (k, moment) in sung.iter_mut().enumerate() {
                let t = time(k);
                if t >= *first && t < *last {
                    let deep = dips.iter().fold(0.0_f32, |deep, (on, half, depth)| {
                        let near = ((t - on).abs() / half).min(1.0);
                        deep.max(depth * (0.5 + 0.5 * sin_cos(0.5 * near).1))
                    });
                    moment.level = between(&tops, t) - deep;
                }
            }
        }
    }
}

/// The time of a moment, in seconds.
fn time(k: usize) -> f32 {
    k as f32 / 100.0
}

/// What a line through `points` is at `t`; before the first and after the last as they are.
fn between(points: &[(f32, f32)], t: f32) -> f32 {
    let next = points.partition_point(|(at, _)| *at <= t);
    match (
        next.checked_sub(1).map(|last| points[last]),
        points.get(next),
    ) {
        (Some((a, x)), Some((b, y))) => x + (y - x) * ((t - a) / (b - a)),
        (Some((_, x)), None) | (None, Some(&(_, x))) => x,
        (None, None) => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::performer::middle;
    use crate::test_support::hash;

    const STROKES: Strokes = Strokes {
        free: 0.25,
        brief: 0.2,
        depth: [4.0, 8.0],
    };

    fn run(first: f32, long: f32, keys: &[f32]) -> Vec<Note> {
        let at = |k: usize| first + long * k as f32;
        let note = |(k, key): (usize, &f32)| Note {
            on: at(k),
            off: at(k + 1),
            key: *key,
        };
        keys.iter().enumerate().map(note).collect()
    }

    fn sung(length: usize, key: impl Fn(f32) -> f32) -> Vec<Moment> {
        let one = |k| Moment {
            key: key(time(k)),
            level: 1.0,
            bright: 0.0,
        };
        (0..length).map(one).collect()
    }

    #[test]
    fn a_run_lands_on_its_notes_and_a_true_note_keeps_its_vibrato() {
        let notes = run(0.125, 0.125, &[60.0, 62.0, 64.0, 65.0, 67.0, 60.0]);
        // Passed by in the middle, two semitones flat and more.
        let mut flat = sung(100, |t| 60.0 + 4.0 * t);
        STROKES.apply(&notes, &mut flat, 1);
        for note in &notes {
            let inside = note.on + 0.35 * 0.125..note.on + 0.8 * 0.125;
            let keys = flat.iter().enumerate();
            let keys = keys.filter(|(k, _)| inside.contains(&time(*k)));
            let off = middle(keys.map(|(_, x)| x.key).collect()) - note.key;
            assert!(off.abs() < 0.3, "{off} semitones off {}", note.key);
        }

        let held = run(0.1, 0.8, &[60.0]);
        let vibrato = |t: f32| 60.1 + 0.5 * (38.0 * t).sin();
        let mut true_ = sung(100, vibrato);
        STROKES.apply(&held, &mut true_, 1);
        assert!(true_ == sung(100, vibrato));
    }

    #[test]
    fn what_was_not_sung_moves_nothing() {
        // A true note, and one that begins where the sound ends.
        let mut notes = run(0.0, 1.0, &[60.0]);
        notes.extend(run(1.0, 0.5, &[72.0]));
        let mut x = sung(100, |_| 60.0);
        STROKES.apply(&notes, &mut x, 1);
        assert!(x == sung(100, |_| 60.0));
        // A tremolo that goes on after it: as the same tremolo cut there.
        let with = |strokes: usize| {
            let mut x = sung(100, |_| 60.0);
            STROKES.apply(&run(0.75, 0.125, &[60.0; 9][..strokes]), &mut x, 1);
            x
        };
        assert!(with(9).iter().all(|x| x.level.is_finite()));
        assert!(with(9)[..93] == with(2)[..93]);
    }

    #[test]
    fn less_than_nothing_free_is_nothing() {
        let notes = run(0.125, 0.25, &[60.0, 62.0]);
        let with = |free| {
            let mut x = sung(80, |_| 60.5);
            Strokes { free, ..STROKES }.apply(&notes, &mut x, 1);
            x
        };
        assert!(with(-1.0) == with(0.0) && with(f32::NAN) == with(0.0));
        // Nothing sung, and no notes.
        STROKES.apply(&notes, &mut [], 1);
        STROKES.apply(&[], &mut with(0.0), 1);
    }

    #[test]
    fn a_tremolos_strokes_are_parted_and_nothing_else_is() {
        let mut notes = run(0.1, 0.1, &[60.0; 5]);
        // Another key, and two on one key that are held.
        notes.extend(run(0.6, 0.1, &[62.0]));
        notes.extend(run(0.7, 0.4, &[60.0; 2]));
        let mut x = sung(160, |t| if (0.6..0.7).contains(&t) { 62.0 } else { 60.0 });
        // The third stroke is lost, and the others are not alike.
        let tops = [1.0, 3.0, -9.0, 2.0, 1.0];
        for (k, x) in x[10..60].iter_mut().enumerate() {
            x.level = tops[k / 10];
        }
        let before = x.clone();
        STROKES.apply(&notes, &mut x, 1);
        for (k, top) in tops.iter().enumerate() {
            let level = x[15 + 10 * k].level;
            assert!((level - top).abs() < 0.1, "stroke {k}: {level} dB");
        }
        for (k, pair) in tops.windows(2).enumerate() {
            let dip = 0.5 * (pair[0] + pair[1]) - x[20 + 10 * k].level;
            assert!((3.9..=8.1).contains(&dip), "{dip} dB after stroke {k}");
        }
        assert!(x[..15].iter().chain(&x[56..]).all(|x| x.level == 1.0));
        assert!(x.iter().zip(&before).all(|(a, b)| a.bright == b.bright));

        let all: Vec<f32> = x.iter().flat_map(|x| [x.key, x.level]).collect();
        let hash = hash(&all);
        assert_eq!(hash, 0x672e_b2be_4f9a_d0a5, "{hash:#x}");
    }
}
