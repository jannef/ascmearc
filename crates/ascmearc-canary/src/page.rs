//! The canary on a page (wasm32; `docs/dev/client.md`, "The crates and the canary"): what the
//! Bevy web build's `main` does, on the engine's web host. There is no command line, no file,
//! and no process to exit: the flags are their defaults, the log is the browser's console,
//! and the saves and the settings are in the browser's storage, which is the client's own
//! business, as its save when the page is hidden is (`ascmearc`'s `storage.rs`).
//!
//! The page is `web/index.html`, the Bevy build's: it lays out the canvas and gives it the
//! keyboard, and tells the player that the game could not start when [`start`] panics (the
//! module's `init()` then rejects).

use crate::Hosted;
use ascmearc::Args;
use ascmearc_engine::host;

/// The page's canvas (`web/index.html`).
const CANVAS: &str = "ascmearc-canvas";

/// Starts the game on the page and returns: the browser calls the host from then on
/// ([`host::run_web`]). The log comes first, so that a panic of the start is told in the
/// console; a start that fails panics, which is how its page learns of it.
pub fn start() {
    // An error is a log already installed, which serves as well.
    let _ = host::log::install();
    let args = Args::from_env();
    let Ok(prepared) = ascmearc::prepare(&args) else {
        panic!("the game's settings or content could not be loaded");
    };
    let client = prepared.start(&args);
    if let Err(err) = host::run_web(Box::new(Hosted(client)), CANVAS) {
        panic!("{err}");
    }
}
