//! Ascmearc's scores: ABC 2.1 text to the events a synthesiser plays (docs/design/music.md).
//!
//! The design's stages are text → syntax tree → timeline → score (§5.1). This is the first
//! (§16, M1): [`abc::parse`] reads a file into [`abc::AbcFile`], a tree of what was written
//! with where, or refuses it with a line, a column, the construct, and the section of the
//! standard. [`expand`] unrolls a tune into its Timeline (M2a), and [`time::TempoMap`] turns
//! its positions into exact seconds and samples (§7.3, M2b). Nothing uses the crate yet.
//!
//! The crate knows nothing of the game: no dependency, no I/O, no clock, no threads, no
//! `unsafe`, and **no floating-point arithmetic** (§14), which the lint below and
//! `float_tests` hold it to. Time will be rationals and values fixed point, so that a piece
//! compiles to the same events on every machine.
//!
//! `docs/dev/music.md` is the developer's note; `corpus/` holds the conformance cases.

#![deny(clippy::float_arithmetic)]

pub mod abc;
pub mod dump;
pub mod expand;
pub mod fixed;
pub mod pattern;
pub mod perform;
pub mod score;
pub mod time;

#[cfg(test)]
mod float_tests;
