//! A singer: what a [`Wave::Glottal`](crate::Wave) layer needs to be a voice (`singer`). Every number
//! of one is the patch's (`singer_numbers.rs`); the names here are its fields.
//!
//! - **The tract**: five resonances in parallel, after the layer's filters, at the frequencies,
//!   levels, and widths of a sung vowel (rows of data, `vowels.toml`), and one wide one for all above
//!   them. The first is a low-pass with its peak at the formant, so what lies under it (a bass's
//!   fundamental) passes as in a throat; the others are band-passes of alternating sign, so no two
//!   neighbours cancel between their peaks (Klatt, "Software for a cascade/parallel formant
//!   synthesizer", JASA 67(3), 1980). The levels are the sung sound's, so each is raised by the 6 dB
//!   an octave the glottal wave falls.
//! - **The mouth follows the note.** A singer whose note is higher than the vowel's first formant
//!   opens the mouth until the formant is there again (Sundberg, "Formant technique in a
//!   professional female singer", Acustica 32, 1975; Joliveau, Smith, and Wolfe, "Vocal tract
//!   resonances in singing: the soprano voice", JASA 116(4), 2004): the first formant is at least
//!   `tract.over` times the note, the second `tract.apart` times the first. A belted note keeps it
//!   over its second partial (`partial = 2`; Bourne and Garnier, "Physiological and acoustic
//!   characteristics of the female music theater voice", JASA 131(2), 2012). It does not follow the
//!   vibrato, whose partials sweep through the resonances instead.
//! - **The unsteadiness** ([`Waver`]): the vibrato swells in, and its rate and depth wander; under
//!   it the pitch flutters by three slow sines (Klatt and Klatt, "Analysis, synthesis, and
//!   perception of voice quality variations", JASA 87(2), 1990). Closed formulas of the time, their
//!   phases drawn from the note's seed.
//! - **The life** in a held note (`life`): slow curves of gradient noise ([`slow`]) for loudness,
//!   brightness, pitch, and the vibrato's depth, which mostly go together, since one breath drives
//!   them. They are functions of the singer and of the time since the pass's origin, so they run on
//!   from note to note, and a loop's every pass and a resume sing the same ones. What differs from
//!   cycle to cycle is drawn as each begins; copies in unison, which each have their own cycles, have
//!   none of that, nor of the growl.
//! - **The joins** (`join`): where the written pitch steps within a note, the voice slides.
//! - **The folds** (`glottis`): how softly they shut, a tilt of the pulse itself, and the first
//!   formant, higher and wider while they are open, as the lungs load it then (Klatt and Klatt).
//! - **The register** (`register`): what of it all changes with the pitch.
//! - **The growl** (`growl`): the folds above the vocal folds beat with them at a half or a third of
//!   their rate, so every second or third cycle is strong and those between weaker (Sakakibara,
//!   Fuks, Imagawa, and Tayama, "Growl voice in ethnic and pop styles", 2004).
//!
//! A singer that asks for none of the life, the joins, the swing, and the register is set as the
//! note starts and costs nothing more. Who a singer is (their own tuning, their mouth's size) is the
//! section's draw (`section.rs`), so it is the same person on every note.

use core::f64::consts::TAU;

use crate::filter::{Coeffs, Svf, flush, near_top};
use crate::noise::Rng;
use crate::osc::sine;
use crate::phone::{Said, Words, smooth};
use crate::section::Vary;
use crate::sound::{
    FORMANTS, Formants, Glottis, Growl, Join, Life, Register, Singer, Swing, Tract, Vibrato, Wander,
};

/// The formants, and one peak above them all.
const PEAKS: usize = FORMANTS + 1;

