//! The vocabulary: what a sound is made of (docs/design/audio.md §3).
//!
//! Units are seconds, hertz, decibels, and semitones; nothing is in samples, so nothing depends
//! on the device's rate. The ranges are in [`crate::check`]: a number outside its range fails
//! [`crate::validate`], nothing is clamped.
//!
//! With the crate's `serde` feature a [`Sound`] reads from the files' form (`form.rs`).

/// A sound: how it behaves in the mix, and its layers, added together.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    /// Its name in rules and reports. With a slot's number it gives the slot's seed.
    pub id: String,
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
    /// A trim after the loudness is made equal, in decibels: judgement, by ear.
    pub gain: f64,
    /// How far the other categories are turned down while it starts, in decibels.
    pub duck: f64,
    /// How many different renderings of it are kept: its slots.
    pub variations: u32,
    /// How the slots differ.
    pub jitter: Option<Jitter>,
    /// What is heard, added together.
    pub layers: Vec<Layer>,
}

impl Sound {
    /// A sound of these layers with every other field at its default.
    pub fn new(id: &str, category: Category, layers: Vec<Layer>) -> Sound {
        Sound {
            id: id.to_owned(),
            category,
            priority: 5,
            instances: 2,
            cooldown: 0.05,
            spatial: true,
            gain: 0.0,
            duck: 0.0,
            variations: 1,
            jitter: None,
            layers,
        }
    }

    /// The sound's length in seconds, as written: its longest layer's end. (A slot's rendering
    /// is longer or shorter by its draw of `jitter.time`.)
    pub fn length(&self) -> f64 {
        self.layers.iter().map(Layer::end).fold(0.0, f64::max)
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
}

/// How a sound's slots differ (§3.4). Slot 0 is the sound as written; every other slot draws
/// one number for each of `pitch`, `time`, and `filter` from its seed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jitter {
    /// Semitones: every layer's `freq`, together, up or down by up to this.
    pub pitch: f64,
    /// A share: every time of the sound (`at`, the envelopes, every `over`, the jumps' `at`,
    /// the vibrato's `after`), together, longer or shorter by up to this.
    pub time: f64,
    /// Semitones: every `lowpass` and `highpass`, together.
    pub filter: f64,
    /// Decibels: each play is up to this much quieter. Applied in the mix, so it costs no slot
    /// and the renderer does not read it.
    pub gain: f64,
}

/// One oscillator, shaped by one envelope, through one filter pair, then made rough on purpose
/// if asked: in that order (§3.2).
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
    /// The layer against the sound's other layers, in decibels: applied where the layers are
    /// added, after the layer's own filter and rough stage.
    pub level: f64,
    /// Lets through what is below it, in Hz: two poles, 12 dB an octave.
    pub lowpass: Option<Move>,
    /// The low-pass's peak at its corner, as a Q. `None` is `1 / sqrt(2)`, which has none.
    pub resonance: Option<f64>,
    /// Lets through what is above it, in Hz: two poles, 12 dB an octave, no peak.
    pub highpass: Option<Move>,
    /// The layer is sampled this many times a second and held between.
    pub crush_rate: Option<Move>,
    /// The layer is rounded to this many bits.
    pub crush_bits: Option<u32>,
    /// Pushed this hard, in decibels, into a soft curve.
    pub drive: Option<f64>,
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
            lowpass: None,
            resonance: None,
            highpass: None,
            crush_rate: None,
            crush_bits: None,
            drive: None,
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
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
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
    /// Seconds of one sound, in its longest slot.
    pub length: f64,
    /// Slots of one sound.
    pub variations: u32,
}

impl Limits {
    /// The design's numbers (§3.5).
    pub const DEFAULT: Limits = Limits {
        layers: 4,
        length: 4.0,
        variations: 8,
    };
    /// The most the code renders, whatever the data says: a voice's state is this many layers,
    /// so it never allocates.
    pub const CEILING: Limits = Limits {
        layers: 8,
        length: 10.0,
        variations: 16,
    };
}
