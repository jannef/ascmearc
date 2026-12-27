// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! `cargo xtask <command>` — developer automation.
//!
//! Commands:
//! - `docs-check`: every code path CLAUDE.md, `spec/`, and `docs/dev/` name exists (`docs_check.rs`).
//! - `smoke`: run the game with `--capture` and check that something was rendered.
//! - `clip [--scenario NAME | --replay FILE] [--actions TEXT] [--from S] [--to S] ...`: record a
//!   short animated GIF of the game for visual review (`clip.rs`).
//! - `tui-capture [--scenario NAME | --replay FILE] [--actions TEXT] [--check] ...` (Linux,
//!   macOS): the terminal host's screen, read through a real pseudo-terminal, as a PNG and as
//!   text (`tui_capture.rs`).
//! - `pr-assets push <BRANCH | PR> FILE... [--table BEFORE AFTER]...`, `pr-assets prune
//!   [--merged] [--no-pr] [--yes]`: put pictures for a PR on its `pr-assets/` branch and print
//!   their markdown; delete the branches of merged and closed PRs (`pr_assets.rs`).
//! - `web`: build the WebGPU site into `target/web` (needs `wasm-bindgen-cli`, see
//!   CLAUDE.md).
//! - `web-smoke [--lang CODE] [CHROME]`: load `target/web`
//!   in headless Chromium, start a run (shown in language CODE), play, reload and resume it,
//!   screenshot it (`xtask/web-smoke.mjs`).
//! - `window-smoke` (Linux): the game in a real window on an Xvfb of its own, driven by
//!   `xdotool`: keys, a resize, the close button, a resume, SIGTERM (`window_smoke.rs`).
//! - `engine-web`, `engine-web-smoke [CHROME]`: build the engine's web host with a stand-in
//!   client into `target/engine-web`, and check it in headless Chromium (`engine_web.rs`).
//! - `abc-oracle [--check]`: abcjs's notes for the ABC corpus and the game's pieces, the
//!   oracle the expander is compared with (needs Node.js; `abc_oracle.rs`, docs/dev/music.md).
//! - `balance [--seeds N] [--only TEXT] [--strict]`: the balance probes, named scenarios run over
//!   seeds 1 to N and compared with their expected ranges; a local report, never run by CI
//!   (`balance/mod.rs`, docs/dev/balance.md); `balance duel OLD=NEW...` sets creatures on each other.
//! - `music [PIECE.abc...] [--midi] [--dump] [--wav] [--rate HZ] [--seconds S]`: compile the
//!   game's pieces (or the named ones), print their event lists, export them as `.mid`, and
//!   render them to `.wav`, into `target/music` (`music.rs`, docs/dev/music.md).
//! - `sung [ID...] [--check]`: the pieces' sung lines as singers' scores on the orchestra's clock, into
//!   `target/sung` (`music_sung.rs`).
//! - `fuzz <abc | timed> [--minutes N]`: libFuzzer on the ABC parser, seeded with its corpus,
//!   or on the timed score's build, seeded with packed pieces (needs a nightly toolchain and
//!   `cargo-fuzz`; `fuzz.rs`, docs/dev/music.md).
//! - `licenses [--check]`: regenerate `THIRD_PARTY_LICENSES.html` (needs `cargo-about`).
//! - `msrv [--install]`: each library crate builds on the `rust-version` its manifest declares
//!   (needs rustup; `--install` installs a missing toolchain; `msrv.rs`).
//! - `no-std [--install]`: each library crate builds without the standard library, for a target
//!   that has none (needs rustup; `--install` adds the target; `no_std.rs`).
//! - `golden [--update | --local]`: compare headless captures with `tests/golden/*.png`, a
//!   local check of visual changes (CI runs none: docs/dev/golden.md).
//! - `hygiene`: no merge-conflict markers or backup files (`*.orig`, `*-e`, ...) are tracked
//!   (`hygiene.rs`).
//! - `icon [--out DIR]`: the app icon's files into `target/icon` (every size as a PNG, a sheet
//!   of them, `AppIcon.icns`, `ascmearc.ico`, the page's icons), drawn from
//!   `assets/icon.toml` (`icon.rs`, `crates/ascmearc-icon/src/lib.rs`).
//! - `mac-app [--version V] [--out DIR]`: `Ascmearc.app` around the release build, as the
//!   Release workflow ships it (`icon.rs`).
//! - `lang [--check | --stamp CODE | --forms fi [WORD...] | --suggest fi <KOTUS_XML> [WORD...]]`:
//!   check the language files against English, write their `of` hashes, or the Finnish
//!   translator's tools: every form of every lexicon word, Kotus classes for unclassed words
//!   (`lang.rs`).
//! - `style ID [--gens N]`: train the net of a cave style, write its weights as data, and show a
//!   floor of it beside the one that ships (`style.rs`; a release build is much faster).
//! - `voice <test | score | why | time | train | simplify | apart | numbers | excerpts | phrase> ...`: fit a singer's numbers to recordings of
//!   real singers (`voice/mod.rs`).
//! - `sfx [ID...] [--from PATH] [--out DIR] [--rate HZ] [--sheet] [--board] [--check]`: render
//!   sounds with the synthesiser into `target/sfx`: WAVs, sheets, one page that plays them
//!   all; or check that every sound renders (`sfx/mod.rs`).
//! - `wiki [--build | --check-links]`: write the player wiki's generated tables (`--build`: run
//!   mdBook; `--check-links`: also check every link and anchor in the built book).
//! - `bench-frames`: release-mode frame-time measurement of offscreen captures (the hub, with
//!   flicker on and off, the vast level, fifty glowing actors, `bench_glow.rs`, heavy rain, and
//!   a big grass fire with and without its burn mask).
//! - `bench-turns [ROW...]`: release-mode turn-time table for the hub, the vast level, and the
//!   rest (`bench.rs`); rows named by label run alone.
//! - `voice-bench [NODES]`: what a voice of the networks costs, in release
//!   (`voice_bench.rs`).
//!
//! `target/` above is Cargo's target directory, wherever it is ([`target_dir`]): build output
//! is looked for there and xtask's own output (`xtask/`, `web/`, `engine-web/`) goes there too.

