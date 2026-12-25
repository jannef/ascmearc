//! The noises: white, pink, brown, and the NES's shift register, each drawn from a generator seeded
//! for the layer, never the system's.
//!
//! **Levels.** A full-band `white` has the same power *per hertz* at every device rate: a sine's
//! power (one half) spread over the 24 kHz a 48 kHz device carries. A higher rate would
//! otherwise spread the same power thinner over the band that is heard. `pink` and `brown` are
//! that white through filters whose corners are fixed in hertz, scaled to a sine's power over
//! the same 24 kHz. A clocked noise and the shift register have a sine's and a square's RMS at
//! every clock.

use core::f64::consts::{FRAC_1_SQRT_2, TAU};

use crate::sound::Wave;

/// The rate at which a full-band noise has a sine's power, in Hz.
const REFERENCE_RATE: f64 = 48000.0;
/// Half of it: the band a noise's level is defined over.
const REFERENCE_BAND: f64 = REFERENCE_RATE / 2.0;

/// The layer's own generator: xorshift64* (Vigna, "An experimental exploration of Marsaglia's
/// xorshift generators, scrambled", 2016), seeded through splitmix64 so that neighbouring seeds
/// and layers share nothing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rng(u64);

impl Rng {
    /// A generator nothing draws from.
    pub(crate) const REST: Rng = Rng(0x9E37_79B9_7F4A_7C15);

    pub(crate) fn new(seed: u64, layer: usize) -> Rng {
        Rng::nth(seed, layer as u64)
    }

    /// The `index`th generator of `seed`, the same whatever the machine's `usize` is.
    pub(crate) fn nth(seed: u64, index: u64) -> Rng {
        let mut z = seed.wrapping_add(index.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        // The generator's one forbidden state.
        Rng(if z == 0 { 0x9E37_79B9_7F4A_7C15 } else { z })
    }

    pub(crate) fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in −1 to 1, from the top 53 bits. Its variance is one third.
    pub(crate) fn unit(&mut self) -> f64 {
        const SCALE: f64 = 1.0 / (1u64 << 53) as f64;
        2.0 * ((self.next() >> 11) as f64 * SCALE) - 1.0
    }
}

/// A uniform draw's standard deviation is `1 / sqrt(3)`; times this it is 1.
const UNIT_VARIANCE: f64 = 1.732_050_807_568_877_2;

/// One first-order section: `y = b0 x + b1 x' − a1 y'` (transposed, one state).
#[derive(Clone, Copy, Debug)]
struct Section {
    b0: f64,
    b1: f64,
    a1: f64,
    state: f64,
}

impl Section {
    const THROUGH: Section = Section {
        b0: 1.0,
        b1: 0.0,
        a1: 0.0,
        state: 0.0,
    };

    fn run(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.state;
        self.state = self.b1 * x - self.a1 * y;
        y
    }

    /// The section's power gain at a frequency whose cosine (of radians a sample) is `cos`.
    fn power(&self, cos: f64) -> f64 {
        (self.b0 * self.b0 + self.b1 * self.b1 + 2.0 * self.b0 * self.b1 * cos)
            / (1.0 + self.a1 * self.a1 + 2.0 * self.a1 * cos)
    }
}

/// The pink prototype: seven poles two octaves apart from 10 Hz, each followed an octave up by
/// a zero. Between 40 Hz and 19 kHz its power falls 3 dB an octave, within 0.04 dB (0.75 dB
/// off at its ends, 10 Hz and 80 kHz).
const PINK_POLES: [f64; 7] = [10.0, 40.0, 160.0, 640.0, 2560.0, 10240.0, 40960.0];
const PINK_ZERO_RATIO: f64 = 2.0;
/// The prototype's power over the reference band for white of power one half over that band:
/// the integral of its power gain from 0 to 24 kHz, over 48 000. (`noise_tests.rs` integrates
/// it again.)
pub(crate) const PINK_POWER: f64 = 0.001_306_941_207;

/// The brown prototype: one pole at 10 Hz, so the power falls 6 dB an octave above it (within
/// 0.3 dB from 40 Hz).
const BROWN_POLE: f64 = 10.0;

/// The highest frequency a shaped noise is held to its prototype at, in Hz, and the share of
/// the rate that stands in for it on a device too slow to carry it.
const MATCH_HZ: f64 = 16000.0;
const MATCH_SHARE: f64 = 0.4;

/// The filters that make white pink or brown: first-order sections whose corners are fixed in
/// hertz and whose coefficients are computed for the rate (each pole and zero `f` at
/// `e^(−2π f / rate)`, the section's gain 1 at DC), so the slope is the same at every rate.
///
/// A pole or zero placed so bends near half the rate, where the unit circle runs out. The last
/// section is one zero that takes that bend off: it is solved so that the whole response at
/// the match frequency (16 kHz, or 0.4 of a slower rate) is the prototype's exactly, and it
/// leaves DC alone.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shaper {
    sections: [Section; Shaper::SECTIONS],
}

