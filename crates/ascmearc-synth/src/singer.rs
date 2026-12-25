//! A singer: what a [`Wave::Glottal`](crate::Wave) layer needs to be a voice (`singer`).
//!
//! - **The tract**: five resonances in parallel, after the layer's filters, at the frequencies,
//!   levels, and widths of a sung vowel (rows of data, `vowels.toml`), and one wide one for all above them. The first is a low-pass with its peak at the
//!   formant, so what lies under it (a bass's fundamental) passes as in a throat; the others are
//!   band-passes of alternating sign, so no two neighbours cancel between their peaks (Klatt,
//!   "Software for a cascade/parallel formant synthesizer", JASA 67(3), 1980). The levels are the
//!   sung sound's, so each is raised by the 6 dB an octave the glottal wave falls.
//! - **The mouth follows the note.** A singer whose note is higher than the vowel's first formant
//!   opens the mouth until the formant is there again (Sundberg, "Formant technique in a
//!   professional female singer", Acustica 32, 1975; Joliveau, Smith, and Wolfe, "Vocal tract
//!   resonances in singing: the soprano voice", JASA 116(4), 2004): the first formant is at least
//!   `tract.over` times the note, the second `tract.apart` times the first. A belted note keeps it over its second
//!   partial (`partial = 2`; Bourne and Garnier, "Physiological and acoustic characteristics of the
//!   female music theater voice", JASA 131(2), 2012). Set once, as the note starts: a mouth does
//!   not follow the vibrato, whose partials sweep through the resonances instead.
//! - **The unsteadiness** ([`Waver`]): the vibrato swells in, and its rate and depth wander; under
//!   it the pitch flutters by three slow sines (Klatt and Klatt, "Analysis, synthesis, and
//!   perception of voice quality variations", JASA 87(2), 1990). Closed formulas of the time,
//!   their phases drawn from the note's seed.
//!
//! - **The growl** ([`Rasp`]): the folds above the vocal folds beat with them at half their rate and
//!   never evenly, so every other cycle is weaker, and each has its own strength and length
//!   (Sakakibara, Fuks, Imagawa, and Tayama, "Growl voice in ethnic and pop styles", 2004).
//!
//! Who a singer is (their own tuning, their mouth's size) is the section's draw (`section.rs`), so
//! it is the same person on every note.

use crate::check::range::OVER as SECONDS;
use crate::check::{Fault, Problem, Range, in_range};
use crate::filter::{Coeffs, Svf, near_top};
use crate::noise::Rng;
use crate::osc::sine;
use crate::section::Vary;
use crate::sound::{
    FORMANTS, Formants, Glottis, Growl, Join, Layer, Life, Say, Singer, Sound, Tract, VowelRow,
    Wander, Wave,
};

/// The formants, and one peak above them all.
const PEAKS: usize = FORMANTS + 1;

/// The most vowels a singer moves through after the first.
pub(crate) const SAYS: usize = 6;
/// A glottis's open share, however the singer presses.
pub(crate) const OPEN: (f64, f64) = (0.05, 0.95);
/// Samples between two readings of a living singer's curves, drawn straight between.
const GRID: u32 = 32;

/// What a note's owner holds for it (the player's group, or the sound's voice), so a note that
/// needs neither carries neither: its plucks' lines and its singers.
pub(crate) struct Store<'a> {
    pub(crate) lines: &'a mut [f32],
    pub(crate) throats: &'a mut [Throat],
}

#[cfg(test)]
impl<'a> Store<'a> {
    /// Lines alone.
    pub(crate) fn of(lines: &'a mut [f32]) -> Store<'a> {
        Store {
            lines,
            throats: &mut [],
        }
    }
}

/// One cycle of the vocal folds: its strength, and what its pitch is times.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cycle {
    pub(crate) gain: f64,
    pub(crate) pace: f64,
}

/// What a living singer's curves have come to at a moment.
#[derive(Clone, Copy, Debug)]
struct Now {
    /// The gain, the share the glottis is open longer, and semitones.
    loud: f64,
    open: f64,
    pitch: f64,
}