// Linked only to pin dependency features (crates/workspace-hack); named here so the
// `unused_dependencies` lint knows it is meant.
use workspace_hack as _;

mod abc_oracle;
mod balance;
mod bench;
mod bench_glow;
mod clip;
mod docs_check;
mod engine_web;
mod fuzz;
mod golden;
mod hygiene;
mod icon;
mod lang;
#[cfg(test)]
mod library_tests;
mod licence_files;
mod licenses;
mod msrv;
mod music;
mod music_album;
mod music_bench;
mod music_check;
mod music_compare;
mod music_sung;
mod music_surround;
mod no_std;
mod one_build;
mod pr_assets;
mod sfx;
mod spell_glow;
mod style;
#[cfg(unix)]
mod tui_capture;
mod voice;
mod voice_bench;
mod wasm_check;
mod web_audio;
mod wiki;
mod window_smoke;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::OnceLock;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("docs-check") => docs_check::run(),
        Some("clip") => clip::run(&args[1..]),
        Some("pr-assets") => pr_assets::run(&args[1..]),
        #[cfg(unix)]
        Some("tui-capture") => tui_capture::run(&args[1..]),
        #[cfg(not(unix))]
        Some("tui-capture") => {
            Err("tui-capture runs on Linux and macOS: it needs a Unix pseudo-terminal".into())
        }
        Some("smoke") => smoke(),
        Some("web") => web(),
        Some("web-smoke") => web_smoke(&args[1..]),
        Some("window-smoke") => window_smoke::run(),
        Some("engine-web") => engine_web::build(),
        Some("engine-web-smoke") => engine_web::smoke(args.get(1)),
        Some("abc-oracle") => abc_oracle::run(&args[1..]),
        Some("balance") => balance::run(&args[1..]),
        Some("music") => music::run(&args[1..]),
        Some("sung") => music_sung::run(&args[1..]),
        Some("fuzz") => fuzz::run(&args[1..]),
        Some("licenses") => licenses::run(args.get(1).is_some_and(|a| a == "--check")),
        Some("msrv") => msrv::run(&args[1..]),
        Some("no-std") => no_std::run(&args[1..]),
        Some("golden") => golden::parse_mode(&args[1..]).and_then(golden::run),
        Some("hygiene") => hygiene::run(),
        Some("icon") => icon::run(&args[1..]),
        Some("mac-app") => icon::mac_app(&args[1..]),
        Some("lang") => lang::parse_mode(&args[1..]).and_then(lang::run),
        Some("style") => style::run(&args[1..]),
        Some("voice") => voice::run(&args[1..]),
        Some("sfx") => sfx::run(&args[1..]),
        Some("wiki") => wiki::parse_mode(&args[1..]).and_then(wiki::run),
        Some("bench-turns") => bench_turns(&args[1..]),
        Some("bench-frames") => bench::frames(args.get(1).map_or("2560x1440", String::as_str)),
        Some("voice-bench") => voice_bench::run(&args[1..]),
        _ => {
            eprintln!(
                "usage: cargo xtask <docs-check | smoke | clip [FLAGS] | pr-assets <push BRANCH|PR FILE... | prune> | tui-capture [FLAGS] | web | web-smoke [--lang CODE] [CHROME] | window-smoke | engine-web | engine-web-smoke [CHROME] | abc-oracle [--check] | balance [--seeds N] [--only TEXT] [--strict] | balance duel OLD=NEW... [--seeds N] [--as SPEC[:SPELL]] [--creatures DIR] [--content-dir DIR] | music [PIECE.abc...] [--midi] [--dump] [--wav] [--rate HZ] [--seconds S] | sung [ID...] [--check] | fuzz <abc | timed> [--minutes N] | licenses [--check] | msrv [--install] | no-std [--install] | golden [--update | --local] | hygiene | icon [--out DIR] | mac-app [--version V] [--out DIR] | lang [--check] [--strict CODE] [--stamp CODE [--restamp]] [--forms fi [WORD...]] [--suggest fi <KOTUS_XML> [WORD...]] | style ID [--gens N] | voice <test | score | why | time | train | apart | numbers | excerpts | phrase> ... | sfx [ID...] [--from PATH] [--out DIR] [--rate HZ] [--sheet] [--board] [--check] | wiki [--build | --check-links] | bench-turns [ROW...] | bench-frames [WxH] | voice-bench [NODES]>"
            );
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("xtask: {err}");
            ExitCode::FAILURE
        }
    }
}

