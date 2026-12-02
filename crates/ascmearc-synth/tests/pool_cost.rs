//! What the full pool of note voices costs (docs/design/music.md §9.4, §11.5): `voices` notes
//! of a two-layer patch with its filter, every one sounding, with a gain ramp and a channel's
//! gain and pan curves on the grid, rendered in blocks of 256 frames at 48, 192, 384, and 768
//! kHz. It prints nanoseconds a voice-sample, a core's share, and the budget that half a core
//! allows (`[music].budget`, voice-samples a second). Then the same for the strings' patches
//! (docs/design/synth-orchestra/strings.md): that patch with its saw as a section of six
//! copies, and a plucked string.
//!
//! A measurement, not a check: ignored by default, and run in release.
//!
//! ```sh
//! cargo test -p ascmearc-synth --release --test pool_cost -- --ignored --nocapture
//! ```

use std::hint::black_box;
use std::time::Instant;

use ascmearc_synth::player::{Param, Patch, Player, Ramp, Setup, Start, Tables};
use ascmearc_synth::{
    Breath, Category, Formant, Layer, Move, Onset, Pluck, Scoop, Sound, Unison, Vibrato, Wave,
};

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

/// The planning figure's voice: two layers, one through a moving resonant low-pass.
fn patch() -> Sound {
    let mut sound = Sound::new(
        "strings",
        Category::World,
        vec![
            Layer {
                freq: Some(Move::fixed(440.0)),
                vibrato: Some(Vibrato {
                    depth: 0.15,
                    rate: 5.5,
                    after: 0.2,
                }),
                attack: 0.05,
                decay: 0.3,
                lowpass: Some(Move::over(5000.0, 2000.0, 2.0)),
                resonance: Some(1.5),
                ..Layer::new(Wave::Saw)
            },
            Layer {
                freq: Some(Move::fixed(880.0)),
                duty: Some(Move::fixed(0.3)),
                level: -12.0,
                attack: 0.05,
                decay: 0.3,
                ..Layer::new(Wave::Pulse)
            },
        ],
    );
    sound.root = Some(69);
    sound
}

/// A brass and a woodwind in one voice (docs/design/synth-orchestra/brass-winds.md): the
/// planning figure's two layers, the saw's low-pass following the note's dynamic, with a scoop,
/// a breath with its onset, and three formants, and the pulse with a breath of its own.
fn winds() -> Sound {
    let mut sound = patch();
    let formant = |freq, gain, q| Some(Formant { freq, gain, q });
    let saw = &mut sound.layers[0];
    saw.bright = Some(0.07);
    saw.scoop = Some(Scoop {
        semitones: -0.7,
        over: 0.05,
    });
    saw.breath = Some(Breath {
        level: -36.0,
        centre: 1500.0,
        q: Some(0.7),
        onset: Some(Onset {
            level: -12.0,
            fall: 0.05,
        }),
    });
    saw.formants = [
        formant(450.0, 4.0, 1.5),
        formant(1100.0, 10.0, 5.0),
        formant(2900.0, 7.0, 6.0),
    ];
    sound.layers[1].breath = Some(Breath {
        level: -30.0,
        centre: 3000.0,
        q: None,
        onset: None,
    });
    sound
}

/// The planning figure's voice with its saw as a section: six copies 14 cents apart.
fn section() -> Sound {
    let mut sound = patch();
    sound.layers[0].unison = Some(Unison {
        voices: 6,
        detune: 14.0,
        spread: 0.0,
        phase: 1.0,
    });
    sound
}

/// A harp's string, alone.
fn harp() -> Sound {
    let mut sound = Sound::new(
        "harp",
        Category::World,
        vec![Layer {
            freq: Some(Move::fixed(440.0)),
            pluck: Some(Pluck {
                ring: 3.0,
                damp: 4000.0,
                bright: 0.6,
                lowest: 30.0,
            }),
            attack: 0.001,
            decay: 0.3,
            ..Layer::new(Wave::Pluck)
        }],
    );
    sound.root = Some(69);
    sound
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn the_full_pool_costs() {
    measure("a two-layer patch with its filter", patch());
    measure("the same patch, its saw a section of six copies", section());
    measure("a plucked string", harp());
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn the_full_pool_of_brass_and_winds_costs() {
    measure(
        "the same patch with every brass and woodwind field",
        winds(),
    );
}

fn measure(what: &str, sound: Sound) {
    let voices = 80;
    let setup = Setup {
        patches: vec![Patch { sound, level: 0.0 }],
        voices,
        steal_fade: 0.008,
    };
    let tables = Lists {
        ramps: vec![Ramp {
            from: 0,
            to: 1 << 40,
            start: 0.0,
            end: -6.0,
            param: Param::Gain,
        }],
        curves: vec![
            Ramp {
                from: 0,
                to: 1 << 40,
                start: -3.0,
                end: 0.0,
                param: Param::Gain,
            },
            Ramp {
                from: 0,
                to: 1 << 40,
                start: -0.5,
                end: 0.5,
                param: Param::Pan,
            },
        ],
    };
    let seconds = 2.0;
    println!("{voices} voices of {what}, blocks of 256 frames:");
    println!("| Rate | ns a voice-sample | A core's share | Half a core's budget |");
    println!("|---|---|---|---|");
    for rate in [48000_u32, 192_000, 384_000, 768_000] {
        let mut player = Player::new(&setup, rate).expect("the setup is accepted");
        let frames = (seconds * f64::from(rate)) as u64;
        for index in 0..voices as u64 {
            let start = Start {
                patch: 0,
                seed: index,
                length: frames * 2,
                pitch: 36.0 + index as f64 * 0.5,
                gain_db: -12.0,
                age: 0,
                ramps: 0..1,
                gain: 0..1,
                pan: 1..2,
                origin: 0,
            };
            player.start(&start, 0);
        }
        let mut block = [0.0_f32; 512];
        // The attack, unmeasured.
        for _ in 0..(rate / 256 / 10) {
            player.render(&tables, &mut block);
        }
        assert_eq!(player.sounding(), voices);
        // The fastest of many short slices: on a machine busy with other work, the slices
        // that were not interrupted.
        let (slices, blocks) = (frames / 256 / 8, 8);
        let mut fastest = f64::INFINITY;
        for _ in 0..slices {
            let began = Instant::now();
            for _ in 0..blocks {
                player.render(&tables, &mut block);
                black_box(&block);
            }
            fastest = fastest.min(began.elapsed().as_secs_f64());
        }
        assert_eq!(player.sounding(), voices);
        let voice_samples = (blocks * 256) as f64 * voices as f64;
        let ns = fastest * 1e9 / voice_samples;
        let share = ns * 1e-9 * f64::from(rate) * voices as f64;
        let budget = 0.5 / (ns * 1e-9);
        println!(
            "| {rate} | {ns:.1} | {:.0}% | {:.0} |",
            share * 100.0,
            budget
        );
    }
}
