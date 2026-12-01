//! The engine's sound: the mixer of the set's buffers and the seam's plays
//! ([`frontend::audio`](crate::frontend::audio); docs/design/audio.md §6, `docs/dev/client.md`
//! "The engine's mixer"). Plain Rust with no platform in it, `libm` for the pan and nothing
//! else: **it opens no device and starts no thread**. An output (the desktop's callback, the
//! web's worklet: one source for both) owns a [`Mixer`] on its audio thread, a [`Feed`] on the
//! host's, and rings between them and the set-up thread.
//!
//! - [`feed`]: a frame's `Audio` → commands, on the host's thread: forwarding, nothing else.
//! - [`mix`]: the mixer: commands, buffers, and forgets in; the device's frames, garbage, and
//!   misses out; nothing a real-time thread may not do.
//! - [`layout`]: the device's channels: mono, stereo, 2.1, quad, 5.0, 5.1, 7.0, 7.1, what the
//!   system says they are, and the Speakers setting.
//! - [`pool`]: the voices' places and the rule of who gives way ([`pool::decide`]).
//! - [`duck`], [`limiter`], [`ramp`]: ducking, the limiter, and the line every level moves in.

pub mod duck;
pub mod feed;
pub mod layout;
pub mod limiter;
pub mod mix;
pub mod pool;
pub mod ramp;

pub use feed::Feed;
pub use layout::{Kind, Layout, Speaker};
pub use mix::{
    Command, Counts, DELAY_MAX, GAIN_MAX, Garbage, MISSES, Mixer, RATES, REFUSALS, Supply, TABLE,
    VOICES_MAX,
};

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
mod test_support;
