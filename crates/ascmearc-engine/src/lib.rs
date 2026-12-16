// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! Ascmearc's engine: the winit + wgpu host of the game's client (#2227; `docs/dev/client.md`).
//!
//! It depends on neither `ascmearc-core` nor the client (the `ascmearc` crate): the client
//! depends on it, for the seam, [`frontend`], which names nothing but `std` and itself (a test
//! there checks it). The engine's own code is beside it and may use other crates, each part
//! behind a feature that is off by default, so a crate that wants the seam alone compiles
//! nothing else:
//!
//! - [`audio`] (the `audio` feature): mixes the seam's sound, with no device;
//! - [`renderer`] (the `renderer` feature): draws the seam's frames with wgpu;
//! - [`host`] (the `host` feature): the window (for wasm32 a canvas of the page), the loop, and
//!   the input that drive a client;
//! - [`sound`] (off the web, with `host` or `audio-device`): a desktop host's sound, the
//!   window's and the terminal's, on the devices with `audio-device`.

#[cfg(feature = "audio")]
pub mod audio;
pub mod frontend;
#[cfg(feature = "host")]
pub mod host;
#[cfg(test)]
mod reference_tests;
#[cfg(feature = "renderer")]
pub mod renderer;
#[cfg(all(
    not(target_arch = "wasm32"),
    any(feature = "host", feature = "audio-device")
))]
pub mod sound;
