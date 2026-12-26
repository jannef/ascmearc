//! What a mouth of few numbers does to a sound: a [`Pose`] by frequency, bent or not.

use crate::curves::{exp, sin_cos};
use crate::filter::Filter;
use crate::poser::Pose;
use crate::sound::{DB, Flow, RATE, soft};
use crate::voice::held;

/// A mouth as the consonants have bent it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bent {
    pub(crate) pose: Pose,
    /// Where the vowel's first resonance lies, which the others' heights go by.
    pub(crate) first: f32,
    /// How little of what lies high up is lost.
    pub(crate) clear: f32,
    /// How far the nose is open, its resonance, and the dip.
    pub(crate) open: f32,
    pub(crate) nose: [f32; 3],
    pub(crate) dip: [f32; 2],
    /// The share of the voice that sounds.
    pub(crate) voice: f32,
}

impl From<Pose> for Bent {
    /// Nothing bent.
    fn from(pose: Pose) -> Self {
        Self {
            pose,
            first: pose.peaks[0].hertz,
            clear: 0.0,
            open: 0.0,
            nose: [270.0, -99.0, 100.0],
            dip: [1000.0, 1000.0],
            voice: 1.0,
        }
    }
}

/// The power of a mouth's sound by frequency, without what no consonant changes: the high pass
/// and the pose's dips.
pub(crate) fn power<const N: usize>(bent: &Bent, tilt: f32, grid: &Grid<N>, power: &mut [f32; N]) {
    let (mut re, mut im) = ([0.0; N], [0.0; N]);
    let mut sign = 1.0;
    for (k, peak) in bent.pose.peaks.iter().enumerate() {
        let fade = held((0.45 - peak.hertz / RATE as f32) / 0.1, 0.0, 1.0);
        let height = sign * exp(peak.level * DB) * peak.width / bent.first.max(1.0) * fade;
        let shape = Resonance::new(peak.hertz, peak.width);
        shape.add(height, k > 0, &grid.tangents, &mut re, &mut im);
        sign = -sign;
    }
    if bent.open > 0.0 {
        let [hertz, db, width] = bent.nose;
        let hertz = hertz.max(bent.pose.hertz);
        let height = bent.open * exp(db * DB) * width / bent.first.max(1.0);
        let shape = Resonance::new(hertz, width);
        shape.add(height, false, &grid.tangents, &mut re, &mut im);

        let [hertz, width] = bent.dip;
        let (mut a, mut b) = ([1.0; N], [0.0; N]);
        let shape = Resonance::new(hertz, width);
        shape.add(
            -bent.open * width / hertz,
            true,
            &grid.tangents,
            &mut a,
            &mut b,
        );
        for k in 0..N {
            (re[k], im[k]) = (re[k] * a[k] - im[k] * b[k], re[k] * b[k] + im[k] * a[k]);
        }
    }
    let (mut a, mut b) = ([bent.clear; N], [0.0; N]);
    let low = bent.pose.lowpass;
    let shape = Resonance::new(low, core::f32::consts::SQRT_2 * low);
    shape.add(1.0 - bent.clear, false, &grid.tangents, &mut a, &mut b);

    // A pole that is `tilt` dB down at 3 kHz.
    let corner = 3000.0 / libm::sqrtf((exp(2.0 * tilt * DB) - 1.0).max(1e-6));
    let left = exp(-core::f32::consts::TAU * corner / RATE as f32);
    let right = (1.0 - left) * (1.0 - left);
    for k in 0..N {
        let fold = right / (right + 4.0 * left * grid.sines[k]);
        power[k] = (re[k] * re[k] + im[k] * im[k]) * (a[k] * a[k] + b[k] * b[k]) * fold;
    }
}

/// Partials that count: up to 6 kHz from 47 Hz on.
pub(crate) const PARTIALS: usize = 128;

