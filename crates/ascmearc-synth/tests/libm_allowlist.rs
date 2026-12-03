//! The second half of the float allowlist (the crate's docs, "Bit-exact everywhere"): which
//! `libm` functions the synthesiser may call. Clippy refuses the platform's own float maths
//! (`clippy.toml`); this refuses a `libm` function nobody has looked at, and `libm` reached in
//! a way this test cannot read. It also holds the functions a processor may supply in `libm`'s
//! place to their exact values, and the notes on which those are to the `libm` in use.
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

/// Bits in, bits out: `libm::sqrt` of the first is the second.
///
/// The exact square roots, worked out to eighty digits (Python's `decimal`) and rounded once
/// to the nearest double, with nothing of a processor's own square root in them: 2, 3, a
/// half, a tenth, 48 000, the doubles either side of one, the smallest subnormal, the smallest
/// normal, the largest double, another subnormal, 6·10⁻²⁰, and the six of 300 000 doubles
/// between 1 and 4 whose roots lie nearest to halfway between two doubles (within 4·10⁻⁶ of
/// a last place: where a root that is not rounded exactly goes wrong).
const SQUARE_ROOTS: [(u64, u64); 18] = [
    (0x4000_0000_0000_0000, 0x3ff6_a09e_667f_3bcd),
    (0x4008_0000_0000_0000, 0x3ffb_b67a_e858_4caa),
    (0x3fe0_0000_0000_0000, 0x3fe6_a09e_667f_3bcd),
    (0x3fb9_9999_9999_999a, 0x3fd4_3d13_6248_490f),
    (0x40e7_7000_0000_0000, 0x406b_62d9_46c4_4ef3),
    (0x3ff0_0000_0000_0001, 0x3ff0_0000_0000_0000),
    (0x3fef_ffff_ffff_ffff, 0x3fef_ffff_ffff_ffff),
    (0x0000_0000_0000_0001, 0x1e60_0000_0000_0000),
    (0x0010_0000_0000_0000, 0x2000_0000_0000_0000),
    (0x7fef_ffff_ffff_ffff, 0x5fef_ffff_ffff_ffff),
    (0x0000_1268_8b70_e62b, 0x1fc1_2978_72d9_cbae),
    (0x3bf1_b578_c96d_b19b, 0x3df0_d530_1bfa_13a1),
    (0x3ff5_c442_32fe_c7c8, 0x3ff2_a971_aa14_9a44),
    (0x3ff7_d7fa_5c7b_a011, 0x3ff3_8830_7ad7_bfd4),
    (0x4005_ab18_e7db_8056, 0x3ffa_550e_0d09_e2b3),
    (0x3fff_ce7a_993b_c4c6, 0x3ff6_8f15_77c6_8975),
    (0x3ff2_87eb_dd5f_84c0, 0x3ff1_3812_857a_3a94),
    (0x3ffe_dd66_3759_64e4, 0x3ff6_38f2_bc4b_ebef),
];

#[test]
fn the_functions_a_processor_may_supply_are_exact() {
    // `libm`'s `arch` feature takes a few functions from the processor, and other crates turn
    // it on whatever this one asks for (the crate's notes). Of the allowed thirteen those are
    // `sqrt`, and on targets the game is not built for `floor` and `ceil`: operations
    // IEEE 754 defines to the last bit, so the processor's and the pure-Rust ones must agree.
    // This test passes with the feature on (`cargo test --workspace`) and with it off
    // (`cargo test -p ascmearc-synth`), which is the claim.
    for (x, root) in SQUARE_ROOTS {
        let x = f64::from_bits(x);
        assert_eq!(libm::sqrt(x).to_bits(), root, "the square root of {x:e}");
    }
    assert_eq!(libm::sqrt(0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(libm::sqrt(-0.0).to_bits(), (-0.0_f64).to_bits());
    assert_eq!(libm::sqrt(f64::INFINITY), f64::INFINITY);
    assert!(libm::sqrt(-1.0).is_nan());

    // `floor` and `ceil`: (x, floor, ceil), the sign of a zero included.
    let whole = [
        (0.0, 0.0, 0.0),
        (-0.0, -0.0, -0.0),
        (0.3, 0.0, 1.0),
        (-0.3, -1.0, -0.0),
        (0.999_999_999_999_999_9, 0.0, 1.0),
        (-0.999_999_999_999_999_9, -1.0, -0.0),
        (5.0e-324, 0.0, 1.0),
        (2.5, 2.0, 3.0),
        (-2.5, -3.0, -2.0),
        // The largest double with a half in it, and one too large to have a fraction.
        (
            4_503_599_627_370_495.5,
            4_503_599_627_370_495.0,
            4_503_599_627_370_496.0,
        ),
        (
            -4_503_599_627_370_495.5,
            -4_503_599_627_370_496.0,
            -4_503_599_627_370_495.0,
        ),
        (1.0e300, 1.0e300, 1.0e300),
    ];
    for (x, floor, ceil) in whole {
        assert_eq!(libm::floor(x).to_bits(), f64::to_bits(floor), "floor {x}");
        assert_eq!(libm::ceil(x).to_bits(), f64::to_bits(ceil), "ceil {x}");
    }
}

#[test]
fn the_notes_on_libm_were_read_from_the_version_pinned() {
    // Which functions a processor's routine may replace is `libm`'s business, and the crate's
    // notes say what it is for one version of it. The workspace pins that version exactly (`=`,
    // its `Cargo.toml`), so a user's build takes the same one. When the pin is moved this fails,
    // until someone has read the new version (its `src/math/arch/mod.rs`, and the
    // `select_implementation!` of each allowed function) against those notes, checked the
    // hashes with the `arch` feature on and off, and named the new version there.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest =
        std::fs::read_to_string(root.join("Cargo.toml")).expect("the workspace's Cargo.toml");
    let pinned = manifest
        .lines()
        .find_map(|line| line.strip_prefix("libm = { version = \"="))
        .and_then(|rest| rest.split('"').next())
        .expect("the workspace pins libm exactly: `libm = { version = \"=X.Y.Z\", ... }`");
    let lock =
        std::fs::read_to_string(root.join("Cargo.lock")).expect("the workspace's Cargo.lock");
    let mut lines = lock.lines();
    lines
        .find(|&line| line == "name = \"libm\"")
        .expect("libm is in the lockfile");
    let locked = lines
        .next()
        .and_then(|line| line.strip_prefix("version = "))
        .expect("libm's version")
        .trim_matches('"');
    assert_eq!(
        locked, pinned,
        "the lockfile holds the libm the workspace pins"
    );
    let (_, lib) = sources()
        .into_iter()
        .find(|(name, _)| name == "lib.rs")
        .expect("src/lib.rs");
    assert!(
        lib.contains(&format!("`libm` {pinned}")) && lib.contains(&format!("`={pinned}`")),
        "libm is now pinned at {pinned}: read it against the crate's notes (\"Bit-exact everywhere\")"
    );
}
