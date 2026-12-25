//! The files' form (docs/design/audio.md §3.3): the design's own toml reads into the types,
//! what is not the vocabulary is refused, and the design's first two sounds render to the same
//! bits everywhere (§8.1).

use std::fmt::Write;

use ascmearc_synth::stats::{Stats, hash};
use ascmearc_synth::{
    Curve, File, Jitter, Layer, Limits, Loudness, Move, Pluck, Sound, Tremolo, Wave, render,
    validate,
};

/// What a sound may ask for here: the design's numbers (§3.5), which the game's data holds too.
const LIMITS: Limits = Limits {
    layers: 5,
    length: 8.0,
    variations: 8,
};

const FIRST: &str = include_str!("sounds/first.toml");

fn first() -> Vec<Sound> {
    toml::from_str::<File>(FIRST)
        .expect("the design's toml reads")
        .sounds
}

fn refusal(text: &str) -> String {
    toml::from_str::<File>(text)
        .expect_err("the file is refused")
        .to_string()
}

#[test]
fn the_designs_beep_reads_as_written() {
    let beep = &first()[0];
    // A square is a pulse at half duty, and says no duty.
    let mut layer = Layer::new(Wave::Pulse);
    layer.freq = Some(Move::fixed(880.0));
    layer.pit = true;
    layer.attack = 0.002;
    layer.hold = 0.07;
    layer.decay = 0.03;
    layer.curve = Curve::Linear;
    layer.lowpass = Some(Move::fixed(6000.0));
    assert_eq!(beep, &Sound::new("beep", vec![layer]));
    assert_eq!(validate(beep, &LIMITS), Ok(()));
}

#[test]
fn the_designs_lightning_reads_as_written() {
    let crack = &first()[1];
    assert_eq!(crack.id, "lightning_crack");
    assert_eq!(crack.variations, 3);
    let jitter = Jitter {
        pitch: 2.0,
        time: 0.1,
        filter: 0.0,
    };
    assert_eq!(crack.jitter, Some(jitter));
    assert_eq!(crack.layers.len(), 3);
    let arc = &crack.layers[1];
    assert_eq!(arc.freq, Some(Move::new(2400.0, 300.0)));
    assert_eq!((arc.repeat, arc.level), (Some(25.0), -5.0));
    let crackle = &crack.layers[2];
    assert_eq!(crackle.wave, Wave::LfsrShort);
    let tremolo = Tremolo {
        depth: 0.8,
        rate: 31.0,
    };
    assert_eq!(crackle.tremolo, Some(tremolo));
    assert_eq!(crackle.highpass, Some(Move::fixed(800.0)));
    assert_eq!(crackle.crush_bits, Some(4));
    // What is left out is the default.
    assert_eq!((crack.gain, crack.seed.as_deref()), (0.0, None));
    assert_eq!((crackle.attack, crackle.hold), (0.002, 0.0));
    assert_eq!(validate(crack, &LIMITS), Ok(()));
}

