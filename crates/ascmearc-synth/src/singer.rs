//! A singer: what a [`Wave::Glottal`](crate::Wave) layer needs to be a voice (`singer`).
//!
//! - **The tract**: five resonances in parallel, after the layer's filters, at the frequencies,
//!   levels, and widths of a sung vowel ([`shape`]), and one wide one for all above them. The first is a low-pass with its peak at the
//!   formant, so what lies under it (a bass's fundamental) passes as in a throat; the others are
//!   band-passes of alternating sign, so no two neighbours cancel between their peaks (Klatt,
//!   "Software for a cascade/parallel formant synthesizer", JASA 67(3), 1980). The levels are the
//!   sung sound's, so each is raised by the 6 dB an octave the glottal wave falls.
//! - **The mouth follows the note.** A singer whose note is higher than the vowel's first formant
//!   opens the mouth until the formant is there again (Sundberg, "Formant technique in a
//!   professional female singer", Acustica 32, 1975; Joliveau, Smith, and Wolfe, "Vocal tract
//!   resonances in singing: the soprano voice", JASA 116(4), 2004): the first formant is at least
//!   [`OVER`] the note, the second [`APART`] the first. A belted note keeps it over its second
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

use crate::check::range::{
    LATE, MOUTH, OVER as SECONDS, RING, SHARE, SINGER_PARTIAL, SINGER_SIZE, SINGER_TUNING, TOP,
    WAVER,
};
use crate::check::{Fault, Problem, in_range};
use crate::filter::{Coeffs, Svf, near_top};
use crate::noise::Rng;
use crate::osc::sine;
use crate::sound::{Layer, Part, Singer, Vowel, Wave};

/// The formants of a sung vowel.
const FORMANTS: usize = 5;

/// The throat's resonances above the fifth, which no table lists (a tube has one every kilohertz
/// or so), as one peak: over the fifth by this, and its width a share of its hertz.
const UPPER: (f64, f64) = (1.45, 0.7);
const PEAKS: usize = FORMANTS + 1;

/// How far over the note's pitch the first formant stays, and over the first the second.
const OVER: f64 = 1.05;
const APART: f64 = 1.25;

/// A vowel's formants: hertz, dB against the first, and hertz of width.
type Shape = [[f64; 3]; FORMANTS];

/// The formants of `vowel` sung by `part`: IRCAM's measurements of singers for the CHANT
/// synthesiser (Rodet, Potard, and Barrière, "The CHANT project", Computer Music Journal 8(3),
/// 1984), as the Csound manual's appendix "Formant Values" prints them.
#[rustfmt::skip]
pub(crate) fn shape(part: Part, vowel: Vowel) -> Shape {
    match (part, vowel) {
        (Part::Soprano, Vowel::Ah) => [[800.0, 0.0, 80.0], [1150.0, -6.0, 90.0], [2900.0, -32.0, 120.0], [3900.0, -20.0, 130.0], [4950.0, -50.0, 140.0]],
        (Part::Soprano, Vowel::Ooh) => [[325.0, 0.0, 50.0], [700.0, -16.0, 60.0], [2700.0, -35.0, 170.0], [3800.0, -40.0, 180.0], [4950.0, -60.0, 200.0]],
        (Part::Alto, Vowel::Ah) => [[800.0, 0.0, 80.0], [1150.0, -4.0, 90.0], [2800.0, -20.0, 120.0], [3500.0, -36.0, 130.0], [4950.0, -60.0, 140.0]],
        (Part::Alto, Vowel::Ooh) => [[325.0, 0.0, 50.0], [700.0, -12.0, 60.0], [2530.0, -30.0, 170.0], [3500.0, -40.0, 180.0], [4950.0, -64.0, 200.0]],
        (Part::Tenor, Vowel::Ah) => [[650.0, 0.0, 80.0], [1080.0, -6.0, 90.0], [2650.0, -7.0, 120.0], [2900.0, -8.0, 130.0], [3250.0, -22.0, 140.0]],
        (Part::Tenor, Vowel::Ooh) => [[350.0, 0.0, 40.0], [600.0, -20.0, 60.0], [2700.0, -17.0, 100.0], [2900.0, -14.0, 120.0], [3300.0, -26.0, 120.0]],
        (Part::Bass, Vowel::Ah) => [[600.0, 0.0, 60.0], [1040.0, -7.0, 70.0], [2250.0, -9.0, 110.0], [2450.0, -9.0, 120.0], [2750.0, -20.0, 130.0]],
        (Part::Bass, Vowel::Ooh) => [[350.0, 0.0, 40.0], [600.0, -20.0, 80.0], [2400.0, -32.0, 100.0], [2675.0, -28.0, 120.0], [2950.0, -36.0, 120.0]],
    }
}

