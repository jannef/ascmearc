//! The r of the tongue's tip. The lessons' speakers say theirs at the back, so the mouth's network has none to
//! give: its place and its beats are numbers, until sung lessons teach it.

use core::array::from_fn;

use crate::chance::Chance;
use crate::curves::{exp, sin_cos, smooth};
use crate::poser::Pose;
use crate::speech::{BANDS, FRAMES};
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
/// The tongue's beats, of an r and of a rolled one: so many a second, their dB, and the share of each that is shut.
const BEATS: [[f32; 3]; 2] = [[25.0, 11.0, 0.9], [27.0, 11.0, 0.9]];
/// The shares by which one r differs from the next, and its beats from each other: no beat is over 19.5 dB, trained
/// singers' deepest tenth.
const UNEVEN: [f32; 2] = [0.45, 0.225];
/// The share of a beat's dB that the voice's top loses: trained singers' beats are 9 dB deep from 6 to 12 kHz, and
/// 11 to 15 below.
const TOP: f32 = 0.55;
/// The most of them.
const MOST: usize = 16;

/// An r in its place in a breath, in frames of the mouth's network.
#[derive(Clone, Debug)]
pub(crate) struct Roll {
    from: f32,
    to: f32,
    rolled: bool,
    /// How deep each beat is beside the mean.
    beats: [f32; MOST],
}

impl Roll {
    pub(crate) fn new([from, to]: [i32; 2], rolled: bool, chance: &mut Chance) -> Self {
        let mut one = |uneven: f32| 1.0 + uneven * (2.0 * chance.even() - 1.0);
        let all = one(UNEVEN[0]);
        Self {
            from: from as f32,
            to: to as f32,
            rolled,
            beats: from_fn(|_| all * one(UNEVEN[1])),
        }
    }

    /// Whether the tongue is at its place at a frame, or on its way.
    pub(crate) fn is_near(&self, frame: f32) -> bool {
        frame > self.from - COMES && frame < self.to + COMES
    }

    /// What it does to a voice whose mouth would stand in `pose`, as strengths by band.
    pub(crate) fn bent(&self, frame: f32, pose: &Pose, bands: &Bands) -> [f32; BANDS] {
        let away = (self.from - frame).max(frame - self.to).max(0.0);
        let near = smooth(1.0 - away / COMES);
        let beaten = self.beaten(frame);
        let mut bent = *pose;
        for (peak, [place, keeps, loss, clear]) in bent.peaks.iter_mut().zip(MOUTH) {
            peak.hertz += near * (1.0 - keeps) * (place - peak.hertz);
            peak.level += near * ((clear - peak.level).max(0.0) - loss) - beaten;
        }
        for peak in &mut bent.peaks[MOUTH.len()..] {
            peak.level -= TOP * beaten;
        }
        // The first resonance does not fall under the pitch, unless the vowel's does.
        let least = pose.hertz.min(pose.peaks[0].hertz);
        bent.peaks[0].hertz = bent.peaks[0].hertz.max(least);
        let (bent, plain) = (bands.of(&bent), bands.of(pose));
        from_fn(|band| exp(held(bent[band] - plain[band], -9.0, 1.7)))
    }

    /// dB that the tongue's beats take.
    fn beaten(&self, frame: f32) -> f32 {
        let [rate, deep, shut] = BEATS[usize::from(self.rolled)];
        if frame < self.from || frame >= self.to {
            return 0.0;
        }
        let long = (self.to - self.from) / FRAMES;
        let count = ((rate * long) as usize).clamp(1, MOST);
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
        for (long, rolled, wanted) in [(3, false, 1), (22, false, 2), (23, true, 3)] {
            let roll = Roll::new([100, 100 + long], rolled, &mut Chance(1));
            let all: Vec<f32> = (900..1300).map(|k| roll.beaten(k as f32 / 10.0)).collect();
            let least = 0.25 * BEATS[usize::from(rolled)][1];
            let dips = all.windows(2).filter(|w| w[0] < least && w[1] >= least);
            assert_eq!(dips.count(), wanted, "{long}");
            assert_eq!(all[99], 0.0);
            assert_eq!(roll.beaten((100 + long) as f32), 0.0);
        }
    }
}
