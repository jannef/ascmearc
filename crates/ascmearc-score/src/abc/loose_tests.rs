//! The loose reading (§2.1, §12.2; `docs/dev/music.md` "The loose reading"): which files and
//! tunes are read so, and each relaxation against the strict error it replaces. The corpus's
//! `loose/` holds a case of each; these are what it does not show.

use super::ast::{Reading, Section};
use super::{MAX_ERRORS, Parsed, dump, parse, print};
use crate::diagnostic::{Origin, Severity};
use crate::expand::{Limits, Timeline, expand};

fn ok(text: &str) -> Parsed {
    parse(text).unwrap_or_else(|e| panic!("refused:\n{e}"))
}

fn timeline(text: &str) -> Result<Timeline, String> {
    expand(text, &ok(text).file, None, &Limits::DEFAULT).map_err(|e| e.to_string())
}

fn tune_readings(parsed: &Parsed) -> Vec<Reading> {
    parsed
        .file
        .sections
        .iter()
        .filter_map(|s| match s {
            Section::Tune(t) => Some(t.reading),
            _ => None,
        })
        .collect()
}

const TUNE: &str = "X:1\nT:t\nK:C\nC\n";

#[test]
fn the_first_line_says_how_the_file_is_read() {
    use Reading::{Loose, Strict};
    for (first, reading) in [
        ("%abc-2.1\n", Strict),
        ("%abc-2.1  \n", Strict),
        ("\u{feff}%abc-2.1\n", Strict),
        ("", Loose),
        ("%abc\n", Loose),
        ("%abc-2.0\n", Loose),
        ("%abc-1.6\n", Loose),
        // Not a version line: a comment, and the file has none.
        (" %abc-2.1\n", Loose),
        ("% a tunebook\n", Loose),
    ] {
        let parsed = ok(&format!("{first}{TUNE}"));
        assert_eq!(parsed.file.reading, reading, "{first:?}");
        assert_eq!(tune_readings(&parsed), [reading], "{first:?}");
    }
}

#[test]
fn a_version_after_2_1_or_not_a_version_is_refused() {
    for first in [
        "%abc-2.2",
        "%abc-2.10",
        "%abc-3.0",
        "%abc-",
        "%abc-2",
        "%abcd",
        "%abc 2.1",
    ] {
        let errors = parse(&format!("{first}\n{TUNE}")).expect_err(first);
        assert_eq!(errors.errors.len(), 1, "{first}");
        let e = &errors.errors[0];
        assert_eq!((e.line, e.column, e.section), (1, 1, "2.1"), "{first}");
    }
}

#[test]
fn a_file_without_a_version_line_starts_at_its_first_line() {
    // The file header is the block at the top (§2.2.2), and a tune may follow it.
    let parsed = ok("M:3/4\nL:1/4\n\nX:1\nT:t\nK:C\nC D E|\n");
    assert_eq!(parsed.file.header.len(), 2);
    assert!(parsed.warnings.is_empty());
    let t = timeline("M:3/4\nL:1/4\n\nX:1\nT:t\nK:C\nC D E|\n").unwrap();
    assert_eq!(t.length.to_string(), "3/4");
    // Prose at the top is free text, and a tunebook's tunes follow.
    let parsed = ok("My tunes\n\nX:1\nT:a\nK:C\nC\n\nX:2\nT:b\nK:G\nG\n");
    assert_eq!(tune_readings(&parsed), [Reading::Loose, Reading::Loose]);
    assert!(matches!(parsed.file.sections[0], Section::FreeText { .. }));
}

#[test]
fn a_version_field_sets_the_reading_for_its_tune_or_the_tunes_after_it() {
    use Reading::{Loose, Strict};
    // In a tune header: that tune only.
    let parsed = ok("%abc-2.1\nX:1\nT:a\nI:abc-version 2.0\nK:C\nC\n\nX:2\nT:b\nK:C\nC\n");
    assert_eq!(tune_readings(&parsed), [Loose, Strict]);
    let parsed = ok("X:1\nT:a\nI:abc-version 2.1\nK:C\nC\n\nX:2\nT:b\nK:C\nC\n");
    assert_eq!(tune_readings(&parsed), [Strict, Loose]);
    // In the file header: every tune.
    let parsed = ok("%abc-2.1\nI:abc-version 2.0\n\nX:1\nT:a\nK:C\nC\n\nX:2\nT:b\nK:C\nC\n");
    assert_eq!(parsed.file.reading, Strict);
    assert_eq!(tune_readings(&parsed), [Loose, Loose]);
    // In the body, only a version that keeps the reading.
    ok("%abc-2.1\nX:1\nT:t\nK:C\nC|\nI:abc-version 2.1\nD|\n");
    ok("X:1\nT:t\nK:C\nC|\n[I:abc-version 2.0] D|\n");
    let errors = parse("X:1\nT:t\nK:C\nC|\n[I:abc-version 2.1] D|\n").unwrap_err();
    assert_eq!(errors.errors[0].section, "3.1.17");
}

