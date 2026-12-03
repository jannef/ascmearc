// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! Ascmearc's scores: ABC 2.1 text to the events a synthesiser plays (docs/design/music.md).
//!
//! The design's stages are text → syntax tree → timeline → score (§5.1). The first
//! (§16, M1): [`abc::parse`] reads a file into [`abc::AbcFile`], a tree of what was written
//! with where, or refuses it with a line, a column, the construct, and the section of the
//! standard; strictly under a `%abc-2.1` first line, and loosely, as the standard's §2.1 asks,
//! when the file names no version or an older one. [`expand`] unrolls a tune into its Timeline (M2a), [`time::TempoMap`] turns
//! its positions into exact seconds and samples (§7.3, M2b), and [`perform`] makes a Timeline
//! and its performance file into a [`score::Score`], the event list (§6, §7; M2c), beside the
//! compile's [`report::Report`] (the bars, the notes' places, the warnings), which nothing that
//! plays the score needs; [`midi`] exports a score as MIDI files (§13, M2d). The crate ships its own defaults
//! ([`perform::file::Defaults::standard`]) and a performance can be built in code, so ABC text
//! becomes a score with no file at all (the example in [`perform`]).
//!
//! The crate knows nothing of the game: no dependency but `serde_spanned` (and `serde`, for the
//! performance file), no I/O, no clock, no threads, no
//! `unsafe`, and **no floating-point arithmetic** (§14), which the lint below and
//! `float_tests` hold it to. Time is rationals and values are fixed point ([`fixed`]), so that
//! a piece compiles to the same events on every machine.
//!
//! `docs/dev/music.md` is the developer's note; `corpus/` holds the conformance cases.

#![deny(clippy::float_arithmetic)]

pub mod abc;
pub mod dump;
pub mod expand;
pub mod fixed;
pub mod midi;
pub mod pattern;
pub mod perform;
pub mod report;
pub mod score;
pub mod time;

#[cfg(test)]
mod float_tests;
