//! A layer's breath (docs/design/synth-orchestra/brass-winds.md): white noise through a
//! band-pass, added to the layer's wave before its envelope and its filters, so the breath
//! swells and dies with the tone and goes through the same body (its low-pass, its formants).
//! A flute's air, a reed's hiss, and a brass player's breathy onset are the one stage.
//!
//! **Level.** The white is the noises' white (`noise.rs`): the same power in every hertz at
//! every rate. Its band-pass is the state-variable filter's band output times `k`, so its peak
//! at `centre` is exactly 1 (0 dB) whatever the Q; `level` is the gain there. So the breath is
//! the same breath at every rate that carries its band. The **onset** is a gain that starts
//! at its own level and reaches the steady one over `fall` seconds as `(1 − t / fall)²` of the
//! way: a closed formula of the time, exactly the steady level from `fall` on.
//!
//! A centre near the top of what the device's rate carries fades the breath out, and one past
//! it is silent ([`near_top`]): its hiss is never moved down into the band at full level.
//!
//! It costs a draw, one filter tick, and a few multiplications a sample: much less than a
//! second layer, which would be an oscillator, an envelope, and a filter pair of its own, and
//! which a patch's two layers (music §9.4's `patch_layers`) cannot spare.

use crate::filter::{Coeffs, Svf, near_top};
use crate::noise::{Rng, white_scale};
use crate::sound::Breath;

/// A breath, sounding.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BreathVoice {
    rng: Rng,
    /// What a uniform draw is multiplied by: white of the noises' power.
    white: f64,
    coeffs: Coeffs,
    /// `1 / Q`: the band output times this peaks at 1.
    k: f64,
    svf: Svf,
    /// The steady gain.
    level: f64,
    /// The onset's first gain and its fall in seconds.
    onset: Option<(f64, f64)>,
}

/// A gain of `db` decibels.
fn gain(db: f64) -> f64 {
    libm::pow(10.0, db / 20.0)
}

impl BreathVoice {
    /// `breath` on a device at `rate`, its noise from `rng`.
    pub(crate) fn new(breath: &Breath, rate: f64, rng: Rng) -> BreathVoice {
        let q = breath.q.unwrap_or(1.0);
        let fade = near_top(breath.centre, rate);
        BreathVoice {
            rng,
            white: white_scale(rate),
            coeffs: Coeffs::new(breath.centre, q, rate),
            k: 1.0 / q,
            svf: Svf::default(),
            level: gain(breath.level) * fade,
            onset: breath
                .onset
                .map(|onset| (gain(onset.level) * fade, onset.fall)),
        }
    }

    /// The breath's gain `time` seconds into the layer.
    pub(crate) fn gain(&self, time: f64) -> f64 {
        match self.onset {
            Some((start, fall)) if time < fall => {
                let left = 1.0 - time / fall;
                self.level + (start - self.level) * left * left
            }
            _ => self.level,
        }
    }

    /// The next sample of the breath, `time` seconds into the layer, before the envelope.
    #[inline(always)]
    pub(crate) fn tick(&mut self, time: f64) -> f64 {
        let noise = self.rng.unit() * self.white;
        let band = self.k * self.svf.band(&self.coeffs, noise);
        band * self.gain(time)
    }
}