impl Now {
    const STILL: Now = Now {
        loud: 1.0,
        open: 0.0,
        pitch: 0.0,
    };
}

/// One singer of one layer of one note: the tract, over one lane or two (`lanes.rs`), and all that
/// is unsteady.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Throat {
    /// The formants of the vowel, and of those it moves to: when, and one over how long.
    shapes: [Formants; SAYS + 1],
    says: [(f64, f64); SAYS],
    said: usize,
    size: f64,
    width: f64,
    ring: f64,
    top: f64,
    partial: f64,
    /// Each formant's coefficients and gain.
    peaks: [Option<(Coeffs, f64)>; PEAKS],
    svf: [[Svf; 2]; PEAKS],
    waver: Waver,
    life: Life,
    growl: Growl,
    tract: Tract,
    glottis: Glottis,
    join: Join,
    /// The join the singer is in: when it began, how long it takes, the semitones it began off and
    /// those it misses by; and the pitch written at the last sample.
    joined: (f64, f64),
    from: f64,
    miss: f64,
    written: f64,
    /// Whether anything of it changes while the note holds.
    alive: bool,
    /// The seed and the clock of the slow curves: the singer's, not the note's.
    who: u64,
    since: f64,
    /// Samples to the next reading; what the last came to, and each sample's step to the next.
    left: u32,
    now: Now,
    step: Now,
    /// The effort at the last reading, and the note's pitch then.
    effort: f64,
    pitch: f64,
    /// Seconds after which a held note's vibrato is whole.
    whole: f64,
    /// Which of the growl's cycles this is.
    turn: u32,
    cycle: Cycle,
    rng: Rng,
}

impl Throat {
    /// No singer: what a place that sings nothing holds.
    pub(crate) const SILENT: Throat = Throat {
        shapes: [[[0.0; 3]; FORMANTS]; SAYS + 1],
        says: [(0.0, 0.0); SAYS],
        said: 0,
        size: 1.0,
        width: 1.0,
        ring: 0.0,
        top: 0.0,
        partial: 1.0,
        peaks: [None; PEAKS],
        svf: [[Svf::REST; 2]; PEAKS],
        waver: Waver {
            per_swell: 0.0,
            tuning: 0.0,
            flutter: 0.0,
            phases: [0.0; 5],
            lost: 0.0,
            deep: 1.0,
            off: 0.0,
            wander: Wander::PLAIN,
        },
        life: Life::STILL,
        growl: Growl::NONE,
        tract: Tract::PLAIN,
        glottis: Glottis::PLAIN,
        join: Join::PLAIN,
        joined: (-1.0, 1.0),
        from: 0.0,
        miss: 0.0,
        written: 0.0,
        alive: false,
        who: 0,
        since: 0.0,
        left: 0,
        now: Now::STILL,
        step: Now::STILL,
        effort: 0.0,
        pitch: 0.0,
        whole: 0.0,
        turn: 0,
        cycle: Cycle {
            gain: 1.0,
            pace: 1.0,
        },
        rng: Rng::REST,
    };

    /// `singer` for one note, its phases drawn from the note's `rng`; `after` is its vibrato's.
    pub(crate) fn new(singer: &Singer, after: f64, rng: &mut Rng) -> Throat {
        let waver = Waver::new(singer, rng);
        let mut throat = Throat {
            size: singer.size,
            width: singer.width,
            ring: singer.ring,
            top: singer.top,
            partial: singer.partial,
            waver,
            life: singer.life,
            growl: singer.growl,
            tract: singer.tract,
            glottis: singer.glottis,
            join: singer.join,
            alive: singer.life.lives() || !singer.vowels.is_empty() || singer.join.over > 0.0,
            whole: after + singer.swell,
            // Far from the breath's stream, which starts at the same draw.
            rng: Rng::new(rng.clone().next(), 0),
            ..Throat::SILENT
        };
        // The check has held every vowel to its formants.
        throat.shapes[0] = singer.formants.unwrap_or(throat.shapes[0]);
        for (k, say) in singer.vowels.iter().take(SAYS).enumerate() {
            throat.shapes[k + 1] = say.formants.unwrap_or(throat.shapes[k]);
            throat.says[k] = (say.at, 1.0 / say.over);
            throat.said = k + 1;
        }
        throat
    }

