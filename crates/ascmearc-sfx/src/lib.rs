// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The game's sound effects on its synthesiser (docs/design/audio.md, docs/dev/audio.md): what
//! the game adds to a [`Sound`] of `ascmearc-synth`, which renders none of it.
//!
//! - [`GameSound`]: a sound and its [`Mix`], its place in the game's mix: its [`Category`] (its
//!   bus and volume row), its priority, how many of it sound at once, its cooldown, whether its
//!   place pans it, how far it ducks the other buses, and how much quieter a play may be. The
//!   mixer reads these; the renderer never does.
//! - [`validate`]: the mix's ranges, then the synthesiser's checks of the sound.
//! - `form` (with the `serde` feature): the sound files' `[[sound]]` entries, one flat table a
//!   sound, split into the mix's fields and the synthesiser's form (`File`).
//! - `files` (with the `serde` feature): the sound files loaded and checked, with their limits,
//!   the mix's numbers, and the event map.
//! - [`music`]: a piece of music's stream as the engine's seam carries it: its controls as
//!   numbers and its place as two words, which the desktop's maker and the web's worklet share.
//! - [`set`]: the sound set as bytes, and the [`set::Maker`] that renders its buffers in steps:
//!   the seam between the game and its host's set-up thread (the desktop's and the web
//!   worker's).
//!
//! Plain Rust, like the synthesiser: no I/O, no clock, no threads; and nothing of the simulation's,
//! whose things the files name.

#[cfg(feature = "serde")]
pub mod files;
#[cfg(feature = "serde")]
mod form;
pub mod music;
pub mod set;

#[cfg(all(test, feature = "serde"))]
mod form_tests;
#[cfg(test)]
mod set_tests;

use ascmearc_synth::check::{Error, Problem, Range};
use ascmearc_synth::{Limits, Sound};

#[cfg(feature = "serde")]
pub use form::File;

/// A sound of the game: what the synthesiser renders, and how the mixer plays it.
#[derive(Clone, Debug, PartialEq)]
pub struct GameSound {
    pub sound: Sound,
    pub mix: Mix,
}

/// A sound's place in the game's mix (docs/design/audio.md §3.1): read by the mixer, never by
/// the renderer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix {
    /// Its bus, and through it the volume row that governs it.
    pub category: Category,
    /// Who gives way when voices or a turn's room run out.
    pub priority: u32,
    /// The most of it sounding at once.
    pub instances: u32,
    /// The least time between two starts of it, in seconds.
    pub cooldown: f64,
    /// Whether its place pans and quietens it.
    pub spatial: bool,
    /// How far the other categories are turned down while it starts, in decibels.
    pub duck: f64,
    /// Decibels: each play is up to this much quieter (the files' `jitter.gain`). Applied in
    /// the mix, so it costs no slot.
    pub jitter_gain: f64,
}

impl Mix {
    /// A sound of `category` with every other field at its default.
    pub fn new(category: Category) -> Mix {
        Mix {
            category,
            priority: 5,
            instances: 2,
            cooldown: 0.05,
            spatial: true,
            duck: 0.0,
            jitter_gain: 0.0,
        }
    }
}

/// A sound's bus in the mix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Category {
    Interface,
    World,
    Combat,
    Magic,
    Alerts,
    /// A patch: an instrument a piece's notes play (docs/design/music.md §9.1), never a sound
    /// of its own. It sounds on the music's bus, in a stream.
    Music,
}

/// The mix's ranges (§3.1).
pub mod range {
    use ascmearc_synth::check::Range;

    /// A sound's `priority`.
    pub const PRIORITY: Range = Range::new(0.0, 9.0);
    /// A sound's `instances`.
    pub const INSTANCES: Range = Range::new(1.0, 8.0);
    /// Seconds.
    pub const COOLDOWN: Range = Range::new(0.0, 10.0);
    /// dB.
    pub const DUCK: Range = Range::new(0.0, 12.0);
    /// dB: `jitter.gain`.
    pub const JITTER_GAIN: Range = Range::new(0.0, 6.0);
}

/// Checks a sound's mix against its ranges, then the sound against the synthesiser's ranges and
/// `limits` ([`ascmearc_synth::validate`]). The error names the field as the files do.
pub fn validate(sound: &GameSound, limits: &Limits) -> Result<(), Error> {
    validate_mix(&sound.mix)?;
    ascmearc_synth::validate(&sound.sound, limits)
}

/// Checks a sound's mix against its ranges.
pub fn validate_mix(mix: &Mix) -> Result<(), Error> {
    let in_range = |field, value, range: Range| {
        if range.holds(value) {
            Ok(())
        } else {
            Err(Error::new(
                None,
                field,
                Problem::OutOfRange { value, range },
            ))
        }
    };
    in_range("priority", f64::from(mix.priority), range::PRIORITY)?;
    in_range("instances", f64::from(mix.instances), range::INSTANCES)?;
    in_range("cooldown", mix.cooldown, range::COOLDOWN)?;
    in_range("duck", mix.duck, range::DUCK)?;
    in_range("jitter.gain", mix.jitter_gain, range::JITTER_GAIN)
}
