//! `cargo xtask pr-assets`: pictures for visual review on a PR (`docs/dev/golden.md` "Clips and
//! captures on a PR"). `push` puts files on the orphan branch `pr-assets/<branch>` through the
//! GitHub REST API (`gh api`, the git data API: blobs, a tree, a commit, the ref; no second git
//! repository and no use of the worktree's), checks that each raw URL answers, and prints the
//! markdown that shows them. `prune` deletes the branches whose PR is merged or closed.

use crate::workspace_root;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// The repository the branches go to; the raw URLs name it.
pub(crate) const REPO: &str = "jannef/ascmearc";

/// The prefix of every assets branch.
const PREFIX: &str = "pr-assets/";

const USAGE: &str = "usage: cargo xtask pr-assets push <BRANCH | PR> [FILE...] \
[--table BEFORE AFTER]...\n       cargo xtask pr-assets prune [--merged] [--no-pr] [--yes]";

/// How often, and how far apart, a raw URL is tried before it counts as missing (the CDN can
/// lag a new branch by a few seconds).
const URL_TRIES: u32 = 10;
const URL_WAIT: Duration = Duration::from_secs(3);

/// How many times a `gh api` call that failed transiently (a 5xx, an empty or cut-off answer)
/// is tried again, and the pause before the first retry (doubled for each next one).
const GH_RETRIES: u32 = 2;
const GH_RETRY_WAIT: Duration = Duration::from_secs(2);

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("push") => push(parse_push(&args[1..])?),
        Some("prune") => prune(parse_prune(&args[1..])?),
        _ => Err(USAGE.into()),
    }
}

/// What `push` was asked for.
#[derive(Debug, PartialEq)]
struct Push {
    /// A branch name, or a PR number (`123` or `#123`).
    target: String,
    /// Files shown on their own, in order.
    files: Vec<PathBuf>,
    /// Before and after pairs, one table row each.
    pairs: Vec<(PathBuf, PathBuf)>,
}

fn parse_push(args: &[String]) -> Result<Push, String> {
    let mut it = args.iter();
    let target = match it.next() {
        Some(t) if !t.starts_with("--") => t.clone(),
        _ => return Err(format!("push needs a branch or a PR number\n{USAGE}")),
    };
    let mut push = Push {
        target,
        files: Vec::new(),
        pairs: Vec::new(),
    };
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--table" => match (it.next(), it.next()) {
                (Some(before), Some(after)) => push.pairs.push((before.into(), after.into())),
                _ => return Err(format!("--table needs two files: BEFORE AFTER\n{USAGE}")),
            },
            "-h" | "--help" => return Err(USAGE.into()),
            flag if flag.starts_with("--") => {
                return Err(format!("unknown flag {flag}\n{USAGE}"));
            }
            _ => push.files.push(arg.into()),
        }
    }
    if push.files.is_empty() && push.pairs.is_empty() {
        return Err(format!("push needs at least one file\n{USAGE}"));
    }
    Ok(push)
}

/// The PR number `target` names, if it names one (`123` or `#123`).
fn pr_number(target: &str) -> Option<u64> {
    let digits = target.strip_prefix('#').unwrap_or(target);
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

/// The assets branch's name after `pr-assets/` for the PR branch `branch`: a slash becomes a
/// dash, because a raw URL with a slashed ref after `pr-assets/` is ambiguous (and 404s). The
/// rest must be a name git takes for a ref (`git check-ref-format`) and safe in a URL as it is.
fn assets_name(branch: &str) -> Result<String, String> {
    let name = branch.replace('/', "-");
    if name.is_empty()
        || name.starts_with(['.', '-'])
        || name.ends_with('.')
        || name.ends_with(".lock")
        || name.contains("..")
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(format!(
            "branch {branch:?}: only letters, digits, '.', '_', '-' and '/' make an assets branch"
        ));
    }
    Ok(name)
}

/// The name a file has on the branch: its own, which must be safe in a URL as it is.
fn file_name(path: &Path) -> Result<String, String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("{}: no file name", path.display()))?;
    if name.starts_with('.')
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(format!(
            "{name}: rename it to letters, digits, '.', '_' and '-' (it goes into a URL as it is)"
        ));
    }
    Ok(name.to_string())
}

