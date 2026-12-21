//! The closed formulas against their definitions: a pitch at a moment of a move, jumps,
//! vibrato, `repeat`, the speaker's divisors, and the envelope at its corners
//! (docs/design/audio.md §8.2).

use crate::control::{Duty, Envelope, PIT_HZ, Pitch, pit};
use crate::sound::{Curve, Jump, Layer, Move, Tremolo, Vibrato, Wave};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

fn pitch(layer: &Layer) -> Pitch {
    Pitch::new(layer, layer.freq.as_ref().expect("the layer has a pitch"))
}

/// A layer one second long: a 0.1 s attack, 0.5 s at full, a 0.4 s fall.
fn layer() -> Layer {
    Layer {
        attack: 0.1,
        hold: 0.5,
        decay: 0.4,
        ..Layer::new(Wave::Saw)
    }
}

#[test]
fn the_speakers_pitch_is_the_timer_over_the_nearest_whole_divisor() {
    // The design's beep: 880 Hz is divisor 1356, 879.9 Hz.
    assert_eq!(pit(880.0), PIT_HZ / 1356.0);
    assert!((pit(880.0) - 879.93).abs() < 0.01);
    assert_eq!(pit(1760.0), PIT_HZ / 678.0);
    assert_eq!(pit(110.0), PIT_HZ / 10847.0);
    // The lowest pitch of the vocabulary fits the timer's 16 bits; the highest is coarse.
    assert_eq!(pit(20.0), PIT_HZ / 59659.0);
    assert_eq!(pit(16000.0), PIT_HZ / 75.0);
    // Every divisor is its own nearest.
    for divisor in [2.0, 75.0, 1356.0, 65535.0] {
        assert_eq!(pit(PIT_HZ / divisor), PIT_HZ / divisor);
    }
}

#[test]
fn a_move_in_hertz_is_a_straight_line_in_octaves_and_then_holds() {
    let whole = Layer {
        freq: Some(Move::new(100.0, 400.0)),
        ..layer()
    };
    let whole = pitch(&whole);
    assert_eq!(whole.at(0.0), 100.0);
    assert!(close(whole.at(0.25), 100.0 * 2.0_f64.sqrt()));
    assert!(close(whole.at(0.5), 200.0));
    assert!(close(whole.at(1.0), 400.0));

    let timed = Layer {
        freq: Some(Move::over(2400.0, 300.0, 0.3)),
        ..layer()
    };
    let timed = pitch(&timed);
    assert_eq!(timed.at(0.0), 2400.0);
    assert!(close(timed.at(0.1), 1200.0));
    assert!(close(timed.at(0.2), 600.0));
    assert!(close(timed.at(0.3), 300.0));
    assert!(close(timed.at(0.9), 300.0));
}

#[test]
fn a_move_never_leaves_its_two_ends() {
    let down = Layer {
        freq: Some(Move::over(2400.0, 300.0, 0.3)),
        ..layer()
    };
    let down = pitch(&down);
    for step in 0..=1000 {
        let freq = down.at(f64::from(step) / 1000.0);
        assert!(
            (300.0 - 1e-9..=2400.0).contains(&freq),
            "{freq} at step {step}"
        );
    }
}

#[test]
fn a_jump_is_measured_from_the_pitch_not_from_the_jump_before() {
    let jumps = vec![
        Jump {
            at: 0.25,
            semitones: 12.0,
        },
        Jump {
            at: 0.5,
            semitones: -12.0,
        },
        Jump {
            at: 0.75,
            semitones: 7.0,
        },
    ];
    let layer = Layer {
        freq: Some(Move::fixed(440.0)),
        jumps,
        ..layer()
    };
    let pitch = pitch(&layer);
    assert_eq!(pitch.at(0.0), 440.0);
    assert_eq!(pitch.at(0.249), 440.0);
    assert!(close(pitch.at(0.25), 880.0));
    assert!(close(pitch.at(0.499), 880.0));
    assert!(close(pitch.at(0.5), 220.0));
    assert!(close(pitch.at(0.8), 440.0 * 2.0_f64.powf(7.0 / 12.0)));
}

