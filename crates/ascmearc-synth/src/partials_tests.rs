//! A layer's bank of partials (`partials.rs`; docs/design/synth-orchestra/percussion.md): each
//! partial at its ratio and its level, falling at its pace, what is above 16 kHz dropped at
//! every rate, nothing subnormal, and a bank of one partial the plain wave to the bit.

use crate::check::{Problem, range};
use crate::loudness::Loudness;
use crate::partials::{Bank, SILENT, TOP_FROM, TOP_TO, top};
use crate::set::{Set, pack};
use crate::sound::{Jitter, Layer, Limits, MAX_PARTIALS, Move, Partial, Wave};
use crate::test_support::{decibels, dry, power_at, sound, steady};
use crate::validate;

/// A bank of `partials` on `wave` at `freq`, at full for `hold` seconds.
fn bank(wave: Wave, freq: f64, hold: f64, partials: &[Partial]) -> Layer {
    Layer {
        partials: partials.to_vec(),
        ..steady(wave, Some(freq), hold)
    }
}

/// A partial that does not fall.
fn ringing(ratio: f64, level: f64) -> Partial {
    Partial {
        ratio,
        level,
        attack: 0.0,
        decay: None,
    }
}

/// The samples of `samples` from `from` to `to` seconds, as `f64`.
fn span(samples: &[f32], rate: u32, from: f64, to: f64) -> Vec<f64> {
    let at = |time: f64| (time * f64::from(rate)) as usize;
    samples[at(from)..at(to)]
        .iter()
        .map(|&sample| f64::from(sample))
        .collect()
}

/// The frequency of the strongest of `power_at`'s probes within `share` of `near`, in steps
/// of a millionth, refined twice: where a partial rings.
fn peak(samples: &[f64], rate: f64, near: f64, share: f64) -> f64 {
    let mut centre = near;
    let mut width = share * near;
    for _ in 0..3 {
        let probes = (0..=40).map(|k| centre - width + 2.0 * width * f64::from(k) / 40.0);
        centre = probes
            .max_by(|&a, &b| power_at(samples, rate, a).total_cmp(&power_at(samples, rate, b)))
            .expect("a probe");
        width /= 10.0;
    }
    centre
}

/// The free bar's bending modes (an anvil's, a glockenspiel's) and a church bell's.
const BAR: [f64; 4] = [1.0, 2.756, 5.404, 8.933];
const BELL: [f64; 6] = [0.5, 1.0, 1.2, 1.5, 2.0, 2.5];

#[test]
fn each_partial_rings_at_its_ratio_of_the_pitch() {
    // F5 under the bar's ratios, A3 under the bell's: each partial within a hundredth of a
    // percent of where its ratio puts it, at every rate.
    for (pitch, ratios) in [(698.456, &BAR[..]), (220.0, &BELL[..])] {
        let partials: Vec<Partial> = ratios.iter().map(|&ratio| ringing(ratio, 0.0)).collect();
        let layer = bank(Wave::Sine, pitch, 0.5, &partials);
        for rate in [44100, 48000, 96000] {
            let samples = dry(&sound([layer.clone()]), rate, 0).expect("it renders");
            let held = span(&samples, rate, 0.01, 0.49);
            for &ratio in ratios {
                let wanted = pitch * ratio;
                let found = peak(&held, f64::from(rate), wanted, 0.002);
                assert!(
                    (found / wanted - 1.0).abs() < 1e-4,
                    "{ratio} of {pitch} Hz at {rate}: {found:.3} Hz, not {wanted:.3}"
                );
            }
        }
    }
}

