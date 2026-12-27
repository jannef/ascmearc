// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The engine's sound: the mixer of the set's buffers and the seam's plays
//! ([`ascmearc_engine::audio`]; docs/design/audio.md §6, `docs/dev/client.md` "The engine's
//! mixer" and "The desktop's output").
//!
//! For wasm32 it is the mixer alone (the web's audio module, `crates/ascmearc-worklet`): plain
//! Rust with no platform in it, `libm` for the pan and nothing else; **the mixer opens no
//! device and starts no thread**. An output (the desktop's callback, the web's worklet: one
//! source for both) owns a [`Mixer`] on its audio thread, a [`Feed`] on the host's, and rings
//! between them and the set-up thread.
//!
//! - [`feed`]: a frame's `Audio` → commands, on the host's thread: forwarding, nothing else.
//! - [`mix`]: the mixer: commands, buffers, forgets, and streams in; the device's frames,
//!   garbage, and misses out; nothing a real-time thread may not do.
//! - [`layout`]: the device's channels: mono, stereo, 2.1, quad, 5.0, 5.1, 7.0, 7.1, what the
//!   system says they are, and the Speakers setting.
//! - [`pool`]: the voices' places and the rule of who gives way ([`pool::decide`]).
//! - [`slots`]: the streams' slots (music, ambience): two places a slot, a gain of each
//!   stream's own, and how each left (docs/design/music.md §11.3).
//! - [`duck`], [`limiter`], [`ramp`]: ducking, the limiter, and the line every level moves in.
//! - [`ring`] and [`turns`]: a stream rendered ahead, its ring and whose turn it is; the desktop's
//!   render thread and the web's worker.
//! - [`wire`]: the commands as words, for the web's page to post to its worklet, where the same
//!   mixer runs in wasm (`crates/ascmearc-worklet`).
//!
//! Off the web the crate adds the desktop's output over any [`system::System`]:
//!
//! - `output`: the host's handle, [`Output`]: forwarding and news, on the game's thread.
//! - `setup`: the set-up thread: the device opened and reopened, the buffers made and kept.
//! - `streaming`: the set-up thread's streams: the makers, the pieces built, each slot's
//!   shadow, and the music resumed after a device change.
//! - `ahead`: the streams rendered ahead of the audio clock, on a thread of their own, into
//!   rings the audio thread only reads.
//! - `priority`: the render threads' priority (macOS's quality-of-service class), so that a
//!   busy machine or a window in the background does not starve them.
//! - `callback`: the audio thread's state: the mixer and its ends of the rings.
//! - `system`: what the set-up thread needs of a platform.
//!
//! And the platform: `device`, cpal's devices and, on macOS, where CoreAudio says the speakers
//! are; and [`sound`], the desktop hosts' handle on it all.

#[cfg(not(target_arch = "wasm32"))]
pub mod ahead;
#[cfg(not(target_arch = "wasm32"))]
pub mod callback;
#[cfg(not(target_arch = "wasm32"))]
pub mod device;
pub mod duck;
pub mod feed;
pub mod layout;
pub mod limiter;
pub mod mix;
#[cfg(not(target_arch = "wasm32"))]
pub mod output;
pub mod pool;
#[cfg(not(target_arch = "wasm32"))]
pub mod priority;
pub mod ramp;
pub mod ring;
#[cfg(not(target_arch = "wasm32"))]
pub mod setup;
pub mod slots;
#[cfg(not(target_arch = "wasm32"))]
pub mod sound;
#[cfg(not(target_arch = "wasm32"))]
pub mod streaming;
#[cfg(not(target_arch = "wasm32"))]
pub mod system;
pub mod turns;
pub mod wire;

pub use feed::Feed;
pub use layout::{Kind, Layout, Speaker};
pub use mix::{
    CACHE_MB_MAX, Command, Counts, DELAY_MAX, GAIN_MAX, Garbage, MISSES, Mixer, RATES, REFUSALS,
    Supply, TABLE, VOICES_MAX, cache_bytes,
};
#[cfg(not(target_arch = "wasm32"))]
pub use output::{Line, Output};
pub use slots::{Left, STREAMS};

#[cfg(test)]
mod duck_tests;
#[cfg(test)]
mod feed_tests;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod limiter_tests;
#[cfg(test)]
mod maths_tests;
#[cfg(test)]
mod mix_tests;
#[cfg(test)]
mod pool_tests;
#[cfg(test)]
mod ramp_tests;
#[cfg(test)]
mod stream_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod streaming_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod system_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod wire_tests;
