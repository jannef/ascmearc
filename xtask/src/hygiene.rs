//! `cargo xtask hygiene`: the tracked files hold no merge-conflict markers and no stray backup
//! files (#2274). Docs and data with markers compile and pass every other check (#1317, #1309,
//! #1845), so this looks for them directly.
//!
//! - A conflict marker is a line that starts with `<<<<<<<` or `>>>>>>>` (then a space or the
//!   line's end); a `=======` or `|||||||` line counts only in a file that has one of those,
//!   because `=======` alone is a Markdown or plain-text heading rule (`release/README.txt`).
//! - A backup file is one named `*.orig` or `*.rej` (a merge or patch leftover), `*.bak`, `*~`
//!   (an editor's), or `*.EXT-e` (macOS `sed -i -e`'s, e.g. `mod.rs-e`).
//!
//! Only the files git tracks are read (`git ls-files`), so build output and scratch files in the
//! working tree never count; a binary file (one with a NUL byte or not UTF-8) is not searched.
//!
//! It also checks that every workspace member carries its license files (`licence_files.rs`),
//! and that no `docs/dev/` file runs past `DOCS_CAP` lines (CLAUDE.md "Architecture").

use crate::workspace_root;
use std::process::Command;

/// The most lines a `docs/dev/` file may hold.
const DOCS_CAP: usize = 400;

/// The `docs/dev/` files over `DOCS_CAP` when it came in; #3666 cuts them and empties this.
const OVER_CAP: &[&str] = &[
    "docs/dev/campaign.md",
    "docs/dev/character-creation.md",
    "docs/dev/cli.md",
    "docs/dev/client.md",
    "docs/dev/crafting.md",
    "docs/dev/creatures.md",
    "docs/dev/enchanting.md",
    "docs/dev/localization.md",
    "docs/dev/magic-items.md",
    "docs/dev/mapgen.md",
    "docs/dev/music.md",
    "docs/dev/optimizations.md",
    "docs/dev/overworld.md",
    "docs/dev/progression.md",
    "docs/dev/rendering.md",
    "docs/dev/screens.md",
    "docs/dev/skills.md",
    "docs/dev/special-rooms.md",
    "docs/dev/spells.md",
    "docs/dev/towers.md",
];

pub fn run() -> Result<(), String> {
    let root = workspace_root();
    let output = Command::new("git")
        .current_dir(&root)
        .args(["ls-files", "-z"])
        .output()
        .map_err(|e| format!("failed to run git ls-files: {e}"))?;
    if !output.status.success() {
        return Err(format!("git ls-files failed: {}", output.status));
    }
    let listing = String::from_utf8(output.stdout).map_err(|_| "non-UTF-8 file name")?;
    let mut problems = Vec::new();
    for path in listing.split('\0').filter(|p| !p.is_empty()) {
        if is_backup_name(path) {
            problems.push(format!("{path}: a backup file; remove it"));
            continue;
        }
        // A tracked file deleted in the working tree is not read.
        let Ok(bytes) = std::fs::read(root.join(path)) else {
            continue;
        };
        if bytes.contains(&0) {
            continue;
        }
        let Ok(text) = std::str::from_utf8(&bytes) else {
            continue;
        };
        for line in conflict_marker_lines(text) {
            problems.push(format!("{path}:{line}: a merge-conflict marker"));
        }
        problems.extend(docs_cap(path, text.lines().count()));
    }
    problems.extend(crate::licence_files::check(&root)?);
    if problems.is_empty() {
        println!(
            "hygiene ok: no conflict markers or backup files in the tracked files, every crate carries its license files, and no docs/dev file is over its cap"
        );
        return Ok(());
    }
    Err(format!(
        "{} problem(s) in the tracked files:\n  {}",
        problems.len(),
        problems.join("\n  ")
    ))
}

/// Whether a path names a backup or leftover file (see the module docs).
fn is_backup_name(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let sed_backup = name.strip_suffix("-e").is_some_and(|stem| {
        stem.rsplit_once('.')
            .is_some_and(|(_, ext)| !ext.is_empty())
    });
    [".orig", ".rej", ".bak", "~"]
        .iter()
        .any(|suffix| name.ends_with(suffix))
        || sed_backup
}

