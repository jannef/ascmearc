//! Part of `cargo xtask hygiene` (`hygiene.rs`): the everyday commands share one build of
//! ascmearc-simulation (`docs/dev/merging.md` "One build of ascmearc-simulation"). Read from
//! Cargo's unit graph, the units a command would build, so nothing is compiled.

use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// The first is the one the others are held to.
const COMMANDS: &[&str] = &[
    "test --workspace",
    "test -p ascmearc-simulation",
    "test -p ascmearc",
    "test -p xtask",
    "build -p xtask",
    "build -p ascmearc-cli --features showcase",
    "build -p ascmearc-app --features showcase",
    "build -p ascmearc-tui --features showcase",
];

/// Each command that builds an ascmearc-simulation of its own, with the features to pin.
pub fn check(root: &Path) -> Result<Vec<String>, String> {
    let shared = core_builds(root, COMMANDS[0])?;
    let known: BTreeSet<&str> = shared.iter().flat_map(|build| build.lines()).collect();
    let mut problems = Vec::new();
    for command in &COMMANDS[1..] {
        for own in core_builds(root, command)?.difference(&shared) {
            let mut problem = format!(
                "`cargo {command}` builds an ascmearc-simulation of its own: in crates/workspace-hack/Cargo.toml, give each crate below the features `cargo {}` has (after \"there\")",
                COMMANDS[0]
            );
            for line in own.lines().filter(|line| !known.contains(line)) {
                let package = line.split('[').next().unwrap_or(line);
                let there = known.iter().filter(|k| k.starts_with(package));
                problem += &format!("\n    {line}, there {:?}", there.collect::<Vec<_>>());
            }
            problems.push(problem);
        }
    }
    Ok(problems)
}

/// Every build of ascmearc-simulation `command` makes (the library's, its tests'), each as the
/// lines `package [features] profile` of all it is built from.
fn core_builds(root: &Path, command: &str) -> Result<BTreeSet<String>, String> {
    let output = Command::new(env!("CARGO"))
        .current_dir(root)
        // The unit graph is unstable output; the toolchain stays the pinned one.
        .env("RUSTC_BOOTSTRAP", "1")
        .args(command.split(' '))
        .args(["--locked", "--unit-graph", "-Zunstable-options"])
        .output()
        .map_err(|e| format!("failed to run cargo {command}: {e}"))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(format!("cargo {command} --unit-graph failed: {error}"));
    }
    let graph: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let units = graph["units"].as_array().ok_or("no units in the graph")?;
    let core =
        |unit: &Value| unit["target"]["name"] == "ascmearc_simulation" && unit["mode"] != "doctest";
    Ok((units.iter().enumerate())
        .filter(|(_, unit)| core(unit))
        .map(|(i, _)| tree(units, i))
        .collect())
}

/// The sorted lines of the unit at `root` and of every unit below it.
fn tree(units: &[Value], root: usize) -> String {
    let (mut seen, mut next) = (BTreeSet::from([root]), vec![root]);
    while let Some(i) = next.pop() {
        for dep in units[i]["dependencies"].as_array().into_iter().flatten() {
            let index = dep["index"].as_u64().unwrap_or_default() as usize;
            if seen.insert(index) {
                next.push(index);
            }
        }
    }
    let line = |i: &usize| {
        let (unit, profile) = (&units[*i], &units[*i]["profile"]);
        let package = unit["pkg_id"].as_str().unwrap_or_default();
        format!(
            "{} {} {} opt {} debug {}",
            package.rsplit('/').next().unwrap_or(package),
            unit["mode"].as_str().unwrap_or_default(),
            unit["features"],
            profile["opt_level"],
            profile["debuginfo"]
        )
    };
    let lines: BTreeSet<String> = seen.iter().map(line).collect();
    lines.into_iter().collect::<Vec<_>>().join("\n")
}
