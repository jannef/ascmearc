//! `cargo xtask window-smoke` (Linux): the game in a real window, on an X server of its own
//! (Xvfb), driven from outside as a player would (docs/dev/cli.md "Window smoke test"). It is
//! the one check of the engine's window host (`run_window`: winit, the wgpu surface, its
//! resizes, the keyboard, the close button, Ctrl+C and SIGTERM) that the offscreen captures and
//! the web smoke test cannot make.
//!
//! 1. The game starts a new showcase run in a window on a fresh Xvfb display (portable, in a
//!    folder of its own under `target/xtask/window-smoke/`); `xdotool` types Enter (closing the
//!    story) and `s` (Wait) as real X key presses, resizes the window, types `s` again, and
//!    `xtask/window-close.py` asks the window to close as its close button does. The game must
//!    save and exit with 0.
//! 2. The game starts again on the same folder and resumes that character: its log must say
//!    `resumed <id> at turn N` with N at least 1 (the keys reached the game, and the close
//!    saved them). Then SIGTERM, which the game must answer by saving and exiting with 143.
//!
//! Either log holding a panic or an `ERROR` line fails it too. It never touches the display
//! it runs under: it starts its own Xvfb and gives only that to the game, so it opens no window
//! on a desktop; on any other system it refuses.

use crate::{target_dir, workspace_root};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// How long the game may take to show its window (a debug build on software Vulkan).
const WINDOW_TIMEOUT: Duration = Duration::from_secs(90);
/// Time for the first frames once the window is up (lavapipe compiles the pipelines then).
const SETTLE: Duration = Duration::from_secs(8);
/// How long the game may take to save and exit once asked to close.
const EXIT_TIMEOUT: Duration = Duration::from_secs(60);

