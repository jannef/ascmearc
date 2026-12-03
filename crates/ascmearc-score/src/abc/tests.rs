//! What the corpus does not hold: places, line ends, recovery, and the limits.

use super::ast::{BodyLine, Element, Section, Span};
use super::{MAX_ERRORS, Parsed, dump, parse, parse_bytes, print};
use crate::diagnostic::Diagnostics;

const HEAD: &str = "%abc-2.1\nX:1\nT:t\nK:C\n";

fn ok(text: &str) -> Parsed {
    parse(text).unwrap_or_else(|e| panic!("refused:\n{e}"))
}

fn refused(text: &str) -> Diagnostics {
    match parse(text) {
        Ok(parsed) => panic!("parsed:\n{}", dump(&parsed.file)),
        Err(errors) => errors,
    }
}

/// The elements of the first line of music of the first tune.
fn first_line(parsed: &Parsed) -> &[Element] {
    for section in &parsed.file.sections {
        if let Section::Tune(tune) = section {
            for line in &tune.body {
                if let BodyLine::Music(music) = line {
                    return &music.elements;
                }
            }
        }
    }
    panic!("no line of music");
}

fn span_of(element: &Element) -> Span {
    match element {
        Element::Note(n) => n.span,
        Element::Rest(r) => r.span,
        Element::BarRest(r) => r.span,
        Element::Chord(c) => c.span,
        Element::Bar(b) => b.span,
        Element::Ending(e) => e.span,
        Element::Tuplet(t) => t.span,
        Element::Grace(g) => g.span,
        Element::Decoration(d) => d.span,
        Element::Text(t) => t.span,
        Element::BrokenRhythm(b) => b.span,
        Element::InlineField(f) => f.span,
        Element::SlurStart { span, .. }
        | Element::SlurEnd { span, .. }
        | Element::Overlay { span, .. }
        | Element::Space { span }
        | Element::BeamJoin { span }
        | Element::Spacer { span }
        | Element::LineBreak { span, .. }
        | Element::Reserved { span, .. } => *span,
    }
}

#[test]
fn every_element_has_the_span_of_its_text() {
    let body = "\"Am\"!f!^c'3/2-|[1 (3{/g}[CE]2>z .(y) [K:G]Z2 &$#`::";
    let text = format!("{HEAD}{body}\n");
    let parsed = ok(&text);
    let written: Vec<&str> = first_line(&parsed)
        .iter()
        .map(|e| {
            let span = span_of(e);
            &text[span.start as usize..span.end as usize]
        })
        .collect();
    // Typed by hand: the pieces of `body`, in order.
    let expected = [
        "\"Am\"", "!f!", "^c'3/2-", "|", "[1", " ", "(3", "{/g}", "[CE]2", ">", "z", " ", ".(",
        "y", ")", " ", "[K:G]", "Z2", " ", "&", "$", "#", "`", "::",
    ];
    assert_eq!(written, expected);
    assert_eq!(written.concat(), body);
}

#[test]
fn a_column_counts_characters_and_a_span_counts_bytes() {
    // "é" is two bytes and one column; the stray `]` is the 11th character of line 5.
    let errors = refused(&format!("{HEAD}\"é\"C \"ü\"D ]\n"));
    let error = &errors.errors[0];
    assert_eq!((error.line, error.column), (5, 11));
    assert_eq!(error.span.start as usize, HEAD.len() + 12);
    assert_eq!(
        error.to_string(),
        "5:11: chord: `]` closes nothing (ABC 2.1 §4.17)"
    );
}

#[test]
fn the_three_line_ends_are_one() {
    // §8: a line may end in LF, CR LF, or CR alone, and each must be read as a line end.
    let unix = "%abc-2.1\nX:1\nT:t\nK:C\nCD|\nEF|\n\nX:2\nT:u\nK:G\nG|\n";
    let expected = dump(&ok(unix).file);
    assert_eq!(dump(&ok(&unix.replace('\n', "\r\n")).file), expected);
    assert_eq!(dump(&ok(&unix.replace('\n', "\r")).file), expected);
    // And an error on line 5 is on line 5 whatever ends the lines.
    for end in ["\n", "\r\n", "\r"] {
        let text = format!("{HEAD}C ]\n").replace('\n', end);
        let errors = refused(&text);
        assert_eq!((errors.errors[0].line, errors.errors[0].column), (5, 3));
    }
}

