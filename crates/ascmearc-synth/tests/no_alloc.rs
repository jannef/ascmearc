//! The streaming voice allocates nothing, neither when it is made nor when it fills a block
//! (docs/design/audio.md §2.5), but for an echo's and a room's delay lines, which are made
//! with it (§4.9), and a pluck's (docs/design/synth-orchestra/strings.md), made with the voice
//! or, for a note, with the player; nor do a finish's or a patch level's steps: the test's own
//! allocator aborts the test on an allocation inside `assert_no_alloc`.
//!
//! A test of its own binary, since the allocator is the whole program's.

use ascmearc_synth::InTurn;
use ascmearc_synth::player::{NoTables, Param, Patch, Player, Ramp, Setup, Start, Tables};
use ascmearc_synth::{
    Echo, Finish, Jitter, Jump, Layer, Level, Loudness, MAX_PARTIALS, Move, Partial, Pluck, Reverb,
    Sound, Tremolo, Unison, Vibrato, Voice, Wave,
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
    let layers = waves.iter().enumerate().map(|(index, &(wave, freq))| {
        let mut layer = Layer::new(wave);
        layer.freq = freq.map(|freq| Move::new(freq, freq * 0.5));
        layer.pit = freq.is_some() && index % 2 == 0;
        layer.jumps = match freq {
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
        };
        layer.vibrato = freq.map(|_| Vibrato {
            depth: 0.5,
            rate: 9.0,
            after: 0.01,
        });
        layer.repeat = (index % 3 == 0).then_some(20.0);
        layer.duty = (wave == Wave::Pulse).then_some(Move::new(0.2, 0.4));
        layer.tremolo = Some(Tremolo {
            depth: 0.5,
            rate: 12.0,
        });
        layer.at = 0.004 * index as f64;
        // Every stage after the envelope, some moving, on one layer or another.
        layer.lowpass = (index % 2 == 0).then_some(Move::new(4000.0, 400.0));
        layer.resonance = (index % 4 == 0).then_some(4.0);
        layer.highpass = (index % 3 == 1).then_some(Move::fixed(200.0));
        layer.crush_rate = (index % 4 == 1).then_some(Move::new(8000.0, 2000.0));
        layer.crush_bits = (index % 4 == 2).then_some(5);
        layer.drive = (index % 4 == 3).then_some(9.0);
        layer
    });
    {
        let mut sound = Sound::new("every_wave", layers.collect());
        sound.variations = 4;
        sound.jitter = Some(Jitter {
            pitch: 1.0,
            time: 0.1,
            filter: 2.0,
        });
        sound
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

/// A layer in unison (spread across the ears, and not) and a plucked string, whose delay line
/// is made with the voice from its `lowest` (docs/design/synth-orchestra/strings.md): nothing
/// after that, at the rates' ends.
#[test]
fn a_voice_with_strings_allocates_nothing_after_it_is_made() {
    let sound = Sound::new(
        "strings",
        vec![
            {
                let mut layer = Layer::new(Wave::Saw);
                layer.freq = Some(Move::new(220.0, 330.0));
                layer.vibrato = Some(Vibrato {
                    depth: 0.2,
                    rate: 5.0,
                    after: 0.02,
                });
                layer.unison = Some(Unison {
                    voices: 8,
                    detune: 30.0,
                    spread: 0.8,
                    phase: 1.0,
                });
                layer.lowpass = Some(Move::new(5000.0, 800.0));
                layer.hold = 0.1;
                layer
            },
            {
                let mut layer = Layer::new(Wave::Pulse);
                layer.freq = Some(Move::fixed(440.0));
                layer.duty = Some(Move::new(0.2, 0.4));
                layer.unison = Some(Unison {
                    voices: 3,
                    detune: 12.0,
                    spread: 0.0,
                    phase: 0.5,
                });
                layer
            },
            {
                let mut layer = Layer::new(Wave::Pluck);
                layer.freq = Some(Move::new(110.0, 55.0));
                layer.jumps = vec![Jump {
                    at: 0.05,
                    semitones: 7.0,
                }];
                layer.pluck = Some(Pluck {
                    ring: 1.0,
                    damp: 2000.0,
                    bright: 0.8,
                    lowest: 40.0,
                });
                layer.hold = 0.1;
                layer
            },
            {
                let mut layer = Layer::new(Wave::Pluck);
                layer.freq = Some(Move::fixed(1500.0));
                layer.drive = Some(6.0);
                layer
            },
        ],
    );
    let (mut left, mut right) = ([0.0_f32; 256], [0.0_f32; 256]);
    let mut heard = 0.0_f32;
    for rate in [8000, 48000, 768_000] {
        let mut voice = Voice::new(&sound, rate, 3).expect("the sound is accepted");
        assert_eq!(voice.channels(), 2);
        assert_no_alloc(|| {
            while !voice.finished() {
                voice.render_planes(&mut left, Some(&mut right), None);
                heard = right
                    .iter()
                    .fold(heard, |peak, sample| peak.max(sample.abs()));
            }
            voice.render_planes(&mut left, Some(&mut right), None);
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
            assert!(
                rendering.loudness.lufs().is_some(),
                "{} at {rate} Hz",
                sound.id
            );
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

/// A patch's level allocates only when its measure is made: no step does (it runs on the
/// set-up thread, which takes messages between two).
#[test]
fn a_patch_levels_steps_allocate_nothing() {
    let mut patch = Sound::new(
        "sine",
        vec![{
            let mut layer = Layer::new(Wave::Sine);
            layer.freq = Some(Move::fixed(440.0));
            layer.attack = 0.002;
            layer.decay = 0.02;
            layer
        }],
    );
    patch.root = Some(69);
    let mut level = Level::new(&patch, -23.0, 0.4).expect("the patch is accepted");
    let db = assert_no_alloc(|| {
        loop {
            if let Some(db) = level.step() {
                break db;
            }
        }
    });
    assert!(db.is_finite());
}

/// The note player's tables, as plain lists.
struct Lists {
    ramps: Vec<Ramp>,
    curves: Vec<Ramp>,
}

impl Tables for Lists {
    fn ramp(&self, index: u32) -> Ramp {
        self.ramps[index as usize]
    }

    fn curve(&self, index: u32) -> Ramp {
        self.curves[index as usize]
    }
}

fn ramp(param: Param, from: i64, to: i64, start: f64, end: f64) -> Ramp {
    Ramp {
        from,
        to,
        start,
        end,
        param,
    }
}

/// The note player (docs/design/music.md §9.3, §15.4) allocates nothing after it is made:
/// notes started inside blocks and ending inside them, every ramp and curve read on the grid,
/// a note started at an age, voices giving way and notes that find no place, a note of no
/// patch, `set_mono`, `release_all`, `reset`, and blocks of many sizes, at the rates' ends.
#[test]
fn the_note_player_allocates_nothing() {
    let mut breath = Sound::new(
        "breath",
        vec![
            {
                let mut layer = Layer::new(Wave::Pulse);
                layer.freq = Some(Move::new(220.0, 330.0));
                layer.duty = Some(Move::new(0.2, 0.4));
                layer.vibrato = Some(Vibrato {
                    depth: 0.3,
                    rate: 5.0,
                    after: 0.02,
                });
                layer.jumps = vec![Jump {
                    at: 0.03,
                    semitones: 2.0,
                }];
                layer.lowpass = Some(Move::new(6000.0, 700.0));
                layer.resonance = Some(2.0);
                layer
            },
            {
                let mut layer = Layer::new(Wave::White);
                layer.level = -18.0;
                layer.crush_rate = Some(Move::fixed(4000.0));
                layer
            },
        ],
    );
    breath.root = Some(57);
    // A plucked string and a spread section, a note of two lanes: their lines are the
    // player's, made with it.
    let mut lute = Sound::new(
        "lute",
        vec![
            {
                let mut layer = Layer::new(Wave::Pluck);
                layer.freq = Some(Move::fixed(196.0));
                layer.pluck = Some(Pluck {
                    ring: 1.5,
                    damp: 1500.0,
                    bright: 0.5,
                    lowest: 30.0,
                });
                layer
            },
            {
                let mut layer = Layer::new(Wave::Saw);
                layer.freq = Some(Move::fixed(196.0));
                layer.unison = Some(Unison {
                    voices: 5,
                    detune: 15.0,
                    spread: 0.6,
                    phase: 1.0,
                });
                layer.level = -12.0;
                layer
            },
        ],
    );
    lute.root = Some(55);
    let setup = Setup {
        patches: vec![
            Patch {
                sound: breath,
                level: -3.0,
            },
            Patch {
                sound: lute,
                level: -3.0,
            },
        ],
        voices: 12,
        plucked: usize::MAX,
        steal_fade: 0.008,
        players: ascmearc_synth::section::Players::DEFAULT,
    };
    let tables = Lists {
        ramps: vec![
            ramp(Param::Pitch, 0, 400, -1.0, 0.0),
            ramp(Param::Gain, 200, 2000, 0.0, -9.0),
        ],
        curves: vec![
            ramp(Param::Gain, -100, 3000, -6.0, 0.0),
            ramp(Param::Pan, -100, 3000, -0.8, 1.0),
        ],
    };
    // Note 7 has no patch; note 5 starts at an age; the odd notes pluck; every third note is a
    // section of five players.
    let start = |index: u64| Start {
        patch: if index == 7 {
            2
        } else {
            u16::from(index % 2 == 1)
        },
        seed: index,
        length: 300 + 700 * (index % 4),
        pitch: 45.0 + 2.0 * index as f64,
        gain_db: -3.0 * (index % 3) as f64,
        age: if index == 5 { 1000 } else { 0 },
        ramps: 0..2,
        gain: 0..1,
        pan: 1..2,
        origin: 64 * index,
        players: if index.is_multiple_of(3) { 5 } else { 1 },
        section: index % 2,
    };
    let mut block = vec![0.0_f32; 2 * 4096];
    let mut rendered = 0_u64;
    let mut peak = 0.0_f32;
    // In one group, and in three rendered in turn (`crew.rs`): each place's samples apart.
    for (rate, groups) in [(8000, 1), (48000, 1), (768_000, 1), (48000, 3)] {
        let mut player = Player::new_in(&setup, rate, groups).expect("the setup is accepted");
        let mut crew = InTurn(groups);
        assert_no_alloc(|| {
            for round in 0..2 {
                let sizes = [1_usize, 37, 256, 4096, 300, 999, 64, 1, 2000, 128];
                for (index, size) in sizes.into_iter().enumerate() {
                    let index = index as u64;
                    // Two notes a block in a pool of twelve, some of five players: some give way,
                    // some find no place.
                    player.start(&start(index), (index % 3) as u32);
                    player.start(&start(index + 1), 0);
                    player.set_mono(index == 6);
                    player.render_with(&tables, &mut crew, &mut block[..2 * size]);
                    rendered += size as u64;
                    peak = block.iter().fold(peak, |peak, x| peak.max(x.abs()));
                }
                player.release_all();
                player.render(&tables, &mut block);
                if round == 0 {
                    player.reset();
                }
            }
        });
    }
    println!(
        "the note player: {rendered} frames at 8, 48, and 768 kHz, and in groups, under \
         assert_no_alloc, \
         peak {peak}: no allocation"
    );
    assert!(peak > 0.01, "the notes made a sound: {peak}");
}

/// [`Player::note`], the plain way to play a note, allocates nothing either: notes of a
/// patch, of no patch, and more than a block may start, rendered with [`NoTables`].
#[test]
fn a_plain_note_allocates_nothing() {
    let mut patch = Sound::new(
        "pluck",
        vec![{
            let mut layer = Layer::new(Wave::Pluck);
            layer.freq = Some(Move::fixed(196.0));
            layer.pluck = Some(Pluck {
                ring: 0.5,
                damp: 1500.0,
                bright: 0.5,
                lowest: 30.0,
            });
            layer
        }],
    );
    patch.root = Some(55);
    let setup = Setup {
        patches: vec![Patch {
            sound: patch,
            level: 0.0,
        }],
        voices: 4,
        plucked: usize::MAX,
        steal_fade: 0.008,
        players: ascmearc_synth::section::Players::DEFAULT,
    };
    let mut player = Player::new(&setup, 48000).expect("the setup is accepted");
    let mut block = vec![0.0_f32; 2 * 512];
    let mut peak = 0.0_f32;
    assert_no_alloc(|| {
        for index in 0..40_u16 {
            // Every fifth block's notes are of patch 1, which is none; twenty notes a block is
            // more than a block may start.
            for k in 0..20_u16 {
                let patch = u16::from(index % 5 == 4);
                player.note(patch, 50.0 + f64::from(k), 0.05, -6.0, u32::from(k) * 7);
            }
            player.render(&NoTables, &mut block);
            peak = block.iter().fold(peak, |peak, x| peak.max(x.abs()));
        }
    });
    assert!(peak > 0.01, "the notes made a sound: {peak}");
}

/// A layer's bank of partials (docs/design/synth-orchestra/percussion.md) is held inline: a
/// voice of every pitched wave as a bank, moving, stretched by a slot's jitter, and a note
/// player of a bank patch, allocate nothing, at the rates' ends.
#[test]
fn a_bank_of_partials_allocates_nothing() {
    let partials: Vec<Partial> = (0..MAX_PARTIALS)
        .map(|index| Partial {
            ratio: 1.0 + 1.37 * index as f64,
            level: -(index as f64),
            attack: 0.002 * (index % 3) as f64,
            decay: (index % 4 != 3).then_some(0.05 + 0.01 * index as f64),
        })
        .collect();
    let layers = [Wave::Sine, Wave::Triangle, Wave::Saw, Wave::Pulse]
        .into_iter()
        .map(|wave| {
            let mut layer = Layer::new(wave);
            layer.freq = Some(Move::new(900.0, 300.0));
            layer.vibrato = Some(Vibrato {
                depth: 0.5,
                rate: 6.0,
                after: 0.01,
            });
            layer.hold = 0.05;
            layer.partials = partials.clone();
            layer
        })
        .collect();
    let mut sound = {
        let mut sound = Sound::new("metal", layers);
        sound.variations = 3;
        sound.jitter = Some(Jitter {
            pitch: 1.0,
            time: 0.2,
            filter: 0.0,
        });
        sound
    };
    let mut block = [0.0_f32; 256];
    let mut heard = 0.0_f32;
    for rate in [8000, 48000, 768_000] {
        for slot in 0..sound.variations {
            assert_no_alloc(|| {
                let mut voice = Voice::slot(&sound, rate, slot).expect("the slot is accepted");
                while !voice.finished() {
                    voice.render(&mut block);
                    heard = block
                        .iter()
                        .fold(heard, |peak, sample| peak.max(sample.abs()));
                }
            });
        }
    }
    assert!(heard > 0.1, "the banks made a sound: {heard}");

    sound.layers.truncate(2);
    sound.variations = 1;
    sound.jitter = None;
    sound.root = Some(69);
    let setup = Setup {
        patches: vec![Patch { sound, level: 0.0 }],
        voices: 2,
        plucked: usize::MAX,
        steal_fade: 0.008,
        players: ascmearc_synth::section::Players::DEFAULT,
    };
    let tables = Lists {
        ramps: vec![ramp(Param::Pitch, 0, 400, -1.0, 0.0)],
        curves: Vec::new(),
    };
    let start = |index: u64| Start {
        patch: 0,
        seed: index,
        length: 500 + 300 * index,
        pitch: 60.0 + index as f64,
        gain_db: 0.0,
        age: if index == 2 { 700 } else { 0 },
        ramps: 0..1,
        gain: 0..0,
        pan: 0..0,
        origin: 100 * index,
        players: 1,
        section: 0,
    };
    let mut block = vec![0.0_f32; 2 * 1024];
    let mut peak = 0.0_f32;
    for rate in [8000, 48000, 768_000] {
        let mut player = Player::new(&setup, rate).expect("the setup is accepted");
        assert_no_alloc(|| {
            for index in 0..6 {
                player.start(&start(index), 0);
                player.render(&tables, &mut block);
                peak = block.iter().fold(peak, |peak, x| peak.max(x.abs()));
            }
            player.release_all();
            player.render(&tables, &mut block);
        });
    }
    assert!(peak > 0.01, "the bank's notes made a sound: {peak}");
}