fn raw_url(assets: &str, file: &str) -> String {
    format!("https://raw.githubusercontent.com/{REPO}/refs/heads/{PREFIX}{assets}/{file}")
}

fn is_image(file: &str) -> bool {
    let lower = file.to_ascii_lowercase();
    [".png", ".gif", ".jpg", ".jpeg", ".webp", ".svg"]
        .iter()
        .any(|e| lower.ends_with(e))
}

/// A caption from a file name: the stem, with dashes, underscores and dots as spaces.
fn caption(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    stem.replace(['-', '_', '.'], " ")
}

/// How a file shows in markdown: an image inline, anything else a link.
fn embed(assets: &str, file: &str) -> String {
    let url = raw_url(assets, file);
    match is_image(file) {
        true => format!("![{}]({url})", caption(file)),
        false => format!("[{file}]({url})"),
    }
}

/// The markdown for `files` on their own and `pairs` as a before/after table, all on the
/// assets branch `assets`.
fn markdown(assets: &str, files: &[String], pairs: &[(String, String)]) -> String {
    let mut out: Vec<String> = files.iter().map(|f| embed(assets, f)).collect();
    if !pairs.is_empty() {
        if !out.is_empty() {
            out.push(String::new());
        }
        out.push("| Before | After |".into());
        out.push("|---|---|".into());
        for (before, after) in pairs {
            let cell = |f: &str| format!("{}<br>{}", caption(f), embed(assets, f));
            out.push(format!("| {} | {} |", cell(before), cell(after)));
        }
    }
    out.join("\n") + "\n"
}

/// Standard base64 with padding, for the blobs' contents (and the sound board's, `sfx/board.rs`).
pub(crate) fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            match i <= chunk.len() {
                true => out.push(ABC[(n >> (18 - 6 * i)) as usize & 63] as char),
                false => out.push('='),
            }
        }
    }
    out
}

/// What `gh api` answered.
enum Gh {
    Ok(Value),
    NotFound,
    /// 422: for a ref, the update was not a fast-forward or the ref already exists.
    Unprocessable(String),
}

/// `gh api` with `args`, the JSON `body` on its standard input when there is one. A transient
/// failure (`transient`) is tried again up to `GH_RETRIES` times. Every call here is safe to
/// repeat: blobs, trees, and commits are content-addressed; a ref moved to the same commit again
/// is unchanged; a ref created twice answers 422, which `push` already treats as a lost race.
fn gh_api(args: &[&str], body: Option<&Value>) -> Result<Gh, String> {
    let mut wait = GH_RETRY_WAIT;
    let mut retries = 0;
    loop {
        match gh_api_once(args, body) {
            Err(e) if retries < GH_RETRIES && e.transient() => {
                retries += 1;
                eprintln!(
                    "pr-assets: GitHub failed transiently ({e}); trying again in {}s \
                     ({retries}/{GH_RETRIES})",
                    wait.as_secs()
                );
                std::thread::sleep(wait);
                wait *= 2;
            }
            other => return other.map_err(|e| e.to_string()),
        }
    }
}

/// A failed `gh api` call: the call, and what went wrong (gh's error output, or ours).
struct GhError {
    call: String,
    detail: String,
}

impl GhError {
    fn new(args: &[&str], detail: impl std::fmt::Display) -> Self {
        GhError {
            call: format!("gh api {}", args.join(" ")),
            detail: detail.to_string(),
        }
    }

    /// Whether the call is worth trying again. Only `detail` is read: the call's path holds the
    /// branch name, which may contain any word.
    fn transient(&self) -> bool {
        transient(&self.detail)
    }
}

impl std::fmt::Display for GhError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}: {}", self.call, self.detail)
    }
}

/// Whether a `gh api` error's detail is worth trying again: a server error (5xx), or an answer
/// that was empty or cut off ("unexpected end of JSON input" from gh, or ours parsing it).
fn transient(error: &str) -> bool {
    let server = (500..600).any(|code| error.contains(&format!("HTTP {code}")));
    server
        || error.contains("unexpected end of JSON input")
        || error.contains("EOF while parsing")
        || error.contains("connection reset")
        || error.contains("timeout")
}

