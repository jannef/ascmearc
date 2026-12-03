// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! Ascmearc's synthesiser: numbers in, samples out (docs/design/audio.md).
//!
//! A [`Sound`] is up to a few [`Layer`]s of numbers in real units (seconds, hertz, decibels,
//! semitones). [`render`] turns one of its slots into samples at a device's rate (one channel,
//! or two for a stereo sound, and a feed for a subwoofer if it asks for one), as loud as every
//! other sound: a pure function of the sound, the rate, the slot, and the mix's numbers, with
//! the same bits on every platform. Under it is the streaming [`Voice`], which fills blocks and
//! allocates nothing once it is made. A sound with a `root` can be a **patch**, which the
//! [`Player`] plays as notes: transposed, held for each note's length, and summed into two
//! channels (docs/design/music.md §9).
//!
//! The crate knows nothing of the game: no I/O, no clock, no threads, no `unsafe`. How a game
//! plays its sounds (their buses, priorities, cooldowns, and places in the world) is the game's:
//! Ascmearc's is `ascmearc-sfx`, with the sound set its host renders from.
//!
//! - [`sound`]: the vocabulary's types; with the `serde` feature, `form` reads them from the
//!   files' form and writes them to it (`File`: a tool can save the sounds it makes, its
//!   defaults left out, and they read back equal). How the types grow without breaking a caller (`#[non_exhaustive]`, made with
//!   `new`) is in its notes.
//! - [`check`]: its ranges ([`check::range`]); [`validate`] refuses a number outside one with
//!   an [`Error`] naming the field, and [`validate_patch`] holds a sound with a `root` to what a
//!   **patch** is (music §9.1).
//! - [`slot`]: a sound's slots, their seeds, and their jitter.
//! - `control`: every value that changes, as a closed formula of time.
//! - `osc`, `noise`: the waves.
//! - `partials`: a layer's bank of partials at free ratios, each with its own fall: the struck
//!   metals (docs/design/synth-orchestra/percussion.md).
//! - `unison`, `pluck`: a layer's oscillator as a section of copies, and the plucked string's
//!   tuned delay line (docs/design/synth-orchestra/strings.md).
//! - `filter`: a layer's low-pass and high-pass, and the sound's two: the band's top and the
//!   DC blocker.
//! - `rough`: `crush_rate`, `crush_bits`, and `drive`.
//! - `brass`, `breath`, `formant`, and `winds` (their checks): the orchestra's brass and
//!   woodwinds, a low-pass that follows a note's dynamic, a scoop onto the pitch, a breath
//!   noise inside a layer, and formant peaks (docs/design/synth-orchestra/brass-winds.md).
//! - `space`: the sound's echo and room, music's hall ([`Hall`]), and the LFE feed's low-pass.
//! - [`voice`]: the streaming voice, a layer's pan, and [`render`], which makes the rendering
//!   equal and cuts a spaced sound's silent end; [`render_unlevelled`] renders without.
//! - [`loudness`]: ITU-R BS.1770's measures, and the mix's numbers a rendering is made equal
//!   by.
//! - [`finish`]: [`render`]'s end in bounded steps, to the same bits: the measure, the scale,
//!   and the trim, a block of frames at a time; and [`InSteps`], the whole of `render` in such
//!   steps, for a maker that renders while it takes messages.
//! - `note`: a patch played at a pitch for a length: the streaming voice transposed, held,
//!   and started at an age if asked (docs/design/music.md §9.2).
//! - [`player`]: a fixed pool of note voices, the [`Tables`] they read their ramps and curves
//!   from by index, the control grid, and the sum in two channels (music §9.3); and
//!   [`Player::note`], one note by its key, length, and gain, with no tables ([`NoTables`]).
//! - [`level`]: a patch's level, measured in bounded steps: what [`Patch::level`] holds, so a
//!   patch is balanced against the mix's reference by whoever builds a [`Setup`].
//! - [`crew`]: who renders a player's groups of voices; [`InTurn`], one after another. A
//!   crew of threads is another crate's: this one has none.
//! - [`place`]: a stream placed in the world: its balance and its muffle, moving smoothly
//!   (docs/dev/music.md "A piece placed in the world").
//! - [`bank`]: a list of sounds as bytes and back, with its own version: what a piece of music
//!   (its patches) and a game's container of sounds store their sounds with; damaged bytes are
//!   a [`bank::Error`].
//!
//! `stats` (a rendering's hash and what its numbers say) is public for the workspace's tests
//! and reports only, and hidden from the docs: it is not part of the API.
//!
//! # Bit-exact everywhere: the float allowlist
//!
//! The same sound, rate, and slot give the same bits on macOS, Linux, Windows, and in the
//! browser (§4.7), so a test can hold a rendering by its hash. What is covered exactly: one
//! version of this crate, with the `libm` it pins (`=0.2.16`, so a downstream lockfile cannot
//! pick another), on any target. A new version of either may change a rendering's bits; the
//! crate's hash tests say whether it did. That rests on two lists, and each is enforced.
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
//! | `sin`, `cos` | the sine wave, vibrato, tremolo, the tail's fade, the reports' transform, a pluck's tuning |
//! | `tan` | the filters' and the K-weighting's corners, always under a quarter turn |
//! | `atan` | the brown noise's power, once a layer; a pluck's low-pass's delay |
//! | `exp`, `exp2`, `pow` | the envelope's fall, moves and semitones, decibels to gains, a pluck's loss, unison's cents |
//! | `log2`, `log10` | a move's span in octaves, a loudness in decibels |
//! | `sqrt` | levels, a pluck's pole |
//! | `floor`, `ceil`, `round` | phases, lengths, the crush's steps |
//!
//! `tests/libm_allowlist.rs` reads the crate's sources and fails on a call of any other `libm`
//! function, or on `libm` reached in any way but `libm::name(`. To add a function: add it to
//! that test's list and to this table, in the same change.
//!
//! **`libm`'s per-architecture routines do not change a bit.** With its `arch` feature `libm`
//! takes a few functions from the processor. This crate asks for `libm` without it, but Cargo
//! adds up what every crate in a build asks for, and `fontdue` (through `core_maths`) asks
//! for it: `arch` is on in the game, in xtask, and in `cargo test --workspace`, and off only
//! when this crate is built alone. Nothing here may depend on which, and nothing does. In
//! `libm` 0.2.16 (its `src/math/arch/mod.rs`, and the `select_implementation!` of each
//! function):
//!
//! | Target | From the processor with `arch` |
//! |---|---|
//! | x86-64 | `sqrt`, `fma` |
//! | aarch64 | `sqrt`, `fma`, `rint` |
//! | wasm32 | none (six, `sqrt` among them, with a nightly compiler's intrinsics only) |
//! | x86 without SSE2 | `ceil`, `floor`, `exp`, `exp2`, `arch` or not: not a target here |
//!
//! Every one of those but the last row's `exp` and `exp2` is an operation IEEE 754 defines to
//! the last bit, so the processor's and the pure-Rust routine give the same bits. Of the
//! thirteen above they touch `sqrt` (and `pow` with an exponent of exactly one half, which is
//! `sqrt`), and on no target of the game anything else; `fma` and `rint` are called by none of
//! the thirteen. `tests/libm_allowlist.rs` holds `sqrt`, `floor`, and `ceil` to their exact
//! values, so it passes with `arch` on and off, and it fails when the `libm` the workspace pins
//! (its `Cargo.toml`) is no longer the one named here: read the new one against this
//! paragraph, then name it.

// The tests' second opinion is the platform's own maths, within tolerances.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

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
mod osc;
mod partials;
pub mod place;
pub mod player;
mod pluck;
mod rough;
pub mod section;
pub mod slot;
pub mod sound;
mod space;
#[doc(hidden)]
pub mod stats;
mod unison;
pub mod voice;
mod winds;

pub use check::{Error, Problem, validate, validate_patch};
pub use cost::cost;
pub use crew::{Crew, InTurn, Job};
pub use finish::{Finish, InSteps};
#[cfg(feature = "serde")]
pub use form::File;
pub use level::Level;
pub use loudness::Loudness;
pub use note::{tail_samples, tail_seconds};
pub use player::{Group, NoTables, Param, Patch, Player, Ramp, Setup, Start, Tables};
pub use sound::{
    Breath, Curve, Echo, Formant, Jitter, Jump, Layer, Limits, MAX_PARTIALS, Move, Onset, Partial,
    PatchLimits, Pluck, Reverb, Scoop, Sound, Tremolo, Unison, Vibrato, Wave,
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
mod place_tests;
#[cfg(test)]
mod proptests;
#[cfg(test)]
mod rate_tests;
#[cfg(test)]
mod rough_tests;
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
