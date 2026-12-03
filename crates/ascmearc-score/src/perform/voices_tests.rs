//! The voice count's hand fixtures (design §9.4, §16 M2c): each a few notes whose intervals are
//! worked out here by hand, in exact seconds, against the guard `g` = 250 µs.

use super::file::{Defaults, Performance};
use super::tests::{DEFAULTS, compiled, piece};
use super::voices::{CountError, Moment, Peak, Voices, check, cost, count, dump};
use super::{PieceError, Texts};
use crate::expand::Limits;
use crate::score::Score;

const ONE: &str = "[[voice]]\nid = \"1\"\npatch = \"x\"\n";

/// The note ids' moment on the first time through.
fn first(note: u32) -> Option<Moment> {
    Some(Moment { note, pass: 0 })
}

fn peak(s: &Score, tails: &[u32]) -> u32 {
    count(s, tails).expect("counted").piece.voices
}

/// `check` on a piece, with its texts.
fn checked(abc: &str, perf: &str, tails: &[u32], limit: u32) -> Result<Voices, PieceError> {
    let s = compiled(abc, perf);
    let p: Performance = toml::from_str(perf).expect("toml");
    let _: Defaults = toml::from_str(DEFAULTS).expect("toml");
    let texts = Texts {
        score: abc,
        performance: perf,
        defaults: DEFAULTS,
    };
    check(&s, tails, limit, &p, &texts)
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

const TWO_PERF: &str = "[[voice]]\nid = \"A\"\npatch = \"x\"\n\
                        [[voice]]\nid = \"B\"\npatch = \"x\"\n";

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
fn the_cost_with_every_weight_one_is_the_peak_of_both_pieces() {
    for (abc, perf) in [
        (
            include_str!("../../../../assets/music/rheingold_vorspiel.abc"),
            include_str!("../../../../assets/music/rheingold_vorspiel.toml"),
        ),
        (
            include_str!("../../../../assets/music/wagner_death.abc"),
            include_str!("../../../../assets/music/wagner_death.toml"),
        ),
    ] {
        let s = piece(abc, perf);
        for tail in [7_000, 105_000, 405_000] {
            let tails = vec![tail; s.channels.len()];
            let ones = vec![1; s.channels.len()];
            let peak = count(&s, &tails).expect("counted").piece.voices;
            assert_eq!(cost(&s, &tails, &ones), Ok(u64::from(peak)));
        }
    }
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
fn a_pass_no_longer_than_its_tail_and_two_guards_is_refused_at_the_loop() {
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
    match checked(TURN, &perf, &[3_999_500], 52) {
        Err(PieceError::Performance(p)) => {
            assert_eq!((p.line, p.column), (4, 1), "{}", p.message);
            assert!(
                p.message.contains(
                    "a pass of the loop lasts 4 s, no longer than its longest tail (3.9995 s)"
                ),
                "{}",
                p.message
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_piece_past_the_limit_is_refused_at_its_peak() {
    let perf = TWO_PERF;
    // A's C rings under its E (0.2 s): three sound at E, line 9 column 4.
    let tails = [200_000, 1];
    match checked(TWO, perf, &tails, 2) {
        Err(PieceError::Score(d)) => {
            assert_eq!((d.line, d.column), (9, 4), "{}", d.message);
            assert_eq!(
                d.message,
                "bar 1:3: 3 notes sound at once, the limit is 2 (A holds 2)"
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(checked(TWO, perf, &tails, 3).is_ok());
}

#[test]
fn a_channel_past_its_own_voices_is_refused_at_its_note() {
    let perf = "[[voice]]\nid = \"A\"\npatch = \"x\"\nvoices = 1\n\
                [[voice]]\nid = \"B\"\npatch = \"x\"\n";
    match checked(TWO, perf, &[200_000, 1], 52) {
        Err(PieceError::Score(d)) => {
            assert_eq!((d.line, d.column), (9, 4), "{}", d.message);
            assert_eq!(
                d.message,
                "bar 1:3: voice A sounds 2 notes at once, its [[voice]].voices is 1"
            );
        }
        other => panic!("{other:?}"),
    }
    // B's own limit is not reached.
    let perf = "[[voice]]\nid = \"A\"\npatch = \"x\"\n\
                [[voice]]\nid = \"B\"\npatch = \"x\"\nvoices = 1\n";
    assert!(checked(TWO, perf, &[200_000, 1], 52).is_ok());
}

#[test]
fn a_refusal_on_a_later_pass_names_the_pass() {
    let perf = format!("{ONE}[loop]\nfrom = \"1\"\nrest = 0\n");
    match checked(TURN, &perf, &[1_500_000], 1) {
        Err(PieceError::Score(d)) => {
            assert_eq!((d.line, d.column), (8, 1), "{}", d.message);
            assert_eq!(
                d.message,
                "bar 1:1, pass 2: 2 notes sound at once, the limit is 1 (1 holds 2)"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
#[should_panic(expected = "1 tails for 2 channels")]
fn tails_not_one_a_channel_are_the_callers_mistake() {
    let _ = checked(TWO, TWO_PERF, &[1], 52);
}

#[test]
fn a_refusal_names_the_peak_not_the_first_note_past_the_limit() {
    // A limit of 1 is first passed where B starts (bar 1:2, 2 sound), but the refusal names
    // the peak, 3 at A's E.
    match checked(TWO, TWO_PERF, &[200_000, 1], 1) {
        Err(PieceError::Score(d)) => {
            assert_eq!((d.line, d.column), (9, 4), "{}", d.message);
            assert_eq!(
                d.message,
                "bar 1:3: 3 notes sound at once, the limit is 1 (A holds 2)"
            );
        }
        other => panic!("{other:?}"),
    }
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

/// The *Vorspiel* with the stand-in performance of `perform/tests.rs` (every voice on one
/// patch, looped from bar 1 with 4 s of rest), counted with one tail for every voice: a decay
/// of 2 ms (the least a sound may have), 0.1 s (the sounds' default), 0.25, 0.5, 1, 2, and 4 s,
/// each with the 5 ms. The patches are M4b's; these are the peaks design §9.4's rule is applied
/// to until then, and its table.
#[test]
fn the_vorspiels_peak_by_tail() {
    let abc = include_str!("../../../../assets/music/rheingold_vorspiel.abc");
    let parsed = crate::abc::parse(abc).expect("the Vorspiel parses");
    let timeline = crate::expand::expand(abc, &parsed.file, None, &Limits::DEFAULT)
        .expect("the Vorspiel expands");
    let mut perf = String::new();
    for v in &timeline.voices {
        perf.push_str(&format!("[[voice]]\nid = \"{}\"\npatch = \"x\"\n", v.id));
    }
    perf.push_str("[loop]\nfrom = \"1\"\nrest = 4\n");
    let all = compiled(abc, &perf);
    let s = &all.score;
    let tails = |us: u32| vec![us; s.channels.len()];
    let mut found = Vec::new();
    for tail in [
        7_000, 105_000, 255_000, 505_000, 1_005_000, 2_005_000, 4_005_000,
    ] {
        let v = count(s, &tails(tail)).expect("counted");
        let at = v.piece.at.expect("notes sound");
        let n = &s.notes[at.note as usize];
        let bar = super::position_name(n.onset, &all.report.bars, s.length);
        found.push((tail, v.piece.voices, bar, at.pass));
    }
    let expected = [
        (7_000, 56, "116:4", 0),
        (105_000, 62, "115:1", 0),
        (255_000, 76, "128:1", 0),
        (505_000, 96, "130:4", 0),
        (1_005_000, 129, "132:3+1/2", 0),
        (2_005_000, 198, "130:4", 0),
        (4_005_000, 329, "134:3+1/2", 0),
    ]
    .map(|(t, n, bar, pass)| (t, n, bar.to_string(), pass));
    assert_eq!(found, expected);
    // The written lines never sound more than 37 notes at once (the player's peak with no
    // tail); what passes it is a tail under the next note of a joined line, and the player
    // reaches the count's 56 itself.
    let player = super::voices_proptests::player;
    assert_eq!(player(s, &tails(0), 48_000), 37);
    assert_eq!(player(s, &tails(7_000), 48_000), 56);
    assert_eq!(player(s, &tails(7_000), 8_000), 56);
}

/// The death music (#2392) with a stand-in performance (every voice on one patch, the defaults,
/// looped from bar 16 with 3 s of rest), counted as the *Vorspiel*'s above: its peak at the
/// sine's decay is what `limits.toml`'s `voices` was first set from (design §9.4).
#[test]
fn the_death_musics_peak_by_tail() {
    let abc = include_str!("../../../../assets/music/wagner_death.abc");
    let parsed = crate::abc::parse(abc).expect("the death music parses");
    let timeline = crate::expand::expand(abc, &parsed.file, None, &Limits::DEFAULT)
        .expect("the death music expands");
    let mut perf = String::new();
    for v in &timeline.voices {
        perf.push_str(&format!("[[voice]]\nid = \"{}\"\npatch = \"x\"\n", v.id));
    }
    perf.push_str("[loop]\nfrom = \"16\"\nrest = 3\n");
    let all = compiled(abc, &perf);
    let s = &all.score;
    let tails = |us: u32| vec![us; s.channels.len()];
    let mut found = Vec::new();
    for tail in [7_000, 105_000, 255_000] {
        let v = count(s, &tails(tail)).expect("counted");
        let at = v.piece.at.expect("notes sound");
        let n = &s.notes[at.note as usize];
        let bar = super::position_name(n.onset, &all.report.bars, s.length);
        found.push((tail, v.piece.voices, bar, at.pass));
    }
    let expected = [
        (7_000, 57, "22:1+1/8", 0),
        (105_000, 89, "22:1", 0),
        (255_000, 91, "22:1", 0),
    ]
    .map(|(t, n, bar, pass)| (t, n, bar.to_string(), pass));
    assert_eq!(found, expected);
    // The closing chord alone is 55 written notes; the rest of the 89 is bar 21's last eighths
    // ringing under it.
    let player = super::voices_proptests::player;
    assert_eq!(player(s, &tails(0), 48_000), 55);
}
