//! The mixer's float rule (docs/design/music.md §14): the same bits on every platform, so that
//! the desktop's callback and the web's worklet make one mix. Its arithmetic is what IEEE 754
//! defines to the last bit, and its one pair of transcendental calls (a pan's `cos` and `sin`)
//! is `libm`'s pure-Rust one. The engine's renderer beside it uses the platform's maths for
//! pictures, so clippy cannot refuse those for the crate; this test reads the mixer's folder
//! alone and refuses them there.

use std::path::Path;

/// Every `libm` function the mixer may call.
const ALLOWED: [&str; 2] = ["cos", "sin"];

/// The float methods whose last bits are the platform's, and the two that round differently
/// on different targets (`mul_add`, `powi`).
const REFUSED: [&str; 27] = [
    "sin", "cos", "tan", "sin_cos", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh",
    "asinh", "acosh", "atanh", "exp", "exp2", "exp_m1", "ln", "ln_1p", "log", "log2", "log10",
    "powf", "powi", "cbrt", "hypot", "mul_add",
];

/// The mixer's sources, but its tests: (name, text).
fn sources() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/audio");
    let mut sources = Vec::new();
    for entry in std::fs::read_dir(dir).expect("the mixer's folder") {
        let path = entry.expect("an entry").path();
        let name = (path.file_name().and_then(|name| name.to_str()))
            .expect("a file's name")
            .to_owned();
        let test = name.ends_with("_tests.rs") || name == "test_support.rs";
        if test || !name.ends_with(".rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a source");
        sources.push((name, text));
    }
    assert!(sources.len() >= 7, "the sources were found");
    sources
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// What a line of code (without its comment) does that the rule refuses.
fn refusals(code: &str) -> Vec<String> {
    let bytes = code.as_bytes();
    let mut found = Vec::new();
    // `libm` only as `libm::name(`, of a name on the list.
    let mut from = 0;
    while let Some(at) = code[from..].find("libm") {
        let start = from + at;
        let end = start + 4;
        from = end;
        if (start > 0 && is_word(bytes[start - 1])) || bytes.get(end).is_some_and(|&b| is_word(b)) {
            continue;
        }
        let rest = code[end..].strip_prefix("::").unwrap_or("");
        let length = rest.bytes().take_while(|&byte| is_word(byte)).count();
        let name = &rest[..length];
        if !rest[length..].starts_with('(') || !ALLOWED.contains(&name) {
            found.push(format!("libm::{name}"));
        }
    }
    // A refused method, called (`x.sin(`) or named (`f64::sin`).
    for name in REFUSED {
        for (at, _) in code.match_indices(name) {
            let end = at + name.len();
            if bytes.get(end).is_some_and(|&byte| is_word(byte)) {
                continue;
            }
            let called = at > 0 && bytes[at - 1] == b'.' && code[end..].starts_with('(');
            let named = code[..at].ends_with("f32::") || code[..at].ends_with("f64::");
            if called || named {
                found.push(name.to_owned());
            }
        }
    }
    found
}

#[test]
fn the_mixer_calls_only_libms_cos_and_sin_and_no_platform_maths() {
    let mut called = Vec::new();
    for (file, text) in sources() {
        for (number, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            let found = refusals(code);
            assert!(found.is_empty(), "{file}:{}: {found:?}", number + 1);
            for name in ALLOWED {
                if code.contains(&format!("libm::{name}(")) {
                    called.push(name);
                }
            }
        }
    }
    called.sort_unstable();
    called.dedup();
    assert_eq!(called, ALLOWED, "the list holds nothing that is not called");
}

#[test]
fn the_check_sees_what_it_should_refuse() {
    assert_eq!(
        refusals("let (a, b) = (libm::cos(x), libm::sin(x));"),
        [""; 0]
    );
    assert_eq!(refusals("let y = libm::tanh(x);"), ["libm::tanh"]);
    assert_eq!(refusals("use libm::sin;"), ["libm::sin"]);
    assert_eq!(refusals("values.map(libm::sin)"), ["libm::sin"]);
    assert_eq!(
        refusals("let y = x.sin() * x.mul_add(a, b);"),
        ["sin", "mul_add"]
    );
    assert_eq!(refusals("values.map(f64::exp)"), ["exp"]);
    assert_eq!(refusals("let y = x.powi(2) + x.ln();"), ["ln", "powi"]);
    // Not maths: a word that holds a name, a field, a function of our own.
    assert_eq!(refusals("let login = cosine.exp_value + logs(x);"), [""; 0]);
    assert_eq!(
        refusals("let y = x.sqrt().abs().floor() + x.max(y);"),
        [""; 0]
    );
}
