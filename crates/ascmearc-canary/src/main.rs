//! Ascmearc with no Bevy (`docs/dev/client.md`, "The crates and the canary"; #2227): the
//! client (the `ascmearc` library) on the engine's host (`ascmearc_engine::host`). The start,
//! the saves, and the settings are the main binary's (`ascmearc::prepare`): it is the same
//! game with another window under it.
//!
//! On the desktop (`desktop.rs`) it has the main binary's command line, log file, and crash
//! reports, and a `--capture` runs with no window. Built for wasm32 it is the game's page
//! (`page.rs`): the client on a canvas, with the browser's console for a log.

#[cfg(not(target_arch = "wasm32"))]
mod desktop;
#[cfg(target_arch = "wasm32")]
mod page;

use ascmearc::Client;
use ascmearc::frontend::{Frame, InputEvent};
use ascmearc_engine::host;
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

#[cfg(not(target_arch = "wasm32"))]
fn main() -> ExitCode {
    desktop::main()
}

/// On a page `main` is the module's start (wasm-bindgen calls it as the module is
/// initialised): it sets the game going and returns.
#[cfg(target_arch = "wasm32")]
fn main() -> ExitCode {
    page::start();
    ExitCode::SUCCESS
}
