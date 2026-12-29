//! What a mouth of few numbers does to a sound: a [`Pose`] by frequency.

use crate::curves::{exp, sin_cos};
use crate::filter::Filter;
use crate::poser::Pose;
use crate::sound::{DB, Flow, RATE, soft};
use crate::speech::BANDS;
use crate::voice::held;

/// The power of a mouth's sound by frequency, but for the high pass and the dips ([`Grid::rest`]). `tilt` is
/// the pulse's, in dB at 3 kHz.
pub(crate) fn power<const N: usize>(pose: &Pose, tilt: f32, grid: &Grid<N>, power: &mut [f32; N]) {
    let (mut re, mut im) = ([0.0; N], [0.0; N]);
    let first = pose.peaks[0].hertz.max(1.0);
    let mut sign = 1.0;
    for (k, peak) in pose.peaks.iter().enumerate() {
        let fade = held((0.45 - peak.hertz / RATE as f32) / 0.1, 0.0, 1.0);
        let height = sign * exp(peak.level * DB) * peak.width / first * fade;
        let shape = Resonance::new(peak.hertz, peak.width);
        shape.add(height, k > 0, &grid.tangents, &mut re, &mut im);
        sign = -sign;
    }
    let (mut a, mut b) = ([0.0; N], [0.0; N]);
    let low = pose.lowpass;
    let shape = Resonance::new(low, core::f32::consts::SQRT_2 * low);
    shape.add(1.0, false, &grid.tangents, &mut a, &mut b);
    let fold = grid.fold(tilt);
    for k in 0..N {
        power[k] = (re[k] * re[k] + im[k] * im[k]) * (a[k] * a[k] + b[k] * b[k]) * fold[k];
    }
}

/// Partials that count: up to 6 kHz from 47 Hz on.
pub(crate) const PARTIALS: usize = 128;

/// The power of each partial of the unbent mouth's sound at a pitch, but for its gain.
pub(crate) fn partials(pose: &Pose, hertz: f32) -> [f32; PARTIALS] {
    let at: [f32; PARTIALS] = core::array::from_fn(|n| (n + 1) as f32 * hertz);
    let grid = Grid::new(at.map(|at| at / RATE as f32));
    let mut all = [0.0; PARTIALS];
    power(pose, pose.tilt, &grid, &mut all);
    grid.rest(pose, &mut all);
    let flow = Flow::new(pose.open, pose.round);
    for (n, all) in all.iter_mut().enumerate() {
        *all *= flow.power(n, soft(at[n].into()));
    }
    all
}

/// Points of a band of [`Bands`], and how much each counts.
const SHARES: [f32; 3] = [0.25, 0.5, 0.25];
const POINTS: usize = SHARES.len() * BANDS;

/// Where the bands of a mouth's network lie.
#[derive(Clone, Debug)]
pub(crate) struct Bands([f32; POINTS]);

impl Bands {
    pub(crate) fn new() -> Self {
        let step = MEL[1] / (BANDS - 1) as f32;
        let point = |k: usize| (k as f32 - 1.0) / SHARES.len() as f32 * step + MEL[0];
        Self(core::array::from_fn(|k| hertz(point(k))))
    }

    /// The strength of the mouth's own sound at its pitch in each band, beside white noise of strength 1, as a
    /// logarithm.
    pub(crate) fn of(&self, pose: &Pose) -> [f32; BANDS] {
        let pitch = pose.hertz.max(20.0);
        // Under its first partial a voice has nothing of its own.
        let at = self.0.map(|at| at.max(pitch));
        let grid = Grid::new(at.map(|at| at / RATE as f32));
        let mut all = [0.0; POINTS];
        power(pose, pose.tilt, &grid, &mut all);
        grid.rest(pose, &mut all);
        let flow = Flow::new(pose.open, pose.round);
        let pulse = 5.0 * pose.open * exp(pose.gain * DB);
        let one = pulse * pulse / 2.0 * (RATE as f32 / 2.0) / pitch;
        core::array::from_fn(|band| {
            let points = SHARES.iter().enumerate().map(|(k, share)| {
                let k = band * SHARES.len() + k;
                let n = libm::roundf(at[k] / pitch).max(1.0) as usize - 1;
                share * all[k] * flow.power(n, soft(at[k].into()))
            });
            held(
                0.5 * libm::logf((points.sum::<f32>() * one).max(1e-14)),
                -16.0,
                9.0,
            )
        })
    }
}

/// The lowest band's middle as the ear counts, and from there to the highest's: 80 and 7600 Hz.
pub(crate) const MEL: [f32; 2] = [0.108_213_58, 2.364_717];

/// The frequency of a place as the ear counts, a logarithm.
fn hertz(mel: f32) -> f32 {
    700.0 * (exp(mel) - 1.0)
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

    /// The power that a pole lets through which is `tilt` dB down at 3 kHz.
    pub(crate) fn fold(&self, tilt: f32) -> [f32; N] {
        let corner = 3000.0 / libm::sqrtf((exp(2.0 * tilt * DB) - 1.0).max(1e-6));
        let left = exp(-core::f32::consts::TAU * corner / RATE as f32);
        let right = (1.0 - left) * (1.0 - left);
        self.sines.map(|sine| right / (right + 4.0 * left * sine))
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
