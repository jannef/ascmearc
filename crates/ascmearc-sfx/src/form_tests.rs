//! The sound files' form: one flat `[[sound]]` entry is the mix's fields and the synthesiser's
//! sound, each field where it belongs; and a mix's numbers have ranges.

use crate::{Category, File, GameSound, Mix, range, validate, validate_mix};
use ascmearc_synth::check::{Problem, Range};
use ascmearc_synth::{Jitter, Layer, Limits, Move, Sound, Wave};

/// The design's numbers (docs/design/audio.md §3.5), which the game's data holds too.
const LIMITS: Limits = Limits {
    layers: 5,
    length: 8.0,
    variations: 8,
};

fn read(text: &str) -> Vec<GameSound> {
    File::parse(text).expect("it reads").sounds
}

fn refusal(text: &str) -> String {
    File::parse(text)
        .expect_err("the file is refused")
        .to_string()
}

#[test]
fn an_entry_is_the_mix_and_the_sound() {
    let sounds = read(
        r#"
        [[sound]]
        id = "all"
        category = "alerts"
        priority = 9
        instances = 3
        cooldown = 1
        spatial = false
        gain = -3.5
        duck = 2
        variations = 2
        jitter = { pitch = 1, time = 0.1, filter = 2, gain = 3 }

        [[sound.layer]]
        wave = "sine"
        freq = 440
        lowpass = 2000
        "#,
    );
    let GameSound { sound, mix } = &sounds[0];
    assert_eq!(
        mix,
        &Mix {
            category: Category::Alerts,
            priority: 9,
            instances: 3,
            cooldown: 1.0,
            spatial: false,
            duck: 2.0,
            jitter_gain: 3.0,
        }
    );
    let mut layer = Layer::new(Wave::Sine);
    layer.freq = Some(Move::fixed(440.0));
    layer.lowpass = Some(Move::fixed(2000.0));
    let mut wanted = Sound::new("all", vec![layer]);
    wanted.gain = -3.5;
    wanted.variations = 2;
    wanted.jitter = Some(Jitter {
        pitch: 1.0,
        time: 0.1,
        filter: 2.0,
    });
    assert_eq!(sound, &wanted);
    assert_eq!(validate(&sounds[0], &LIMITS), Ok(()));
}

#[test]
fn what_is_left_out_is_the_default() {
    let sounds = read(
        "[[sound]]\nid = \"x\"\ncategory = \"world\"\njitter = { gain = 2 }\n\
         [[sound.layer]]\nwave = \"white\"\n",
    );
    let GameSound { sound, mix } = &sounds[0];
    assert_eq!(
        mix,
        &Mix {
            jitter_gain: 2.0,
            ..Mix::new(Category::World)
        }
    );
    // A jitter of loudness alone is the mix's: the sound's moves nothing.
    let none = Jitter {
        pitch: 0.0,
        time: 0.0,
        filter: 0.0,
    };
    assert_eq!(sound.jitter, Some(none));
    // A patch is a sound of category `music`, its mix's fields passed over by the music.
    let patch = read(
        "[[sound]]\nid = \"p\"\ncategory = \"music\"\nroot = \"A4\"\nspatial = false\n\
         [[sound.layer]]\nwave = \"sine\"\nfreq = 440\n",
    );
    assert_eq!(patch[0].mix.category, Category::Music);
    assert_eq!(patch[0].sound.root, Some(69));
}

#[test]
fn what_is_not_the_form_is_refused() {
    // Every sound says its category, one of the buses.
    let message = refusal("[[sound]]\nid = \"x\"\n");
    assert!(message.contains("missing field `category`"), "{message}");
    let message = refusal("[[sound]]\nid = \"x\"\ncategory = \"ambience\"\n");
    assert!(message.contains("unknown variant"), "{message}");
    // A mix's field of the wrong kind; a field neither the mix nor the sound knows.
    let message = refusal("[[sound]]\nid = \"x\"\ncategory = \"world\"\npriority = \"high\"\n");
    assert!(
        message.contains("priority") || message.contains("invalid type"),
        "{message}"
    );
    let message = refusal("[[sound]]\nid = \"x\"\ncategory = \"world\"\nvolume = 3\n");
    assert!(message.contains("unknown field `volume`"), "{message}");
    let message = refusal("[[sound]]\nid = \"x\"\ncategory = \"world\"\njitter = { wobble = 1 }\n");
    assert!(message.contains("unknown field `wobble`"), "{message}");
    // The synthesiser's own refusals come through, the sound named.
    let message = refusal("[[sound]]\nid = \"x\"\ncategory = \"world\"\nroot = \"H4\"\n");
    assert!(message.contains("`root` is not a pitch name"), "{message}");
    assert!(message.contains("sound `x`"), "{message}");
    // A later entry's refusal names that entry's sound (the place shown is the list's start).
    let second = "[[sound]]\nid = \"a\"\ncategory = \"world\"\n[[sound.layer]]\nwave = \"white\"\n\n\
                  [[sound]]\nid = \"b\"\ncategory = \"world\"\nvolume = 3\n";
    let message = refusal(second);
    assert!(
        message.contains("sound `b`: unknown field `volume`"),
        "{message}"
    );
    let message = refusal(&second.replace("world\"\nvolume = 3", "lava\""));
    assert!(
        message.contains("sound `b`: unknown variant `lava`"),
        "{message}"
    );
    // Something else beside the sounds.
    assert!(refusal("[limits]\nlayers = 4\n").contains("unknown field"));
}

