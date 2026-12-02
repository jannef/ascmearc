//! The module's float rule (docs/design/audio.md §4.7, §6.6): the web's mix is the desktop's
//! to the bit only if nothing on the way computes with the platform's maths. The mixer and
//! the synthesiser have their own guards (the engine's `audio/maths_tests.rs`, the synth's
//! allowlist); this one reads the module's own sources and refuses any transcendental call in
//! them, `libm`'s or the platform's: the module only moves samples.

use std::path::Path;

/// The float methods whose last bits are the platform's, and the two that round differently on
/// different targets (`mul_add`, `powi`).
const REFUSED: [&str; 27] = [
    "sin", "cos", "tan", "sin_cos", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh",
    "asinh", "acosh", "atanh", "exp", "exp2", "exp_m1", "ln", "ln_1p", "log", "log2", "log10",
    "powf", "powi", "cbrt", "hypot", "mul_add",
];

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// What a line of code (without its comment) calls that the rule refuses.
fn refusals(code: &str) -> Vec<String> {
    let bytes = code.as_bytes();
    let mut found = Vec::new();
    for (at, _) in code.match_indices("libm") {
        let end = at + 4;
        let word =
            (at > 0 && is_word(bytes[at - 1])) || bytes.get(end).is_some_and(|&b| is_word(b));
        if !word {
            found.push("libm".to_owned());
        }
    }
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
fn the_module_computes_with_no_maths_of_its_own() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut read = 0;
    for entry in std::fs::read_dir(dir).expect("the sources") {
        let path = entry.expect("an entry").path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if !name.ends_with(".rs") || name.ends_with("tests.rs") {
            continue;
        }
        read += 1;
        let text = std::fs::read_to_string(&path).expect("a source");
        for (number, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            let found = refusals(code);
            assert!(found.is_empty(), "{name}:{}: {found:?}", number + 1);
        }
    }
    assert!(read >= 4, "the sources were found");
}

#[test]
fn the_check_sees_what_it_should_refuse() {
    assert_eq!(refusals("let y = libm::sin(x);"), ["libm"]);
    assert_eq!(
        refusals("let y = x.exp() + x.mul_add(a, b);"),
        ["exp", "mul_add"]
    );
    assert_eq!(refusals("values.map(f32::ln)"), ["ln"]);
    assert_eq!(refusals("let login = cosine.exp_value + logs(x);"), [""; 0]);
}
