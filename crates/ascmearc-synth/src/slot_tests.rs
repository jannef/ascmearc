//! Slots and jitter against their definitions (docs/design/audio.md §3.4), and the loader's
//! refusals of a sound's own fields, each naming its field (§8.2).

use crate::check::{Problem, range, validate};
use crate::loudness::Loudness;
use crate::slot::{Shift, seed};
use crate::sound::{Category, Jitter, Jump, Layer, Limits, Move, Sound, Wave};
use crate::stats::hash;
use crate::test_support::{sound, steady, voiced};
use crate::voice::{TAIL, Voice, render};

fn jitter(pitch: f64, time: f64, filter: f64) -> Option<Jitter> {
    Some(Jitter {
        pitch,
        time,
        filter,
        gain: 0.0,
    })
}

/// A tone through a low-pass: every part of the jitter has something to move.
fn tone() -> Sound {
    let layer = Layer {
        lowpass: Some(Move::fixed(2000.0)),
        decay: 0.01,
        ..steady(Wave::Sine, Some(440.0), 0.2)
    };
    Sound {
        variations: 4,
        jitter: jitter(2.0, 0.2, 3.0),
        ..Sound::new("tone", Category::World, vec![layer])
    }
}

fn slot_samples(sound: &Sound, slot: u32) -> Vec<f32> {
    let mut voice = Voice::slot(sound, 48000, slot).expect("the slot renders");
    let mut out = vec![0.0; voice.samples()];
    voice.render(&mut out);
    out
}

fn refusal(sound: &Sound) -> String {
    validate(sound, &Limits::DEFAULT)
        .expect_err("the sound is refused")
        .to_string()
}

#[test]
fn a_slots_seed_is_a_hash_of_the_id_and_the_slot() {
    // FNV-1a, 64 bits, written out here a second time: the id's bytes, a zero, the slot's
    // four bytes, low first.
    let fnv = |bytes: &[u8]| {
        bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
    };
    assert_eq!(seed("beep", 0), fnv(b"beep\0\0\0\0\0"));
    assert_eq!(seed("beep", 258), fnv(b"beep\0\x02\x01\0\0"));
    // The same on every platform: a number, not an address.
    assert_eq!(seed("beep", 0), 0x92b1_0578_c9b5_41f7);
    // Other ids and other slots are other seeds; an id's end and a slot do not run together.
    assert_ne!(seed("beep", 0), seed("beep", 1));
    assert_ne!(seed("beep", 0), seed("beet", 0));
    assert_ne!(seed("a", 0x0062), seed("ab", 0));
}

#[test]
fn slot_zero_is_the_sound_as_written() {
    let sound = tone();
    assert_eq!(Shift::of(&sound, 0), Shift::NONE);
    assert_eq!(
        hash(&slot_samples(&sound, 0)),
        hash(&voiced(&sound, 48000, seed("tone", 0)))
    );
    // And every slot of a sound without jitter.
    let plain = Sound {
        jitter: None,
        ..tone()
    };
    assert_eq!(Shift::of(&plain, 3), Shift::NONE);
}

#[test]
fn a_slots_draws_lie_between_the_jitters_ends() {
    let jitter = jitter(2.0, 0.2, 3.0).expect("a jitter");
    let low = Shift::at(&jitter, -1.0, -1.0, -1.0);
    let high = Shift::at(&jitter, 1.0, 1.0, 1.0);
    assert!((low.pitch - 2.0_f64.powf(-2.0 / 12.0)).abs() < 1.0e-15);
    assert!((high.pitch - 2.0_f64.powf(2.0 / 12.0)).abs() < 1.0e-15);
    assert_eq!((low.time, high.time), (0.8, 1.2));
    assert!((high.filter - 2.0_f64.powf(3.0 / 12.0)).abs() < 1.0e-15);
    // No jitter is no shift, to the bit.
    assert_eq!(Shift::at(&jitter, 0.0, 0.0, 0.0), Shift::NONE);

    let mut seen = Vec::new();
    for id in ["tone", "step", "door", "hit", "lightning_crack"] {
        for slot in 1..16 {
            let sound = Sound {
                id: id.to_owned(),
                ..tone()
            };
            let shift = Shift::of(&sound, slot);
            assert!(shift.pitch >= low.pitch && shift.pitch <= high.pitch);
            assert!(shift.time >= low.time && shift.time <= high.time);
            assert!(shift.filter >= low.filter && shift.filter <= high.filter);
            seen.push(shift);
        }
    }
    // The draws use their ranges: both halves of each, and no two slots alike.
    for part in [
        |shift: &Shift| shift.pitch,
        |shift: &Shift| shift.time,
        |shift: &Shift| shift.filter,
    ] {
        assert!(seen.iter().any(|shift| part(shift) < 0.97));
        assert!(seen.iter().any(|shift| part(shift) > 1.03));
    }
    for (index, shift) in seen.iter().enumerate() {
        assert!(!seen[..index].contains(shift));
    }
}