/// One `gh api` call (`gh_api` retries it).
fn gh_api_once(args: &[&str], body: Option<&Value>) -> Result<Gh, GhError> {
    let mut command = Command::new("gh");
    command.arg("api").args(args);
    if body.is_some() {
        command.args(["--input", "-"]);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            GhError::new(
                args,
                format!("failed to run gh (is the GitHub CLI installed?): {e}"),
            )
        })?;
    {
        let mut stdin = child.stdin.take().expect("stdin is piped");
        if let Some(body) = body {
            stdin
                .write_all(body.to_string().as_bytes())
                .map_err(|e| GhError::new(args, e))?;
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|e| GhError::new(args, e))?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        if stderr.contains("HTTP 404") {
            return Ok(Gh::NotFound);
        }
        if stderr.contains("HTTP 422") {
            let e = GhError::new(args, stderr.trim());
            return Ok(Gh::Unprocessable(e.to_string()));
        }
        return Err(GhError::new(args, stderr.trim()));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    match text.trim() {
        "" => Ok(Gh::Ok(Value::Null)),
        t => serde_json::from_str(t)
            .map(Gh::Ok)
            .map_err(|e| GhError::new(args, e)),
    }
}

/// `gh api` that must answer.
fn gh_ok(args: &[&str], body: Option<&Value>) -> Result<Value, String> {
    match gh_api(args, body)? {
        Gh::Ok(v) => Ok(v),
        Gh::NotFound => Err(format!("gh api {}: not found", args.join(" "))),
        Gh::Unprocessable(e) => Err(e),
    }
}

fn str_at<'a>(v: &'a Value, pointer: &str) -> Result<&'a str, String> {
    v.pointer(pointer)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("GitHub's answer has no {pointer}: {v}"))
}

/// The PR branch `target` names: itself, or the head branch of the PR it numbers.
fn pr_branch(target: &str) -> Result<String, String> {
    let Some(n) = pr_number(target) else {
        return Ok(target.to_string());
    };
    let pr = gh_ok(&[&format!("repos/{REPO}/pulls/{n}")], None)?;
    Ok(str_at(&pr, "/head/ref")?.to_string())
}

fn push(p: Push) -> Result<(), String> {
    let branch = pr_branch(&p.target)?;
    let assets = assets_name(&branch)?;
    let mut files: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut add = |path: &PathBuf| -> Result<String, String> {
        let name = file_name(path)?;
        let full = workspace_root().join(path);
        match files.insert(name.clone(), full.clone()) {
            Some(other) if other != full => Err(format!(
                "two files are named {name}: {} and {}",
                other.display(),
                full.display()
            )),
            _ => Ok(name),
        }
    };
    let alone = p
        .files
        .iter()
        .map(&mut add)
        .collect::<Result<Vec<_>, _>>()?;
    let pairs = (p.pairs.iter())
        .map(|(b, a)| Ok((add(b)?, add(a)?)))
        .collect::<Result<Vec<_>, String>>()?;

    let mut entries = Vec::new();
    for (name, path) in &files {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let body = json!({ "content": base64(&bytes), "encoding": "base64" });
        let blob = gh_ok(&[&format!("repos/{REPO}/git/blobs")], Some(&body))?;
        let sha = str_at(&blob, "/sha")?;
        entries.push(json!({ "path": name, "mode": "100644", "type": "blob", "sha": sha }));
    }
    let names: Vec<&str> = files.keys().map(String::as_str).collect();
    let message = format!("Assets for {branch}: {}", names.join(", "));
    // Another push to the same branch between reading its tip and moving it loses this one the
    // race (422): read the new tip and commit on it once more.
    if let Err(lost) = commit_files(&assets, &entries, &message, true)? {
        eprintln!("pr-assets: {PREFIX}{assets} moved meanwhile; trying again on its new tip");
        if let Err(again) = commit_files(&assets, &entries, &message, false)? {
            return Err(format!(
                "{PREFIX}{assets} moved twice under this push (another push to it at the same \
                 time?); run it again. First: {lost}. Then: {again}"
            ));
        }
    }
    eprintln!("pr-assets: {} file(s) on {PREFIX}{assets}", files.len());

    for name in files.keys() {
        check_url(&raw_url(&assets, name))?;
    }
    print!("{}", markdown(&assets, &alone, &pairs));
    Ok(())
}

