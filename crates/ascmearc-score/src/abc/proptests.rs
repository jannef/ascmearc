//! The parser's properties (design §15.5), for every input and not the ones we thought of:
//! it returns (no panic, no hang), every diagnostic has a place inside the input and the
//! line and column of that place, and what it accepts survives the printer.

use std::fs;

use proptest::prelude::*;

use super::ast::{AbcFile, BodyLine, Element, Section, Span};
use super::corpus_tests::{cases, parsing_cases};
use super::generate;
use super::{MAX_ERRORS, Parsed, dump, parse, parse_bytes, print};
use crate::diagnostic::{Diagnostic, Diagnostics};

/// Line and column of a byte offset, counted the slow and obvious way: the second opinion on
/// the parser's own arithmetic.
fn line_column(text: &str, offset: usize) -> (u32, u32) {
    let (mut line, mut column) = (1, 1);
    let mut chars = text[..offset].chars().peekable();
    let mut first = true;
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                line += 1;
                column = 1;
            }
            '\n' => {
                line += 1;
                column = 1;
            }
            // §2.1: the byte order mark is no column.
            '\u{feff}' if first => {}
            _ => column += 1,
        }
        first = false;
    }
    (line, column)
}

/// What must hold of any diagnostic about `text` (`bytes` when it is not UTF-8).
fn check_diagnostic(bytes: &[u8], d: &Diagnostic) -> Result<(), TestCaseError> {
    let (start, end) = (d.span.start as usize, d.span.end as usize);
    prop_assert!(
        start <= end && end <= bytes.len(),
        "span {start}..{end} of {}",
        bytes.len()
    );
    prop_assert!(!d.message.is_empty() && !d.construct.is_empty() && !d.section.is_empty());
    prop_assert!(
        d.section.chars().all(|c| c.is_ascii_digit() || c == '.'),
        "§{}",
        d.section
    );
    // The place is on a character, in the valid text before any bad byte.
    let valid = match core::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(e) => core::str::from_utf8(&bytes[..e.valid_up_to()]).expect("valid up to there"),
    };
    prop_assert!(start <= valid.len() && valid.is_char_boundary(start));
    prop_assert!(end > valid.len() || valid.is_char_boundary(end));
    // A carriage return before its line feed is between two lines; nothing points there.
    let (line, column) = line_column(valid, start);
    prop_assert_eq!(
        (d.line, d.column),
        (line, column),
        "at byte {}: {}",
        start,
        d
    );
    Ok(())
}

fn check_result(bytes: &[u8], result: &Result<Parsed, Diagnostics>) -> Result<(), TestCaseError> {
    match result {
        Ok(parsed) => {
            prop_assert!(parsed.warnings.len() <= MAX_ERRORS);
            for warning in &parsed.warnings {
                check_diagnostic(bytes, warning)?;
            }
        }
        Err(errors) => {
            prop_assert!(!errors.errors.is_empty() && errors.errors.len() <= MAX_ERRORS);
            prop_assert_eq!(errors.truncated, errors.errors.len() == MAX_ERRORS);
            for d in errors.errors.iter().chain(&errors.warnings) {
                check_diagnostic(bytes, d)?;
            }
        }
    }
    Ok(())
}

fn uses_macros(file: &AbcFile) -> bool {
    // A definition's dump is `m: "target" = ...`, on a line of its own or inline.
    dump(file).contains("m: \"")
}

/// The printer round trip: printed and parsed again, the tree is the same and prints the
/// same. (A file with macros prints its music expanded: `print.rs`.)
fn check_round_trip(parsed: &Parsed) -> Result<(), TestCaseError> {
    if uses_macros(&parsed.file) {
        return Ok(());
    }
    let printed = print(&parsed.file);
    let again = match parse(&printed) {
        Ok(again) => again,
        Err(errors) => {
            return Err(TestCaseError::fail(format!(
                "printed:\n{printed}\n{errors}"
            )));
        }
    };
    prop_assert_eq!(
        dump(&again.file),
        dump(&parsed.file),
        "printed:\n{}",
        printed
    );
    prop_assert_eq!(print(&again.file), printed);
    Ok(())
}

