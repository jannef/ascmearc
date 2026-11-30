//! Where the log lines go. The client and the engine write theirs with `tracing`'s macros, and
//! wgpu and winit with `log`'s; [`install`] sends them all to the terminal and, when the binary
//! has one, into the run's log file. The file is the client's to name and make (its
//! `logging::create_log_file`): the engine knows nothing of where a game keeps its files.
//!
//! It is what the Bevy host's `LogPlugin` did: lines at `info` and above, wgpu's and naga's
//! chatter off, `RUST_LOG` to choose otherwise. In a browser (wasm32) `install` takes no file
//! and sends the lines to the page's console, as `LogPlugin` did there, and a panic's message
//! with them (without it a panic is a bare `unreachable` in the console).

use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// What is logged when `RUST_LOG` does not say (in a browser nothing can).
const DEFAULT_FILTER: &str = "info,wgpu=error,naga=warn";

/// Installs the process's log: to stderr, and into `file` if there is one (without colours).
/// A binary calls it once, before [`run_window`](super::run_window) or
/// [`run_headless`](super::run_headless); an error if a log is already installed.
#[cfg(not(target_arch = "wasm32"))]
pub fn install(file: Option<std::fs::File>) -> Result<(), String> {
    use tracing_subscriber::fmt;
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER));
    let to_file =
        (file).map(|file| (fmt::layer().with_ansi(false)).with_writer(std::sync::Mutex::new(file)));
    tracing_subscriber::registry()
        .with(to_file)
        .with(fmt::layer().with_writer(std::io::stderr))
        .with(filter)
        .try_init()
        .map_err(|e| e.to_string())
}

/// Installs the page's log: every line to the browser's console, and a panic's message there
/// too. The page's start calls it once, before `run_web`; an error if a log is already
/// installed.
#[cfg(target_arch = "wasm32")]
pub fn install() -> Result<(), String> {
    console_error_panic_hook::set_once();
    let console = tracing_wasm::WASMLayer::new(tracing_wasm::WASMLayerConfig::default());
    tracing_subscriber::registry()
        .with(console)
        .with(EnvFilter::new(DEFAULT_FILTER))
        .try_init()
        .map_err(|e| e.to_string())
}
