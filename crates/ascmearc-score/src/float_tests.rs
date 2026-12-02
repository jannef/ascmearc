//! The crate does no floating-point arithmetic (design §14). `clippy::float_arithmetic` is
//! denied for the crate; this test reads the sources for what the lint cannot see: a float
//! type named at all, and a float literal (`0.5`, `1.`, `1e3`, `2_f32`) in the code, which
//! can compare or call a method with no arithmetic. The one function that turns a toml number
//! into fixed point (`Fixed::from_toml`, design §14) is in `fixed.rs`, the one file `ALLOWED`
//! names, with the deserializer that calls it and its tests.

use std::fs;
use std::path::{Path, PathBuf};

/// Files that may name a float type or write a float literal.
const ALLOWED: &[&str] = &["fixed.rs"];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("the source folder is readable") {
        let path = entry.expect("its entries too").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Whether the text has the word (not as part of a longer identifier).
fn names(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + word.len()..].chars().next();
        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
    })
}

/// The source with its comments, strings, and character literals blanked: what is left is
/// code. Section numbers (`§4.13`) and messages (`"ABC 2.1"`) are in those, not in the code.
fn code_of(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let at = |i: usize| chars.get(i).copied();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let before = i.checked_sub(1).and_then(at);
        if c == '/' && at(i + 1) == Some('/') {
            while at(i).is_some_and(|c| c != '\n') {
                i += 1;
            }
        } else if c == '/' && at(i + 1) == Some('*') {
            // Block comments nest.
            let mut depth = 0;
            while i < chars.len() {
                if at(i) == Some('/') && at(i + 1) == Some('*') {
                    depth += 1;
                    i += 2;
                } else if at(i) == Some('*') && at(i + 1) == Some('/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            out.push(' ');
        } else if c == 'r'
            && !before.is_some_and(|b| is_ident(b) && b != 'b')
            && matches!(at(i + 1), Some('"' | '#'))
        {
            // A raw string: `r"..."`, `r#"..."#`, also after `b`.
            let hashes = chars[i + 1..].iter().take_while(|c| **c == '#').count();
            if at(i + 1 + hashes) != Some('"') {
                out.push(c);
                i += 1;
                continue;
            }
            i += hashes + 2;
            while i < chars.len() {
                let closes = chars[i] == '"' && (1..=hashes).all(|k| at(i + k) == Some('#'));
                i += 1;
                if closes {
                    i += hashes;
                    break;
                }
            }
            out.push(' ');
        } else if c == '"' {
            i += 1;
            while let Some(c) = at(i) {
                i += if c == '\\' { 2 } else { 1 };
                if c == '"' {
                    break;
                }
            }
            out.push(' ');
        } else if c == '\'' && (at(i + 1) == Some('\\') || at(i + 2) == Some('\'')) {
            // A character literal (a lifetime has no closing quote).
            i += 2;
            while at(i).is_some_and(|c| c != '\'') {
                i += 1;
            }
            i += 1;
            out.push(' ');
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// The first float literal in the code: `1.5`, `1.`, `1e3`, `2f64`, `2_f32`.
fn float_literal(code: &str) -> Option<String> {
    let chars: Vec<char> = code.chars().collect();
    let at = |i: usize| chars.get(i).copied();
    let mut i = 0;
    while i < chars.len() {
        let before = i.checked_sub(1).and_then(at);
        // A number starts at a digit that is not part of a name or a tuple index (`x.0`).
        if !chars[i].is_ascii_digit() || before.is_some_and(|b| is_ident(b) || b == '.') {
            i += 1;
            continue;
        }
        let start = i;
        if chars[i] == '0' && matches!(at(i + 1), Some('x' | 'o' | 'b')) {
            // Hexadecimal, octal, binary: integers, whatever their digits spell.
            i += 2;
            while at(i).is_some_and(is_ident) {
                i += 1;
            }
            continue;
        }
        while at(i).is_some_and(|c| c.is_ascii_digit() || c == '_') {
            i += 1;
        }
        let digit = |k: usize| at(k).is_some_and(|c| c.is_ascii_digit());
        let suffix: String = chars[i..].iter().take_while(|c| is_ident(**c)).collect();
        let float = match at(i) {
            Some('.') => digit(i + 1) || !at(i + 1).is_some_and(|c| c == '.' || is_ident(c)),
            Some('e' | 'E') => {
                digit(i + 1) || (matches!(at(i + 1), Some('+' | '-')) && digit(i + 2))
            }
            _ => suffix == format!("f{}", 32) || suffix == format!("f{}", 64),
        };
        if float {
            let end = (i + 4).min(chars.len());
            return Some(chars[start..end].iter().collect());
        }
        i += suffix.len().max(1);
    }
    None
}

/// Why a source is refused: a float type named, or a float literal in its code.
fn refusal(text: &str) -> Option<String> {
    // Spelled in two halves, so that this file passes its own test.
    for word in [format!("f{}", 32), format!("f{}", 64)] {
        if names(text, &word) {
            return Some(format!("names {word}"));
        }
    }
    float_literal(&code_of(text)).map(|literal| format!("writes the float literal `{literal}`"))
}

#[test]
fn no_source_does_float_arithmetic_by_another_name() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    assert!(files.len() > 10, "the sources were found");
    for file in files {
        let relative = file
            .strip_prefix(&src)
            .expect("under src")
            .to_string_lossy()
            .to_string();
        if ALLOWED.contains(&relative.as_str()) {
            continue;
        }
        let text = fs::read_to_string(&file).expect("a source file is text");
        if let Some(why) = refusal(&text) {
            panic!("{relative} {why}");
        }
    }
}

#[test]
fn the_search_sees_a_float_and_not_a_longer_word() {
    let word = format!("f{}", 64);
    assert!(names(&format!("let x: {word} = 1.0;"), &word));
    assert!(names(&format!("x as {word}"), &word));
    assert!(!names(&format!("buf{word}"), &word));
    assert!(!names(&format!("{word}_bits"), &word));
}

#[test]
fn the_search_sees_a_float_literal_that_names_no_type() {
    // Neither does arithmetic, so clippy's lint lets both through.
    let suffix = format!("f{}", 32);
    for code in [
        format!("let n = 2.5_{suffix}.sqrt() as u32;"),
        "let x = 0.5; x < 1.5".to_string(),
        "let x = 1.;".to_string(),
        "let x = 1e3 as u32;".to_string(),
        "let x = 2E-3;".to_string(),
        format!("let x = 2{suffix};"),
        format!("let x = 1_000_{suffix};"),
    ] {
        assert!(refusal(&code).is_some(), "{code}");
    }
    // Integers, ranges, tuple fields, methods on integers, and what is not code.
    for code in [
        "let x = 1_000u32 + 0x1e5 + 0b10 + 0o7;",
        "for i in 0..5 {} let r = 1..=2;",
        "let y = t.0.1 + v.2;",
        "let m = 1.max(2);",
        "// §4.13 and 2.1 in a comment",
        "/* 0.5 /* nested 1.5 */ 2.5 */",
        "let s = \"ABC 2.1 §3.1.17\"; let c = '.'; let d = '\\''; fn f<'a>(x: &'a u8) {}",
        "let s = r#\"3.5 \"quoted\" 4.5\"#; let b = br\"6.5\";",
        "let u = 1u8 + 2usize;",
    ] {
        assert_eq!(refusal(code), None, "{code}");
    }
}