pub(crate) fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace root")
        .to_path_buf()
}

/// Cargo's target directory: `CARGO_TARGET_DIR` when it is set (a relative one taken from the
/// workspace root, where every cargo command xtask runs starts), else `cargo metadata`'s
/// `target_directory` (`target/`, or a cargo config's `build.target-dir`). The one place xtask
/// learns where build output is.
pub(crate) fn target_dir() -> Result<PathBuf, String> {
    static DIR: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    DIR.get_or_init(|| match std::env::var_os("CARGO_TARGET_DIR") {
        Some(dir) if !dir.is_empty() => Ok(workspace_root().join(dir)),
        _ => metadata_target_dir(),
    })
    .clone()
}

fn metadata_target_dir() -> Result<PathBuf, String> {
    cargo_metadata()?["target_directory"]
        .as_str()
        .map(PathBuf::from)
        .ok_or_else(|| "cargo metadata has no target_directory".into())
}

/// The workspace's `cargo metadata` (its members only).
pub(crate) fn cargo_metadata() -> Result<serde_json::Value, String> {
    let output = Command::new(env!("CARGO"))
        .current_dir(workspace_root())
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
        .map_err(|e| format!("failed to run cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo metadata failed: {}", output.status));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("cannot read cargo metadata: {e}"))
}

/// Runs `command` to its end: an error if it cannot start or fails, `what` naming it.
pub(crate) fn run(command: &mut Command, what: &str) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|e| format!("failed to run {what}: {e}"))?;
    if !status.success() {
        return Err(format!("{what} failed: {status}"));
    }
    Ok(())
}

