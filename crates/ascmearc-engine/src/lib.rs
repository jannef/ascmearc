//! Ascmearc's engine: the winit + wgpu host that replaces Bevy (#2227; `docs/dev/client.md`).
//!
//! It depends on neither `ascmearc-core` nor the client (the `ascmearc` crate): the client
//! depends on it, for the seam. For now the crate is only that seam, [`frontend`], which names
//! nothing but `std` and itself (a test there checks it); the engine's own code comes beside it
//! and may use other crates, the seam may not.

pub mod frontend;
