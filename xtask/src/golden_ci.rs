//! `cargo xtask golden --from-ci`: golden references from CI's Linux update run, for a machine
//! without lavapipe (docs/dev/golden.md "References from a CI run").
//!
//! It starts the update run on a branch (`gh workflow run ci.yml --ref BRANCH -f
//! update_golden=true`) or takes one given with `--run`, waits for it, downloads its
//! `golden-references` artifact under `target/xtask/golden/ci/<run>/`, and compares every image
//! with the working tree's reference by the entry's own tolerance and mask: a table of what is
//! the same, what differs (with the pixels over tolerance, the largest channel delta, and the
//! rectangle the difference lies in, and a diff image beside the download), what is new, and
//! what the run could not capture. Nothing is copied into `tests/golden/` unless `--accept`
//! names the entry, and only from a run named with `--run`: references are updated deliberately,
//! by an agent that has looked at the differences, never silently.

use crate::golden::{Entry, compare, load_manifest};
use crate::pr_assets::REPO;
use crate::{target_dir, workspace_root};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const USAGE: &str = "usage: cargo xtask golden --from-ci [--pr N | --ref BRANCH | --run ID] \
                     [--no-wait] [--accept NAME...]";

/// How long to wait for the dispatched run to be listed, and for any run to finish.
const LIST_TIMEOUT: Duration = Duration::from_secs(120);
const RUN_TIMEOUT: Duration = Duration::from_secs(90 * 60);
const POLL: Duration = Duration::from_secs(20);

/// Where the run comes from.
#[derive(Debug, PartialEq)]
enum Source {
    /// A new update run on this branch (`None`: the checked-out branch).
    Dispatch(Option<String>),
    /// The head branch of this PR.
    Pr(u64),
    /// A run made already.
    Run(u64),
}

#[derive(Debug, PartialEq)]
struct Args {
    source: Source,
    wait: bool,
    accept: Vec<String>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut parsed = Args {
        source: Source::Dispatch(None),
        wait: true,
        accept: Vec::new(),
    };
    let mut sources = 0;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{arg} needs a value\n{USAGE}"))
        };
        let number = |v: String| {
            v.trim_start_matches('#')
                .parse::<u64>()
                .map_err(|_| format!("{arg} takes a number, not `{v}`"))
        };
        match arg.as_str() {
            "--ref" => (parsed.source, sources) = (Source::Dispatch(Some(value()?)), sources + 1),
            "--pr" => (parsed.source, sources) = (Source::Pr(number(value()?)?), sources + 1),
            "--run" => (parsed.source, sources) = (Source::Run(number(value()?)?), sources + 1),
            "--no-wait" => parsed.wait = false,
            "--accept" => {
                parsed.accept.extend(it.by_ref().cloned());
                if parsed.accept.is_empty() {
                    return Err(format!("--accept names the entries to copy in\n{USAGE}"));
                }
            }
            _ => return Err(format!("unknown argument `{arg}`\n{USAGE}")),
        }
    }
    if sources > 1 {
        return Err(format!("give one of --pr, --ref, and --run\n{USAGE}"));
    }
    if !parsed.accept.is_empty() && !matches!(parsed.source, Source::Run(_)) {
        return Err(
            "--accept copies references from a run whose differences were looked at: name it \
             with --run ID (the first --from-ci prints it)"
                .into(),
        );
    }
    Ok(parsed)
}