#[test]
fn a_byte_order_mark_is_ignored() {
    // §2.1: a byte order mark at the start is ignored.
    let text = format!("\u{feff}{HEAD}C\n");
    assert_eq!(dump(&ok(&text).file), dump(&ok(&format!("{HEAD}C\n")).file));
    let errors = refused("\u{feff}%abc-2.1\nX:1\nT:t\nK:C\n]\n");
    assert_eq!((errors.errors[0].line, errors.errors[0].column), (5, 1));
    let errors = refused("\u{feff}X:1\n");
    assert_eq!((errors.errors[0].line, errors.errors[0].column), (1, 1));
}

#[test]
fn the_first_line_decides() {
    // A later version than 2.1 is refused at the first line; anything else is read, strictly
    // or loosely (`loose_tests.rs`).
    for text in ["%abc-2.2\n", "%abc-2.10\n", "%abc-2.2\nX:1\nT:t\nK:C\n"] {
        let errors = refused(text);
        assert_eq!(errors.errors.len(), 1, "{text:?}");
        assert_eq!(errors.errors[0].section, "2.1");
        assert_eq!((errors.errors[0].line, errors.errors[0].column), (1, 1));
    }
    for text in [
        "",
        "\n",
        "%abc\n",
        " %abc-2.1\n",
        "%abc-2.1",
        "%abc-2.1  \n",
    ] {
        assert!(ok(text).file.sections.is_empty(), "{text:?}");
    }
}

#[test]
fn the_parser_goes_on_from_the_next_bar_line() {
    // Three faults in three bars, and the bars between are read.
    let errors = refused(&format!("{HEAD}C ] D|E|F0|G|(1A|B|\n"));
    let places: Vec<(u32, u32, &str)> = errors
        .errors
        .iter()
        .map(|e| (e.line, e.column, e.construct))
        .collect();
    assert_eq!(
        places,
        [(5, 3, "chord"), (5, 10, "note length"), (5, 14, "tuplet")]
    );
    assert!(!errors.truncated);
}

#[test]
fn errors_stop_at_the_limit_and_say_so() {
    let errors = refused(&format!("{HEAD}{}\n", "]C|C".repeat(50)));
    assert_eq!(errors.errors.len(), MAX_ERRORS);
    assert!(errors.truncated);
    assert!(
        errors
            .to_string()
            .ends_with("(the parser stopped at 20 errors: there may be more)")
    );
    let errors = refused(&format!("{HEAD}{}\n", "]C|C".repeat(MAX_ERRORS - 1)));
    assert_eq!(errors.errors.len(), MAX_ERRORS - 1);
    assert!(!errors.truncated);
}

#[test]
fn bytes_that_are_not_utf8_are_refused_with_their_place() {
    let mut bytes = HEAD.as_bytes().to_vec();
    bytes.extend_from_slice(b"CD\xffE\n");
    let errors = parse_bytes(&bytes).expect_err("not UTF-8");
    assert_eq!((errors.errors[0].line, errors.errors[0].column), (5, 3));
    assert_eq!(errors.errors[0].span.start as usize, HEAD.len() + 2);
    assert!(parse_bytes(HEAD.as_bytes()).is_ok());
}

#[test]
fn a_comment_ends_no_tune_and_an_escaped_percent_is_text() {
    // §2.2.5: a line that holds only a comment, white-space before it or not, counts as no
    // line at all.
    let parsed = ok("%abc-2.1\nX:1\nT:50\\% off\nK:C\nC|\n   % a comment\nD|\n");
    assert_eq!(
        dump(&parsed.file),
        "tune\n  X: 1\n  T: \"50\\% off\"\n  K: C\nbody\n  music: C bar(|)\n  music: D bar(|)\n"
    );
    // A line of white-space is an empty line (§2.2.4) and does end it.
    let parsed = ok("%abc-2.1\nX:1\nT:t\nK:C\nC|\n \t\nD|\n");
    assert_eq!(parsed.file.sections.len(), 2);
}

#[test]
fn deep_nesting_is_refused_not_followed() {
    let deep = format!(
        "%abc-2.1\nX:1\nT:t\nP:{}A{}\nK:C\n",
        "(".repeat(5000),
        ")".repeat(5000)
    );
    let errors = refused(&deep);
    assert_eq!(errors.errors[0].construct, "P: field");
    // And what nests nowhere is only long: a line of 100 000 slur marks parses.
    let long = format!("{HEAD}{}\n", "(".repeat(100_000));
    assert_eq!(first_line(&ok(&long)).len(), 100_000);
}

#[test]
fn numbers_that_do_not_fit_are_errors_at_their_note() {
    let errors = refused(&format!("{HEAD}C99999999999|\n"));
    assert_eq!(
        errors.errors[0].to_string(),
        "5:2: note length: the number is too large (ABC 2.1 §4.3)"
    );
    let errors = refused("%abc-2.1\nX:99999999999\nT:t\nK:C\n");
    assert_eq!(errors.errors[0].construct, "X: field");
    assert!(ok(&format!("{HEAD}C4294967295|\n")).warnings.is_empty());
}

