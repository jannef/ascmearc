//! A patch's level (docs/design/music.md §9.3), measured in steps: what [`Patch::level`] holds,
//! so that whoever builds a [`Setup`] can balance its patches against a reference.
//!
//! The patch's root note, one second long, is rendered by a one-voice [`Player`] at
//! [`LEVEL_RATE`] whatever the device's rate, measured as audio §4.6 measures a sound (the
//! loudest window of the two ears, measured as it goes), and its level is `reference − loudness`,
//! held to [`LEVEL`] (0 for silence). So patches are balanced before a performance mixes them,
//! and the balance is the same at every rate.
//!
//! [`Level::new`] makes the player and the buffer; each [`Level::step`] renders or measures at
//! most [`STEP`] frames, so the set-up thread can take a message between two. It runs on the
//! set-up thread only: nothing here is for the audio thread.

use crate::check::{Error, Problem};
use crate::loudness::{Momentary, range};
use crate::note::tail_samples;
use crate::player::{LEVEL, Param, Patch, Player, Ramp, STEAL_FADE, Setup, Start, Tables};
use crate::section::Players;
use crate::slot;
use crate::sound::Sound;

/// The rate a patch's level is measured at, whatever the device's (design §9.3).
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
                sound: sound.clone(),
                level: 0.0,
            }],
            voices: 1,
            steal_fade: STEAL_FADE.max,
            players: Players::DEFAULT,
        };
        let mut player = Player::new(&setup, LEVEL_RATE)?;
        let length = u64::from(LEVEL_RATE);
        player.start(
            &Start {
                patch: 0,
                seed: slot::seed(sound.seed.as_deref().unwrap_or(&sound.id), 0),
                length,
                pitch: f64::from(sound.root.unwrap_or(69)),
                gain_db: 0.0,
                age: 0,
                ramps: 0..0,
                gain: 0..0,
                pan: 0..0,
                origin: 0,
                players: 1,
                section: 0,
            },
            0,
        );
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
                .render(&Empty, &mut self.samples[2 * from..2 * end]);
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

/// A record that is not there: nothing, flat.
const NOTHING: Ramp = Ramp {
    from: 0,
    to: 0,
    start: 0.0,
    end: 0.0,
    param: Param::Gain,
};

/// The tables of a lone note: none.
struct Empty;

impl Tables for Empty {
    fn ramp(&self, _: u32) -> Ramp {
        NOTHING
    }

    fn curve(&self, _: u32) -> Ramp {
        NOTHING
    }
}
