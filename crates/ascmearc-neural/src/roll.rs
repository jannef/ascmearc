//! The r of the tongue's tip. The lessons' speakers say theirs at the back, so the mouth's network has none to
//! give: its place and its beats are numbers, until sung lessons teach it. Where no vowel follows it, the mouth is
//! the network's, and only the beats are laid on that.

use core::array::from_fn;

use crate::chance::Chance;
use crate::curves::{exp, sin_cos, smooth};
use crate::poser::Pose;
use crate::speech::{BANDS, FRAMES, ROLLS};
use crate::tract::Bands;
use crate::voice::held;

/// Frames in which the tongue comes to its place, and leaves it.
const COMES: f32 = 0.04 * FRAMES;
/// Of each of the lower resonances its place in Hz, the share of the vowel's own that it keeps, the dB it loses,
/// and the dB under which it does not lie before that.
const MOUTH: [[f32; 4]; 5] = [
    [450.0, 0.2, 4.0, 0.0],
    [1450.0, 0.3, 5.0, -8.0],
    [2500.0, 0.4, 6.0, -14.0],
    [4000.0, 0.8, 8.0, -20.0],
    [5000.0, 1.0, 8.0, -18.0],
];
/// The tongue's beats, of each of [`ROLLS`]: so many a second, their dB, and the share of each that is shut.
const BEATS: [[f32; 3]; ROLLS.len()] = [[25.0, 15.0, 0.43], [27.0, 11.0, 0.75], [14.0, 15.0, 0.24]];
/// The share by which they differ.
const UNEVEN: f32 = 0.2;
/// The most of them, and of each of [`ROLLS`]: after its syllable's vowel an r beats once, however long it is.
const MOST: usize = 16;
const OWN: [usize; ROLLS.len()] = [MOST, MOST, 1];

/// An r in its place in a breath, in frames of the mouth's network.
#[derive(Clone, Debug)]
pub(crate) struct Roll {
    from: f32,
    to: f32,
    /// Which of [`ROLLS`] it is.
    which: usize,
    /// Whether the mouth's network moves the mouth to it ([`Sign::is_taught`](crate::Sign)).
    taught: bool,
    /// How deep each beat is beside the mean.
    beats: [f32; MOST],
}

impl Roll {
    /// Frames of the one beat of an r after its syllable's vowel.
    pub(crate) fn beat() -> i32 {
        libm::roundf(FRAMES / BEATS[ROLLS.len() - 1][0]) as i32
    }

    pub(crate) fn new(
        [from, to]: [i32; 2],
        which: usize,
        taught: bool,
        chance: &mut Chance,
    ) -> Self {
        Self {
            from: from as f32,
            to: to as f32,
            which,
            taught,
            beats: from_fn(|_| 1.0 + UNEVEN * (2.0 * chance.even() - 1.0)),
        }
    }

    /// Whether the tongue is at its place at a frame, or on its way.
    pub(crate) fn is_near(&self, frame: f32) -> bool {
        frame > self.from - COMES && frame < self.to + COMES
    }

    /// What it does to a voice whose mouth would stand in `pose`, as strengths by band.
    pub(crate) fn bent(&self, frame: f32, pose: &Pose, bands: &Bands) -> [f32; BANDS] {
        let away = (self.from - frame).max(frame - self.to).max(0.0);
        let near = if self.taught {
            0.0
        } else {
            smooth(1.0 - away / COMES)
        };
        let beaten = self.beaten(frame);
        let mut bent = *pose;
        for (peak, [place, keeps, loss, clear]) in bent.peaks.iter_mut().zip(MOUTH) {
            peak.hertz += near * (1.0 - keeps) * (place - peak.hertz);
            peak.level += near * ((clear - peak.level).max(0.0) - loss) - beaten;
        }
        // The first resonance does not fall under the pitch, unless the vowel's does.
        let least = pose.hertz.min(pose.peaks[0].hertz);
        bent.peaks[0].hertz = bent.peaks[0].hertz.max(least);
        let (bent, plain) = (bands.of(&bent), bands.of(pose));
        from_fn(|band| exp(held(bent[band] - plain[band], -9.0, 1.7)))
    }

    /// dB that the tongue's beats take.
    fn beaten(&self, frame: f32) -> f32 {
        let [rate, deep, shut] = BEATS[self.which];
        if frame < self.from || frame >= self.to {
            return 0.0;
        }
        let long = (self.to - self.from) / FRAMES;
        let count = ((rate * long) as usize).clamp(1, OWN[self.which]);
        let middle = 0.5 * (self.from + self.to);
        let at = (frame - middle) / FRAMES * rate.max(1.0 / long) + 0.5 * count as f32;
        let beat = (at.max(0.0) as usize).min(count - 1);
        let up = held((at - beat as f32 - 0.5) / shut + 0.5, 0.0, 1.0);
        let (sin, _) = sin_cos(0.5 * up);
        deep * self.beats[beat] * sin * sin
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As many dips as a tongue beats in the time, one even in the shortest, and none outside.
    #[test]
    fn the_tongue_beats() {
        for (long, which, wanted) in [(3, 0, 1), (22, 0, 2), (23, 1, 3), (12, 2, 1), (40, 2, 1)] {
            let roll = Roll::new([100, 100 + long], which, false, &mut Chance(1));
            let all: Vec<f32> = (900..1300).map(|k| roll.beaten(k as f32 / 10.0)).collect();
            let least = 0.7 * BEATS[which][1];
            let dips = all.windows(2).filter(|w| w[0] < least && w[1] >= least);
            assert_eq!(dips.count(), wanted, "{which}, {long}");
            assert_eq!(all[99], 0.0);
            assert_eq!(roll.beaten((100 + long) as f32), 0.0);
        }
    }
}
