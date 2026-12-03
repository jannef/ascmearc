//! The loader's refusals: one number outside its range is refused with its field named
//! (docs/design/audio.md §8.2).

use crate::check::{Error, MAX_JUMPS, Problem, range, validate, validate_rate};
use crate::sound::{Jump, Layer, Limits, Move, Tremolo, Vibrato, Wave};
use crate::test_support::dry as render;
use crate::test_support::sound;
use crate::voice::Voice;

/// A layer that uses every field, each well inside its range.
fn full() -> Layer {
    Layer {
        freq: Some(Move::over(400.0, 800.0, 0.1)),
        duty: Some(Move::over(0.2, 0.4, 0.1)),
        pit: true,
        jumps: vec![
            Jump {
                at: 0.05,
                semitones: 7.0,
            },
            Jump {
                at: 0.1,
                semitones: -5.0,
            },
        ],
        vibrato: Some(Vibrato {
            depth: 1.0,
            rate: 8.0,
            after: 0.02,
        }),
        at: 0.1,
        attack: 0.01,
        hold: 0.1,
        decay: 0.2,
        tremolo: Some(Tremolo {
            depth: 0.5,
            rate: 12.0,
        }),
        level: -6.0,
        ..Layer::new(Wave::Pulse)
    }
}

fn refusal(layer: Layer) -> Error {
    validate(&sound([layer]), &crate::test_support::LIMITS).expect_err("the layer is refused")
}

fn vibrato(layer: &mut Layer) -> &mut Vibrato {
    layer.vibrato.as_mut().expect("the layer has a vibrato")
}

fn tremolo(layer: &mut Layer) -> &mut Tremolo {
    layer.tremolo.as_mut().expect("the layer has a tremolo")
}

fn freq(layer: &mut Layer) -> &mut Move {
    layer.freq.as_mut().expect("the layer has a pitch")
}

fn duty(layer: &mut Layer) -> &mut Move {
    layer.duty.as_mut().expect("the layer has a duty")
}

trait Verdict {
    /// Accepted, or refused for another field than `field`.
    fn is_ok_and_not(&self, field: &str) -> bool;
}

impl Verdict for Result<(), Error> {
    fn is_ok_and_not(&self, field: &str) -> bool {
        self.as_ref()
            .map_or_else(|error| error.field != field, |()| true)
    }
}

#[test]
fn the_full_layer_is_accepted() {
    assert_eq!(
        validate(&sound([full()]), &crate::test_support::LIMITS),
        Ok(())
    );
}

