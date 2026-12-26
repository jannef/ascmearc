// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! Small neural networks for sound that is made as it is heard.
//!
//! A [`Network`]'s weights are shared by everyone who sings or plays by it. Each voice has a
//! [`Hearing`] of its own, which takes a few frames of controls at a time and gives the network's
//! answer [`Network::ahead`] frames late. [`Transform`] turns frames of sound into spectra and back.
//!
//! No trained weights come with the crate, and it has no I/O, no clock, no threads, and no
//! `unsafe`.
//!
//! ```
//! use ascmearc_neural::{Hearing, Network, Room, Sizes};
//!
//! let sizes = Sizes { inputs: 3, nodes: 16, layers: 2, outputs: 4 };
//! let network = Network::new(sizes, &vec![0.01; sizes.weights()]).expect("as many as asked for");
//!
//! let (mut voice, mut room) = (Hearing::new(&network), Room::new(&network));
//! let song = 100; // frames
//! let controls = [0.5; 8 * 3]; // eight of them
//! let mut answer = [0.0; 8 * 4];
//! voice.step(&network, song, &controls, &mut answer, &mut room);
//! ```
//!
//! # The same bits everywhere
//!
//! The same weights and controls give the same bits on every platform and however many frames a
//! step takes, so a test can hold a sound by its hash. That rests on three rules:
//!
//! - only `+ − × ÷`, comparisons, and the square root, which IEEE 754 defines to the last bit;
//!   the platform's own `exp` and `sin` are refused by clippy (`clippy.toml`). [`curves`] has the
//!   crate's own, and the transform's tables are made with `libm`'s `sin` and `cos`: pure Rust, and
//!   its version pinned;
//! - every sum has one order, whatever the lanes the compiler lays it in;
//! - no fused multiply-add: it rounds once where the others round twice, and not every target has
//!   one.

#![cfg_attr(not(feature = "std"), no_std)]
#![deny(missing_docs)]
// The tests' second opinion is the platform's own maths, within tolerances.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

extern crate alloc;

pub mod curves;
mod network;
mod transform;

pub use network::{Hearing, MOST_FRAMES, Network, Room, Sizes};
pub use transform::{BINS, SIZE, Transform};
