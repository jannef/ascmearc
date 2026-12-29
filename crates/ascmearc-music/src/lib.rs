// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! Music from a score to samples: a piece written as notes is packed as bytes, timed for a
//! device's sample rate, and walked block by block into a synthesiser's player, with the same
//! bits on every platform.
//!
//! It sits between two crates. `ascmearc-score` turns ABC text into a [`Score`], a list of
//! notes in exact time; `ascmearc-synth` turns a sound into samples, and its [`Player`] plays a
//! **patch** (a sound with a root key) as notes. This crate joins them in three steps:
//!
//! | Step | What | Function | How often |
//! |---|---|---|---|
//! | pack | a [`Score`], its [`Playback`] (which patch plays each voice), the patches, and the [`PlaybackLimits`] → bytes | [`pack()`] | once a piece |
//! | time | the bytes and a device's rate → a [`TimedScore`], every note on its sample | [`TimedScore::build`], or in bounded steps with [`TimedBuilder`] | once for each rate a piece plays at |
//! | play | a timed score → frames, a block at a time | [`MusicStream::render`] | every block |
//!
//! What neural networks sing or play of a piece ([`networks`]) is not the synthesiser's: [`sing`]
//! takes a breath of it from its notes to its sound, with the networks of `ascmearc-neural`, and
//! [`MusicStream::sung_by`] all of a piece's.
//!
//! [`render()`] times a packed piece and plays it whole, on one thread. The bytes are plain
//! data: a program may pack a piece in one place and time it in another, and a timed score's
//! bytes can be handed to another thread or another module as they are, with no score type in
//! sight.
//!
//! The crate has no I/O, no clock, and no `unsafe`. It starts threads in one place only, the
//! [`Band`], for a program that renders a large piece ahead of its audio thread; a
//! [`MusicStream`] alone renders on the caller's thread and, without networks' voices
//! ([`MusicStream::sung_by`]), allocates nothing as it plays.
//!
//! # Quick start
//!
//! A scale played twice on a sine patch, at 48 kHz:
//!
//! ```
//! use ascmearc_music::{MusicStream, Playback, PlaybackLimits, Quality, TimedScore, pack};
//! use ascmearc_score::expand::Limits;
//! use ascmearc_score::perform::file::{Defaults, Performance};
//! use ascmearc_score::perform::{Sources, compile_piece};
//! use ascmearc_synth::{Layer, Move, Sound, Wave};
//!
//! // The tune, compiled to notes with the score crate's standard performance.
//! let abc = "X:1\nT:Scale\nM:4/4\nL:1/8\nQ:1/4=120\nK:D\n|: DEFG ABcd :|\n";
//! let performance = Performance::default().voice("1"); // the tune's one voice
//! let compiled =
//!     compile_piece(&Sources::code(abc), &performance, &Defaults::standard(), &Limits::DEFAULT)?;
//!
//! // The patch: a sine at A4 (key 69), transposed for each note.
//! let mut layer = Layer::new(Wave::Sine);
//! layer.freq = Some(Move::fixed(440.0));
//! layer.attack = 0.005;
//! layer.decay = 0.1;
//! let mut sine = Sound::new("sine", vec![layer]);
//! sine.root = Some(69);
//!
//! // Pack, time, and play.
//! let playback = Playback::default().voice("1", "sine");
//! let packed = pack(&compiled.score, &playback, &[sine], &PlaybackLimits::DEFAULT)?;
//! let timed = TimedScore::build(&packed, 48_000, Quality::Auto)?;
//! let mut stream = MusicStream::new(timed)?;
//! let mut block = [0.0_f32; 2 * 512]; // 512 frames, left and right interleaved
//! let mut frames = 0;
//! while stream.render(&mut block) {
//!     frames += 512;
//! }
//! // Sixteen eighth notes at 120 crotchets a minute, then the last note's tail.
//! assert!((4 * 48_000..5 * 48_000).contains(&frames));
//! # Ok::<(), Box<dyn core::error::Error>>(())
//! ```
//!
//! The crate's `examples/wav.rs` does the same with [`render()`] and writes a WAV file.
//!
//! # Words
//!
//! - **Voice**: a note sounding, from its start to the end of its tail (the patch's release
//!   after the note ends). The player has a fixed pool of them ([`PlaybackLimits::voices`]);
//!   [`voices`] counts the most a piece ever sounds at once. (A *voice of the score*, a `V:` in
//!   the ABC, is a [`PlayVoice`] here, and a *channel* once packed.)
//! - **Lead**: the notes of a looped piece before its loop starts, played once.
//! - **Pass**: one time through the loop: the looped notes and the rest after them. A piece's
//!   passes follow one another for ever; [`TimedScore::loop_length`] is a pass's length in
//!   samples (a pass may be one sample longer, so that the loop never drifts).
//! - **Turn**: the moment the stream reaches a pass's end and begins the next pass: the notes
//!   that start after it are counted from the new pass's start, and the tails of the old pass
//!   ring on under them.
//! - **Hold**: a piece too costly for a device's rate is timed at that rate divided by a whole
//!   number ([`TimedScore::rate_divisor`]), and each frame is written that many times, so the
//!   stream still runs at the device's rate.
//! - **Mark**: a place in a playing piece ([`Mark`]), in the lead and first pass
//!   ([`Part::First`]) or in a later pass ([`Part::Later`]). It names the same beat at any rate,
//!   so a stream can stop and go on at another rate ([`MusicStream::at`]).
//! - **Tier** and **quality**: a patch may be a *section* of several players; a tier plays a
//!   share of them ([`PlaybackLimits::quality`]), and a [`Quality`] picks the tier.
//! - **Budget**: the work a stream may cost a second, in the synthesiser's planning voices
//!   ([`PlaybackLimits::budget`]); a piece past it is timed with a hold or at a lower tier.
//! - **Hall**: a reverb in the rear speakers. A piece that asks for one has **rears**: four
//!   samples a frame instead of two ([`MusicStream::rears`]).
//!
//! # The modules
//!
//! - [`playback`]: what the player needs besides the score (each voice's patch and its most
//!   notes at once, the hall; with the `serde` feature, read from a file), and what [`pack()`]
//!   refuses ([`Refusal`]).
//! - [`packed`]: a piece ⇄ bytes ([`pack()`], [`PackedPiece`]), and the one reader that checks
//!   what a piece may hold.
//! - [`timed`]: the timed score's layout, its build in steps (each well under a millisecond for
//!   a piece at the notes' limit), [`timed_size`], and the player's
//!   [`Tables`](ascmearc_synth::Tables) over its bytes; the qualities and the tiers.
//! - [`MusicStream`]: a timed score, a cursor over it, and a player: the rate's hold, mono, and
//!   the stream's balance and muffle ([`MusicStream::set_pan`], [`MusicStream::set_muffle`]).
//! - [`band`]: a crew of threads for a stream rendered ahead of the audio thread, each a fixed
//!   group of the player's voices. With the `std` feature only.
//! - [`workshop`]: threads that make the breaths of the networks' voices ahead of their time. With the
//!   `std` feature only.
//! - [`render()`]: the whole chain to a buffer on one thread.
//! - [`words`]: sung words, the table of the phonetic alphabet's signs, its reader, and when each
//!   sound is.
//! - [`networks`]: the voices that networks sing or play, as the program that runs them reads them.
//! - [`voices`]: the voice count, the most notes of a score that sound at once with their
//!   tails, at every rate; what the player's pool is held to.
//!
//! # The same bits everywhere
//!
//! The arithmetic of time is integers (`i128`, by the score crate's bound on a tempo map), the
//! values are fixed point turned into `f64` exactly, and the only float operations here are
//! IEEE 754's own (the crate's `clippy.toml` refuses the rest; [`sing`] takes the few others it
//! needs from `ascmearc-neural` and `libm`, which are the same everywhere). A piece rendered at a
//! rate is the same bits on every platform, whatever the block sizes it is rendered in and however
//! many threads render it.
//!
//! [`Score`]: ascmearc_score::score::Score
//! [`Player`]: ascmearc_synth::Player