impl Shaper {
    const SECTIONS: usize = PINK_POLES.len() + 1;

    /// `poles` in Hz, each followed `zero_ratio` times higher by a zero; with no ratio each
    /// pole is a plain low-pass.
    fn new(poles: &[f64], zero_ratio: Option<f64>, rate: f64) -> Shaper {
        let mut sections = [Section::THROUGH; Shaper::SECTIONS];
        let match_hz = MATCH_HZ.min(MATCH_SHARE * rate);
        let cos = libm::cos(TAU * match_hz / rate);
        // The prototype's power gain at the match frequency, over the sections' so far.
        let mut wanted = 1.0;
        for (section, &pole) in sections.iter_mut().zip(poles) {
            let p = libm::exp(-TAU * pole / rate);
            wanted /= 1.0 + (match_hz / pole) * (match_hz / pole);
            *section = match zero_ratio {
                Some(ratio) => {
                    let zero = pole * ratio;
                    let z = libm::exp(-TAU * zero / rate);
                    wanted *= 1.0 + (match_hz / zero) * (match_hz / zero);
                    let b0 = (1.0 - p) / (1.0 - z);
                    Section {
                        b0,
                        b1: -z * b0,
                        a1: -p,
                        state: 0.0,
                    }
                }
                None => Section {
                    b0: 1.0 - p,
                    b1: 0.0,
                    a1: -p,
                    state: 0.0,
                },
            };
            wanted /= section.power(cos);
        }
        // The trim: (1 + c z⁻¹) / (1 + c), whose power gain at the match frequency is
        // (1 + c² + 2 c cos) / (1 + c)². Setting that to `wanted` is a quadratic in c whose
        // roots multiply to 1; the one inside the unit circle is taken. It has a real root for
        // cos²(ω/2) ≤ wanted < 1, which is where these sections land; outside it nothing is
        // trimmed.
        let lean = cos - wanted;
        let disc = lean * lean - (1.0 - wanted) * (1.0 - wanted);
        if wanted < 1.0 && disc >= 0.0 {
            let c = (-lean - libm::sqrt(disc)) / (1.0 - wanted);
            sections[poles.len()] = Section {
                b0: 1.0 / (1.0 + c),
                b1: c / (1.0 + c),
                a1: 0.0,
                state: 0.0,
            };
        }
        Shaper { sections }
    }

    pub(crate) fn pink(rate: f64) -> Shaper {
        Shaper::new(&PINK_POLES, Some(PINK_ZERO_RATIO), rate)
    }

    pub(crate) fn brown(rate: f64) -> Shaper {
        Shaper::new(&[BROWN_POLE], None, rate)
    }

    fn run(&mut self, mut x: f64) -> f64 {
        for section in &mut self.sections {
            x = section.run(x);
        }
        x
    }

    /// The power gain at `freq` Hz on a device at `rate`.
    #[cfg(test)]
    pub(crate) fn power(&self, freq: f64, rate: f64) -> f64 {
        let cos = libm::cos(TAU * freq / rate);
        self.sections
            .iter()
            .map(|section| section.power(cos))
            .product()
    }
}

/// The pink prototype's power gain at `freq` Hz.
#[cfg(test)]
pub(crate) fn pink_prototype(freq: f64) -> f64 {
    let mut power = 1.0;
    for pole in PINK_POLES {
        let zero = pole * PINK_ZERO_RATIO;
        power *= (1.0 + (freq / zero) * (freq / zero)) / (1.0 + (freq / pole) * (freq / pole));
    }
    power
}