/// Writes `bytes` to `path`, making its folder first if it has none.
pub(crate) fn write_file(path: &Path, bytes: impl AsRef<[u8]>) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Runs the game binary with the given arguments (debug profile, with the test world). The
/// game opens a window unless the arguments ask for a capture or a clip, so it is only ever
/// run here with `--capture` or `--clip`.
pub(crate) fn run_game(extra: &[&str]) -> Result<(), String> {
    if !extra.iter().any(|a| ["--capture", "--clip"].contains(a)) {
        return Err("the game is run only with --capture or --clip: it would open a window".into());
    }
    let status = Command::new(env!("CARGO"))
        .current_dir(workspace_root())
        .args(["run", "--quiet", "--package", GAME])
        .args(["--features", "showcase", "--"])
        .args(extra)
        .status()
        .map_err(|e| format!("failed to run cargo: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("game exited with {status}"))
    }
}

/// Frames the smoke capture waits before its screenshot, per attempt. The game's default was too
/// few on a loaded CI runner with software Vulkan: the capture came out all clear color. The
/// first attempt waits as long as the golden captures do (`capture_after_frames` in
/// `tests/golden/manifest/defaults.toml`); a flat result is retried once with
/// a much longer wait. A renderer that draws nothing still fails both.
const SMOKE_CAPTURE_FRAMES: [u32; 2] = [60, 600];

fn smoke() -> Result<(), String> {
    let out = target_dir()?.join("xtask/smoke.png");
    let out_str = out.to_str().ok_or("non-UTF-8 path")?;
    for (attempt, frames) in SMOKE_CAPTURE_FRAMES.into_iter().enumerate() {
        let _ = std::fs::remove_file(&out);
        let frames = frames.to_string();
        run_game(&[
            "--window",
            "640x360",
            "--scale",
            "1",
            "--capture-after-frames",
            &frames,
            "--capture",
            out_str,
        ])?;
        let img = image::open(&out)
            .map_err(|e| format!("cannot open {}: {e}", out.display()))?
            .to_rgb8();
        if !is_flat(&img) {
            println!(
                "smoke ok: {} ({}x{}, after {frames} frames)",
                out.display(),
                img.width(),
                img.height()
            );
            return Ok(());
        }
        if attempt + 1 < SMOKE_CAPTURE_FRAMES.len() {
            eprintln!(
                "xtask: smoke capture after {frames} frames is a single flat color; \
                 retrying with a longer wait"
            );
        }
    }
    Err("smoke capture is a single flat color; nothing was rendered".into())
}

/// Whether every pixel of the image has the same color (nothing but the clear color drawn).
fn is_flat(img: &image::RgbImage) -> bool {
    let first = *img.get_pixel(0, 0);
    img.pixels().all(|p| *p == first)
}

/// The `wasm-bindgen` crate version pinned in `Cargo.lock`; the CLI must match it exactly.
fn locked_wasm_bindgen_version() -> Result<String, String> {
    let lock = std::fs::read_to_string(workspace_root().join("Cargo.lock"))
        .map_err(|e| format!("cannot read Cargo.lock: {e}"))?;
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line == "name = \"wasm-bindgen\"" {
            let version = lines.next().unwrap_or_default();
            return version
                .strip_prefix("version = \"")
                .and_then(|v| v.strip_suffix('"'))
                .map(str::to_owned)
                .ok_or_else(|| "malformed wasm-bindgen entry in Cargo.lock".into());
        }
    }
    Err("wasm-bindgen is not in Cargo.lock".into())
}

/// Fails unless the installed `wasm-bindgen` CLI is the version of the crate in `Cargo.lock`.
pub(crate) fn require_wasm_bindgen() -> Result<(), String> {
    let version = locked_wasm_bindgen_version()?;
    let installed = Command::new("wasm-bindgen")
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default();
    if installed.split_whitespace().nth(1) != Some(version.as_str()) {
        return Err(format!(
            "wasm-bindgen-cli {version} is required (found: {}). Install it with:\n  \
             cargo install wasm-bindgen-cli --version {version} --locked",
            if installed.is_empty() {
                "not installed"
            } else {
                installed.trim()
            },
        ));
    }
    Ok(())
}

/// Runs `wasm-bindgen` on a built module: the page's `<name>.js` and `<name>_bg.wasm` in `out`.
pub(crate) fn bindgen(wasm: &Path, out: &Path, name: &str) -> Result<(), String> {
    crate::run(
        Command::new("wasm-bindgen")
            .current_dir(workspace_root())
            .args([
                "--target",
                "web",
                "--no-typescript",
                "--remove-name-section",
                "--remove-producers-section",
                "--out-name",
                name,
                "--out-dir",
            ])
            .arg(out)
            .arg(wasm),
        "wasm-bindgen",
    )?;
    Ok(())
}

/// The module's name in the site (`ascmearc.js`, `ascmearc_bg.wasm`): the page
/// (`web/index.html`) imports it by that name. It is the game's binary's too.
const MODULE: &str = "ascmearc";

/// The game's package: the client on the engine's host, whose binary is [`MODULE`].
pub(crate) const GAME: &str = "ascmearc-app";