/// Commits the blobs `entries` on the tip of `pr-assets/<assets>` (or as its first commit) and
/// moves the branch there, naming the files it replaces when `report`. `Ok(Err(_))` is a lost
/// race: the branch moved, or was made, meanwhile.
fn commit_files(
    assets: &str,
    entries: &[Value],
    message: &str,
    report: bool,
) -> Result<Result<(), String>, String> {
    let ref_path = format!("repos/{REPO}/git/ref/heads/{PREFIX}{assets}");
    let parent = match gh_api(&[&ref_path], None)? {
        Gh::Ok(r) => Some(str_at(&r, "/object/sha")?.to_string()),
        Gh::NotFound => None,
        Gh::Unprocessable(e) => return Err(e),
    };
    let base_tree = match &parent {
        Some(sha) => {
            let commit = gh_ok(&[&format!("repos/{REPO}/git/commits/{sha}")], None)?;
            let tree = str_at(&commit, "/tree/sha")?.to_string();
            if report {
                let listing = gh_ok(&[&format!("repos/{REPO}/git/trees/{tree}")], None)?;
                let ours: Vec<&str> = entries.iter().filter_map(|e| e["path"].as_str()).collect();
                for name in (listing["tree"].as_array().into_iter().flatten())
                    .filter_map(|e| e["path"].as_str())
                    .filter(|n| ours.contains(n))
                {
                    eprintln!(
                        "pr-assets: replacing {name}; raw.githubusercontent.com may show the old \
                         one for a few minutes (a new name shows at once)"
                    );
                }
            }
            Some(tree)
        }
        None => None,
    };
    let mut tree_body = json!({ "tree": entries });
    if let Some(base) = &base_tree {
        tree_body["base_tree"] = json!(base);
    }
    let tree = gh_ok(&[&format!("repos/{REPO}/git/trees")], Some(&tree_body))?;
    let commit_body = json!({
        "message": message,
        "tree": str_at(&tree, "/sha")?,
        "parents": parent.iter().collect::<Vec<_>>(),
    });
    let commit = gh_ok(&[&format!("repos/{REPO}/git/commits")], Some(&commit_body))?;
    let sha = str_at(&commit, "/sha")?;
    let moved = match parent {
        Some(_) => gh_api(
            &[
                "-X",
                "PATCH",
                &format!("repos/{REPO}/git/refs/heads/{PREFIX}{assets}"),
            ],
            Some(&json!({ "sha": sha })),
        )?,
        None => gh_api(
            &[&format!("repos/{REPO}/git/refs")],
            Some(&json!({ "ref": format!("refs/heads/{PREFIX}{assets}"), "sha": sha })),
        )?,
    };
    match moved {
        Gh::Ok(_) => Ok(Ok(())),
        Gh::Unprocessable(e) => Ok(Err(e)),
        Gh::NotFound => Err(format!("{PREFIX}{assets}: not found when moving it")),
    }
}

/// Waits for `url` to answer 200.
fn check_url(url: &str) -> Result<(), String> {
    let mut last = String::new();
    for attempt in 0..URL_TRIES {
        if attempt > 0 {
            std::thread::sleep(URL_WAIT);
        }
        let output = Command::new("curl")
            .args(["-sIo", "/dev/null", "-w", "%{http_code}", url])
            .output()
            .map_err(|e| format!("failed to run curl: {e}"))?;
        last = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if last == "200" {
            return Ok(());
        }
    }
    Err(format!("{url} answered {last} after {URL_TRIES} tries"))
}

/// What `prune` was asked for.
#[derive(Debug, PartialEq, Default)]
struct Prune {
    /// Only the branches whose PR was merged (not those closed unmerged).
    merged_only: bool,
    /// Also the branches no PR is found for.
    no_pr: bool,
    /// Delete them; without it, only list.
    yes: bool,
}

fn parse_prune(args: &[String]) -> Result<Prune, String> {
    let mut p = Prune::default();
    for arg in args {
        match arg.as_str() {
            "--merged" => p.merged_only = true,
            "--no-pr" => p.no_pr = true,
            "--yes" => p.yes = true,
            _ => return Err(format!("unknown argument {arg}\n{USAGE}")),
        }
    }
    Ok(p)
}

/// Where an assets branch's PR is.
#[derive(Debug, PartialEq, Clone, Copy)]
enum PrState {
    Open,
    Merged,
    Closed,
    None,
}