#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[macro_use]
extern crate alloc;

use alloc::string::String;
use alloc::string::ToString;
use core::fmt;

#[cfg(feature = "std")]
pub mod band;
mod bytes;
mod chorus;
mod clock;
mod cursor;
mod kept;
mod making;
pub mod networks;
mod pace;
pub mod packed;
mod passages;
pub mod playback;
pub mod quick;
mod reading;
mod render;
mod resample;
pub mod said;
pub mod scenes;
pub mod section;
pub mod sing;
mod stream;
pub mod timed;
pub mod told;
pub mod tones;
pub mod voices;
pub mod words;
#[cfg(feature = "std")]
pub mod workshop;

/// The README's quick start, compiled and run as a doctest.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeQuickStart;

#[cfg(test)]
mod band_tests;
#[cfg(test)]
mod hall_tests;
#[cfg(test)]
mod networks_tests;
#[cfg(test)]
mod placed_tests;
#[cfg(test)]
mod playback_tests;
#[cfg(test)]
mod proptests;
#[cfg(test)]
mod quality_tests;
#[cfg(test)]
mod scenes_tests;
#[cfg(test)]
mod test_support;
#[cfg(all(test, feature = "serde"))]
mod told_tests;
#[cfg(test)]
mod tones_tests;
#[cfg(test)]
mod voices_proptests;
#[cfg(test)]
mod voices_tests;
#[cfg(test)]
mod words_tests;

#[cfg(feature = "std")]
pub use band::Band;
#[cfg(feature = "watched")]
pub use chorus::HeldDown;
#[cfg(feature = "watched")]
pub use chorus::soundings::{self, Sounding, SoundingId, Struck};
pub use chorus::{Artists, Cast, Given};
pub use cursor::{Mark, Part};
pub use packed::{PackedPiece, PlaybackLimits, Ramp, RampParam, pack, pack_sung};
pub use playback::{PlayVoice, Playback, Refusal, Scene, fit};
pub use render::{render, render_rears, render_stream};
pub use scenes::{Reel, Scenes, bind, unbind};
pub use section::Section;
pub use stream::MusicStream;
pub use timed::{
    Progress, Quality, Request, TimedBuilder, TimedScore, request, requested, timed_size,
};
pub use tones::Tones;
pub use words::{Alphabet, Language, WeakStop};
#[cfg(feature = "std")]
pub use workshop::Workshop;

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

impl core::error::Error for Error {}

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
