//! `cargo xtask fuzz <abc | timed> [--minutes N]`: libFuzzer on the ABC parser, seeded with the
//! conformance corpus, or on the timed score's build (`Timed::build`), seeded with small pieces
//! packed (docs/design/music.md §15.5).
//!
//! The targets are `crates/ascmearc-score/fuzz` (`fuzz_targets/parse.rs`) and
//! `crates/ascmearc-music/fuzz` (`fuzz_targets/timed.rs`), packages outside the workspace.
//! libFuzzer needs a nightly toolchain and `cargo-fuzz`, which the pinned toolchain and CI do
//! not have, so this is a dev command: a PR that touches the score crate or the packed form
//! runs it for ten minutes and posts what it printed (docs/dev/music.md, "Fuzzing"). What
//! libFuzzer finds it keeps in `fuzz/corpus/<target>` (not tracked); a crash it writes to
//! `fuzz/artifacts/<target>`, and that file becomes a case (in the score corpus's folder it
//! belongs to, or `crates/ascmearc-music/regressions/` with a test) with its fix.

use crate::workspace_root;
use std::process::Command;

/// The seeds: every file of the corpus (the expectations beside the cases are text too, and
/// harmless as inputs).
const SEEDS: &[&str] = &[
    "corpus/standard",
    "corpus/deprecated",
    "corpus/loose",
    "corpus/refused",
];

/// What a target fuzzes: its crate, its name, and its seed folders.
struct Target {
    krate: &'static str,
    name: &'static str,
    seeds: &'static [&'static str],
}

const ABC: Target = Target {
    krate: "crates/ascmearc-score",
    name: "parse",
    seeds: SEEDS,
};

const TIMED: Target = Target {
    krate: "crates/ascmearc-music",
    name: "timed",
    seeds: &[],
};

pub fn run(args: &[String]) -> Result<(), String> {
    let (target, minutes) = parse_args(args)?;
    let crate_dir = workspace_root().join(target.krate);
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
    let corpus = format!("fuzz/corpus/{}", target.name);
    let found = crate_dir.join(&corpus);
    std::fs::create_dir_all(&found).map_err(|e| format!("{}: {e}", found.display()))?;
    if target.name == TIMED.name {
        // Each packed piece behind a byte that picks the rate (`fuzz_targets/timed.rs`).
        for (k, piece) in crate::music::seed_pieces()?.into_iter().enumerate() {
            for rate in 0..3_u8 {
                let path = found.join(format!("seed-{k}-{rate}"));
                let mut bytes = vec![rate * 3];
                bytes.extend_from_slice(&piece);
                std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
    }
    let status = Command::new("cargo")
        .args(["+nightly", "fuzz", "run", target.name, &corpus])
        .args(target.seeds)
        .arg("--")
        .arg(format!("-max_total_time={}", minutes * 60))
        .current_dir(&crate_dir)
        .status()
        .map_err(|e| format!("failed to run cargo fuzz: {e}"))?;
    if status.success() {
        println!("fuzz {}: {minutes} minute(s), no crash", target.name);
        Ok(())
    } else {
        Err(format!(
            "cargo fuzz stopped with {status}: a crash is in {}/fuzz/artifacts/{}",
            target.krate, target.name
        ))
    }
}

/// `<abc | timed> [--minutes N]`: the target and the minutes to run, ten by default.
fn parse_args(args: &[String]) -> Result<(Target, u64), String> {
    const USAGE: &str = "usage: cargo xtask fuzz <abc | timed> [--minutes N]";
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let target = match args.first() {
        Some(&"abc") => ABC,
        Some(&"timed") => TIMED,
        _ => return Err(USAGE.to_string()),
    };
    let minutes = match &args[1..] {
        [] => Ok(10),
        ["--minutes", n] => n
            .parse::<u64>()
            .ok()
            .filter(|n| (1..=24 * 60).contains(n))
            .ok_or_else(|| format!("`{n}` is not a number of minutes (1 to 1440)\n{USAGE}")),
        _ => Err(USAGE.to_string()),
    }?;
    Ok((target, minutes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| (*w).to_string()).collect()
    }

    #[test]
    fn the_arguments() {
        let parsed = |words: &[&str]| parse_args(&args(words)).map(|(t, m)| (t.name, m));
        assert_eq!(parsed(&["abc"]), Ok(("parse", 10)));
        assert_eq!(parsed(&["abc", "--minutes", "3"]), Ok(("parse", 3)));
        assert_eq!(parsed(&["timed", "--minutes", "2"]), Ok(("timed", 2)));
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
        let music = workspace_root().join("crates/ascmearc-music");
        assert!(music.join("fuzz/fuzz_targets/timed.rs").is_file());
    }

    #[test]
    fn the_timed_seeds_pack() {
        assert_eq!(crate::music::seed_pieces().map(|p| p.len()), Ok(3));
    }
}
