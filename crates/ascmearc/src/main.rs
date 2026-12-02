// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! Ascmearc game binary (`docs/dev/client.md`, "The crates"; #2227): the
//! client (the package's library, `lib.rs`) on the engine's host (`ascmearc_engine::host`).
//!
//! On the desktop (`desktop.rs`) it has the command line, the log file, and the crash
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

    fn sound(&mut self) -> Option<Box<dyn ascmearc::frontend::BufferMaker>> {
        self.0.sound()
    }

    fn streams(&mut self) -> Vec<(u16, Box<dyn ascmearc::frontend::StreamMaker>)> {
        self.0.streams()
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