/// Every numeric field, the range it must be in, and how to set it.
type Field = (&'static str, crate::check::Range, fn(&mut Layer, f64));

const FIELDS: &[Field] = &[
    ("freq.from", range::FREQ, |layer, value| {
        freq(layer).from = value
    }),
    ("freq.to", range::FREQ, |layer, value| {
        freq(layer).to = value
    }),
    ("freq.over", range::OVER, |layer, value| {
        freq(layer).over = Some(value)
    }),
    ("duty.from", range::DUTY, |layer, value| {
        duty(layer).from = value
    }),
    ("duty.to", range::DUTY, |layer, value| {
        duty(layer).to = value
    }),
    ("duty.over", range::OVER, |layer, value| {
        duty(layer).over = Some(value)
    }),
    ("jumps.semitones", range::JUMP, |layer, value| {
        layer.jumps[1].semitones = value
    }),
    ("vibrato.depth", range::VIBRATO_DEPTH, |layer, value| {
        vibrato(layer).depth = value
    }),
    ("vibrato.rate", range::VIBRATO_RATE, |layer, value| {
        vibrato(layer).rate = value
    }),
    ("vibrato.after", range::VIBRATO_AFTER, |layer, value| {
        vibrato(layer).after = value
    }),
    ("repeat", range::REPEAT, |layer, value| {
        // Nothing else of the layer may be what a short repeat refuses.
        freq(layer).over = None;
        duty(layer).over = None;
        layer.jumps.clear();
        layer.repeat = Some(value);
    }),
    ("at", range::AT, |layer, value| layer.at = value),
    ("attack", range::ATTACK, |layer, value| layer.attack = value),
    ("hold", range::HOLD, |layer, value| layer.hold = value),
    ("decay", range::DECAY, |layer, value| layer.decay = value),
    ("tremolo.depth", range::TREMOLO_DEPTH, |layer, value| {
        tremolo(layer).depth = value
    }),
    ("tremolo.rate", range::TREMOLO_RATE, |layer, value| {
        tremolo(layer).rate = value
    }),
    ("level", range::LEVEL, |layer, value| layer.level = value),
];

#[test]
fn a_number_outside_its_range_is_refused_with_its_field_named() {
    for &(field, range, set) in FIELDS {
        let span = range.max - range.min;
        for value in [
            range.min - span * 1e-6 - 1e-9,
            range.max + span * 1e-6,
            f64::NAN,
            f64::INFINITY,
        ] {
            let mut layer = full();
            // Far from the edges the pitch can reach, so a jump's own range is what refuses it.
            freq(&mut layer).from = 300.0;
            freq(&mut layer).to = 300.0;
            freq(&mut layer).over = Some(0.1);
            set(&mut layer, value);
            let error = refusal(layer);
            assert_eq!(error.field, field, "{field} = {value}: {error}");
            assert_eq!(error.layer, Some(1));
            assert!(
                matches!(error.problem, Problem::OutOfRange { .. }),
                "{field} = {value}: {error}"
            );
        }
        for value in [range.min, range.max] {
            let mut layer = full();
            freq(&mut layer).from = 300.0;
            freq(&mut layer).to = 300.0;
            freq(&mut layer).over = Some(0.1);
            // The sound's own length is not this test's: a long stage alone is fine.
            layer.at = 0.0;
            layer.hold = 0.0;
            set(&mut layer, value);
            let result = validate(&sound([layer]), &Limits::CEILING);
            // An end of a range may still be refused for what it combines into (a jump of
            // four octaves from 300 Hz), under another field's name.
            let fine = result.is_ok_and_not(field);
            assert!(fine, "{field} = {value} is inside its range: {result:?}");
        }
    }
}

#[test]
fn a_plain_number_is_named_without_an_end() {
    let mut layer = full();
    layer.freq = Some(Move::fixed(5.0));
    assert_eq!(refusal(layer).field, "freq");
    let mut layer = full();
    layer.duty = Some(Move::fixed(0.99));
    assert_eq!(refusal(layer).field, "duty");
}

#[test]
fn the_extremes_a_pitch_can_reach_are_checked() {
    // 12 kHz is a pitch; an octave above it is not, by a jump or by a vibrato.
    let mut layer = full();
    layer.freq = Some(Move::fixed(12000.0));
    layer.jumps = vec![Jump {
        at: 0.05,
        semitones: 12.0,
    }];
    layer.vibrato = None;
    let error = refusal(layer);
    assert_eq!(error.field, "freq");
    assert!(matches!(error.problem, Problem::Reaches { value, .. } if value > 23999.0));

    let mut layer = full();
    layer.freq = Some(Move::new(30.0, 60.0));
    layer.jumps.clear();
    layer.vibrato = Some(Vibrato {
        depth: 9.0,
        rate: 5.0,
        after: 0.0,
    });
    let error = refusal(layer);
    assert!(matches!(error.problem, Problem::Reaches { value, .. } if value < 20.0));

    // The ends of the range themselves are pitches.
    for edge in [20.0, 16000.0] {
        let mut layer = full();
        layer.freq = Some(Move::fixed(edge));
        layer.jumps.clear();
        layer.vibrato = None;
        assert_eq!(
            validate(&sound([layer]), &crate::test_support::LIMITS),
            Ok(())
        );
    }
}

#[test]
fn a_field_that_means_nothing_where_it_stands_is_refused() {
    let mut saw = full();
    saw.wave = Wave::Saw;
    assert_eq!(refusal(saw).field, "duty");

    for wave in [
        Wave::Sine,
        Wave::Triangle,
        Wave::Saw,
        Wave::Pulse,
        Wave::Lfsr,
        Wave::LfsrShort,
    ] {
        let error = refusal(Layer::new(wave));
        assert_eq!(
            (error.field, error.problem),
            ("freq", Problem::Missing),
            "{wave:?}"
        );
    }
    for wave in [Wave::White, Wave::Pink, Wave::Brown] {
        assert_eq!(
            validate(&sound([Layer::new(wave)]), &crate::test_support::LIMITS),
            Ok(()),
            "{wave:?}"
        );
        let pit = Layer {
            pit: true,
            ..Layer::new(wave)
        };
        assert_eq!(refusal(pit).field, "pit");
        let jumps = Layer {
            jumps: vec![Jump {
                at: 0.01,
                semitones: 1.0,
            }],
            ..Layer::new(wave)
        };
        assert_eq!(refusal(jumps).field, "jumps");
        let vibrato = Vibrato {
            depth: 1.0,
            rate: 5.0,
            after: 0.0,
        };
        let vibrato = Layer {
            vibrato: Some(vibrato),
            ..Layer::new(wave)
        };
        assert_eq!(refusal(vibrato).field, "vibrato");
    }
}

#[test]
fn jumps_rise_stay_inside_the_layer_and_are_four_at_most() {
    let mut layer = full();
    layer.jumps = vec![
        Jump {
            at: 0.1,
            semitones: 1.0,
        },
        Jump {
            at: 0.1,
            semitones: 2.0,
        },
    ];
    let error = refusal(layer);
    assert_eq!(
        (error.field, error.problem),
        ("jumps.at", Problem::NotRising)
    );

    let mut layer = full();
    layer.jumps = vec![Jump {
        at: 0.5,
        semitones: 1.0,
    }];
    assert_eq!(refusal(layer).field, "jumps.at", "the layer is 0.31 s long");

    let mut layer = full();
    layer.jumps = (0..=MAX_JUMPS)
        .map(|n| Jump {
            at: 0.01 * n as f64,
            semitones: 1.0,
        })
        .collect();
    let error = refusal(layer);
    assert_eq!(error.field, "jumps");
    assert_eq!(
        error.problem,
        Problem::Count {
            count: 5,
            min: 0,
            max: 4
        }
    );
}

#[test]
fn a_repeat_holds_its_moves_and_jumps_within_one_turn() {
    // 25 times a second is 40 ms a turn.
    let mut layer = full();
    layer.repeat = Some(25.0);
    layer.duty = None;
    layer.jumps.clear();
    assert_eq!(
        refusal(layer.clone()).field,
        "freq.over",
        "0.1 s is longer than a turn"
    );
    freq(&mut layer).over = Some(0.04);
    assert_eq!(
        validate(&sound([layer.clone()]), &crate::test_support::LIMITS),
        Ok(())
    );
    layer.jumps = vec![Jump {
        at: 0.05,
        semitones: 1.0,
    }];
    assert_eq!(refusal(layer).field, "jumps.at");
}

#[test]
fn a_sound_has_one_to_the_limits_layers_and_the_limits_length() {
    let none = sound([]);
    let error = validate(&none, &crate::test_support::LIMITS).expect_err("no layers");
    assert_eq!((error.layer, error.field), (None, "layer"));

    let six = sound(vec![full(); 6]);
    let error = validate(&six, &crate::test_support::LIMITS).expect_err("six layers");
    assert_eq!(
        error.problem,
        Problem::Count {
            count: 6,
            min: 1,
            max: 5
        }
    );
    assert_eq!(validate(&six, &Limits::CEILING), Ok(()));

    let mut long = full();
    long.at = 3.9;
    long.hold = 4.0;
    let error = validate(&sound([long]), &crate::test_support::LIMITS).expect_err("8.11 s");
    assert_eq!((error.layer, error.field), (None, "length"));
}

#[test]
fn the_renderer_refuses_what_the_loader_would() {
    let mut layer = full();
    layer.decay = 0.001;
    let error = render(&sound([layer]), 48000, 0).expect_err("a decay under 2 ms");
    assert_eq!(error.field, "decay");
    assert_eq!(
        error.to_string(),
        "layer 1: `decay` is 0.001, outside 0.002 to 4"
    );

    let nine = sound(vec![full(); 9]);
    assert!(
        Voice::new(&nine, 48000, 0).is_err(),
        "more layers than a voice holds"
    );

    for rate in [0, 7999, 768_001, u32::MAX] {
        assert_eq!(validate_rate(rate).expect_err("no rate").field, "rate");
        assert!(render(&sound([full()]), rate, 0).is_err());
    }
    for rate in [8000, 44100, 192_000, 768_000] {
        assert_eq!(validate_rate(rate), Ok(()));
    }
}

#[test]
fn every_refusal_reads_as_a_sentence() {
    let text = |layer: Layer| refusal(layer).to_string();
    assert_eq!(
        text(Layer::new(Wave::Saw)),
        "layer 1: `freq` is missing, and this wave needs it"
    );
    let mut saw = full();
    saw.wave = Wave::Saw;
    assert_eq!(text(saw), "layer 1: `duty` needs a pulse wave");
    let mut high = full();
    high.freq = Some(Move::fixed(16000.0));
    high.jumps = vec![Jump {
        at: 0.05,
        semitones: 12.0,
    }];
    high.vibrato = None;
    assert_eq!(
        text(high),
        "layer 1: `freq` reaches 32000 Hz with its jumps and vibrato, outside 20 to 16000"
    );
    let none = sound([]);
    let error = validate(&none, &crate::test_support::LIMITS).expect_err("no layers");
    assert_eq!(error.to_string(), "0 `layer`, outside 1 to 5");
}
