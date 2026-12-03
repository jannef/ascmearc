// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! Ascmearc's music between the score and the synthesiser (docs/design/music.md §10): plain
//! data and plain functions, with no ring and no clock, and no thread but the desktop's
//! [`Band`]'s.
//!
//! | Step | Function | Runs on | How often |
//! |---|---|---|---|
//! | pack | a [`Score`](ascmearc_score::score::Score), its [`Playback`] and patches, the numbers → bytes ([`pack()`]) | where the content loads | once a piece |
//! | time | bytes + a rate → the timed score ([`TimedScore::build`], in steps by [`TimedBuilder`]) | the set-up thread (web: the worker) | once a piece for each rate a device has |
//! | walk | a cursor over the timed score, driving the player ([`MusicStream`]) | the engine's render-ahead thread and the [`Band`]'s (web: the worklet) | every block |
//!
//! - [`playback`]: what the player needs besides the score (each voice's patch and its most
//!   notes at once, the hall; with the `serde` feature, read from a file), and what [`pack()`]
//!   refuses ([`Refusal`]).
//! - [`packed`]: a piece ⇄ bytes, and the one reader that checks what a piece may hold.
//! - `clock`: a piece's exact time at a rate, the only rounding being the score crate's
//!   `samples`; the loop's origins.
//! - `reading`: [`PackedPiece::read`] in bounded steps, which the build takes one at a time.
//! - [`timed`]: the timed score's layout, its build in steps (each under a millisecond for a
//!   piece at the notes' limit), [`timed_size`], and the player's
//!   [`Tables`](ascmearc_synth::Tables) over its bytes.
//! - `cursor`: the walk, the turn, and the [`Mark`] of a place.
//! - `stream`: the cursor and the player together ([`MusicStream`]), with the rate divisor,
//!   mono, and the balance and muffle.
//! - [`band`]: a crew of threads for a stream rendered ahead of the audio thread (the
//!   desktop's), each a fixed group of the player's voices.
//! - `render`: the whole chain ([`render()`]) to a buffer on one thread, the reference every golden holds.
//! - [`voices`]: the voice count, the most notes of a score that sound at once with their
//!   tails, at every rate; what the pool is held to.
//!
//! **The same bits everywhere**: the arithmetic of time is integers (`i128`, by the score
//! crate's proof), the values are fixed point turned into `f64` exactly, and the only float
//! operations here are IEEE 754's own (the crate's `clippy.toml` refuses the rest, and it calls
//! no `libm` function). `docs/dev/music.md` "The timed score" is the developer's note.

#![forbid(unsafe_code)]

use std::fmt;

pub mod band;
mod bytes;
mod clock;
mod cursor;
pub mod packed;
pub mod playback;
mod reading;
mod render;
#[doc(hidden)]
pub mod seam;
mod stream;
pub mod timed;
pub mod voices;

#[cfg(test)]
mod band_tests;
#[cfg(test)]
mod hall_tests;
#[cfg(test)]
mod placed_tests;
#[cfg(test)]
mod playback_tests;
#[cfg(test)]
mod proptests;
#[cfg(test)]
mod quality_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod voices_proptests;
#[cfg(test)]
mod voices_tests;

pub use band::Band;
pub use cursor::{Mark, Part};
pub use packed::{PackedPiece, PlaybackLimits, Ramp, RampParam, pack, tail_us};
pub use playback::{PlayVoice, Playback, Refusal, fit};
pub use render::{render, render_rears};
pub use stream::MusicStream;
pub use timed::{Progress, Quality, TimedBuilder, TimedScore, request, requested, timed_size};

/// Why a piece could not be packed, timed, or played. Its `Display` says what, for a log.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Bytes that are not what they were given as (a packed piece, a timed score, a request),
    /// or are damaged: what is wrong with them.
    Damaged(String),
    /// A device's rate that no piece is timed for: 8 000 to 768 000 Hz are.
    UnsupportedRate(u32),
    /// A piece whose work is past [`PlaybackLimits::budget`] at every rate it may be timed at:
    /// its voices at their peak, and the device's rate in Hz.
    OverBudget {
        /// The most voices that sound at once.
        peak: u32,
        /// The device's rate.
        rate: u32,
    },
    /// A value out of its range, a piece or a place the timing's arithmetic does not hold, or
    /// a call out of turn: what.
    Invalid(String),
}

impl Error {
    pub(crate) fn damaged(what: impl Into<String>) -> Error {
        Error::Damaged(what.into())
    }

    pub(crate) fn invalid(what: impl Into<String>) -> Error {
        Error::Invalid(what.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Damaged(what) | Error::Invalid(what) => f.write_str(what),
            Error::UnsupportedRate(rate) => write!(f, "a device at {rate} Hz"),
            Error::OverBudget { peak, rate } => write!(
                f,
                "a piece of {peak} voices has no rate within the budget at {rate} Hz"
            ),
        }
    }
}

impl std::error::Error for Error {}

impl From<ascmearc_synth::Error> for Error {
    fn from(e: ascmearc_synth::Error) -> Error {
        Error::Invalid(e.to_string())
    }
}

impl From<ascmearc_synth::bank::Error> for Error {
    fn from(e: ascmearc_synth::bank::Error) -> Error {
        Error::Damaged(e.to_string())
    }
}
