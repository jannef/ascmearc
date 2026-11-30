//! Ascmearc with no Bevy (`docs/dev/client.md`, "The canary"; #2227): the client (the
//! `ascmearc` library) on the engine's host (`ascmearc_engine::host`). The command line, the
//! start, the saves, the settings, the log file, and the crash reports are the main binary's
//! (`ascmearc::prepare`): it is the same game with another window under it.
//!
//! `--capture` runs with no window ([`host::run_headless`]); anything else opens one
//! ([`host::run_window`]).

use ascmearc::frontend::{Frame, InputEvent};
use ascmearc::{Args, Client};
use ascmearc_engine::host::{self, Window, WindowSize};
use std::process::ExitCode;

/// The client as the engine's host runs it.
struct Hosted(Client);

impl host::App for Hosted {
    fn frame(&mut self, input: &[InputEvent], dt: f32) -> Frame {
        self.0.frame(input, dt)
    }

    fn captures(&self) -> bool {
        self.0.captures()
    }
}

/// The window `--window` and `--scale` ask for: `--window` in points of the display's own
/// scale, or, with `--scale`, in points of that scale (so `--scale 1` is exact pixels), which
/// the client is then told in place of the display's, as the Bevy host's scale override has
/// it.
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

/// Runs the client on the host the command line asks for. A capture never opens a window
/// (and `run_window` refuses one before it opens anything).
fn run(args: &Args, client: Client) -> Result<host::Exit, String> {
    let mut app = Hosted(client);
    if app.0.captures() {
        host::run_headless(&mut app, args.window.to_array(), args.scale.unwrap_or(1.0))
    } else {
        host::run_window(&mut app, window(args))
    }
}

fn main() -> ExitCode {
    let args = Args::from_env_named("ascmearc-canary");
    if let Some(result) = ascmearc::file_command(&args) {
        return result.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
    }
    let Ok(prepared) = ascmearc::prepare(&args) else {
        return ExitCode::FAILURE;
    };
    if let Err(err) = host::log::install(ascmearc::create_log_file()) {
        eprintln!("ascmearc-canary: no log: {err}");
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
        let args = Args::parse_from(["ascmearc-canary", "--window", "800x600"]);
        let opened = window(&args);
        assert_eq!(opened.size, WindowSize::Logical([800, 600]));
        assert_eq!(opened.scale, None);
        let flags = ["ascmearc-canary", "--window", "800x600", "--scale", "1.5"];
        let opened = window(&Args::parse_from(flags));
        assert_eq!(opened.size, WindowSize::Physical([1200, 900]));
        assert_eq!(opened.scale, Some(1.5));
    }
}