#[test]
fn the_partials_follow_the_pitch_and_a_notes_transposition() {
    // A bank on a pitch a fifth up has every partial a fifth up.
    let partials = [ringing(1.0, 0.0), ringing(2.756, 0.0)];
    let high = Layer {
        freq: Some(Move::fixed(600.0)),
        ..bank(Wave::Sine, 400.0, 0.5, &partials)
    };
    let samples = dry(&sound([high]), 48000, 0).expect("it renders");
    let held = span(&samples, 48000, 0.01, 0.49);
    let found = peak(&held, 48000.0, 600.0 * 2.756, 0.002);
    assert!((found / (600.0 * 2.756) - 1.0).abs() < 1e-4, "{found}");
}

#[test]
fn each_partial_is_at_its_level_and_the_bank_at_a_sines() {
    // Two partials 6 dB apart: their powers are 6 dB apart, and add up to a full-scale sine's.
    let layer = bank(
        Wave::Sine,
        500.0,
        0.5,
        &[ringing(1.0, 0.0), ringing(2.31, -6.0)],
    );
    let samples = dry(&sound([layer]), 48000, 0).expect("it renders");
    let held = span(&samples, 48000, 0.01, 0.49);
    let first = power_at(&held, 48000.0, 500.0);
    let second = power_at(&held, 48000.0, 1155.0);
    assert!((decibels(first / second) - 6.0).abs() < 0.05);
    let mean_square = held.iter().map(|x| x * x).sum::<f64>() / held.len() as f64;
    assert!((decibels(mean_square / 0.5)).abs() < 0.05, "{mean_square}");
}

#[test]
fn each_partial_falls_60_db_in_its_decay() {
    // One partial falling in 2 s and one that does not, on a layer held for 1.5 s: between
    // 0.25 s and 1.25 s the first falls 30 dB and the second not at all, at every rate.
    let partials = [Partial::new(1.0, 2.0), ringing(3.17, 0.0)];
    let layer = bank(Wave::Sine, 440.0, 1.5, &partials);
    for rate in [44100, 48000, 96000, 192_000] {
        let samples = dry(&sound([layer.clone()]), rate, 0).expect("it renders");
        let early = span(&samples, rate, 0.2, 0.3);
        let late = span(&samples, rate, 1.2, 1.3);
        let r = f64::from(rate);
        let fell = decibels(power_at(&late, r, 440.0) / power_at(&early, r, 440.0));
        let stayed = decibels(power_at(&late, r, 1394.8) / power_at(&early, r, 1394.8));
        assert!((fell + 30.0).abs() < 0.05, "at {rate}: {fell:.3} dB");
        assert!(stayed.abs() < 0.05, "at {rate}: {stayed:.3} dB");
    }
}

#[test]
fn a_partials_attack_is_a_straight_rise() {
    // A partial rising over 0.4 s: a tenth of the way up at 0.04 s, half at 0.2 s.
    let rise = Partial {
        ratio: 1.0,
        level: 0.0,
        attack: 0.4,
        decay: None,
    };
    // At a moment, a quarter of a cycle on from phase 0, the sine is at its peak: the rise.
    let step = 1000.0 / 48000.0;
    for (time, wanted) in [(0.04, 0.1), (0.2, 0.5), (0.4, 1.0), (1.0, 1.0)] {
        let mut bank = Bank::new(&[rise], 1.0, 48000.0).expect("a bank");
        bank.start(time, 0.0);
        let mut value = 0.0;
        for _ in 0..=12 {
            value = bank.sample(time, step, 48000.0, Wave::Sine, 0.5);
        }
        assert!((value - wanted).abs() < 1e-9, "at {time} s: {value}");
    }
}

