// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! Music written as ABC text, compiled to the events a synthesiser plays, and exported as
//! MIDI files.
//!
//! [ABC](https://abcnotation.com/) is a plain-text notation for music: `K:G` sets a key, `GABc`
//! are notes, `|:` and `:|` a repeat. This crate reads *The abc music standard 2.1* in four
//! stages, text → syntax tree → timeline → score:
//!
//! 1. [`abc::parse`] reads a file into [`abc::AbcFile`], a tree of what was written with where,
//!    or refuses it with a line, a column, the construct, and the section of the standard. A
//!    file whose first line is `%abc-2.1` is read **strictly**; one that names no version, or
//!    an older one, is read **loosely**, as the standard asks: a short list of rules (bars that
//!    do not add up, ties that cannot be joined, a few old forms) become warnings
//!    ([`abc::ast::Reading`]).
//! 2. [`expand`](expand::expand) unrolls a tune into its [`Timeline`](expand::Timeline): every
//!    note at its time in whole notes, repeats, endings, and parts played out, the key and
//!    accidentals applied, ties joined.
//! 3. [`perform`] makes a Timeline and a **performance** (how loud a dynamic is, how much of a
//!    note sounds, each voice's pan and gain, tempo changes, the loop) into a
//!    [`Score`](score::Score), the event list, beside the compile's [`report::Report`] (the
//!    bars, the notes' places in the text, the warnings), which nothing that plays the score
//!    needs. The crate has its own defaults ([`perform::file::Defaults::standard`]) and a
//!    performance can be built in code, so ABC text becomes a score with no file at all; with
//!    the `serde` feature a performance is read from TOML ([`perform::file`] has its format).
//! 4. [`time::TempoMap`] turns the score's positions into exact seconds and samples, and
//!    [`midi`] exports a score as a Standard MIDI File. [`join`] makes one score of two, for pieces
//!    that run on into each other.
//!
//! # Quick start
//!
//! ABC text to the bytes of a `.mid`:
//!
//! ```
//! use ascmearc_score::expand::Limits;
//! use ascmearc_score::perform::file::{Defaults, Performance};
//! use ascmearc_score::perform::{Sources, compile_piece};
//!
//! let abc = "X:1\nT:Scale\nM:4/4\nL:1/8\nQ:1/4=120\nK:C\nCDEF GABc|\n";
//! let performance = Performance::default().voice("1"); // the tune's one voice, as written
//! let compiled =
//!     compile_piece(&Sources::code(abc), &performance, &Defaults::standard(), &Limits::DEFAULT)?;
//! assert_eq!(compiled.score.notes.len(), 8);
//!
//! let mid: Vec<u8> = ascmearc_score::midi::smf(&compiled.score, &compiled.report.bars)?;
//! assert!(mid.starts_with(b"MThd"));
//! # Ok::<(), Box<dyn core::error::Error>>(())
//! ```
//!
//! # Errors
//!
//! Every stage that reads text speaks in one [`Diagnostic`] (its text, its severity, its line
//! and column, and for the score the construct and the standard's section) and refuses its
//! input with [`Diagnostics`], so a caller handles one error type whichever stage stopped.
//! Its `Display` is `12:7: tuplet: ... (ABC 2.1 §4.13)`. A bare "§" in these docs is a section
//! of the [ABC 2.1 standard](https://abcnotation.com/wiki/abc:standard:v2.1).
//!
//! The types another program reads but does not build are `#[non_exhaustive]`, with
//! constructors, and the representations that are the crate's own are behind accessors, so
//! that the API can grow without a break.
//!
//! # Exact everywhere
//!
//! No dependency by default (the `serde` feature brings `serde` and `serde_spanned`, to read a
//! performance from TOML), no I/O, no clock, no threads, no `unsafe`, and **no floating-point
//! arithmetic**, which a lint holds the crate to. Time is exact fractions ([`time::Time`]) and
//! values are fixed point ([`fixed`]), so a piece compiles to the same events on every machine,
//! and the only rounding of time there is, seconds to a sample, is [`time::samples`].

#![cfg_attr(not(feature = "std"), no_std)]
#![deny(clippy::float_arithmetic)]
#![deny(missing_docs)]

#[macro_use]
extern crate alloc;

pub mod abc;
pub mod diagnostic;
pub mod dump;
pub mod expand;
pub mod fixed;
pub mod join;
pub mod midi;
pub mod perform;
pub mod report;
pub mod score;
pub mod time;

pub use diagnostic::{Diagnostic, Diagnostics};

/// The README's quick start, compiled and run as a doctest.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeQuickStart;

#[cfg(test)]
mod float_tests;
