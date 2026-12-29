//! A patch's level, measured in steps: what [`Patch::level`] holds, so that whoever builds a
//! [`Setup`] can balance its patches against a reference.
//!
//! The patch's root note, one second long, is rendered by a one-voice [`Player`] at [`LEVEL_RATE`]
//! whatever the device's rate, measured as [`render`](crate::render) measures a sound (the loudest
//! window of the two ears, measured as it goes), and its level is `reference − loudness`, held to
//! [`LEVEL`] (0 for silence). So patches are balanced before a performance mixes them, and the
//! balance is the same at every rate.
//!
//! [`Level::new`] makes the player and the buffer; each [`Level::step`] renders or measures at most
//! [`STEP`] frames, so the thread that runs it can take a message between two. It allocates, so it
//! is not for an audio thread.

use crate::check::{Error, Problem};
use crate::loudness::{Momentary, range};
use crate::note::tail_samples;
use crate::player::{LEVEL, NoTables, Patch, Player, STEAL_FADE, Setup};
use crate::section::Players;
use crate::sound::Sound;
use alloc::vec::Vec;

/// The rate a patch's level is measured at, whatever the device's.
pub const LEVEL_RATE: u32 = 48_000;

/// Frames a step renders or measures at most.
pub const STEP: usize = 4096;

/// A patch's level being measured: see the module's notes.
#[derive(Debug)]
pub struct Level {
    player: Player,
    samples: Vec<f32>,
    frames: usize,
    rendered: usize,
    momentary: Momentary,
    reference: f64,
}

impl Level {
    /// Begins measuring `sound`, a patch (one that passes [`crate::validate_patch`]), against
    /// `reference` (LUFS) over windows of `window` seconds: the mix's `loudness.reference` and
    /// `window`, within [`range::REFERENCE`] and [`range::WINDOW`].
    ///
    /// # Errors
    ///
    /// If `reference` or `window` is out of its range, or the player refuses the patch.
    pub fn new(sound: &Sound, reference: f64, window: f64) -> Result<Level, Error> {
        for (field, value, range) in [
            ("reference", reference, range::REFERENCE),
            ("window", window, range::WINDOW),
        ] {
            if !range.holds(value) {
                return Err(Error {
                    layer: None,
                    field,
                    problem: Problem::OutOfRange { value, range },
                });
            }
        }
        // One note of one player: no voice gives way and no section plays it, so the fade and
        // the players' numbers are never read.
        let setup = Setup {
            patches: vec![Patch {
                // The patch as written, not one of its players.
                sound: Sound {
                    apart: None,
                    ..sound.clone()
                },
                level: 0.0,
            }],
            voices: 1,
            plucked: usize::MAX,
            steal_fade: STEAL_FADE.max,
            players: Players::DEFAULT,
        };
        let mut player = Player::new(&setup, LEVEL_RATE)?;
        let length = u64::from(LEVEL_RATE);
        // The root for a second: the patch as written, with its own seed (its slot 0's).
        player.note(0, f64::from(sound.root.unwrap_or(69)), 1.0, 0.0, 0);
        let frames = (length + tail_samples(sound, f64::from(LEVEL_RATE))) as usize;
        Ok(Level {
            player,
            samples: vec![0.0; 2 * frames],
            frames,
            rendered: 0,
            momentary: Momentary::new(2, frames, LEVEL_RATE, window),
            reference,
        })
    }

    /// The next step, of at most [`STEP`] frames: `None` while there are more, then the level
    /// in dB (and the same again at every later call).
    pub fn step(&mut self) -> Option<f64> {
        if self.rendered < self.frames {
            let (from, end) = (self.rendered, (self.rendered + STEP).min(self.frames));
            self.player
                .render(&NoTables, &mut self.samples[2 * from..2 * end]);
            self.rendered = end;
            return None;
        }
        if self.momentary.measured() < self.frames {
            let samples = &self.samples;
            self.momentary
                .measure(STEP, |channel, frame| samples[2 * frame + channel]);
            return None;
        }
        Some(match self.momentary.loudness() {
            Some(loudness) => (self.reference - loudness).clamp(LEVEL.min, LEVEL.max),
            None => 0.0,
        })
    }

    /// Every step at once: the level in dB.
    pub fn measure(mut self) -> f64 {
        loop {
            if let Some(level) = self.step() {
                return level;
            }
        }
    }
}
