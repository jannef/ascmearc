//! Every value that changes, as a closed formula of the time since the layer began: a move, a jump,
//! the vibrato's swing, the envelope's gain, the tremolo's dip. Nothing here is stepped from the
//! sample before, so the device's rate changes how finely a sound is drawn and nothing else, and
//! nothing drifts.
//!
//! All of it is `f64`, and all of it assumes a layer that passed [`crate::validate`]: that is
//! what makes the reciprocals of a stage's length (`attack`, `decay`) and of `over` finite. A
//! divisor is kept as its reciprocal, so a sample multiplies.

use crate::check::MAX_JUMPS;
use crate::osc::sine;
use crate::singer::Waver;
use crate::sound::{Curve, Jump, Layer, Move, Tremolo, Vibrato, Wave};

/// The PC speaker's timer (the 8253's input clock), in Hz. Its pitches are this over a whole
/// divisor.
pub(crate) const PIT_HZ: f64 = 1_193_182.0;

/// The speaker's pitch nearest `freq`: the timer over the nearest whole divisor.
pub(crate) fn pit(freq: f64) -> f64 {
    PIT_HZ / libm::round(PIT_HZ / freq)
}

/// The time into the current repeat: the time itself for a layer without `repeat`.
fn local(time: f64, repeat: Option<f64>) -> f64 {
    match repeat {
        // The floor can land an ulp past `time * repeat`'s true cell; never before zero.
        Some(repeat) => (time - libm::floor(time * repeat) / repeat).max(0.0),
        None => time,
    }
}

/// How long a move takes when it does not say: the layer, or one repeat of it.
fn whole(layer: &Layer) -> f64 {
    match layer.repeat {
        Some(repeat) => 1.0 / repeat,
        None => layer.length(),
    }
}

/// A layer's pitch (or its noise's clock) at a moment: its move, its jumps, its vibrato, and
/// the speaker's steps.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pitch {
    from: f64,
    /// `log2(to / from)`: the move is a straight line in octaves.
    octaves: f64,
    /// `1 / over`.
    per_over: f64,
    jumps: [Jump; MAX_JUMPS],
    jump_count: usize,
    vibrato: Option<Vibrato>,
    /// Turns the vibrato starts at: 0 but for a section's player (`section.rs`).
    phase: f64,
    repeat: Option<f64>,
    pit: bool,
    /// The pitch, when nothing moves it: no formula is worked each sample then.
    fixed: Option<f64>,
    /// The last octaves above `from` and their ratio, `exp2` of them: a pitch that has stopped
    /// moving (its move over, its jumps past, no vibrato) is not worked again each sample.
    last: (f64, f64),
}

impl Pitch {
    #[cfg(test)]
    pub(crate) fn new(layer: &Layer, freq: &Move) -> Pitch {
        Pitch::stretched(layer, freq, &layer.jumps, 1.0)
    }

    /// The pitch of a layer whose times a slot has stretched (`slot::scaled`): `layer` and
    /// `freq` are the stretched ones, and `jumps` are the written ones, each `at` to be
    /// multiplied by `time` here (a layer's jumps are a `Vec`, and a voice allocates nothing).
    pub(crate) fn stretched(layer: &Layer, freq: &Move, written: &[Jump], time: f64) -> Pitch {
        let mut jumps = [Jump {
            at: 0.0,
            semitones: 0.0,
        }; MAX_JUMPS];
        let jump_count = written.len().min(MAX_JUMPS);
        for (jump, written) in jumps.iter_mut().zip(written) {
            *jump = Jump {
                at: written.at * time,
                semitones: written.semitones,
            };
        }
        let still = freq.from == freq.to && jump_count == 0 && layer.vibrato.is_none();
        let fixed = still.then(|| if layer.pit { pit(freq.from) } else { freq.from });
        Pitch {
            from: freq.from,
            octaves: libm::log2(freq.to / freq.from),
            per_over: 1.0 / freq.over.unwrap_or_else(|| whole(layer)),
            jumps,
            jump_count,
            vibrato: layer.vibrato,
            phase: 0.0,
            repeat: layer.repeat,
            pit: layer.pit,
            fixed,
            last: (0.0, 1.0),
        }
    }

    /// Its vibrato started at `phase` turns.
    pub(crate) fn set_phase(&mut self, phase: f64) {
        self.phase = phase;
    }

    /// The note's pitch in Hz as written, at rest, times `ratio`.
    pub(crate) fn written(&self, ratio: f64) -> f64 {
        self.from * ratio
    }

    /// The pitch in Hz, `time` seconds into the layer.
    #[cfg(test)]
    pub(crate) fn at(&self, time: f64) -> f64 {
        let mut pitch = *self;
        pitch.scaled(time, 1.0)
    }

