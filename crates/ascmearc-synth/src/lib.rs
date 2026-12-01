//! Ascmearc's synthesiser: numbers in, samples out (docs/design/audio.md).
//!
//! A [`Sound`] is up to a few [`Layer`]s of numbers in real units (seconds, hertz, decibels,
//! semitones). [`render`] turns one into mono samples at a device's rate: a pure function of
//! the sound, the rate, and a seed, with the same bits on every platform. Under it is the
//! streaming [`Voice`], which fills blocks and allocates nothing.
//!
//! The crate knows nothing of the game: no I/O, no clock, no threads, no `unsafe`. What makes
//! a rendering bit-exact (§4.7): every transcendental function is `libm`'s, there is no fused
//! multiply-add, the arithmetic is plain IEEE in a fixed order, and the phase and the seeds are
//! integers.
//!
//! This is the design's first step (§10, PR 1): the oscillators (band-limited pitched waves,
//! the noises, the shift register), the envelope, moves, jumps, vibrato, tremolo, `repeat`,
//! and the PC speaker's pitch. The filter, the rough stage, the DC blocker, and the loudness
//! measure are the next.
//!
//! - [`sound`]: the vocabulary's types.
//! - [`check`]: its ranges; [`validate`] refuses a number outside one, naming the field.
//! - `control`: every value that changes, as a closed formula of time.
//! - `osc`, `noise`: the waves.
//! - [`voice`]: the streaming voice and [`render`].
//! - [`stats`]: a rendering's hash and what its numbers say, for the tests and the reports.

pub mod check;
mod control;
mod noise;
mod osc;
pub mod sound;
pub mod stats;
pub mod voice;

pub use check::{Error, Problem, validate};
pub use sound::{Curve, Jump, Layer, Limits, Move, Sound, Tremolo, Vibrato, Wave};
pub use voice::{Voice, render};

#[cfg(test)]
mod check_tests;
#[cfg(test)]
mod control_tests;
#[cfg(test)]
mod golden_tests;
#[cfg(test)]
mod noise_tests;
#[cfg(test)]
mod osc_tests;
#[cfg(test)]
mod proptests;
#[cfg(test)]
mod rate_tests;
#[cfg(test)]
mod test_support;