/// Builds the browser version into `target/web` (serve that directory over HTTP), and prints
/// the module's size: as wasm-bindgen leaves it, after `wasm-opt`, and gzipped.
fn web() -> Result<(), String> {
    let root = workspace_root();
    require_wasm_bindgen()?;

    crate::run(
        Command::new(env!("CARGO")).current_dir(&root).args([
            "build",
            "--profile",
            "web",
            "--locked",
            // A release artifact: without the test world (`showcase` is off by default,
            // docs/dev/campaign.md). The cut-down font, made by ascmearc-assets' build script
            // (docs/dev/rendering.md, "The font"), and the music packed by it (docs/dev/music.md,
            // "Packed at build time").
            "--features",
            "font-subset,packed-music",
            "--package",
            GAME,
            "--target",
            "wasm32-unknown-unknown",
        ]),
        "wasm build",
    )?;
    web_audio::compile()?;

    let target = target_dir()?;
    let out = target.join("web");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    let built = target.join(format!("wasm32-unknown-unknown/web/{MODULE}.wasm"));
    bindgen(&built, &out, MODULE)?;
    let wasm = out.join(format!("{MODULE}_bg.wasm"));
    let raw = file_size(&wasm);
    optimize_wasm(&wasm)?;
    wasm_check::check(&wasm)?;
    no_test_world(&wasm)?;
    // Stamp the workspace version into the page (like `release/Info.plist.in`).
    let page = std::fs::read_to_string(root.join("web/index.html"))
        .map_err(|e| format!("cannot read web/index.html: {e}"))?;
    std::fs::write(
        out.join("index.html"),
        page.replace("@VERSION@", env!("CARGO_PKG_VERSION")),
    )
    .map_err(|e| format!("cannot write index.html: {e}"))?;
    std::fs::copy(root.join(licenses::FILE), out.join(licenses::FILE))
        .map_err(|e| format!("cannot copy {}: {e}", licenses::FILE))?;
    // The page's icons (`web/index.html` links them), drawn here: none is committed.
    icon::write_web(&out)?;
    // The sound's module and scripts (the game's module imports `audio.js`).
    let audio = web_audio::install(&out)?;
    println!(
        "web ok: {}\n{}\n{audio}\nserve it with: python3 -m http.server --directory {} 8080",
        out.display(),
        sizes(&wasm, raw),
        out.display()
    );
    Ok(())
}

pub(crate) fn file_size(file: &Path) -> u64 {
    std::fs::metadata(file).map_or(0, |m| m.len())
}

/// A module's sizes in a line: as built (`raw`, measured before `wasm-opt`), as it is now,
/// and through `gzip -9`, if there is a `gzip`.
pub(crate) fn sizes(wasm: &Path, raw: u64) -> String {
    let gzip = Command::new("gzip").args(["-9", "-c"]).arg(wasm).output();
    let gzipped = (gzip.ok().filter(|o| o.status.success()))
        .map_or("?".into(), |o| o.stdout.len().to_string());
    format!(
        "{}: {raw} bytes, {} after wasm-opt, {gzipped} gzipped",
        wasm.file_name().unwrap_or_default().to_string_lossy(),
        file_size(wasm),
    )
}

/// Fails when a release artifact embeds the test world: its `campaign.toml`'s path is a key of
/// the embedded content table (`ascmearc-assets/build.rs`) whenever the `showcase` feature is on.
fn no_test_world(artifact: &Path) -> Result<(), String> {
    const MARKER: &[u8] = b"campaigns/showcase/campaign.toml";
    let bytes =
        std::fs::read(artifact).map_err(|e| format!("cannot read {}: {e}", artifact.display()))?;
    if bytes.windows(MARKER.len()).any(|w| w == MARKER) {
        return Err(format!(
            "{} embeds the test world (built with the `showcase` feature)",
            artifact.display()
        ));
    }
    Ok(())
}

/// Shrinks the wasm further with binaryen's `wasm-opt -Oz`. Optional locally (a hint is printed
/// when it is missing); CI installs it so the published build is always optimized.
pub(crate) fn optimize_wasm(wasm: &Path) -> Result<(), String> {
    let before = std::fs::metadata(wasm).map_or(0, |m| m.len());
    let tmp = wasm.with_extension("opt.wasm");
    let status = Command::new("wasm-opt")
        // Enable exactly the features rustc emits; `-all` would let newer binaryen use
        // proposals (compact imports) that browsers do not ship yet.
        .args([
            "-Oz",
            "--enable-bulk-memory",
            "--enable-nontrapping-float-to-int",
            "--enable-sign-ext",
            "--enable-mutable-globals",
            "--enable-multivalue",
            "--enable-reference-types",
            "--strip-debug",
            "--strip-producers",
            "-o",
        ])
        .arg(&tmp)
        .arg(wasm)
        .status();
    match status {
        Ok(s) if s.success() => {
            std::fs::rename(&tmp, wasm).map_err(|e| format!("cannot replace wasm: {e}"))?;
            let after = std::fs::metadata(wasm).map_or(0, |m| m.len());
            println!("wasm-opt: {before} -> {after} bytes");
            Ok(())
        }
        Ok(s) => Err(format!("wasm-opt failed: {s}")),
        Err(_) if std::env::var_os("CI").is_some() => Err(
            "wasm-opt (binaryen) is required on CI; install the pinned release (see ci.yml)".into(),
        ),
        Err(_) => {
            eprintln!(
                "warning: wasm-opt (binaryen) not found; the build works but is larger.\n  \
                 Install it: `brew install binaryen` or `sudo apt-get install binaryen`."
            );
            Ok(())
        }
    }
}

