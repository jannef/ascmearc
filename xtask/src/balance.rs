//! `cargo xtask balance [--check]`: run the balance probe and write its tables into
//! `docs/balance.md` (#2274), or with `--check` fail when they differ from it.
//!
//! The probe (`crates/ascmearc-core/src/world/combat/balance_probe.rs`, an ignored test) runs in
//! release and writes its Markdown to the file `ASCMEARC_BALANCE_OUT` names. Its output is cut
//! into **blocks**: under each `## Section` heading, the lines up to and including the end of
//! each table (the paragraph or bold title above it with it), and any lines after the last table
//! as one more. A block is named by its section and its place there, `Players 1`, `Players 2`.
//!
//! In `docs/balance.md` each block stands between the lines `<!-- balance: NAME -->` and
//! `<!-- /balance -->`; everything outside the markers is hand-written prose and is never
//! touched. A block the probe prints that the document has no marker for, or a marker the probe
//! prints no block for, is an error: add or remove the marker by hand (a new table's place in
//! the prose is a writer's choice).

use crate::{target_dir, workspace_root};
use std::process::Command;

const DOC: &str = "docs/balance.md";
const OPEN: &str = "<!-- balance: ";
const CLOSE: &str = "<!-- /balance -->";

pub fn run(args: &[String]) -> Result<(), String> {
    let check = match args {
        [] => false,
        [flag] if flag == "--check" => true,
        _ => return Err("usage: cargo xtask balance [--check]".into()),
    };
    let probe = run_probe()?;
    let path = workspace_root().join(DOC);
    let doc = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let (text, changed) = splice(&doc, &blocks(&probe))?;
    if check {
        if changed.is_empty() {
            println!("balance ok: {DOC} matches the probe");
            return Ok(());
        }
        return Err(format!(
            "{DOC} differs from the probe in {}: run `cargo xtask balance` and commit the result",
            changed.join(", ")
        ));
    }
    if changed.is_empty() {
        println!("balance: {DOC} already matches the probe");
    } else {
        std::fs::write(&path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        println!("balance: rewrote {} in {DOC}", changed.join(", "));
    }
    Ok(())
}

/// Runs the probe in release and returns what it printed.
fn run_probe() -> Result<String, String> {
    let out = target_dir()?.join("xtask/balance-probe.md");
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let _ = std::fs::remove_file(&out);
    eprintln!("balance: running the probe in release (a few minutes)");
    let status = Command::new(env!("CARGO"))
        .current_dir(workspace_root())
        .env("ASCMEARC_BALANCE_OUT", &out)
        .args([
            "test",
            "--quiet",
            "--release",
            "--locked",
            "--package",
            "ascmearc-core",
            "--lib",
            "--",
            "--ignored",
            "--exact",
            "world::combat::balance_probe::balance_probe",
        ])
        .stdout(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("failed to run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("the balance probe failed: {status}"));
    }
    std::fs::read_to_string(&out).map_err(|e| format!("cannot read {}: {e}", out.display()))
}

/// The probe's output cut into named blocks, in order (the module docs).
fn blocks(probe: &str) -> Vec<(String, String)> {
    let mut blocks = Vec::new();
    let mut section = String::new();
    let mut count = 0;
    let mut lines: Vec<&str> = Vec::new();
    let mut flush = |section: &str, count: &mut usize, lines: &mut Vec<&str>| {
        while lines.first().is_some_and(|l| l.trim().is_empty()) {
            lines.remove(0);
        }
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
        if !lines.is_empty() && !section.is_empty() {
            *count += 1;
            blocks.push((format!("{section} {count}"), lines.join("\n")));
        }
        lines.clear();
    };
    let all: Vec<&str> = probe.lines().collect();
    for (i, line) in all.iter().enumerate() {
        if let Some(title) = line.strip_prefix("## ") {
            flush(&section, &mut count, &mut lines);
            section = title.trim().to_string();
            count = 0;
            continue;
        }
        lines.push(line);
        let in_table = line.starts_with('|');
        let next_in_table = all.get(i + 1).is_some_and(|l| l.starts_with('|'));
        if in_table && !next_in_table {
            flush(&section, &mut count, &mut lines);
        }
    }
    flush(&section, &mut count, &mut lines);
    blocks
}

/// `doc` with each marked block replaced by the probe's, and the names of the blocks that
/// changed. A marker is a line of its own (one quoted in prose is not). Errors name the blocks
/// without a marker and the markers without a block.
fn splice(doc: &str, blocks: &[(String, String)]) -> Result<(String, Vec<String>), String> {
    let mut out: Vec<&str> = Vec::new();
    let mut changed = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut unknown = Vec::new();
    let mut lines = doc.split('\n');
    while let Some(line) = lines.next() {
        out.push(line);
        let Some(name) = (line.strip_prefix(OPEN)).and_then(|l| l.strip_suffix(" -->")) else {
            continue;
        };
        let name = name.trim().to_string();
        let mut old = Vec::new();
        loop {
            match lines.next() {
                Some(CLOSE) => break,
                Some(l) => old.push(l),
                None => return Err(format!("{DOC}: the block `{name}` has no `{CLOSE}`")),
            }
        }
        match blocks.iter().find(|(n, _)| *n == name) {
            Some((_, text)) => {
                if old.join("\n") != *text {
                    changed.push(name.clone());
                }
                out.extend(text.split('\n'));
            }
            None => {
                unknown.push(name.clone());
                out.extend(old);
            }
        }
        out.push(CLOSE);
        if seen.contains(&name) {
            return Err(format!("{DOC}: the block `{name}` is marked twice"));
        }
        seen.push(name);
    }
    let out = out.join("\n");
    let missing: Vec<&str> = (blocks.iter())
        .map(|(n, _)| n.as_str())
        .filter(|n| !seen.iter().any(|s| s == n))
        .collect();
    let mut problems = Vec::new();
    if !missing.is_empty() {
        problems.push(format!(
            "the probe prints blocks {DOC} has no `{OPEN}NAME -->` marker for: {}",
            missing.join(", ")
        ));
    }
    if !unknown.is_empty() {
        problems.push(format!(
            "{DOC} marks blocks the probe no longer prints: {}",
            unknown.join(", ")
        ));
    }
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    Ok((out, changed))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROBE: &str = "## Players\n\nEach cell: one.\n\n| L | a |\n|---|---|\n| 1 | 2 |\n\n\
        Stats.\n\n| L | b |\n|---|---|\n| 1 | 3 |\n\n## Spells\n\n**Wizard**\n\n| s |\n|---|\n\
        | x |\n\nA closing line.\n";

    #[test]
    fn blocks_are_the_tables_with_their_titles() {
        let names: Vec<String> = blocks(PROBE).into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, ["Players 1", "Players 2", "Spells 1", "Spells 2"]);
        let b = blocks(PROBE);
        assert_eq!(b[0].1, "Each cell: one.\n\n| L | a |\n|---|---|\n| 1 | 2 |");
        assert_eq!(b[2].1, "**Wizard**\n\n| s |\n|---|\n| x |");
        assert_eq!(b[3].1, "A closing line.");
    }

    #[test]
    fn splice_keeps_the_prose_and_replaces_the_blocks() {
        let doc = "# Title\n\n## Players\n\n<!-- balance: Players 1 -->\nold\n<!-- /balance -->\n\n\
            Hand prose.\n\n<!-- balance: Players 2 -->\nStats.\n\n| L | b |\n|---|---|\n| 1 | 3 |\n\
            <!-- /balance -->\n\n## Spells\n\n<!-- balance: Spells 1 -->\n<!-- /balance -->\n\
            <!-- balance: Spells 2 -->\n<!-- /balance -->\n";
        let (text, changed) = splice(doc, &blocks(PROBE)).expect("splices");
        assert_eq!(changed, ["Players 1", "Spells 1", "Spells 2"]);
        assert!(text.contains("Hand prose."));
        assert!(text.contains("<!-- balance: Players 1 -->\nEach cell: one.\n"));
        let (again, none) = splice(&text, &blocks(PROBE)).expect("splices");
        assert_eq!(again, text);
        assert!(none.is_empty());
    }

    #[test]
    fn a_block_without_a_marker_and_a_marker_without_a_block_are_errors() {
        let doc = "Quoted: `<!-- balance: NAME -->`.\n\
            <!-- balance: Players 1 -->\n<!-- /balance -->\n\
            <!-- balance: Gone 1 -->\n<!-- /balance -->\n";
        let err = splice(doc, &blocks(PROBE)).expect_err("refused");
        assert!(err.contains("Players 2, Spells 1, Spells 2"), "{err}");
        assert!(err.contains("Gone 1"), "{err}");
    }
}