#[test]
fn vibrato_starts_level_and_swings_by_its_depth() {
    let vibrato = Vibrato {
        depth: 2.0,
        rate: 5.0,
        after: 0.2,
    };
    let layer = Layer {
        freq: Some(Move::fixed(1000.0)),
        vibrato: Some(vibrato),
        ..layer()
    };
    let pitch = pitch(&layer);
    assert_eq!(pitch.at(0.1), 1000.0);
    assert_eq!(pitch.at(0.2), 1000.0);
    // A quarter of a swing in it is at the top, three quarters at the bottom.
    assert!(close(pitch.at(0.25), 1000.0 * 2.0_f64.powf(2.0 / 12.0)));
    assert!(close(pitch.at(0.35), 1000.0 * 2.0_f64.powf(-2.0 / 12.0)));
    assert!((pitch.at(0.3) - 1000.0).abs() < 1e-6);
}

#[test]
fn a_vibrato_hours_in_still_swings_by_its_depth() {
    let vibrato = Vibrato {
        depth: 2.0,
        rate: 5.0,
        after: 0.2,
    };
    let layer = Layer {
        freq: Some(Move::fixed(1000.0)),
        vibrato: Some(vibrato),
        hold: 4.0 * 3600.0,
        ..layer()
    };
    let pitch = pitch(&layer);
    // Three hours of whole swings in, a quarter and three quarters of one more.
    let hours = 0.2 + 3.0 * 3600.0;
    assert!(close(
        pitch.at(hours + 0.05),
        1000.0 * 2.0_f64.powf(2.0 / 12.0)
    ));
    assert!(close(
        pitch.at(hours + 0.15),
        1000.0 * 2.0_f64.powf(-2.0 / 12.0)
    ));
}

#[test]
fn a_pitch_kept_from_sample_to_sample_is_the_pitch_worked_afresh() {
    // A move, a jump after it, then a vibrato, all started over by `repeat`: times through
    // each, in order and back, with the pitch settled between them.
    let layer = Layer {
        freq: Some(Move {
            from: 300.0,
            to: 600.0,
            over: Some(0.1),
        }),
        jumps: vec![Jump {
            at: 0.2,
            semitones: 3.0,
        }],
        vibrato: Some(Vibrato {
            depth: 0.5,
            rate: 6.0,
            after: 0.6,
        }),
        repeat: Some(1.25),
        ..layer()
    };
    let mut kept = pitch(&layer);
    let times = (0..2000)
        .map(|k| f64::from(k) / 2000.0)
        .chain([0.15, 0.05, 0.3, 0.0, 0.7, 0.3]);
    for time in times {
        let fresh = pitch(&layer).scaled(time, 1.5);
        assert_eq!(
            kept.scaled(time, 1.5).to_bits(),
            fresh.to_bits(),
            "at {time}"
        );
    }
}

#[test]
fn repeat_starts_the_moves_and_the_jumps_over() {
    let layer = Layer {
        freq: Some(Move::new(800.0, 200.0)),
        jumps: vec![Jump {
            at: 0.03,
            semitones: 12.0,
        }],
        repeat: Some(25.0),
        ..layer()
    };
    let pitch = pitch(&layer);
    // A move with no `over` takes one repeat: 40 ms.
    assert_eq!(pitch.at(0.0), 800.0);
    assert!(close(pitch.at(0.02), 400.0));
    assert!(close(
        pitch.at(0.035),
        800.0 * 2.0_f64.powf(-2.0 * 0.035 / 0.04) * 2.0
    ));
    for cycle in 1..20 {
        let start = f64::from(cycle) * 0.04;
        assert!(
            (pitch.at(start + 0.02) - 400.0).abs() < 1e-6,
            "cycle {cycle}"
        );
        assert!(
            (pitch.at(start + 0.001) - pitch.at(0.001)).abs() < 1e-6,
            "cycle {cycle}"
        );
    }
}

#[test]
fn the_speaker_steps_a_slide() {
    let layer = Layer {
        freq: Some(Move::new(2400.0, 300.0)),
        pit: true,
        ..layer()
    };
    let pitch = pitch(&layer);
    for step in 0..=200 {
        let freq = pitch.at(f64::from(step) / 200.0);
        let divisor = PIT_HZ / freq;
        assert!(
            (divisor - divisor.round()).abs() < 1e-6,
            "{freq} is no pitch of the speaker"
        );
    }
    // Fine below, coarse above: around 2400 Hz one divisor is 4.8 Hz, around 300 Hz 0.08 Hz.
    assert_eq!(pitch.at(0.0), PIT_HZ / 497.0);
}

