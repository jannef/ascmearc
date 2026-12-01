//! `cargo xtask fuzz abc [--minutes N]`: libFuzzer on the ABC parser (docs/design/music.md
//! §15.5), seeded with the conformance corpus.
//!
//! The target is `crates/ascmearc-score/fuzz` (`fuzz_targets/parse.rs`), a package outside the
//! workspace. libFuzzer needs a nightly toolchain and `cargo-fuzz`, which the pinned toolchain
//! and CI do not have, so this is a dev command: a PR that touches the score crate runs it for
//! ten minutes and posts what it printed (docs/dev/music.md, "Fuzzing"). What libFuzzer finds
//! it keeps in `fuzz/corpus/parse` (not tracked); a crash it writes to `fuzz/artifacts/parse`,
//! and that file becomes a case in `corpus/ours/` with its fix.

use crate::workspace_root;
use std::process::Command;

/// The seeds: every file of the corpus (the expectations beside the cases are text too, and
/// harmless as inputs).
const SEEDS: &[&str] = &["corpus/standard", "corpus/deprecated", "corpus/refused"];

pub fn run(args: &[String]) -> Result<(), String> {
    let minutes = parse_args(args)?;
    let crate_dir = workspace_root().join("crates/ascmearc-score");
    let has_fuzz = Command::new("cargo")
        .args(["+nightly", "fuzz", "--version"])
        .current_dir(&crate_dir)
        .output()
        .is_ok_and(|output| output.status.success());
    if !has_fuzz {
        return Err(
            "`cargo +nightly fuzz` is not here. libFuzzer needs a nightly toolchain and \
             cargo-fuzz:\n  rustup toolchain install nightly\n  cargo install cargo-fuzz"
                .to_string(),
        );
    }
    // The first folder is where libFuzzer keeps what it finds; the rest are read only.
    let found = crate_dir.join("fuzz/corpus/parse");
    std::fs::create_dir_all(&found).map_err(|e| format!("{}: {e}", found.display()))?;
    let status = Command::new("cargo")
        .args(["+nightly", "fuzz", "run", "parse", "fuzz/corpus/parse"])
        .args(SEEDS)
        .arg("--")
        .arg(format!("-max_total_time={}", minutes * 60))
        .current_dir(&crate_dir)
        .status()
        .map_err(|e| format!("failed to run cargo fuzz: {e}"))?;
    if status.success() {
        println!("fuzz abc: {minutes} minute(s), no crash");
        Ok(())
    } else {
        Err(format!(
            "cargo fuzz stopped with {status}: a crash is in \
             crates/ascmearc-score/fuzz/artifacts/parse"
        ))
    }
}

/// `abc [--minutes N]`: the minutes to run, ten by default.
fn parse_args(args: &[String]) -> Result<u64, String> {
    const USAGE: &str = "usage: cargo xtask fuzz abc [--minutes N]";
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["abc"] => Ok(10),
        ["abc", "--minutes", n] => n
            .parse::<u64>()
            .ok()
            .filter(|n| (1..=24 * 60).contains(n))
            .ok_or_else(|| format!("`{n}` is not a number of minutes (1 to 1440)\n{USAGE}")),
        _ => Err(USAGE.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| (*w).to_string()).collect()
    }

    #[test]
    fn the_arguments() {
        assert_eq!(parse_args(&args(&["abc"])), Ok(10));
        assert_eq!(parse_args(&args(&["abc", "--minutes", "3"])), Ok(3));
        assert!(parse_args(&args(&["abc", "--minutes", "0"])).is_err());
        assert!(parse_args(&args(&["abc", "--minutes", "soon"])).is_err());
        assert!(parse_args(&args(&["midi"])).is_err());
        assert!(parse_args(&[]).is_err());
    }

    #[test]
    fn the_seed_folders_and_the_target_exist() {
        let crate_dir = workspace_root().join("crates/ascmearc-score");
        for seed in SEEDS {
            assert!(crate_dir.join(seed).is_dir(), "{seed}");
        }
        assert!(crate_dir.join("fuzz/fuzz_targets/parse.rs").is_file());
    }
}