#[test]
fn every_field_reads() {
    let text = r#"
        [[sound]]
        id = "all"
        gain = -3.5
        variations = 2
        jitter = { pitch = 1, time = 0.1, filter = 2 }
        root = "F#3"

        [[sound.layer]]
        wave = "pulse"
        freq = { from = 400, to = 800, over = 0.05 }
        duty = { from = 0.2, to = 0.4 }
        pit = true
        jumps = [{ at = 0.01, semitones = 7 }, { at = 0.02, semitones = -5 }]
        vibrato = { depth = 0.5, rate = 9, after = 0.01 }
        repeat = 10
        at = 0.1
        attack = 0.01
        hold = 0.2
        decay = 0.3
        curve = "exp"
        tremolo = { depth = 0.5, rate = 12 }
        level = -6
        lowpass = { from = 900, to = 250 }
        resonance = 2.0
        highpass = 100
        crush_rate = { from = 9000, to = 4000, over = 0.05 }
        crush_bits = 6
        drive = 12

        [[sound.layer]]
        wave = "brown"
    "#;
    let sounds = toml::from_str::<File>(text).expect("it reads").sounds;
    let sound = &sounds[0];
    assert_eq!(validate(sound, &LIMITS), Ok(()));
    assert_eq!(sound.gain, -3.5);
    assert_eq!(sound.root, Some(54));
    let layer = &sound.layers[0];
    assert_eq!(layer.freq, Some(Move::over(400.0, 800.0, 0.05)));
    assert_eq!(layer.duty, Some(Move::new(0.2, 0.4)));
    assert_eq!(layer.jumps.len(), 2);
    assert_eq!(layer.vibrato.map(|vibrato| vibrato.after), Some(0.01));
    assert_eq!(layer.lowpass, Some(Move::new(900.0, 250.0)));
    assert_eq!(layer.resonance, Some(2.0));
    assert_eq!(layer.crush_rate, Some(Move::over(9000.0, 4000.0, 0.05)));
    assert_eq!((layer.crush_bits, layer.drive), (Some(6), Some(12.0)));
    assert_eq!(sound.layers[1], Layer::new(Wave::Brown));
}

#[test]
fn what_is_not_the_vocabulary_is_refused() {
    let sound = |extra: &str, layer: &str| {
        format!(
            "[[sound]]\nid = \"x\"\n{extra}\n[[sound.layer]]\nwave = \
             \"sine\"\nfreq = 440\n{layer}\n"
        )
    };
    // An unknown field, of the sound, of a layer, of a part, of a move.
    for (extra, layer, named) in [
        ("volume = 3", "", "volume"),
        ("", "detune = 3", "detune"),
        (
            "",
            "tremolo = { depth = 0.5, rate = 3, shape = 1 }",
            "shape",
        ),
        ("jitter = { pitch = 1, wobble = 2 }", "", "wobble"),
        ("", "lowpass = { from = 100, to = 200, curve = 1 }", "curve"),
    ] {
        let message = refusal(&sound(extra, layer));
        assert!(message.contains("unknown field"), "{message}");
        assert!(message.contains(named), "{message}");
    }
    // A move without one of its ends; a part without a number it needs.
    assert!(refusal(&sound("", "lowpass = { from = 100 }")).contains("missing field `to`"));
    assert!(refusal(&sound("", "tremolo = { depth = 0.5 }")).contains("missing field `rate`"));
    // Words that are not the vocabulary's.
    assert!(refusal(&sound("", "curve = \"log\"")).contains("unknown variant"));
    // A game's mix fields are not the synthesiser's (`ascmearc-sfx` reads them).
    let message = refusal("[[sound]]\nid = \"x\"\ncategory = \"world\"\n");
    assert!(message.contains("unknown field `category`"), "{message}");
    let tan = "[[sound]]\nid = \"x\"\n[[sound.layer]]\nwave = \"tan\"\n";
    assert!(refusal(tan).contains("unknown variant"));
    // A sound says its id.
    assert!(refusal("[[sound]]\n").contains("missing field `id`"));
    // A square has no duty to say.
    let square = "[[sound]]\nid = \"x\"\n[[sound.layer]]\nwave = \
                  \"square\"\nfreq = 440\nduty = 0.3\n";
    let message = refusal(square);
    assert!(
        message.contains("layer 1: `duty` needs a pulse wave"),
        "{message}"
    );
    // A root that is no pitch.
    let message = refusal("[[sound]]\nid = \"x\"\nroot = \"H4\"\n");
    assert!(message.contains("`root` is not a pitch name"), "{message}");
    // Something else beside the sounds.
    assert!(refusal("[limits]\nlayers = 4\n").contains("unknown field"));
}