    /// The throat is `vary`'s singer's, whose layer starts `at` seconds into the note.
    pub(crate) fn is(&mut self, singer: &Singer, vary: &Vary, at: f64) {
        self.size = singer.size * (1.0 + singer.mouth * vary.mouth);
        self.waver.tuning = singer.tuning * vary.pitch / 100.0;
        self.who = vary.who;
        self.since = vary.since + at;
    }

    /// The note begins, at `pitch` Hz.
    pub(crate) fn begin(&mut self, pitch: f64, rate: f64) {
        (self.pitch, self.written) = (pitch, pitch);
        self.left = 0;
        if self.alive {
            self.now = self.read(0.0, pitch, rate);
        } else {
            self.sing(
                &self.shapes[0].clone(),
                (self.size, self.size),
                0.0,
                pitch,
                rate,
            );
        }
    }

    /// The next sample, `time` seconds in, of a note written at `pitch` Hz now.
    #[inline(always)]
    pub(crate) fn live(&mut self, time: f64, rate: f64, pitch: f64) {
        if self.alive {
            self.living(time, rate, pitch);
        }
    }

    #[inline(never)]
    fn living(&mut self, time: f64, rate: f64, pitch: f64) {
        let off = self.joining(time, rate, pitch);
        let pitch = if off == 0.0 {
            pitch
        } else {
            pitch * libm::exp2(off / 12.0)
        };
        if self.left == 0 {
            self.left = GRID;
            let to = self.read(time + f64::from(GRID) / rate, pitch, rate);
            let share = 1.0 / f64::from(GRID);
            self.step = Now {
                loud: (to.loud - self.now.loud) * share,
                open: (to.open - self.now.open) * share,
                pitch: (to.pitch - self.now.pitch) * share,
            };
        }
        self.left -= 1;
        self.now.loud += self.step.loud;
        self.now.open += self.step.open;
        self.now.pitch += self.step.pitch;
        self.waver.off = self.now.pitch + off;
    }

    /// Semitones the voice is off a note it is joining to: the written pitch steps, and the voice
    /// slides there from where it was, a little over or under at first. Drawn once a join.
    fn joining(&mut self, time: f64, rate: f64, pitch: f64) -> f64 {
        /// Semitones a second faster than any slide a score writes: a step, over whole controls.
        const STEP: f64 = 240.0;
        if self.join.over == 0.0 {
            return 0.0;
        }
        let off = |throat: &Throat| {
            let (from, over) = throat.joined;
            let into = time - from;
            throat.from * (1.0 - smooth(into / over))
                + throat.miss * hump((into / (over + throat.join.settle)).clamp(0.0, 1.0))
        };
        if pitch != self.written {
            let step = 12.0 * libm::log2(pitch / self.written);
            self.written = pitch;
            if step.abs() * rate > STEP {
                let was = off(self) - step;
                if time - self.joined.0 > 0.01 || self.joined.0 < 0.0 {
                    let share = 1.0 + self.join.vary * self.rng.unit();
                    self.joined.1 = self.join.over * share;
                    self.miss = self.join.miss * self.rng.unit() / 100.0;
                }
                self.joined.0 = time;
                self.from = was;
            }
        }
        off(self)
    }

