//! The cost model's prices (`cost.rs`): each stage adds what it was measured at alone, so the
//! model is an upper bound, and prices the planning voice (the unit as measured) above the unit.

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

fn unison(voices: u32, spread: f64) -> Option<Unison> {
    Some(Unison {
        voices,
        detune: 10.0,
        spread,
        phase: 1.0,
    })
}

#[test]
fn the_planning_voice_is_priced_at_its_stages_above_the_unit() {
    // `tests/pool_cost.rs`'s `patch()`: a saw with a vibrato through a moving resonant
    // low-pass, and a pulse. Its moving corner is priced in full (#2423's review), so the sum
    // of its stages is more than it measures as a whole.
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
    assert_eq!(
        cost(&planning),
        280 + (100 + 110 + 310 + 80 + 320) + (100 + 110)
    );
    assert!(cost(&planning) > UNIT);
}

#[test]
fn each_stage_adds_its_price() {
    let plain = cost(&sound(vec![saw()]));
    assert_eq!(plain, 490);
    let with = |edit: &dyn Fn(&mut Layer)| {
        let mut layer = saw();
        edit(&mut layer);
        cost(&sound(vec![layer])) - plain
    };
    assert_eq!(with(&|l| l.unison = unison(6, 0.0)), 5 * 60);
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
    // A fixed corner is a filter; a moving one, or one that follows the dynamic, works its
    // coefficients every sample.
    assert_eq!(with(&|l| l.lowpass = Some(Move::fixed(2000.0))), 80);
    assert_eq!(
        with(&|l| l.highpass = Some(Move::new(100.0, 400.0))),
        80 + 320
    );
    assert_eq!(
        with(&|l| {
            l.lowpass = Some(Move::fixed(2000.0));
            l.bright = Some(0.07);
        }),
        80 + 320
    );
    let formant = Some(Formant {
        freq: 1000.0,
        gain: 6.0,
        q: 2.0,
    });
    assert_eq!(with(&|l| l.formants = [formant, formant, None]), 2 * 75);
    // A second layer is a layer and a wave.
    assert_eq!(cost(&sound(vec![saw(), saw()])) - plain, 210);
}

#[test]
fn a_second_lane_adds_its_own_work_and_each_stages_second_state() {
    // A spread section is two lanes (`lanes.rs`): the voice's second lane, and each filter's
    // and formant's second state. A layer that does not spread in a two-lane patch is in both
    // lanes too.
    let formant = Some(Formant {
        freq: 1000.0,
        gain: 6.0,
        q: 2.0,
    });
    let layer = |spread| Layer {
        unison: unison(5, spread),
        lowpass: Some(Move::fixed(3000.0)),
        bright: Some(0.03),
        highpass: Some(Move::fixed(100.0)),
        formants: [formant, None, None],
        ..saw()
    };
    let narrow = cost(&sound(vec![layer(0.0), saw()]));
    let wide = cost(&sound(vec![layer(0.5), saw()]));
    assert_eq!(wide - narrow, 80 + 75 + 75 + 20);
    // Spread with no stages: the lane alone.
    let bare = |spread| {
        cost(&sound(vec![Layer {
            unison: unison(4, spread),
            ..saw()
        }]))
    };
    assert_eq!(bare(0.7) - bare(0.0), 80);
}
