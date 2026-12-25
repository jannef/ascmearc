//! Validation: every number has a range, and one outside it is an error that names its field:
//! nothing is clamped. Where numbers combine (a pitch with its jumps, its vibrato, and the sound's
//! jitter), the extremes they can reach are checked, not samples of them.
//!
//! The renderer relies on this: a sound that passes has no stage of zero length to divide by and no
//! pitch outside what the oscillators are defined for.
//!
//! **Jitter.** A slot multiplies the written numbers by three factors (`slot.rs`). Each layer is
//! checked as written and again at both ends of each factor, through the very function the
//! voice reads a layer by. Every check is of a number against an interval, and each number
//! rises with its factor, so a draw between the ends is inside whatever both ends are inside.

use core::fmt;

use crate::slot::{self, Shift};
use crate::sound::{
    Jitter, Jump, Layer, Limits, MAX_PARTIALS, Move, PatchLimits, Pluck, Sound, Wave,
};

/// An inclusive range of a field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    /// The least value the field may have.
    pub min: f64,
    /// The greatest value the field may have.
    pub max: f64,
}

impl Range {
    /// The range from `min` to `max`, both included.
    pub const fn new(min: f64, max: f64) -> Range {
        Range { min, max }
    }

    /// Whether `value` is in the range. A NaN is in no range.
    pub fn holds(self, value: f64) -> bool {
        value >= self.min && value <= self.max
    }
}

/// The vocabulary's ranges, and the device rates the renderer is defined for.
///
/// Every one is API: it is what [`validate`] holds a field to, so an editor may show it (a
/// slider's ends) and a caller may check a number before it builds a sound. A range that
/// changes is a change of what [`validate`] accepts. (The mix's are [`crate::loudness::range`].)
pub mod range {
    use super::Range;

    /// dB: a sound's trim.
    pub const GAIN: Range = Range::new(-24.0, 6.0);
    /// Semitones: `jitter.pitch` and `jitter.filter`.
    pub const JITTER_SEMITONES: Range = Range::new(0.0, 12.0);
    /// A share: `jitter.time`.
    pub const JITTER_TIME: Range = Range::new(0.0, 0.5);
    /// Seconds: `echo.delay`.
    pub const ECHO_DELAY: Range = Range::new(0.02, 0.5);
    /// A share: `echo.feedback`.
    pub const ECHO_FEEDBACK: Range = Range::new(0.0, 0.7);
    /// A share: `echo.mix`.
    pub const ECHO_MIX: Range = Range::new(0.0, 1.0);
    /// Hz: `echo.lowpass`.
    pub const ECHO_LOWPASS: Range = Range::new(400.0, 20000.0);
    /// −1 left to 1 right: a layer's `pan` and `echo.spread`.
    pub const SIDE: Range = Range::new(-1.0, 1.0);
    /// A share of a small room's delays: `reverb.size`.
    pub const REVERB_SIZE: Range = Range::new(0.5, 3.0);
    /// Seconds: `reverb.decay`.
    pub const REVERB_DECAY: Range = Range::new(0.1, 4.0);
    /// Hz: `reverb.damp`.
    pub const REVERB_DAMP: Range = Range::new(200.0, 20000.0);
    /// A share of a click's energy: `reverb.mix`.
    pub const REVERB_MIX: Range = Range::new(0.0, 2.0);
    /// A share: `reverb.width`.
    pub const REVERB_WIDTH: Range = Range::new(0.0, 1.0);
    /// dB: a sound's `lfe`.
    pub const LFE: Range = Range::new(-24.0, 6.0);
    /// Hz: a muffled rendering's corner (`Voice::muffled`; the mix's `[heard]` low-passes).
    pub const MUFFLE: Range = Range::new(20.0, 20000.0);

