//! What the consonants of a breath do to a voice that sings its vowels through.
//!
//! The vowels run on underneath, and each consonant bends the mouth towards its own place, takes
//! its dB away, and lets go (Öhman, "Numerical model of coarticulation", JASA 41(2), 1967), as in
//! the synthesiser's `phone.rs`. It bends a mouth of few numbers ([`Pose`]). What that changes in
//! this mouth's sound, by frequency, is laid on the voice itself as a [`Filter`].

use alloc::vec::Vec;

use crate::chance::Chance;
use crate::curves::{exp, sin_cos, smooth};
use crate::filter::Filter;
use crate::poser::Pose;
use crate::sound::DB;
use crate::tract::{Bent, Grid, power};
use crate::voice::held;

/// Resonances a consonant moves.
const MOVED: usize = 5;
/// dB under which a mouth that is nearly shut lets no resonance but the first fall while the
/// consonant only comes: its mouth is as clear as this.
const CLEAR: [f32; MOVED] = [0.0, -8.0, -14.0, -20.0, -18.0];
/// The share of a beat's dB that the voice's top loses, over the consonant's own resonances: trained singers' beats
/// are 9 dB deep from 6 to 12 kHz, and 11 to 15 below.
const TOP: f32 = 0.55;
/// The most a consonant may lift a frequency, 15 dB: over a trough of the simple mouth the voice
/// need have none.
const MOST: f32 = 5.623_413;
/// dB from which on a loss is a closure or a hiss: no hum, l, r, or glide.
const SHUT: f32 = 25.0;
/// dB of the first resonance's loss from which on there is no voice under a consonant.
pub const VOICELESS: f32 = 30.0;

/// How a consonant is made, by the mouth of the singer the signs' table was written for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Consonant {
    /// Of each of the lower resonances its place in Hz, the share of the vowel's own place it
    /// keeps, and the dB it loses.
    pub mouth: [[f32; 3]; MOVED],
    /// Seconds the mouth takes to its place, and from it.
    pub into: f32,
    /// See `into`.
    pub out: f32,
    /// Seconds the losses of one that hums take to come and to go.
    pub shut: f32,
    /// The nose's resonance: Hz, dB against the vowel's first, and Hz of width.
    pub nose: Option<[f32; 3]>,
    /// What the shut mouth behind it swallows: Hz, and Hz of width. Only with a nose.
    pub dip: [f32; 2],
    /// Its breath, as an h has it: dB, and the share of the voice that it takes the place of.
    pub breath: Option<[f32; 2]>,
    /// Its hiss: a band's place in Hz, the share it leans on the vowel's second resonance, dB against
    /// the vowel beside it, power against power, and Hz of width; with no width there is none.
    pub noise: [f32; 4],
    /// Seconds of a stop's burst, as it lets go; 0 for a hiss, which swells and holds. After a breath's
    /// last vowel it is 6 dB softer, in every language.
    pub burst: f32,
    /// Seconds a hiss takes to end, 0.025 where it does not say. After a breath's last vowel it is
    /// always 0.1.
    pub ends: Option<f32>,
    /// Of a hiss that grows by less than a dB with a dB of its vowel: how much, and the vowels'
    /// middle loudness, in dB of the mean of its samples' squares.
    pub follows: Option<[f32; 2]>,
    /// The tongue's beats: so many a second, their depth in dB, how uneven they are, and the share
    /// of each that is shut.
    pub beats: Option<[f32; 4]>,
}

/// A consonant in its place in a breath.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    /// How it is made.
    pub made: Consonant,
    /// When it begins, in seconds of the breath.
    pub at: f32,
    /// When it ends.
    pub to: f32,
    /// How many times as long as the table has it.
    pub pace: f32,
    /// Where it stands after the breath's last vowel: the share of its length in which its voice is
    /// gone, if it shuts the mouth or hisses. 0.4 in German, where a last d is a t; 1 where the voice
    /// lasts to its end.
    pub last: Option<f32>,
    /// dB of the open voice that a quick closure leaves.
    pub leak: Option<f32>,
}