/// The problem with a file of `lines` lines at `path` against `DOCS_CAP`, if any: a `docs/dev/`
/// file over it, or one listed in `OVER_CAP` that is no longer over (drop it from the list).
fn docs_cap(path: &str, lines: usize) -> Option<String> {
    if !(path.starts_with("docs/dev/") && path.ends_with(".md")) {
        return None;
    }
    match (lines > DOCS_CAP, OVER_CAP.contains(&path)) {
        (true, false) => Some(format!("{path}: {lines} lines, over the cap of {DOCS_CAP}")),
        (false, true) => Some(format!(
            "{path}: within the cap now; remove it from hygiene.rs's OVER_CAP"
        )),
        _ => None,
    }
}

/// The 1-based numbers of the lines in `text` that are conflict markers (see the module docs).
fn conflict_marker_lines(text: &str) -> Vec<usize> {
    let marker = |line: &str, prefix: &str| {
        line.strip_prefix(prefix)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    };
    let side = |line: &str| marker(line, "<<<<<<<") || marker(line, ">>>>>>>");
    let lines: Vec<&str> = text.lines().collect();
    if !lines.iter().any(|line| side(line)) {
        return Vec::new();
    }
    let separator = |line: &str| line == "=======" || marker(line, "|||||||");
    (lines.iter().enumerate())
        .filter(|(_, line)| side(line) || separator(line))
        .map(|(i, _)| i + 1)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A marker of seven `c`, built so this file holds none itself.
    fn m(c: char) -> String {
        c.to_string().repeat(7)
    }

    #[test]
    fn finds_a_conflict() {
        let text = format!(
            "fn a() {{}}\n{} HEAD\nlet x = 1;\n{}\nlet x = 2;\n{} feature\n",
            m('<'),
            m('='),
            m('>')
        );
        assert_eq!(conflict_marker_lines(&text), vec![2, 4, 6]);
    }

    #[test]
    fn finds_bare_and_diff3_markers() {
        let text = format!(
            "{}\na\n{} base\nb\n{}\nc\n{}\n",
            m('<'),
            m('|'),
            m('='),
            m('>')
        );
        assert_eq!(conflict_marker_lines(&text), vec![1, 3, 5, 7]);
    }

    /// A lone `=======` is a heading rule; marker-like text not at the start of a line, or longer
    /// runs, are not markers.
    #[test]
    fn leaves_lookalikes_alone() {
        let heading = format!("Ascmearc\n{}\n\nRead me.\n", m('='));
        assert!(conflict_marker_lines(&heading).is_empty());
        let quoted = format!("text {} HEAD\n{}<\n{}> x\n", m('<'), m('<'), m('>'));
        assert!(conflict_marker_lines(&quoted).is_empty());
    }

    #[test]
    fn docs_cap_holds_docs_dev_only_and_known_files_until_cut() {
        assert!(docs_cap("docs/dev/time.md", DOCS_CAP).is_none());
        assert!(docs_cap("docs/dev/time.md", DOCS_CAP + 1).is_some());
        assert!(docs_cap("docs/dev/creatures/trolls.md", DOCS_CAP + 1).is_some());
        assert!(docs_cap("docs/design/x.md", DOCS_CAP + 1).is_none());
        assert!(docs_cap("docs/dev/cli.md", DOCS_CAP + 1).is_none());
        assert!(docs_cap("docs/dev/cli.md", DOCS_CAP).is_some());
    }

    #[test]
    fn backup_names() {
        for name in [
            "a/b.rs.orig",
            "x.rej",
            "notes.md.bak",
            "src/lib.rs~",
            "crates/x/src/ui/mod.rs-e",
            "spec/08e-blood.md-e",
        ] {
            assert!(is_backup_name(name), "{name}");
        }
        for name in [
            "src/lib.rs",
            "spec/08e-blood-and-status.md",
            "tools/make-e",
            "assets/lang/fi/core.ftl",
            "a.rs-ex",
        ] {
            assert!(!is_backup_name(name), "{name}");
        }
    }
}
