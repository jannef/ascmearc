// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! A synthesiser for retro sound effects and music: a sound as numbers in, samples out.
//!
//! A [`Sound`] is up to a few [`Layer`]s of numbers in real units (seconds, hertz, decibels,
//! semitones). [`render`] turns one of its slots into samples at a device's rate (one channel, or
//! two for a stereo sound, and a feed for a subwoofer if it asks for one), as loud as every other
//! sound: a pure function of the sound, the rate, the slot, and the mix's numbers, with the same
//! bits on every platform. Under it is the streaming [`Voice`], which fills blocks and allocates
//! nothing once it is made. A sound with a `root` can be a **patch**, which the [`Player`] plays as
//! notes: transposed, held for each note's length, and summed into two channels.
//!
//! The crate has no I/O, no clock, no threads, and no `unsafe`. When and where a sound plays
//! (buses, priorities, places in a world) is the caller's.
//!
//! # Quick start
//!
//! A coin: a square wave that jumps up a fourth, rendered at 48 kHz.
//!
//! ```
//! use ascmearc_synth::{Jump, Layer, Limits, Loudness, Move, Sound, Wave, render, validate};
//!
//! let mut layer = Layer::new(Wave::Pulse); // a pulse at half duty: a square
//! layer.freq = Some(Move::fixed(988.0)); // B5, in Hz
//! layer.jumps = vec![Jump { at: 0.08, semitones: 5.0 }]; // then E6
//! layer.hold = 0.1; // seconds at full
//! layer.decay = 0.3; // seconds to silence
//! let coin = Sound::new("coin", vec![layer]);
//! validate(&coin, &Limits::CEILING)?;
//!
//! let rendering = render(&coin, 48_000, 0, &Loudness::DEFAULT)?;
//! assert_eq!(rendering.channels, 1);
//! assert!(rendering.samples.iter().all(|sample| (-1.0..=1.0).contains(sample)));
//! # Ok::<(), ascmearc_synth::Error>(())
//! ```
//!
//! The crate's README has the same in a file's form (the `serde` feature), and a note played by the
//! [`Player`] ([`Player::note`]).
//!
//! # The modules
//!
//! - [`sound`]: the vocabulary's types; with the `serde` feature, `File` reads them from their file
//!   form and writes them to it (its defaults left out, and they read back equal). How the types
//!   grow without breaking a caller (`#[non_exhaustive]`, made with `new`) is in its notes.
//! - [`check`]: its ranges ([`check::range`]); [`validate`] refuses a number outside one with an
//!   [`Error`] naming the field, and [`validate_patch`] holds a sound with a `root` to what a
//!   **patch** is.
//! - [`slot`]: a sound's slots, their seeds, and their jitter.
//! - [`voice`]: the streaming voice, a layer's pan, and [`render`], which makes the rendering equal
//!   and cuts a spaced sound's silent end; [`render_unlevelled`] renders without.
//! - [`loudness`]: ITU-R BS.1770's measures, and the mix's numbers a rendering is made equal by.
//! - [`finish`]: [`render`]'s end in bounded steps, to the same bits: the measure, the scale, and
//!   the trim, a block of frames at a time; and [`InSteps`], the whole of `render` in such steps,
//!   for a thread that renders while it takes messages.
//! - [`player`]: a fixed pool of note voices, the [`Tables`] they read their ramps and curves from
//!   by index, the control grid, and the sum in two channels; and [`Player::note`], one note by its
//!   key, length, and gain, with no tables ([`NoTables`]).
//! - [`section`]: one written note played by a section of players, each a little different.
//! - [`level`]: a patch's level, measured in bounded steps: what [`Patch::level`] holds, so a patch
//!   is balanced against a reference by whoever builds a [`Setup`].
//! - [`cost`](mod@cost): what a patch's note voice costs, for a budget of work rather than of
//!   voices.
//! - [`crew`]: who renders a player's groups of voices; [`InTurn`], one after another. A crew of
//!   threads is the caller's: this crate has none.
//! - [`place`]: a stream placed in a world: its balance and its muffle, moving smoothly.
//! - [`bank`]: a list of sounds as bytes and back, with its own version, for a container of sounds;
//!   damaged bytes are a [`bank::Error`].
//!
//! Inside, not public: every value that changes as a closed formula of time; the waves,
//! band-limited, and the noises; a layer's bank of partials at free ratios, each with its own fall
//! (the struck metals); unison and the plucked string's tuned delay line; the filters; the crush
//! and the drive; the brass and woodwinds' dynamic low-pass, scoop, breath noise, and formant
//! peaks; a singer's vocal tract and unsteady pitch; and the echo, the room, the hall ([`Hall`]),
//! and the subwoofer feed's low-pass.
//!
//! `stats` (a rendering's hash and what its numbers say) is public for tests and reports only, and
//! hidden from the docs: it is not part of the API.
//!
//! # Bit-exact everywhere: the float allowlist
//!
//! The same sound, rate, and slot give the same bits on macOS, Linux, Windows, and in the browser,
//! so a test can hold a rendering by its hash. What is covered exactly: one version of this crate,
//! with the `libm` it pins (`=0.2.16`, so a downstream lockfile cannot pick another), on any target
//! but x86 without SSE2 (below). A new version of either may change a rendering's bits; the crate's
//! hash tests say whether it did. That rests on two lists, and each is enforced.
//!
//! **What the standard library may do with a float here**: only what IEEE 754 defines to the
//! last bit, which is the arithmetic (`+ − × ÷`), comparisons, `abs`, `min`, `max`, `clamp`,
//! and conversions. (`min` and `max` leave one thing open, which zero comes back when one
//! argument is +0 and the other −0; no call here can be given both.) Every `std` method whose
//! last bits are the platform's is refused by clippy (`disallowed-methods`, in this crate's
//! `clippy.toml`): the trigonometric, hyperbolic, exponential, logarithmic, and power
//! functions, `cbrt`, `hypot`, and the gamma functions, and with them `mul_add` (a fused
//! multiply-add rounds once where the two-step form rounds twice, and not every target has
//! one) and `powi` (its precision is unspecified). The lint runs on everything but the tests,
//! which use the platform's maths as their second opinion and compare within tolerances.
//!
//! **Which `libm` functions may be called**: `libm` is pure Rust, so each gives the same bits
//! everywhere. The list is kept short so that each entry is a function someone has looked at:
//!
//! | Function | Used for |
//! |---|---|
//! | `sin`, `cos` | the sine's table (`build.rs`), the pans, the tail's fade, the reports' transform, a pluck's tuning |
//! | `tan` | the filters' and the K-weighting's corners, always under a quarter turn |
//! | `atan` | the brown noise's power, once a layer; a pluck's low-pass's delay |
//! | `exp`, `exp2`, `pow` | the envelope's fall's table (`build.rs`), moves and semitones, decibels to gains, a pluck's loss, unison's cents |
//! | `log2`, `log10` | a move's span in octaves, a loudness in decibels |
//! | `sqrt` | levels, a pluck's pole |
//! | `floor`, `ceil`, `round` | phases, lengths, the crush's steps |
//!
//! `tests/libm_allowlist.rs` reads the crate's sources and fails on a call of any other `libm`
//! function, or on `libm` reached in any way but `libm::name(`. To add a function: add it to
//! that test's list and to this table, in the same change.
//!
//! **`libm`'s per-architecture routines do not change a bit.** With its `arch` feature `libm` takes
//! a few functions from the processor. This crate asks for `libm` without it, but Cargo adds up
//! what every crate in a build asks for, so another crate of the same build can turn it on. Nothing
//! here may depend on which, and nothing does. In `libm` 0.2.16 (its `src/math/arch/mod.rs`, and
//! the `select_implementation!` of each function):
//!
//! | Target | From the processor with `arch` |
//! |---|---|
//! | x86-64 | `sqrt`, `fma` |
//! | aarch64 | `sqrt`, `fma`, `rint` |
//! | wasm32 | none (six, `sqrt` among them, with a nightly compiler's intrinsics only) |
//! | x86 without SSE2 | `ceil`, `floor`, `exp`, `exp2`, `arch` or not: not covered |
//!
//! Every one of those but the last row's `exp` and `exp2` is an operation IEEE 754 defines to the
//! last bit, so the processor's and the pure-Rust routine give the same bits. Of the thirteen above
//! they touch `sqrt` (and `pow` with an exponent of exactly one half, which is `sqrt`), and on no
//! other target anything else; `fma` and `rint` are called by none of the thirteen.
//! `tests/libm_allowlist.rs` holds `sqrt`, `floor`, and `ceil` to their exact values, so it passes
//! with `arch` on and off; and the game's workspace fails a test when the `libm` it pins is no
//! longer the one named here: read the new one against this paragraph, then name it.