    /// Hz: a pitch, or a noise's clock, and what either may reach with jumps, vibrato, and
    /// jitter.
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
    /// Hz: a filter's corner, and what it may reach with jitter.
    pub const CORNER: Range = Range::new(20.0, 20000.0);
    /// A Q.
    pub const RESONANCE: Range = Range::new(0.5, 8.0);
    /// Hz.
    pub const CRUSH_RATE: Range = Range::new(100.0, 20000.0);
    /// Bits.
    pub const CRUSH_BITS: Range = Range::new(1.0, 16.0);
    /// dB.
    pub const DRIVE: Range = Range::new(1.0, 24.0);
    /// Hz: the device rates every guarantee holds at.
    pub const RATE: Range = Range::new(8000.0, 768_000.0);

    /// Times the layer's pitch: a partial's `ratio`.
    pub const PARTIAL_RATIO: Range = Range::new(0.1, 32.0);
    /// dB: a partial's `level` against the bank's others.
    pub const PARTIAL_LEVEL: Range = Range::new(-60.0, 0.0);
    /// Seconds: a partial's `attack`.
    pub const PARTIAL_ATTACK: Range = Range::new(0.0, 4.0);
    /// Seconds to fall 60 dB: a partial's `decay`.
    pub const PARTIAL_DECAY: Range = Range::new(0.01, 30.0);
    /// Copies: `unison.voices`.
    pub const UNISON_VOICES: Range = Range::new(2.0, crate::sound::Unison::MOST as f64);
    /// Cents from the lowest copy to the highest: `unison.detune`.
    pub const UNISON_DETUNE: Range = Range::new(0.0, 100.0);
    /// A share: `unison.spread`, `unison.phase`, `pluck.bright`.
    pub const SHARE: Range = Range::new(0.0, 1.0);
    /// Seconds the fundamental takes to fall 60 dB: `pluck.ring`.
    pub const PLUCK_RING: Range = Range::new(0.05, 20.0);
    /// Octaves a decibel: `bright`. At 0.5 a note 25 dB down (`pppp`) is 12.5 octaves darker,
    /// which the corner's range stops at 20 Hz.
    pub const BRIGHT: Range = Range::new(0.0, 0.5);
    /// Semitones: `scoop.semitones`.
    pub const SCOOP: Range = Range::new(-12.0, 12.0);
    /// Seconds: `scoop.over` and `breath.onset.fall`. The least is the least attack.
    pub const SCOOP_OVER: Range = Range::new(0.0005, 1.0);
    /// dB: `breath.level`, against the tone's full scale.
    pub const BREATH_LEVEL: Range = Range::new(-60.0, 0.0);
    /// dB: `breath.onset.level`. A burst may stand above the tone.
    pub const ONSET_LEVEL: Range = Range::new(-60.0, 12.0);
    /// A Q: `breath.q` and a formant's `q`.
    pub const Q: Range = Range::new(0.5, 16.0);
    /// dB: a formant's `gain`, a peak above 0 and a dip below.
    pub const FORMANT_GAIN: Range = Range::new(-24.0, 24.0);
    /// dB: `singer.ring`.
    pub const RING: Range = Range::new(-24.0, 24.0);
    /// dB: `singer.top`.
    pub const TOP: Range = Range::new(-80.0, 0.0);
    /// A share: `singer.mouth`.
    pub const MOUTH: Range = Range::new(0.0, 0.2);
    /// Cents: `singer.tuning`.
    pub const SINGER_TUNING: Range = Range::new(0.0, 50.0);
    /// Seconds: `singer.late`.
    pub const LATE: Range = Range::new(0.0, 0.5);
    /// Times the vowel's formants: `singer.size`.
    pub const SINGER_SIZE: Range = Range::new(0.7, 1.4);
    /// The partial the first formant follows: `singer.partial`.
    pub const SINGER_PARTIAL: Range = Range::new(1.0, 2.0);
    /// Cents: `singer.waver`.
    pub const WAVER: Range = Range::new(0.0, 50.0);
}

/// The most jumps a layer may have.
pub const MAX_JUMPS: usize = 4;