/// The power of each partial of the unbent mouth's sound at a pitch, but for its gain.
pub(crate) fn partials(pose: &Pose, hertz: f32) -> [f32; PARTIALS] {
    let at: [f32; PARTIALS] = core::array::from_fn(|n| (n + 1) as f32 * hertz);
    let grid = Grid::new(at.map(|at| at / RATE as f32));
    let mut all = [0.0; PARTIALS];
    power(&Bent::from(*pose), pose.tilt, &grid, &mut all);
    grid.rest(pose, &mut all);
    let flow = Flow::new(pose.open, pose.round);
    for (n, all) in all.iter_mut().enumerate() {
        *all *= flow.power(n, soft(at[n].into()));
    }
    all
}

/// Frequencies, as the filters take them: the tangent of half the angle, and the square of its sine.
#[derive(Clone, Debug)]
pub(crate) struct Grid<const N: usize> {
    pub(crate) tangents: [f32; N],
    sines: [f32; N],
}

impl Grid<{ Filter::GAINS }> {
    /// Of a [`crate::filter::Filter`].
    pub(crate) fn filter() -> Self {
        Self::new(core::array::from_fn(|k| {
            k as f32 / (2 * (Filter::GAINS - 1)) as f32
        }))
    }
}

impl<const N: usize> Grid<N> {
    /// Of so many turns a sample.
    pub(crate) fn new(turns: [f32; N]) -> Self {
        let half = turns.map(|turns| sin_cos(0.5 * turns.clamp(20.0 / RATE as f32, 0.4999)));
        Self {
            tangents: half.map(|(sin, cos)| sin / cos),
            sines: half.map(|(sin, _)| sin * sin),
        }
    }

    /// Lays on the power of a mouth's sound what [`power`] leaves out.
    pub(crate) fn rest(&self, pose: &Pose, power: &mut [f32; N]) {
        let shape = Resonance::new(pose.highpass, core::f32::consts::SQRT_2 * pose.highpass);
        for (power, tangent) in power.iter_mut().zip(&self.tangents) {
            let x = tangent * shape.scale;
            let (a, b) = (1.0 - x * x, shape.narrow * x);
            *power *= x * x * x * x / (a * a + b * b);
        }
        for dip in &pose.dips {
            let a = exp(0.5 * dip.gain * DB);
            let (mut re, mut im) = ([1.0; N], [0.0; N]);
            let narrow = 1.0 / (dip.q.max(0.01) * a);
            let shape = Resonance::new(dip.hertz, dip.hertz * narrow);
            let height = (a * a - 1.0) * narrow;
            shape.add(height, true, &self.tangents, &mut re, &mut im);
            for (power, (re, im)) in power.iter_mut().zip(re.iter().zip(&im)) {
                *power *= re * re + im * im;
            }
        }
    }
}

/// A resonance of the kind the synthesiser's filters have.
#[derive(Debug)]
pub(crate) struct Resonance {
    /// One over the tangent of half its angle.
    pub(crate) scale: f32,
    /// Its width by its place.
    pub(crate) narrow: f32,
}

impl Resonance {
    /// At least at 1 Hz: at none it would be no number.
    pub(crate) fn new(hertz: f32, width: f32) -> Self {
        let hertz = hertz.max(1.0);
        let (sin, cos) = sin_cos(0.5 * (hertz / RATE as f32).min(0.45));
        Self {
            scale: cos / sin,
            narrow: width / hertz,
        }
    }

    /// Adds it, `height` high: its low pass, or its `band`.
    pub(crate) fn add<const N: usize>(
        &self,
        height: f32,
        band: bool,
        tangents: &[f32; N],
        re: &mut [f32; N],
        im: &mut [f32; N],
    ) {
        for ((re, im), tangent) in re.iter_mut().zip(im).zip(tangents) {
            let x = tangent * self.scale;
            let (a, b) = (1.0 - x * x, self.narrow * x);
            let over = height / (a * a + b * b);
            let (c, d) = if band { (b * x, a * x) } else { (a, -b) };
            *re += c * over;
            *im += d * over;
        }
    }
}