#![cfg_attr(not(feature = "std"), no_std)]
#![deny(missing_docs)]
// The tests' second opinion is the platform's own maths, within tolerances.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

#[macro_use]
extern crate alloc;

pub mod bank;
mod brass;
mod breath;
pub mod check;
mod control;
pub mod cost;
pub mod crew;
mod filter;
pub mod finish;
#[cfg(feature = "serde")]
mod form;
mod formant;
mod lanes;
pub mod level;
pub mod loudness;
mod noise;
mod note;
pub mod numbers;
#[cfg(test)]
mod numbers_tests;
mod osc;
mod partials;
pub mod phone;
pub mod place;
pub mod player;
mod pluck;
mod rough;
pub mod section;
mod singer;
mod singer_numbers;
pub mod slot;
pub mod sound;
mod space;
#[doc(hidden)]
pub mod stats;
mod unison;
pub mod voice;
mod winds;

/// The README's quick start, compiled and run as a doctest.
#[cfg(all(doctest, feature = "serde"))]
#[doc = include_str!("../README.md")]
struct ReadmeQuickStart;

pub use check::{Error, Problem, validate, validate_patch};
pub use cost::cost;
pub use crew::{Crew, InTurn, Job};
pub use finish::{Finish, InSteps};
#[cfg(feature = "serde")]
pub use form::File;
pub use level::Level;
pub use loudness::Loudness;
pub use note::{tail_samples, tail_seconds, tail_us};
pub use phone::{Phone, VOICELESS};
pub use player::{Group, NoTables, Param, Patch, Player, Ramp, Setup, Start, Tables, pan_gains};
pub use sound::{
    Apart, Breath, Curve, Echo, FORMANTS, Formant, Formants, Glottis, Growl, Jitter, Join, Jump,
    Layer, Life, Limits, MAX_PARTIALS, Move, Onset, Part, Partial, PatchLimits, Pluck, Register,
    Reverb, Say, Scoop, Singer, Sound, Swing, Tract, Tremolo, Unison, Vibrato, Vowel, VowelRow,
    Wander, Wave,
};
pub use space::Hall;
pub use voice::{Measured, Rendering, Voice, render, render_muffled, render_unlevelled};

#[cfg(test)]
mod bank_tests;
#[cfg(test)]
mod check_tests;
#[cfg(test)]
mod control_tests;
#[cfg(test)]
mod cost_tests;
#[cfg(test)]
mod filter_tests;
#[cfg(test)]
mod finish_tests;
#[cfg(test)]
mod golden_tests;
#[cfg(test)]
mod level_tests;
#[cfg(test)]
mod loudness_tests;
#[cfg(test)]
mod noise_tests;
#[cfg(test)]
mod note_tests;
#[cfg(test)]
mod osc_tests;
#[cfg(test)]
mod partials_tests;
#[cfg(test)]
mod patch_tests;
#[cfg(test)]
mod phone_tests;
#[cfg(test)]
mod place_tests;
#[cfg(test)]
mod proptests;
#[cfg(test)]
mod rate_tests;
#[cfg(test)]
mod rough_tests;
#[cfg(test)]
mod singer_tests;
#[cfg(test)]
mod slot_tests;
#[cfg(test)]
mod space_tests;
#[cfg(test)]
mod strings_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod winds_tests;
