//! The game on the desktop: the command line, its commands that print and exit, the log
//! file, and the crash reports (`ascmearc::file_command`, `ascmearc::prepare`,
//! `ascmearc::create_log_file`).
//!
//! `--capture` and `--clip` run with no window ([`host::run_headless`]); anything else opens one
//! ([`host::run_window`]).

use crate::Hosted;
use ascmearc::{Args, Client};
use ascmearc_engine::host::{self, Window, WindowSize};
use std::process::ExitCode;

/// The window `--window` and `--scale` ask for: `--window` in points of the display's own
/// scale, or, with `--scale`, in points of that scale (so `--scale 1` is exact pixels), which
/// the client is then told in place of the display's.
fn window(args: &Args) -> Window {
    let [w, h] = args.window.to_array();
    Window {
        title: "Ascmearc".into(),
        size: match args.scale {
            Some(scale) => WindowSize::Physical([w, h].map(|side| scaled(side, scale))),
            None => WindowSize::Logical([w, h]),
        },
        scale: args.scale,
    }
}

/// `side` points at `scale` in pixels, at least one.
fn scaled(side: u32, scale: f32) -> u32 {
    ((side as f32 * scale).round() as u32).max(1)
}

/// Dev only: set, a capture's run draws every frame, not only the captured one, so that
/// `cargo xtask bench-frames` measures what a frame costs to draw (`docs/perf.md`).
const DRAW_EVERY_FRAME: &str = "ASCMEARC_DRAW_EVERY_FRAME";

/// Runs the client on the host the command line asks for. A capture never opens a window
/// (and `run_window` refuses one before it opens anything).
fn run(args: &Args, client: Client) -> Result<host::Exit, String> {
    let mut app = Hosted(client);
    if app.0.captures() {
        let (size, scale) = (args.window.to_array(), args.scale.unwrap_or(1.0));
        // A clip draws every frame: what the renderer keeps between frames (the eyes'
        // adaptation to a flash) is stepped by each.
        let every = args.clip.is_some() || std::env::var_os(DRAW_EVERY_FRAME).is_some();
        let draw = if every {
            host::Draw::Every
        } else {
            host::Draw::Captured
        };
        host::run_headless(&mut app, size, scale, draw)
    } else {
        host::run_window(&mut app, window(args))
    }
}

/// The process, from its command line to its exit code.
pub fn main() -> ExitCode {
    let args = Args::from_env();
    if let Some(result) = ascmearc::file_command(&args) {
        return result.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
    }
    let Ok(prepared) = ascmearc::prepare(&args) else {
        return ExitCode::FAILURE;
    };
    if let Err(err) = host::log::install(ascmearc::create_log_file()) {
        eprintln!("ascmearc: no log: {err}");
    }
    match run(&args, prepared.start(&args)) {
        Ok(exit) => ExitCode::from(exit.code()),
        Err(err) => {
            tracing::error!("{err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn the_window_is_in_points_unless_a_scale_is_given() {
        let args = Args::parse_from(["ascmearc", "--window", "800x600"]);
        let opened = window(&args);
        assert_eq!(opened.size, WindowSize::Logical([800, 600]));
        assert_eq!(opened.scale, None);
        let flags = ["ascmearc", "--window", "800x600", "--scale", "1.5"];
        let opened = window(&Args::parse_from(flags));
        assert_eq!(opened.size, WindowSize::Physical([1200, 900]));
        assert_eq!(opened.scale, Some(1.5));
    }
}