#[test]
fn a_partial_above_16_khz_is_dropped_at_every_rate() {
    // A partial at 18 kHz is silent and one at 15 kHz is not, at every rate that carries the
    // band; a partial at 25 kHz folds back nowhere, not even at 44.1 kHz (to 19.1 kHz) or at
    // 48 kHz (to 23 kHz).
    let partials = [
        ringing(1.0, 0.0),
        ringing(15.0, 0.0),
        ringing(18.0, 0.0),
        ringing(25.0, 0.0),
    ];
    let layer = bank(Wave::Sine, 1000.0, 0.3, &partials);
    for rate in [44100, 48000, 96000, 192_000] {
        let samples = dry(&sound([layer.clone()]), rate, 0).expect("it renders");
        let held = span(&samples, rate, 0.01, 0.29);
        let r = f64::from(rate);
        let kept = power_at(&held, r, 15000.0);
        assert!((decibels(kept / power_at(&held, r, 1000.0))).abs() < 0.1);
        for freq in [18000.0, 19100.0, 23000.0] {
            if freq < r / 2.0 {
                let gone = decibels(power_at(&held, r, freq) / kept);
                assert!(gone < -100.0, "{freq} Hz at {rate}: {gone:.1} dB");
            }
        }
    }
    assert_eq!(top(TOP_FROM), 1.0);
    assert_eq!(top((TOP_FROM + TOP_TO) / 2.0), 0.5);
    assert_eq!(top(TOP_TO), 0.0);
}

#[test]
fn a_bank_of_one_partial_is_the_plain_wave_to_the_bit() {
    // The bank's own path, at a ratio of 1 and full level: the same samples as the wave alone,
    // for every pitched wave, its pitch moving.
    for wave in [Wave::Sine, Wave::Triangle, Wave::Saw, Wave::Pulse] {
        let plain = Layer {
            freq: Some(Move::new(300.0, 1200.0)),
            duty: (wave == Wave::Pulse).then_some(Move::new(0.2, 0.6)),
            ..steady(wave, None, 0.2)
        };
        let one = Layer {
            partials: vec![ringing(1.0, 0.0)],
            ..plain.clone()
        };
        for rate in [8000, 44100, 96000] {
            let a = dry(&sound([plain.clone()]), rate, 0).expect("it renders");
            let b = dry(&sound([one.clone()]), rate, 0).expect("it renders");
            let same = a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits());
            assert!(same, "{wave:?} at {rate}");
        }
    }
}

#[test]
fn a_falling_partial_stops_at_exactly_zero_and_never_goes_subnormal() {
    let partials = [Partial::new(1.0, 0.01), Partial::new(2.0, 0.3)];
    for rate in [8000.0, 48000.0, 768_000.0] {
        let mut bank = Bank::new(&partials, 1.0, rate).expect("a bank");
        bank.start(0.0, 0.0);
        let step = 440.0 / rate;
        let mut silent = false;
        for n in 0..(2.0 * rate) as u64 {
            let value = bank.sample(n as f64 / rate, step, rate, Wave::Sine, 0.5);
            assert!(!value.is_subnormal(), "sample {n} at {rate}");
            for gain in bank.gains() {
                assert!(gain == 0.0 || gain >= SILENT, "{gain:e} at {rate}");
            }
            silent = bank.gains().all(|gain| gain == 0.0);
            if silent {
                // From the next sample on, exactly nothing.
                let after = bank.sample((n + 1) as f64 / rate, step, rate, Wave::Sine, 0.5);
                assert_eq!(after.to_bits(), 0.0_f64.to_bits());
                break;
            }
        }
        assert!(silent, "at {rate}: both partials died within 2 s");
    }
}

#[test]
fn a_slots_jitter_stretches_the_partials_times() {
    // At `jitter.time` 0.5 a slot can be half as long again: a partial's decay of 25 s becomes
    // 37.5, out of range; an attack of 3 s becomes 4.5.
    let mut layer = Layer {
        decay: 0.5,
        ..bank(Wave::Sine, 440.0, 0.5, &[Partial::new(1.0, 25.0)])
    };
    let mut jittery = sound([layer.clone()]);
    jittery.variations = 2;
    jittery.jitter = Some(Jitter {
        pitch: 0.0,
        time: 0.5,
        filter: 0.0,
        gain: 0.0,
    });
    assert_eq!(validate(&sound([layer.clone()]), &Limits::DEFAULT), Ok(()));
    let error = validate(&jittery, &Limits::DEFAULT).expect_err("refused");
    assert_eq!(error.field, "partials.decay");
    assert!(matches!(error.problem, Problem::Jittered { .. }));
    layer.partials[0] = Partial {
        attack: 3.0,
        ..Partial::new(1.0, 5.0)
    };
    jittery.layers[0] = layer;
    let error = validate(&jittery, &Limits::DEFAULT).expect_err("refused");
    assert_eq!(error.field, "partials.attack");
}

