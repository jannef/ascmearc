//! The crate does no floating-point arithmetic (design §14). `clippy::float_arithmetic` is
//! denied for the crate; this test reads the sources for what the lint cannot see: a float
//! type named at all. When the performance file's loader arrives it will have the one
//! function that turns a toml number into fixed point, and that function's file joins
//! `ALLOWED` here, where a reviewer sees it.

use std::fs;
use std::path::{Path, PathBuf};

/// Files that may name a float type: none yet.
const ALLOWED: &[&str] = &[];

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

/// Whether the text has the word (not as part of a longer identifier).
fn names(text: &str, word: &str) -> bool {
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(word).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + word.len()..].chars().next();
        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
    })
}

#[test]
fn no_source_names_a_float_type() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    assert!(files.len() > 10, "the sources were found");
    // Spelled in two halves, so that this file passes its own test.
    let words = [format!("f{}", 32), format!("f{}", 64)];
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
        for word in &words {
            assert!(!names(&text, word), "{relative} names {word}");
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