/// Why a number was refused: a field of a sound (of one of its layers, or of the sound itself),
/// a device's `rate`, a `slot`, a `muffle`'s corner, or one of the mix's numbers
/// ([`Loudness`](crate::Loudness)'s, named `loudness.*` and `lfe.crossover`). The field's name
/// says which. It holds no text of its own making, so making one allocates nothing.
///
/// One type serves all of them: each is a named field with a [`Problem`], and
/// [`render`](crate::render) checks the sound, the rate, the slot, and the mix's numbers in one
/// call: a type for each would only be joined again there. More fields may be added; a caller
/// outside the crate makes one with [`Error::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Error {
    /// The layer at fault, counted from 1 as the files' readers count; `None` for anything
    /// that is not a layer's.
    pub layer: Option<usize>,
    /// The field at fault, as the files name it (`"decay"`, `"vibrato.rate"`, `"freq.to"`).
    pub field: &'static str,
    /// What is wrong with it.
    pub problem: Problem,
}

impl Error {
    /// The error of `field` (of layer `layer`, counted from 1, or of no layer): for a caller
    /// that checks numbers of its own beside the synthesiser's and reports them alike.
    pub const fn new(layer: Option<usize>, field: &'static str, problem: Problem) -> Error {
        Error {
            layer,
            field,
            problem,
        }
    }
}

/// What is wrong with a field. More problems may be added.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Problem {
    /// The number is outside its range.
    OutOfRange {
        /// The number as written.
        value: f64,
        /// The range it must be in.
        range: Range,
    },
    /// The layer's wave needs the field and it is not there.
    Missing,
    /// The text is empty.
    Empty,
    /// The field is there, and means nothing without `needs` (another field, or a wave).
    Needs {
        /// The field or the wave it needs.
        needs: &'static str,
    },
    /// There are too few or too many of them.
    Count {
        /// How many there are.
        count: usize,
        /// The fewest allowed.
        min: usize,
        /// The most allowed.
        max: usize,
    },
    /// The jumps' `at` do not rise.
    NotRising,
    /// The pitch, with its jumps and its vibrato, reaches a frequency outside the range.
    Reaches {
        /// The frequency reached, in hertz.
        value: f64,
        /// The range it must stay in.
        range: Range,
    },
    /// The number is in its range as written, and a slot's draw of `jitter` takes it out.
    Jittered {
        /// The value at an end of the jitter's range.
        value: f64,
        /// The range it must stay in.
        range: Range,
        /// The `jitter` field that moves it.
        jitter: &'static str,
    },
    /// The sound keeps several slots and nothing differs between them.
    Same,
    /// The text is not a pitch name from `C-1` to `G9`.
    NotAPitch,
    /// A patch may not have the field, or not this value of it: a patch is one rendering of one
    /// channel, dry.
    NotInPatch,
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
            Problem::Empty => write!(f, "`{field}` is empty"),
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
            Problem::Jittered {
                value,
                range,
                jitter,
            } => write!(
                f,
                "`{field}` reaches {value} with `{jitter}`, outside {} to {}",
                range.min, range.max
            ),
            Problem::Same => write!(
                f,
                "`{field}` is above 1 and every rendering would be the same: it needs a \
                 `jitter`, a noise, a breath, or a unison with a `phase`"
            ),
            Problem::NotAPitch => {
                write!(f, "`{field}` is not a pitch name from \"C-1\" to \"G9\"")
            }
            Problem::NotInPatch => write!(
                f,
                "`{field}` is not for a patch: a patch is one rendering of one channel, dry"
            ),
        }
    }
}

impl core::error::Error for Error {}