#[test]
fn a_slot_is_stretched_and_tuned_by_its_draws() {
    let sound = tone();
    let rate = 48000.0;
    for slot in 1..4 {
        let shift = Shift::of(&sound, slot);
        let samples = slot_samples(&sound, slot);
        // Its length is the written one times the draw, and the tail.
        let length = 0.001 * shift.time + 0.2 * shift.time + 0.01 * shift.time;
        assert_eq!(samples.len(), ((length + TAIL) * rate).ceil() as usize);
        // Its pitch is the written one times the draw: counted over the hold.
        let from = (0.02 * rate) as usize;
        let to = (0.18 * shift.time * rate) as usize;
        let crossings = samples[from..to]
            .windows(2)
            .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
            .count();
        let heard = crossings as f64 / ((to - from) as f64 / rate);
        let wanted = 440.0 * shift.pitch;
        assert!(
            (heard - wanted).abs() < 8.0,
            "slot {slot}: {heard}, not {wanted}"
        );
    }
    // The same slot is the same bits; another slot is another rendering.
    assert_eq!(
        hash(&slot_samples(&sound, 2)),
        hash(&slot_samples(&sound, 2))
    );
    assert_ne!(
        hash(&slot_samples(&sound, 1)),
        hash(&slot_samples(&sound, 2))
    );
}

#[test]
fn a_noise_differs_between_slots_by_itself() {
    let noise = Sound {
        variations: 3,
        ..Sound::new("hiss", Category::World, vec![Layer::new(Wave::White)])
    };
    assert_eq!(validate(&noise, &Limits::DEFAULT), Ok(()));
    let slots: Vec<u64> = (0..3)
        .map(|slot| hash(&slot_samples(&noise, slot)))
        .collect();
    assert!(slots[0] != slots[1] && slots[1] != slots[2] && slots[0] != slots[2]);
    // All the same length: nothing was stretched.
    assert_eq!(slot_samples(&noise, 0).len(), slot_samples(&noise, 2).len());
}

#[test]
fn a_filters_jitter_moves_its_corner_and_nothing_else() {
    let sound = Sound {
        jitter: jitter(0.0, 0.0, 12.0),
        ..tone()
    };
    let written = slot_samples(&sound, 0);
    let moved = slot_samples(&sound, 1);
    assert_eq!(written.len(), moved.len());
    assert_ne!(hash(&written), hash(&moved));
    // The same sound without its filter is the same in every slot: only the corner moved.
    let mut bare = sound.clone();
    bare.layers[0].lowpass = None;
    bare.jitter = jitter(0.0, 0.0, 0.0);
    bare.variations = 1;
    assert_eq!(validate(&bare, &Limits::DEFAULT), Ok(()));
}

#[test]
fn a_slot_past_the_sounds_last_is_refused() {
    let sound = tone();
    assert!(Voice::slot(&sound, 48000, 3).is_ok());
    let error = Voice::slot(&sound, 48000, 4).expect_err("the fifth of four");
    assert_eq!(error.to_string(), "`slot` is 4, outside 0 to 3");
    assert!(render(&sound, 48000, 4, &Loudness::DEFAULT).is_err());
}

#[test]
fn a_sounds_own_fields_have_ranges() {
    type Set = fn(&mut Sound, f64);
    let fields: [(&str, crate::check::Range, Set); 9] = [
        ("priority", range::PRIORITY, |s, v| s.priority = v as u32),
        ("instances", range::INSTANCES, |s, v| s.instances = v as u32),
        ("cooldown", range::COOLDOWN, |s, v| s.cooldown = v),
        ("gain", range::GAIN, |s, v| s.gain = v),
        ("duck", range::DUCK, |s, v| s.duck = v),
        ("jitter.pitch", range::JITTER_SEMITONES, |s, v| {
            s.jitter.as_mut().expect("a jitter").pitch = v
        }),
        ("jitter.time", range::JITTER_TIME, |s, v| {
            s.jitter.as_mut().expect("a jitter").time = v
        }),
        ("jitter.filter", range::JITTER_SEMITONES, |s, v| {
            s.jitter.as_mut().expect("a jitter").filter = v
        }),
        ("jitter.gain", range::JITTER_GAIN, |s, v| {
            s.jitter.as_mut().expect("a jitter").gain = v
        }),
    ];
    for (field, range, set) in fields {
        // Both ends are in, and a step past either is out, with the field named.
        for inside in [range.min, range.max] {
            let mut sound = tone();
            set(&mut sound, inside);
            if let Err(error) = validate(&sound, &Limits::DEFAULT) {
                assert_ne!(error.field, field, "{inside} is in the range");
            }
        }
        for outside in [range.min - 1.0, range.max + 1.0, f64::NAN] {
            // (A count cannot be under zero or not a number.)
            if (outside.is_nan() || outside < 0.0) && matches!(field, "priority" | "instances") {
                continue;
            }
            let mut sound = tone();
            set(&mut sound, outside);
            let error = validate(&sound, &Limits::DEFAULT).expect_err("out of its range");
            assert_eq!((error.layer, error.field), (None, field));
            assert!(matches!(error.problem, Problem::OutOfRange { .. }));
        }
    }
    let mut unnamed = tone();
    unnamed.id.clear();
    assert_eq!(refusal(&unnamed), "`id` is empty");
}