/// The vocal tract, over `N` lanes (`lanes.rs`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tract<const N: usize = 1> {
    singer: Singer,
    /// The mouth's size, a share of `singer.mouth` either way.
    mouth: f64,
    /// Each formant's coefficients and gain: set as the note starts.
    peaks: [Option<(Coeffs, f64)>; PEAKS],
    svf: [[Svf; N]; PEAKS],
}

impl<const N: usize> Tract<N> {
    pub(crate) fn new(singer: Singer) -> Tract<N> {
        Tract {
            singer,
            mouth: 0.0,
            peaks: [None; PEAKS],
            svf: [[Svf::default(); N]; PEAKS],
        }
    }

    /// The mouth of the singer whose size is `mouth`, -1 to 1.
    pub(crate) fn set_mouth(&mut self, mouth: f64) {
        self.mouth = mouth;
    }

    /// The vowel, shaped for a note of `pitch` Hz.
    pub(crate) fn sing(&mut self, pitch: f64, rate: f64) {
        let size = self.singer.size * (1.0 + self.singer.mouth * self.mouth);
        let mut shape =
            shape(self.singer.part, self.singer.vowel).map(|[f, db, w]| [f * size, db, w]);
        shape[0][0] = shape[0][0].max(OVER * self.singer.partial * pitch);
        shape[1][0] = shape[1][0].max(APART * shape[0][0]);
        let first = shape[0][0];
        let upper = UPPER.0 * shape[FORMANTS - 1][0];
        let above = [upper, self.singer.top, UPPER.1 * upper];
        let shape = shape.into_iter().chain([above]);
        for (k, (peak, [freq, db, width])) in self.peaks.iter_mut().zip(shape).enumerate() {
            let ring = if (2..FORMANTS).contains(&k) {
                self.singer.ring
            } else {
                0.0
            };
            // The band's (and the low-pass's) peak is its Q.
            let gain = libm::pow(10.0, (db + ring) / 20.0) * (freq / first) * (width / freq);
            let sign = if k % 2 == 1 { -1.0 } else { 1.0 };
            *peak = Some((
                Coeffs::new(freq, freq / width, rate),
                sign * gain * near_top(freq, rate),
            ));
        }
    }

    /// Each lane through the tract in place (`Filter::lanes`).
    pub(crate) fn lanes(&mut self, x: &mut [f64; N]) {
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
}

/// The hertz of the flutter's three sines (Klatt and Klatt 1990), and each one's phase drawn.
const FLUTTER: [f64; 3] = [12.7, 7.1, 4.7];
/// The vibrato's wander: its phase by this many turns at this many hertz (a rate up to 6 % off
/// at 6 Hz; Prame, "Measurements of the vibrato rate of ten singers", JASA 96(4), 1994, has 8),
/// and its depth by this share.
const RATE_WANDER: (f64, f64) = (0.08, 0.7);
const DEPTH_WANDER: (f64, f64) = (0.2, 0.45);

/// How a singer's pitch is unsteady: read by the layer's `Pitch`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Waver {
    /// `1 / swell`.
    per_swell: f64,
    /// Semitones: the singer's own tuning, and each of the flutter's sines.
    tuning: f64,
    flutter: f64,
    phases: [f64; 5],
}