#[test]
fn a_version_field_after_2_1_is_refused_as_the_first_line_is() {
    for text in [
        "%abc-2.1\nX:1\nT:t\nI:abc-version 2.2\nK:C\nC\n",
        "X:1\nT:t\nI:abc-version 3.0\nK:C\nC\n",
        "%abc-2.1\nI:abc-version 2.10\n\nX:1\nT:t\nK:C\nC\n",
    ] {
        let errors = parse(text).unwrap_err();
        assert_eq!(errors.errors.len(), 1, "{text:?}");
        assert_eq!(errors.errors[0].section, "3.1.17", "{text:?}");
    }
}

#[test]
fn a_bar_that_does_not_add_up_is_an_error_strictly_and_a_warning_loosely() {
    let body = "M:2/4\nL:1/4\nK:C\nC D|E|F G A|B c|]\n";
    let strict = format!("%abc-2.1\nX:1\nT:t\n{body}");
    let error = timeline(&strict).unwrap_err();
    assert_eq!(
        error,
        "7:5: bar: bar 2, pass 1, voice 1: 1/4 of music in a bar of 1/2 (ABC 2.1 §4.8)"
    );
    let loose = format!("X:1\nT:t\n{body}");
    let t = timeline(&loose).unwrap();
    let warnings: Vec<String> = t.warnings.iter().map(|w| w.to_string()).collect();
    assert_eq!(
        warnings,
        [
            "6:5: bar: bar 2, pass 1, voice 1: 1/4 of music in a bar of 1/2: read loosely, it \
             plays as written (ABC 2.1 §4.8)",
            "6:7: bar: bar 3, pass 1, voice 1: 3/4 of music in a bar of 1/2: read loosely, it \
             plays as written (ABC 2.1 §4.8)",
        ]
    );
    // Each bar starts where the one before ends.
    let starts: Vec<String> = t.bars.iter().map(|b| b.start.to_string()).collect();
    assert_eq!(starts, ["0", "1/2", "3/4", "3/2"]);
    assert_eq!(t.length.to_string(), "2");
}

#[test]
fn a_bar_played_many_times_warns_once() {
    let t = timeline("X:1\nT:t\nM:2/4\nL:1/4\nK:C\n|:C D|E:|\n").unwrap();
    assert_eq!(t.bars.len(), 4);
    assert_eq!(t.warnings.len(), 1, "{:?}", t.warnings);
    let t = timeline("X:1\nT:t\nM:2/4\nL:1/4\nK:C\n|:C- D|E F:|\n").unwrap();
    assert_eq!(t.warnings.len(), 1, "{:?}", t.warnings);
}

#[test]
fn the_warnings_are_bounded() {
    let t = timeline(&format!(
        "X:1\nT:t\nM:2/4\nL:1/4\nK:C\n{}\n",
        "C|".repeat(100)
    ))
    .unwrap();
    assert_eq!(t.warnings.len(), MAX_ERRORS);
    let t = timeline(&format!("X:1\nT:t\nL:1/4\nK:C\n{}\n", "C- D ".repeat(100))).unwrap();
    assert_eq!(t.warnings.len(), MAX_ERRORS);
}

#[test]
fn a_tie_that_cannot_be_joined_is_left_out_loosely() {
    let body = "L:1/4\nK:C\nC- D E-|z\n";
    let strict = format!("%abc-2.1\nX:1\nT:t\n{body}");
    assert_eq!(
        timeline(&strict).unwrap_err(),
        "6:1: tie: bar 1, pass 1: the tie on C4 has no C4 to reach (ABC 2.1 §4.11)"
    );
    let t = timeline(&format!("X:1\nT:t\n{body}")).unwrap();
    let notes: Vec<String> = t.voices[0]
        .items
        .iter()
        .flat_map(|i| {
            i.notes
                .iter()
                .map(move |n| format!("{} {}", i.at, n.length))
        })
        .collect();
    assert_eq!(notes, ["0 1/4", "1/4 1/4", "1/2 1/4"]);
    assert_eq!(t.warnings.len(), 2);
    // A tie that can be joined still is.
    let t = timeline("X:1\nT:t\nL:1/4\nK:C\nC- C D\n").unwrap();
    assert_eq!(t.voices[0].items[0].notes[0].length.to_string(), "1/2");
    assert!(t.warnings.is_empty());
}

