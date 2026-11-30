//! Ascmearc's engine: the winit + wgpu host that replaces Bevy (#2227; `docs/dev/client.md`).
//!
//! It depends on neither `ascmearc-core` nor the client (the `ascmearc` crate): the client
//! depends on it, for the seam, [`frontend`], which names nothing but `std` and itself (a test
//! there checks it). The engine's own code is beside it and may use other crates, each part
//! behind a feature that is off by default, so the Bevy client compiles the seam alone:
//!
//! - [`renderer`] (the `renderer` feature): draws the seam's frames with wgpu;
//! - [`host`] (the `host` feature): the window (for wasm32 a canvas of the page), the loop, and
//!   the input that drive a client;
//! - [`record`] (the `record` feature): frames as bytes, for the parity tool.

pub mod frontend;
#[cfg(feature = "host")]
pub mod host;
#[cfg(feature = "record")]
pub mod record;
#[cfg(feature = "renderer")]
pub mod renderer;
