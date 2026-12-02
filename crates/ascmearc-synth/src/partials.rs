//! A layer's bank of partials: the struck metals (docs/design/synth-orchestra/percussion.md).
//!
//! A bell, a gong, a cymbal, an anvil rings at frequencies that are no whole multiples of one
//! another, and each dies at its own pace: the high ones first, so the strike is bright and the
//! ring mellows. A bank is that, written down: each [`Partial`] is the layer's wave at its own
//! `ratio` of the layer's pitch (so the pitch's move, its jumps, its vibrato, and a note's
//! transposition move every partial together), with its own level, its own straight rise, and
//! its own fall of 60 dB in `decay` seconds, all of it under the layer's envelope. A sine bank
//! is modal synthesis; a bank of pulses at the right ratios is the drum machines' cymbal, each
//! square's own harmonics filling in a dense, clangorous spectrum.
//!
//! **The bank has a sine's loudness**, as every wave does: the written levels are scaled
//! together so their powers add to one sine's, before anything falls. The scale is the written
//! numbers', so it is the same at every rate.
//!
//! **What is above 16 kHz is dropped, at every rate.** A partial whose frequency (its ratio
//! times the pitch at that moment) is above [`TOP_FROM`] fades in a straight line to silence
//! at [`TOP_TO`], by its frequency in hertz and not by a share of the rate: a ratio of 20 on a
//! 1 kHz pitch is the same silence at 44.1 kHz and at 192 kHz, where one device could carry it
//! and the other would fold it back. Below 44.1 kHz the oscillators' own fade near half the
//! rate (`osc::fade`) silences what that device cannot carry.
//!
//! **The fall is a product, not a formula.** Each partial's gain is multiplied by the same
//! factor every sample, worked out once from its `decay` and the rate: one multiplication a
//! partial a sample, where the formula would be an exponential. It starts at the formula's
//! value at the layer's first sample, so the gain is the formula's at every sample to the
//! rounding of the products. A gain that falls under [`SILENT`] (−200 dB) is set to exactly 0
//! and the partial is passed over from then on: no gain decays into the subnormals, and a
//! long ring costs only the partials still sounding.

use crate::noise::TURN;
use crate::osc;
use crate::sound::{MAX_PARTIALS, Partial, Wave};

/// Hz: a partial above this starts to fade.
pub(crate) const TOP_FROM: f64 = 16000.0;
/// Hz: a partial at or above this is silent.
pub(crate) const TOP_TO: f64 = 17000.0;

/// A partial's gain under this is exactly 0, for good: −200 dB, far above the subnormals.
pub(crate) const SILENT: f64 = 1.0e-10;

/// The gain of a partial at `freq` Hz: 1 up to [`TOP_FROM`], a straight fall to 0 at
/// [`TOP_TO`].
pub(crate) fn top(freq: f64) -> f64 {
    ((TOP_TO - freq) / (TOP_TO - TOP_FROM)).clamp(0.0, 1.0)
}

/// One partial, sounding.
#[derive(Clone, Copy, Debug)]
struct Mode {
    /// Times the layer's pitch.
    ratio: f64,
    /// Its share of the bank, the bank's scale worked in.
    amplitude: f64,
    /// Seconds of its rise; 0: none.
    attack: f64,
    /// Its fall's factor a sample; 1: it falls only with the layer.
    factor: f64,
    /// `-3 / decay`: the fall's exponent of ten a second, for the gain at a moment.
    fall: f64,
    /// Its fall so far: [`SILENT`] or more, or exactly 0 once it has died.
    gain: f64,
    /// Its phase, as a share of 2³².
    phase: u32,
}

const QUIET: Mode = Mode {
    ratio: 0.0,
    amplitude: 0.0,
    attack: 0.0,
    factor: 1.0,
    fall: 0.0,
    gain: 0.0,
    phase: 0,
};

/// A layer's bank, sounding: at most [`MAX_PARTIALS`] partials inline, so it never allocates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bank {
    modes: [Mode; MAX_PARTIALS],
    count: usize,
}

impl Bank {
    /// The bank of the written `partials`, their times stretched by `time` (a slot's
    /// `jitter.time`), on a device at `rate`. `None` for no partials: the layer's one wave.
    pub(crate) fn new(partials: &[Partial], time: f64, rate: f64) -> Option<Bank> {
        if partials.is_empty() {
            return None;
        }
        let count = partials.len().min(MAX_PARTIALS);
        let partials = &partials[..count];
        let level = |partial: &Partial| libm::pow(10.0, partial.level / 20.0);
        let power: f64 = partials
            .iter()
            .map(|partial| level(partial) * level(partial))
            .sum();
        let scale = 1.0 / libm::sqrt(power);
        let mut modes = [QUIET; MAX_PARTIALS];
        for (mode, partial) in modes.iter_mut().zip(partials) {
            let fall = partial.decay.map_or(0.0, |decay| -3.0 / (decay * time));
            *mode = Mode {
                ratio: partial.ratio,
                amplitude: level(partial) * scale,
                attack: partial.attack * time,
                factor: libm::pow(10.0, fall / rate),
                fall,
                gain: 1.0,
                phase: 0,
            };
        }
        Some(Bank { modes, count })
    }

    /// The bank at its first sample, `time` seconds into the layer, when the layer's pitch has
    /// made `turns` cycles: each partial's phase is its ratio of them, and its fall the
    /// formula's by then.
    pub(crate) fn start(&mut self, time: f64, turns: f64) {
        for mode in &mut self.modes[..self.count] {
            let turns = turns * mode.ratio;
            mode.phase = ((turns - libm::floor(turns)) * TURN) as u32;
            mode.gain = libm::pow(10.0, mode.fall * time);
            if mode.gain < SILENT {
                mode.gain = 0.0;
            }
        }
    }

    /// The bank's sample `time` seconds into the layer, its pitch's phase advancing `step` a
    /// sample (`freq / rate`), each partial the layer's `wave` (a pulse at `duty`). Before the
    /// layer's envelope.
    #[inline(always)]
    pub(crate) fn sample(&mut self, time: f64, step: f64, rate: f64, wave: Wave, duty: f64) -> f64 {
        let mut sum = 0.0;
        for mode in &mut self.modes[..self.count] {
            if mode.gain == 0.0 {
                continue;
            }
            let step = step * mode.ratio;
            let phase = f64::from(mode.phase) / TURN;
            // Through 64 bits: a partial past the rate is a step above one, which wraps.
            mode.phase = mode.phase.wrapping_add((step * TURN) as u64 as u32);
            let rise = if time < mode.attack {
                time / mode.attack
            } else {
                1.0
            };
            let gain = mode.amplitude * mode.gain * rise * top(step * rate) * osc::fade(step);
            mode.gain *= mode.factor;
            if mode.gain < SILENT {
                mode.gain = 0.0;
            }
            if gain == 0.0 {
                continue;
            }
            let width = osc::reach(step, rate) * step;
            let value = match wave {
                Wave::Sine => osc::sine(phase),
                Wave::Triangle => osc::triangle(phase, width),
                Wave::Saw => osc::saw(phase, width),
                _ => osc::pulse(phase, width, duty),
            };
            sum += gain * value;
        }
        sum
    }

    /// Each partial's fall so far, for the tests.
    #[cfg(test)]
    pub(crate) fn gains(&self) -> impl Iterator<Item = f64> + '_ {
        self.modes[..self.count].iter().map(|mode| mode.gain)
    }
}