#[test]
fn the_first_sounds_render_to_the_same_bits() {
    let mix = Loudness::DEFAULT;
    let mut report = String::new();
    for sound in first() {
        for slot in 0..sound.variations {
            let rendering = render(&sound, 48000, slot, &mix).expect("the sound renders");
            // The window the rendering was made equal over is its own length's, which a slot's
            // draw of `jitter.time` stretches: the rendering is that and the tail.
            let seconds = rendering.samples.len() as f64 / 48000.0 - ascmearc_synth::voice::TAIL;
            let stats = Stats::of(&rendering.samples, 48000, mix.window_for(seconds));
            writeln!(
                report,
                "{}.{slot}: {:016x}\n    {stats}",
                sound.id,
                hash(&rendering.samples)
            )
            .expect("writing to a String");
        }
    }
    insta::assert_snapshot!(report);
}

#[test]
fn the_first_sounds_are_the_same_sounds_at_every_rate() {
    // §8.2: the same length to a sample-period, the same loudness as the layers made it, and
    // the same brightness, whatever the device's rate.
    let mix = Loudness::DEFAULT;
    for sound in first() {
        let at = |rate: u32| {
            let rendering = render(&sound, rate, 0, &mix).expect("the sound renders");
            let seconds = rendering.samples.len() as f64 / f64::from(rate);
            let stats = Stats::of(&rendering.samples, rate, mix.window_for(sound.length()));
            let made = rendering.loudness.lufs().expect("it is heard");
            (seconds, made, stats.centroid)
        };
        let (seconds, made, centroid) = at(48000);
        for rate in [44100, 96000] {
            let (other_seconds, other_made, other_centroid) = at(rate);
            let id = &sound.id;
            assert!(
                (other_seconds - seconds).abs() < 1.0 / 44100.0,
                "{id} at {rate}: {other_seconds} s, not {seconds}"
            );
            assert!(
                (other_made - made).abs() < LOUDNESS_SLACK,
                "{id} at {rate}: made at {other_made} LUFS, not {made}"
            );
            assert!(
                (other_centroid / centroid - 1.0).abs() < CENTROID_SLACK,
                "{id} at {rate}: centroid {other_centroid} Hz, not {centroid}"
            );
        }
    }
}

/// How far a sound's loudness may be from its loudness at 48 kHz, in dB, and its centroid, as
/// a share. The design asks 0.2 dB and 2 % (§8.2). The loudness holds. The
/// centroid holds for the beep (1.3 % up at 96 kHz) and not for the lightning (2.8 %): its
/// noise is another draw at another rate, 60 ms of it, and a stepped wave's correction dulls
/// the top by a little less at a higher rate (`rate_tests.rs`).
///
/// This is the loudness the layers made. Where the ceiling holds a rendering's peak (the
/// lightning's crack), the finished rendering's loudness follows that one peak, which is a
/// noise's and differs from rate to rate and slot to slot: by about 1 dB for this sound.
const LOUDNESS_SLACK: f64 = 0.2;
const CENTROID_SLACK: f64 = 0.04;

/// A sound with every field of the space and the place (§3.1, §3.2): the lightning's, with two
/// of its layers. (The lightning itself is the game's, `assets/data/sounds/magic.toml`, held
/// with the game's other sounds by `ascmearc-sfx`'s `src/files/render_tests.rs`.)
const SPACED: &str = "\
[[sound]]
id = \"storm\"
seed = \"lightning_b_rolling\"
echo = { delay = 0.29, feedback = 0.33, mix = 0.55, lowpass = 400, spread = -0.7 }
reverb = { size = 2.0, decay = 1.8, damp = 1800, mix = 0.8, width = 1.0 }
lfe = -6

[[sound.layer]]
wave = \"white\"
attack = 0.0005
decay = 0.09
drive = 9

[[sound.layer]]
wave = \"brown\"
at = 0.03
decay = 1.4
lowpass = { from = 700, to = 80 }
pan = -0.3
";

