//! `cargo xtask abc-oracle [--check]`: abcjs's notes for the ABC corpus and the game's pieces
//! (docs/design/music.md §15.2; docs/dev/music.md "The abcjs oracle").
//!
//! `tools/abc-oracle/oracle.mjs` asks abcjs (pinned in its `package-lock.json`, installed with
//! `npm ci` on the first run, never committed) for the notes each file plays, and writes them
//! beside the case as `<case>.abcjs.json`; the game's pieces (`assets/music/*.abc`) get theirs
//! in [`PIECES`]. The files are committed: the Rust tests that compare them with ours (the
//! score crate's corpus tests, and this module's for the pieces) need no Node. Run it when the
//! corpus, a piece, or the pin changes. `--check` writes to a scratch folder instead and fails
//! if a committed file is stale, missing, or left over.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::workspace_root;

/// The corpus folders abcjs is asked about, the loose reading's among them. `refused/` is
/// not: abcjs plays what it can of any file, so its notes for a refused case say nothing
/// (`corpus/differences.toml`).
const FOLDERS: &[&str] = &["standard", "deprecated", "loose"];

/// Where abcjs's notes of the game's pieces are kept, from the workspace's root, with the
/// differences allowed them (`differences.toml`): outside the score crate, whose tests read
/// nothing of the game's.
const PIECES: &str = "tests/music/abcjs";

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
    jobs.push((root.join(PIECES), abc_files(&root.join("assets/music"))?));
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
pub(crate) fn abc_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_score::expand::{Limits, Timeline, expand, tunes};

    /// A voice's notes as `(onset, length, MIDI number)`, sorted: the order of notes that start
    /// together is no one's meaning. The score crate's corpus tests compare the same way.
    type Notes = Vec<(String, String, i64)>;

    /// The first tune, which is the one abcjs's file holds.
    fn first_tune(text: &str) -> Option<Timeline> {
        let parsed = ascmearc_score::abc::parse(text).ok()?;
        let first = tunes(&parsed.file).first().copied();
        expand(text, &parsed.file, first, &Limits::DEFAULT).ok()
    }

    fn our_notes(text: &str) -> Option<Vec<Notes>> {
        let t = first_tune(text)?;
        Some(
            t.voices
                .iter()
                .map(|v| {
                    let mut notes: Notes = (v.items.iter())
                        .flat_map(|i| {
                            i.notes.iter().map(move |n| {
                                (i.at.to_string(), n.length.to_string(), i64::from(n.pitch.0))
                            })
                        })
                        .collect();
                    notes.sort();
                    notes
                })
                .collect(),
        )
    }

    fn abcjs_notes(json: &serde_json::Value) -> Option<Vec<Notes>> {
        if json.get("error").is_some() {
            return None;
        }
        let tracks = json.get("tracks")?.as_array()?;
        Some(
            tracks
                .iter()
                .map(|track| {
                    let mut notes: Notes = (track.as_array().into_iter().flatten())
                        .filter_map(|n| {
                            let n = n.as_array()?;
                            Some((
                                n.first()?.as_str()?.to_string(),
                                n.get(1)?.as_str()?.to_string(),
                                n.get(2)?.as_i64()?,
                            ))
                        })
                        .collect();
                    notes.sort();
                    notes
                })
                .filter(|notes| !notes.is_empty())
                .collect(),
        )
    }

    /// The game's pieces play as abcjs plays them, but for the differences `differences.toml`
    /// lists beside abcjs's notes; a listed piece that no longer differs fails too.
    #[test]
    fn the_pieces_play_as_abcjs_plays_them_but_for_the_listed_differences() {
        let root = workspace_root();
        let folder = root.join(PIECES);
        let text = fs::read_to_string(folder.join("differences.toml")).unwrap();
        let table: toml::Table = toml::from_str(&text).unwrap();
        let listed: Vec<String> = (table["difference"].as_array().unwrap().iter())
            .map(|d| d["case"].as_str().unwrap().to_string())
            .collect();
        let pieces = abc_files(&root.join("assets/music")).unwrap();
        assert!(pieces.len() >= 3, "the pieces were found");
        let mut failures = Vec::new();
        let mut seen = Vec::new();
        for piece in &pieces {
            let stem = piece.file_stem().unwrap().to_string_lossy().to_string();
            let json = folder.join(format!("{stem}.abcjs.json"));
            let Ok(json) = fs::read_to_string(&json) else {
                failures.push(format!("{stem}: no .abcjs.json (cargo xtask abc-oracle)"));
                continue;
            };
            let value: serde_json::Value = serde_json::from_str(&json).unwrap();
            let ours = our_notes(&fs::read_to_string(piece).unwrap());
            let same = ours == abcjs_notes(&value);
            match (same, listed.contains(&stem)) {
                (true, true) => failures.push(format!(
                    "{stem}: listed in differences.toml, and plays as abcjs does: take it out"
                )),
                (false, false) => failures.push(format!(
                    "{stem}: plays otherwise than abcjs, and differences.toml does not say why"
                )),
                _ => {}
            }
            seen.push(stem);
        }
        for case in &listed {
            if !seen.contains(case) {
                failures.push(format!("differences.toml lists {case}, which is no piece"));
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }
}
