//! Ascmearc's client: the game as a host sees it (`docs/dev/client.md`, #2227). Plain Rust
//! with no Bevy and no window: a binary reads the command line ([`Args`]), loads what the game
//! starts with ([`prepare`]), installs its host's log, starts the [`Client`]
//! ([`Prepared::start`]), and has its host call [`Client::frame`] once a frame.
//!
//! Two binaries do: this package's own (`main.rs`, the Bevy host, behind the `bevy` feature,
//! which is on by default) and `ascmearc-canary` (the engine's host), which depends on this
//! library without that feature and so builds no Bevy.

// The frame's steps were Bevy systems, and still take as many parameters as those did.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod cli;
mod client;
mod game;
mod graveyard;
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
mod startup;
mod storage;
mod ui;
mod utc;

// The seam's types live in the engine crate (docs/dev/client.md); the client names them as
// `crate::frontend`, as when they were a module of this crate.
pub use ascmearc_engine::frontend;

pub use cli::Args;
pub use client::Client;
#[cfg(not(target_arch = "wasm32"))]
pub use logging::create_log_file;
#[cfg(not(target_arch = "wasm32"))]
pub use startup::file_command;
pub use startup::{Failed, Prepared, prepare};
