//! The voice count's hand fixtures (design §9.4, §16 M2c): each a few notes whose intervals are
//! worked out here by hand, in exact seconds, against the guard `g` = 250 µs.

use ascmearc_score::score::Score;

use crate::test_support::{compiled, score as piece};
use crate::voices::{CountError, Moment, Peak, cost, count, dump};

const ONE: &str = "[[voice]]\nid = \"1\"\n";

/// The note ids' moment on the first time through.
fn first(note: u32) -> Option<Moment> {
    Some(Moment { note, pass: 0 })
}

fn peak(s: &Score, tails: &[u32]) -> u32 {
    count(s, tails).expect("counted").piece.voices
}

// Three crotchets at 60 a minute: each sounds 23/25 of a second (the default gate) and the next
// begins a second after it, so 0.08 s lie between a note's end and the next onset.
const THREE: &str = "%abc-2.1\nX:1\nT:t\nL:1/4\nQ:1/4=60\nK:C\nCDE z|\n";

#[test]
fn notes_apart_by_more_than_their_tail_and_two_guards_are_one_voice() {
    let s = piece(THREE, ONE);
    // C: [−g, 0.92 + 0.005 + g] = [−0.00025, 0.92525]; D from 0.99975.
    let v = count(&s, &[5_000]).expect("counted");
    assert_eq!(
        v.piece,
        Peak {
            voices: 1,
            at: first(0)
        }
    );
    assert_eq!(v.most, Some((0, 1)));
    assert_eq!(v.channels, vec![v.piece]);
}

#[test]
fn intervals_are_closed_so_a_tail_that_meets_the_next_onset_is_a_second_voice() {
    let s = piece(THREE, ONE);
    // C ends at 0.92 + tail + g, D starts at 1 − g: they meet when tail = 0.08 − 2g = 79 500 µs.
    assert_eq!(peak(&s, &[79_499]), 1);
    let v = count(&s, &[79_500]).expect("counted");
    assert_eq!(v.piece.voices, 2);
    // First reached where D starts, D's own place.
    assert_eq!(v.piece.at, first(1));
    // A tail long enough to reach E: C ends at 0.92 + tail + g ≥ 2 − g when tail ≥ 1.0795 s.
    assert_eq!(peak(&s, &[1_079_499]), 2);
    assert_eq!(peak(&s, &[1_079_500]), 3);
}

#[test]
fn a_chord_is_one_voice_a_note() {
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nL:1/4\nQ:1/4=60\nK:C\n[CEG] z [CE] z|\n",
        ONE,
    );
    let v = count(&s, &[5_000]).expect("counted");
    assert_eq!(v.piece.voices, 3);
    // The chord's notes in the list's order: by pitch, C first.
    assert_eq!(v.piece.at, first(0));
}

const TWO: &str = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n\
                   V:A\nC2 E2|\n\
                   V:B\nz C3|\n";

const TWO_PERF: &str = "[[voice]]\nid = \"A\"\n\
                        [[voice]]\nid = \"B\"\n";

#[test]
fn each_channel_is_counted_alone_with_its_own_tail() {
    let s = piece(TWO, TWO_PERF);
    // A: C [0, 1.84], E [2, 3.84]; B: C [1, 3.76]. With no tail to speak of the piece's peak is
    // 2, first where B starts (at 1 − g), and each channel's is 1.
    let v = count(&s, &[1, 1]).expect("counted");
    assert_eq!(v.piece.voices, 2);
    assert_eq!(v.piece.at, first(1));
    assert_eq!(v.most, Some((0, 1)));
    assert_eq!(
        v.channels.iter().map(|p| p.voices).collect::<Vec<_>>(),
        [1, 1]
    );
    // A tail of 0.2 s on A only: its C rings to 2.04 + g, under its E: A holds 2, and so all 3
    // sound at E's onset.
    let v = count(&s, &[200_000, 1]).expect("counted");
    assert_eq!(v.piece.voices, 3);
    assert_eq!(v.piece.at, first(2));
    assert_eq!(v.most, Some((0, 2)));
    assert_eq!(v.channels[0].voices, 2);
    assert_eq!(v.channels[1].voices, 1);
    // The same tail on B instead changes nothing: B has one note.
    assert_eq!(peak(&s, &[1, 200_000]), 2);
}

#[test]
fn the_cost_weighs_each_note_by_its_channel() {
    let s = piece(TWO, TWO_PERF);
    // A: C [0, 1.84], E [2, 3.84]; B: C [1, 3.76]. With A's voices weighing 3 and B's 5, the
    // most at once is 8 (A's C or E under B's C).
    assert_eq!(cost(&s, &[1, 1], &[3, 5]), Ok(8));
    // Every weight 1 is the count's peak, with and without a tail.
    assert_eq!(cost(&s, &[1, 1], &[1, 1]), Ok(2));
    assert_eq!(cost(&s, &[200_000, 1], &[1, 1]), Ok(3));
    // A's tail rings under its E while B sounds: 3 + 3 + 5.
    assert_eq!(cost(&s, &[200_000, 1], &[3, 5]), Ok(11));
    // Light voices ringing beside a heavy one weigh what is sounding, not the peak times the
    // heaviest: 3 voices, but 1 + 1 + 5, never 3 × 5.
    assert_eq!(cost(&s, &[200_000, 1], &[1, 5]), Ok(7));
    assert!(matches!(
        cost(&s, &[1, 1], &[1]),
        Err(CountError::Tails { .. })
    ));
}