#[test]
fn a_duty_moves_in_a_straight_line() {
    let fixed = Duty::new(&Layer::new(Wave::Pulse));
    assert_eq!(fixed.at(0.3), 0.5);
    let layer = Layer {
        duty: Some(Move::new(0.2, 0.4)),
        ..layer()
    };
    let duty = Duty::new(&layer);
    assert_eq!(duty.at(0.0), 0.2);
    assert!(close(duty.at(0.5), 0.3));
    assert!(close(duty.at(1.0), 0.4));
}

#[test]
fn the_envelope_is_zero_at_both_ends_and_full_between() {
    for curve in [Curve::Exp, Curve::Linear] {
        let envelope = Envelope::new(&Layer { curve, ..layer() });
        assert_eq!(envelope.length(), 1.0);
        assert_eq!(envelope.shape(0.0), 0.0, "{curve:?}: the first moment");
        assert!(
            close(envelope.shape(0.05), 0.5),
            "{curve:?}: the attack is a straight rise"
        );
        assert_eq!(envelope.shape(0.1), 1.0);
        assert_eq!(envelope.shape(0.35), 1.0);
        assert_eq!(
            envelope.shape(0.6),
            1.0,
            "{curve:?}: the fall starts from full"
        );
        assert_eq!(envelope.shape(1.0), 0.0, "{curve:?}: the last moment");
        assert_eq!(envelope.shape(1.5), 0.0);
        let mut before = 1.0;
        for step in 1..=400 {
            let gain = envelope.shape(0.6 + f64::from(step) / 1000.0);
            assert!(
                (0.0..=before).contains(&gain),
                "{curve:?}: the fall rises at step {step}"
            );
            before = gain;
        }
    }
}

#[test]
fn the_fall_is_a_straight_line_or_sixty_decibels_to_exactly_zero() {
    let linear = Envelope::new(&Layer {
        curve: Curve::Linear,
        ..layer()
    });
    assert!(close(linear.shape(0.8), 0.5));
    let exp = Envelope::new(&Layer {
        curve: Curve::Exp,
        ..layer()
    });
    // (e^(−k u) − e^(−k)) / (1 − e^(−k)) with e^(−k) one thousandth: 60 dB, as the fall's table
    // and series have it, within their 1.2e-10.
    for step in 0..10_007 {
        let u = f64::from(step) / 10_007.0;
        let exact = (libm::pow(0.001, u) - 0.001) / 0.999;
        let gain = exp.shape(0.6 + 0.4 * u);
        let off = (gain - exact).abs();
        assert!(off < 2e-10, "at {u}: {gain} against {exact}");
    }
    // Just before the end it is where 60 dB down would be, less the floor: nearly nothing.
    assert!(exp.shape(0.9999) < 1e-5);
}

#[test]
fn tremolo_starts_at_full_and_dips_by_its_depth() {
    let tremolo = Tremolo {
        depth: 0.8,
        rate: 10.0,
    };
    let envelope = Envelope::new(&Layer {
        tremolo: Some(tremolo),
        ..layer()
    });
    assert!(close(envelope.gain(0.2), 1.0), "a whole swing in: full");
    assert!(
        close(envelope.gain(0.25), 0.2),
        "half a swing in: down by the depth"
    );
    assert!(close(envelope.gain(0.225), 0.6));
}

#[test]
fn the_level_is_decibels() {
    let full = Envelope::new(&layer());
    assert_eq!((full.gain(0.3), full.level()), (1.0, 1.0));
    let quiet = Envelope::new(&Layer {
        level: -20.0,
        ..layer()
    });
    assert!(close(quiet.level(), 0.1));
    // The level is not in the gain that shapes the oscillator: it is applied after the
    // layer's stages, where the layers are added.
    assert_eq!(quiet.gain(0.3), 1.0);
    let quieter = Envelope::new(&Layer {
        level: -6.0,
        ..layer()
    });
    assert!(close(quieter.level(), 10.0_f64.powf(-0.3)));
}
