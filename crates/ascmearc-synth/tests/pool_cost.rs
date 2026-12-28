//! What the full pool of note voices costs (docs/design/music.md §9.4, §11.5): `voices` notes
//! of a two-layer patch with its filter, every one sounding, with a gain ramp and a channel's
//! gain and pan curves on the grid, rendered in blocks of 256 frames at 48, 192, 384, and 768
//! kHz. It prints nanoseconds a voice-sample, a core's share, and the budget that half a core
//! allows (`[music].budget`, voice-samples a second). Then the same for the strings' patches
//! (docs/design/synth-orchestra/strings.md): that patch with its saw as a section of six
//! copies, and a plucked string.
//!
//! Then the cost model's calibration (`ascmearc_synth::cost`, docs/dev/music.md "The budget"):
//! each stage alone (`the_stages_cost`), and each patch of the sound files `PATCHES` names (the
//! game's: `assets/data/sounds/music.toml` and `organ.toml`) against what the model says
//! (`the_shipped_patches_cost`), and each one with unison copies as a section's players
//! (`section.rs`: 80 voices as five notes of 16 players) against `cost::player`.
//!
//! A measurement, not a check: ignored by default, and run in release.
//!
//! ```sh
//! PATCHES=$PWD/assets/data/sounds/music.toml:$PWD/assets/data/sounds/organ.toml \
//!   cargo test -p ascmearc-synth --release --test pool_cost -- --ignored --nocapture
//! ```

use std::hint::black_box;
use std::time::Instant;

use ascmearc_synth::cost::UNIT;
use ascmearc_synth::player::{Param, Patch, Player, Ramp, Setup, Start, Tables};
use ascmearc_synth::sound::{Part, Singer, Vowel};
use ascmearc_synth::{
    Breath, File, Formant, Layer, Move, Onset, Partial, Phone, Pluck, Scoop, Sound, Tremolo,
    Unison, Vibrato, Wave, cost,
};

struct Lists {
    ramps: Vec<Ramp>,
    curves: Vec<Ramp>,
    phones: Vec<Phone>,
}

impl Tables for Lists {
    fn ramp(&self, index: u32) -> Ramp {
        self.ramps[index as usize]
    }

    fn curve(&self, index: u32) -> Ramp {
        self.curves[index as usize]
    }

    fn phone(&self, index: u32) -> Phone {
        self.phones[index as usize]
    }
}

