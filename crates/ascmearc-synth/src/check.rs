//! Validation: every number has a range, and one outside it is an error that names its field
//! (docs/design/audio.md §3, "Nothing is clamped"). Where numbers combine (a pitch with its
//! jumps and its vibrato), the extremes they can reach are checked, not samples of them.
//!
//! The renderer relies on this: a sound that passes has no stage of zero length to divide by and
//! no pitch outside what the oscillators are defined for (§4.8).

use std::fmt;

use crate::sound::{Layer, Limits, Move, Sound, Wave};

/// An inclusive range of a field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub min: f64,
    pub max: f64,
}

impl Range {
    const fn new(min: f64, max: f64) -> Range {
        Range { min, max }
    }

    /// Whether `value` is in the range. A NaN is in no range.
    pub fn holds(self, value: f64) -> bool {
        value >= self.min && value <= self.max
    }
}

/// The vocabulary's ranges (§3.2), and the device rates the renderer is defined for (§4.8).
pub mod range {
    use super::Range;

    /// Hz: a pitch, or a noise's clock, and what either may reach with jumps and vibrato.
    pub const FREQ: Range = Range::new(20.0, 16000.0);
    /// A share of the cycle.
    pub const DUTY: Range = Range::new(0.05, 0.95);
    /// Seconds a move takes. Its least is the least attack: nothing changes faster than the
    /// envelope may.
    pub const OVER: Range = Range::new(0.0005, 4.0);
    /// Semitones.
    pub const JUMP: Range = Range::new(-48.0, 48.0);
    /// Semitones.
    pub const VIBRATO_DEPTH: Range = Range::new(0.0, 12.0);
    /// Hz.
    pub const VIBRATO_RATE: Range = Range::new(0.1, 40.0);
    /// Seconds.
    pub const VIBRATO_AFTER: Range = Range::new(0.0, 4.0);
    /// Hz.
    pub const REPEAT: Range = Range::new(1.0, 60.0);
    /// Seconds.
    pub const AT: Range = Range::new(0.0, 4.0);
    /// Seconds. The least attack and decay are the vocabulary's guard against clicks.
    pub const ATTACK: Range = Range::new(0.0005, 2.0);
    /// Seconds.
    pub const HOLD: Range = Range::new(0.0, 4.0);
    /// Seconds.
    pub const DECAY: Range = Range::new(0.002, 4.0);
    /// A share of the gain.
    pub const TREMOLO_DEPTH: Range = Range::new(0.0, 1.0);
    /// Hz.
    pub const TREMOLO_RATE: Range = Range::new(0.5, 60.0);
    /// dB.
    pub const LEVEL: Range = Range::new(-40.0, 0.0);
    /// Hz: the device rates every guarantee holds at.
    pub const RATE: Range = Range::new(8000.0, 192_000.0);
}

/// The most jumps a layer may have.
pub const MAX_JUMPS: usize = 4;

/// Why a sound was refused. It holds no text of its own making, so making one allocates nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Error {
    /// The layer at fault, counted from 1 as the files' readers count; `None` for the sound.
    pub layer: Option<usize>,
    /// The field at fault, as the files name it (`"decay"`, `"vibrato.rate"`, `"freq.to"`).
    pub field: &'static str,
    pub problem: Problem,
}

/// What is wrong with a field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    /// The number is outside its range.
    OutOfRange { value: f64, range: Range },
    /// The layer's wave needs the field and it is not there.
    Missing,
    /// The field is there, and means nothing without `needs` (another field, or a wave).
    Needs { needs: &'static str },
    /// There are too few or too many of them.
    Count {
        count: usize,
        min: usize,
        max: usize,
    },
    /// The jumps' `at` do not rise.
    NotRising,
    /// The pitch, with its jumps and its vibrato, reaches a frequency outside the range.
    Reaches { value: f64, range: Range },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(layer) = self.layer {
            write!(f, "layer {layer}: ")?;
        }
        let field = self.field;
        match self.problem {
            Problem::OutOfRange { value, range } => {
                write!(
                    f,
                    "`{field}` is {value}, outside {} to {}",
                    range.min, range.max
                )
            }
            Problem::Missing => write!(f, "`{field}` is missing, and this wave needs it"),
            Problem::Needs { needs } => write!(f, "`{field}` needs {needs}"),
            Problem::Count { count, min, max } => {
                write!(f, "{count} `{field}`, outside {min} to {max}")
            }
            Problem::NotRising => write!(f, "`{field}` must rise from one jump to the next"),
            Problem::Reaches { value, range } => write!(
                f,
                "`{field}` reaches {value} Hz with its jumps and vibrato, outside {} to {}",
                range.min, range.max
            ),
        }
    }
}

impl std::error::Error for Error {}

/// Checks a sound against the vocabulary's ranges and `limits`. A sound that passes renders, at
/// every rate in [`range::RATE`] and every seed.
pub fn validate(sound: &Sound, limits: &Limits) -> Result<(), Error> {
    let count = sound.layers.len();
    if count < 1 || count > limits.layers {
        let problem = Problem::Count {
            count,
            min: 1,
            max: limits.layers,
        };
        return Err(Error {
            layer: None,
            field: "layer",
            problem,
        });
    }
    for (index, layer) in sound.layers.iter().enumerate() {
        check_layer(layer).map_err(|(field, problem)| Error {
            layer: Some(index + 1),
            field,
            problem,
        })?;
    }
    let length = sound.length();
    let allowed = Range::new(0.0, limits.length);
    if !allowed.holds(length) {
        let problem = Problem::OutOfRange {
            value: length,
            range: allowed,
        };
        return Err(Error {
            layer: None,
            field: "length",
            problem,
        });
    }
    Ok(())
}

