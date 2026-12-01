//! The streaming voice allocates nothing, neither when it is made nor when it fills a block
//! (docs/design/audio.md §2.5): the test's own allocator aborts the test on an allocation
//! inside `assert_no_alloc`.
//!
//! A test of its own binary, since the allocator is the whole program's.

use ascmearc_synth::{Jump, Layer, Move, Sound, Tremolo, Vibrato, Voice, Wave};
use assert_no_alloc::{AllocDisabler, assert_no_alloc};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

/// Every wave, and every optional part on one of them.
fn sound() -> Sound {
    let waves = [
        (Wave::Sine, Some(440.0)),
        (Wave::Triangle, Some(220.0)),
        (Wave::Saw, Some(3100.0)),
        (Wave::Pulse, Some(880.0)),
        (Wave::White, None),
        (Wave::Pink, Some(900.0)),
        (Wave::Brown, None),
        (Wave::LfsrShort, Some(700.0)),
    ];
    let layers = waves
        .iter()
        .enumerate()
        .map(|(index, &(wave, freq))| Layer {
            freq: freq.map(|freq| Move::new(freq, freq * 0.5)),
            pit: freq.is_some() && index % 2 == 0,
            jumps: match freq {
                Some(_) => vec![
                    Jump {
                        at: 0.01,
                        semitones: 3.0,
                    },
                    Jump {
                        at: 0.02,
                        semitones: -4.0,
                    },
                ],
                None => Vec::new(),
            },
            vibrato: freq.map(|_| Vibrato {
                depth: 0.5,
                rate: 9.0,
                after: 0.01,
            }),
            repeat: (index % 3 == 0).then_some(20.0),
            duty: (wave == Wave::Pulse).then_some(Move::new(0.2, 0.4)),
            tremolo: Some(Tremolo {
                depth: 0.5,
                rate: 12.0,
            }),
            at: 0.004 * index as f64,
            ..Layer::new(wave)
        });
    Sound {
        layers: layers.collect(),
    }
}

#[test]
fn a_voice_allocates_nothing() {
    let sound = sound();
    let mut block = [0.0_f32; 256];
    let mut heard = 0.0_f32;
    for rate in [8000, 44100, 48000, 192_000] {
        assert_no_alloc(|| {
            let mut voice = Voice::new(&sound, rate, 7).expect("the sound is accepted");
            while !voice.finished() {
                voice.render(&mut block);
                heard = block
                    .iter()
                    .fold(heard, |peak, sample| peak.max(sample.abs()));
            }
            // And past its end.
            voice.render(&mut block);
        });
    }
    assert!(heard > 0.1, "the voice made a sound: {heard}");
}

#[test]
fn a_refused_sound_allocates_nothing_either() {
    let mut sound = sound();
    sound.layers[2].decay = 0.0;
    let error = assert_no_alloc(|| Voice::new(&sound, 48000, 0).expect_err("refused"));
    assert_eq!(error.field, "decay");
}
