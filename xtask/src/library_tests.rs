//! What the library crates (the `MIT OR Apache-2.0` ones, `msrv.rs`) promise about their
//! own directory, checked from the workspace, which their own tests cannot see.
//!
//! - **Each stands alone**: copied out of the repository, its `cargo test` passes, so
//!   no source, test, example, or benchmark of it reads a path outside its directory (the
//!   game's `assets/` least of all). The game's content is held by the game's tests instead
//!   (`ascmearc-simulation`'s content tests, this crate's). A string literal with `../` in a `.rs`
//!   file of the crate is resolved, against the file's folder in `include_str!`,
//!   `include_bytes!`, and `include!`, and against the crate's root anywhere else (where
//!   `env!("CARGO_MANIFEST_DIR")` and the tests' working folder are), and must stay inside.
//!   Cheaper than copying each crate out and building it, and it names the line.
//! - **The synthesiser's notes name the `libm` pinned** (its "Bit-exact everywhere").

use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::workspace_root;

/// The library crates' folders: each `crates/*` whose licence is `MIT OR Apache-2.0`.
fn libraries() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(workspace_root().join("crates")).unwrap() {
        let dir = entry.unwrap().path();
        let Ok(manifest) = fs::read_to_string(dir.join("Cargo.toml")) else {
            continue;
        };
        if manifest
            .lines()
            .any(|line| line.trim() == "license = \"MIT OR Apache-2.0\"")
        {
            out.push(dir);
        }
    }
    out.sort();
    out
}

/// The `.rs` files under `dir`, but for build output.
fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// `path` with its `.` and `..` taken out, without asking the file system.
fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// The string literals of `text` that hold a `..` step (`../`, or `..` alone where a path is
/// built), with their line and whether an `include_str!`, `include_bytes!`, or `include!`
/// takes them (relative to the file).
fn upward_literals(text: &str) -> Vec<(usize, String, bool)> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let mut rest = line;
        while let Some(open) = rest.find('"') {
            let before = &rest[..open];
            let after = &rest[open + 1..];
            let Some(close) = after.find('"') else {
                break;
            };
            let literal = &after[..close];
            // A `..` step in a path (`../x`, `x/..`), or `..` alone where a path is built
            // (`Path::new("..")`, `.join("..")`; elsewhere `".."` is as likely a word of text).
            let path_call = ["new(", "from(", "join(", "push("]
                .iter()
                .any(|m| before.trim_end().ends_with(m));
            let stepped = literal.contains(['/', '\\'])
                && literal.split(['/', '\\']).any(|step| step == "..");
            if stepped || (literal == ".." && path_call) {
                let included = ["include_str!(", "include_bytes!(", "include!("]
                    .iter()
                    .any(|m| before.trim_end().ends_with(m));
                out.push((n + 1, literal.to_string(), included));
            }
            rest = &after[close + 1..];
        }
    }
    out
}

/// Each place in the crate at `root` that reads outside it, as `file:line: "literal"`.
fn reaches_out(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    rust_files(root, &mut files);
    let mut out = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        for (line, literal, included) in upward_literals(&text) {
            let base = if included {
                file.parent().unwrap()
            } else {
                root
            };
            let target = normal(&base.join(literal.trim_start_matches('/')));
            if !target.starts_with(normal(root)) {
                let shown = file.strip_prefix(workspace_root()).unwrap_or(&file);
                out.push(format!("{}:{line}: \"{literal}\"", shown.display()));
            }
        }
    }
    out
}

#[test]
fn no_library_crate_reads_outside_its_directory() {
    let libraries = libraries();
    let names: Vec<String> = (libraries.iter())
        .map(|d| d.file_name().unwrap().to_string_lossy().to_string())
        .collect();
    for name in [
        "ascmearc-fi",
        "ascmearc-floors",
        "ascmearc-lang",
        "ascmearc-music",
        "ascmearc-neural",
        "ascmearc-score",
        "ascmearc-synth",
    ] {
        assert!(names.iter().any(|n| n == name), "{name} is a library crate");
    }
    let found: Vec<String> = libraries.iter().flat_map(|d| reaches_out(d)).collect();
    assert!(
        found.is_empty(),
        "a library crate reads outside its directory, so it does not build or test on its own \
         (#2444): give its tests fixtures of their own, and test the game's content in \
         ascmearc-simulation's content tests or in xtask:\n  {}",
        found.join("\n  ")
    );
}

#[test]
fn the_guard_sees_a_path_out_and_lets_one_in_pass() {
    let found = upward_literals(
        "const A: &str = include_str!(\"../../../assets/x.abc\");\n\
         let b = Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"../../assets\");\n\
         let c = include_bytes!(\"../regressions/x.bin\");\n\
         let d = Path::new(\"..\").join(\"..\");\n\
         let e = 1..2; let f = [\"a..b\", \"..\"];\n",
    );
    assert_eq!(found.len(), 5);
    assert!(found[0].2 && !found[1].2 && found[2].2 && !found[3].2);
    // Against a crate at `/w/crates/c`, from `/w/crates/c/src/a.rs`: the first two leave it,
    // and so does each `..` alone (resolved against the crate's root).
    let root = Path::new("/w/crates/c");
    let file = Path::new("/w/crates/c/src/a.rs");
    let inside = |(_, literal, included): &(usize, String, bool)| {
        let base = if *included {
            file.parent().unwrap()
        } else {
            root
        };
        normal(&base.join(literal)).starts_with(root)
    };
    assert_eq!(
        found.iter().map(inside).collect::<Vec<_>>(),
        [false, false, true, false, false]
    );
}

#[test]
fn the_notes_on_libm_were_read_from_the_version_pinned() {
    // Which functions a processor's routine may replace is `libm`'s business, and the
    // synthesiser's notes say what it is for one version of it (its `src/lib.rs`, "Bit-exact
    // everywhere"). The workspace pins that version exactly (`=`, its `Cargo.toml`), so a
    // user's build takes the same one. When the pin is moved this fails, until someone has
    // read the new version (its `src/math/arch/mod.rs`, and the `select_implementation!` of
    // each allowed function) against those notes, checked the hashes with the `arch` feature
    // on and off, and named the new version there.
    let root = workspace_root();
    let manifest = fs::read_to_string(root.join("Cargo.toml")).expect("the workspace's Cargo.toml");
    let pinned = manifest
        .lines()
        .find_map(|line| line.strip_prefix("libm = { version = \"="))
        .and_then(|rest| rest.split('"').next())
        .expect("the workspace pins libm exactly: `libm = { version = \"=X.Y.Z\", ... }`");
    let lock = fs::read_to_string(root.join("Cargo.lock")).expect("the workspace's Cargo.lock");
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
    let lib = fs::read_to_string(root.join("crates/ascmearc-synth/src/lib.rs")).unwrap();
    assert!(
        lib.contains(&format!("`libm` {pinned}")) && lib.contains(&format!("`={pinned}`")),
        "libm is now pinned at {pinned}: read it against the synthesiser's notes \
         (\"Bit-exact everywhere\")"
    );
}

#[test]
fn the_synths_vowels_are_the_games() {
    // Its tests cannot read the game's file, so they have a copy.
    assert_eq!(
        include_str!("../../assets/data/sounds/vowels.toml"),
        include_str!("../../crates/ascmearc-synth/tests/vowels.toml"),
        "copy assets/data/sounds/vowels.toml over the synth's"
    );
}