/// Checks a device rate.
pub fn validate_rate(rate: u32) -> Result<(), Error> {
    in_range("rate", f64::from(rate), range::RATE).map_err(|(field, problem)| Error {
        layer: None,
        field,
        problem,
    })
}

type Fault = (&'static str, Problem);

fn in_range(field: &'static str, value: f64, range: Range) -> Result<(), Fault> {
    if range.holds(value) {
        Ok(())
    } else {
        Err((field, Problem::OutOfRange { value, range }))
    }
}

/// The names of a move's parts: the field itself (a plain number), its ends, its time.
struct MoveNames {
    plain: &'static str,
    from: &'static str,
    to: &'static str,
    over: &'static str,
}

const FREQ: MoveNames = MoveNames {
    plain: "freq",
    from: "freq.from",
    to: "freq.to",
    over: "freq.over",
};
const DUTY: MoveNames = MoveNames {
    plain: "duty",
    from: "duty.from",
    to: "duty.to",
    over: "duty.over",
};

/// A move's ends in `range`, its `over` in its own and within one repeat.
fn check_move(
    names: &MoveNames,
    value: &Move,
    range: Range,
    repeat: Option<f64>,
) -> Result<(), Fault> {
    if value.from == value.to && value.over.is_none() {
        return in_range(names.plain, value.from, range);
    }
    in_range(names.from, value.from, range)?;
    in_range(names.to, value.to, range)?;
    if let Some(over) = value.over {
        let longest = match repeat {
            Some(repeat) => range::OVER.max.min(1.0 / repeat),
            None => range::OVER.max,
        };
        in_range(names.over, over, Range::new(range::OVER.min, longest))?;
    }
    Ok(())
}

fn check_layer(layer: &Layer) -> Result<(), Fault> {
    // The envelope first: the rest is measured against the layer's length.
    in_range("at", layer.at, range::AT)?;
    in_range("attack", layer.attack, range::ATTACK)?;
    in_range("hold", layer.hold, range::HOLD)?;
    in_range("decay", layer.decay, range::DECAY)?;
    in_range("level", layer.level, range::LEVEL)?;
    if let Some(tremolo) = &layer.tremolo {
        in_range("tremolo.depth", tremolo.depth, range::TREMOLO_DEPTH)?;
        in_range("tremolo.rate", tremolo.rate, range::TREMOLO_RATE)?;
    }

    if let Some(repeat) = layer.repeat {
        in_range("repeat", repeat, range::REPEAT)?;
    }
    match &layer.freq {
        Some(freq) => check_move(&FREQ, freq, range::FREQ, layer.repeat)?,
        None if layer.wave.needs_freq() => return Err(("freq", Problem::Missing)),
        None => {}
    }
    match &layer.duty {
        Some(_) if layer.wave != Wave::Pulse => {
            return Err((
                "duty",
                Problem::Needs {
                    needs: "a pulse wave",
                },
            ));
        }
        Some(duty) => check_move(&DUTY, duty, range::DUTY, layer.repeat)?,
        None => {}
    }

    // What changes a pitch means nothing where there is none.
    let Some(freq) = &layer.freq else {
        let needs = Problem::Needs { needs: "`freq`" };
        if layer.pit {
            return Err(("pit", needs));
        }
        if !layer.jumps.is_empty() {
            return Err(("jumps", needs));
        }
        if layer.vibrato.is_some() {
            return Err(("vibrato", needs));
        }
        return Ok(());
    };

    if layer.jumps.len() > MAX_JUMPS {
        let problem = Problem::Count {
            count: layer.jumps.len(),
            min: 0,
            max: MAX_JUMPS,
        };
        return Err(("jumps", problem));
    }
    // A jump is inside the layer, and inside the repeat that starts it over.
    let span = match layer.repeat {
        Some(repeat) => layer.length().min(1.0 / repeat),
        None => layer.length(),
    };
    let (mut lowest, mut highest) = (0.0_f64, 0.0_f64);
    let mut before = None;
    for jump in &layer.jumps {
        in_range("jumps.at", jump.at, Range::new(0.0, span))?;
        if before.is_some_and(|before| jump.at <= before) {
            return Err(("jumps.at", Problem::NotRising));
        }
        before = Some(jump.at);
        in_range("jumps.semitones", jump.semitones, range::JUMP)?;
        lowest = lowest.min(jump.semitones);
        highest = highest.max(jump.semitones);
    }
    if let Some(vibrato) = &layer.vibrato {
        in_range("vibrato.depth", vibrato.depth, range::VIBRATO_DEPTH)?;
        in_range("vibrato.rate", vibrato.rate, range::VIBRATO_RATE)?;
        in_range("vibrato.after", vibrato.after, range::VIBRATO_AFTER)?;
        lowest -= vibrato.depth;
        highest += vibrato.depth;
    }
    // The extremes the pitch can reach. With no jump and no vibrato both factors are exactly 1.
    for (end, semitones) in [
        (freq.from.min(freq.to), lowest),
        (freq.from.max(freq.to), highest),
    ] {
        let value = end * libm::exp2(semitones / 12.0);
        if !range::FREQ.holds(value) {
            return Err((
                "freq",
                Problem::Reaches {
                    value,
                    range: range::FREQ,
                },
            ));
        }
    }
    Ok(())
}