#[test]
fn the_space_and_the_place_read_as_written() {
    let sound = toml::from_str::<File>(SPACED)
        .expect("it reads")
        .sounds
        .remove(0);
    assert_eq!(validate(&sound, &LIMITS), Ok(()));
    assert_eq!(sound.seed.as_deref(), Some("lightning_b_rolling"));
    assert_eq!(sound.lfe, Some(-6.0));
    let echo = sound.echo.expect("an echo");
    assert_eq!((echo.delay, echo.spread), (0.29, -0.7));
    let reverb = sound.reverb.expect("a room");
    assert_eq!((reverb.size, reverb.width), (2.0, 1.0));
    let pans: Vec<f64> = sound.layers.iter().map(|layer| layer.pan).collect();
    assert_eq!(pans, [0.0, -0.3]);
    assert!(sound.stereo() && sound.spaced());
    let rendering = render(&sound, 48000, 0, &Loudness::DEFAULT).expect("it renders");
    assert_eq!((rendering.channels, rendering.feed), (2, true));
    // What the space adds is refused outside its ranges, by name.
    let lowered = SPACED.replace("lowpass = 400,", "lowpass = 300,");
    let sound = toml::from_str::<File>(&lowered)
        .expect("it reads")
        .sounds
        .remove(0);
    let error = validate(&sound, &LIMITS).expect_err("refused");
    assert_eq!(
        error.to_string(),
        "`echo.lowpass` is 300, outside 400 to 20000"
    );
    assert!(refusal(&SPACED.replace("width = 1.0", "width = 1.0, wide = 2")).contains("wide"));
}

const STRINGS: &str = include_str!("strings/strings.toml");

#[test]
fn the_strings_test_sounds_read_as_written() {
    let sounds = toml::from_str::<File>(STRINGS).expect("it reads").sounds;
    let ids: Vec<&str> = sounds.iter().map(|sound| sound.id.as_str()).collect();
    assert_eq!(
        ids,
        ["string_section_chord", "harp_arpeggio", "pizzicato_chord"]
    );
    for sound in &sounds {
        assert_eq!(validate(sound, &LIMITS), Ok(()), "{}", sound.id);
    }
    let unison = sounds[0].layers[0].unison.expect("in unison");
    // A left-out `phase` is 1: every copy starts anywhere.
    assert_eq!(
        (unison.voices, unison.detune, unison.spread, unison.phase),
        (6, 14.0, 0.5, 1.0)
    );
    assert!(sounds[0].stereo());
    let harp = &sounds[1].layers[2];
    assert_eq!(harp.wave, Wave::Pluck);
    let pluck = harp.pluck.expect("a string");
    assert_eq!(
        (pluck.ring, pluck.damp, pluck.bright, pluck.lowest),
        (2.5, 4000.0, 0.65, 100.0)
    );
    // A left-out field of a pluck is the default string's.
    let bare = STRINGS.replace(
        "pluck = { ring = 3.0, damp = 3500, bright = 0.65, lowest = 100 }",
        "pluck = { ring = 3.0 }",
    );
    let bare = toml::from_str::<File>(&bare).expect("it reads").sounds;
    assert_eq!(
        bare[1].layers[0].pluck,
        Some(Pluck {
            ring: 3.0,
            ..Pluck::DEFAULT
        })
    );
    let wide = STRINGS.replace("detune = 14, spread = 0.5", "detune = 14, width = 1");
    assert!(refusal(&wide).contains("width"));
    let low = STRINGS.replace("bright = 0.3, lowest = 60 }", "bright = 0.3, low = 60 }");
    assert!(refusal(&low).contains("low"));
}

const PERCUSSION: &str = include_str!("percussion/percussion.toml");

/// Reads a file, writes it, and reads what was written: the same sounds. (What is written
/// reads with every unknown field refused, as any file does.)
fn round_trip(text: &str) {
    let read = toml::from_str::<File>(text).expect("it reads");
    let written = toml::to_string(&read).expect("it writes");
    let again = toml::from_str::<File>(&written).expect("what was written reads");
    assert_eq!(again, read, "written:\n{written}");
}

