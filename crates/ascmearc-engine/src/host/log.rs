//! Where the log lines go. The client and the engine write theirs with `tracing`'s macros, and
//! wgpu and winit with `log`'s; [`install`] sends them all to the terminal and, when the binary
//! has one, into the run's log file. The file is the client's to name and make (its
//! `logging::create_log_file`): the engine knows nothing of where a game keeps its files.
//!
//! It is what the Bevy host's `LogPlugin` did: lines at `info` and above, wgpu's and naga's
//! chatter off, `RUST_LOG` to choose otherwise.

use std::fs::File;
use std::sync::Mutex;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

/// What is logged when `RUST_LOG` does not say.
const DEFAULT_FILTER: &str = "info,wgpu=error,naga=warn";

/// Installs the process's log: to stderr, and into `file` if there is one (without colours).
/// A binary calls it once, before [`run_window`](super::run_window) or
/// [`run_headless`](super::run_headless); an error if a log is already installed.
pub fn install(file: Option<File>) -> Result<(), String> {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER));
    let to_file = file.map(|file| fmt::layer().with_ansi(false).with_writer(Mutex::new(file)));
    tracing_subscriber::registry()
        .with(to_file)
        .with(fmt::layer().with_writer(std::io::stderr))
        .with(filter)
        .try_init()
        .map_err(|e| e.to_string())
}
