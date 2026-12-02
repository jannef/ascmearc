//! The brass's two (docs/design/synth-orchestra/brass-winds.md): a low-pass whose corner
//! follows a note's dynamic (`bright`), and a pitch that scoops onto the note (`scoop`).
//!
//! **Bright.** A horn played softly is dark and played loudly is brassy: its spectrum's top
//! rises with its level. The layer's low-pass corner, as its move has it at `time`, is times
//! `2^(bright × dynamic)`, where the dynamic is the note's own gain in dB (its dynamic mark,
//! its accent, its hairpin's ramp: never the patch's level or its channel's lanes, which are
//! the mix's, `player.rs`). The dynamics' loudest marks are 0 dB (music §6.2), so a patch
//! writes its low-pass as its loudest note has it and every quieter note is darker. The
//! corner is held to the vocabulary's corners, 20 Hz to 20 kHz. At 0 dB the filter is the
//! layer's plain low-pass, to the bit, so a sound (always at 0 dB) is unchanged by it.
//!
//! The dynamic moves only as the player's control values do, drawn straight between its grid
//! points, so the corner never steps. The coefficients are worked again only when the corner
//! moves: a note with no ramp and a fixed corner works them once.
//!
//! **Scoop.** The pitch starts `semitones` from the note and arrives over `over` seconds as
//! `semitones × (1 − t / over)²`: fast at first, then settling with no corner, and exactly on
//! the note from `over` on. A closed formula of the time, so the same at every rate.

use std::f64::consts::FRAC_1_SQRT_2;

use crate::check::range;
use crate::control::Sweep;
use crate::filter::{Coeffs, Svf};
use crate::sound::{Layer, Move, Scoop};

/// A layer's low-pass whose corner follows the note's dynamic. It stands where the layer's
/// low-pass stands, in its place: one corner, and a state for each of its `N` lanes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bright<const N: usize = 1> {
    corner: Sweep,
    q: f64,
    /// Octaves a decibel.
    octaves: f64,
    svf: [Svf; N],
    /// The dynamic `scale` was worked for, in dB.
    dynamic: f64,
    /// `2^(octaves × dynamic)`.
    scale: f64,
    /// The corner `coeffs` were worked for, in Hz.
    worked: f64,
    coeffs: Coeffs,
}

impl<const N: usize> Bright<N> {
    /// The layer's low-pass at `corner`, `octaves` a decibel, on a device at `rate`.
    pub(crate) fn new(layer: &Layer, corner: &Move, octaves: f64, rate: f64) -> Bright<N> {
        let corner = Sweep::new(layer, corner);
        let q = layer.resonance.unwrap_or(FRAC_1_SQRT_2);
        let worked = corner.at(0.0);
        Bright {
            corner,
            q,
            octaves,
            svf: [Svf::default(); N],
            dynamic: 0.0,
            scale: 1.0,
            worked,
            coeffs: Coeffs::new(worked, q, rate),
        }
    }

    /// Each lane filtered in place (`Filter::lanes`), `time` seconds into the layer, for a note
    /// at `dynamic` dB.
    pub(crate) fn lanes(&mut self, x: &mut [f64; N], time: f64, rate: f64, dynamic: f64) {
        if dynamic != self.dynamic {
            self.dynamic = dynamic;
            self.scale = libm::exp2(self.octaves * dynamic);
        }
        let corner = self.corner.at(time) * self.scale;
        let corner = corner.clamp(range::CORNER.min, range::CORNER.max);
        if corner != self.worked {
            self.worked = corner;
            self.coeffs = Coeffs::new(corner, self.q, rate);
        }
        for (lane, svf) in x.iter_mut().zip(&mut self.svf) {
            *lane = svf.tick(&self.coeffs, *lane).0;
        }
    }

    pub(crate) fn quiet(&self) -> bool {
        self.svf.iter().all(Svf::quiet)
    }

    /// The corner it filters at now, in Hz.
    #[cfg(test)]
    pub(crate) fn corner(&self) -> f64 {
        self.worked
    }
}

#[cfg(test)]
impl Bright {
    /// The one lane's filtered sample: [`Bright::lanes`].
    pub(crate) fn tick(&mut self, x: f64, time: f64, rate: f64, dynamic: f64) -> f64 {
        let mut lanes = [x];
        self.lanes(&mut lanes, time, rate, dynamic);
        lanes[0]
    }
}

/// The scoop's factor on the pitch `time` seconds into the layer: 1 from `over` on.
pub(crate) fn scoop(scoop: &Scoop, time: f64) -> f64 {
    if time >= scoop.over {
        return 1.0;
    }
    let left = 1.0 - time / scoop.over;
    libm::exp2(scoop.semitones * left * left / 12.0)
}