    /// The curves at `time`, and the mouth set for them.
    fn read(&mut self, time: f64, pitch: f64, rate: f64) -> Now {
        let life = self.life;
        let clock = self.since + time;
        let who = self.who;
        let curve = |k| slow(&life, who, k, clock);
        let effort = curve(0);
        // Each goes with the effort, and a little by itself.
        let part = |k| effort + life.own * (curve(k) - effort);
        self.effort = effort;
        // A slide costs the vibrato its depth: it swells anew once the pitch is held.
        let slid = 12.0 * libm::log2(pitch / self.pitch).abs();
        self.pitch = pitch;
        self.waver.lost = (self.waver.lost + life.slide * slid)
            .max(time - self.whole)
            .clamp(0.0, time.max(0.0));
        self.waver.deep = (1.0 + life.vibrato * part(4)).max(0.0);
        let mut shape = self.shapes[0];
        for (to, (at, per_over)) in self.shapes[1..].iter().zip(&self.says[..self.said]) {
            let share = smooth((time - at) * per_over);
            for (from, to) in shape.iter_mut().flatten().zip(to.iter().flatten()) {
                *from += (to - *from) * share;
            }
        }
        let wide = |k| self.size * (1.0 + life.mouth * curve(k));
        let (first, rest) = (wide(5), wide(6));
        let tilt = life.tilt * part(2);
        self.sing(&shape, (first, rest), tilt, pitch, rate);
        let beat = life.beat * clock + life.skip * curve(7);
        let beat = (beat - libm::floor(beat)) / life.pulse;
        let heart = if beat < 1.0 { hump(beat) } else { 0.0 };
        // A join is sung a little lighter than the notes it joins.
        let (from, over) = self.joined;
        let dip = self.join.dip * hump(((time - from) / over).clamp(0.0, 1.0));
        Now {
            loud: libm::pow(10.0, (life.level * part(1) - dip) / 20.0),
            open: -life.open * part(2),
            pitch: (life.pitch * part(3) + life.heart * heart) / 100.0,
        }
    }

    /// The mouth set to `shape` for a note of `pitch` Hz, the first formant times one size and the
    /// others times another, all over the first `tilt` dB up.
    fn sing(&mut self, shape: &Formants, size: (f64, f64), tilt: f64, pitch: f64, rate: f64) {
        let mut shape = *shape;
        for (k, peak) in shape.iter_mut().enumerate() {
            peak[0] *= if k == 0 { size.0 } else { size.1 };
            peak[2] *= self.width;
        }
        shape[0][0] = shape[0][0].max(self.tract.over * self.partial * pitch);
        shape[1][0] = shape[1][0].max(self.tract.apart * shape[0][0]);
        let first = shape[0][0];
        let upper = self.tract.upper * shape[FORMANTS - 1][0];
        let above = [upper, self.top, self.tract.spread * upper];
        let shape = shape.into_iter().chain([above]);
        for (k, (peak, [freq, db, width])) in self.peaks.iter_mut().zip(shape).enumerate() {
            let ring = if (2..FORMANTS).contains(&k) {
                self.ring
            } else {
                0.0
            };
            let tilt = if k == 0 { 0.0 } else { tilt };
            // The band's (and the low-pass's) peak is its Q.
            let gain = libm::pow(10.0, (db + ring + tilt) / 20.0) * (freq / first) * (width / freq);
            let sign = if k % 2 == 1 { -1.0 } else { 1.0 };
            *peak = Some((
                Coeffs::new(freq, freq / width, rate),
                sign * gain * near_top(freq, rate),
            ));
        }
    }

    /// Each lane through the tract in place (`Filter::lanes`).
    #[inline(always)]
    pub(crate) fn lanes<const N: usize>(&mut self, x: &mut [f64; N]) {
        let given = *x;
        *x = [0.0; N];
        for (k, (peak, states)) in self.peaks.iter().zip(&mut self.svf).enumerate() {
            let Some((coeffs, gain)) = peak else { continue };
            for ((out, x), svf) in x.iter_mut().zip(given).zip(states) {
                let peak = if k == 0 {
                    svf.tick(coeffs, x).0
                } else {
                    svf.band(coeffs, x)
                };
                *out += gain * peak;
            }
        }
    }

    pub(crate) fn quiet(&self) -> bool {
        self.svf.iter().flatten().all(Svf::quiet)
    }

    pub(crate) fn waver(&self) -> &Waver {
        &self.waver
    }

