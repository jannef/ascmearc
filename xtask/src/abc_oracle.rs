//! `cargo xtask abc-oracle [--check]`: abcjs's notes for the ABC corpus and the game's pieces
//! (docs/design/music.md §15.2; docs/dev/music.md "The abcjs oracle").
//!
//! `tools/abc-oracle/oracle.mjs` asks abcjs (pinned in its `package-lock.json`, installed with
//! `npm ci` on the first run, never committed) for the notes each file plays, and writes them
//! beside the case as `<case>.abcjs.json`; the game's pieces (`assets/music/*.abc`) get theirs
//! in `corpus/ours/`. The files are committed: the Rust test that compares them with ours
//! needs no Node. Run it when the corpus or the pin changes. `--check` writes to a scratch
//! folder instead and fails if a committed file is stale, missing, or left over.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::workspace_root;

/// The corpus folders abcjs is asked about, the loose reading's among them. `refused/` is
/// not: abcjs plays what it can of any file, so its notes for a refused case say nothing
/// (`corpus/differences.toml`).
const FOLDERS: &[&str] = &["standard", "deprecated", "loose"];

pub fn run(args: &[String]) -> Result<(), String> {
    let check = match args {
        [] => false,
        [flag] if flag == "--check" => true,
        _ => return Err("usage: cargo xtask abc-oracle [--check]".into()),
    };
    let root = workspace_root();
    let tool = root.join("tools/abc-oracle");
    let corpus = root.join("crates/ascmearc-score/corpus");
    let node_ok = Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    if !node_ok {
        return Err("`node` is not here: the abcjs oracle runs under Node.js".into());
    }
    if !tool.join("node_modules/abcjs").exists() {
        // The exact versions in package-lock.json, and no install scripts.
        let status = Command::new("npm")
            .args(["ci", "--ignore-scripts", "--no-audit", "--no-fund"])
            .current_dir(&tool)
            .status()
            .map_err(|e| format!("failed to run npm: {e}"))?;
        if !status.success() {
            return Err(format!(
                "npm ci in {} stopped with {status}",
                tool.display()
            ));
        }
    }
    // Each output folder and the files that go into it.
    let mut jobs: Vec<(PathBuf, Vec<PathBuf>)> = FOLDERS
        .iter()
        .map(|f| Ok((corpus.join(f), abc_files(&corpus.join(f))?)))
        .collect::<Result<_, String>>()?;
    jobs.push((corpus.join("ours"), abc_files(&root.join("assets/music"))?));
    let scratch = root.join("target/abc-oracle-check");
    let mut stale = Vec::new();
    for (folder, files) in &jobs {
        let out = if check {
            let out = scratch.join(folder.file_name().expect("a folder"));
            let _ = fs::remove_dir_all(&out);
            fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
            out
        } else {
            fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
            folder.clone()
        };
        let status = Command::new("node")
            .arg(tool.join("oracle.mjs"))
            .arg(&out)
            .args(files)
            .status()
            .map_err(|e| format!("failed to run node: {e}"))?;
        if !status.success() {
            return Err(format!("the oracle stopped with {status}"));
        }
        if check {
            stale.extend(compare(folder, &out)?);
        }
    }
    if !check {
        println!(
            "abc-oracle: wrote abcjs's notes for {} files",
            jobs.iter().map(|j| j.1.len()).sum::<usize>()
        );
        return Ok(());
    }
    if stale.is_empty() {
        println!("abc-oracle --check: every .abcjs.json is current");
        Ok(())
    } else {
        Err(format!(
            "abc-oracle --check: stale, run `cargo xtask abc-oracle`:\n  {}",
            stale.join("\n  ")
        ))
    }
}

/// The `.abc` files of a folder, sorted.
fn abc_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "abc"))
        .collect();
    files.sort();
    Ok(files)
}

/// The committed `.abcjs.json` files of `committed` against those just written to `fresh`.
fn compare(committed: &Path, fresh: &Path) -> Result<Vec<String>, String> {
    let json = |dir: &Path| -> Result<Vec<String>, String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".abcjs.json"))
            .collect();
        names.sort();
        Ok(names)
    };
    let mut stale = Vec::new();
    let old = json(committed)?;
    for name in json(fresh)? {
        let new = fs::read(fresh.join(&name)).map_err(|e| e.to_string())?;
        match fs::read(committed.join(&name)) {
            Ok(bytes) if bytes == new => {}
            Ok(_) => stale.push(format!("{} differs", committed.join(&name).display())),
            Err(_) => stale.push(format!("{} is missing", committed.join(&name).display())),
        }
    }
    for name in old {
        if !fresh.join(&name).exists() {
            stale.push(format!(
                "{} belongs to no file",
                committed.join(&name).display()
            ));
        }
    }
    Ok(stale)
}
