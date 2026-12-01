//! `cargo xtask balance [--check]`: run the balance probe and write its tables into
//! `docs/balance.md` (#2274), or with `--check` fail when they differ from it.
//!
//! The probe (`crates/ascmearc-core/src/world/combat/balance_probe.rs`, an ignored test) runs in
//! release and writes its Markdown to the file `ASCMEARC_BALANCE_OUT` names. Its output is cut
//! into **blocks**: under each `## Section` heading, the lines up to and including the end of
//! each table (the paragraph or bold title above it with it), and any lines after the last table
//! as one more. A block is named by its section and its place there, `Players 1`, `Players 2`.
//! Anything printed before the first heading is an error.
//!
//! In `docs/balance.md` each block stands between the lines `<!-- balance: NAME -->` and
//! `<!-- /balance -->` (lines of their own, outside fenced code blocks); everything outside the
//! markers is hand-written prose and is never touched. A block the probe prints that the
//! document has no marker for, or a marker the probe prints no block for, is an error: add or
//! remove the marker by hand (a new table's place in the prose is a writer's choice). So is a
//! block whose title, its first line with the digits left out (they are data), differs from the
//! one under its marker: a table added or removed earlier in its section has shifted the names,
//! and the markers are renumbered by hand.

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
    let (text, changed) = splice(&doc, &blocks(&probe)?)?;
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
        .status()
        .map_err(|e| format!("failed to run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("the balance probe failed: {status}"));
    }
    std::fs::read_to_string(&out).map_err(|e| format!("cannot read {}: {e}", out.display()))
}

/// The probe's output cut into named blocks, in order (the module docs). Anything but blank
/// lines before the first `## ` heading is an error: it would belong to no block.
fn blocks(probe: &str) -> Result<Vec<(String, String)>, String> {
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
        if !lines.is_empty() {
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
        if section.is_empty() {
            if line.trim().is_empty() {
                continue;
            }
            return Err(format!(
                "the probe printed `{line}` before its first `## ` heading: everything it prints \
                 must stand under a section"
            ));
        }
        lines.push(line);
        let in_table = line.starts_with('|');
        let next_in_table = all.get(i + 1).is_some_and(|l| l.starts_with('|'));
        if in_table && !next_in_table {
            flush(&section, &mut count, &mut lines);
        }
    }
    flush(&section, &mut count, &mut lines);
    Ok(blocks)
}

/// A block's title for the shift check: its first line without digits, which tuning may change.
fn title(block: &str) -> String {
    let first = block.split('\n').next().unwrap_or_default();
    first.chars().filter(|c| !c.is_ascii_digit()).collect()
}

