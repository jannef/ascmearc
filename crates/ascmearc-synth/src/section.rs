//! Section players: a written note of a section played by `players` voices, each a player of its
//! own.
//!
//! - **A player** is the patch as one instrument: every layer's unison copies folded into one
//!   ([`soloist`]), one lane. Its own filters and envelope, as any note voice.
//! - **Its seat**: player `k` of `n` sits at `width × (2k / (n − 1) − 1)` from its channel's pan,
//!   the lowest to the left, `width` the section's own (its patch's widest `unison.spread`, the
//!   width its copies would have had).
//! - **Who the player is** (a `Musician`) is drawn from its section's seed and its seat, so
//!   the same player plays every note of the piece the same way: its tuning, a slow drift of it,
//!   its vibrato's rate and depth, its level, and its brightness (a dynamic offset, which a
//!   layer's `bright` follows).
//! - **How it enters a note** (an `Entry`) is drawn from the note's seed and the seat: a few
//!   milliseconds late, and its vibrato's phase.
//! - **The section is as loud as one voice**: each player is `1 / √n` in power, as unison copies
//!   are, so every quality tier plays at one level.
//!
//! The numbers are the caller's ([`Players`]), but a patch may have some of its own ([`Sound::apart`]),
//! and then its voices of one player are played by a player too. Every draw is a pure function of the seeds, so a
//! section plays the same bits wherever the blocks are cut and on every machine, and a pass of a
//! loop is the pass before it (the drift is a function of the time since the pass's origin).

use crate::check::Range;
use crate::noise::Rng;
use crate::osc::sine;
use crate::sound::Sound;

/// The most players a section may have.
pub const MOST: u16 = 32;

/// How far a section's players differ, each a range drawn uniformly on both sides of nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Players {
    /// Cents: each player's own tuning, up to this sharp or flat.
    pub tuning: f64,
    /// Cents: how far a player's tuning drifts, slowly, on top.
    pub drift: f64,
    /// Seconds: the drift's period, each player's within a quarter of it.
    pub period: f64,
    /// A share: each player's vibrato rate, up to this much faster or slower.
    pub vibrato_rate: f64,
    /// A share: each player's vibrato depth, up to this much deeper or shallower.
    pub vibrato_depth: f64,
    /// Seconds: how late a player may enter a note.
    pub onset: f64,
    /// dB: each player's level, up to this louder or softer.
    pub level: f64,
    /// dB: each player's brightness, as a dynamic this much over or under the note's.
    pub bright: f64,
}

impl Players {
    /// Starting numbers: a section that differs a little.
    pub const DEFAULT: Players = Players {
        tuning: 4.0,
        drift: 3.0,
        period: 9.0,
        vibrato_rate: 0.12,
        vibrato_depth: 0.3,
        onset: 0.012,
        level: 1.0,
        bright: 3.0,
    };

    /// These numbers for the players of `patch`: with its own in their place, if it has any.
    pub(crate) fn of(self, patch: &Sound) -> Players {
        match patch.apart {
            None => self,
            Some(apart) => Players {
                tuning: apart.tuning,
                onset: apart.onset,
                level: apart.level,
                ..self
            },
        }
    }

