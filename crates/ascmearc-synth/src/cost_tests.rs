//! The cost model's prices (`cost.rs`): the planning voice is the unit, and each stage adds
//! what it was measured at.

use crate::cost::{UNIT, cost};
use crate::sound::{Category, Formant, Layer, Move, Partial, Sound, Unison, Vibrato, Wave};

fn sound(layers: Vec<Layer>) -> Sound {
    let mut sound = Sound::new("p", Category::Music, layers);
    sound.root = Some(69);
    sound
}

fn saw() -> Layer {
    Layer {
        freq: Some(Move::fixed(440.0)),
        ..Layer::new(Wave::Saw)
    }
}

#[test]
fn the_planning_voice_is_the_unit() {
    // `tests/pool_cost.rs`'s `patch()`: a saw with a vibrato through a moving resonant
    // low-pass, and a pulse.
    let planning = sound(vec![
        Layer {
            vibrato: Some(Vibrato {
                depth: 0.15,
                rate: 5.5,
                after: 0.2,
            }),
            lowpass: Some(Move::over(5000.0, 2000.0, 2.0)),
            resonance: Some(1.5),
            ..saw()
        },
        Layer {
            freq: Some(Move::fixed(880.0)),
            duty: Some(Move::fixed(0.3)),
            ..Layer::new(Wave::Pulse)
        },
    ]);
    assert_eq!(cost(&planning), UNIT);
}

#[test]
fn each_stage_adds_its_price() {
    let plain = cost(&sound(vec![saw()]));
    assert_eq!(plain, 420);
    let with = |edit: &dyn Fn(&mut Layer)| {
        let mut layer = saw();
        edit(&mut layer);
        cost(&sound(vec![layer])) - plain
    };
    assert_eq!(
        with(&|l| {
            l.unison = Some(Unison {
                voices: 6,
                detune: 10.0,
                spread: 0.0,
                phase: 1.0,
            });
        }),
        5 * 50
    );
    // A bank of 16 partials replaces the one wave.
    assert_eq!(
        with(&|l| {
            l.partials = vec![
                Partial {
                    ratio: 1.0,
                    level: 0.0,
                    attack: 0.0,
                    decay: None,
                };
                16
            ];
        }),
        16 * 225 - 110
    );
    // A saw's pitch moving costs its band-limiting; a sine's much less.
    let vibrato = Some(Vibrato {
        depth: 0.1,
        rate: 5.0,
        after: 0.0,
    });
    assert_eq!(with(&|l| l.vibrato = vibrato), 310);
    let sine = |vibrato| {
        cost(&sound(vec![Layer {
            freq: Some(Move::fixed(440.0)),
            vibrato,
            ..Layer::new(Wave::Sine)
        }]))
    };
    assert_eq!(sine(vibrato) - sine(None), 60);
    assert_eq!(with(&|l| l.freq = Some(Move::new(440.0, 220.0))), 310);
    assert_eq!(
        with(&|l| {
            l.lowpass = Some(Move::fixed(2000.0));
            l.bright = Some(0.07);
        }),
        60 + 300
    );
    let formant = Some(Formant {
        freq: 1000.0,
        gain: 6.0,
        q: 2.0,
    });
    assert_eq!(with(&|l| l.formants = [formant, formant, None]), 2 * 55);
    // A second layer is a layer and a wave.
    assert_eq!(cost(&sound(vec![saw(), saw()])) - plain, 210);
}