/// Loads `target/web` in headless Chromium (WebGPU), starts a run and screenshots it; with
/// `--lang CODE` the settings show the game in that language first.
fn web_smoke(args: &[String]) -> Result<(), String> {
    let (lang, args) = match args {
        [flag, code, rest @ ..] if flag == "--lang" => (Some(code.clone()), rest),
        [flag] if flag == "--lang" => return Err("--lang needs a language code (`fi`)".into()),
        rest => (None, rest),
    };
    let name = "web-smoke";
    let web = target_dir()?.join("web");
    if !web.join(format!("{MODULE}_bg.wasm")).exists() {
        return Err(format!(
            "{} is missing; run `cargo xtask web` first",
            web.display()
        ));
    }
    // The script serves the site itself, as in CI's `web-smoke` job: the same one command.
    let out = drive_chromium("web-smoke", name, args.first(), &web, lang.as_deref())?;
    println!("{name} ok: look at {}", out.display());
    // The sound, on a site of its own: the module and scripts, the test's page and numbers.
    let site = target_dir()?.join("xtask/web-audio");
    web_audio::test_site(&web, &site)?;
    drive_chromium(
        "web-audio-smoke",
        "web-audio-smoke",
        args.first(),
        &site,
        None,
    )?;
    println!("web-audio-smoke ok");
    Ok(())
}

/// Runs `xtask/<script>.mjs` (a page driven in headless Chromium, `xtask/web-driver.mjs`) on
/// the site in `site`, with the Chromium binary named by `chrome` or else by `CHROME`. The
/// script writes the screenshot returned, `target/xtask/<name>.png`, and the console's log
/// beside it.
pub(crate) fn drive_chromium(
    script: &str,
    name: &str,
    chrome: Option<&String>,
    site: &Path,
    extra: Option<&str>,
) -> Result<PathBuf, String> {
    let chrome = match chrome {
        Some(c) => c.clone(),
        None => std::env::var("CHROME").map_err(|_| {
            format!("pass a Chromium/Chrome binary: `cargo xtask {name} <chrome>` (or set CHROME)")
        })?,
    };
    let target = target_dir()?;
    let out = target.join(format!("xtask/{name}.png"));
    let profile = target.join(format!("xtask/{name}-profile"));
    let _ = std::fs::create_dir_all(target.join("xtask"));
    let _ = std::fs::remove_dir_all(&profile);
    let result = Command::new("node")
        .current_dir(workspace_root())
        .arg(format!("xtask/{script}.mjs"))
        .arg(&chrome)
        .arg(site)
        .arg(&out)
        .arg(&profile)
        .args(extra)
        .status()
        .map_err(|e| format!("cannot run node: {e}"));
    if !result?.success() {
        return Err(format!("{name} run failed (see output above)"));
    }
    Ok(out)
}

/// Turn timing is only meaningful with optimizations, so a debug xtask re-runs itself in release.
fn bench_turns(rows: &[String]) -> Result<(), String> {
    if !cfg!(debug_assertions) {
        return bench::run(rows);
    }
    let status = Command::new(env!("CARGO"))
        .current_dir(workspace_root())
        .args([
            "run",
            "--quiet",
            "--release",
            "--package",
            "xtask",
            "--",
            "bench-turns",
        ])
        .args(rows)
        .status()
        .map_err(|e| format!("failed to run cargo: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("bench exited with {status}"))
    }
}

#[cfg(test)]
mod tests {
    use super::is_flat;

    #[test]
    fn a_single_drawn_pixel_is_not_flat() {
        let mut img = image::RgbImage::new(4, 3);
        assert!(is_flat(&img));
        img.put_pixel(3, 2, image::Rgb([1, 0, 0]));
        assert!(!is_flat(&img));
    }
}