#[test]
fn a_bank_that_is_not_the_vocabulary_is_refused() {
    let refused = |layer: Layer| {
        let error = validate(&sound([layer]), &Limits::DEFAULT).expect_err("refused");
        (error.field, error.problem)
    };
    // A noise has no pitch to take a ratio of.
    let noise = Layer {
        partials: vec![ringing(1.0, 0.0)],
        ..Layer::new(Wave::White)
    };
    let (field, problem) = refused(noise);
    assert_eq!(field, "partials");
    assert!(matches!(problem, Problem::Needs { .. }));
    // Too many.
    let many = vec![ringing(1.0, 0.0); MAX_PARTIALS + 1];
    let (field, problem) = refused(bank(Wave::Sine, 440.0, 0.1, &many));
    assert_eq!(field, "partials");
    assert!(matches!(problem, Problem::Count { count: 17, .. }));
    assert!(
        validate(
            &sound([bank(Wave::Sine, 440.0, 0.1, &many[1..])]),
            &Limits::DEFAULT
        )
        .is_ok()
    );
    // Each number in its range.
    for (partial, named, wanted) in [
        (ringing(0.05, 0.0), "partials.ratio", range::PARTIAL_RATIO),
        (ringing(33.0, 0.0), "partials.ratio", range::PARTIAL_RATIO),
        (ringing(1.0, -61.0), "partials.level", range::PARTIAL_LEVEL),
        (ringing(1.0, 1.0), "partials.level", range::PARTIAL_LEVEL),
        (
            Partial::new(1.0, 0.0),
            "partials.decay",
            range::PARTIAL_DECAY,
        ),
        (
            Partial {
                attack: -0.1,
                ..ringing(1.0, 0.0)
            },
            "partials.attack",
            range::PARTIAL_ATTACK,
        ),
        (
            ringing(f64::NAN, 0.0),
            "partials.ratio",
            range::PARTIAL_RATIO,
        ),
    ] {
        let (field, problem) = refused(bank(Wave::Sine, 440.0, 0.1, &[partial]));
        assert_eq!(field, named);
        assert!(
            matches!(problem, Problem::OutOfRange { range, .. } if range == wanted),
            "{problem:?}"
        );
    }
}

#[test]
fn a_patch_of_partials_is_checked_as_one() {
    let mut patch = sound([bank(Wave::Sine, 440.0, 0.1, &[ringing(40.0, 0.0)])]);
    patch.root = Some(69);
    let error = crate::validate_patch(&patch, &crate::PatchLimits::DEFAULT).expect_err("refused");
    assert_eq!((error.layer, error.field), (Some(1), "partials.ratio"));
    patch.layers[0].partials[0].ratio = 4.0;
    assert_eq!(
        crate::validate_patch(&patch, &crate::PatchLimits::DEFAULT),
        Ok(())
    );
}

#[test]
fn the_partials_cross_the_seam_as_written() {
    let mut cymbal = sound([
        bank(
            Wave::Pulse,
            410.0,
            0.2,
            &[
                Partial::new(1.0, 2.0),
                Partial {
                    ratio: 1.483,
                    level: -3.0,
                    attack: 0.01,
                    decay: None,
                },
            ],
        ),
        Layer::new(Wave::White),
    ]);
    cymbal.id = "cymbal".to_owned();
    let sounds = vec![cymbal];
    let set = Set::read(&pack(&sounds, &Loudness::DEFAULT, &[])).expect("it reads back");
    assert_eq!(set.sounds, sounds);
}
