// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The synthesiser's noise probes (docs/design/audio.md §8.2; #2931 moved them here from
//! `ascmearc-synth`'s `noise_tests.rs`, `rate_tests.rs`, and `filter_tests.rs`, which hold each
//! noise to its formula): a rendering of a random noise is one draw, so what it measures is held
//! to its target only over many. Each seed renders a one-layer sound through the voice, as the
//! game hears it, with the seed's noise; the sample is in decibels.

use super::{Probe, Unit};
use ascmearc_synth::stats::{HEARD, band_power};
use ascmearc_synth::{Curve, Layer, Move, Sound, Voice, Wave};

/// The rate the levels are measured at.
const RATE: u32 = 48000;

pub(super) fn probes() -> Vec<Probe> {
    let probe = |id: &str, sample: fn(u64) -> Option<f64>| Probe {
        id: id.into(),
        unit: Unit::Decibels,
        sample: Box::new(move |_, seed| sample(seed)),
    };
    vec![
        probe("noise_pink_level", |seed| level(Wave::Pink, seed)),
        probe("noise_brown_level", |seed| level(Wave::Brown, seed)),
        probe("noise_brown_onset", onset),
        probe("noise_pink_octaves", |seed| octaves(Wave::Pink, 0.0, seed)),
        probe("noise_brown_octaves", |seed| {
            octaves(Wave::Brown, 3.01, seed)
        }),
        probe("noise_clocked_level", clocked),
        probe("noise_white_heard_every_rate", heard_every_rate),
        probe("filter_sweep_peak", sweep_peak),
    ]
}

/// A layer at full for `hold` seconds, after a millisecond's attack.
fn steady(wave: Wave, freq: Option<f64>, hold: f64) -> Layer {
    let mut layer = Layer::new(wave);
    layer.freq = freq.map(Move::fixed);
    layer.attack = 0.001;
    layer.hold = hold;
    layer.decay = 0.002;
    layer.curve = Curve::Linear;
    layer
}

/// `layer` alone, rendered through the voice at `rate` with the noise of `seed`.
fn render(layer: Layer, rate: u32, seed: u64) -> Option<Vec<f32>> {
    let mut voice = Voice::new(&Sound::new("noise", vec![layer]), rate, seed).ok()?;
    let mut out = vec![0.0; voice.samples()];
    voice.render(&mut out);
    Some(out)
}

/// The samples of a [`steady`] layer's hold at `rate`: the part at full.
fn held(samples: &[f32], rate: u32, hold: f64) -> &[f32] {
    let from = (0.001 * f64::from(rate)) as usize + 1;
    let to = ((0.001 + hold) * f64::from(rate)) as usize;
    &samples[from..to.min(samples.len())]
}

fn decibels(power_ratio: f64) -> f64 {
    10.0 * power_ratio.log10()
}

/// The decibels of `samples`' power against a full-scale sine's (one half).
fn against_a_sine(samples: &[f32]) -> f64 {
    let squares: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    decibels(squares / samples.len() as f64 / 0.5)
}

/// Four seconds of full-band `wave` against a sine: a full-band noise is made as loud as one.
fn level(wave: Wave, seed: u64) -> Option<f64> {
    let samples = render(steady(wave, None, 3.9), RATE, seed)?;
    Some(against_a_sine(held(&samples, RATE, 3.9)))
}

/// The first 30 ms of brown against a sine: its filter is run in before the first sample, so it
/// starts near its level, not with the slow swell of a filter started from nothing (about 10 dB
/// down). Thirty milliseconds cannot hold brown's lows whole, so it reads low.
fn onset(seed: u64) -> Option<f64> {
    let samples = render(steady(Wave::Brown, None, 0.03), RATE, seed)?;
    Some(against_a_sine(held(&samples, RATE, 0.03)))
}

/// Four seconds of `wave` in octave bands from 160 Hz to 10 kHz, against the band from 80 to
/// 160 Hz less `fall` decibels an octave (pink holds the same power in every octave, brown
/// halves it): the farthest any octave is from that line.
fn octaves(wave: Wave, fall: f64, seed: u64) -> Option<f64> {
    let samples = render(steady(wave, None, 3.9), RATE, seed)?;
    let samples = held(&samples, RATE, 3.9);
    let first = band_power(samples, RATE, 80.0, 160.0);
    let off = (1..7).map(|octave| {
        let low = 80.0 * 2.0_f64.powi(octave);
        let power = band_power(samples, RATE, low, 2.0 * low);
        (decibels(power / first) + fall * f64::from(octave)).abs()
    });
    Some(off.fold(0.0, f64::max))
}

/// A clocked white and the two shift registers, at 200 Hz, 3 kHz and 16 kHz clocks, each a
/// second, against a sine: the farthest of the nine. The band limit takes what the steps hold
/// above half the rate, and the short register's 93 steps are not evenly ones and zeros.
fn clocked(seed: u64) -> Option<f64> {
    let mut farthest: f64 = 0.0;
    for clock in [200.0, 3000.0, 16000.0] {
        for wave in [Wave::White, Wave::Lfsr, Wave::LfsrShort] {
            let samples = render(steady(wave, Some(clock), 1.0), RATE, seed)?;
            farthest = farthest.max(against_a_sine(held(&samples, RATE, 1.0)).abs());
        }
    }
    Some(farthest)
}

/// A second of full-band white heard (20 Hz to 20 kHz) at 44.1 and 96 kHz against 48 kHz: the
/// farther of the two. White has the same power in every hertz at every rate, so the band
/// that is heard holds the same power whatever the device.
fn heard_every_rate(seed: u64) -> Option<f64> {
    let heard = |rate| {
        let samples = render(steady(Wave::White, None, 1.0), rate, seed)?;
        Some(band_power(held(&samples, rate, 1.0), rate, 20.0, HEARD))
    };
    let at_48 = heard(RATE)?;
    let mut farthest: f64 = 0.0;
    for rate in [44100, 96000] {
        farthest = farthest.max(decibels(heard(rate)? / at_48).abs());
    }
    Some(farthest)
}

/// The worst the vocabulary can ask of a low-pass: Q 8, its corner swept over the whole range
/// sixty times a second (and back in one sample at each repeat), on four seconds of white: its
/// peak, in decibels of full scale. A filter that came apart under the moving corner would run
/// away (the test held the bare filter under 20, 26 dB).
fn sweep_peak(seed: u64) -> Option<f64> {
    let mut layer = steady(Wave::White, None, 4.0);
    layer.lowpass = Some(Move::new(20.0, 20000.0));
    layer.resonance = Some(8.0);
    layer.repeat = Some(60.0);
    let samples = render(layer, RATE, seed)?;
    let peak = samples.iter().fold(0.0_f32, |m, &x| m.max(x.abs()));
    peak.is_finite().then(|| 20.0 * f64::from(peak).log10())
}
