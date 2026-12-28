// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! Ascmearc's client: the game as a host sees it (`docs/dev/client.md`). Plain Rust
//! with no window: a binary reads the command line ([`Args`]), finds its folders
//! ([`locate`]), installs its host's log, loads what the game starts with ([`prepare`]),
//! starts the [`Client`]
//! ([`Prepared::start`]), and has its host call [`Client::frame`] once a frame.
//!
//! The game's binary does (`ascmearc-app`, on the engine's host, `ascmearc_host`); this
//! crate depends on the engine's seam alone, so a host of another kind needs no window or GPU.

// The frame's steps take what they read and write as parameters, and so take many.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod audio;
mod cli;
mod client;
#[cfg(not(target_arch = "wasm32"))]
mod desktop_entry;
mod game;
mod graveyard;
mod input;
mod logging;
mod looks;
#[cfg(not(target_arch = "wasm32"))]
mod mods;
#[cfg(not(target_arch = "wasm32"))]
mod move_data;
mod paths;
mod render;
mod save;
mod settings;
mod startup;
mod storage;
#[cfg(test)]
mod test_support;
mod ui;
mod utc;

// The seam's types live in the engine crate (docs/dev/client.md); the client names them as
// `crate::frontend`, as when they were a module of this crate.
pub use ascmearc_engine as frontend;
pub use audio::{MusicMaker, Stage};

pub use cli::Args;
pub use client::Client;
#[cfg(not(target_arch = "wasm32"))]
pub use desktop_entry::APP_ID;
#[cfg(not(target_arch = "wasm32"))]
pub use logging::create_log_file;
pub use startup::{Failed, Prepared, locate, prepare};
#[cfg(not(target_arch = "wasm32"))]
pub use startup::{desktop_entry, file_command};
#[cfg(target_arch = "wasm32")]
pub use storage::web::hook_page_hide;