pub(crate) type Fault = (&'static str, Problem);

fn of_sound((field, problem): Fault) -> Error {
    Error {
        layer: None,
        field,
        problem,
    }
}

/// Checks a sound against the vocabulary's ranges and `limits`. A sound that passes renders, in
/// every one of its slots, at every rate in [`range::RATE`].
///
/// ```
/// use ascmearc_synth::{Layer, Limits, Sound, Wave, validate};
///
/// let mut layer = Layer::new(Wave::Sine); // a sine needs a pitch, and has none
/// let sound = Sound::new("hum", vec![layer]);
/// let error = validate(&sound, &Limits::CEILING).unwrap_err();
/// assert_eq!(error.to_string(), "layer 1: `freq` is missing, and this wave needs it");
/// ```
pub fn validate(sound: &Sound, limits: &Limits) -> Result<(), Error> {
    check_sound(sound, limits).map_err(of_sound)?;
    let count = sound.layers.len();
    if count < 1 || count > limits.layers {
        let problem = Problem::Count {
            count,
            min: 1,
            max: limits.layers,
        };
        return Err(of_sound(("layer", problem)));
    }
    let length = Range::new(0.0, limits.length);
    check_at(sound, &Shift::NONE, length)?;
    check_jitter(sound, length)
}

/// Checks a sound as a **patch**, which notes play: every field [`validate`] checks but the layers'
/// `hold` and the sound's whole length, which a note's own length replaces; and the patch's own
/// rules: a `root`, one variation and no `jitter`, at most `limits.layers` layers, and dry and
/// unplaced (no layer `pan`, no `echo`, no `reverb`, no `lfe`: the player places a note). A layer's
/// `unison.spread` is a patch's own stereo image (`lanes.rs`). A layer's jumps may fall anywhere
/// the longest `hold` would reach ([`range::HOLD`]).
pub fn validate_patch(sound: &Sound, limits: &PatchLimits) -> Result<(), Error> {
    let one = Limits {
        layers: limits.layers,
        length: f64::INFINITY,
        variations: 1,
    };
    check_sound(sound, &one).map_err(of_sound)?;
    match sound.root {
        None => return Err(of_sound(("root", Problem::Missing))),
        Some(root) if root > 127 => return Err(of_sound(("root", Problem::NotAPitch))),
        Some(_) => {}
    }
    let not_in_patch = |field| Err(of_sound((field, Problem::NotInPatch)));
    if sound.jitter.is_some() {
        return not_in_patch("jitter");
    }
    if sound.echo.is_some() {
        return not_in_patch("echo");
    }
    if sound.reverb.is_some() {
        return not_in_patch("reverb");
    }
    if sound.lfe.is_some() {
        return not_in_patch("lfe");
    }
    let count = sound.layers.len();
    if count < 1 || count > limits.layers {
        let problem = Problem::Count {
            count,
            min: 1,
            max: limits.layers,
        };
        return Err(of_sound(("layer", problem)));
    }
    for (index, written) in sound.layers.iter().enumerate() {
        let at = |(field, problem)| Error {
            layer: Some(index + 1),
            field,
            problem,
        };
        if written.pan != 0.0 {
            return Err(at(("pan", Problem::NotInPatch)));
        }
        // `scaled` with no shift is the layer as written, its jumps left to `check_layer`.
        let mut layer = slot::scaled(written, &Shift::NONE);
        layer.hold = range::HOLD.max;
        check_layer(&layer, &written.jumps, 1.0).map_err(at)?;
        check_partials(written, 1.0).map_err(at)?;
    }
    Ok(())
}

/// Checks a device rate.
pub fn validate_rate(rate: u32) -> Result<(), Error> {
    in_range("rate", f64::from(rate), range::RATE).map_err(of_sound)
}

/// Checks a slot's number against the sound's `variations`: its slots are 0 to one less.
pub fn validate_slot(sound: &Sound, slot: u32) -> Result<(), Error> {
    let slots = Range::new(0.0, f64::from(sound.variations.max(1) - 1));
    in_range("slot", f64::from(slot), slots).map_err(of_sound)
}

pub(crate) fn in_range(field: &'static str, value: f64, range: Range) -> Result<(), Fault> {
    if range.holds(value) {
        Ok(())
    } else {
        Err((field, Problem::OutOfRange { value, range }))
    }
}

/// A sound's own fields.
fn check_sound(sound: &Sound, limits: &Limits) -> Result<(), Fault> {
    if sound.id.is_empty() {
        return Err(("id", Problem::Empty));
    }
    in_range("gain", sound.gain, range::GAIN)?;
    let slots = Range::new(1.0, f64::from(limits.variations));
    in_range("variations", f64::from(sound.variations), slots)?;
    if let Some(jitter) = &sound.jitter {
        in_range("jitter.pitch", jitter.pitch, range::JITTER_SEMITONES)?;
        in_range("jitter.time", jitter.time, range::JITTER_TIME)?;
        in_range("jitter.filter", jitter.filter, range::JITTER_SEMITONES)?;
    }
    if sound.seed.as_deref() == Some("") {
        return Err(("seed", Problem::Empty));
    }
    if let Some(echo) = &sound.echo {
        in_range("echo.delay", echo.delay, range::ECHO_DELAY)?;
        in_range("echo.feedback", echo.feedback, range::ECHO_FEEDBACK)?;
        in_range("echo.mix", echo.mix, range::ECHO_MIX)?;
        in_range("echo.lowpass", echo.lowpass, range::ECHO_LOWPASS)?;
        in_range("echo.spread", echo.spread, range::SIDE)?;
    }
    if let Some(reverb) = &sound.reverb {
        in_range("reverb.size", reverb.size, range::REVERB_SIZE)?;
        in_range("reverb.decay", reverb.decay, range::REVERB_DECAY)?;
        in_range("reverb.damp", reverb.damp, range::REVERB_DAMP)?;
        in_range("reverb.mix", reverb.mix, range::REVERB_MIX)?;
        in_range("reverb.width", reverb.width, range::REVERB_WIDTH)?;
    }
    if let Some(lfe) = sound.lfe {
        in_range("lfe", lfe, range::LFE)?;
    }
    Ok(())
}

/// Every layer and the sound's length, with the numbers as `shift` makes them.
fn check_at(sound: &Sound, shift: &Shift, length: Range) -> Result<(), Error> {
    for (index, layer) in sound.layers.iter().enumerate() {
        check_layer(&slot::scaled(layer, shift), &layer.jumps, shift.time)
            .and_then(|()| check_partials(layer, shift.time))
            .map_err(|(field, problem)| Error {
                layer: Some(index + 1),
                field,
                problem,
            })?;
    }
    in_range("length", slot::length(sound, shift), length).map_err(of_sound)
}

/// What the jitter asks of the sound: something for each of its parts to move, slots to move
/// it in, and every number still in its range at both ends of every part.
fn check_jitter(sound: &Sound, length: Range) -> Result<(), Error> {
    let none = Jitter {
        pitch: 0.0,
        time: 0.0,
        filter: 0.0,
    };
    let jitter = sound.jitter.unwrap_or(none);
    let pitched = sound.layers.iter().any(|layer| layer.freq.is_some());
    let filtered = sound
        .layers
        .iter()
        .any(|layer| layer.lowpass.is_some() || layer.highpass.is_some());
    let needs = |field, needs| Err(of_sound((field, Problem::Needs { needs })));
    if jitter.pitch > 0.0 && !pitched {
        return needs("jitter.pitch", "a layer with `freq`");
    }
    if jitter.filter > 0.0 && !filtered {
        return needs("jitter.filter", "a layer with `lowpass` or `highpass`");
    }
    let varies = jitter.pitch > 0.0 || jitter.time > 0.0 || jitter.filter > 0.0;
    if sound.variations == 1 {
        for (field, amount) in [
            ("jitter.pitch", jitter.pitch),
            ("jitter.time", jitter.time),
            ("jitter.filter", jitter.filter),
        ] {
            if amount > 0.0 {
                return needs(field, "`variations` above 1");
            }
        }
        return Ok(());
    }
    // What is drawn from the slot's seed differs between slots by itself.
    if !varies && !sound.layers.iter().any(Layer::drawn) {
        return Err(of_sound(("variations", Problem::Same)));
    }

    let ends = [
        ("jitter.pitch", jitter.pitch, [1.0, 0.0, 0.0]),
        ("jitter.time", jitter.time, [0.0, 1.0, 0.0]),
        ("jitter.filter", jitter.filter, [0.0, 0.0, 1.0]),
    ];
    for (name, amount, [pitch, time, filter]) in ends {
        if amount == 0.0 {
            continue;
        }
        for side in [-1.0, 1.0] {
            let shift = Shift::at(&jitter, side * pitch, side * time, side * filter);
            check_at(sound, &shift, length).map_err(|error| jittered(error, name))?;
        }
    }
    Ok(())
}

/// An error found at an end of a jitter's range, said as what it is: the number is in its
/// range as written, and the jitter takes it out.
fn jittered(error: Error, jitter: &'static str) -> Error {
    let problem = match error.problem {
        Problem::OutOfRange { value, range } | Problem::Reaches { value, range } => {
            Problem::Jittered {
                value,
                range,
                jitter,
            }
        }
        other => other,
    };
    Error { problem, ..error }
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
const LOWPASS: MoveNames = MoveNames {
    plain: "lowpass",
    from: "lowpass.from",
    to: "lowpass.to",
    over: "lowpass.over",
};
const HIGHPASS: MoveNames = MoveNames {
    plain: "highpass",
    from: "highpass.from",
    to: "highpass.to",
    over: "highpass.over",
};
const CRUSH_RATE: MoveNames = MoveNames {
    plain: "crush_rate",
    from: "crush_rate.from",
    to: "crush_rate.to",
    over: "crush_rate.over",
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

/// One layer. `layer` is the layer as a slot reads it (`slot::scaled`, the written layer itself
/// for no shift) and `jumps` are the written ones, each `at` stretched by `time` here.
fn check_layer(layer: &Layer, jumps: &[Jump], time: f64) -> Result<(), Fault> {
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
        Some(_) if !matches!(layer.wave, Wave::Pulse | Wave::Glottal) => {
            return Err((
                "duty",
                Problem::Needs {
                    needs: "a pulse or glottal wave",
                },
            ));
        }
        Some(duty) => check_move(&DUTY, duty, range::DUTY, layer.repeat)?,
        None => {}
    }
    check_stages(layer)?;
    crate::winds::check(layer)?;
    crate::singer::check(layer)?;
    check_strings(layer)?;

    // What changes a pitch means nothing where there is none.
    let Some(freq) = &layer.freq else {
        let needs = Problem::Needs { needs: "`freq`" };
        if layer.pit {
            return Err(("pit", needs));
        }
        if !jumps.is_empty() {
            return Err(("jumps", needs));
        }
        if layer.vibrato.is_some() {
            return Err(("vibrato", needs));
        }
        return Ok(());
    };

    if jumps.len() > MAX_JUMPS {
        let problem = Problem::Count {
            count: jumps.len(),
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
    for jump in jumps {
        in_range("jumps.at", jump.at * time, Range::new(0.0, span))?;
        // (As written: stretching two times keeps their order.)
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
    let (below, above) = crate::winds::scoop_reach(layer);
    lowest += below;
    highest += above;
    let unsteady = crate::singer::reach(layer);
    lowest -= unsteady;
    highest += unsteady;
    // The copies reach half the detune either side (`unison.rs`).
    if let Some(unison) = &layer.unison {
        lowest -= unison.detune / 200.0;
        highest += unison.detune / 200.0;
    }
    // A pluck's line holds nothing lower than its `lowest`.
    let floor = match layer.wave {
        Wave::Pluck => layer.pluck.unwrap_or(Pluck::DEFAULT).lowest,
        _ => range::FREQ.min,
    };
    let reach = Range::new(floor.max(range::FREQ.min), range::FREQ.max);
    // The extremes the pitch can reach. With no jump and no vibrato both factors are exactly 1.
    for (end, semitones) in [
        (freq.from.min(freq.to), lowest),
        (freq.from.max(freq.to), highest),
    ] {
        let value = end * libm::exp2(semitones / 12.0);
        if !reach.holds(value) {
            return Err((
                "freq",
                Problem::Reaches {
                    value,
                    range: reach,
                },
            ));
        }
    }
    Ok(())
}

/// A layer's unison and its pluck.
fn check_strings(layer: &Layer) -> Result<(), Fault> {
    if let Some(unison) = &layer.unison {
        if !layer.wave.pitched() || layer.wave == Wave::Pluck {
            let needs = "a sine, triangle, saw, or pulse wave";
            return Err(("unison", Problem::Needs { needs }));
        }
        in_range(
            "unison.voices",
            f64::from(unison.voices),
            range::UNISON_VOICES,
        )?;
        in_range("unison.detune", unison.detune, range::UNISON_DETUNE)?;
        in_range("unison.spread", unison.spread, range::SHARE)?;
        in_range("unison.phase", unison.phase, range::SHARE)?;
    }
    if let Some(pluck) = &layer.pluck {
        if layer.wave != Wave::Pluck {
            let needs = "a pluck wave";
            return Err(("pluck", Problem::Needs { needs }));
        }
        in_range("pluck.ring", pluck.ring, range::PLUCK_RING)?;
        in_range("pluck.damp", pluck.damp, range::CORNER)?;
        in_range("pluck.bright", pluck.bright, range::SHARE)?;
        in_range("pluck.lowest", pluck.lowest, range::FREQ)?;
    }
    Ok(())
}

/// A layer's filter and its rough stage.
fn check_stages(layer: &Layer) -> Result<(), Fault> {
    match (&layer.lowpass, layer.resonance) {
        (None, Some(_)) => {
            let needs = "`lowpass`";
            return Err(("resonance", Problem::Needs { needs }));
        }
        (Some(lowpass), resonance) => {
            check_move(&LOWPASS, lowpass, range::CORNER, layer.repeat)?;
            if let Some(resonance) = resonance {
                in_range("resonance", resonance, range::RESONANCE)?;
            }
        }
        (None, None) => {}
    }
    if let Some(highpass) = &layer.highpass {
        check_move(&HIGHPASS, highpass, range::CORNER, layer.repeat)?;
    }
    if let Some(crush) = &layer.crush_rate {
        check_move(&CRUSH_RATE, crush, range::CRUSH_RATE, layer.repeat)?;
    }
    if let Some(bits) = layer.crush_bits {
        in_range("crush_bits", f64::from(bits), range::CRUSH_BITS)?;
    }
    if let Some(drive) = layer.drive {
        in_range("drive", drive, range::DRIVE)?;
    }
    in_range("pan", layer.pan, range::SIDE)?;
    Ok(())
}

/// A layer's bank of partials: a pitched wave's, at most [`MAX_PARTIALS`], each number in its range
/// with its times stretched by `time` (a slot's `jitter.time`). `layer` is the written one.
fn check_partials(layer: &Layer, time: f64) -> Result<(), Fault> {
    if layer.partials.is_empty() {
        return Ok(());
    }
    if !layer.wave.pitched() {
        let needs = "a pitched wave";
        return Err(("partials", Problem::Needs { needs }));
    }
    // A pluck's loop and a section's copies are each in the one wave's place, as a bank is.
    if layer.wave == Wave::Pluck || layer.unison.is_some() {
        let needs = "a sine, triangle, saw, or pulse wave with no `unison`";
        return Err(("partials", Problem::Needs { needs }));
    }
    if layer.partials.len() > MAX_PARTIALS {
        let problem = Problem::Count {
            count: layer.partials.len(),
            min: 0,
            max: MAX_PARTIALS,
        };
        return Err(("partials", problem));
    }
    for partial in &layer.partials {
        in_range("partials.ratio", partial.ratio, range::PARTIAL_RATIO)?;
        in_range("partials.level", partial.level, range::PARTIAL_LEVEL)?;
        in_range(
            "partials.attack",
            partial.attack * time,
            range::PARTIAL_ATTACK,
        )?;
        if let Some(decay) = partial.decay {
            in_range("partials.decay", decay * time, range::PARTIAL_DECAY)?;
        }
    }
    Ok(())
}