/// The brown prototype's power gain at `freq` Hz.
#[cfg(test)]
pub(crate) fn brown_prototype(freq: f64) -> f64 {
    1.0 / (1.0 + (freq / BROWN_POLE) * (freq / BROWN_POLE))
}

/// The brown prototype's power over the reference band, as [`PINK_POWER`] is the pink's:
/// `∫ 1 / (1 + (f / pole)²) df = pole · atan(f / pole)`.
fn brown_power() -> f64 {
    BROWN_POLE * libm::atan(REFERENCE_BAND / BROWN_POLE) / REFERENCE_RATE
}

/// The NES's noise register: 15 bits, shifted right, the new top bit the exclusive-or of bit 0
/// and bit 1 (32 767 steps before it repeats), or in short mode of bit 0 and bit 6 (93 steps).
/// (NESdev wiki, "APU Noise".)
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lfsr {
    state: u16,
    short: bool,
}

impl Lfsr {
    pub(crate) const LONG_PERIOD: u64 = 32767;
    pub(crate) const SHORT_PERIOD: u64 = 93;

    /// Seeded non-zero (zero is the register's one dead state). Every non-zero state is on the
    /// long mode's one cycle, so the seed picks any of them. Short mode has cycles of 93 and of
    /// 31 steps, depending on where the register stands; the seed picks a place on the 93-step
    /// cycle that the console's power-on state (1) is on.
    pub(crate) fn new(seed: u64, short: bool) -> Lfsr {
        if short {
            let mut lfsr = Lfsr { state: 1, short };
            for _ in 0..seed % Lfsr::SHORT_PERIOD {
                lfsr.shift();
            }
            lfsr
        } else {
            Lfsr {
                state: (seed % Lfsr::LONG_PERIOD) as u16 + 1,
                short,
            }
        }
    }

    pub(crate) fn shift(&mut self) {
        let other = if self.short { 6 } else { 1 };
        let feedback = (self.state ^ (self.state >> other)) & 1;
        self.state = (self.state >> 1) | (feedback << 14);
    }

    /// The register's output bit.
    pub(crate) fn bit(&self) -> bool {
        self.state & 1 == 1
    }

    #[cfg(test)]
    pub(crate) fn state(&self) -> u16 {
        self.state
    }
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    White,
    Shaped,
    Lfsr,
}

/// One layer's noise: a sequence of values, one for each call of [`Noise::next`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct Noise {
    kind: Kind,
    rng: Rng,
    /// What a uniform draw is multiplied by (white), or the shaper's output (pink, brown).
    scale: f64,
    /// What the draw is multiplied by on its way into the shaper.
    drive: f64,
    shaper: Shaper,
    lfsr: Lfsr,
}

/// What a uniform draw ([`Rng::unit`]) is multiplied by for white of power one half over the
/// reference band, whatever the rate: the same power in every hertz on every device.
pub(crate) fn white_scale(rate: f64) -> f64 {
    UNIT_VARIANCE * libm::sqrt(0.5 * rate / REFERENCE_RATE)
}

/// Seconds a shaped noise runs before its first value is used: its slowest corner is 10 Hz, and
/// a filter started from nothing would be short of its lows for the first tens of milliseconds
/// of every sound.
const WARM_UP: f64 = 0.05;

impl Noise {
    /// `wave`'s noise on a device at `rate`. `clocked` is whether the layer has a `freq`: a
    /// clocked `white` is drawn at a sine's RMS, since its band is its clock's, not the device's.
    pub(crate) fn new(wave: Wave, rate: f64, clocked: bool, mut rng: Rng) -> Noise {
        let white = white_scale(rate);
        let through = Shaper {
            sections: [Section::THROUGH; Shaper::SECTIONS],
        };
        let lfsr_seed = rng.next();
        let mut noise = Noise {
            kind: Kind::White,
            rng,
            scale: if clocked {
                UNIT_VARIANCE * FRAC_1_SQRT_2
            } else {
                white
            },
            drive: white,
            shaper: through,
            lfsr: Lfsr::new(lfsr_seed, wave == Wave::LfsrShort),
        };
        match wave {
            Wave::Pink => {
                noise.kind = Kind::Shaped;
                noise.shaper = Shaper::pink(rate);
                noise.scale = libm::sqrt(0.5 / PINK_POWER);
            }
            Wave::Brown => {
                noise.kind = Kind::Shaped;
                noise.shaper = Shaper::brown(rate);
                noise.scale = libm::sqrt(0.5 / brown_power());
            }
            Wave::Lfsr | Wave::LfsrShort => noise.kind = Kind::Lfsr,
            _ => {}
        }
        if matches!(noise.kind, Kind::Shaped) {
            for _ in 0..(WARM_UP * rate) as u32 {
                noise.next();
            }
        }
        noise
    }

