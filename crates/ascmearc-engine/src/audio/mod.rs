//! The engine's sound: the mixer of the seam's buffers and plays
//! ([`frontend::audio`](crate::frontend::audio); docs/design/audio.md §6, `docs/dev/client.md`
//! "The engine's mixer"). Plain Rust with no platform in it: **it opens no device**. An
//! output (a desktop's callback, later) owns a [`Mixer`] on its audio thread and a [`Feed`] on
//! the host's, with a queue of [`Command`]s one way and of [`Garbage`] the other.
//!
//! - [`feed`]: a frame's `Audio` → commands, on the host's thread.
//! - [`mix`]: the mixer: commands in, stereo frames out, with nothing a real-time thread may
//!   not do.
//! - [`pool`]: the voices' places and the rule of who gives way ([`pool::decide`], which a
//!   browser's output shares).
//! - [`stream`]: streaming voices (music, ambience) and the contract their sequencer writes to.
//! - [`duck`], [`limiter`], [`ramp`]: ducking, the limiter, and the line every level moves in.

pub mod duck;
pub mod feed;
pub mod limiter;
pub mod mix;
pub mod pool;
pub mod ramp;
pub mod stream;

pub use feed::Feed;
pub use mix::{Command, Counts, DELAY_MAX, Garbage, Mixer, Play, SLOTS, VOICES_MAX};
pub use stream::{Change, QUEUE, STREAMS_MAX, Start, StreamEvent, TRACKS};

#[cfg(test)]
mod duck_tests;
#[cfg(test)]
mod feed_tests;
#[cfg(test)]
mod limiter_tests;
#[cfg(test)]
mod mix_tests;
#[cfg(test)]
mod pool_tests;
#[cfg(test)]
mod ramp_tests;
#[cfg(test)]
mod test_support;
