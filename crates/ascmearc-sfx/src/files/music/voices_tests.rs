//! The loader's voice check's hand fixtures (design §9.4): where each refusal is placed and
//! what it says. The count's own fixtures are `ascmearc-music`'s (`src/voices_tests.rs`), and
//! the check's (`src/playback_tests.rs`).

use ascmearc_music::voices::Voices;
use ascmearc_music::{Refusal, fit};
use ascmearc_score::diagnostic::{Diagnostic, Origin};
use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::Defaults;
use ascmearc_score::perform::{Sources, compile_piece};

use super::file::PerformanceFile;
use super::voices::place;

const DEFAULTS: &str = include_str!("../../../../../assets/music/defaults.toml");

/// `fit` on a piece, with its texts, its refusal placed.
fn checked(abc: &str, perf: &str, tails: &[u32], limit: u32) -> Result<Voices, Diagnostic> {
    let file: PerformanceFile = toml::from_str(perf).expect("toml");
    let d: Defaults = toml::from_str(DEFAULTS).expect("toml");
    let sources = Sources::new(abc, perf, DEFAULTS);
    let compiled = match compile_piece(&sources, file.score.get_ref(), &d, &Limits::DEFAULT) {
        Ok(c) => c,
        Err(e) => panic!("{}", e.first()),
    };
    fit(&compiled.score, file.play.get_ref(), tails, limit)
        .map_err(|r| place(&r, &compiled, &file, &sources).expect("a voice refusal"))
}

const ONE: &str = "[[score.voice]]\nid = \"1\"\n[[play.voice]]\nid = \"1\"\npatch = \"x\"\n";

const TWO: &str = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n\
                   V:A\nC2 E2|\n\
                   V:B\nz C3|\n";

const TWO_PERF: &str = "[[score.voice]]\nid = \"A\"\n[[score.voice]]\nid = \"B\"\n\
                        [[play.voice]]\nid = \"A\"\npatch = \"x\"\n\
                        [[play.voice]]\nid = \"B\"\npatch = \"x\"\n";

// One bar, a crotchet at its start and one at its end, looped from bar 1.
const TURN: &str = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\nC z z E|]\n";

#[test]
fn a_pass_no_longer_than_its_tail_and_two_guards_is_refused_at_the_loop() {
    // The pass is 4 s: a tail of 4 s − 2g passes it exactly.
    let perf = format!("{ONE}[score.loop]\nfrom = \"1\"\nrest = 0\n");
    assert!(checked(TURN, &perf, &[3_999_499], 52).is_ok());
    match checked(TURN, &perf, &[3_999_500], 52) {
        Err(p) if p.origin() == Origin::Performance => {
            assert_eq!((p.line(), p.column()), (6, 1), "{}", p.message());
            assert!(
                p.message().contains(
                    "a pass of the loop lasts 4 s, no longer than its longest tail (3.9995 s)"
                ),
                "{}",
                p.message()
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
        Err(d) if d.origin() == Origin::Score => {
            assert_eq!((d.line(), d.column()), (9, 4), "{}", d.message());
            assert_eq!(
                d.message(),
                "bar 1:3: 3 notes sound at once, the limit is 2 (A holds 2)"
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(checked(TWO, perf, &tails, 3).is_ok());
}

#[test]
fn a_channel_past_its_own_voices_is_refused_at_its_note() {
    let perf = "[[score.voice]]\nid = \"A\"\n[[score.voice]]\nid = \"B\"\n\
                [[play.voice]]\nid = \"A\"\npatch = \"x\"\nvoices = 1\n\
                [[play.voice]]\nid = \"B\"\npatch = \"x\"\n";
    match checked(TWO, perf, &[200_000, 1], 52) {
        Err(d) if d.origin() == Origin::Score => {
            assert_eq!((d.line(), d.column()), (9, 4), "{}", d.message());
            assert_eq!(
                d.message(),
                "bar 1:3: voice A sounds 2 notes at once, its [[play.voice]].voices is 1"
            );
        }
        other => panic!("{other:?}"),
    }
    // B's own limit is not reached.
    let perf = format!("{TWO_PERF}voices = 1\n");
    assert!(checked(TWO, &perf, &[200_000, 1], 52).is_ok());
}

#[test]
fn a_voices_own_limit_has_a_range() {
    // B's `voices`, on line 11 of its file.
    for n in [0, 129] {
        let perf = format!("{TWO_PERF}voices = {n}\n");
        match checked(TWO, &perf, &[1, 1], 52) {
            Err(p) if p.origin() == Origin::Performance => {
                assert_eq!((p.line(), p.column()), (11, 10), "{}", p.message());
                assert_eq!(
                    p.message(),
                    format!("[[play.voice]].voices is {n}, outside 1 to 128")
                );
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(checked(TWO, &format!("{TWO_PERF}voices = 128\n"), &[1, 1], 52).is_ok());
}

#[test]
fn a_refusal_on_a_later_pass_names_the_pass() {
    let perf = format!("{ONE}[score.loop]\nfrom = \"1\"\nrest = 0\n");
    match checked(TURN, &perf, &[1_500_000], 1) {
        Err(d) if d.origin() == Origin::Score => {
            assert_eq!((d.line(), d.column()), (8, 1), "{}", d.message());
            assert_eq!(
                d.message(),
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
        Err(d) if d.origin() == Origin::Score => {
            assert_eq!((d.line(), d.column()), (9, 4), "{}", d.message());
            assert_eq!(
                d.message(),
                "bar 1:3: 3 notes sound at once, the limit is 1 (A holds 2)"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// A word the table cannot read is refused at the line it is written on.
#[test]
fn a_word_is_refused_at_its_line() {
    let abc = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\nC2 E2|\nw: ma q\n";
    let perf = &ONE.replacen("\"1\"\n", "\"1\"\nwords = true\n", 1);
    let file: PerformanceFile = toml::from_str(perf).expect("toml");
    let d: Defaults = toml::from_str(DEFAULTS).expect("toml");
    let sources = Sources::new(abc, perf, DEFAULTS);
    let compiled = compile_piece(&sources, file.score.get_ref(), &d, &Limits::DEFAULT)
        .unwrap_or_else(|e| panic!("{}", e.first()));
    let why = "no such sound".to_owned();
    let refusal = place(&Refusal::Word { word: 1, why }, &compiled, &file, &sources);
    let refusal = refusal.expect("a word's refusal");
    assert_eq!(refusal.line(), 9, "{}", refusal.message());
}