impl Consonant {
    /// Whether it shuts the voice off or hisses.
    #[must_use]
    pub fn shuts(&self) -> bool {
        self.mouth[2][2] >= SHUT || self.breath.is_some()
    }

    /// Whether there is a voice under it: its first resonance is let through, as a z's and a b's is.
    pub fn voiced(&self) -> bool {
        self.mouth[0][2] < VOICELESS
    }

    /// Whether it hisses all through, as a burst does not.
    pub(crate) fn hisses(&self) -> bool {
        self.noise[3] > 0.0 && self.burst <= 0.0
    }
}

/// Seconds the loss of one that shuts takes to come, and to go.
const LOSS: [f32; 2] = [0.055, 0.025];
/// The share of its coming that is over as such a consonant begins.
const BEGUN: f32 = 0.27;

impl Held {
    /// Whether another begins where this one ends.
    pub(crate) fn meets(&self, next: &Self) -> bool {
        (next.at - self.to).abs() < 1e-3
    }

    /// When its loss lets go: as it ends, or, between two that shut and have no voice, once the other's has
    /// come: the folds do not close between them.
    fn until(&self, next: Option<&Self>) -> f32 {
        let mute = |held: &Self| held.made.shuts() && !held.made.voiced();
        let next = next.filter(|next| self.meets(next) && mute(self) && mute(next));
        next.map_or(self.to, |next| {
            let comes = (1.0 - BEGUN) * LOSS[0] * next.pace.clamp(1e-3, 1.0);
            self.to + comes.min(0.5 * (next.to - next.at)).max(0.0)
        })
    }

    /// How near the mouth is to its place. It begins to come no earlier than `after`, and does not
    /// let go where it `stays`.
    fn near(&self, t: f32, after: f32, stays: bool) -> f32 {
        let t = if stays { t.min(self.to) } else { t };
        let into = (self.made.into * self.pace).min(self.at - after);
        let away = if t < self.at {
            (self.at - t) / into.max(1e-4)
        } else if t > self.to {
            (t - self.to) / (self.made.out * self.pace).max(1e-4)
        } else {
            0.0
        };
        smooth(1.0 - away)
    }

    /// How much of its loss there is. As sung, the voice is 3 dB down 25 ms before the lips or the
    /// tongue have closed, some 15 as the consonant begins, and gone 30 ms in; it comes back
    /// quicker. It lets go at `until`, or not at all where it `stays`.
    fn gone(&self, t: f32, until: f32, stays: bool) -> f32 {
        let [close, open] = if self.made.shuts() {
            LOSS
        } else {
            let both = (2.0 * self.made.shut).max(0.03);
            [both, both]
        };
        let pace = self.pace.clamp(1e-3, 1.0);
        let came = smooth((t - self.at) / (close * pace) + BEGUN);
        if stays {
            return came;
        }
        came.min(smooth((until - t) / (open * pace) + 0.4))
    }

    /// How many beats of the tongue there are.
    fn beats(&self) -> usize {
        let count = |[rate, ..]: [f32; 4]| ((rate * (self.to - self.at)) as usize).clamp(1, 256);
        self.made.beats.map_or(0, count)
    }

    /// dB lost to the tongue's beats, `each` so many times as deep. A long consonant's are no deeper, only
    /// more; a quick one's no shallower.
    fn beaten(&self, t: f32, each: &[f32]) -> f32 {
        let long = self.to - self.at;
        let Some([rate, depth, _, shut]) = self.made.beats else {
            return 0.0;
        };
        if t < self.at || t >= self.to {
            return 0.0;
        }
        let at = (t - self.at - 0.5 * long) * rate.max(1.0 / long) + 0.5 * each.len() as f32;
        let beat = (at.max(0.0) as usize).min(each.len() - 1);
        let up = held((at - beat as f32 - 0.5) / shut + 0.5, 0.0, 1.0);
        let (sin, _) = sin_cos(0.5 * up);
        depth * each[beat] * sin * sin
    }
}

/// The consonants of a breath, and its end.
#[derive(Clone, Debug)]
pub struct Bends {
    held: Vec<(Held, Vec<f32>)>,
    /// When the folds begin to part, for good.
    parted: f32,
    size: f32,
    /// The frequencies of a filter.
    grid: Grid<{ Filter::GAINS }>,
}