#[test]
fn variations_are_one_to_the_limits_and_need_something_to_vary() {
    let mut sound = tone();
    sound.variations = 0;
    assert_eq!(refusal(&sound), "`variations` is 0, outside 1 to 8");
    sound.variations = 9;
    assert_eq!(refusal(&sound), "`variations` is 9, outside 1 to 8");
    assert_eq!(validate(&sound, &Limits::CEILING), Ok(()));
    sound.variations = 17;
    assert!(validate(&sound, &Limits::CEILING).is_err());

    // Slots with nothing to tell them apart.
    let same = Sound {
        variations: 2,
        jitter: None,
        ..tone()
    };
    assert_eq!(
        refusal(&same),
        "`variations` is above 1 and every rendering would be the same: it needs a `jitter` \
         or a noise"
    );
    // A jitter of loudness alone is applied in the mix: the renderings are still the same.
    let gain_only = Sound {
        jitter: Some(Jitter {
            pitch: 0.0,
            time: 0.0,
            filter: 0.0,
            gain: 3.0,
        }),
        ..same.clone()
    };
    assert_eq!(
        validate(&gain_only, &Limits::DEFAULT).map_err(|e| e.field),
        Err("variations")
    );
    // ...and is all a sound of one slot may have.
    let one = Sound {
        variations: 1,
        ..gain_only
    };
    assert_eq!(validate(&one, &Limits::DEFAULT), Ok(()));
    let one = Sound {
        variations: 1,
        ..tone()
    };
    assert_eq!(refusal(&one), "`jitter.pitch` needs `variations` above 1");
}

#[test]
fn a_jitter_needs_something_to_move() {
    let noise = Sound {
        variations: 2,
        jitter: jitter(1.0, 0.0, 0.0),
        ..Sound::new("hiss", Category::World, vec![Layer::new(Wave::White)])
    };
    assert_eq!(refusal(&noise), "`jitter.pitch` needs a layer with `freq`");
    let unfiltered = Sound {
        jitter: jitter(0.0, 0.0, 1.0),
        ..noise.clone()
    };
    assert_eq!(
        refusal(&unfiltered),
        "`jitter.filter` needs a layer with `lowpass` or `highpass`"
    );
    let timed = Sound {
        jitter: jitter(0.0, 0.1, 0.0),
        ..noise
    };
    assert_eq!(validate(&timed, &Limits::DEFAULT), Ok(()));
}