pub fn run(args: &[String]) -> Result<(), String> {
    let args = parse(args)?;
    let run = match args.source {
        Source::Run(id) => id,
        Source::Pr(n) => dispatch(&pr_branch(n)?)?,
        Source::Dispatch(Some(branch)) => dispatch(&branch)?,
        Source::Dispatch(None) => dispatch(&current_branch()?)?,
    };
    if !wait_for(run, args.wait)? {
        return Ok(());
    }
    let dir = target_dir()?.join(format!("xtask/golden/ci/{run}"));
    let refs = download(run, &dir)?;
    let rows = compare_all(&refs, &dir)?;
    print_table(&rows, &dir);
    if args.accept.is_empty() {
        let changed: Vec<&str> = (rows.iter())
            .filter(|r| r.state.acceptable())
            .map(|r| r.name.as_str())
            .collect();
        if !changed.is_empty() {
            println!(
                "\nLook at each diff and actual image first; copy in only what the change \
                 explains:\n  cargo xtask golden --from-ci --run {run} --accept {}",
                changed.join(" ")
            );
        }
        return Ok(());
    }
    accept(&rows, &refs, &args.accept)
}

/// Runs `gh` in the workspace: its standard output and error on success.
fn gh_both(args: &[&str]) -> Result<(String, String), String> {
    let output = Command::new("gh")
        .current_dir(workspace_root())
        .args(args)
        .output()
        .map_err(|e| format!("failed to run gh (is the GitHub CLI installed?): {e}"))?;
    if output.status.success() {
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        Ok((text(&output.stdout), text(&output.stderr)))
    } else {
        Err(format!(
            "gh {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Runs `gh`: its standard output.
fn gh(args: &[&str]) -> Result<String, String> {
    gh_both(args).map(|(out, _)| out)
}

fn json(args: &[&str]) -> Result<serde_json::Value, String> {
    let text = gh(args)?;
    serde_json::from_str(text.trim()).map_err(|e| format!("gh {}: {e}", args.join(" ")))
}

fn current_branch() -> Result<String, String> {
    let output = Command::new("git")
        .current_dir(workspace_root())
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .map_err(|e| format!("failed to run git: {e}"))?;
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !output.status.success() || branch.is_empty() || branch == "HEAD" {
        return Err("no branch is checked out: name one with --ref or --pr".into());
    }
    Ok(branch)
}

fn pr_branch(n: u64) -> Result<String, String> {
    let pr = json(&[
        "pr",
        "view",
        &n.to_string(),
        "-R",
        REPO,
        "--json",
        "headRefName",
    ])?;
    (pr["headRefName"].as_str())
        .map(str::to_string)
        .ok_or_else(|| format!("PR #{n} has no head branch"))
}

/// The update runs of `branch` GitHub lists now, newest first.
fn dispatched_runs(branch: &str) -> Result<Vec<u64>, String> {
    let list = json(&[
        "run",
        "list",
        "-R",
        REPO,
        "--workflow",
        "ci.yml",
        "--branch",
        branch,
        "--event",
        "workflow_dispatch",
        "--limit",
        "20",
        "--json",
        "databaseId",
    ])?;
    Ok((list.as_array().into_iter().flatten())
        .filter_map(|r| r["databaseId"].as_u64())
        .collect())
}

/// The run id in `gh workflow run`'s answer (`.../actions/runs/ID`), when it gives one.
fn run_in(text: &str) -> Option<u64> {
    let (_, rest) = text.split_once("/actions/runs/")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// Starts the update run on `branch` and returns its id.
fn dispatch(branch: &str) -> Result<u64, String> {
    warn_if_unpushed(branch);
    let before = dispatched_runs(branch)?;
    let (out, err) = gh_both(&[
        "workflow",
        "run",
        "ci.yml",
        "-R",
        REPO,
        "--ref",
        branch,
        "-f",
        "update_golden=true",
    ])?;
    let id = match run_in(&out).or_else(|| run_in(&err)) {
        Some(id) => id,
        // An older gh says only that the event was made: the new run is the one not listed
        // before.
        None => {
            let start = Instant::now();
            loop {
                let new = dispatched_runs(branch)?
                    .into_iter()
                    .find(|id| !before.contains(id));
                if let Some(id) = new {
                    break id;
                }
                if start.elapsed() > LIST_TIMEOUT {
                    return Err(format!(
                        "the update run on {branch} was requested but GitHub lists no new run; \
                         find it with `gh run list --workflow ci.yml --branch {branch}` and pass \
                         --run ID"
                    ));
                }
                std::thread::sleep(Duration::from_secs(3));
            }
        }
    };
    println!(
        "started the golden update run {id} on {branch}: https://github.com/{REPO}/actions/runs/{id}"
    );
    Ok(id)
}

/// A note when the branch checked out here is `branch` but its commit is not what origin has:
/// the run renders origin's.
fn warn_if_unpushed(branch: &str) {
    let rev = |args: &[&str]| {
        Command::new("git")
            .current_dir(workspace_root())
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    if current_branch().ok().as_deref() != Some(branch) {
        return;
    }
    let remote = rev(&["ls-remote", "origin", &format!("refs/heads/{branch}")])
        .and_then(|l| l.split_whitespace().next().map(str::to_string));
    let local = rev(&["rev-parse", "HEAD"]);
    match (remote, local) {
        (None, _) => eprintln!("warning: origin has no branch {branch}: push it first"),
        (Some(r), Some(l)) if r != l => eprintln!(
            "warning: HEAD is {l:.9} but origin's {branch} is {r:.9}: the run renders origin's"
        ),
        _ => {}
    }
}

/// Waits for `run` to finish (or, with `wait` false, only looks): true when it is done.
fn wait_for(run: u64, wait: bool) -> Result<bool, String> {
    let start = Instant::now();
    let mut said = String::new();
    loop {
        let view = json(&[
            "run",
            "view",
            &run.to_string(),
            "-R",
            REPO,
            "--json",
            "status,conclusion,headBranch,headSha",
        ])?;
        let status = view["status"].as_str().unwrap_or("unknown");
        if status == "completed" {
            let conclusion = view["conclusion"].as_str().unwrap_or("unknown");
            let (branch, sha) = (
                view["headBranch"].as_str().unwrap_or("?"),
                view["headSha"].as_str().unwrap_or("?"),
            );
            println!("run {run} on {branch} ({sha:.9}): {conclusion}");
            if conclusion != "success" {
                eprintln!(
                    "warning: the run did not succeed: an entry it could not capture is missing \
                     below (its log: gh run view {run} --log-failed)"
                );
            }
            return Ok(true);
        }
        if !wait {
            println!(
                "run {run} is {status}; when it is done: cargo xtask golden --from-ci --run {run}"
            );
            return Ok(false);
        }
        if start.elapsed() > RUN_TIMEOUT {
            return Err(format!("run {run} is still {status} after {RUN_TIMEOUT:?}"));
        }
        if status != said {
            println!("run {run} is {status}; waiting");
            said = status.to_string();
        }
        std::thread::sleep(POLL);
    }
}

/// Downloads the run's references into `dir/references` (once: a second look at the same run
/// reads the copy) and returns that folder.
fn download(run: u64, dir: &Path) -> Result<PathBuf, String> {
    let refs = dir.join("references");
    let present = std::fs::read_dir(&refs).is_ok_and(|mut d| d.next().is_some());
    if !present {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        let to = refs.to_str().ok_or("non-UTF-8 path")?;
        gh(&[
            "run",
            "download",
            &run.to_string(),
            "-R",
            REPO,
            "-n",
            "golden-references",
            "-D",
            to,
        ])?;
    }
    Ok(refs)
}

#[derive(Debug, PartialEq)]
enum State {
    /// No pixel over the entry's tolerance (masked pixels left out).
    Same,
    /// Some pixels over tolerance; `fails` when more than the entry's budget, as CI would fail.
    Differs {
        pixels: usize,
        share: f64,
        fails: bool,
        max_delta: u8,
        bounds: [u32; 4],
    },
    /// Another size than the reference.
    Size([u32; 2], [u32; 2]),
    /// The entry has no reference in the working tree.
    New,
    /// The run made no image for the entry (its capture failed: see the run's log).
    Missing,
    /// The run made an image no entry names.
    NoEntry,
}

impl State {
    /// Whether `--accept` may copy the run's image in: only when it differs or is new.
    fn acceptable(&self) -> bool {
        matches!(self, State::Differs { .. } | State::Size(..) | State::New)
    }
}

struct Row {
    name: String,
    state: State,
}

fn compare_all(refs: &Path, dir: &Path) -> Result<Vec<Row>, String> {
    let golden = workspace_root().join("tests/golden");
    let manifest = load_manifest(&golden.join("manifest"))?;
    let d = manifest.defaults.unwrap_or_default();
    let mut rows = Vec::new();
    for entry in &manifest.entries {
        let state = compare_one(entry, &d, &golden, refs, dir)?;
        rows.push(Row {
            name: entry.name.clone(),
            state,
        });
    }
    let mut strays: Vec<String> = std::fs::read_dir(refs)
        .map_err(|e| format!("cannot read {}: {e}", refs.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "png"))
        .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
        .filter(|n| !manifest.entries.iter().any(|e| &e.name == n))
        .collect();
    strays.sort();
    rows.extend(strays.into_iter().map(|name| Row {
        name,
        state: State::NoEntry,
    }));
    Ok(rows)
}

fn compare_one(
    entry: &Entry,
    d: &crate::golden::Defaults,
    golden: &Path,
    refs: &Path,
    dir: &Path,
) -> Result<State, String> {
    let name = &entry.name;
    let ci = refs.join(format!("{name}.png"));
    let reference = golden.join(format!("{name}.png"));
    if !ci.exists() {
        return Ok(State::Missing);
    }
    if !reference.exists() {
        return Ok(State::New);
    }
    let open = |p: &Path| {
        image::open(p)
            .map(|i| i.to_rgba8())
            .map_err(|e| format!("{name}: cannot open {}: {e}", p.display()))
    };
    let (ci_img, ref_img) = (open(&ci)?, open(&reference)?);
    if ci_img.dimensions() != ref_img.dimensions() {
        let (a, b) = (ci_img.dimensions(), ref_img.dimensions());
        return Ok(State::Size([a.0, a.1], [b.0, b.1]));
    }
    let tolerance = entry.tolerance.unwrap_or(d.tolerance);
    let budget = entry.max_diff_ratio.unwrap_or(d.max_diff_ratio);
    let (cmp, diff) = compare(&ref_img, &ci_img, tolerance, &entry.mask);
    let Some(bounds) = cmp.bounds else {
        return Ok(State::Same);
    };
    let path = dir.join(format!("{name}.diff.png"));
    diff.save(&path)
        .map_err(|e| format!("{name}: cannot write {}: {e}", path.display()))?;
    let share = cmp.differing as f64 / cmp.total.max(1) as f64;
    Ok(State::Differs {
        pixels: cmp.differing,
        share,
        fails: share > budget,
        max_delta: cmp.max_delta,
        bounds,
    })
}

fn describe(state: &State) -> String {
    match state {
        State::Same => "same".into(),
        State::Differs {
            pixels,
            share,
            fails,
            max_delta,
            bounds: [x0, y0, x1, y1],
        } => format!(
            "DIFFERS  {pixels} px over tolerance ({:.3}%, {}), max delta {max_delta}, in x {x0}..={x1}, y {y0}..={y1}",
            share * 100.0,
            if *fails {
                "fails the check"
            } else {
                "within the budget"
            }
        ),
        State::Size(ci, reference) => format!(
            "SIZE     {}x{} from CI, {}x{} in tests/golden",
            ci[0], ci[1], reference[0], reference[1]
        ),
        State::New => "NEW      no reference in tests/golden".into(),
        State::Missing => "MISSING  the run made no image (its capture failed?)".into(),
        State::NoEntry => "NO ENTRY the run made it, but no manifest entry names it".into(),
    }
}

fn print_table(rows: &[Row], dir: &Path) {
    let width = rows.iter().map(|r| r.name.len()).max().unwrap_or(0);
    for row in rows {
        println!("{:width$}  {}", row.name, describe(&row.state));
    }
    let same = rows.iter().filter(|r| r.state == State::Same).count();
    println!(
        "\n{same} of {} the same; the run's images are in {}, each difference's diff image (red: \
         over tolerance, dark blue: masked) beside them as <name>.diff.png",
        rows.len(),
        dir.join("references").display()
    );
}

/// Copies the named entries' images from the run into `tests/golden/`, after checking every
/// name: each must be an entry whose image differs or is new.
fn accept(rows: &[Row], refs: &Path, names: &[String]) -> Result<(), String> {
    for name in names {
        let Some(row) = rows.iter().find(|r| &r.name == name) else {
            return Err(format!("`{name}` is no golden entry; nothing was copied"));
        };
        if !row.state.acceptable() {
            return Err(format!(
                "`{name}` is {}: only an image that differs or is new is copied in; nothing \
                 was copied",
                describe(&row.state)
                    .split_whitespace()
                    .next()
                    .unwrap_or("?")
                    .to_lowercase()
            ));
        }
    }
    let golden = workspace_root().join("tests/golden");
    for name in names {
        let file = format!("{name}.png");
        std::fs::copy(refs.join(&file), golden.join(&file))
            .map_err(|e| format!("cannot copy {file}: {e}"))?;
        println!("accepted {name} -> tests/golden/{file}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn arguments() {
        let parsed = parse(&args("")).unwrap();
        assert_eq!(parsed.source, Source::Dispatch(None));
        assert!(parsed.wait && parsed.accept.is_empty());
        assert_eq!(parse(&args("--pr #12")).unwrap().source, Source::Pr(12));
        let parsed = parse(&args("--ref b --no-wait")).unwrap();
        assert_eq!(parsed.source, Source::Dispatch(Some("b".into())));
        assert!(!parsed.wait);
        let parsed = parse(&args("--run 7 --accept a b")).unwrap();
        assert_eq!(parsed.source, Source::Run(7));
        assert_eq!(parsed.accept, ["a", "b"]);
        // Accepting needs a run that was looked at; one source only; names to accept.
        assert!(parse(&args("--accept a")).is_err());
        assert!(parse(&args("--pr 1 --accept a")).is_err());
        assert!(parse(&args("--pr 1 --run 2")).is_err());
        assert!(parse(&args("--run 2 --accept")).is_err());
        assert!(parse(&args("--run x")).is_err());
        assert!(parse(&args("--bogus")).is_err());
    }

    #[test]
    fn run_from_the_dispatch_answer() {
        let answer = "✓ Created workflow_dispatch event for ci.yml at b\n\
                      https://github.com/jannef/ascmearc/actions/runs/123456\n";
        assert_eq!(run_in(answer), Some(123456));
        assert_eq!(
            run_in("✓ Created workflow_dispatch event for ci.yml at b"),
            None
        );
    }

    #[test]
    fn only_a_difference_is_accepted() {
        assert!(!State::Same.acceptable());
        assert!(!State::Missing.acceptable());
        assert!(!State::NoEntry.acceptable());
        assert!(State::New.acceptable());
        let differs = State::Differs {
            pixels: 1,
            share: 0.0,
            fails: false,
            max_delta: 9,
            bounds: [0, 0, 0, 0],
        };
        assert!(differs.acceptable());
        let rows = [
            Row {
                name: "a".into(),
                state: State::Same,
            },
            Row {
                name: "b".into(),
                state: differs,
            },
        ];
        let dir = Path::new("/nonexistent");
        let err = accept(&rows, dir, &["b".into(), "a".into()]).unwrap_err();
        assert!(
            err.contains("`a` is same") && err.contains("nothing was copied"),
            "{err}"
        );
        let err = accept(&rows, dir, &["c".into()]).unwrap_err();
        assert!(err.contains("no golden entry"), "{err}");
    }
}
