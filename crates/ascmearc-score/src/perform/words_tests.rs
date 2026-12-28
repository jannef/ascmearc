//! A voice that sings its words: the notes of a breath joined, and which syllable is where.

use super::tests::try_piece;
use crate::score::NoteParam;
use alloc::string::ToString;

const SUNG: &str = "[[voice]]\nid = \"1\"\nwords = true\n";

/// The words of `body` as `note@place text`.
fn words(body: &str) -> Vec<String> {
    let abc = format!("X:1\nL:1/4\nM:4/4\nQ:1/4=60\nK:C\n{body}\n");
    let score = try_piece(&abc, SUNG).expect("a piece");
    (score.words.iter())
        .map(|w| format!("{}@{} {}", w.note, w.at, w.text))
        .collect()
}

/// ABC 2.1 §5.1's signs: a hyphen, a held syllable, a skipped note, the next bar; a rest and the
/// tied and slurred notes; the last of two lines under one music, the first being the words as printed; the next line under the next music.
#[test]
fn a_line_of_words_is_given_to_the_notes_above_it() {
    let cases: [(&str, &[&str]); 7] = [
        (
            "CDEF|\nw: ma-na la wa",
            &["0@0 ma", "0@1/4 na", "0@1/2 la", "0@3/4 wa"],
        ),
        ("CDEF|\nw: ma__ na", &["0@0 ma", "0@3/4 na"]),
        ("CDEF|\nw: ma * na", &["0@0 ma", "0@1/2 na"]),
        ("CDEF|GABc|\nw: ma | na", &["0@0 ma", "0@1 na"]),
        ("CzEF|\nw: ma na", &["0@0 ma", "1@1/2 na"]),
        ("CDEF|\nw: Ma- ma\nw: na\n", &["0@0 na"]),
        ("CDEF|\nw: ma\nGABc|\nw: na", &["0@0 ma", "0@1 na"]),
    ];
    for (body, expected) in cases {
        assert_eq!(words(body), expected, "{body}");
    }
}

/// Up to a rest or a breath mark the notes are one, its pitch a step at each written note, its
/// level a line between them.
#[test]
fn a_breath_is_one_note_whose_pitch_steps() {
    let abc = "X:1\nL:1/4\nM:4/4\nQ:1/4=60\nK:C\n!p!C!f!E D z|\nw: ma na la\n";
    let score = try_piece(abc, SUNG).expect("a piece");
    assert_eq!(score.notes.len(), 1);
    let note = score.notes[0];
    // As long as it is written, where no gate is given.
    assert_eq!(
        (note.onset.to_string(), note.length.to_string()),
        ("0".into(), "3/4".into())
    );
    let of = |param| {
        (score.note_ramps.iter())
            .filter(|r| r.param == param)
            .map(|r| format!("{}..{} {} {}", r.from, r.to, r.start, r.end))
            .collect::<Vec<_>>()
    };
    let pitch = [
        "0..1/4 0.00 0.00",
        "1/4..1/2 4.00 4.00",
        "1/2..3/4 2.00 2.00",
    ];
    assert_eq!(of(NoteParam::Pitch), pitch);
    let gain = [
        "0..1/4 0.00 9.70",
        "1/4..1/2 9.70 9.70",
        "1/2..3/4 9.70 9.70",
    ];
    assert_eq!(of(NoteParam::Gain), gain);
    let gated = format!("{SUNG}gate = \"1/2\"\n");
    let short = try_piece(abc, &gated).expect("a piece").notes[0];
    assert_eq!(short.length.to_string(), "5/8");
    let breathed = abc.replace(" D", " !breath!D");
    assert_eq!(try_piece(&breathed, SUNG).expect("a piece").notes.len(), 2);
}

#[test]
fn only_a_voice_that_sings_its_words_is_joined_and_it_sings_one_note_at_a_time() {
    let abc = "X:1\nL:1/4\nM:4/4\nQ:1/4=60\nK:C\nCDEF|\nw: ma na la wa\n";
    let plain = try_piece(abc, "[[voice]]\nid = \"1\"\n").expect("a piece");
    assert_eq!((plain.notes.len(), plain.words.len()), (4, 0));
    let refused = |abc: &str| {
        let score = try_piece(abc, SUNG);
        score.map(|_| ()).expect_err("refused").to_string()
    };
    assert!(refused(&abc.replace("CDEF", "[CE]DEF")).contains("one note at a time"));
    assert!(refused("X:1\nL:1/4\nK:C\nCDEF|\n").contains("no w: line has any"));
}

/// A performance's gain is the mix's, on its own notes alone: what is left is what the score says.
#[test]
fn a_gain_of_the_performance_is_the_mixs() {
    let abc = "X:1\nL:1/4\nM:4/4\nQ:1/4=60\nK:C\n!p!C!f!E D z|\nw: ma na la\n";
    let louder = "[[expression]]\nword = \"ours\"\nat = \"1:3\"\nvoices = [\"1\"]\ngain = 6.0\n";
    let score = try_piece(abc, &format!("{SUNG}{louder}")).expect("a piece");
    let of = |param| {
        let own = score.note_ramps.iter().filter(move |r| r.param == param);
        own.map(|r| format!("{}..{} {} {}", r.from, r.to, r.start, r.end))
            .collect::<Vec<_>>()
    };
    assert_eq!(score.notes[0].mix.to_string(), "0.00");
    let mix = [
        "0..1/4 0.00 0.00",
        "1/4..1/2 0.00 0.00",
        "1/2..3/4 6.00 6.00",
    ];
    assert_eq!(of(NoteParam::Mix), mix);
    assert_eq!(of(NoteParam::Gain)[2], "1/2..3/4 15.70 15.70");
    let plain = "X:1\nL:1/4\nM:4/4\nQ:1/4=60\nK:C\nCDEF|\n";
    let voice = "[[voice]]\nid = \"1\"\n";
    let note = try_piece(plain, &format!("{voice}{}", louder.replace("1:3", "1"))).expect("one");
    assert_eq!(note.notes[0].mix.to_string(), "6.00");
}
