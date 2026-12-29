// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! Small neural networks for sound that is made as it is heard.
//!
//! A [`Voice`] sings, or plays an instrument that holds its notes: it is told frame by frame how
//! high, how loud, and on what vowel ([`Wish`]), and gives samples, some 1.3 s behind with a network
//! of seven layers, so a song is handed over that much ahead. A [`Network`]'s weights and a
//! [`Singer`] are shared by any number of voices; a [`Desk`] is one thread's room to work in.
//!
//! A [`Performer`] makes the wishes' curves of a phrase's notes, as a person would sing them: the slides,
//! the swells, and the vibrato.
//!
//! A [`Poser`] tells how a mouth of few numbers stands on the same wishes, for what must know where
//! its resonances lie.
//!
//! A [`Colour`] moves a voice's vowel towards such a mouth's, for a network that is dull on it.
//!
//! A [`Breath`] lays words on a voice that sings a breath's vowels through: two networks that learned
//! from recordings ([`Speech`]) tell how long each sound takes ([`Said`]) and how the mouth moves through
//! it. It filters the voice 800 times a second, quicker than its own frames can change, and adds the
//! noises and the air. A [`Sieve`] is one thread's room for that, as a `Desk` is.
//!
//! Under it, a [`Hearing`] steps through any network of this kind, and [`Transform`] turns samples
//! into spectra and back.
//!
//! No trained weights come with the crate, and it has no I/O, no clock, no threads, and no
//! `unsafe`.
//!
//! # The same bits everywhere
//!
//! The same weights and controls give the same bits on every platform and however many frames a
//! step takes, so a test can hold a sound by its hash. That rests on three rules:
//!
//! - only `+ − × ÷`, comparisons, and the square root, which IEEE 754 defines to the last bit;
//!   the platform's own `exp` and `sin` are refused by clippy (`clippy.toml`). [`curves`] has the
//!   crate's own, and the tables and the few logarithms a frame needs come of `libm`: pure Rust,
//!   and its version pinned;
//! - every sum has one order, whatever the lanes the compiler lays it in;
//! - no fused multiply-add: it rounds once where the others round twice, and not every target has
//!   one.

#![cfg_attr(not(feature = "std"), no_std)]
#![deny(missing_docs)]
// The tests' second opinion is the platform's own maths, within tolerances.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

extern crate alloc;

mod beside;
mod between;
mod breath;
mod calm;
mod chance;
mod colour;
pub mod curves;
mod file;
mod filter;
mod folds;
mod limiter;
mod network;
mod performer;
mod poser;
mod roll;
mod sound;
mod speech;
#[cfg(test)]
mod test_support;
mod tone;
mod tract;
mod transform;
mod voice;

pub use breath::Breath;
pub use chance::Chance;
pub use colour::Colour;
pub use file::Fault;
pub use filter::Sieve;
#[cfg(feature = "watched")]
pub use limiter::Down;
pub use limiter::Limiter;
pub use network::{Hearing, MOST_FRAMES, Network, Room, Sizes};
pub use performer::{Asked, Loudness, Moment, Note, Performer, Phrase, Reach, Shape};
pub use poser::{Dip, Peak, Pose, Poser, Posing};
pub use sound::{HOP, RATE};
pub use speech::{SIGNS, Said, Sign, Speech};
pub use tone::Tone;
pub use transform::{BINS, Halves, SIZE, Transform};
pub use voice::{Desk, REST, Singer, VOWELS, Voice, Wish};