#[test]
fn an_error_far_down_a_file_shows_its_own_line() {
    // Two good entries of six lines each, then a third whose fault is on line 16.
    let file = |fault: &str| {
        let good = |id: &str| {
            format!(
                "[[sound]]\nid = \"{id}\"\ncategory = \"world\"\n[[sound.layer]]\nwave = \"white\"\n\n"
            )
        };
        format!(
            "{}{}[[sound]]\nid = \"c\"\ncategory = \"world\"\n{fault}\n",
            good("a"),
            good("b")
        )
    };
    let faults = [
        ("volume = 3", 16, "sound `c`: unknown field `volume`"),
        ("priority = \"high\"", 16, "sound `c`: invalid type"),
        (
            "jitter = { gain = \"lots\" }",
            16,
            "sound `c`: invalid type",
        ),
        // What the synthesiser checks as it makes the sound is shown at the entry.
        ("root = \"H4\"", 13, "sound `c`: `root` is not a pitch name"),
        (
            "[[sound.layer]]\nwave = \"hum\"",
            17,
            "sound `c`: unknown variant `hum`",
        ),
    ];
    for (fault, line, said) in faults {
        let message = refusal(&file(fault));
        assert!(
            message.contains(&format!("at line {line},")),
            "{fault}: {message}"
        );
        assert!(message.contains(said), "{fault}: {message}");
    }
    // A sound with no category is shown at its own entry, not at the file's first.
    let message = refusal(&file("").replace("category = \"world\"\n\n", "\n"));
    assert!(
        message.contains("sound `c`: missing field `category`"),
        "{message}"
    );
    assert!(message.contains("at line 13,"), "{message}");
}

#[test]
fn a_mixs_numbers_have_ranges() {
    type Set = fn(&mut Mix, f64);
    let fields: [(&str, Range, Set); 5] = [
        ("priority", range::PRIORITY, |m, v| m.priority = v as u32),
        ("instances", range::INSTANCES, |m, v| m.instances = v as u32),
        ("cooldown", range::COOLDOWN, |m, v| m.cooldown = v),
        ("duck", range::DUCK, |m, v| m.duck = v),
        ("jitter.gain", range::JITTER_GAIN, |m, v| m.jitter_gain = v),
    ];
    for (field, range, set) in fields {
        // Both ends are in, and a step past either is out, with the field named.
        for inside in [range.min, range.max] {
            let mut mix = Mix::new(Category::World);
            set(&mut mix, inside);
            assert_eq!(validate_mix(&mix), Ok(()), "{field} {inside}");
        }
        for outside in [range.min - 1.0, range.max + 1.0, f64::NAN] {
            // (A count cannot be under zero or not a number.)
            if (outside.is_nan() || outside < 0.0) && matches!(field, "priority" | "instances") {
                continue;
            }
            let mut mix = Mix::new(Category::World);
            set(&mut mix, outside);
            let error = validate_mix(&mix).expect_err("out of its range");
            assert_eq!((error.layer, error.field), (None, field));
            assert!(matches!(error.problem, Problem::OutOfRange { .. }));
        }
    }
    // The mix is checked first, then the sound.
    let sound = GameSound {
        sound: Sound::new("x", Vec::new()),
        mix: Mix {
            duck: 13.0,
            ..Mix::new(Category::World)
        },
    };
    assert_eq!(validate(&sound, &LIMITS).map_err(|e| e.field), Err("duck"));
    let sound = GameSound {
        mix: Mix::new(Category::World),
        ..sound
    };
    assert_eq!(validate(&sound, &LIMITS).map_err(|e| e.field), Err("layer"));
}

/// Every shipped sound's synthesiser part writes in the synthesiser's form and reads back the
/// same: a tool that edits the game's sounds can save them.
#[test]
fn every_shipped_sound_reads_back_as_it_is_written() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data/sounds");
    let mut files = std::fs::read_dir(&folder)
        .expect("the shipped sounds")
        .map(|entry| entry.expect("an entry").path())
        .collect::<Vec<_>>();
    files.sort();
    let (mut count, mut expected) = (0, 0);
    for path in files {
        let text = std::fs::read_to_string(&path).expect("it reads");
        if !text.lines().any(|line| line.starts_with("[[sound]]")) {
            continue;
        }
        let entries = text.lines().filter(|line| line.starts_with("[[sound]]"));
        expected += entries.count();
        let file = ascmearc_synth::File {
            vowels: vec![],
            sounds: read(&text).into_iter().map(|sound| sound.sound).collect(),
        };
        let written = toml::to_string(&file).expect("it writes");
        let again: ascmearc_synth::File = toml::from_str(&written).expect("it reads back");
        assert_eq!(again, file, "{}", path.display());
        count += file.sounds.len();
    }
    // Every entry was read, and there are some.
    assert_eq!(count, expected);
    assert!(count > 0);
}
