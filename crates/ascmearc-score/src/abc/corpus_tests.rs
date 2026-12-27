//! The conformance corpus (design §15.2), read from `corpus/`.
//!
//! `standard/<section>-<rule>.abc` is the standard's own example of a rule (or a minimal one
//! of ours where it gives none), with the sentence it tests in a comment. Beside it, `.ast`
//! is the tree it must parse to, **written by hand** in the dump's notation
//! (`docs/dev/music.md`); it must parse without a warning. `deprecated/` holds one case for
//! each deprecated form (design §4.1), with its tree and, in `.warn`, the warnings it must
//! give. `loose/` holds files read loosely (§2.1, §12.2: no version line, or an old one, or a
//! tune that names one), with their trees and, in `.warn` where there are any, the parser's
//! warnings and then the expander's. `refused/` holds files that must not parse, each with
//! the errors it must give in `.err`. Warnings and errors are compared whole: text, line, and
//! column.
//!
//! The expander's stage adds each case's notes (`.expect`, `expand/corpus_tests.rs`) beside
//! these files, and abcjs's (`.abcjs.json`); a refused case may be refused by either stage.

use alloc::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::ast::{AbcFile, FieldValue, HeaderLine, Reading, Section};
use super::{dump, parse, print};
use crate::expand::{Limits, expand};

pub(crate) fn corpus(folder: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join(folder)
}

/// A case's companion file: `4.13-tuplets.abc` to `4.13-tuplets.ast`. (The names have dots,
/// so this is not `Path::with_extension`.)
pub(crate) fn beside(case: &Path, extension: &str) -> PathBuf {
    let path = case.to_string_lossy();
    let stem = path.strip_suffix(".abc").expect("a case is an .abc file");
    PathBuf::from(format!("{stem}.{extension}"))
}

/// The cases of a folder, sorted: its `.abc` files. Fails on a file that belongs to no
/// case.
pub(crate) fn cases(folder: &str, companions: &[&str]) -> Vec<PathBuf> {
    let dir = corpus(folder);
    let mut stems = BTreeSet::new();
    let mut others = Vec::new();
    for entry in fs::read_dir(&dir).expect("the corpus folder is readable") {
        let path = entry.expect("its entries too").path();
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if extension == "abc" {
            stems.insert(path);
        } else {
            others.push(path);
        }
    }
    for other in others {
        let of_a_case = companions
            .iter()
            .any(|c| stems.iter().any(|case| beside(case, c) == other));
        assert!(of_a_case, "{} belongs to no case", other.display());
    }
    stems.into_iter().collect()
}

pub(crate) fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub(crate) fn lines(diagnostics: &[crate::Diagnostic]) -> String {
    diagnostics.iter().map(|d| format!("{d}\n")).collect()
}

/// Whether a tune or the file header defines a macro: the printer writes such a file's
/// music expanded, so it does not read back the same (`print.rs`).
fn has_macros(file: &AbcFile) -> bool {
    let is_macro = |line: &HeaderLine| matches!(line, HeaderLine::Field(f) if matches!(f.value, FieldValue::Macro(_)));
    file.header.iter().any(is_macro)
        || file.sections.iter().any(|section| match section {
            Section::Tune(tune) => tune.header.iter().any(is_macro),
            Section::Defaults { lines, .. } => lines.iter().any(is_macro),
            Section::FreeText { .. } => false,
        })
}

/// The cases that parse: the standard's, the deprecated forms, and the loose reading's.
pub(crate) fn parsing_cases() -> Vec<PathBuf> {
    let mut all = cases("standard", &["ast", "expect", "abcjs.json"]);
    for folder in ["deprecated", "loose"] {
        all.extend(cases(folder, &["ast", "warn", "expect", "abcjs.json"]));
    }
    all
}

/// Which corpus folder a case is in.
fn folder(case: &Path) -> String {
    case.parent()
        .and_then(|dir| dir.file_name())
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_default()
}