/// `doc` with each marked block replaced by the probe's, and the names of the blocks that
/// changed. A marker is a line of its own outside a fenced code block (one quoted in prose or
/// shown in a code block is not). Errors name the blocks without a marker, the markers without a
/// block, and the blocks whose title (first line, digits aside) is not the document's.
fn splice(doc: &str, blocks: &[(String, String)]) -> Result<(String, Vec<String>), String> {
    let mut out: Vec<&str> = Vec::new();
    let mut changed = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut unknown = Vec::new();
    let mut shifted = Vec::new();
    let mut fence: Option<&str> = None;
    let mut lines = doc.split('\n');
    while let Some(line) = lines.next() {
        out.push(line);
        let start = line.trim_start();
        if let Some(open) = fence {
            if start.starts_with(open) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = ["```", "~~~"].into_iter().find(|f| start.starts_with(f)) {
            fence = Some(open);
            continue;
        }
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
                let old = old.join("\n");
                // A table added or removed earlier in the section moves every later one to the
                // next name: the title shows it (a marker placed empty has none yet).
                if !old.is_empty() && title(&old) != title(text) {
                    let was = old.split('\n').next().unwrap_or_default();
                    let now = text.split('\n').next().unwrap_or_default();
                    shifted.push(format!(
                        "`{name}`: the document has `{was}`, the probe `{now}`"
                    ));
                }
                if old != *text {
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
    if !shifted.is_empty() {
        problems.push(format!(
            "blocks whose title is not the document's (a table added or removed earlier in its \
             section shifts the names after it: renumber the markers by hand; if the probe \
             reworded a title, copy it into {DOC}): {}",
            shifted.join("; ")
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

    fn probe_blocks() -> Vec<(String, String)> {
        blocks(PROBE).expect("cuts")
    }

    #[test]
    fn blocks_are_the_tables_with_their_titles() {
        let b = probe_blocks();
        let names: Vec<&str> = b.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Players 1", "Players 2", "Spells 1", "Spells 2"]);
        assert_eq!(b[0].1, "Each cell: one.\n\n| L | a |\n|---|---|\n| 1 | 2 |");
        assert_eq!(b[2].1, "**Wizard**\n\n| s |\n|---|\n| x |");
        assert_eq!(b[3].1, "A closing line.");
    }

    #[test]
    fn output_before_the_first_heading_is_an_error() {
        let err = blocks("\n| a |\n|---|\n| 1 |\n## S\n| b |\n").expect_err("refused");
        assert!(err.contains("`| a |`"), "{err}");
        assert!(blocks("\n\n## S\n| b |\n").is_ok());
    }

    #[test]
    fn splice_keeps_the_prose_and_replaces_the_blocks() {
        let doc = "# Title\n\n## Players\n\n<!-- balance: Players 1 -->\nEach cell: one.\n\n\
            | L | a |\n|---|---|\n| 1 | 9 |\n<!-- /balance -->\n\n\
            Hand prose.\n\n<!-- balance: Players 2 -->\nStats.\n\n| L | b |\n|---|---|\n| 1 | 3 |\n\
            <!-- /balance -->\n\n## Spells\n\n<!-- balance: Spells 1 -->\n<!-- /balance -->\n\
            <!-- balance: Spells 2 -->\n<!-- /balance -->\n";
        let (text, changed) = splice(doc, &probe_blocks()).expect("splices");
        assert_eq!(changed, ["Players 1", "Spells 1", "Spells 2"]);
        assert!(text.contains("Hand prose."));
        assert!(text.contains("<!-- balance: Players 1 -->\nEach cell: one.\n"));
        assert!(text.contains("| 1 | 2 |\n<!-- /balance -->"));
        let (again, none) = splice(&text, &probe_blocks()).expect("splices");
        assert_eq!(again, text);
        assert!(none.is_empty());
    }

    #[test]
    fn a_block_without_a_marker_and_a_marker_without_a_block_are_errors() {
        let doc = "Quoted: `<!-- balance: NAME -->`.\n\
            <!-- balance: Players 1 -->\n<!-- /balance -->\n\
            <!-- balance: Gone 1 -->\n<!-- /balance -->\n";
        let err = splice(doc, &probe_blocks()).expect_err("refused");
        assert!(err.contains("Players 2, Spells 1, Spells 2"), "{err}");
        assert!(err.contains("Gone 1"), "{err}");
    }

    #[test]
    fn a_marker_in_a_fenced_code_block_is_not_a_marker() {
        let shown = "```\n<!-- balance: Players 1 -->\nexample\n```\nprose\n<!-- /balance -->\n";
        let doc = format!(
            "{shown}~~~md\n<!-- balance: Players 2 -->\n<!-- /balance -->\n~~~\n\
             <!-- balance: Players 1 -->\n<!-- /balance -->\n\
             <!-- balance: Players 2 -->\n<!-- /balance -->\n\
             <!-- balance: Spells 1 -->\n<!-- /balance -->\n\
             <!-- balance: Spells 2 -->\n<!-- /balance -->\n"
        );
        let (text, changed) = splice(&doc, &probe_blocks()).expect("splices");
        assert!(text.starts_with(shown), "{text}");
        assert!(text.contains("~~~md\n<!-- balance: Players 2 -->\n<!-- /balance -->\n~~~\n"));
        assert_eq!(changed, ["Players 1", "Players 2", "Spells 1", "Spells 2"]);
    }

    #[test]
    fn a_table_shifted_to_another_name_is_an_error() {
        // The review's case: the probe adds `**New**` above `**Alpha**` and drops `**Beta**`, so
        // both names still exist but `A 1` now holds a new table above Alpha's prose.
        let doc = "## A\n<!-- balance: A 1 -->\n**Alpha**\n\n| a |\n|---|\n| 1 |\n<!-- /balance -->\n\
            prose about Alpha\n<!-- balance: A 2 -->\n**Beta**\n\n| b |\n|---|\n| 2 |\n\
            <!-- /balance -->\n";
        let probe = "## A\n**New**\n\n| n |\n|---|\n| 0 |\n\n**Alpha**\n\n| a |\n|---|\n| 1 |\n";
        let err = splice(doc, &blocks(probe).expect("cuts")).expect_err("refused");
        assert!(
            err.contains("`A 1`: the document has `**Alpha**`, the probe `**New**`"),
            "{err}"
        );
        assert!(
            err.contains("`A 2`: the document has `**Beta**`, the probe `**Alpha**`"),
            "{err}"
        );
        // A number in a title is data, which tuning may change: not a shift.
        let doc = "## A\n<!-- balance: A 1 -->\nBands 1–16.\n\n| a |\n|---|\n| 1 |\n\
            <!-- /balance -->\n";
        let probe = "## A\nBands 1–20.\n\n| a |\n|---|\n| 1 |\n";
        let (_, changed) = splice(doc, &blocks(probe).expect("cuts")).expect("splices");
        assert_eq!(changed, ["A 1"]);
    }
}