/// The planning figure's voice: two layers, one through a moving resonant low-pass.
fn patch() -> Sound {
    let mut sound = Sound::new(
        "strings",
        vec![
            {
                let mut layer = Layer::new(Wave::Saw);
                layer.freq = Some(Move::fixed(440.0));
                layer.vibrato = Some(Vibrato {
                    depth: 0.15,
                    rate: 5.5,
                    after: 0.2,
                });
                layer.attack = 0.05;
                layer.decay = 0.3;
                layer.lowpass = Some(Move::over(5000.0, 2000.0, 2.0));
                layer.resonance = Some(1.5);
                layer
            },
            {
                let mut layer = Layer::new(Wave::Pulse);
                layer.freq = Some(Move::fixed(880.0));
                layer.duty = Some(Move::fixed(0.3));
                layer.level = -12.0;
                layer.attack = 0.05;
                layer.decay = 0.3;
                layer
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
    saw.formants[..3].copy_from_slice(&[
        formant(450.0, 4.0, 1.5),
        formant(1100.0, 10.0, 5.0),
        formant(2900.0, 7.0, 6.0),
    ]);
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
        vec![{
            let mut layer = Layer::new(Wave::Pluck);
            layer.freq = Some(Move::fixed(440.0));
            layer.pluck = Some(Pluck {
                ring: 3.0,
                damp: 4000.0,
                bright: 0.6,
                lowest: 30.0,
            });
            layer.attack = 0.001;
            layer.decay = 0.3;
            layer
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

/// A section of `voices` copies spread across the two lanes.
fn spread(voices: u32) -> Unison {
    Unison {
        voices,
        detune: 14.0,
        spread: 0.7,
        phase: 1.0,
    }
}

/// One layer of `wave` at A4 on its own, with `edit` made to it: a stage alone.
fn alone(wave: Wave, edit: impl Fn(&mut Layer)) -> Sound {
    let mut layer = {
        let mut layer = Layer::new(wave);
        layer.freq = Some(Move::fixed(440.0));
        layer.attack = 0.05;
        layer.decay = 0.3;
        layer
    };
    edit(&mut layer);
    let mut sound = Sound::new("stage", vec![layer]);
    sound.root = Some(69);
    sound
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn the_stages_cost() {
    let partials = |n: usize| {
        (0..n)
            .map(|k| Partial {
                ratio: 1.0 + k as f64 * 0.73,
                level: 0.0,
                attack: 0.0,
                decay: None,
            })
            .collect::<Vec<_>>()
    };
    let formant = |freq| {
        Some(Formant {
            freq,
            gain: 6.0,
            q: 2.0,
        })
    };
    let breath = Breath {
        level: -30.0,
        centre: 2000.0,
        q: None,
        onset: None,
    };
    let sung = |l: &mut Layer| {
        let mut singer = Singer::new(Part::Alto, Vowel::Ah);
        singer.formants = Some([[800.0, 0.0, 80.0]; 5]);
        singer.waver = 10.0;
        l.singer = Some(Box::new(singer));
        l.vibrato = Some(Vibrato {
            depth: 0.5,
            rate: 5.5,
            after: 0.2,
        });
    };
    let stages: Vec<(&str, Sound)> = vec![
        ("the planning voice", patch()),
        ("a sine", alone(Wave::Sine, |_| {})),
        ("a saw", alone(Wave::Saw, |_| {})),
        ("two sines", {
            let mut s = alone(Wave::Sine, |_| {});
            s.layers.push(s.layers[0].clone());
            s
        }),
        (
            "a saw of 8 copies",
            alone(Wave::Saw, |l| {
                l.unison = Some(Unison {
                    voices: 8,
                    detune: 14.0,
                    spread: 0.0,
                    phase: 1.0,
                });
            }),
        ),
        (
            "a sine of 16 partials",
            alone(Wave::Sine, |l| l.partials = partials(16)),
        ),
        (
            "a saw through a low-pass",
            alone(Wave::Saw, |l| l.lowpass = Some(Move::fixed(2000.0))),
        ),
        (
            "a saw through a moving low-pass",
            alone(Wave::Saw, |l| {
                l.lowpass = Some(Move::over(5000.0, 2000.0, 2.0))
            }),
        ),
        (
            "a saw of 8 copies, spread (two lanes)",
            alone(Wave::Saw, |l| l.unison = Some(spread(8))),
        ),
        (
            "a saw of 8 copies, spread, low-pass and high-pass",
            alone(Wave::Saw, |l| {
                l.unison = Some(spread(8));
                l.lowpass = Some(Move::fixed(2000.0));
                l.highpass = Some(Move::fixed(100.0));
            }),
        ),
        (
            "a saw of 8 copies, spread, a moving low-pass",
            alone(Wave::Saw, |l| {
                l.unison = Some(spread(8));
                l.lowpass = Some(Move::over(5000.0, 2000.0, 2.0));
            }),
        ),
        (
            "a saw of 8 copies, spread, low-pass, bright",
            alone(Wave::Saw, |l| {
                l.unison = Some(spread(8));
                l.lowpass = Some(Move::fixed(2000.0));
                l.bright = Some(0.07);
            }),
        ),
        (
            "a saw of 8 copies, spread, three formants",
            alone(Wave::Saw, |l| {
                l.unison = Some(spread(8));
                l.formants[..3].copy_from_slice(&[
                    formant(500.0),
                    formant(1500.0),
                    formant(3000.0),
                ]);
            }),
        ),
        (
            "a saw, low-pass and high-pass",
            alone(Wave::Saw, |l| {
                l.lowpass = Some(Move::fixed(2000.0));
                l.highpass = Some(Move::fixed(100.0));
            }),
        ),
        (
            "a saw, three formants",
            alone(Wave::Saw, |l| {
                l.formants[..3].copy_from_slice(&[
                    formant(500.0),
                    formant(1500.0),
                    formant(3000.0),
                ]);
            }),
        ),
        (
            "a saw, a breath",
            alone(Wave::Saw, |l| l.breath = Some(breath)),
        ),
        (
            "a saw, low-pass, bright",
            alone(Wave::Saw, |l| {
                l.lowpass = Some(Move::fixed(2000.0));
                l.bright = Some(0.07);
            }),
        ),
        (
            "a saw, a tremolo",
            alone(Wave::Saw, |l| {
                l.tremolo = Some(Tremolo {
                    depth: 0.3,
                    rate: 6.0,
                });
            }),
        ),
        (
            "a saw, a vibrato",
            alone(Wave::Saw, |l| {
                l.vibrato = Some(Vibrato {
                    depth: 0.1,
                    rate: 5.0,
                    after: 0.0,
                });
            }),
        ),
        (
            "a pluck",
            alone(Wave::Pluck, |l| {
                l.pluck = Some(Pluck {
                    ring: 3.0,
                    damp: 4000.0,
                    bright: 0.6,
                    lowest: 30.0,
                })
            }),
        ),
        ("white noise", alone(Wave::White, |l| l.freq = None)),
        ("a glottis", alone(Wave::Glottal, |_| {})),
        ("a glottis, a singer with words", alone(Wave::Glottal, sung)),
        (
            "a glottis, a still singer with words",
            alone(Wave::Glottal, |l| {
                sung(l);
                l.vibrato = None;
            }),
        ),
    ];
    let base = cost_at(&patch(), &[48_000])[0];
    println!("| Stage | ns a voice-sample | Against the planning voice | The model |");
    println!("|---|---|---|---|");
    for (what, sound) in stages {
        let ns = cost_at(&sound, &[48_000])[0];
        println!(
            "| {what} | {ns:.1} | {:.3} | {:.3} |",
            ns / base,
            f64::from(cost(&sound)) / f64::from(UNIT)
        );
    }
}

#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn the_shipped_patches_cost() {
    // The sound files named by `PATCHES` (paths, `:` between them): the game's are the
    // orchestra's file and the portative's own.
    let Ok(paths) = std::env::var("PATCHES") else {
        println!("PATCHES names no sound files: nothing to measure");
        return;
    };
    let texts: Vec<String> = (paths.split(':'))
        .map(|path| std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}")))
        .collect();
    // The game's mix fields, which the synthesiser's form refuses, are left out.
    let files = texts.iter().map(|text| {
        let mut file: toml::Table = toml::from_str(text).expect("the patches read");
        for sound in (file.get_mut("sound").into_iter()).flat_map(|x| x.as_array_mut().unwrap()) {
            let sound = sound.as_table_mut().expect("a sound");
            sound.remove("category");
            sound.remove("spatial");
        }
        file.try_into().expect("the patches read")
    });
    let files: Vec<File> = files.collect();
    // A singer's formants are rows of `vowels.toml`, named beside its patches' file.
    let vowels: Vec<_> = files.iter().flat_map(|file| file.vowels.clone()).collect();
    let sounds = files
        .into_iter()
        .flat_map(|file| file.sounds)
        .map(|mut sound| {
            sound.give_vowels(&vowels);
            sound
        });
    let base = cost_at(&patch(), &[48_000])[0];
    println!("planning voice: {base:.1} ns a voice-sample");
    println!("| Patch | ns a voice-sample | Against the planning voice | The model |");
    println!("|---|---|---|---|");
    for sound in sounds {
        let ns = cost_at(&sound, &[48_000])[0];
        let model = f64::from(cost(&sound)) / f64::from(UNIT);
        let flag = if ns / base > model { "  UNDER" } else { "" };
        println!(
            "| {} | {ns:.1} | {:.3} | {model:.3}{flag} |",
            sound.id,
            ns / base
        );
        if sound.layers.iter().any(|layer| layer.unison.is_some()) {
            let ns = cost_of(&sound, &[48_000], 16)[0];
            let model = f64::from(ascmearc_synth::cost::player(&sound)) / f64::from(UNIT);
            let flag = if ns / base > model { "  UNDER" } else { "" };
            println!(
                "| {} as a player | {ns:.1} | {:.3} | {model:.3}{flag} |",
                sound.id,
                ns / base
            );
        }
    }
}

fn measure(what: &str, sound: Sound) {
    println!("80 voices of {what}, blocks of 256 frames:");
    println!("| Rate | ns a voice-sample | A core's share | Half a core's budget |");
    println!("|---|---|---|---|");
    let rates = [48000_u32, 192_000, 384_000, 768_000];
    for (rate, ns) in rates.iter().zip(cost_at(&sound, &rates)) {
        let share = ns * 1e-9 * f64::from(*rate) * 80.0;
        let budget = 0.5 / (ns * 1e-9);
        println!(
            "| {rate} | {ns:.1} | {:.0}% | {:.0} |",
            share * 100.0,
            budget
        );
    }
}

/// Nanoseconds a voice-sample of 80 voices of `sound`, at each rate.
fn cost_at(sound: &Sound, rates: &[u32]) -> Vec<f64> {
    cost_of(sound, rates, 1)
}

/// Nanoseconds a voice-sample of 80 voices of `sound`, at each rate: 80 notes, or as many notes
/// of a section of `players` (which divides 80).
fn cost_of(sound: &Sound, rates: &[u32], players: u16) -> Vec<f64> {
    let sound = sound.clone();
    // A singer has words: five times a second a vowel, and in turn an m and all a consonant may have.
    let sung = sound.layers.iter().any(|layer| layer.singer.is_some());
    let voices = 80;
    let setup = Setup {
        patches: vec![Patch { sound, level: 0.0 }],
        voices,
        plucked: usize::MAX,
        steal_fade: 0.008,
        players: ascmearc_synth::section::Players::DEFAULT,
    };
    let mut ramps = vec![Ramp {
        from: 0,
        to: 1 << 40,
        start: 0.0,
        end: -6.0,
        param: Param::Gain,
    }];
    for k in 0..if sung { 200 } else { 0 } {
        let from = k * i64::from(rates[0]) / 5;
        let sound = |param, start| Ramp {
            from,
            to: from + i64::from(rates[0]) / 10,
            start,
            end: 1.0,
            param,
        };
        ramps.extend([
            sound(Param::Vowel, 1.0),
            sound(Param::Consonant, (k % 2 * 2) as f64),
        ]);
    }
    let last = ramps.len() as u32;
    let mut hum = Phone {
        mouth: [[1000.0, 0.5, 20.0]; 5],
        ..Phone::default()
    };
    (hum.into, hum.out, hum.shut) = (0.04, 0.04, 0.012);
    (hum.nose, hum.dip) = ([270.0, -1.0, 100.0], [1000.0, 300.0]);
    let mut rolled = hum;
    (rolled.nose, rolled.dip) = ([0.0; 3], [0.0; 2]);
    (rolled.noise, rolled.beats) = ([5000.0, 0.0, -20.0, 3000.0], [27.0, 11.0, 0.2, 0.75]);
    rolled.breath = [-10.0, 0.5];
    let vowel = Phone {
        mouth: [
            [800.0, 0.0, 80.0],
            [1150.0, -4.0, 90.0],
            [2800.0, -20.0, 120.0],
            [3500.0, -36.0, 130.0],
            [4950.0, -60.0, 140.0],
        ],
        ..Phone::default()
    };
    let tables = Lists {
        phones: vec![hum, vowel, rolled],
        ramps,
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
    let mut out = Vec::new();
    for &rate in rates {
        let mut player = Player::new(&setup, rate).expect("the setup is accepted");
        let frames = (seconds * f64::from(rate)) as u64;
        for index in 0..(voices / usize::from(players)) as u64 {
            let start = Start {
                patch: 0,
                seed: index,
                length: frames * 2,
                pitch: 36.0 + index as f64 * 0.5,
                gain_db: -12.0,
                age: 0,
                ramps: 0..last,
                gain: 0..1,
                pan: 1..2,
                origin: 0,
                players,
                section: index,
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
        out.push(fastest * 1e9 / voice_samples);
    }
    out
}

/// Music's hall (docs/dev/music.md "The hall"): its two rooms a sample, at the shipped
/// numbers, against a piece's voices. Once a stream, not once a voice: the fastest of many
/// slices of a second of noise.
#[test]
#[ignore = "a measurement: run in release with --ignored --nocapture"]
fn the_hall_costs() {
    let reverb = ascmearc_synth::Reverb {
        size: 2.5,
        decay: 2.2,
        damp: 5000.0,
        mix: 0.5,
        width: 1.0,
    };
    for rate in [48_000_u32, 192_000] {
        let mut hall = ascmearc_synth::Hall::new(&reverb, f64::from(rate));
        let input: Vec<f64> = (0..rate)
            .map(|n| f64::from((n.wrapping_mul(2_654_435_761) >> 8) % 2001) / 1000.0 - 1.0)
            .collect();
        let mut fastest = f64::INFINITY;
        for _ in 0..20 {
            let start = Instant::now();
            let mut sum = 0.0;
            for &x in &input {
                let (a, b) = hall.tick(black_box(x));
                sum += a + b;
            }
            black_box(sum);
            fastest = fastest.min(start.elapsed().as_secs_f64() / f64::from(rate));
        }
        println!(
            "the hall at {rate} Hz: {:.1} ns a sample, {:.2}% of a core",
            fastest * 1e9,
            fastest * f64::from(rate) * 100.0
        );
    }
}
