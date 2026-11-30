//! The Bevy host's log: Bevy's `LogPlugin` takes the `tracing` lines the client and Bevy write
//! and prints them (the terminal; the browser's console on the web), and on desktop also
//! writes them into the run's log file, which the client names (`crate::logging`,
//! `docs/dev/releases.md`).

use bevy::log::LogPlugin;

/// The log plugin to put in `DefaultPlugins`: file logging on desktop, defaults on the web.
pub fn plugin() -> LogPlugin {
    #[cfg(not(target_arch = "wasm32"))]
    {
        LogPlugin {
            custom_layer: file_layer,
            ..Default::default()
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        LogPlugin::default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn file_layer(_app: &mut bevy::app::App) -> Option<bevy::log::BoxedLayer> {
    use bevy::log::tracing_subscriber::{self, Layer};
    let file = crate::logging::create_log_file()?;
    Some(
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(std::sync::Mutex::new(file))
            .boxed(),
    )
}
