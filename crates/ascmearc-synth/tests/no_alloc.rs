//! The streaming voice allocates nothing, neither when it is made nor when it fills a block
//! (docs/design/audio.md §2.5), but for an echo's and a room's delay lines, which are made
//! with it (§4.9): the test's own allocator aborts the test on an allocation inside
//! `assert_no_alloc`.
//!
//! A test of its own binary, since the allocator is the whole program's.

use ascmearc_synth::{
    Category, Echo, Finish, Jitter, Jump, Layer, Loudness, Move, Reverb, Sound, Tremolo, Vibrato,
    Voice, Wave,
};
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
    for rate in [8000, 44100, 48000, 192_000, 768_000] {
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

/// A sound's echo and room are delay lines sized from its numbers, so a voice with a space
/// allocates when it is made (docs/design/audio.md §4.9), and never after: here with the
/// largest lines (two echo lines of 0.5 s, two rooms at `size` 3), in two ears and a feed.
#[test]
fn a_voice_with_a_space_allocates_nothing_after_it_is_made() {
    let mut sound = sound();
    sound.layers.truncate(5);
    sound.layers[2].pan = -0.6;
    sound.echo = Some(Echo {
        delay: 0.5,
        feedback: 0.5,
        mix: 0.5,
        lowpass: 2000.0,
        spread: 1.0,
    });
    sound.reverb = Some(Reverb {
        size: 3.0,
        decay: 1.0,
        damp: 3000.0,
        mix: 1.0,
        width: 1.0,
    });
    sound.lfe = Some(-6.0);
    let (mut left, mut right, mut feed) = ([0.0_f32; 256], [0.0_f32; 256], [0.0_f32; 256]);
    let mut heard = 0.0_f32;
    for rate in [8000, 48000, 768_000] {
        let mut voice = Voice::slot(&sound, rate, 1)
            .and_then(|voice| voice.fed(120.0))
            .expect("the sound is accepted");
        assert_eq!((voice.channels(), voice.has_feed()), (2, true));
        assert_no_alloc(|| {
            while !voice.finished() {
                voice.render_planes(&mut left, Some(&mut right), Some(&mut feed));
                heard = feed
                    .iter()
                    .fold(heard, |peak, sample| peak.max(sample.abs()));
            }
            voice.render_planes(&mut left, Some(&mut right), Some(&mut feed));
        });
    }
    assert!(heard > 0.0, "the feed made a sound: {heard}");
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

/// The finish in steps (`finish.rs`) works in the buffer it is given: neither beginning it nor
/// any step allocates, the cut of a spaced sound's silent end included, in one channel and in
/// two ears and a feed.
#[test]
fn the_finish_allocates_nothing() {
    let mix = Loudness::DEFAULT;
    let mut spaced = sound();
    spaced.layers.truncate(5);
    spaced.reverb = Some(Reverb {
        size: 1.0,
        decay: 0.5,
        damp: 3000.0,
        mix: 0.5,
        width: 0.0,
    });
    let mut wide = spaced.clone();
    wide.layers[2].pan = -0.6;
    wide.lfe = Some(-6.0);
    for sound in [sound(), spaced, wide] {
        for rate in [8000, 48000, 768_000] {
            let mut voice = Voice::slot(&sound, rate, 1)
                .and_then(|voice| voice.fed(mix.crossover))
                .expect("the sound is accepted");
            let (frames, channels, feed) = (voice.samples(), voice.channels(), voice.has_feed());
            let mut samples = vec![0.0_f32; frames * (channels + usize::from(feed))];
            {
                let (ears, low) = samples.split_at_mut(frames * channels);
                let (left, right) = ears.split_at_mut(frames);
                voice.render_planes(left, (channels == 2).then_some(right), feed.then_some(low));
            }
            let rendering = assert_no_alloc(|| {
                let mut finish = Finish::new(&voice, samples, &sound, rate, &mix);
                loop {
                    if let Some(rendering) = finish.step() {
                        break rendering;
                    }
                }
            });
            assert!(rendering.loudness.is_some(), "{} at {rate} Hz", sound.id);
            if sound.spaced() {
                assert!(
                    rendering.frames() < frames,
                    "{} at {rate} Hz is cut",
                    sound.id
                );
            }
        }
    }
}