fn element_span(element: &Element) -> Span {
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

/// With no macro in play, the elements of a line of music tile it: each span is inside its
/// line, on characters, after the one before, and with nothing but dropped white-space
/// between.
fn check_spans(text: &str, file: &AbcFile) -> Result<(), TestCaseError> {
    for section in &file.sections {
        let Section::Tune(tune) = section else {
            continue;
        };
        prop_assert!(tune.span.start <= tune.span.end && tune.span.end as usize <= text.len());
        for line in &tune.body {
            let BodyLine::Music(music) = line else {
                continue;
            };
            let mut at = music.span.start;
            for element in &music.elements {
                let span = element_span(element);
                prop_assert!(span.start < span.end, "an element of no width");
                prop_assert!(at <= span.start && span.end <= music.span.end);
                let (start, end) = (span.start as usize, span.end as usize);
                prop_assert!(text.is_char_boundary(start) && text.is_char_boundary(end));
                prop_assert!(
                    text[at as usize..start]
                        .chars()
                        .all(|c| c == ' ' || c == '\t')
                );
                at = span.end;
            }
        }
    }
    Ok(())
}

/// Characters that make ABC-shaped noise: the ones the grammar gives a meaning, a few it
/// does not, and some that are not ASCII.
const ALPHABET: &[char] = &[
    'A', 'B', 'C', 'G', 'a', 'c', 'g', 'z', 'x', 'y', 'Z', 'X', 'H', 'T', 'J', 'n', 'm', 'w', 's',
    'K', 'M', 'L', 'Q', 'P', 'V', 'U', 'I', 'W', '0', '1', '2', '3', '8', '9', '/', '^', '_', '=',
    ',', '\'', '-', '(', ')', '[', ']', '{', '}', '|', ':', '.', '!', '+', '"', '>', '<', '&', '$',
    '#', '*', ';', '?', '@', '~', '`', '\\', '%', ' ', ' ', '\t', '\n', '\n', '\n', '\r', 'é',
    '\u{266f}', '\u{0}', '\u{feff}',
];

fn noise(max: usize) -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(ALPHABET), 0..max)
        .prop_map(|chars| chars.into_iter().collect())
}

/// One change to some bytes: cut, repeat, or overwrite a stretch.
fn mutate(bytes: &mut Vec<u8>, (kind, at, len, with): (u8, usize, usize, Vec<u8>)) {
    if bytes.is_empty() {
        return;
    }
    let at = at % bytes.len();
    let end = (at + len % 9).min(bytes.len());
    match kind % 3 {
        0 => {
            bytes.drain(at..end);
        }
        1 => {
            let stretch = bytes[at..end].to_vec();
            bytes.splice(at..at, stretch);
        }
        _ => {
            bytes.splice(at..end, with);
        }
    }
}