#[test]
fn a_rest_alone_is_no_voice() {
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nL:1/4\nQ:1/4=60\nK:C\nV:A\nC4|\nV:B\nz4|\n",
        TWO_PERF,
    );
    let v = count(&s, &[5_000, 5_000]).expect("counted");
    assert_eq!(
        v.channels[1],
        Peak {
            voices: 0,
            at: None
        }
    );
    assert_eq!(v.piece.voices, 1);
}

// One bar, a crotchet at its start and one at its end, looped from bar 1.
const TURN: &str = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\nC z z E|]\n";

#[test]
fn tails_cross_the_turn_and_are_counted_under_the_next_pass() {
    // E [3, 3.92] rings to 3.92 + 1.5 s + g = 5.42025. With no rest the next pass's C starts at
    // 4 − g: the peak, 2, is first reached on the second pass, where the first never reaches it.
    let s = piece(TURN, &format!("{ONE}[loop]\nfrom = \"1\"\nrest = 0\n"));
    let v = count(&s, &[1_500_000]).expect("counted");
    assert_eq!(v.piece.voices, 2);
    assert_eq!(v.piece.at, Some(Moment { note: 0, pass: 1 }));
    // A rest of 2 s puts the next C at 6 − g, after the tail.
    let s = piece(TURN, &format!("{ONE}[loop]\nfrom = \"1\"\nrest = 2\n"));
    assert_eq!(peak(&s, &[1_500_000]), 1);
    // The same piece not looped: nothing follows E.
    let s = piece(TURN, ONE);
    assert_eq!(peak(&s, &[1_500_000]), 1);
}

#[test]
fn a_lead_is_counted_once_and_its_tail_under_the_first_pass() {
    // The pickup G [−g, 0.92 + tail + g] is the lead; bar 1's C starts at 1 − g. A tail of 0.1 s
    // reaches it; on the next pass only the body's E sounds before C (ending 3.92 + 0.1 + g,
    // far before 5 − g).
    let abc = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\nG|C z z E|]\n";
    let s = piece(abc, &format!("{ONE}[loop]\nfrom = \"1\"\nrest = 0\n"));
    let v = count(&s, &[100_000]).expect("counted");
    assert_eq!(v.piece.voices, 2);
    assert_eq!(v.piece.at, first(1));
    let v = count(&s, &[79_499]).expect("counted");
    assert_eq!(v.piece.voices, 1);
}

#[test]
fn a_pass_no_longer_than_its_tail_and_two_guards_is_refused() {
    // The pass is 4 s: a tail of 4 s − 2g passes it exactly.
    let perf = format!("{ONE}[loop]\nfrom = \"1\"\nrest = 0\n");
    let s = piece(TURN, &perf);
    assert!(count(&s, &[3_999_499]).is_ok());
    assert_eq!(
        count(&s, &[3_999_500]),
        Err(CountError::ShortPass {
            pass_us: 4_000_000,
            tail_us: 3_999_500,
            channel: 0
        })
    );
}

#[test]
fn the_dump_names_the_peaks() {
    let s = compiled(TWO, TWO_PERF);
    let v = count(&s.score, &[200_000, 1]).expect("counted");
    assert_eq!(
        dump(&s, &v, 52),
        "voices  peak 3 at bar 1:3 (limit 52)  most A 2\n\
         voices  ch0   A      peak 2 at bar 1:3\n\
         voices  ch1   B      peak 1 at bar 1:2\n"
    );
}

/// A chord of 40 voices, each a line of two notes, as a full orchestra's tutti: the count is
/// tight, the player's own peak reaching it, with no tail (the written chord) and with a tail
/// that rings each first note under the next (40 + 40). The game's pieces' tables are its
/// content tests' (`ascmearc-core`, `content/music/pieces_tests.rs`).
#[test]
fn the_player_reaches_the_count_under_a_tutti() {
    let mut abc = String::from("%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n");
    let mut perf = String::new();
    for v in 0..40 {
        abc.push_str(&format!("V:V{v}\nC2 C2|]\n"));
        perf.push_str(&format!("[[voice]]\nid = \"V{v}\"\n"));
    }
    let s = piece(&abc, &perf);
    let player = crate::voices_proptests::player;
    for (tail, peak) in [(0, 40), (200_000, 80)] {
        let tails = vec![tail; s.channels.len()];
        assert_eq!(count(&s, &tails).expect("counted").piece.voices, peak);
        for rate in [8_000, 48_000] {
            assert_eq!(player(&s, &tails, rate), peak, "tail {tail}, rate {rate}");
        }
        // Every weight 1: the cost is the count.
        let ones = vec![1; s.channels.len()];
        assert_eq!(cost(&s, &tails, &ones), Ok(u64::from(peak)));
    }
}
