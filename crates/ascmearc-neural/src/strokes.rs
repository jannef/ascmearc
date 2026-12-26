//! Fast notes. The performer learned few of them: in a run it passes notes by, and of a tremolo's
//! strokes it loses some. A player does neither, so what it drew is put right here.

use alloc::vec::Vec;

use crate::chance::Chance;
use crate::curves::sin_cos;
use crate::performer::{Moment, Note, middle};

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
    /// strokes' unevenness.
    pub fn apply(&self, notes: &[Note], sung: &mut [Moment], seed: u64) {
        if sung.is_empty() {
            return;
        }
        self.land(notes, sung);
        self.part(notes, sung, &mut Chance(seed));
    }

    /// Brings every note's middle to its key but for what is free, straight between the notes'
    /// middles, so that slides and vibrato stay.
    fn land(&self, notes: &[Note], sung: &mut [Moment]) {
        let free = self.free.max(0.0);
        // What moves one note moves its neighbours' slides too, so a few times.
        for _ in 0..3 {
            let off = notes.iter().map(|note| {
                let at = |share: f32| note.on + share * (note.off - note.on);
                let keys = among(sung, at(0.35), at(0.8)).iter().map(|x| x.key);
                let off = middle(keys.collect()) - note.key;
                (at(0.5), off - off.clamp(-free, free))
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
                let levels = among(sung, note.on, note.off).iter().map(|x| x.level);
                let top = levels.fold(-f32::INFINITY, f32::max);
                (0.5 * (note.on + note.off), top)
            };
            let tops: Vec<(f32, f32)> = run.iter().map(top).collect();
            let [low, high] = self.depth;
            let dip = |pair: &[Note]| {
                let half = 0.5 * (pair[0].off - pair[0].on).min(pair[1].off - pair[1].on);
                (pair[1].on, half, low + (high - low) * chance.even())
            };
            let dips: Vec<(f32, f32, f32)> = run.windows(2).map(dip).collect();
            let (first, last) = (tops[0].0, tops[tops.len() - 1].0);
            for (k, moment) in sung.iter_mut().enumerate() {
                let t = time(k);
                if t >= first && t < last {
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

/// The moments from `a` to `b` seconds, one at the least.
fn among(sung: &[Moment], a: f32, b: f32) -> &[Moment] {
    let at = |t: f32| (libm::ceilf(100.0 * t).max(0.0) as usize).min(sung.len());
    let a = at(a).min(sung.len() - 1);
    &sung[a..at(b).max(a + 1)]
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
            let at = |share: f32| note.on + share * 0.125;
            let keys = among(&flat, at(0.35), at(0.8)).iter().map(|x| x.key);
            let off = middle(keys.collect()) - note.key;
            assert!(off.abs() < 0.5, "{off} semitones off {}", note.key);
        }

        let held = run(0.1, 0.8, &[60.0]);
        let vibrato = |t: f32| 60.1 + 0.5 * (38.0 * t).sin();
        let mut true_ = sung(100, vibrato);
        STROKES.apply(&held, &mut true_, 1);
        assert!(true_ == sung(100, vibrato));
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
        let before = x.clone();
        STROKES.apply(&notes, &mut x, 1);
        for k in [20, 30, 40, 50] {
            let dip = 1.0 - x[k].level;
            assert!((4.0..=8.0).contains(&dip), "{dip} dB at {k}");
        }
        for k in [15, 25, 35, 45, 55] {
            assert!((x[k].level - 1.0).abs() < 0.1, "{} dB at {k}", x[k].level);
        }
        assert!(x[..15].iter().chain(&x[56..]).all(|x| x.level == 1.0));
        assert!(x.iter().zip(&before).all(|(a, b)| a.bright == b.bright));

        let all: Vec<f32> = x.iter().flat_map(|x| [x.key, x.level]).collect();
        let hash = hash(&all);
        assert_eq!(hash, 0x65c1_5cf1_0f1a_5eae, "{hash:#x}");
    }
}