proptest! {
    #[test]
    fn any_bytes_return_with_placed_errors(bytes in prop::collection::vec(any::<u8>(), 0..600)) {
        check_result(&bytes, &parse_bytes(&bytes))?;
        // And behind a good tune header, read strictly and loosely (§2.1), so that more than
        // the first check is reached.
        for head in [&b"%abc-2.1\nX:1\nT:t\nK:C\n"[..], b"X:1\nT:t\nK:C\n"] {
            let mut file = head.to_vec();
            file.extend_from_slice(&bytes);
            check_result(&file, &parse_bytes(&file))?;
        }
    }

    #[test]
    fn abc_shaped_noise_returns_and_what_parses_survives_the_printer(
        header in noise(40),
        body in noise(300),
    ) {
        for text in [
            format!("%abc-2.1\nX:1\nT:t\nK:C\n{body}"),
            format!("%abc-2.1\nX:1\nT:t\n{header}\nK:C\n{body}"),
            format!("%abc-2.1\n{header}\n\n{body}"),
            format!("%abc-2.1\nX:1\nT:t\nI:decoration +\nK:C\n{body}"),
            format!("%abc-2.1\nX:1\nT:t\nI:linebreak !\nm:~n2 = n{{o}}n\nm:T = \"x\nK:C\n{body}"),
            // Read loosely (§2.1, §12.2).
            format!("X:1\nT:t\nK:C\n{body}"),
            format!("%abc\n{header}\n\n{body}"),
        ] {
            let result = parse(&text);
            check_result(text.as_bytes(), &result)?;
            if let Ok(parsed) = &result {
                check_round_trip(parsed)?;
                if !uses_macros(&parsed.file) {
                    check_spans(&text, &parsed.file)?;
                }
            }
        }
    }

    #[test]
    fn a_mutated_corpus_file_returns_with_placed_errors(
        case in 0usize..1000,
        mutations in prop::collection::vec(
            (any::<u8>(), any::<usize>(), any::<usize>(), prop::collection::vec(any::<u8>(), 0..4)),
            1..5,
        ),
    ) {
        let mut files = parsing_cases();
        files.extend(cases("refused", &["err"]));
        let mut bytes = fs::read(&files[case % files.len()]).expect("a corpus file");
        for mutation in mutations {
            mutate(&mut bytes, mutation);
        }
        let result = parse_bytes(&bytes);
        check_result(&bytes, &result)?;
        if let Ok(parsed) = &result {
            check_round_trip(parsed)?;
        }
    }

    #[test]
    fn generated_abc_parses_and_survives_the_printer(text in generate::file()) {
        let result = parse(&text);
        check_result(text.as_bytes(), &result)?;
        let parsed = match result {
            Ok(parsed) => parsed,
            Err(errors) => return Err(TestCaseError::fail(format!("refused:\n{text}\n{errors}"))),
        };
        check_spans(&text, &parsed.file)?;
        check_round_trip(&parsed)?;
    }

    #[test]
    fn a_generated_line_of_music_parses_alone(line in generate::music_line()) {
        let text = format!("%abc-2.1\nX:1\nT:t\nK:C\n{line}\n");
        match parse(&text) {
            Ok(parsed) => {
                prop_assert!(parsed.warnings.is_empty());
                check_spans(&text, &parsed.file)?;
                check_round_trip(&parsed)?;
            }
            Err(errors) => return Err(TestCaseError::fail(format!("refused:\n{line}\n{errors}"))),
        }
    }
}

/// Bounded work (design §15.5): inputs built to be slow if anything rescans. Each is about
/// a quarter of a megabyte and is read in one pass; a quadratic step anywhere would not finish.
#[test]
fn adversarial_megabytes_are_read_in_one_pass() {
    let n = 1 << 18;
    let head = "%abc-2.1\nX:1\nT:t\nK:C\n";
    let macros: String = (0..256).map(|i| format!("m:~n{i} = n\n")).collect();
    let inputs = [
        format!("{head}{}", "(".repeat(n)),
        format!("{head}{}", "\"".repeat(n)),
        format!("{head}{}", "!".repeat(n)),
        format!("{head}{}", "[A:".repeat(n / 3)),
        format!("{head}{}", "{".repeat(n)),
        format!("{head}{}", "|:".repeat(n / 2)),
        format!("{head}{}", "C,'".repeat(n / 3)),
        format!("{head}{}", "X:1\n".repeat(n / 4)),
        format!("{head}{}", "+:x\n".repeat(n / 4)),
        format!("{head}{}", "w:a\n%%x\n".repeat(n / 8)),
        format!("%abc-2.1\n{}", "X:1\nT:t\nK:C\n\n".repeat(n / 16)),
        format!("%abc-2.1\n{}", "X:\nT:t\nK:C\n\n".repeat(n / 16)),
        format!(
            "%abc-2.1\nU:W = !trill!\n{macros}\n{}",
            "X:\nT:t\nK:C\nC\n\n".repeat(n / 16)
        ),
        format!("%abc-2.1\nX:1\nT:t\n{}K:C\n", "N:x\n".repeat(n / 4)),
        format!(
            "%abc-2.1\nX:1\nT:t\n{macros}K:C\n{}\n",
            "~C1\"".repeat(1 << 14)
        ),
        format!("%abc-2.1\n{}", "%%begintext\n".repeat(n / 12)),
        format!("%abc-2.1\n{}", "%%begintext\n%%endtext\n".repeat(n / 24)),
        format!("%abc-2.1\nX:1\nT:t\nP:{}\nK:C\n", "(A)".repeat(n / 3)),
        "\r".repeat(n),
    ];
    for input in &inputs {
        let result = parse(input);
        if let Err(errors) = &result {
            assert!(!errors.errors.is_empty() && errors.errors.len() <= MAX_ERRORS);
        }
    }
}