#[test]
fn a_bang_is_a_decoration_when_closed_and_a_line_break_otherwise() {
    // §12.2: closed by a second `!` before a space, `|`, `[`, `:`, `]`, or the line's end.
    for (music, breaks) in [
        ("!trill!C", 0),
        ("C!", 1),
        ("C! D", 1),
        ("C!|D", 1),
        ("C![D]", 1),
        ("!trill!C D!E|", 1),
        ("C ! D", 1),
    ] {
        let parsed = ok(&format!("X:1\nT:t\nK:C\n{music}\n"));
        let tree = dump(&parsed.file);
        assert_eq!(tree.matches("break(!)").count(), breaks, "{music}: {tree}");
        assert_eq!(parsed.warnings.len(), breaks, "{music}");
    }
    // `!a b!` is not closed before the space: a line-break, then `a b`, then another.
    let parsed = ok("X:1\nT:t\nK:C\n!a b!\n");
    assert_eq!(dump(&parsed.file).matches("break(!)").count(), 2);
    // Strictly, an unclosed `!` is an error.
    let errors = parse("%abc-2.1\nX:1\nT:t\nK:C\nC!\n").unwrap_err();
    assert_eq!(errors.errors[0].section, "4.14");
    // Under `I:decoration +` a `!` is no decoration, loosely too.
    let errors = parse("X:1\nT:t\nI:decoration +\nK:C\n!trill!C\n").unwrap_err();
    assert_eq!(errors.errors[0].section, "12.1.2");
}

#[test]
fn plus_around_a_decorations_name_is_that_decoration_loosely() {
    let parsed = ok("X:1\nT:t\nK:C\n+trill+C +f+D +upbow+E|\n");
    assert!(dump(&parsed.file).contains("dec(trill) C _ dec(f) D _ dec(upbow) E"));
    assert_eq!(parsed.warnings.len(), 3);
    // Anything else between `+` signs, an old chord above all, is still an error (§12.1.3).
    for music in ["+CEG+", "+nonsense+C", "+trill C", "++C"] {
        let errors = parse(&format!("X:1\nT:t\nK:C\n{music}\n")).unwrap_err();
        assert_eq!(errors.errors[0].section, "10.2.2", "{music}");
    }
    // Strictly, `+trill+` is an error.
    let errors = parse("%abc-2.1\nX:1\nT:t\nK:C\n+trill+C\n").unwrap_err();
    assert_eq!(errors.errors[0].section, "10.2.2");
}

#[test]
fn the_title_may_stand_later_loosely() {
    let parsed = ok("X:1\nR:reel\nT:t\nK:C\nC\n");
    assert_eq!(parsed.warnings.len(), 1);
    assert_eq!(parsed.warnings[0].section, "3.1.2");
    let errors = parse("%abc-2.1\nX:1\nR:reel\nT:t\nK:C\nC\n").unwrap_err();
    assert_eq!(errors.errors[0].section, "3.1.2");
    // The one diagnostic type: a warning and an error of the score, read through the API.
    let (w, e) = (&parsed.warnings[0], errors.first());
    assert_eq!(
        (w.severity(), e.severity()),
        (Severity::Warning, Severity::Error)
    );
    assert_eq!((w.origin(), e.origin()), (Origin::Score, Origin::Score));
    assert_eq!(
        (w.section(), w.construct()),
        (Some("3.1.2"), Some(w.construct))
    );
    assert_eq!(
        (e.line(), e.column(), e.in_macro()),
        (e.line, e.column, None)
    );
    assert!(errors.warnings().is_empty() && !errors.truncated());
}

#[test]
fn what_is_refused_strictly_for_its_sound_is_refused_loosely_too() {
    for music in ["C !D.C.!|", "|: C |: D :| :|", "C>D2|"] {
        let text = format!("X:1\nT:t\nL:1/4\nK:C\n{music}\n");
        let refused = parse(&text).map(|p| expand(&text, &p.file, None, &Limits::DEFAULT));
        assert!(!matches!(refused, Ok(Ok(_))), "{music}");
    }
}

#[test]
fn a_loose_file_prints_as_a_loose_file() {
    let text = "X:1\nT:t\nL:1/4\nK:C\n+trill+C D!\nE-|F G A|]\n";
    let parsed = ok(text);
    let printed = print(&parsed.file);
    assert!(printed.starts_with("%abc\n"), "{printed}");
    let again = ok(&printed);
    assert_eq!(dump(&again.file), dump(&parsed.file));
    assert_eq!(print(&again.file), printed);
    assert_eq!(again.warnings.len(), parsed.warnings.len() - 1, "{printed}");
}