#[test]
fn a_macro_expansion_is_bounded() {
    let text = format!(
        "%abc-2.1\nX:1\nT:t\nm: T = {}\nK:C\n{}\n",
        "C".repeat(200),
        "T".repeat(2000)
    );
    let errors = refused(&text);
    assert_eq!(
        (errors.errors[0].line, errors.errors[0].construct),
        (6, "macro")
    );
}

#[test]
fn the_file_headers_definitions_reach_every_tune_and_a_tunes_do_not_leave_it() {
    // §2.2.2: at a tune's end the file header's defaults apply again; §4.16: what a tune
    // header defines holds for that tune alone.
    let text = "%abc-2.1\nU: W = !tenuto!\n\nX:1\nT:t\nU: W = !trill!\nU: J = !wedge!\nK:C\nWC JC\n\n\
                X:2\nT:u\nK:C\nWC\n";
    let dumped = dump(&ok(text).file);
    assert!(
        dumped.contains("music: dec(trill)@W C _ dec(wedge)@J C\n"),
        "{dumped}"
    );
    assert!(dumped.contains("music: dec(tenuto)@W C\n"), "{dumped}");
    let errors = refused(&text.replace("WC\n", "JC\n"));
    assert_eq!(
        (errors.errors[0].line, errors.errors[0].construct),
        (14, "redefinable symbol")
    );
}

#[test]
fn free_text_is_kept_and_printed_back() {
    let text = "%abc-2.1\n\nA tunebook.\n%%center Typeset\nMore prose.\n\nX:1\nT:t\nK:C\nC\n";
    let parsed = ok(text);
    assert_eq!(print(&parsed.file), text);
}

#[test]
fn display_names_the_line_the_column_the_construct_and_the_section() {
    let errors = refused(&format!("{HEAD}C|\n[C E]|\n"));
    assert_eq!(
        errors.to_string(),
        "6:3: chord: no spaces within a chord: `[CEG]` (ABC 2.1 §4.17)"
    );
}

#[test]
fn what_the_long_property_runs_found_stays_fixed() {
    // A place after the file's last line end is on the next line.
    let errors = parse_bytes(b"%abc-2.1\n\xff").expect_err("not UTF-8");
    assert_eq!((errors.errors[0].line, errors.errors[0].column), (2, 1));
    // A line of music that reads as a field once its indent is gone is printed indented.
    let parsed = ok(&format!("{HEAD} H:|1\n"));
    assert_eq!(
        print(&parsed.file),
        format!("%abc-2.1\n\n{} H:|1\n", &HEAD[9..])
    );
    // A tuplet before a bar line that starts with a colon keeps its own colons.
    for body in ["(3:2:::2", "(3::::|", "(3:2:4:|"] {
        let parsed = ok(&format!("{HEAD}{body}\n"));
        let printed = print(&parsed.file);
        assert_eq!(dump(&ok(&printed).file), dump(&parsed.file), "{printed}");
    }
    // A `+:` line that adds nothing leaves no space behind.
    let parsed = ok("%abc-2.1\nX:1\nT:t\n+:\nK:C\nw:a\\\n+:\n");
    assert!(dump(&parsed.file).contains("T: \"t\"\n"));
    assert_eq!(dump(&ok(&print(&parsed.file)).file), dump(&parsed.file));
}

#[test]
fn an_error_points_at_its_own_character() {
    // `w:`: the hyphen after an underscore is column 6, also at the end of the line.
    for lyrics in ["a_-b", "a_-"] {
        let errors = refused(&format!("{HEAD}C D|\nw: {lyrics}\n"));
        assert_eq!(
            (errors.errors[0].line, errors.errors[0].column),
            (6, 6),
            "{lyrics}"
        );
    }
    // `U:`: the `t` that starts no decoration is column 8.
    let errors = refused("%abc-2.1\nX:1\nT:t\nU: T = trill\nK:C\n");
    assert_eq!((errors.errors[0].line, errors.errors[0].column), (4, 8));
    // `P:`: the `)` of an empty group is column 5, whatever follows it.
    for parts in ["A()2B", "A()"] {
        let errors = refused(&format!("%abc-2.1\nX:1\nT:t\nP:{parts}\nK:C\n"));
        assert_eq!(
            (errors.errors[0].line, errors.errors[0].column),
            (4, 5),
            "{parts}"
        );
    }
}
