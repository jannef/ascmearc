//! The exports fuzzed (design §15.5): over generated pieces and performances (the
//! performance's own generator: dynamics, articulations, graces, ornaments, hairpins held
//! across notes, lanes, tempo ramps, loops), every piece either exports or is refused for a
//! reason that holds; what exports reads back: the `.mid` through `midi-msg` to the exact notes
//! and tempo map, and the Clip File's content is the `.mid`'s.
//!
//! A refusal for the clock is checked apart from the writer: the least common multiple of the
//! quarter-note denominators of the notes, the ramps (each stepped by 1/32 from its start), the
//! tempo segments, and the end, a subset of what the file holds, must pass the format's limit.

use proptest::prelude::*;

use super::Error;
use super::clip_tests::same_content;
use super::smf_tests::{clip, round_trip, smf};
use crate::fixed::Fixed;
use crate::perform::proptests::{perform, piece};
use crate::report::Compiled;
use crate::score::{NoteParam, NoteRamp};
use crate::time::Time;

/// The ticks a quarter note a subset of the file's times needs, or `None` past `u64`.
fn needed(s: &Compiled) -> Option<u64> {
    fn quarters_den(t: Time) -> u64 {
        t.checked_scale(4, 1).expect("fits").den().unsigned_abs()
    }
    let mut dens = Vec::new();
    for n in &s.score.notes {
        dens.push(quarters_den(n.onset));
        dens.push(quarters_den(n.end()));
    }
    let ramps = s
        .score
        .note_ramps
        .iter()
        .map(|r| (r.from, r.to, r.start != r.end))
        .chain(
            s.score
                .channel_ramps
                .iter()
                .map(|r| (r.from, r.to, r.start != r.end)),
        );
    for (from, to, moving) in ramps {
        dens.push(quarters_den(from));
        dens.push(quarters_den(to));
        if moving {
            // from + k/32 for k ≥ 1: the denominator of `from` with 1/32's (1/8 of a quarter).
            dens.push(crate::time::lcm(quarters_den(from), 8)?);
        }
    }
    let d = i64::try_from(s.score.tempo.grid).ok()?;
    for seg in &s.score.tempo.segments {
        dens.push(quarters_den(Time::new(i64::try_from(seg.from).ok()?, d)?));
    }
    dens.push(quarters_den(s.score.length));
    dens.into_iter().try_fold(1, crate::time::lcm)
}

/// Exports with `export`, or checks that its refusal holds.
fn exports(
    s: &Compiled,
    export: fn(&Compiled) -> Result<Vec<u8>, Error>,
    limit: u64,
) -> Result<bool, TestCaseError> {
    match export(s) {
        Ok(_) => Ok(true),
        Err(Error::Division { .. }) => {
            prop_assert!(
                needed(s).is_none_or(|q| q > limit),
                "refused, needing at most {limit}"
            );
            Ok(false)
        }
        Err(Error::Channels { needed, limit }) => {
            prop_assert!(needed > limit);
            Ok(false)
        }
        Err(e) => Err(TestCaseError::fail(e.to_string())),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn generated_pieces_export_and_read_back(p in piece(), unit in prop_oneof![Just(8_u32), Just(16)]) {
        let s = perform(&p.abc(unit, 0), &p.performance())?;
        let mid = exports(&s, smf, 0x7FFF)?;
        let midi2 = exports(&s, clip, 0xFFFF)?;
        if mid {
            round_trip(&s);
        }
        if mid && midi2 {
            same_content(&s);
        }
        if midi2 {
            let c = super::read::clip(&clip(&s).expect("exports"));
            prop_assert_eq!(c.notes.len(), s.score.notes.len());
        }
    }

    /// With pitch ramps of up to an octave either way on some notes: the `.mid` bends on a
    /// channel of the note's own where it needs one, the Clip File sets the note's pitch.
    #[test]
    fn pitch_ramps_export_too(
        p in piece(),
        picks in proptest::collection::vec((any::<proptest::sample::Index>(), -12_i32..=12), 1..4),
    ) {
        let mut s = perform(&p.abc(8, 0), &p.performance())?;
        prop_assume!(!s.score.notes.is_empty());
        for (k, semitones) in picks {
            let n = s.score.notes[k.index(s.score.notes.len())];
            if s.score.note_ramps.iter().any(|r| r.note == n.id && r.param == NoteParam::Pitch) {
                continue;
            }
            let half = n.length.checked_scale(1, 2).expect("fits");
            s.score.note_ramps.push(NoteRamp {
                note: n.id,
                param: NoteParam::Pitch,
                from: n.onset,
                to: n.onset.checked_add(half).expect("fits"),
                start: Fixed::ZERO,
                end: Fixed::int(semitones).expect("fits"),
            });
        }
        s.score.note_ramps.sort_by_key(|r| (r.note, r.from, r.param));
        if exports(&s, smf, 0x7FFF)? {
            round_trip(&s);
        }
        if exports(&s, clip, 0xFFFF)? {
            let c = super::read::clip(&clip(&s).expect("exports"));
            prop_assert_eq!(c.notes.len(), s.score.notes.len());
            prop_assert!(c.per_note.iter().all(|x| x.3 == 3 || x.3 == 7));
        }
    }
}

/// How often the generated pieces export, so the properties above are not empty: over a fixed
/// run, at least nine in ten export to each format.
#[test]
fn most_generated_pieces_export() {
    use proptest::strategy::ValueTree;
    use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
    let mut runner = TestRunner::new_with_rng(
        Config::default(),
        TestRng::deterministic_rng(RngAlgorithm::ChaCha),
    );
    let (mut mid, mut midi2, mut all) = (0, 0, 0);
    for _ in 0..200 {
        let p = piece().new_tree(&mut runner).expect("a piece").current();
        let Ok(s) = perform(&p.abc(8, 0), &p.performance()) else {
            continue;
        };
        all += 1;
        mid += usize::from(smf(&s).is_ok());
        midi2 += usize::from(clip(&s).is_ok());
    }
    assert!(all >= 150, "{all} performed");
    // As built: 193 and 196 of 200; the rest need a finer clock than the header holds.
    assert!(mid * 10 >= all * 9, ".mid: {mid} of {all}");
    assert!(midi2 * 10 >= all * 9, ".midi2: {midi2} of {all}");
}