    /// The pitch in Hz, `time` seconds into the layer, times `ratio` before the speaker's steps
    /// snap it: a note's transposition and its pitch ramps. At a `ratio` of 1 it is `Pitch::at`, to
    /// the bit.
    #[inline(always)]
    pub(crate) fn scaled(&mut self, time: f64, ratio: f64) -> f64 {
        self.held(time, ratio, None)
    }

    /// [`Pitch::scaled`], as a singer holds it.
    #[inline(always)]
    pub(crate) fn held(&mut self, time: f64, ratio: f64, waver: Option<&Waver>) -> f64 {
        if waver.is_none()
            && let Some(fixed) = self.fixed
        {
            if ratio == 1.0 {
                return fixed;
            }
            let freq = self.from * ratio;
            return if self.pit { pit(freq) } else { freq };
        }
        let into = local(time, self.repeat);
        let share = (into * self.per_over).min(1.0);
        let mut semitones = 0.0;
        for jump in &self.jumps[..self.jump_count] {
            if into >= jump.at {
                semitones = jump.semitones;
            }
        }
        if let Some(vibrato) = &self.vibrato
            && time >= vibrato.after
        {
            let turns = vibrato.rate * (time - vibrato.after) + self.phase;
            semitones += match waver {
                Some(waver) => {
                    let (off, depth) = waver.vibrato(time - vibrato.after);
                    vibrato.depth * depth * sine(turns + off)
                }
                None => vibrato.depth * sine(turns),
            };
        }
        if let Some(waver) = waver {
            semitones += waver.off(time);
        }
        let octaves = share * self.octaves + semitones * (1.0 / 12.0);
        if octaves != self.last.0 {
            self.last = (octaves, libm::exp2(octaves));
        }
        let freq = self.from * ratio * self.last.1;
        if self.pit { pit(freq) } else { freq }
    }
}

/// A value in hertz that only its move changes: a filter's corner, the crush's clock. It moves
/// by equal ratios, a straight line in octaves, and starts over with the layer's `repeat`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sweep {
    from: f64,
    octaves: f64,
    /// `1 / over`.
    per_over: f64,
    repeat: Option<f64>,
    still: bool,
}

impl Sweep {
    pub(crate) fn new(layer: &Layer, value: &Move) -> Sweep {
        Sweep {
            from: value.from,
            octaves: libm::log2(value.to / value.from),
            per_over: 1.0 / value.over.unwrap_or_else(|| whole(layer)),
            repeat: layer.repeat,
            still: value.from == value.to,
        }
    }

    /// The value, when it does not move.
    pub(crate) fn fixed(&self) -> Option<f64> {
        self.still.then_some(self.from)
    }

    /// The value in Hz, `time` seconds into the layer.
    pub(crate) fn at(&self, time: f64) -> f64 {
        if self.still {
            return self.from;
        }
        let share = (local(time, self.repeat) * self.per_over).min(1.0);
        self.from * libm::exp2(share * self.octaves)
    }
}

/// A pulse's duty at a moment: a straight line between its two ends.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Duty {
    from: f64,
    span: f64,
    /// `1 / over`.
    per_over: f64,
    repeat: Option<f64>,
}

impl Duty {
    pub(crate) fn new(layer: &Layer) -> Duty {
        let default = if layer.wave == Wave::Glottal {
            0.6
        } else {
            0.5
        };
        let duty = layer.duty.unwrap_or(Move::fixed(default));
        Duty {
            from: duty.from,
            span: duty.to - duty.from,
            per_over: 1.0 / duty.over.unwrap_or_else(|| whole(layer)),
            repeat: layer.repeat,
        }
    }

    pub(crate) fn at(&self, time: f64) -> f64 {
        if self.span == 0.0 {
            return self.from;
        }
        let share = (local(time, self.repeat) * self.per_over).min(1.0);
        self.from + share * self.span
    }
}

// `FALL`, how far the exponential fall goes before it is brought to exactly zero (60 dB,
// `ln(1000)`), and the fall's table, `FALLS` and `FLOOR`: made by `build.rs`.
include!(concat!(env!("OUT_DIR"), "/fall.rs"));

/// The exponential fall, `fallen` (0 to under 1) of the way through: `(e^(−FALL fallen) −
/// e^−FALL) / (1 − e^−FALL)`, from 1 to 0. The table holds it at each 256th; the rest of the way,
/// `e^−y` for a `y` under `FALL / 256`, is its series to `y⁴`: over by under `y⁵ / 120` (1.2e-10),
/// so it still falls where one 256th meets the next.
fn fall(fallen: f64) -> f64 {
    let at = fallen * FALLS.len() as f64;
    let whole = at as usize;
    let y = (at - whole as f64) * (FALL / FALLS.len() as f64);
    let rest = 1.0 - y * (1.0 - y * (0.5 - y * (1.0 / 6.0 - y * (1.0 / 24.0))));
    FALLS[whole] * rest - FLOOR
}