#[test]
fn every_case_parses_to_its_hand_written_tree_with_its_warnings() {
    let cases = parsing_cases();
    assert!(
        cases.len() >= 50,
        "the corpus was found: {} cases",
        cases.len()
    );
    let mut failures = Vec::new();
    for case in &cases {
        let name = case
            .file_name()
            .expect("a file")
            .to_string_lossy()
            .to_string();
        let parsed = match parse(&read(case)) {
            Ok(parsed) => parsed,
            Err(errors) => {
                failures.push(format!("{name}: refused\n{errors}"));
                continue;
            }
        };
        let expected = read(&beside(case, "ast"));
        let got = dump(&parsed.file);
        if got != expected {
            failures.push(format!(
                "{name}: the tree differs\n--- expected\n{expected}--- got\n{got}"
            ));
        }
        // A standard case gives no warning; a deprecated one gives the ones in its file, and
        // a loose one those in its file if it has one, the expander's after the parser's.
        let warn = beside(case, "warn");
        let mut got = lines(&parsed.warnings);
        let expected = match folder(case).as_str() {
            "deprecated" => {
                let expected = read(&warn);
                assert!(!expected.is_empty(), "{name}: a deprecated case warns");
                expected
            }
            "loose" => {
                let loose_tune = parsed
                    .file
                    .sections
                    .iter()
                    .any(|s| matches!(s, Section::Tune(t) if t.reading == Reading::Loose));
                assert!(loose_tune, "{name}: a loose case has a tune read loosely");
                let text = read(case);
                if let Ok(t) = expand(&text, &parsed.file, None, &Limits::DEFAULT) {
                    got.push_str(&lines(&t.warnings));
                }
                if warn.exists() {
                    read(&warn)
                } else {
                    String::new()
                }
            }
            _ => String::new(),
        };
        if got != expected {
            failures.push(format!(
                "{name}: the warnings differ\n--- expected\n{expected}--- got\n{got}"
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn every_refused_case_gives_its_errors() {
    let cases = cases("refused", &["err"]);
    assert!(
        cases.len() >= 15,
        "the corpus was found: {} cases",
        cases.len()
    );
    let mut failures = Vec::new();
    for case in &cases {
        let name = case
            .file_name()
            .expect("a file")
            .to_string_lossy()
            .to_string();
        let expected = read(&beside(case, "err"));
        let text = read(case);
        // The refusals that need the notes are the expander's (design §15.2).
        let refused =
            parse(&text).map(|parsed| expand(&text, &parsed.file, None, &Limits::DEFAULT));
        match refused {
            Ok(Ok(_)) => failures.push(format!("{name}: parsed and expanded, and must not")),
            Ok(Err(error)) => {
                let got = lines(&error.errors);
                if got != expected {
                    failures.push(format!(
                        "{name}: the errors differ\n--- expected\n{expected}--- got\n{got}"
                    ));
                }
            }
            Err(errors) => {
                let got = lines(&errors.errors);
                if got != expected {
                    failures.push(format!(
                        "{name}: the errors differ\n--- expected\n{expected}--- got\n{got}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// The printer round trip: a parsed case, printed and parsed again, is the
/// same tree, and prints the same.
#[test]
fn every_parsing_case_survives_the_printer() {
    for case in &parsing_cases() {
        let name = case
            .file_name()
            .expect("a file")
            .to_string_lossy()
            .to_string();
        let Ok(parsed) = parse(&read(case)) else {
            continue;
        };
        if has_macros(&parsed.file) {
            continue;
        }
        let printed = print(&parsed.file);
        let again = parse(&printed).unwrap_or_else(|e| panic!("{name}: printed\n{printed}\n{e}"));
        assert_eq!(
            dump(&again.file),
            dump(&parsed.file),
            "{name}: printed\n{printed}"
        );
        assert_eq!(print(&again.file), printed, "{name}");
    }
}

/// A `!` read loosely as a line-break is not closed by the decoration printed after it (found by
/// the fuzzer, #4406).
#[test]
fn a_lone_bang_before_a_plus_decoration_survives_the_printer() {
    let parsed = parse("X:\nI:abc-vers\nK:C\nABC|!DE+trill+G|").expect("it parses");
    let printed = print(&parsed.file);
    let again = parse(&printed).unwrap_or_else(|e| panic!("printed\n{printed}\n{e}"));
    assert_eq!(dump(&again.file), dump(&parsed.file), "printed\n{printed}");
}
