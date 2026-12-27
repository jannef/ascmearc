//! The game on the desktop: the command line, its commands that print and exit, the log
//! file, and the crash reports (`ascmearc::file_command`, `ascmearc::locate`,
//! `ascmearc::create_log_file`, `ascmearc::prepare`).
//!
//! `--capture` and `--clip` run with no window ([`host::run_headless`]); anything else opens one
//! ([`host::run_window`]).

use ascmearc::frontend::{Frame, InputEvent};
use ascmearc::{Args, Client};
use ascmearc_host::{self as host, Icon, Window, WindowSize};
use ascmearc_icon::Shape;
use clap::Parser;
use std::process::ExitCode;

/// The client as the window's and the capture's host runs it (the page's is `page.rs`'s
/// `Page`).
struct Hosted(Client);

impl host::App for Hosted {
    fn frame(&mut self, input: &[InputEvent], dt: f32) -> Frame {
        self.0.frame(input, dt)
    }

    fn captures(&self) -> bool {
        self.0.captures()
    }

    fn sound(&mut self) -> Option<Box<dyn ascmearc::frontend::BufferMaker>> {
        self.0.sound()
    }

    fn streams(&mut self) -> Vec<(u16, Box<dyn ascmearc::frontend::StreamMaker>)> {
        self.0.streams(1)
    }
}

/// The window `--window` and `--scale` ask for: `--window` in points of the display's own
/// scale, or, with `--scale`, in points of that scale (so `--scale 1` is exact pixels), which
/// the client is then told in place of the display's. The icon is drawn in `font`, the
/// client's.
fn window(args: &Args, font: &fontdue::Font) -> Window {
    let [w, h] = args.window.to_array();
    Window {
        title: "Ascmearc".into(),
        size: match args.scale {
            Some(scale) => WindowSize::Physical([w, h].map(|side| scaled(side, scale))),
            None => WindowSize::Logical([w, h]),
        },
        scale: args.scale,
        icons: icons(font),
        app_id: Some(ascmearc::APP_ID.into()),
    }
}

/// The app's icon for the window to show (`crates/ascmearc-icon/src/lib.rs`), drawn here from
/// `assets/icon.toml`: on macOS the Dock's, in its margin, unless the game runs from an
/// app bundle, whose own icon file the system shows; on Windows the title bar's and the
/// taskbar's; elsewhere the window's. No icon if it cannot be drawn. `font` is the client's,
/// already parsed: the icon costs only its drawing.
fn icons(font: &fontdue::Font) -> Vec<Icon> {
    let (sizes, shape): (&[u32], Shape) = if cfg!(target_os = "macos") {
        let bundled = std::env::current_exe()
            .is_ok_and(|exe| exe.to_string_lossy().contains(".app/Contents/MacOS/"));
        (if bundled { &[] } else { &[512] }, Shape::Mac)
    } else if cfg!(windows) {
        (&[32, 48], Shape::Rounded)
    } else {
        (&[256], Shape::Rounded)
    };
    if sizes.is_empty() {
        return Vec::new();
    }
    let started = std::time::Instant::now();
    let icons = match ascmearc_icon::Generator::built_in_with(font) {
        Ok(icon) => (icon.set(sizes, shape).into_iter())
            .map(|image| Icon {
                size: image.size,
                rgba: image.rgba,
            })
            .collect(),
        Err(err) => {
            tracing::warn!("no app icon: {err}");
            Vec::new()
        }
    };
    tracing::debug!("the app icon took {:?}", started.elapsed());
    icons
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
        let window = window(args, app.0.font());
        host::run_window(&mut app, window)
    }
}

/// The game's command line, and what only the game with a window can do.
#[derive(Parser)]
#[command(name = "ascmearc", version, about = "Ascmearc — an ASCII roguelike")]
struct Cli {
    #[command(flatten)]
    game: Args,

    /// Linux: write a desktop entry for this game and its icon (every size, in the `hicolor`
    /// theme) into `$XDG_DATA_HOME` (default `~/.local/share`), so the desktop's launcher and
    /// its dock show the game with its icon, then exit. Elsewhere it does nothing.
    #[arg(long, conflicts_with = "uninstall_desktop_entry")]
    install_desktop_entry: bool,

    /// Linux: remove what `--install-desktop-entry` wrote, then exit.
    #[arg(long)]
    uninstall_desktop_entry: bool,
}

/// The process, from its command line to its exit code.
pub fn main() -> ExitCode {
    let Cli {
        game: args,
        install_desktop_entry: install,
        uninstall_desktop_entry: uninstall,
    } = Cli::parse();
    if install || uninstall {
        return ascmearc::desktop_entry(&args, install)
            .map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
    }
    if let Some(result) = ascmearc::file_command(&args) {
        return result.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
    }
    // The log comes before `prepare`, so that what it logs reaches the file.
    ascmearc::locate(&args);
    if let Err(err) = host::log::install(ascmearc::create_log_file()) {
        eprintln!("ascmearc: no log: {err}");
    }
    let Ok(prepared) = ascmearc::prepare(&args) else {
        return ExitCode::FAILURE;
    };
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

    fn font() -> fontdue::Font {
        let settings = fontdue::FontSettings::default();
        fontdue::Font::from_bytes(ascmearc_assets::FONT, settings).expect("the game's font")
    }

    /// Here, not in the client's crate, whose own tests have folders without a `locate`.
    #[test]
    #[should_panic(expected = "the folders are found")]
    fn a_start_that_never_found_its_folders_fails() {
        let _ = ascmearc::prepare(&Args::parse_from(["ascmearc"]));
    }

    #[test]
    fn the_window_is_in_points_unless_a_scale_is_given() {
        let args = Args::parse_from(["ascmearc", "--window", "800x600"]);
        let font = font();
        let opened = window(&args, &font);
        assert_eq!(opened.size, WindowSize::Logical([800, 600]));
        assert_eq!(opened.scale, None);
        let flags = ["ascmearc", "--window", "800x600", "--scale", "1.5"];
        let opened = window(&Args::parse_from(flags), &font);
        assert_eq!(opened.size, WindowSize::Physical([1200, 900]));
        assert_eq!(opened.scale, Some(1.5));
        assert_eq!(opened.app_id.as_deref(), Some("ascmearc"));
    }

    #[test]
    fn the_window_has_the_icon_its_platform_shows() {
        let icons = icons(&font());
        assert!(!icons.is_empty());
        for icon in &icons {
            assert_eq!(icon.rgba.len(), (icon.size * icon.size * 4) as usize);
            // Each shape's corner is clear.
            assert_eq!(icon.rgba[3], 0);
        }
    }
}