impl Waver {
    pub(crate) fn new(singer: &Singer, rng: &mut Rng) -> Waver {
        Waver {
            per_swell: 1.0 / singer.swell,
            tuning: 0.0,
            flutter: singer.waver / 300.0,
            phases: core::array::from_fn(|_| rng.unit()),
        }
    }

    /// The tuning of the singer who is `share` (-1 to 1) of `singer.tuning` off.
    pub(crate) fn set_tuning(&mut self, singer: &Singer, share: f64) {
        self.tuning = singer.tuning * share / 100.0;
    }

    /// What the vibrato's turns are off by and its depth is times, `into` seconds after it began.
    pub(crate) fn vibrato(&self, into: f64) -> (f64, f64) {
        let (turns, hertz) = RATE_WANDER;
        let off = turns * sine(hertz * into + self.phases[3]);
        let (share, hertz) = DEPTH_WANDER;
        let swell = (into * self.per_swell).min(1.0);
        let depth = 1.0 + share * sine(hertz * into + self.phases[4]);
        (off, depth * swell * swell * (3.0 - 2.0 * swell))
    }

    /// Semitones off the note, the vibrato apart.
    pub(crate) fn off(&self, time: f64) -> f64 {
        let sines = FLUTTER.iter().zip(&self.phases);
        let flutter: f64 = sines.map(|(hertz, phase)| sine(hertz * time + phase)).sum();
        self.tuning + self.flutter * flutter
    }
}

/// The growl's cycles: how much weaker every other one is, how much each one's strength is drawn,
/// and how much its length, each a share at a growl of 1.
const WEAKER: f64 = 0.6;
const UNEVEN: f64 = 0.35;
const JITTER: f64 = 0.08;

/// The roughness of a growled voice: drawn anew as each cycle begins, where the glottal pulse is
/// zero, so nothing steps.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rasp {
    growl: f64,
    rng: Rng,
    weak: bool,
    /// The cycle's gain, and what its pitch is times.
    pub(crate) gain: f64,
    pub(crate) pace: f64,
}

impl Rasp {
    pub(crate) fn new(singer: &Singer, rng: Rng) -> Option<Rasp> {
        (singer.growl > 0.0).then_some(Rasp {
            growl: singer.growl,
            rng,
            weak: false,
            gain: 1.0,
            pace: 1.0,
        })
    }

    /// The next cycle begins.
    pub(crate) fn cycle(&mut self) {
        self.weak = !self.weak;
        let weaker = if self.weak { WEAKER } else { 0.0 };
        self.gain = 1.0 - self.growl * (weaker + UNEVEN * self.rng.unit());
        self.pace = 1.0 + self.growl * JITTER * self.rng.unit();
    }
}

/// The `singer` of one layer (`check.rs`).
pub(crate) fn check(layer: &Layer) -> Result<(), Fault> {
    let Some(singer) = &layer.singer else {
        return Ok(());
    };
    if layer.wave != Wave::Glottal {
        let needs = "a glottal wave";
        return Err(("singer", Problem::Needs { needs }));
    }
    in_range("singer.ring", singer.ring, RING)?;
    in_range("singer.top", singer.top, TOP)?;
    in_range("singer.mouth", singer.mouth, MOUTH)?;
    in_range("singer.tuning", singer.tuning, SINGER_TUNING)?;
    in_range("singer.late", singer.late, LATE)?;
    in_range("singer.swell", singer.swell, SECONDS)?;
    in_range("singer.waver", singer.waver, WAVER)?;
    in_range("singer.size", singer.size, SINGER_SIZE)?;
    in_range("singer.partial", singer.partial, SINGER_PARTIAL)?;
    in_range("singer.growl", singer.growl, SHARE)
}

/// Semitones a singer's pitch is off either way: their tuning, their flutter, and the deepest
/// their vibrato wanders.
pub(crate) fn reach(layer: &Layer) -> f64 {
    let depth = layer.vibrato.map_or(0.0, |vibrato| vibrato.depth);
    layer.singer.map_or(0.0, |singer| {
        (singer.tuning + singer.waver) / 100.0 + depth * DEPTH_WANDER.0
    })
}