/// A layer's gain at a moment (the envelope and the tremolo), and the layer's level.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Envelope {
    attack: f64,
    /// `1 / attack`.
    per_attack: f64,
    /// `attack + hold`: when the fall starts.
    full_until: f64,
    decay: f64,
    /// `1 / decay`.
    per_decay: f64,
    /// `attack + hold + decay`: the layer's length.
    length: f64,
    curve: Curve,
    tremolo: Option<Tremolo>,
    /// The layer's level as a linear gain.
    level: f64,
    /// A note's envelope: the fall starts here, when the note's length has passed, from wherever
    /// the rise had got to. `None`: a sound's, whose fall starts after its `hold`.
    release: Option<f64>,
}

impl Envelope {
    pub(crate) fn new(layer: &Layer) -> Envelope {
        Envelope {
            attack: layer.attack,
            per_attack: 1.0 / layer.attack,
            full_until: layer.attack + layer.hold,
            decay: layer.decay,
            per_decay: 1.0 / layer.decay,
            length: layer.length(),
            curve: layer.curve,
            tremolo: layer.tremolo,
            level: libm::pow(10.0, layer.level / 20.0),
            release: None,
        }
    }

    /// A note's envelope: the layer's `hold` is replaced by "until `release` seconds into the
    /// layer", and the fall starts there from the gain the rise reached (a note shorter than
    /// the attack falls from short of full). A `release` at or before the layer's start leaves
    /// it silent.
    pub(crate) fn note(layer: &Layer, release: f64) -> Envelope {
        let mut envelope = Envelope::new(layer);
        envelope.release_at(release);
        envelope
    }

    /// Moves a note's fall to start at `release` seconds into the layer, if that is sooner than
    /// it was: the note is let go early, and falls from where it is.
    pub(crate) fn release_at(&mut self, release: f64) {
        let release = release.max(0.0);
        if self.release.is_none_or(|before| release < before) {
            self.release = Some(release);
            self.length = release + self.decay;
        }
    }

    /// Moves a note's fall, not begun yet, to `release` seconds into the layer, later or sooner:
    /// the envelope the note would have had with that length.
    pub(crate) fn hold_to(&mut self, release: f64) {
        self.release = None;
        self.release_at(release);
    }

    /// The layer's length in seconds. The gain is zero from here on.
    pub(crate) fn length(&self) -> f64 {
        self.length
    }

    /// The envelope alone, 0 to 1: zero at the layer's first moment and from its last one on.
    /// A stage is found by comparing `time` with its bounds.
    pub(crate) fn shape(&self, time: f64) -> f64 {
        if let Some(release) = self.release {
            return self.note_shape(time, release);
        }
        if time < self.attack {
            return time * self.per_attack;
        }
        if time < self.full_until {
            return 1.0;
        }
        let fallen = (time - self.full_until) * self.per_decay;
        if time >= self.length || fallen >= 1.0 {
            return 0.0;
        }
        match self.curve {
            Curve::Linear => 1.0 - fallen,
            Curve::Exp => fall(fallen),
        }
    }

    /// A note's envelope, falling from `release` on: the rise, held at full once it is there,
    /// until `release`; then the gain the rise reached by then, times the fall's shape.
    fn note_shape(&self, time: f64, release: f64) -> f64 {
        let rise = |time: f64| {
            if time < self.attack {
                time * self.per_attack
            } else {
                1.0
            }
        };
        if time < release {
            return rise(time);
        }
        let fallen = (time - release) * self.per_decay;
        if time >= self.length || fallen >= 1.0 {
            return 0.0;
        }
        let from = rise(release);
        match self.curve {
            Curve::Linear => from * (1.0 - fallen),
            Curve::Exp => from * fall(fallen),
        }
    }

    /// The layer's level as a linear gain: what it is multiplied by where the layers are
    /// added, after its filter and its rough stage, which therefore see it at full scale.
    pub(crate) fn level(&self) -> f64 {
        self.level
    }

    /// The gain the oscillator is shaped by: the envelope, times the tremolo's dip.
    pub(crate) fn gain(&self, time: f64) -> f64 {
        let mut gain = self.shape(time);
        if let Some(tremolo) = &self.tremolo {
            // Full at the start, smooth: 1 − depth (1 − cos) / 2.
            let dip = (1.0 - sine(tremolo.rate * time + 0.25)) / 2.0;
            gain *= 1.0 - tremolo.depth * dip;
        }
        gain
    }
}
