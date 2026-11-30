//! Ascmearc game binary.

// Bevy systems routinely take many parameters and complex query types.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod cli;
mod client;
mod game;
mod graveyard;
mod host;
mod input;
mod logging;
#[cfg(not(target_arch = "wasm32"))]
mod mods;
#[cfg(not(target_arch = "wasm32"))]
mod move_data;
mod old_name;
mod paths;
mod render;
mod save;
mod settings;
mod storage;
mod ui;
mod utc;

// The seam's types live in the engine crate (docs/dev/client.md); the client names them as
// `crate::frontend`, as when they were a module of this crate.
use ascmearc_engine::frontend;

use bevy::app::ScheduleRunnerPlugin;
use bevy::prelude::*;
use bevy::window::{ExitCondition, WindowResolution};
use bevy::winit::WinitPlugin;
use std::time::Duration;

/// `--paths`, `--move-data`, `--export-keys`, and `--import-keys`: print and exit, with no
/// window and no log file.
#[cfg(not(target_arch = "wasm32"))]
fn file_command(args: &cli::Args) -> Option<AppExit> {
    if args.paths {
        print!("{}", paths::init(args, true).report());
        logging::print_early_warnings();
        return Some(AppExit::Success);
    }
    if args.export_keys.is_some() || args.import_keys.is_some() {
        paths::init(args, false);
        let result = settings::keymap::command(args);
        logging::print_early_warnings();
        return Some(match result {
            Ok(text) => {
                print!("{text}");
                AppExit::Success
            }
            Err(text) => {
                eprintln!("ascmearc: {text}");
                AppExit::error()
            }
        });
    }
    let words = args.move_data.as_ref()?;
    let result = move_data::Target::parse(words).and_then(|target| {
        let platform = paths::Inputs::standard()
            .platform
            .ok_or("No home directory was found.")?;
        move_data::run(
            &target,
            args.dry_run,
            paths::init(args, true),
            &platform,
            paths::exe_game_folder().as_deref(),
            &logging::timestamp(),
        )
    });
    Some(match result {
        Ok(text) => {
            print!("{text}");
            AppExit::Success
        }
        Err(text) => {
            eprintln!("ascmearc: {text}");
            AppExit::error()
        }
    })
}

fn main() -> AppExit {
    let args = cli::Args::from_env();
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(exit) = file_command(&args) {
        return exit;
    }
    for warning in &paths::init(&args, false).warnings {
        logging::warn_early(warning.clone());
    }
    logging::init();
    logging::maybe_crash_test();
    let (settings_store, settings, bindings) = settings::load_for(&args);
    let (content, notice) = match game::load_content(&args, &settings) {
        Ok(loaded) => loaded,
        Err(err) => {
            logging::print_early_warnings();
            eprintln!("ascmearc: {err}");
            return AppExit::error();
        }
    };
    if let Err(err) = settings::check_language(&args, &settings, &content) {
        logging::print_early_warnings();
        eprintln!("ascmearc: {err}");
        return AppExit::error();
    }
    // Flags that name what to run skip the menu; otherwise the game starts when the player picks.
    // The main menu and `--screen` are opened at startup (`ui::screens`).
    let game = if !args.starts_in_menu() {
        match game::Game::start(&args, content.clone()) {
            Ok(game) => Some(game),
            Err(err) => {
                logging::print_early_warnings();
                eprintln!("ascmearc: {err}");
                return AppExit::error();
            }
        }
    } else {
        None
    };

    let mut app = App::new();
    // Ctrl+C is the host's request to close (`host/interrupt.rs`), answered by the client: Bevy's
    // handler would write `AppExit` itself and skip the save.
    #[cfg(not(target_arch = "wasm32"))]
    let defaults = DefaultPlugins
        .build()
        .disable::<bevy::app::TerminalCtrlCHandlerPlugin>();
    #[cfg(target_arch = "wasm32")]
    let defaults = DefaultPlugins.build();
    if host::capture::is_headless(&args) {
        // Offscreen: no window, no winit; the schedule runner drives frames.
        app.add_plugins((
            defaults
                .set(host::log::plugin())
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .disable::<WinitPlugin>(),
            // `ASCMEARC_UNPACED=1` removes the 60 Hz pacing so `cargo xtask bench-frames` measures
            // real frame cost.
            ScheduleRunnerPlugin::run_loop(if std::env::var_os("ASCMEARC_UNPACED").is_some() {
                Duration::ZERO
            } else {
                Duration::from_secs_f64(1.0 / 60.0)
            }),
        ));
    } else {
        let mut resolution = WindowResolution::new(args.window.x, args.window.y);
        if let Some(scale) = args.scale {
            resolution = resolution.with_scale_factor_override(scale);
        }
        app.add_plugins(defaults.set(host::log::plugin()).set(WindowPlugin {
            primary_window: Some(Window {
                title: "Ascmearc".into(),
                // Web only (ignored on desktop): draw into web/index.html's canvas.
                canvas: Some("#ascmearc-canvas".into()),
                fit_canvas_to_parent: true,
                prevent_default_event_handling: true,
                resolution,
                ..default()
            }),
            // A close request goes to the client, which saves and answers with `Frame::quit`
            // (`host.rs`): Bevy closes nothing by itself, and so nothing ends with the window.
            close_when_requested: false,
            exit_condition: ExitCondition::DontExit,
            ..default()
        }));
    }
    let graveyard = graveyard::GraveyardStore::from_args(&args);
    // The UI's words come from the content too (`ui/text.rs`), in the language chosen.
    ui::text::use_content(content.clone());
    ui::text::use_language(&settings.language);
    app.insert_resource(args.clone())
        .insert_resource(ui::StartupNotice(notice))
        .insert_resource(graveyard)
        // What of the client is still resources and systems.
        .add_plugins((input::InputPlugin, render::RenderPlugin, ui::UiPlugin));
    // The client starts on the state those set up, and the host last, to run it.
    let start = client::Start {
        content,
        settings_store,
        settings,
        bindings,
        run: game,
    };
    let client = client::Client::new(&args, start, app.world_mut());
    app.insert_resource(host::Hosted(client))
        .add_plugins(host::HostPlugin)
        .run()
}
