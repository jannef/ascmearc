//! The second half of the float allowlist (the crate's docs, "Bit-exact everywhere"): which
//! `libm` functions the synthesiser may call. Clippy refuses the platform's own float maths
//! (`clippy.toml`); this refuses a `libm` function nobody has looked at, and `libm` reached in
//! a way this test cannot read.
//!
//! To add a function: add it here and to the table in `src/lib.rs`, in the same change.

use std::collections::BTreeSet;
use std::path::Path;

/// Every `libm` function the crate may call.
const ALLOWED: [&str; 13] = [
    "atan", "ceil", "cos", "exp", "exp2", "floor", "log10", "log2", "pow", "round", "sin", "sqrt",
    "tan",
];

/// The crate's own sources: everything under `src/` but the tests, which take the platform's
/// maths as their second opinion.
fn sources() -> Vec<(String, String)> {
    let mut sources = Vec::new();
    read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut sources,
    );
    assert!(sources.len() >= 10, "the sources were found");
    sources
}

/// The Rust files of `dir` and of the folders under it, as (name, text).
fn read(dir: &Path, sources: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).expect("read a source folder") {
        let path = entry.expect("an entry of the folder").path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a file's name")
            .to_owned();
        if path.is_dir() {
            read(&path, sources);
            continue;
        }
        let test =
            name.ends_with("_tests.rs") || name == "proptests.rs" || name == "test_support.rs";
        if test || !name.ends_with(".rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read a source file");
        sources.push((name, text));
    }
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Every use of `libm` in `code` (a line without its comment): the function called, or an
/// error saying what else was written.
fn uses(code: &str) -> Vec<Result<&str, String>> {
    let bytes = code.as_bytes();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = code[from..].find("libm") {
        let start = from + at;
        let end = start + 4;
        from = end;
        let inside_word = (start > 0 && is_word(bytes[start - 1]))
            || bytes.get(end).is_some_and(|&byte| is_word(byte));
        if inside_word {
            continue;
        }
        let Some(rest) = code[end..].strip_prefix("::") else {
            found.push(Err("`libm` without `::name(`".to_owned()));
            continue;
        };
        let length = rest.bytes().take_while(|&byte| is_word(byte)).count();
        let name = &rest[..length];
        if name.is_empty() || !rest[length..].starts_with('(') {
            found.push(Err(format!("`libm::{name}` is not a call")));
        } else {
            found.push(Ok(name));
        }
    }
    found
}

#[test]
fn only_the_allowed_libm_functions_are_called() {
    let mut called = BTreeSet::new();
    let sources = sources();
    for (file, text) in &sources {
        for (number, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            for found in uses(code) {
                match found {
                    Ok(name) => {
                        assert!(
                            ALLOWED.contains(&name),
                            "{file}:{}: `libm::{name}` is not on the allowlist",
                            number + 1
                        );
                        called.insert(name);
                    }
                    Err(what) => panic!("{file}:{}: {what}", number + 1),
                }
            }
        }
    }
    // And the list holds nothing that is no longer called.
    let allowed: BTreeSet<&str> = ALLOWED.into_iter().collect();
    assert_eq!(called, allowed, "the allowlist and what is called");
}

#[test]
fn the_check_sees_what_it_should_refuse() {
    let read = |code| uses(code).into_iter().map(Result::ok).collect::<Vec<_>>();
    assert_eq!(
        read("let y = libm::sin(x) + libm::tanh(x);"),
        [Some("sin"), Some("tanh")]
    );
    assert!(!ALLOWED.contains(&"tanh") && !ALLOWED.contains(&"fma"));
    // Reached some other way: an import, a path to a function, a renamed crate.
    assert_eq!(read("use libm::tanh;"), [None]);
    assert_eq!(read("use libm::{sin, tanh};"), [None]);
    assert_eq!(read("use libm as m;"), [None]);
    assert_eq!(read("let f = libm::tanh;"), [None]);
    assert_eq!(read("values.map(libm::sin)"), [None]);
    // Not `libm` at all.
    assert_eq!(read("let libm_like = my_libm::tanh(x);"), []);
}

#[test]
fn the_documented_table_is_the_allowlist() {
    let (_, lib) = sources()
        .into_iter()
        .find(|(name, _)| name == "lib.rs")
        .expect("src/lib.rs");
    let mut documented = BTreeSet::new();
    for line in lib.lines().filter(|line| line.starts_with("//! | `")) {
        let names = line.split('|').nth(1).expect("the table's first column");
        for name in names.split(',') {
            documented.insert(name.trim().trim_matches('`').to_owned());
        }
    }
    let allowed: BTreeSet<String> = ALLOWED.iter().map(|&name| name.to_owned()).collect();
    assert_eq!(documented, allowed);
}

#[test]
fn libm_is_built_without_its_per_architecture_routines() {
    // With its default features libm may take a routine from the processor (a fused
    // multiply-add among them). The workspace turns them off, for every member.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    let manifest = std::fs::read_to_string(manifest).expect("the workspace's Cargo.toml");
    let line = manifest
        .lines()
        .find(|line| line.starts_with("libm = "))
        .expect("the workspace's libm line");
    assert!(line.contains("default-features = false"), "{line}");
    assert!(!line.contains("features = ["), "{line}");
}
