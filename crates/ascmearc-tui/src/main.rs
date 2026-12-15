// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The game in a terminal (docs/dev/client.md, "The terminal host"): the same client, content,
//! saves, and settings as the window's, on a host of character cells (`host`). This file is the
//! game's side, as `crates/ascmearc-app/src/desktop.rs` is the window's: the command line, the
//! log file, and the client. It alone names the client crate.

mod host;

use ascmearc::Args;
use ascmearc_engine::sound::Sound;
use clap::Parser;
use std::process::ExitCode;
// Linked only to pin dependency features (crates/workspace-hack, #1572); named here so the
// `unused_dependencies` lint knows it is meant.
use workspace_hack as _;

/// The log into the run's log file only: the terminal is the screen.
fn install_log(file: Option<std::fs::File>) {
    use tracing_subscriber::EnvFilter;
    let Some(file) = file else {
        return;
    };
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let installed = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(std::sync::Mutex::new(file))
        .with_env_filter(filter)
        .try_init();
    if let Err(err) = installed {
        eprintln!("ascmearc-tui: no log: {err}");
    }
}

/// The game's command line, and the terminal's own flag.
#[derive(Parser)]
#[command(name = "ascmearc-tui", version, about = "Ascmearc in a terminal")]
struct Cli {
    #[command(flatten)]
    game: Args,
    /// Draws only ASCII characters, for a terminal or a font without the game's others.
    #[arg(long)]
    ascii: bool,
}

fn main() -> ExitCode {
    let Cli {
        game: mut args,
        ascii,
    } = Cli::parse();
    if let Some(result) = ascmearc::file_command(&args) {
        return result.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
    }
    ascmearc::locate(&args);
    let log = ascmearc::create_log_file();
    // Where stderr goes while the terminal shows the picture: the same log, one offset shared.
    let errors = log.as_ref().and_then(|file| file.try_clone().ok());
    install_log(log);
    // A terminal draws none of what the effects add: the client packs none of it, and paces
    // as when still (docs/design/tui-client.md §5).
    args.reduced_effects = true;
    let Ok(prepared) = ascmearc::prepare(&args) else {
        return ExitCode::FAILURE;
    };
    let mut client = prepared.start(&args);
    // The sound of the machine the game runs on: over SSH none reaches the player, by design.
    let sound = Sound::start(client.sound(), || client.streams());
    match host::run(|input, dt| client.frame(input, dt), sound, ascii, errors) {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            tracing::error!("{err}");
            eprintln!("ascmearc-tui: {err}");
            ExitCode::FAILURE
        }
    }
}
