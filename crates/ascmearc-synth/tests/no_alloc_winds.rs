//! The brass and woodwind fields (docs/design/synth-orchestra/brass-winds.md) allocate
//! nothing: a voice of a sound with every one of them, made and filled, and the note player
//! playing a patch with them, its notes' dynamics moving under a gain ramp, all under
//! `assert_no_alloc`. A test of its own binary, since the allocator is the whole program's.

use ascmearc_synth::player::{Param, Patch, Player, Ramp, Setup, Start, Tables};
use ascmearc_synth::{
    Breath, Formant, Growl, Layer, Life, Move, Onset, Part, Say, Scoop, Singer, Sound, Vibrato,
    Voice, Vowel, Wave,
};
use assert_no_alloc::{AllocDisabler, assert_no_alloc};

const FORMS: ascmearc_synth::Formants = [
    [600.0, 0.0, 60.0],
    [1040.0, -7.0, 70.0],
    [2250.0, -9.0, 110.0],
    [2450.0, -9.0, 120.0],
    [2750.0, -20.0, 130.0],
];

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

/// A saw with every field: a low-pass that follows the dynamic, a scoop, a breath with its
/// onset, and three formants; a sine with a breath of its own; and a growling singer.
fn layers() -> Vec<Layer> {
    let formant = |freq, gain, q| Some(Formant { freq, gain, q });
    vec![
        {
            let mut layer = Layer::new(Wave::Saw);
            layer.freq = Some(Move::fixed(220.0));
            layer.attack = 0.02;
            layer.hold = 0.1;
            layer.decay = 0.1;
            layer.lowpass = Some(Move::new(3000.0, 1500.0));
            layer.resonance = Some(1.2);
            layer.bright = Some(0.08);
            layer.scoop = Some(Scoop {
                semitones: -1.0,
                over: 0.04,
            });
            layer.breath = Some(Breath {
                level: -30.0,
                centre: 1500.0,
                q: Some(0.8),
                onset: Some(Onset {
                    level: -8.0,
                    fall: 0.03,
                }),
            });
            layer.formants[..3].copy_from_slice(&[
                formant(450.0, 5.0, 2.0),
                formant(1100.0, 9.0, 5.0),
                formant(2900.0, -4.0, 3.0),
            ]);
            layer.vibrato = Some(Vibrato {
                depth: 0.1,
                rate: 5.0,
                after: 0.05,
            });
            layer
        },
        {
            let mut layer = Layer::new(Wave::Sine);
            layer.freq = Some(Move::fixed(440.0));
            layer.hold = 0.1;
            layer.level = -10.0;
            layer.breath = Some(Breath {
                level: -20.0,
                centre: 2500.0,
                q: None,
                onset: None,
            });
            layer
        },
        {
            let mut layer = Layer::new(Wave::Glottal);
            layer.freq = Some(Move::fixed(220.0));
            layer.hold = 0.1;
            layer.singer = Some(Box::new(Singer {
                formants: Some(FORMS),
                part: Part::Bass,
                vowel: Vowel::Ah,
                ring: 0.0,
                top: -30.0,
                mouth: 0.05,
                tuning: 10.0,
                late: 0.02,
                swell: 0.1,
                waver: 5.0,
                size: 1.0,
                width: 1.5,
                partial: 1.0,
                vowels: vec![Say {
                    at: 0.01,
                    vowel: Vowel::Oh,
                    over: 0.02,
                    formants: Some(FORMS),
                }],
                life: Life {
                    level: 1.0,
                    jitter: 0.01,
                    ..Life::STILL
                },
                growl: Growl {
                    depth: 0.5,
                    ..Growl::NONE
                },
                ..Singer::new(Part::Bass, Vowel::Ah)
            }));
            layer
        },
    ]
}

#[test]
fn a_voice_with_the_brass_and_woodwind_fields_allocates_nothing() {
    let sound = Sound::new("winds", layers());
    let mut block = [0.0_f32; 256];
    let mut heard = 0.0_f32;
    for rate in [8000, 48000, 768_000] {
        // Made, it holds its singers, as it does a pluck's line.
        let mut voice = Voice::new(&sound, rate, 3).expect("the sound is accepted");
        assert_no_alloc(|| {
            while !voice.finished() {
                voice.render(&mut block);
                heard = block.iter().fold(heard, |peak, x| peak.max(x.abs()));
            }
        });
    }
    assert!(heard > 0.01, "the voice made a sound: {heard}");
}

struct Lists(Vec<Ramp>);

impl Tables for Lists {
    fn ramp(&self, index: u32) -> Ramp {
        self.0[index as usize]
    }

    fn curve(&self, _: u32) -> Ramp {
        unreachable!("no channel curves here")
    }
}

#[test]
fn the_note_player_allocates_nothing_with_them() {
    let mut patch = Sound::new("winds", layers());
    patch.root = Some(57);
    let setup = Setup {
        patches: vec![Patch {
            sound: patch,
            level: 0.0,
        }],
        voices: 3,
        plucked: usize::MAX,
        steal_fade: 0.008,
        players: ascmearc_synth::section::Players::DEFAULT,
    };
    // A swell from pp to ff over each note's first 2000 samples.
    let tables = Lists(vec![Ramp {
        from: 0,
        to: 2000,
        start: 0.0,
        end: 18.0,
        param: Param::Gain,
    }]);
    let start = |index: u64| Start {
        patch: 0,
        seed: index,
        length: 500 + 900 * (index % 3),
        pitch: 50.0 + index as f64,
        gain_db: -18.0 + 3.0 * (index % 4) as f64,
        age: 0,
        ramps: 0..1,
        gain: 0..0,
        pan: 0..0,
        origin: 0,
        players: 1,
        section: 0,
    };
    let mut block = vec![0.0_f32; 2 * 4096];
    let mut peak = 0.0_f32;
    for rate in [8000, 48000, 768_000] {
        let mut player = Player::new(&setup, rate).expect("the setup is accepted");
        assert_no_alloc(|| {
            for (index, size) in [1_usize, 37, 256, 4096, 300, 999, 64]
                .into_iter()
                .enumerate()
            {
                player.start(&start(index as u64), 0);
                player.render(&tables, &mut block[..2 * size]);
                peak = block.iter().fold(peak, |peak, x| peak.max(x.abs()));
            }
            player.release_all();
            player.render(&tables, &mut block);
        });
    }
    assert!(peak > 0.01, "the notes made a sound: {peak}");
}