#[test]
fn a_jitter_that_takes_a_number_out_of_its_range_is_refused_with_both_named() {
    // The design's own lightning had this: the least attack, and times 10 % shorter.
    let mut sound = tone();
    sound.layers[0].attack = 0.0005;
    sound.jitter = jitter(0.0, 0.1, 0.0);
    assert_eq!(
        refusal(&sound),
        "layer 1: `attack` reaches 0.00045000000000000004 with `jitter.time`, outside 0.0005 \
         to 2"
    );
    sound.layers[0].attack = 0.0006;
    assert_eq!(validate(&sound, &Limits::DEFAULT), Ok(()));

    // A pitch near the top, and its jumps, and the jitter on top of both.
    let mut sound = tone();
    sound.layers[0].freq = Some(Move::fixed(8000.0));
    sound.layers[0].jumps = vec![Jump {
        at: 0.05,
        semitones: 11.0,
    }];
    sound.jitter = jitter(2.0, 0.0, 0.0);
    let error = validate(&sound, &Limits::DEFAULT).expect_err("17 kHz");
    assert_eq!((error.layer, error.field), (Some(1), "freq"));
    assert!(matches!(
        error.problem,
        Problem::Jittered {
            jitter: "jitter.pitch",
            ..
        }
    ));
    sound.jitter = jitter(0.5, 0.0, 0.0);
    assert_eq!(validate(&sound, &Limits::DEFAULT), Ok(()));

    // A corner near the bottom of its range.
    let mut sound = tone();
    sound.layers[0].lowpass = Some(Move::new(900.0, 22.0));
    sound.jitter = jitter(0.0, 0.0, 3.0);
    let error = validate(&sound, &Limits::DEFAULT).expect_err("18.5 Hz");
    assert_eq!(error.field, "lowpass.to");
    assert!(
        error
            .to_string()
            .contains("with `jitter.filter`, outside 20 to 20000")
    );

    // The sound's length in its longest slot, against the limit.
    let mut sound = tone();
    sound.layers[0].at = 3.2;
    sound.layers[0].hold = 3.3;
    sound.layers[0].decay = 0.3;
    sound.jitter = jitter(0.0, 0.05, 0.0);
    assert_eq!(validate(&sound, &Limits::DEFAULT), Ok(()));
    sound.jitter = jitter(0.0, 0.2, 0.0);
    let error = validate(&sound, &Limits::DEFAULT).expect_err("8.17 s");
    assert_eq!((error.layer, error.field), (None, "length"));

    // A jump that a longer slot would push past the repeat that starts it over.
    let mut sound = tone();
    sound.layers[0].repeat = Some(20.0);
    sound.layers[0].jumps = vec![Jump {
        at: 0.045,
        semitones: 3.0,
    }];
    sound.jitter = jitter(0.0, 0.2, 0.0);
    let error = validate(&sound, &Limits::DEFAULT).expect_err("0.054 s into a 0.05 s repeat");
    assert_eq!(error.field, "jumps.at");
}

#[test]
fn the_filters_and_the_rough_stages_fields_have_ranges() {
    type Set = fn(&mut Layer, f64);
    let fields: [(&str, crate::check::Range, Set); 7] = [
        ("lowpass", range::CORNER, |l, v| {
            l.lowpass = Some(Move::fixed(v))
        }),
        ("resonance", range::RESONANCE, |l, v| l.resonance = Some(v)),
        ("highpass", range::CORNER, |l, v| {
            l.highpass = Some(Move::fixed(v))
        }),
        ("crush_rate", range::CRUSH_RATE, |l, v| {
            l.crush_rate = Some(Move::fixed(v))
        }),
        ("crush_bits", range::CRUSH_BITS, |l, v| {
            l.crush_bits = Some(v as u32)
        }),
        ("drive", range::DRIVE, |l, v| l.drive = Some(v)),
        ("lowpass.to", range::CORNER, |l, v| {
            l.lowpass = Some(Move::new(1000.0, v))
        }),
    ];
    let base = || Layer {
        lowpass: Some(Move::fixed(1000.0)),
        ..steady(Wave::Saw, Some(440.0), 0.1)
    };
    for (field, range, set) in fields {
        for inside in [range.min, range.max] {
            let mut layer = base();
            set(&mut layer, inside);
            assert_eq!(
                validate(&sound([layer]), &Limits::DEFAULT),
                Ok(()),
                "{field}"
            );
        }
        for outside in [range.min * 0.99 - 0.01, range.max * 1.01 + 1.0, f64::NAN] {
            if outside.is_nan() && field == "crush_bits" {
                continue;
            }
            let mut layer = base();
            set(&mut layer, outside);
            let error = validate(&sound([layer]), &Limits::DEFAULT).expect_err("out of range");
            // (A corner that is not a number is no plain number: its `from` is named.)
            assert_eq!(error.layer, Some(1));
            assert!(error.field.starts_with(field), "{outside}: {}", error.field);
        }
    }
    // A resonance is the low-pass's.
    let mut layer = base();
    layer.lowpass = None;
    layer.resonance = Some(2.0);
    let error = validate(&sound([layer]), &Limits::DEFAULT).expect_err("no low-pass");
    assert_eq!(error.to_string(), "layer 1: `resonance` needs `lowpass`");
    // A move of a corner or of the crush's clock fits in a repeat, as a pitch's does.
    for set in [
        (|l, m| l.highpass = Some(m)) as fn(&mut Layer, Move),
        |l, m| l.crush_rate = Some(m),
    ] {
        let mut layer = base();
        layer.repeat = Some(50.0);
        set(&mut layer, Move::over(500.0, 5000.0, 0.03));
        let error = validate(&sound([layer]), &Limits::DEFAULT).expect_err("0.03 s in 0.02 s");
        assert!(error.field.ends_with(".over"), "{}", error.field);
    }
}