impl Bends {
    /// The consonants of a breath, in order, which ends at `end`, in a throat `size` times as short
    /// as the table's; `seed` for the unevenness of a rolled r. It allocates, and what follows does not.
    #[must_use]
    pub fn new(held: &[Held], end: f32, size: f32, seed: u64) -> Self {
        let mut chance = Chance(seed);
        let mut beats = |held: &Held| {
            let uneven = held.made.beats.map_or(0.0, |[_, _, uneven, _]| uneven);
            let mut one = |uneven: f32| 1.0 + uneven * (2.0 * chance.even() - 1.0);
            // One r differs from the next more than its own beats do.
            let all = one(uneven);
            let beats = (0..held.beats()).map(|_| all * one(0.5 * uneven));
            (*held, beats.collect())
        };
        let shut = held
            .iter()
            .find(|held| held.last.is_some() && held.made.shuts());
        Self {
            parted: shut.map_or(end, |held| held.at),
            held: held.iter().map(&mut beats).collect(),
            size,
            grid: Grid::filter(),
        }
    }

    /// What they do at `t`, in seconds of the breath, to a voice whose mouth would stand in `pose` at
    /// that time: a factor for each frequency of a [`Filter`]. `None` where they do nothing.
    ///
    /// `t` is the filter's middle, which lies [`Filter::MIDDLE`] samples before the end of its step.
    /// Poses come once in four steps: go straight from one to the next.
    #[must_use]
    pub fn gains(&self, t: f32, pose: &Pose) -> Option<[f32; Filter::GAINS]> {
        let bent = self.bent(t, pose);
        // The folds open more and close less sharply before they part (Klatt and Klatt 1990).
        let soft = smooth((t - self.parted) / 0.09 + 0.9);
        let still = bent.pose == *pose && bent.open == 0.0 && bent.voice == 1.0;
        if still && bent.clear == 0.0 && soft == 0.0 {
            return None;
        }
        let plain = Bent {
            pose: *pose,
            first: pose.peaks[0].hertz,
            clear: 0.0,
            open: 0.0,
            ..bent
        };
        let (mut above, mut under) = ([0.0; Filter::GAINS], [0.0; Filter::GAINS]);
        power(&bent, pose.tilt + 12.0 * soft, &self.grid, &mut above);
        power(&plain, pose.tilt, &self.grid, &mut under);
        let leak = self.held.iter().filter_map(|(held, _)| {
            let near = |x: f32| (x / 0.02 + 1.0).clamp(0.0, 1.0);
            Some(
                near(t - held.at)
                    * near(held.to - t)
                    * exp(self::held(held.leak?, -200.0, 0.0) * DB),
            )
        });
        let leak = leak.fold(0.0, f32::max);
        for (gain, under) in above.iter_mut().zip(&under) {
            let lifted = held(libm::sqrtf(*gain / under.max(1e-18)), 0.0, MOST);
            *gain = (lifted * bent.voice).max(leak);
        }
        Some(above)
    }

    /// The strength of an h's breath at `t`.
    pub(crate) fn breathed(&self, t: f32) -> f32 {
        let one = |held: &Held| {
            let [db, share] = held.made.breath?;
            Some(
                held.gone(t, held.to, false)
                    * self::held(share, 0.0, 1.0)
                    * exp(self::held(db, -200.0, 40.0) * DB),
            )
        };
        self.held.iter().filter_map(|(held, _)| one(held)).sum()
    }

    /// A [`Filter`] for the breath in the mouth as it stands: `h` strong in a consonant, and
    /// `out` strong as it leaves at the end, when nothing holds it back but the lips or the tongue
    /// of a last nasal, whose air goes through the nose.
    pub(crate) fn air(&self, t: f32, pose: &Pose, h: f32, out: f32) -> [f32; Filter::GAINS] {
        let mut bent = self.bent(t, pose);
        let (mut all, mut free) = ([0.0; Filter::GAINS], [0.0; Filter::GAINS]);
        // Nearly always one of them is silent.
        if h > 0.0 {
            power(&bent, 0.0, &self.grid, &mut all);
        }
        let last = self.held.last().map(|(held, _)| held);
        if last.is_none_or(|held| held.last.is_none() || held.made.nose.is_none()) {
            for (bent, peak) in bent.pose.peaks.iter_mut().zip(&pose.peaks) {
                bent.level = peak.level;
            }
        }
        if out > 0.0 {
            power(&bent, 0.0, &self.grid, &mut free);
        }
        for (all, free) in all.iter_mut().zip(&free) {
            *all = h * h * *all + out * out * free;
        }
        self.grid.rest(pose, &mut all);
        all.map(|power| self::held(libm::sqrtf(power), 0.0, 1e3))
    }

