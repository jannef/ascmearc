//! When the vowels of quick words are sung: singers who have many consonants to say on a short note do
//! not swallow them, they take the time.

use alloc::vec::Vec;

/// How long singers take from one vowel to the next at least, however short the note is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Quick {
    /// Seconds with at most one consonant between the two, with two, and with more.
    pub least: [f64; 3],
    /// Seconds a vowel comes after its beat at most.
    pub late: f64,
}

impl Quick {
    /// When the vowels are sung that are written at `beats`, in seconds, before a breath's end at `end`.
    /// `between` counts the consonants between each vowel and the next.
    ///
    /// A vowel too near to the next begins sooner, as far as the note before it is longer than its own least;
    /// what is still missing makes the next one late, and the notes after it take that up. The first
    /// vowel and the end stay where they are, and no note becomes shorter than both its least and its
    /// written length.
    #[must_use]
    pub fn sung(&self, beats: &[f64], between: &[usize], end: f64) -> Vec<f64> {
        let mut sung = beats.to_vec();
        let ends = beats.iter().skip(1).chain([&end]);
        let written: Vec<f64> = beats.iter().zip(ends).map(|(from, to)| to - from).collect();
        // The last vowel has nothing to reach but the end.
        let least = |k: usize| self.least[between.get(k).map_or(0, |n| n.saturating_sub(1).min(2))];
        // How late each vowel may be, so that those after it can take it up before the end.
        let mut late = alloc::vec![0.0; beats.len()];
        let mut after = 0.0;
        for k in (0..beats.len()).rev() {
            after = f64::min(self.late, after + (written[k] - least(k)).max(0.0));
            late[k] = after;
        }
        for k in 1..sung.len() {
            let from = sung[k - 1];
            let missing = from + least(k - 1) - beats[k];
            if missing <= 0.0 {
                continue;
            }
            let spare = match k.checked_sub(2) {
                Some(before) => (from - sung[before] - least(before)).max(0.0),
                None => 0.0,
            };
            let sooner = missing.min(spare);
            sung[k - 1] -= sooner;
            sung[k] += (missing - sooner).min(late[k]);
        }
        sung
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUICK: Quick = Quick {
        least: [0.12, 0.16, 0.22],
        late: 0.13,
    };

    /// The vowels of notes of `lengths` ms from 0 on, in whole ms.
    fn sung(lengths: &[u32], between: &[usize]) -> Vec<i64> {
        let mut at = 0;
        let mut beats = Vec::new();
        for length in lengths {
            beats.push(f64::from(at) / 1000.0);
            at += length;
        }
        let sung = QUICK.sung(&beats, between, f64::from(at) / 1000.0);
        sung.iter().map(|at| (at * 1000.0).round() as i64).collect()
    }

    #[test]
    fn notes_with_time_enough_stay_on_their_beats() {
        assert_eq!(sung(&[220, 160, 120, 300], &[3, 2, 1]), [0, 220, 380, 500]);
        assert_eq!(sung(&[], &[]), []);
        assert_eq!(sung(&[50], &[]), [0]);
    }

    #[test]
    fn a_long_note_before_gives_the_time() {
        assert_eq!(sung(&[315, 105, 400], &[2, 3]), [0, 200, 420]);
    }

    /// It keeps its own least, and the next vowel is late by the rest.
    #[test]
    fn what_the_note_before_cannot_give_makes_the_next_late() {
        assert_eq!(sung(&[180, 105, 400], &[2, 3]), [0, 160, 380]);
        // A breath's first note has none before it.
        assert_eq!(sung(&[105, 400], &[3]), [0, 220]);
    }

    /// In a run of short notes it does not add up without end.
    #[test]
    fn a_vowel_is_never_later_than_so_much() {
        let sung = sung(&[100, 100, 100, 100, 100, 600], &[3, 3, 3, 3, 3]);
        assert_eq!(sung, [0, 220, 330, 430, 530, 630]);
    }

    /// The breath ends when it is written to: the last short note is not eaten up.
    #[test]
    fn the_end_waits_for_no_one() {
        assert_eq!(sung(&[105, 105], &[3]), [0, 105]);
        assert_eq!(sung(&[105, 105, 150], &[3, 3]), [0, 135, 240]);
    }

    /// Whatever is asked, the order stays, no vowel is over-late, and none that has its time is cut under it.
    #[test]
    fn no_note_is_cut_under_its_least_or_its_written_length() {
        let mut state = 7_u32;
        let mut draw = |most: u32| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 16) % most
        };
        for _ in 0..2000 {
            let count = 1 + draw(9) as usize;
            let lengths: Vec<f64> = (0..count)
                .map(|_| f64::from(20 + draw(400)) / 1000.0)
                .collect();
            let between: Vec<usize> = (1..count).map(|_| draw(6) as usize).collect();
            let mut beats = alloc::vec![1.0];
            beats.extend(lengths.iter().scan(1.0, |at, long| {
                *at += long;
                Some(*at)
            }));
            let end = beats.pop().expect("an end");
            let mut sung = QUICK.sung(&beats, &between, end);
            assert!(sung[0] == beats[0]);
            assert!(
                sung.iter()
                    .zip(&beats)
                    .all(|(sung, beat)| sung - beat <= QUICK.late + 1e-9)
            );
            sung.push(end);
            for (k, long) in lengths.iter().enumerate() {
                let least = QUICK.least[between.get(k).map_or(0, |n| n.saturating_sub(1).min(2))];
                let own = sung[k + 1] - sung[k];
                assert!(
                    own >= least.min(*long) - 1e-9,
                    "{lengths:?} {between:?} {sung:?}"
                );
            }
        }
    }
}