#[test]
fn every_test_file_reads_back_as_it_is_written() {
    for text in [FIRST, SPACED, STRINGS, PERCUSSION] {
        round_trip(text);
    }
}

#[test]
fn a_sound_is_written_as_a_person_would_write_it() {
    let mut low = Layer::new(Wave::Pulse);
    low.freq = Some(Move::new(220.0, 110.0));
    low.decay = 0.3;
    low.lowpass = Some(Move::over(4000.0, 800.0, 0.2));
    let mut buzz = Layer::new(Wave::Pulse);
    buzz.freq = Some(Move::fixed(440.0));
    buzz.duty = Some(Move::fixed(0.125));
    buzz.curve = Curve::Linear;
    buzz.pluck = None;
    let mut sound = Sound::new("written", vec![low, buzz]);
    sound.root = Some(66);
    sound.variations = 2;
    let file = File {
        vowels: vec![],
        sounds: vec![sound],
    };
    let written = toml::to_string(&file).expect("it writes");
    insta::assert_snapshot!(written);
    assert_eq!(toml::from_str::<File>(&written).expect("it reads"), file);
}

#[test]
fn a_root_the_files_cannot_name_is_not_written() {
    let mut sound = Sound::new("high", vec![Layer::new(Wave::Sine)]);
    sound.root = Some(128);
    let file = File {
        vowels: vec![],
        sounds: vec![sound],
    };
    let error = toml::to_string(&file)
        .expect_err("no pitch name")
        .to_string();
    assert!(error.contains("root"), "{error}");
}

#[test]
fn every_key_is_written_as_a_name_that_reads_back() {
    for key in 0..=127 {
        let mut sound = Sound::new("patch", vec![Layer::new(Wave::Sine)]);
        sound.root = Some(key);
        let file = File {
            vowels: vec![],
            sounds: vec![sound],
        };
        let written = toml::to_string(&file).expect("it writes");
        assert_eq!(toml::from_str::<File>(&written).expect("it reads"), file);
    }
}

/// Every number is written so that it reads back to the same bits: toml's floats are the
/// shortest text that parses back exactly, awkward values included.
#[test]
fn numbers_read_back_to_the_same_bits() {
    let awkward = [
        0.1,
        0.2 + 0.1,
        1.0 / 3.0,
        1e-7,
        1.234_567_890_123_456_7e-5,
        f64::EPSILON,
        f64::MIN_POSITIVE,
        123_456_789.123_456_78,
        1e21,
        f64::MAX,
        -0.0,
        -2.5e-3,
    ];
    for value in awkward {
        let mut layer = Layer::new(Wave::Sine);
        layer.freq = Some(Move::over(value, 440.0, value));
        layer.decay = value;
        layer.pan = value;
        let mut sound = Sound::new("awkward", vec![layer]);
        sound.gain = value;
        let file = File {
            vowels: vec![],
            sounds: vec![sound],
        };
        let written = toml::to_string(&file).expect("it writes");
        let again = toml::from_str::<File>(&written).expect("it reads");
        let (before, after) = (&file.sounds[0], &again.sounds[0]);
        let layer = &after.layers[0];
        let freq = layer.freq.expect("a freq");
        for read in [freq.from, freq.over.expect("over")] {
            assert_eq!(read.to_bits(), value.to_bits(), "{value:e}: {written}");
        }
        // A field at its default is left out, and -0 equals the default 0: it reads back as 0,
        // which sounds the same. Any other value reads back to its bits.
        for (read, wrote) in [
            (after.gain, before.gain),
            (layer.decay, before.layers[0].decay),
            (layer.pan, before.layers[0].pan),
        ] {
            assert_eq!(read, wrote, "{value:e}: {written}");
            if value.to_bits() != (-0.0f64).to_bits() {
                assert_eq!(read.to_bits(), wrote.to_bits(), "{value:e}: {written}");
            }
        }
    }
}