impl PrState {
    /// The state of a branch with PRs in `states` (each open, and merged): an open one keeps
    /// it, then a merged one counts before a closed one.
    fn of(states: &[(bool, bool)]) -> Self {
        if states.iter().any(|(open, _)| *open) {
            PrState::Open
        } else if states.iter().any(|(_, merged)| *merged) {
            PrState::Merged
        } else if states.is_empty() {
            PrState::None
        } else {
            PrState::Closed
        }
    }

    fn label(self) -> &'static str {
        match self {
            PrState::Open => "open",
            PrState::Merged => "merged",
            PrState::Closed => "closed",
            PrState::None => "no PR",
        }
    }

    fn stale(self, p: &Prune) -> bool {
        match self {
            PrState::Open => false,
            PrState::Merged => true,
            PrState::Closed => !p.merged_only,
            PrState::None => p.no_pr,
        }
    }
}

/// Splits assets branch names into those `push` could have made (so safe in a query and a
/// DELETE path) and the rest, which `prune` leaves alone.
fn pushable(names: Vec<String>) -> (Vec<String>, Vec<String>) {
    names
        .into_iter()
        .partition(|n| assets_name(n).as_deref() == Ok(n.as_str()))
}

fn prune(p: Prune) -> Result<(), String> {
    let refs = gh_ok(
        &[&format!(
            "repos/{REPO}/git/matching-refs/heads/{PREFIX}?per_page=100"
        )],
        None,
    )?;
    let names: Vec<String> = (refs.as_array().into_iter().flatten())
        .filter_map(|r| r["ref"].as_str())
        .filter_map(|r| r.strip_prefix("refs/heads/pr-assets/"))
        .map(String::from)
        .collect();
    let (names, odd) = pushable(names);
    for name in &odd {
        println!("{PREFIX}{name}\tskipped: push never makes this name; delete it by hand if stale");
    }
    let owner = REPO.split('/').next().expect("REPO is owner/name");
    let mut stale = Vec::new();
    for name in &names {
        let pulls = gh_ok(
            &[&format!(
                "repos/{REPO}/pulls?state=all&per_page=100&head={owner}:{name}"
            )],
            None,
        )?;
        let prs: Vec<(u64, bool, bool)> = (pulls.as_array().into_iter().flatten())
            .map(|pr| {
                (
                    pr["number"].as_u64().unwrap_or(0),
                    pr["state"] == "open",
                    !pr["merged_at"].is_null(),
                )
            })
            .collect();
        let state = PrState::of(&prs.iter().map(|p| (p.1, p.2)).collect::<Vec<_>>());
        let numbers: Vec<String> = prs.iter().map(|p| format!("#{}", p.0)).collect();
        let verdict = if state.stale(&p) { "stale" } else { "kept" };
        println!(
            "{PREFIX}{name}\t{}\t{}\t{verdict}",
            state.label(),
            numbers.join(" ")
        );
        if state.stale(&p) {
            stale.push(name);
        }
    }
    if !p.yes {
        println!(
            "{} of {} branch(es) stale; run again with --yes to delete them",
            stale.len(),
            names.len()
        );
        return Ok(());
    }
    for name in &stale {
        gh_ok(
            &[
                "-X",
                "DELETE",
                &format!("repos/{REPO}/git/refs/heads/{PREFIX}{name}"),
            ],
            None,
        )?;
        println!("deleted {PREFIX}{name}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn push_arguments() {
        let p = parse_push(&args("my-branch a.png --table b.png c.png d.gif")).unwrap();
        assert_eq!(p.target, "my-branch");
        assert_eq!(p.files, [PathBuf::from("a.png"), "d.gif".into()]);
        assert_eq!(p.pairs, [("b.png".into(), "c.png".into())]);
        assert!(parse_push(&args("my-branch")).is_err());
        assert!(parse_push(&args("my-branch --table b.png")).is_err());
        assert!(parse_push(&args("--table a.png b.png")).is_err());
        assert!(parse_push(&args("b a.png --wat")).is_err());
    }

    #[test]
    fn prs_and_branches() {
        assert_eq!(pr_number("2280"), Some(2280));
        assert_eq!(pr_number("#2280"), Some(2280));
        assert_eq!(pr_number("fx-2280"), None);
        assert_eq!(pr_number("#"), None);
        assert_eq!(assets_name("xtask-pr-assets").unwrap(), "xtask-pr-assets");
        assert_eq!(assets_name("feature/fx.v2").unwrap(), "feature-fx.v2");
        for bad in [
            "", "-x", ".x", "x.", "a/b.", "a..b", "a b", "x.lock", "ä", "a~1", "a@{1",
        ] {
            assert!(assets_name(bad).is_err(), "{bad}");
        }
        assert!(file_name(Path::new("target/x/before-1.png")).is_ok());
        assert!(file_name(Path::new("a b.png")).is_err());
        assert!(file_name(Path::new(".hidden")).is_err());
    }

    #[test]
    fn markdown_inline_and_table() {
        let md = markdown(
            "fx",
            &[
                "fireball_clip.gif".into(),
                "notes.txt".into(),
                "a.strip.png".into(),
            ],
            &[("glow-before.png".into(), "glow-after.png".into())],
        );
        let raw = "https://raw.githubusercontent.com/jannef/ascmearc/refs/heads/pr-assets/fx";
        assert_eq!(
            md,
            format!(
                "![fireball clip]({raw}/fireball_clip.gif)\n\
                 [notes.txt]({raw}/notes.txt)\n\
                 ![a strip]({raw}/a.strip.png)\n\
                 \n\
                 | Before | After |\n\
                 |---|---|\n\
                 | glow before<br>![glow before]({raw}/glow-before.png) \
                 | glow after<br>![glow after]({raw}/glow-after.png) |\n"
            )
        );
        assert_eq!(
            markdown("fx", &[], &[("a.png".into(), "b.png".into())])
                .lines()
                .next(),
            Some("| Before | After |")
        );
    }

    #[test]
    fn transient_errors_are_tried_again() {
        let ref_path = ["repos/x/git/ref/heads/pr-assets/fx"];
        let error = |detail: &str| GhError::new(&ref_path, detail);
        assert!(error("HTTP 502: Bad Gateway").transient());
        assert!(error("HTTP 500").transient());
        assert!(error("unexpected end of JSON input").transient());
        assert!(error("EOF while parsing a value at line 1 column 0").transient());
        assert!(!error("HTTP 401: Bad credentials").transient());
        assert!(!error("HTTP 403: Forbidden").transient());
        assert!(!error("HTTP 409: Git Repository is empty.").transient());
        assert_eq!(
            error("HTTP 401: Bad credentials").to_string(),
            "gh api repos/x/git/ref/heads/pr-assets/fx: HTTP 401: Bad credentials"
        );
    }

    #[test]
    fn only_the_error_is_read_not_the_call() {
        // A branch whose name holds a transient word, or a 5xx status, in the call's path.
        for branch in ["fix-timeout", "HTTP 503", "connection reset"] {
            let path = format!("repos/x/git/ref/heads/pr-assets/{branch}");
            let error = GhError::new(&[path.as_str()], "HTTP 401: Bad credentials");
            assert!(!error.transient(), "{error}");
        }
    }

    #[test]
    fn base64_matches_the_standard() {
        for (input, out) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(input.as_bytes()), out);
        }
        assert_eq!(base64(&[0xff, 0xfe, 0x00]), "//4A");
    }

    #[test]
    fn prune_states() {
        assert_eq!(PrState::of(&[]), PrState::None);
        assert_eq!(PrState::of(&[(false, true), (true, false)]), PrState::Open);
        assert_eq!(
            PrState::of(&[(false, false), (false, true)]),
            PrState::Merged
        );
        assert_eq!(PrState::of(&[(false, false)]), PrState::Closed);
        let default = Prune::default();
        let merged = parse_prune(&args("--merged")).unwrap();
        let no_pr = parse_prune(&args("--no-pr --yes")).unwrap();
        assert!(no_pr.yes && !default.yes);
        assert!(PrState::Closed.stale(&default) && !PrState::Closed.stale(&merged));
        assert!(PrState::Merged.stale(&merged));
        assert!(!PrState::Open.stale(&no_pr));
        assert!(!PrState::None.stale(&default) && PrState::None.stale(&no_pr));
        assert!(parse_prune(&args("--all")).is_err());
        let (kept, odd) = pushable(args("fx-2280 a/b x. a&b=c %20 ok.v2"));
        assert_eq!(kept, args("fx-2280 ok.v2"));
        assert_eq!(odd, args("a/b x. a&b=c %20"));
    }
}
