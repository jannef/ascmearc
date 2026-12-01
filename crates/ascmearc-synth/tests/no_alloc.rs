//! The streaming voice allocates nothing, neither when it is made nor when it fills a block
//! (docs/design/audio.md §2.5): the test's own allocator aborts the test on an allocation
//! inside `assert_no_alloc`.
//!
//! A test of its own binary, since the allocator is the whole program's.

use ascmearc_synth::{Category, Jitter, Jump, Layer, Move, Sound, Tremolo, Vibrato, Voice, Wave};
use assert_no_alloc::{AllocDisabler, assert_no_alloc};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

/// Every wave, and every optional part on one of them. The two full-band noises stand where
/// the `crush_rate` and the `drive` fall, so each is band-limited first (`voice.rs`).
fn sound() -> Sound {
    let waves = [
        (Wave::Sine, Some(440.0)),
        (Wave::Triangle, Some(220.0)),
        (Wave::Saw, Some(3100.0)),
        (Wave::Pulse, Some(880.0)),
        (Wave::Pink, Some(900.0)),
        (Wave::White, None),
        (Wave::LfsrShort, Some(700.0)),
        (Wave::Brown, None),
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
            // Every stage after the envelope, some moving, on one layer or another.
            lowpass: (index % 2 == 0).then_some(Move::new(4000.0, 400.0)),
            resonance: (index % 4 == 0).then_some(4.0),
            highpass: (index % 3 == 1).then_some(Move::fixed(200.0)),
            crush_rate: (index % 4 == 1).then_some(Move::new(8000.0, 2000.0)),
            crush_bits: (index % 4 == 2).then_some(5),
            drive: (index % 4 == 3).then_some(9.0),
            ..Layer::new(wave)
        });
    Sound {
        variations: 4,
        jitter: Some(Jitter {
            pitch: 1.0,
            time: 0.1,
            filter: 2.0,
            gain: 0.0,
        }),
        ..Sound::new("every_wave", Category::World, layers.collect())
    }
}

#[test]
fn a_voice_allocates_nothing() {
    let sound = sound();
    let rough = |layer: &&Layer| layer.crush_rate.is_some() || layer.drive.is_some();
    let band_limited = |layer: &&Layer| layer.freq.is_none() && rough(layer);
    assert_eq!(sound.layers.iter().filter(band_limited).count(), 2);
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
        // A slot's voice too: its seed, its jitter's draws, the layers read through them.
        for slot in 0..sound.variations {
            assert_no_alloc(|| {
                let mut voice = Voice::slot(&sound, rate, slot).expect("the slot is accepted");
                while !voice.finished() {
                    voice.render(&mut block);
                }
            });
        }
    }
    assert!(heard > 0.1, "the voice made a sound: {heard}");
}

#[test]
fn a_refused_sound_allocates_nothing_either() {
    let mut sound = sound();
    sound.layers[2].decay = 0.0;
    let error = assert_no_alloc(|| Voice::new(&sound, 48000, 0).expect_err("refused"));
    assert_eq!(error.field, "decay");
    // Nor one that only its jitter takes out of a range, nor a slot it does not have.
    let mut sound = self::sound();
    sound.layers[2].attack = 0.0005;
    let error = assert_no_alloc(|| Voice::slot(&sound, 48000, 1).expect_err("refused"));
    assert_eq!(error.field, "attack");
    let sound = self::sound();
    let error = assert_no_alloc(|| Voice::slot(&sound, 48000, 9).expect_err("refused"));
    assert_eq!(error.field, "slot");
}