pub fn run() -> Result<(), String> {
    if !cfg!(target_os = "linux") {
        return Err(
            "window-smoke runs on Linux only, on an Xvfb of its own (CI's job): \
                    elsewhere it would open a window on the desktop"
                .into(),
        );
    }
    for tool in ["Xvfb", "xdotool", "python3"] {
        let found = Command::new("sh")
            .args(["-c", &format!("command -v {tool}")])
            .stdout(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if !found {
            return Err(format!(
                "window-smoke needs {tool} (apt install xvfb xdotool python3 libxkbcommon-x11-0)"
            ));
        }
    }
    let game = build_game()?;
    let out = target_dir()?.join("xtask/window-smoke");
    let _ = std::fs::remove_dir_all(&out);
    let data = out.join("data");
    std::fs::create_dir_all(&data).map_err(|e| format!("cannot create {}: {e}", data.display()))?;
    let xvfb = Xvfb::start()?;
    println!("window-smoke: Xvfb on {}", xvfb.display);

    // 1. A new run, keys, a resize, the close button.
    let first = out.join("first.log");
    let mut game1 = Game::start(&game, &xvfb.display, &data, &first, &["--new"])?;
    let window = game1.window()?;
    std::thread::sleep(SETTLE);
    xdotool(&xvfb.display, &["windowfocus", &window])?;
    std::thread::sleep(Duration::from_millis(500));
    xdotool(
        &xvfb.display,
        &["key", "--delay", "200", "Return", "s", "s", "s"],
    )?;
    std::thread::sleep(Duration::from_secs(2));
    xdotool(&xvfb.display, &["windowsize", &window, "640", "400"])?;
    std::thread::sleep(Duration::from_secs(2));
    xdotool(&xvfb.display, &["key", "s"])?;
    std::thread::sleep(Duration::from_secs(2));
    println!("window-smoke: typed Enter and s s s, resized to 640x400, typed s; closing");
    let close = Command::new("python3")
        .arg("-I")
        .arg(workspace_root().join("xtask/window-close.py"))
        .arg(&window)
        .env("DISPLAY", &xvfb.display)
        .status()
        .map_err(|e| format!("failed to run python3: {e}"))?;
    if !close.success() {
        return Err(format!("window-close.py failed: {close}"));
    }
    let status = game1.wait()?;
    check_log(&first)?;
    if status.code() != Some(0) {
        return Err(format!(
            "the game closed by its window's close button exited with {status} (log: {})",
            first.display()
        ));
    }
    let saves = saves_in(&data.join("data/saves"));
    if saves.is_empty() {
        return Err("the closed game left no save in its data folder".into());
    }
    println!("window-smoke: closed with 0, saved {}", saves.join(", "));

    // 2. Resume the character, then SIGTERM.
    let second = out.join("second.log");
    let mut game2 = Game::start(&game, &xvfb.display, &data, &second, &[])?;
    game2.window()?;
    let turn = game2.resumed_turn(&second)?;
    if turn < 1 {
        return Err(format!(
            "the game resumed at turn {turn}: the keys typed into the window took no turn"
        ));
    }
    println!("window-smoke: resumed at turn {turn}; sending SIGTERM");
    let term = Command::new("kill")
        .args(["-TERM", &game2.child.id().to_string()])
        .status()
        .map_err(|e| format!("failed to run kill: {e}"))?;
    if !term.success() {
        return Err(format!("kill -TERM failed: {term}"));
    }
    let status = game2.wait()?;
    check_log(&second)?;
    if status.code() != Some(143) {
        return Err(format!(
            "the game sent SIGTERM exited with {status}, not 143 (log: {})",
            second.display()
        ));
    }
    println!("window-smoke ok: logs in {}", out.display());
    Ok(())
}

/// Builds the game as `run_game` runs it (debug, with the test world) and returns the binary.
fn build_game() -> Result<PathBuf, String> {
    let status = Command::new(env!("CARGO"))
        .current_dir(workspace_root())
        .args([
            "build",
            "--quiet",
            "--package",
            "ascmearc",
            "--features",
            "showcase",
        ])
        .status()
        .map_err(|e| format!("failed to run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("building the game failed: {status}"));
    }
    Ok(target_dir()?.join("debug/ascmearc"))
}

/// An X server of our own, killed when dropped.
struct Xvfb {
    child: Child,
    display: String,
}

impl Xvfb {
    fn start() -> Result<Self, String> {
        // `-displayfd 1`: Xvfb picks a free display and writes its number to our pipe once it
        // accepts connections.
        let mut child = Command::new("Xvfb")
            .args([
                "-displayfd",
                "1",
                "-screen",
                "0",
                "1280x800x24",
                "-nolisten",
                "tcp",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to start Xvfb: {e}"))?;
        let mut line = String::new();
        let stdout = child.stdout.take().expect("stdout is piped");
        BufReader::new(stdout)
            .read_line(&mut line)
            .map_err(|e| format!("cannot read Xvfb's display: {e}"))?;
        let number = line.trim();
        if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
            let _ = child.kill();
            return Err(format!("Xvfb named no display (`{number}`)"));
        }
        let display = format!(":{number}");
        Ok(Self { child, display })
    }
}

impl Drop for Xvfb {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The game in its window, killed when dropped before it exits.
struct Game {
    child: Child,
    display: String,
    done: bool,
}

impl Game {
    fn start(
        game: &Path,
        display: &str,
        data: &Path,
        log: &Path,
        more: &[&str],
    ) -> Result<Self, String> {
        let file = |p: &Path| {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(p)
                .map_err(|e| format!("cannot open {}: {e}", p.display()))
        };
        let child = Command::new(game)
            .current_dir(workspace_root())
            .args(["--portable", data.to_str().ok_or("non-UTF-8 path")?])
            .args([
                "--scenario",
                "showcase",
                "--window",
                "800x450",
                "--scale",
                "1",
            ])
            .args(more)
            .env("DISPLAY", display)
            .env_remove("WAYLAND_DISPLAY")
            .stdout(file(log)?)
            .stderr(file(log)?)
            .spawn()
            .map_err(|e| format!("failed to start {}: {e}", game.display()))?;
        Ok(Self {
            child,
            display: display.to_string(),
            done: false,
        })
    }

    /// Waits for the game's window to be shown and returns its X id.
    fn window(&mut self) -> Result<String, String> {
        let start = Instant::now();
        loop {
            let found = Command::new("xdotool")
                .args(["search", "--onlyvisible", "--name", "^Ascmearc$"])
                .env("DISPLAY", &self.display)
                .output()
                .map_err(|e| format!("failed to run xdotool: {e}"))?;
            let ids = String::from_utf8_lossy(&found.stdout);
            if let Some(id) = ids.split_whitespace().next() {
                return Ok(id.to_string());
            }
            self.still_running("showing its window")?;
            if start.elapsed() > WINDOW_TIMEOUT {
                return Err(format!("no game window after {WINDOW_TIMEOUT:?}"));
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    /// Waits for the log's `resumed <id> at turn N` and returns N.
    fn resumed_turn(&mut self, log: &Path) -> Result<u64, String> {
        let start = Instant::now();
        loop {
            let text = std::fs::read_to_string(log).unwrap_or_default();
            if let Some(turn) = resumed_at(&text) {
                return Ok(turn);
            }
            self.still_running("resuming the character")?;
            if start.elapsed() > WINDOW_TIMEOUT {
                return Err(format!(
                    "the game did not resume the character (no `resumed ... at turn` in {})",
                    log.display()
                ));
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    fn still_running(&mut self, doing: &str) -> Result<(), String> {
        match self.child.try_wait() {
            Ok(Some(status)) => {
                self.done = true;
                Err(format!("the game exited with {status} before {doing}"))
            }
            Ok(None) => Ok(()),
            Err(e) => Err(format!("cannot wait for the game: {e}")),
        }
    }

    /// Waits for the game to exit, at most [`EXIT_TIMEOUT`].
    fn wait(&mut self) -> Result<ExitStatus, String> {
        let start = Instant::now();
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => {
                    self.done = true;
                    return Ok(status);
                }
                Ok(None) if start.elapsed() > EXIT_TIMEOUT => {
                    return Err(format!("the game did not exit within {EXIT_TIMEOUT:?}"));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(250)),
                Err(e) => return Err(format!("cannot wait for the game: {e}")),
            }
        }
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        if !self.done {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn xdotool(display: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new("xdotool")
        .args(args)
        .env("DISPLAY", display)
        .status()
        .map_err(|e| format!("failed to run xdotool: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("xdotool {} failed: {status}", args.join(" ")))
    }
}

/// The turn in the log's `resumed <id> at turn N` line (`game.rs::Game::resumed`).
fn resumed_at(log: &str) -> Option<u64> {
    log.lines().find_map(|line| {
        let (_, rest) = line.split_once("resumed ")?;
        let (_, turn) = rest.split_once(" at turn ")?;
        turn.trim().parse().ok()
    })
}

/// A log line that fails the test: a panic, or anything logged as an error.
fn bad_line(line: &str) -> bool {
    line.contains("panicked") || line.split_whitespace().nth(1) == Some("ERROR")
}

fn check_log(log: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(log).unwrap_or_default();
    let bad: Vec<&str> = text.lines().filter(|l| bad_line(&strip_ansi(l))).collect();
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("{} says:\n  {}", log.display(), bad.join("\n  ")))
    }
}

/// The line without its colour codes (the terminal layer writes them even into a file).
fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The save files in `dir`, by name.
fn saves_in(dir: &Path) -> Vec<String> {
    let mut saves: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".sav"))
        .collect();
    saves.sort();
    saves
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_resumed_turn_is_read_from_the_log() {
        let log = "2026-12-01T10:00:00Z  INFO ascmearc::game: resumed brakka-1 at turn 4\n";
        assert_eq!(resumed_at(log), Some(4));
        assert_eq!(resumed_at("INFO nothing here"), None);
    }

    #[test]
    fn panics_and_errors_fail() {
        let error = "\u{1b}[2m2026-12-01T10:00:00Z\u{1b}[0m \u{1b}[31mERROR\u{1b}[0m wgpu: lost";
        assert!(bad_line(&strip_ansi(error)));
        assert!(bad_line("thread 'main' panicked at src/x.rs:1:1"));
        assert!(!bad_line(&strip_ansi(
            "2026-12-01T10:00:00Z  INFO ascmearc: no ERROR here"
        )));
    }
}