    /// Each field with its range, for whoever reads them from a file.
    pub fn fields(&self) -> [(&'static str, f64, Range); 8] {
        [
            ("tuning", self.tuning, Range::new(0.0, 25.0)),
            ("drift", self.drift, Range::new(0.0, 25.0)),
            ("period", self.period, Range::new(1.0, 120.0)),
            ("vibrato_rate", self.vibrato_rate, Range::new(0.0, 0.5)),
            ("vibrato_depth", self.vibrato_depth, Range::new(0.0, 0.9)),
            ("onset", self.onset, Range::new(0.0, 0.05)),
            ("level", self.level, Range::new(0.0, 6.0)),
            ("bright", self.bright, Range::new(0.0, 12.0)),
        ]
    }

    /// The first field out of its range, by name.
    pub fn check(&self) -> Result<(), (&'static str, f64, Range)> {
        match self
            .fields()
            .into_iter()
            .find(|(_, value, range)| !range.holds(*value))
        {
            Some(field) => Err(field),
            None => Ok(()),
        }
    }
}

/// The patch as one player plays it: every layer's unison copies folded into one, so one lane.
pub fn soloist(patch: &Sound) -> Sound {
    let mut sound = patch.clone();
    for layer in &mut sound.layers {
        layer.unison = None;
    }
    sound
}

/// A section's width: its patch's own for players who are `apart`, or its widest `unison.spread`, the width its
/// copies would have had.
pub fn width(patch: &Sound) -> f64 {
    if let Some(apart) = patch.apart {
        return apart.width;
    }
    (patch.layers.iter())
        .filter_map(|layer| layer.unison.map(|unison| unison.spread))
        .fold(0.0, f64::max)
}

/// dB: what each of `n` players is played at, so that the section is as loud as one voice.
pub fn share_db(n: u16) -> f64 {
    -10.0 * libm::log10(f64::from(n.max(1)))
}

/// Who player `k` of a section is: drawn from the section's seed and the seat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Musician {
    /// The pan from the channel's.
    pub(crate) seat: f64,
    /// Semitones: the tuning, and the drift's depth.
    tuning: f64,
    drift: f64,
    /// Turns a sample of the drift, and where it starts.
    step: f64,
    phase: f64,
    /// Shares of the patch's vibrato rate and depth.
    pub(crate) vibrato_rate: f64,
    pub(crate) vibrato_depth: f64,
    /// dB.
    pub(crate) level: f64,
    pub(crate) bright: f64,
    /// Shares, -1 to 1, of a singer's `mouth` and `tuning` (`singer.rs`).
    pub(crate) mouth: f64,
    pub(crate) pitch: f64,
}

impl Musician {
    /// Player `k` of `n`, of the section seeded `section`, `width` wide, on a device at `rate`.
    pub(crate) fn new(
        numbers: &Players,
        section: u64,
        (k, n): (u16, u16),
        width: f64,
        rate: f64,
    ) -> Musician {
        let mut rng = Rng::new(section, usize::from(k));
        let place = if n > 1 {
            2.0 * f64::from(k) / f64::from(n - 1) - 1.0
        } else {
            0.0
        };
        let period = numbers.period * (1.0 + 0.25 * rng.unit());
        Musician {
            seat: width * place,
            tuning: numbers.tuning * rng.unit() / 100.0,
            drift: numbers.drift / 100.0,
            step: 1.0 / (period * rate),
            phase: rng.unit(),
            vibrato_rate: 1.0 + numbers.vibrato_rate * rng.unit(),
            vibrato_depth: 1.0 + numbers.vibrato_depth * rng.unit(),
            level: numbers.level * rng.unit(),
            bright: numbers.bright * rng.unit(),
            mouth: rng.unit(),
            pitch: rng.unit(),
        }
    }

    /// Semitones off the written pitch `samples` after the pass's origin.
    pub(crate) fn detune(&self, samples: i64) -> f64 {
        self.tuning + self.drift * sine(self.phase + self.step * samples as f64)
    }
}

/// How a player enters one note: drawn from the note's seed and the seat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Entry {
    /// Samples late.
    pub(crate) delay: u64,
    /// Turns: where its vibrato starts.
    pub(crate) vibrato: f64,
}

impl Entry {
    pub(crate) fn new(numbers: &Players, seed: u64, k: u16, rate: f64) -> Entry {
        // Past the layers' own streams (`Rng::new(seed, layer)`), so no draw is shared.
        let mut rng = Rng::new(seed, 64 + usize::from(k));
        Entry {
            delay: libm::floor(numbers.onset * rate * 0.5 * (rng.unit() + 1.0)) as u64,
            vibrato: 0.5 * (rng.unit() + 1.0),
        }
    }
}

/// A note voice's own differences from its patch as written: a player's vibrato, a singer's
/// mouth and tuning, and who sings and since when. `NONE` is the patch as written, to the bit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Vary {
    pub(crate) vibrato_rate: f64,
    pub(crate) vibrato_depth: f64,
    pub(crate) vibrato_phase: f64,
    pub(crate) mouth: f64,
    pub(crate) pitch: f64,
    /// Seconds from the pass's origin to the note's start, and the singer's own seed: a singer's
    /// slow unevenness is theirs, not the note's.
    pub(crate) since: f64,
    pub(crate) who: u64,
}

impl Vary {
    pub(crate) const NONE: Vary = Vary {
        vibrato_rate: 1.0,
        vibrato_depth: 1.0,
        vibrato_phase: 0.0,
        mouth: 0.0,
        pitch: 0.0,
        since: 0.0,
        who: 0,
    };
}