    /// The share of a cycle the glottis is open longer than the layer's duty.
    pub(crate) fn open(&self) -> f64 {
        self.now.open
    }

    /// The share of the pulse that is heard: the breath is beside it.
    pub(crate) fn tone(&self) -> f64 {
        self.glottis.tone
    }

    /// How round the glottal pulse is.
    pub(crate) fn round(&self) -> f64 {
        self.glottis.round
    }

    /// This cycle, as loud as the singer is now.
    #[inline(always)]
    pub(crate) fn cycle(&self) -> Cycle {
        Cycle {
            gain: self.cycle.gain * self.now.loud,
            pace: self.cycle.pace,
        }
    }

    /// The next cycle begins, `time` seconds in: drawn anew here, where the glottal pulse is zero,
    /// so nothing steps. A growl's cycles come in twos or threes, one of them strong: the folds
    /// above the vocal folds beat with them at that share of their rate, and evenly; only a little
    /// of each is chance, more as the note begins.
    #[inline(always)]
    pub(crate) fn next_cycle(&mut self, time: f64) {
        if self.alive || self.growl.beats() {
            self.unlike(time);
        }
    }

    #[inline(never)]
    fn unlike(&mut self, time: f64) {
        let (life, growl) = (&self.life, &self.growl);
        self.turn = (self.turn + 1) % u32::from(growl.every);
        // How weak this cycle is, and how long.
        let (weak, long) = match (self.turn, growl.every) {
            (0, _) => (0.0, 1.0),
            (1, 2) => (1.0, -1.0),
            (1, _) => (1.0, -growl.third),
            _ => (growl.third, growl.third - 1.0),
        };
        let rough = 1.0 + growl.rough * libm::exp(-time / growl.settle);
        let depth = (growl.depth * (1.0 + growl.sway * self.effort)).clamp(0.0, 1.0);
        let torn = life.shimmer + growl.torn * rough;
        let jitter = life.jitter + growl.jitter * rough;
        let gain = (1.0 - depth * weak) * (1.0 + torn * self.rng.unit());
        let pace = 1.0 - depth * growl.uneven * long + jitter * self.rng.unit();
        self.cycle = Cycle {
            gain: gain.max(0.0),
            pace: pace.max(0.25),
        };
    }
}

/// What a singer's breath is times at `phase` of a cycle open for `duty` of it: it comes in puffs.
/// As written the share `shut` of it goes on while the glottis is shut; by the share `puff` it swells and falls
/// with the opening instead, and none is left between.
#[inline(always)]
pub(crate) fn puff(throat: Option<&Throat>, phase: f64, duty: f64) -> f64 {
    let open = phase < duty;
    let (shut, puff) = throat.map_or((Glottis::PLAIN.shut, 0.0), |throat| {
        (throat.glottis.shut, throat.life.puff)
    });
    let plain = if open { 1.0 } else { shut };
    match puff {
        0.0 => plain,
        puff => {
            let flow = if open { 2.0 * hump(phase / duty) } else { 0.0 };
            plain + puff * (flow - plain)
        }
    }
}

/// `sin²` over half a turn, `x` from 0 to 1.
fn hump(x: f64) -> f64 {
    let s = sine(0.5 * x);
    s * s
}

/// From 0 to 1 with no corner, `x` held within them.
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The slow curve `k` of the singer `who` at `clock` seconds, mostly within -1 to 1: gradient noise
/// (Perlin, "An image synthesizer", SIGGRAPH 1985) in one dimension, summed in octaves, each at
/// `step` times the rate of the last and `fall` times as strong. A closed form of the time.
fn slow(life: &Life, who: u64, k: u64, clock: f64) -> f64 {
    /// Over a uniform gradient's noise, which seldom passes a quarter.
    const SCALE: f64 = 3.0;
    let (mut rate, mut share, mut sum) = (life.rate, 1.0, 0.0);
    for octave in 0..u64::from(life.octaves) {
        // No two octaves cross zero together: each starts elsewhere.
        let at = rate * clock + 0.37 * (octave + 1) as f64;
        let cell = libm::floor(at);
        let x = at - cell;
        let seed = who ^ (k * 16 + octave).wrapping_mul(0xD6E8_FEB8_6659_FD93);
        let slope = |cell: f64| Rng::new(seed, cell as i64 as usize).unit();
        let (from, to) = (slope(cell) * x, slope(cell + 1.0) * (x - 1.0));
        let blend = x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
        sum += share * (from + (to - from) * blend);
        rate *= life.step;
        share *= life.fall;
    }
    SCALE * sum
}

