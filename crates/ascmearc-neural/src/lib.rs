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
//! A [`Filter`] changes a voice that is made already, 800 times a second, quicker than its own frames
//! can: what a consonant does to it. A [`Sieve`] is one thread's room for that, as a `Desk` is.
//! [`Bends`] ask it for what the consonants of a breath do, each a [`Consonant`] in its place
//! ([`Held`]), to a mouth that stands in a [`Pose`]. A [`Breath`] does all of it to a voice that sings a
//! breath's vowels through, and adds the hisses, the bursts, and the air.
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

mod bend;
mod breath;
mod chance;
mod colour;
pub mod curves;
mod file;
mod filter;
mod limiter;
mod network;
mod performer;
mod poser;
mod sound;
mod strokes;
#[cfg(test)]
mod test_support;
mod tract;
mod transform;
mod voice;

pub use bend::{Bends, Consonant, Held};
pub use breath::Breath;
pub use colour::Colour;
pub use file::Fault;
pub use filter::{Filter, Sieve};
pub use limiter::Limiter;
pub use network::{Hearing, MOST_FRAMES, Network, Room, Sizes};
pub use performer::{Asked, Moment, Note, Performer, Phrase, Shape};
pub use poser::{Dip, Peak, Pose, Poser, Posing};
pub use sound::{HOP, RATE};
pub use strokes::Strokes;
pub use transform::{BINS, Halves, SIZE, Transform};
pub use voice::{Desk, REST, Singer, VOWELS, Voice, Wish};