/// The most vowels a singer moves through after the first.
pub(crate) const SAYS: usize = 6;
/// A glottis's open share, however the singer presses.
pub(crate) const OPEN: (f64, f64) = (0.05, 0.95);
/// Samples between two readings of a living singer's curves, drawn straight between.
pub(crate) const GRID: u32 = 32;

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
    /// Each formant's coefficients and gain, and what a sample adds to the gain while words are sung.
    peaks: [Option<(Coeffs, f64)>; PEAKS],
    steps: [f64; PEAKS],
    /// The words, which take the place of the patch's vowels.
    words: Option<Words>,
    svf: [[Svf; 2]; PEAKS],
    waver: Waver,
    life: Life,
    growl: Growl,
    tract: Tract,
    glottis: Glottis,
    join: Join,
    swing: Swing,
    register: Register,
    vibrato: Option<Vibrato>,
    /// Turns the vibrato starts at.
    phase: f64,
    /// The pulse's own tilt, a one-pole low-pass: each step's share of the way (1: none), and its
    /// state in each lane.
    shut: f64,
    tilted: [f64; 2],
    /// The first formant while the glottis is open, when that differs, and whether it is now.
    opened: Option<Coeffs>,
    is_open: bool,
    /// How strong the breath hisses under the voice: half while the folds are shut (Klatt 1980).
    puff: f64,
    /// The join the singer is in: when it began, how long it takes, the semitones it began off and
    /// those it misses by; and the pitch written at the last sample, 0 before the first.
    joined: (f64, f64),
    from: f64,
    miss: f64,
    written: f64,
    /// Whether anything of it changes while the note holds.
    alive: bool,
    /// dB on the second formant and all above it, by the score.
    bright: f64,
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
        steps: [0.0; PEAKS],
        words: None,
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
        swing: Swing::PLAIN,
        register: Register::PLAIN,
        vibrato: None,
        phase: 0.0,
        shut: 1.0,
        tilted: [0.0; 2],
        opened: None,
        is_open: false,
        puff: 1.0,
        joined: (-1.0, 1.0),
        from: 0.0,
        miss: 0.0,
        written: 0.0,
        alive: false,
        bright: 0.0,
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

    /// `singer` for one note, its phases drawn from the note's `rng`; `vibrato` is its layer's.
    pub(crate) fn new(singer: &Singer, vibrato: Option<Vibrato>, rng: &mut Rng) -> Throat {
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
            swing: singer.swing,
            register: singer.register,
            vibrato,
            alive: singer.life.lives()
                || !singer.vowels.is_empty()
                || singer.join.over > 0.0
                || singer.swing != Swing::PLAIN
                || singer.register != Register::PLAIN,
            whole: vibrato.map_or(0.0, |vibrato| vibrato.after) + singer.swell,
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
        self.phase = vary.vibrato_phase;
        self.who = vary.who;
        self.since = vary.since + at;
    }

    /// The score's brightness from this sample on, in dB.
    #[inline(always)]
    pub(crate) fn brighten(&mut self, db: f64) {
        if db != self.bright {
            (self.bright, self.alive) = (db, true);
        }
    }

    /// The note begins, at `pitch` Hz.
    pub(crate) fn begin(&mut self, pitch: f64, rate: f64) {
        self.pitch = pitch;
        self.left = 0;
        if self.alive {
            self.now = self.read(0.0, pitch, rate);
        } else {
            self.sing(
                &self.shapes[0].clone(),
                (self.size, self.size),
                (0.0, 0.0),
                pitch,
                rate,
            );
            self.fold(self.glottis.tilt, rate);
        }
    }

    /// It sings `said` from here.
    pub(crate) fn say(&mut self, said: Said) {
        self.alive = true;
        match &mut self.words {
            Some(words) => words.say(said),
            None => self.words = Some(Words::new(said, self.rng.clone().next())),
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
        if self.written == 0.0 {
            // A scoop begins off the note: no step.
            self.written = pitch;
        }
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
        if let Some(words) = &mut self.words {
            shape = words.vowel(time);
        }
        let wide = |k| self.size * (1.0 + life.mouth * curve(k));
        let (first, rest) = (wide(5), wide(6));
        let (open, tilt, ring) = by_pitch(&self.register, pitch);
        let swing = self.swung(time);
        let bright = self.bright + life.tilt * part(2) + self.swing.tilt * swing;
        self.sing(&shape, (first, rest), (bright, ring), pitch, rate);
        self.fold(self.glottis.tilt + tilt - life.press * part(2), rate);
        let beat = life.beat * clock + life.skip * curve(7);
        let beat = (beat - libm::floor(beat)) / life.pulse;
        let heart = if beat < 1.0 { hump(beat) } else { 0.0 };
        // A join is sung a little lighter than the notes it joins.
        let (from, over) = self.joined;
        let dip = self.join.dip * hump(((time - from) / over).clamp(0.0, 1.0));
        Now {
            loud: libm::pow(
                10.0,
                (life.level * part(1) - dip + self.swing.level * swing) / 20.0,
            ),
            open: open - life.open * part(2),
            pitch: (life.pitch * part(3) + life.heart * heart) / 100.0,
        }
    }

    /// Where the vibrato is at `time`, -1 to 1 at its full depth, moved on by `swing.phase`.
    fn swung(&self, time: f64) -> f64 {
        match &self.vibrato {
            Some(vibrato) if self.swing != Swing::PLAIN && time >= vibrato.after => {
                let into = time - vibrato.after;
                let (off, depth) = self.waver.vibrato(into);
                depth * sine(vibrato.rate * into + self.phase + off + self.swing.phase)
            }
            _ => 0.0,
        }
    }

    /// The folds shut so softly that the pulse has lost `tilt` dB at 3000 Hz.
    fn fold(&mut self, tilt: f64, rate: f64) {
        self.shut = if tilt > 0.0 {
            let corner = 3000.0 / libm::sqrt(libm::pow(10.0, tilt / 10.0) - 1.0);
            1.0 - libm::exp(-TAU * corner / rate)
        } else {
            1.0
        };
    }

    /// The pulse in each lane, `open` or not, as the folds make it; `None` for copies in unison, each
    /// open in its own time.
    #[inline(always)]
    pub(crate) fn source<const N: usize>(&mut self, x: &mut [f64; N], open: Option<bool>) {
        self.is_open = open == Some(true);
        self.puff = open.map_or(0.75, |open| if open { 1.0 } else { 0.5 });
        for (x, last) in x.iter_mut().zip(&mut self.tilted) {
            if self.shut < 1.0 {
                *last = flush(*last + (*x - *last) * self.shut);
                *x = *last;
            } else {
                *last = *x;
            }
            *x *= self.glottis.tone;
        }
    }

    /// The mouth set to `shape` for a note of `pitch` Hz, the first formant times one size and the
    /// others times another, all over the first `tilt` dB up, and the third to the fifth `ring` more.
    fn sing(
        &mut self,
        shape: &Formants,
        size: (f64, f64),
        (tilt, ring): (f64, f64),
        pitch: f64,
        rate: f64,
    ) {
        let mut shape = *shape;
        for (k, peak) in shape.iter_mut().enumerate() {
            peak[0] *= if k == 0 { size.0 } else { size.1 };
            peak[2] *= self.width;
        }
        shape[0][0] = shape[0][0].max(self.tract.over * self.partial * pitch);
        shape[1][0] = shape[1][0].max(self.tract.apart * shape[0][0]);
        // The levels are the vowel's, whatever a consonant makes of its first formant.
        let first = shape[0][0];
        let mut top = self.top;
        if let Some(words) = &mut self.words {
            top -= words.bend(&mut shape, size, (first, pitch, rate));
        }
        let low = shape[0][0] + self.glottis.lift;
        let (lift, widen) = (self.glottis.lift, self.glottis.widen);
        self.opened = (lift > 0.0 || widen > 0.0)
            .then(|| Coeffs::new(low, low / (shape[0][2] + widen), rate));
        let rung = self.ring + ring;
        let upper = self.tract.upper * shape[FORMANTS - 1][0];
        let above = [upper, top, self.tract.spread * upper];
        let shape = shape.into_iter().chain([above]);
        for (k, (peak, [freq, db, width])) in self.peaks.iter_mut().zip(shape).enumerate() {
            let ring = if (2..FORMANTS).contains(&k) {
                rung
            } else {
                0.0
            };
            let tilt = if k == 0 { 0.0 } else { tilt };
            // The band's (and the low-pass's) peak is its Q.
            let gain = libm::pow(10.0, (db + ring + tilt) / 20.0) * (freq / first) * (width / freq);
            let sign = if k % 2 == 1 { -1.0 } else { 1.0 };
            let gain = sign * gain * near_top(freq, rate);
            // Words are quick: their levels are drawn straight to the next reading.
            let now = match (&self.words, &*peak) {
                (Some(_), Some((_, now))) => *now,
                _ => gain,
            };
            self.steps[k] = (gain - now) / f64::from(GRID);
            *peak = Some((Coeffs::new(freq, freq / width, rate), now));
        }
    }

    /// The voice through the layer's low-pass, `dark`: a singer's words undo some of it.
    #[inline(always)]
    pub(crate) fn clear<const N: usize>(&mut self, voice: [f64; N], dark: &mut [f64; N]) {
        if let Some(words) = &mut self.words {
            words.clear(voice, dark);
        }
    }

    /// Each lane through the tract in place (`Filter::lanes`).
    #[inline(always)]
    pub(crate) fn lanes<const N: usize>(&mut self, x: &mut [f64; N]) {
        let mut given = *x;
        *x = [0.0; N];
        if let Some(words) = &mut self.words {
            given = words.breathe(given);
            for (peak, step) in self.peaks.iter_mut().zip(self.steps) {
                if let Some((_, gain)) = peak {
                    *gain += step;
                }
            }
        }
        for (k, (peak, states)) in self.peaks.iter().zip(&mut self.svf).enumerate() {
            let Some((coeffs, gain)) = peak else { continue };
            // A change of coefficients leaves the filter's states, which are the sound.
            let coeffs = match &self.opened {
                Some(opened) if k == 0 && self.is_open => opened,
                _ => coeffs,
            };
            for ((out, x), svf) in x.iter_mut().zip(given).zip(states) {
                let peak = if k == 0 {
                    svf.tick(coeffs, x).0
                } else {
                    svf.band(coeffs, x)
                };
                *out += gain * peak;
            }
        }
        if let Some(words) = &mut self.words {
            words.lanes(&given, x, self.puff);
        }
    }

    pub(crate) fn quiet(&self) -> bool {
        self.svf.iter().flatten().all(Svf::quiet)
    }

    pub(crate) fn waver(&self) -> &Waver {
        &self.waver
    }

    /// How loud the singer is now.
    pub(crate) fn loud(&self) -> f64 {
        self.now.loud
    }

    /// The share of a cycle the glottis is open longer than the layer's duty.
    pub(crate) fn open(&self) -> f64 {
        self.now.open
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
/// As written the share `shut` of it goes on while the glottis is shut; by the share `puff` it swells
/// and falls with the opening instead, and none is left between.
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

/// What a note of `pitch` Hz adds in this register: the open share, the pulse's tilt, and the ring.
pub(crate) fn by_pitch(register: &Register, pitch: f64) -> (f64, f64, f64) {
    if *register == Register::PLAIN {
        return (0.0, 0.0, 0.0);
    }
    let up = libm::log2(pitch / register.at);
    let turned = smooth(libm::log2(pitch / register.turn) / register.over + 0.5);
    (
        register.open * up + register.turn_open * turned,
        register.tilt * up + register.turn_tilt * turned,
        register.ring * up + register.turn_ring * turned,
    )
}

/// `sin²` over half a turn, `x` from 0 to 1.
pub(crate) fn hump(x: f64) -> f64 {
    let s = sine(0.5 * x);
    s * s
}

/// Over a uniform gradient's noise, which seldom passes a quarter and never a half.
const SCALE: f64 = 3.0;

/// The most a slow curve can reach, though it is mostly within 1.
pub(crate) fn most(life: &Life) -> f64 {
    let octaves = i32::from(life.octaves);
    0.5 * SCALE
        * (0..octaves)
            .map(|k| libm::pow(life.fall, f64::from(k)))
            .sum::<f64>()
}

/// The slow curve `k` of the singer `who` at `clock` seconds, mostly within -1 to 1: gradient noise
/// (Perlin, "An image synthesizer", SIGGRAPH 1985) in one dimension, summed in octaves, each at
/// `step` times the rate of the last and `fall` times as strong. A closed form of the time.
fn slow(life: &Life, who: u64, k: u64, clock: f64) -> f64 {
    let (mut rate, mut share, mut sum) = (life.rate, 1.0, 0.0);
    for octave in 0..u64::from(life.octaves) {
        // No two octaves cross zero together: each starts elsewhere.
        let at = rate * clock + 0.37 * (octave + 1) as f64;
        let cell = libm::floor(at);
        let x = at - cell;
        let seed = who ^ (k * 16 + octave).wrapping_mul(0xD6E8_FEB8_6659_FD93);
        // Below zero in a piece's lead.
        let slope = |cell: f64| Rng::nth(seed, cell as i64 as u64).unit();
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