/// How a singer's pitch is unsteady: read by the layer's `Pitch`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Waver {
    /// `1 / swell`.
    per_swell: f64,
    /// Semitones: the singer's own tuning, and each of the flutter's sines.
    tuning: f64,
    flutter: f64,
    phases: [f64; 5],
    /// Seconds the swell is behind for the note's slides, and what its depth is times now.
    lost: f64,
    deep: f64,
    /// Semitones the living voice is off now.
    off: f64,
    wander: Wander,
}

impl Waver {
    fn new(singer: &Singer, rng: &mut Rng) -> Waver {
        Waver {
            per_swell: 1.0 / singer.swell,
            tuning: 0.0,
            flutter: singer.waver / 300.0,
            phases: core::array::from_fn(|_| rng.unit()),
            lost: 0.0,
            deep: 1.0,
            off: 0.0,
            wander: singer.wander,
        }
    }

    /// What the vibrato's turns are off by and its depth is times, `into` seconds after it began.
    pub(crate) fn vibrato(&self, into: f64) -> (f64, f64) {
        let (turns, hertz) = (self.wander.turns, self.wander.turns_rate);
        let off = turns * sine(hertz * into + self.phases[3]);
        let (share, hertz) = (self.wander.depth, self.wander.depth_rate);
        let swell = ((into - self.lost).max(0.0) * self.per_swell).min(1.0);
        let depth = 1.0 + share * sine(hertz * into + self.phases[4]);
        (
            off,
            self.deep * (depth * swell * swell * (3.0 - 2.0 * swell)),
        )
    }

    /// Semitones off the note, the vibrato apart.
    pub(crate) fn off(&self, time: f64) -> f64 {
        let wander = &self.wander;
        let sines = [wander.first, wander.second, wander.third]
            .into_iter()
            .zip(&self.phases);
        let flutter: f64 = sines.map(|(hertz, phase)| sine(hertz * time + phase)).sum();
        self.tuning + self.flutter * flutter + self.off
    }
}

/// What each number of a formant is called, and its range.
const FORMANT: [(&str, &str, Range); 3] = [
    ("singer.formants.freq", "freq", Range::new(100.0, 8000.0)),
    ("singer.formants.level", "level", Range::new(-80.0, 12.0)),
    ("singer.formants.width", "width", Range::new(10.0, 1000.0)),
];

impl Sound {
    /// Each of its singers' vowels, their formants from `rows` ([`Singer::give`]).
    pub fn give_vowels(&mut self, rows: &[VowelRow]) {
        for singer in self.layers.iter_mut().filter_map(|x| x.singer.as_mut()) {
            singer.give(rows);
        }
    }
}