    fn bent(&self, t: f32, pose: &Pose) -> Bent {
        let vowel = &pose.peaks;
        let mut bent = Bent::from(*pose);
        let (mut lost, mut beaten, mut after) = ([0.0; MOVED], 0.0, -10.0);
        for (k, (held, beats)) in self.held.iter().enumerate() {
            // The voice takes 0.1 s to fade after the breath's last sound. Of one that hums the mouth
            // stays as it is until then, or "Bangen" ends in an ə.
            let stays = k + 1 == self.held.len() && held.last.is_some() && !held.made.shuts();
            let until = held.until(self.held.get(k + 1).map(|(next, _)| next));
            let (come, gone) = (held.near(t, after, stays), held.gone(t, until, stays));
            after = held.at;
            bent.clear = bent.clear.max(come);
            for (k, [place, lean, loss]) in held.made.mouth.iter().enumerate() {
                let place = place * self.size;
                let to = place + lean * (vowel[k].hertz - place);
                let hertz = &mut bent.pose.peaks[k].hertz;
                *hertz += come * (to - *hertz);
                lost[k] += gone * (loss - lost[k]);
            }
            let nose = held.made.nose;
            bent.open += gone * (f32::from(u8::from(nose.is_some())) - bent.open);
            if let Some([hertz, db, width]) = nose.filter(|_| gone > 0.0) {
                bent.nose = [hertz * self.size, db, width];
                bent.dip = [held.made.dip[0] * self.size, held.made.dip[1]];
            }
            beaten += held.beaten(t, beats);
            if let Some(share) = held.last.filter(|_| held.made.shuts()) {
                // The folds have parted.
                let long = (share * (held.to - held.at)).max(1e-4);
                bent.voice *= 1.0 - smooth((t - held.at) / long);
            }
            let share = held.made.breath.map_or(0.0, |[_, share]| share);
            bent.voice *= 1.0 - gone * self::held(share, 0.0, 1.0);
        }
        let peaks = &mut bent.pose.peaks;
        // The first resonance does not fall under the pitch, unless the vowel's does.
        peaks[0].hertz = peaks[0].hertz.max(pose.hertz.min(vowel[0].hertz));
        for k in 0..MOVED {
            let clear = bent.clear * (CLEAR[k] - peaks[k].level).max(0.0);
            peaks[k].level += clear - lost[k] - beaten;
        }
        peaks[MOVED].level -= lost[MOVED - 1] + TOP * beaten;
        bent
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::poser::Peak;
    use crate::test_support::hash;

    const MOUTH: Consonant = Consonant {
        mouth: [[0.0; 3]; MOVED],
        into: 0.045,
        out: 0.045,
        shut: 0.012,
        nose: None,
        dip: [0.0; 2],
        breath: None,
        noise: [0.0; 4],
        burst: 0.0,
        ends: None,
        follows: None,
        beats: None,
    };
    const N: Consonant = Consonant {
        mouth: [
            [280.0, 0.0, 8.8],
            [2088.0, 0.42, 13.0],
            [3081.0, 0.5, 22.0],
            [4000.0, 0.8, 40.4],
            [5000.0, 1.0, 33.3],
        ],
        nose: Some([270.0, -1.0, 100.0]),
        dip: [1800.0, 500.0],
        ..MOUTH
    };
    const L: Consonant = Consonant {
        mouth: [
            [360.0, 0.0, -2.4],
            [1500.0, 0.2, 11.0],
            [3360.0, 0.3, 8.0],
            [4000.0, 0.8, 3.1],
            [5000.0, 1.0, 33.5],
        ],
        shut: 0.015,
        ..MOUTH
    };
    const R: Consonant = Consonant {
        mouth: [
            [450.0, 0.2, 4.0],
            [1450.0, 0.3, 5.0],
            [2500.0, 0.4, 6.0],
            [4000.0, 0.8, 8.0],
            [5000.0, 1.0, 8.0],
        ],
        into: 0.04,
        out: 0.04,
        shut: 0.02,
        beats: Some([27.0, 11.0, 0.0, 0.75]),
        ..MOUTH
    };
    const H: Consonant = Consonant {
        mouth: [
            [500.0, 1.0, 0.0],
            [1500.0, 1.0, 0.0],
            [2500.0, 1.0, 0.0],
            [4000.0, 1.0, 0.0],
            [5000.0, 1.0, 0.0],
        ],
        into: 0.017,
        out: 0.021,
        shut: 0.02,
        breath: Some([-0.183, 0.772]),
        ..MOUTH
    };
    const T: Consonant = Consonant {
        mouth: [
            [310.0, 0.0, 70.0],
            [2088.0, 0.42, 70.0],
            [2990.0, 0.5, 70.0],
            [4000.0, 0.8, 70.0],
            [5000.0, 1.0, 70.0],
        ],
        into: 0.04,
        out: 0.04,
        ..MOUTH
    };

    fn on(made: Consonant, at: f32, to: f32, pace: f32) -> Held {
        Held {
            made,
            at,
            to,
            pace,
            last: None,
            leak: None,
        }
    }

    /// h, n into l, r, a quick t, and a last t.
    fn breath() -> Bends {
        let quick = Held {
            leak: Some(-36.0),
            ..on(T, 0.78, 0.83, 0.8)
        };
        let last = Held {
            last: Some(0.4),
            ..on(T, 0.95, 1.02, 1.1)
        };
        let held = [
            on(H, 0.05, 0.13, 1.0),
            on(N, 0.25, 0.36, 0.9),
            on(L, 0.36, 0.45, 1.2),
            on(R, 0.55, 0.665, 1.0),
            quick,
            last,
        ];
        Bends::new(&held, 1.02, 1.08, 1)
    }

    fn pose() -> Pose {
        let peak = |hertz, width, level| Peak {
            hertz,
            width,
            level,
        };
        Pose {
            hertz: 440.0,
            tilt: 6.0,
            lowpass: 9000.0,
            highpass: 40.0,
            peaks: [
                peak(700.0, 150.0, 0.0),
                peak(1250.0, 200.0, -6.0),
                peak(2900.0, 300.0, -15.0),
                peak(3900.0, 300.0, -18.0),
                peak(5000.0, 400.0, -25.0),
                peak(8000.0, 5000.0, -35.0),
            ],
            ..Pose::default()
        }
    }

    /// The time of a filter's step.
    fn time(step: usize) -> f32 {
        (step * Filter::STEP) as f32 / crate::RATE as f32
    }

    /// At six frequencies, in steps of a filter.
    fn agrees(breath: &Bends, pose: &Pose, sure: &[(usize, [f32; 6])]) {
        for (step, sure) in sure {
            let gains = breath.gains(time(*step), pose).unwrap();
            for (bin, sure) in [5, 15, 34, 58, 120, 150].into_iter().zip(sure) {
                let off = (gains[bin] / sure - 1.0).abs();
                assert!(off < 1e-3, "step {step}, {bin}: {} for {sure}", gains[bin]);
            }
        }
    }

    #[test]
    fn a_consonant_does_what_it_did_in_the_original() {
        // By that one's own code, at six frequencies: in each consonant, and as one comes, goes, or
        // goes over into the next. The r's (step 488) is this code's: its beats reach the top now.
        let sure = [
            (
                192,
                [1.91833, 0.246222, 0.871614, 2.10165, 1.34352, 2.36208],
            ),
            (
                368,
                [1.94788, 0.423003, 0.413624, 2.09464, 1.30707, 2.27828],
            ),
            (
                621,
                [1.21046, 0.139345, 0.611096, 1.46773, 0.943964, 1.6698],
            ),
            (
                72,
                [0.227055, 0.229397, 0.256218, 0.578634, 0.357812, 0.617849],
            ),
            (
                200,
                [1.87462, 0.159933, 0.598717, 1.39951, 0.901429, 1.60685],
            ),
            (
                300,
                [2.34054, 0.160677, 0.134363, 0.158405, 0.161542, 0.339889],
            ),
            (
                328,
                [2.44162, 0.137199, 0.104906, 0.14327, 0.135231, 0.287574],
            ),
            (
                488,
                [0.282426, 0.0869113, 0.105179, 0.289694, 0.185647, 0.327931],
            ),
            (645, [0.0158489; 6]),
            (
                780,
                [
                    0.000251205,
                    1.36934e-5,
                    4.67154e-5,
                    0.000113195,
                    6.93927e-5,
                    0.000122216,
                ],
            ),
        ];
        let (breath, pose) = (breath(), pose());
        agrees(&breath, &pose, &sure);
    }

    #[test]
    fn where_no_consonant_is_near_nothing_happens_and_after_the_end_no_voice_is_left() {
        let (breath, pose) = (breath(), pose());
        for t in [-0.5, 0.0, 0.19, 0.72] {
            assert!(breath.gains(t, &pose).is_none(), "{t}");
        }
        for t in [1.02, 1.5] {
            assert!(breath.gains(t, &pose).unwrap().iter().all(|g| *g < 1e-3));
        }
        // With no last consonant the folds part at the end: darker, no softer deep down.
        let gains = Bends::new(&[], 1.0, 1.0, 1).gains(1.05, &pose).unwrap();
        assert!(gains[2] > 0.9 && gains[100] < 0.4);
    }

    #[test]
    fn a_last_hum_keeps_the_mouth_shut_while_the_voice_fades() {
        let last = Held {
            last: Some(0.4),
            ..on(N, 0.5, 0.62, 1.0)
        };
        // By the original's own code: in it, and 20 and 60 ms after its end.
        let shut = [
            1.56292, 0.0201927, 0.023683, 0.0124381, 0.0148869, 0.0313256,
        ];
        let sure = [
            (
                441,
                [
                    2.27989, 0.0557541, 0.0886153, 0.0502825, 0.0623336, 0.131677,
                ],
            ),
            (513, shut),
            (545, shut),
        ];
        agrees(&Bends::new(&[last], 0.62, 1.08, 1), &pose(), &sure);
        // One that another follows lets go.
        let then = Held {
            at: 0.7,
            to: 0.8,
            ..last
        };
        let bends = Bends::new(&[last, then], 0.8, 1.08, 1);
        assert!(bends.gains(0.68, &pose()).unwrap()[15] > 0.05);
    }

    #[test]
    fn the_air_leaves_by_the_nose_after_a_last_n_and_freely_after_a_last_t() {
        // 20 ms after the end, by the original's own code.
        let n = [
            0.797202, 0.0496953, 0.0613892, 0.0155545, 0.00489961, 0.00324142,
        ];
        let t = [0.577051, 0.365138, 0.626077, 0.273762, 0.0672491, 0.0324411];
        let dip = |hertz| crate::poser::Dip {
            hertz,
            gain: -1.0,
            q: 2.0,
        };
        let pose = Pose {
            dips: [dip(1800.0), dip(4500.0), dip(7000.0)],
            ..pose()
        };
        for (made, to, step, sure) in [(N, 0.62, 513, n), (T, 0.6, 497, t)] {
            let last = Held {
                last: Some(0.4),
                ..on(made, 0.5, to, 1.0)
            };
            let air = Bends::new(&[last], to, 1.08, 1).air(time(step), &pose, 0.0, 1.0);
            for (bin, sure) in [5, 15, 34, 58, 120, 150].into_iter().zip(sure) {
                assert!(
                    (air[bin] / sure - 1.0).abs() < 1e-3,
                    "{bin}: {} for {sure}",
                    air[bin]
                );
            }
        }
    }

    #[test]
    fn a_last_z_keeps_its_voice_as_long_as_it_is_told() {
        let mut z = N;
        (z.nose, z.mouth[2][2]) = (None, 34.0);
        let voice = |last| {
            let held = Held {
                last,
                ..on(z, 0.5, 0.75, 1.0)
            };
            Bends::new(&[held], 0.75, 1.0, 1).bent(0.625, &pose()).voice
        };
        assert_eq!(
            [voice(None), voice(Some(1.0)), voice(Some(0.4))],
            [1.0, 0.5, 0.0]
        );
    }

    #[test]
    fn it_begins_to_come_no_earlier_than_the_last_one_began() {
        // The second takes 0.054 s to come, and has 0.02.
        let bends = |held: &[Held]| Bends::new(held, 9.0, 1.0, 1);
        let (first, second) = (on(H, 0.98, 0.99, 1.0), on(L, 1.0, 1.1, 1.2));
        let clear = |held: &[Held], t| bends(held).bent(t, &pose()).pose.peaks[1].hertz;
        assert!(clear(&[second], 0.975) > 1260.0);
        assert_eq!(clear(&[first, second], 0.975), 1250.0);
    }

    #[test]
    fn between_two_that_shut_there_is_no_voice() {
        let most = |second: Held| {
            let bends = Bends::new(&[on(T, 0.5, 0.6, 1.0), second], 9.0, 1.0, 1);
            let gains = (440..560).filter_map(|step| {
                let t = time(step);
                let shut = t > 0.55 && t < second.to - 0.03;
                shut.then(|| bends.gains(t, &pose()).unwrap()[15])
            });
            gains.fold(0.0, f32::max)
        };
        // An l lets it back, and so does a t that waits, or a d.
        let mut d = T;
        d.mouth[0][2] = 10.0;
        assert!(most(on(d, 0.6, 0.7, 1.0)) > 0.01);
        assert!(most(on(T, 0.6, 0.7, 1.0)) < 0.01);
        let [l, late] = [most(on(L, 0.6, 0.7, 1.0)), most(on(T, 0.65, 0.75, 1.0))];
        assert!(l > 0.03 && late > 0.1, "{l} {late}");
    }

    #[test]
    fn whatever_the_numbers_a_gain_is_one() {
        let good = on(R, 0.2, 0.3, 1.0);
        let wrong = [f32::NAN, f32::INFINITY, -f32::INFINITY, 0.0, -1.0, 1e30];
        for x in wrong {
            let made = Consonant {
                mouth: [[x; 3]; MOVED],
                into: x,
                out: x,
                shut: x,
                nose: Some([x; 3]),
                dip: [x; 2],
                breath: Some([x; 2]),
                noise: [x; 4],
                burst: x,
                ends: Some(x),
                follows: Some([x; 2]),
                beats: Some([x; 4]),
            };
            let given = [
                Held { made, ..good },
                Held { at: x, ..good },
                Held { to: x, ..good },
                Held { pace: x, ..good },
                Held {
                    leak: Some(x),
                    ..good
                },
                Held {
                    last: Some(x),
                    ..good
                },
                Held {
                    made: T,
                    last: Some(x),
                    ..good
                },
            ];
            for held in given {
                for (end, size) in [(0.4, 1.0), (x, 1.0), (0.4, x)] {
                    let bends = Bends::new(&[held], end, size, 1);
                    for t in [0.1, 0.21, 0.25, 0.3, 0.45] {
                        let gains = bends.gains(t, &pose()).unwrap_or([1.0; Filter::GAINS]);
                        assert!(gains.iter().all(|g| (0.0..=MOST).contains(g)), "{held:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_same_bits_everywhere() {
        let uneven = Consonant {
            beats: Some([27.0, 11.0, 0.2, 0.75]),
            ..R
        };
        let mut breath = breath();
        breath.held[3] = Bends::new(&[on(uneven, 0.55, 0.665, 1.0)], 1.0, 1.0, 1).held[0].clone();
        let all = (0..830).step_by(10);
        let all = all.filter_map(|step| breath.gains(time(step), &pose()));
        let hash = hash(&all.flatten().collect::<Vec<f32>>());
        assert_eq!(hash, 0x7fe4_1db3_b959_c4eb, "{hash:#x}");
    }
}
