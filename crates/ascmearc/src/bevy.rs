//! The old Bevy host of the client (`lib.rs`): the `ascmearc-bevy` binary, built only with the
//! package's `bevy` feature, for `cargo xtask parity`. The game is `main.rs`, on the engine;
//! this goes with Bevy (#2227).

// Bevy systems routinely take many parameters and complex query types.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod host;

// The client is the package's library (`lib.rs`), which names nothing of Bevy; the host names
// the few things it has of it as `crate::...`, as when the two were one crate.
#[cfg(not(target_arch = "wasm32"))]
use ascmearc::create_log_file;
use ascmearc::{Args, Client, frontend};

use bevy::app::ScheduleRunnerPlugin;
use bevy::prelude::*;
use bevy::window::{ExitCondition, WindowResolution};
use bevy::winit::WinitPlugin;
use std::time::Duration;

fn main() -> AppExit {
    let args = Args::from_env();
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(result) = ascmearc::file_command(&args) {
        return result.map_or(AppExit::error(), |()| AppExit::Success);
    }
    let Ok(prepared) = ascmearc::prepare(&args) else {
        return AppExit::error();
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
    // The client is plain state, started here (the log is installed by now); the host holds it
    // and runs it.
    let client = prepared.start(&args);
    app.insert_resource(host::Hosted(client))
        .insert_resource(host::CommandLine(args))
        .add_plugins(host::HostPlugin)
        .run()
}