/// Which number of a singer [`Singer::numbers`] gives.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Which {
    /// One the singer has once.
    One,
    /// A number of vowel `.0`'s (0 the first) formant `.1`: the `.2`.
    Formant(usize, usize, &'static str),
    /// When vowel `.0` begins, or how long it takes to come: the `.1`.
    Say(usize, &'static str),
}

impl Singer {
    /// Calls `each` with every number of the singer: its field, which of that field's it is, its
    /// value, and its range. What the loader checks, what is written into a bank, and what a search
    /// moves (`numbers.rs`).
    pub(crate) fn numbers(&mut self, each: &mut impl FnMut(&'static str, Which, &mut f64, Range)) {
        let share = Range::new(0.0, 1.0);
        let r = Range::new;
        let hertz = r(0.05, 20.0);
        let Singer {
            life,
            growl,
            tract,
            glottis,
            wander,
            join,
            ..
        } = self;
        for (name, value, range) in [
            ("singer.ring", &mut self.ring, r(-24.0, 24.0)),
            ("singer.top", &mut self.top, r(-80.0, 0.0)),
            ("singer.mouth", &mut self.mouth, r(0.0, 0.2)),
            ("singer.tuning", &mut self.tuning, r(0.0, 50.0)),
            ("singer.late", &mut self.late, r(0.0, 0.5)),
            ("singer.swell", &mut self.swell, SECONDS),
            ("singer.waver", &mut self.waver, r(0.0, 50.0)),
            ("singer.size", &mut self.size, r(0.7, 1.4)),
            ("singer.width", &mut self.width, r(0.5, 4.0)),
            ("singer.partial", &mut self.partial, r(1.0, 2.0)),
            ("singer.tract.over", &mut tract.over, r(0.5, 1.5)),
            ("singer.tract.apart", &mut tract.apart, r(1.05, 3.0)),
            ("singer.tract.upper", &mut tract.upper, r(1.05, 2.5)),
            ("singer.tract.spread", &mut tract.spread, r(0.05, 2.0)),
            ("singer.glottis.round", &mut glottis.round, r(-1.0, 2.0)),
            ("singer.glottis.tone", &mut glottis.tone, share),
            ("singer.glottis.shut", &mut glottis.shut, share),
            ("singer.join.over", &mut join.over, r(0.0, 0.5)),
            ("singer.join.vary", &mut join.vary, r(0.0, 0.9)),
            ("singer.join.miss", &mut join.miss, r(0.0, 100.0)),
            ("singer.join.settle", &mut join.settle, r(0.01, 0.5)),
            ("singer.join.dip", &mut join.dip, r(0.0, 12.0)),
            ("singer.wander.first", &mut wander.first, hertz),
            ("singer.wander.second", &mut wander.second, hertz),
            ("singer.wander.third", &mut wander.third, hertz),
            ("singer.wander.turns", &mut wander.turns, share),
            ("singer.wander.turns_rate", &mut wander.turns_rate, hertz),
            ("singer.wander.depth", &mut wander.depth, share),
            ("singer.wander.depth_rate", &mut wander.depth_rate, hertz),
            ("singer.life.rate", &mut life.rate, r(0.1, 5.0)),
            ("singer.life.step", &mut life.step, r(1.5, 3.0)),
            ("singer.life.fall", &mut life.fall, share),
            ("singer.life.own", &mut life.own, share),
            ("singer.life.level", &mut life.level, r(0.0, 6.0)),
            ("singer.life.tilt", &mut life.tilt, r(0.0, 12.0)),
            ("singer.life.open", &mut life.open, r(0.0, 0.2)),
            ("singer.life.pitch", &mut life.pitch, r(0.0, 50.0)),
            ("singer.life.vibrato", &mut life.vibrato, share),
            ("singer.life.mouth", &mut life.mouth, r(0.0, 0.1)),
            ("singer.life.heart", &mut life.heart, r(0.0, 20.0)),
            ("singer.life.beat", &mut life.beat, r(0.5, 3.0)),
            ("singer.life.pulse", &mut life.pulse, r(0.05, 1.0)),
            ("singer.life.skip", &mut life.skip, r(0.0, 0.5)),
            ("singer.life.slide", &mut life.slide, r(0.0, 4.0)),
            ("singer.life.jitter", &mut life.jitter, r(0.0, 0.1)),
            ("singer.life.shimmer", &mut life.shimmer, r(0.0, 0.5)),
            ("singer.life.puff", &mut life.puff, share),
            ("singer.growl.depth", &mut growl.depth, share),
            ("singer.growl.third", &mut growl.third, share),
            ("singer.growl.uneven", &mut growl.uneven, r(0.0, 0.3)),
            ("singer.growl.sway", &mut growl.sway, share),
            ("singer.growl.torn", &mut growl.torn, share),
            ("singer.growl.jitter", &mut growl.jitter, r(0.0, 0.3)),
            ("singer.growl.rough", &mut growl.rough, r(0.0, 8.0)),
            ("singer.growl.settle", &mut growl.settle, r(0.01, 2.0)),
        ] {
            each(name, Which::One, value, range);
        }
        let mut vowel = |k, formants: &mut Option<Formants>| {
            for (n, formant) in formants.iter_mut().flatten().enumerate() {
                for ((field, name, range), value) in FORMANT.into_iter().zip(formant) {
                    each(field, Which::Formant(k, n, name), value, range);
                }
            }
        };
        vowel(0, &mut self.formants);
        for (k, say) in self.vowels.iter_mut().enumerate() {
            vowel(k + 1, &mut say.formants);
        }
        for (k, say) in self.vowels.iter_mut().enumerate() {
            let at = Which::Say(k + 1, "at");
            each("singer.vowels.at", at, &mut say.at, r(0.0, 60.0));
            let over = Which::Say(k + 1, "over");
            each("singer.vowels.over", over, &mut say.over, SECONDS);
        }
    }

    /// Each vowel's formants, from the first of `rows` that is the singer's part on it; a vowel
    /// that has its own keeps them, and one no row has is left without (which the check refuses).
    pub fn give(&mut self, rows: &[VowelRow]) {
        let part = self.part;
        let find = |vowel| {
            (rows.iter())
                .find(|row| row.part == part && row.vowel == vowel)
                .map(|row| row.formants)
        };
        self.formants = self.formants.or_else(|| find(self.vowel));
        for say in &mut self.vowels {
            say.formants = say.formants.or_else(|| find(say.vowel));
        }
    }
}

/// The `singer` of one layer, each time in it `time` times as long (`check.rs`).
pub(crate) fn check(layer: &Layer) -> Result<(), Fault> {
    let Some(singer) = &layer.singer else {
        return Ok(());
    };
    if layer.wave != Wave::Glottal {
        let needs = "a glottal wave";
        return Err(("singer", Problem::Needs { needs }));
    }
    let says = singer.vowels.iter().map(|say| &say.formants);
    if core::iter::once(&singer.formants)
        .chain(says)
        .any(Option::is_none)
    {
        let needs = "the formants of its part on each of its vowels: a `[[vowel]]` row, or its own";
        return Err(("singer.formants", Problem::Needs { needs }));
    }
    let mut fault = Ok(());
    singer.clone().numbers(&mut |name, _, value, range| {
        if fault.is_ok() {
            fault = in_range(name, *value, range);
        }
    });
    fault?;
    let count = f64::from(singer.life.octaves);
    in_range("singer.life.octaves", count, Range::new(1.0, 6.0))?;
    let every = f64::from(singer.growl.every);
    in_range("singer.growl.every", every, Range::new(2.0, 3.0))?;
    if singer.vowels.len() > SAYS {
        let (count, min, max) = (singer.vowels.len(), 0, SAYS);
        return Err(("singer.vowels", Problem::Count { count, min, max }));
    }
    let mut last = 0.0;
    for Say { at, .. } in &singer.vowels {
        if *at < last {
            return Err(("singer.vowels.at", Problem::NotRising));
        }
        last = *at;
    }
    Ok(())
}

/// Semitones a singer's pitch is off either way: their tuning, their flutter, their slow drift, and
/// the deepest their vibrato wanders.
pub(crate) fn reach(layer: &Layer) -> f64 {
    let depth = layer.vibrato.map_or(0.0, |vibrato| vibrato.depth);
    layer.singer.as_ref().map_or(0.0, |singer| {
        let life = &singer.life;
        let deep = (1.0 + singer.wander.depth) * (1.0 + 2.0 * life.vibrato) - 1.0;
        (singer.tuning + singer.waver + 2.0 * life.pitch + life.heart + singer.join.miss) / 100.0
            + depth * deep
    })
}
