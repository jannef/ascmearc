// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! Ascmearc game binary (`docs/dev/client.md`, "The crates"): the client (the `ascmearc` crate)
//! on the engine's host (`ascmearc_host`).
//!
//! On the desktop (`desktop.rs`) it has the command line, the log file, and the crash
//! reports, and a `--capture` runs with no window. Built for wasm32 it is the game's page
//! (`page.rs`): the client on a canvas, with the browser's console for a log.

// The release `.exe` on Windows is a GUI program: no console opens beside the window. Its
// stderr and stdout then print nowhere (attaching to a parent's console takes `unsafe`, which the
// workspace forbids); the log file has the logs. A debug build keeps its console.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
mod desktop;
#[cfg(target_arch = "wasm32")]
mod page;

use std::process::ExitCode;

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