    /// Whether the noise is a process that runs every sample (pink, brown), which a clock takes
    /// values from, as opposed to one that makes a value only when asked.
    pub(crate) fn runs(&self) -> bool {
        matches!(self.kind, Kind::Shaped)
    }

    pub(crate) fn next(&mut self) -> f64 {
        match self.kind {
            Kind::White => self.scale * self.rng.unit(),
            Kind::Shaped => self.scale * self.shaper.run(self.drive * self.rng.unit()),
            Kind::Lfsr => {
                self.lfsr.shift();
                if self.lfsr.bit() {
                    FRAC_1_SQRT_2
                } else {
                    -FRAC_1_SQRT_2
                }
            }
        }
    }
}

/// One whole turn of a 32-bit phase.
pub(crate) const TURN: f64 = 4_294_967_296.0;

/// A clock's value, held between its ticks, with each step from one value to the next
/// band-limited as a pulse's edges are (the same residual as `osc.rs`'s, over the same
/// `reach`, placed by where between two samples the tick falls): a clocked noise is a stepped
/// wave. The folded-over form is `crush_rate`, asked for.
///
/// The smoothing starts `reach` samples before a tick, so the value after it is asked for
/// then: on a 48 kHz device, in the sample the tick falls after.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Held {
    phase: u32,
    current: f64,
    /// The value after the next tick, once its smoothing has begun.
    next: Option<f64>,
    /// The last tick, for the samples after it.
    last: Option<Tick>,
}

/// A tick behind the clock: the second half of its correction.
#[derive(Clone, Copy, Debug)]
struct Tick {
    height: f64,
    /// Where between its two samples it fell, 0 (on the first) to 1.
    place: f64,
    /// The smoothing's reach, in samples.
    reach: f64,
    /// Samples since the one it fell after.
    after: u32,
}

impl Held {
    /// Holding `first`, with the clock `phase` of a turn into its tick.
    pub(crate) fn new(first: f64, phase: u32) -> Held {
        Held {
            phase,
            current: first,
            next: None,
            last: None,
        }
    }

    /// This sample's value, with the clock advancing `step` ticks over the sample that follows
    /// (at most one: a clock faster than the device ticks once a sample), and each step
    /// smoothed over `reach` samples either side of it (at least 1: `osc::reach`). `next` is
    /// asked for the value after the next tick when its smoothing begins.
    pub(crate) fn sample(&mut self, step: f64, reach: f64, next: impl FnOnce() -> f64) -> f64 {
        let mut post = 0.0;
        if let Some(tick) = &mut self.last {
            tick.after += 1;
            let share = (tick.reach - f64::from(tick.after) + tick.place) / tick.reach;
            if share > 0.0 {
                post = -tick.height * share * share / 2.0;
            } else {
                self.last = None;
            }
        }
        let mut out = self.current + post;
        // A saturating cast: a step of one turn or more is a turn less one part in 2³².
        let advance = (step * TURN) as u32;
        let (phase, ticked) = self.phase.overflowing_add(advance);
        // How many samples ahead the next tick falls, at the clock's pace now.
        let ahead = (TURN - f64::from(self.phase)) / f64::from(advance);
        if ticked || ahead < reach {
            let fresh = *self.next.get_or_insert_with(next);
            let height = fresh - self.current;
            let before = 1.0 - ahead / reach;
            out += height * before * before / 2.0;
            if ticked {
                self.last = Some(Tick {
                    height,
                    place: ahead,
                    reach,
                    after: 0,
                });
                self.current = fresh;
                self.next = None;
            }
        }
        self.phase = phase;
        out
    }
}
