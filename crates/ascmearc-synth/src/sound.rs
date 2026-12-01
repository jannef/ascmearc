//! The vocabulary: what a sound is made of (docs/design/audio.md §3).
//!
//! Units are seconds, hertz, decibels, and semitones; nothing is in samples, so nothing depends
//! on the device's rate. The ranges are in [`crate::check`]: a number outside its range fails
//! [`crate::validate`], nothing is clamped.
//!
//! This is the oscillator's and the envelope's half of a layer (the design's PR 1). The filter,
//! the rough stage, and a sound's own fields (its id, category, variations) join it later.

/// A sound: its layers, added together.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub layers: Vec<Layer>,
}

impl Sound {
    /// The sound's length in seconds: its longest layer's end.
    pub fn length(&self) -> f64 {
        self.layers.iter().map(Layer::end).fold(0.0, f64::max)
    }
}

/// One oscillator shaped by one envelope.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// The waveform.
    pub wave: Wave,
    /// A pitched wave's pitch; a noise's clock (new values a second, each held until the next).
    /// Required for a pitched wave and the two shift registers; a `White`, `Pink`, or `Brown`
    /// without it is full-band noise.
    pub freq: Option<Move>,
    /// `Pulse` only: the share of each cycle spent high. `None` is one half, a square.
    pub duty: Option<Move>,
    /// The pitch is a PC speaker's: 1 193 182 Hz over a whole divisor, the nearest one.
    pub pit: bool,
    /// From `at` seconds on, the pitch is `semitones` away from `freq` (not from the jump before).
    pub jumps: Vec<Jump>,
    /// The pitch swings.
    pub vibrato: Option<Vibrato>,
    /// The layer's moves and jumps start over this many times a second; the envelope does not.
    pub repeat: Option<f64>,
    /// When the layer starts, in seconds after the sound does.
    pub at: f64,
    /// A straight rise from silence to full, in seconds.
    pub attack: f64,
    /// At full, in seconds.
    pub hold: f64,
    /// The fall to silence, in seconds.
    pub decay: f64,
    /// The fall's shape.
    pub curve: Curve,
    /// The gain dips.
    pub tremolo: Option<Tremolo>,
    /// The layer against the sound's other layers, in decibels.
    pub level: f64,
}

impl Layer {
    /// A layer of `wave` with every other field at its default.
    pub fn new(wave: Wave) -> Layer {
        Layer {
            wave,
            freq: None,
            duty: None,
            pit: false,
            jumps: Vec::new(),
            vibrato: None,
            repeat: None,
            at: 0.0,
            attack: 0.002,
            hold: 0.0,
            decay: 0.1,
            curve: Curve::Exp,
            tremolo: None,
            level: 0.0,
        }
    }

    /// The layer's own length in seconds: `attack + hold + decay`.
    pub fn length(&self) -> f64 {
        self.attack + self.hold + self.decay
    }

    /// When the layer ends, in seconds after the sound starts.
    pub fn end(&self) -> f64 {
        self.at + self.length()
    }
}

/// A waveform. Every one but a thin `Pulse` has the loudness of a full-scale sine (the same
/// RMS), so changing a layer's wave does not change its weight in the sound.
///
/// The files' `"square"` is not here: it is a `Pulse` at half duty, and the loader makes it one
/// before anything else sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
    /// A rising sawtooth.
    Saw,
    /// A pulse of `duty`, its DC taken off: the same height at every duty, so a thin pulse is
    /// thinner and quieter, as on the hardware.
    Pulse,
    /// Noise with the same power at every frequency.
    White,
    /// Noise falling 3 dB an octave.
    Pink,
    /// Noise falling 6 dB an octave.
    Brown,
    /// The NES's 15-bit shift register, 32 767 steps long: a hiss with grain.
    Lfsr,
    /// The same register in short mode, 93 steps long: a metallic, pitched buzz.
    LfsrShort,
}

impl Wave {
    /// Whether the wave has a pitch, as opposed to a noise.
    pub fn pitched(self) -> bool {
        matches!(self, Wave::Sine | Wave::Triangle | Wave::Saw | Wave::Pulse)
    }

    /// Whether a layer of this wave must say its `freq`: a pitch, or a shift register's clock.
    pub fn needs_freq(self) -> bool {
        self.pitched() || matches!(self, Wave::Lfsr | Wave::LfsrShort)
    }
}

/// A value that goes from `from` to `to` in `over` seconds and then holds `to`. The only way a
/// value changes, so a value is always between its two ends.
///
/// A value in hertz moves by equal ratios (a straight line in octaves); a duty moves in a
/// straight line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub from: f64,
    pub to: f64,
    /// `None` is the layer's whole length (one repeat, for a layer with `repeat`).
    pub over: Option<f64>,
}

impl Move {
    /// A value that does not move: a plain number in the files.
    pub fn fixed(value: f64) -> Move {
        Move {
            from: value,
            to: value,
            over: None,
        }
    }

    /// From `from` to `to` over the layer's whole length.
    pub fn new(from: f64, to: f64) -> Move {
        Move {
            from,
            to,
            over: None,
        }
    }

    /// From `from` to `to` in `over` seconds.
    pub fn over(from: f64, to: f64, over: f64) -> Move {
        Move {
            from,
            to,
            over: Some(over),
        }
    }
}

/// A step of the pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jump {
    /// Seconds into the layer (into the repeat, for a layer with `repeat`).
    pub at: f64,
    pub semitones: f64,
}

/// The pitch swings ±`depth` semitones, `rate` times a second, starting level `after` seconds
/// in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vibrato {
    pub depth: f64,
    pub rate: f64,
    pub after: f64,
}

/// The gain dips by the share `depth`, `rate` times a second, starting at full.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tremolo {
    pub depth: f64,
    pub rate: f64,
}

/// The shape of an envelope's fall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    /// Drops fast and trails off: 60 dB down, then exactly zero at the end.
    Exp,
    /// A straight line: the hard edge of a beep.
    Linear,
}

/// What a sound may ask for. The game's numbers are data (`limits.toml` beside the sounds, when
/// the loader lands); each is held under a ceiling in the code.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// Layers of one sound.
    pub layers: usize,
    /// Seconds of one sound.
    pub length: f64,
}

impl Limits {
    /// The design's numbers (§3.5).
    pub const DEFAULT: Limits = Limits {
        layers: 4,
        length: 4.0,
    };
    /// The most the code renders, whatever the data says: a voice's state is this many layers,
    /// so it never allocates.
    pub const CEILING: Limits = Limits {
        layers: 8,
        length: 10.0,
    };
}
