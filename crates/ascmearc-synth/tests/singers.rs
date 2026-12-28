//! The singers of `singers.toml`: each a patch that sounds, all its numbers one bounded list, and
//! the choir's sound held to the bit.

use ascmearc_synth::numbers::{numbers, set_numbers};
use ascmearc_synth::player::{NoTables, Param, Patch, Player, Ramp, Setup, Start, Tables};
use ascmearc_synth::section::Players;
use ascmearc_synth::sound::FORMANT_PLACES;
use ascmearc_synth::stats::hash;
use ascmearc_synth::{File, PatchLimits, Sound, validate_patch};

fn singers() -> Vec<Sound> {
    let read = |text| toml::from_str::<File>(text).expect("it reads");
    let rows = read(include_str!("vowels.toml")).vowels;
    let mut sounds = read(include_str!("singers.toml")).sounds;
    for sound in &mut sounds {
        sound.give_vowels(&rows);
    }
    sounds
}

fn player(sound: &Sound, rate: u32) -> Player {
    let setup = Setup {
        patches: vec![Patch {
            sound: sound.clone(),
            level: 0.0,
        }],
        voices: 4,
        plucked: usize::MAX,
        steal_fade: 0.01,
        players: Players::DEFAULT,
    };
    Player::new(&setup, rate).expect("a player")
}

/// Half a second of a section of four on the patch's own root.
fn heard(sound: &Sound) -> Vec<f32> {
    let mut player = player(sound, 48000);
    let root = f64::from(sound.root.expect("a root"));
    let mut note = player.note_start(0, root, 0.4, 0.0);
    note.players = 4;
    player.start(&note, 0);
    let mut out = vec![0.0; 48000];
    player.render(&NoTables, &mut out);
    out
}

#[test]
fn every_singer_sounds_and_its_list_sets_it_back() {
    for sound in singers() {
        validate_patch(&sound, &PatchLimits::CEILING).expect("a patch");
        let peak = heard(&sound)
            .iter()
            .fold(0.0_f32, |peak, x| peak.max(x.abs()));
        assert!(peak > 0.01 && peak.is_finite(), "{}: {peak}", sound.id);
        let list = numbers(&sound);
        for number in &list {
            let inside = (number.low..=number.high).contains(&number.value);
            assert!(inside, "{}: {number:?}", sound.id);
        }
        let mut again = sound.clone();
        set_numbers(&mut again, &list).expect("its own names");
        assert_eq!(again, sound);
    }
}

/// Every float under `value`, by its path in the files' form, lists counted from 1.
fn floats(path: &str, value: &toml::Value, found: &mut Vec<(String, f64)>) {
    match value {
        toml::Value::Float(x) => found.push((path.into(), *x)),
        toml::Value::Array(list) => {
            for (k, value) in list.iter().enumerate() {
                floats(&format!("{path}.{}", k + 1), value, found);
            }
        }
        toml::Value::Table(table) => {
            for (key, value) in table {
                floats(&format!("{path}.{key}"), value, found);
            }
        }
        _ => {}
    }
}

#[test]
fn the_list_has_every_number_of_a_singer_under_its_own_name() {
    let mut sound = singers().swap_remove(8);
    let mut list = numbers(&sound);
    // Each its own value, so that none can pass for another.
    for (k, number) in list.iter_mut().enumerate() {
        let share = (k + 1) as f64 / 1000.0;
        number.value = number.low + share * (number.high - number.low);
    }
    set_numbers(&mut sound, &list).expect("its own names");
    let file = File {
        sounds: vec![sound],
        vowels: vec![],
    };
    let written = toml::Value::try_from(&file).expect("it writes");
    let mut found = Vec::new();
    let singer = &written["sound"][0]["layer"][0]["singer"];
    floats("layer.1.singer", singer, &mut found);
    let name = |path: String| match path.rsplit_once('.') {
        Some((formant, number)) if path.contains("formants") => {
            let which = number.parse::<usize>().expect("a number of three") - 1;
            format!("{formant}.{}", ["freq", "level", "width"][which])
        }
        _ => path,
    };
    let mut found: Vec<_> = found.into_iter().map(|(path, x)| (name(path), x)).collect();
    let mut listed: Vec<_> = (list.into_iter())
        .filter(|number| number.name.starts_with("layer.1.singer."))
        .map(|number| (number.name, number.value))
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    listed.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(found.len() > 100);
    assert_eq!(found, listed);
}

/// An octave up at once, a twentieth of a second into a note.
struct Leap(u32);

impl Tables for Leap {
    fn ramp(&self, _: u32) -> Ramp {
        let at = i64::from(self.0 / 20);
        Ramp {
            param: Param::Pitch,
            from: at,
            to: at + 1,
            start: 0.0,
            end: 12.0,
        }
    }

    fn curve(&self, _: u32) -> Ramp {
        unreachable!("no curves")
    }
}

#[test]
fn a_singer_holds_at_the_ends_of_every_range() {
    let singers = singers();
    // The one with every number, and a growl for its vowels and its drive.
    for (sound, every) in [("neutral", 2), ("neutral", 3), ("growl_b", 3)] {
        let sound = singers.iter().find(|s| s.id == sound).expect("it is there");
        let list = numbers(sound);
        for try_ in 0..24_u64 {
            let mut ends = list.clone();
            for (k, number) in ends.iter_mut().enumerate() {
                // All low, all high, and then a mix of both.
                let bits = (try_ * 97 + k as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                let high = match try_ {
                    0 => false,
                    1 => true,
                    _ => bits >> 63 == 1,
                };
                number.value = if high { number.high } else { number.low };
                // The pitch must stay one a layer may have, and a vowel come after the last.
                if number.name.contains("vibrato.depth") {
                    number.value = number.value.min(0.2);
                } else if number.name.ends_with(".at") && number.name.contains("vowels") {
                    number.value = 0.02;
                }
            }
            let mut sound = sound.clone();
            set_numbers(&mut sound, &ends).expect("its own names");
            let singer = sound.layers[0].singer.as_mut().expect("the singer");
            singer.growl.every = every;
            validate_patch(&sound, &PatchLimits::CEILING).expect("a patch");
            for rate in [8000, 48000, 768_000] {
                let mut player = player(&sound, rate);
                let root = f64::from(sound.root.expect("a root"));
                let start = Start {
                    ramps: 0..1,
                    ..player.note_start(0, root, 0.1, 0.0)
                };
                player.start(&start, 0);
                let mut out = vec![0.0; rate as usize / 4];
                player.render(&Leap(rate), &mut out);
                let bad = out.iter().find(|x| !x.is_finite());
                assert_eq!(bad, None, "{} {try_} at {rate}", sound.id);
            }
        }
    }
}

#[test]
fn a_living_singer_sings_every_pass_alike_and_no_two_notes() {
    let singers = singers();
    let sound = singers.iter().find(|s| s.id == "wellgunde").expect("her");
    // One note `at` samples into the pass that begins on `origin`.
    let note = |origin: u64, at: u64| {
        let mut player = player(sound, 48000);
        player.reset_at(origin + at);
        let mut start = player.note_start(0, 69.0, 0.4, 0.0);
        start.origin = origin;
        player.start(&start, 0);
        let mut out = vec![0.0; 48000];
        player.render(&NoTables, &mut out);
        hash(&out)
    };
    assert_eq!(note(0, 4800), note(100_000, 4800));
    assert_ne!(note(0, 4800), note(0, 96000));
}

#[test]
fn the_choir_sounds_as_it_did() {
    let choir = singers().into_iter().filter(|s| s.id.starts_with("choir"));
    let hashes: Vec<String> = choir
        .map(|sound| format!("{} {:016x}", sound.id, hash(&heard(&sound))))
        .collect();
    insta::assert_snapshot!(hashes.join("\n"));
}

#[test]
fn the_neutral_singer_does_nothing_with_all_its_numbers() {
    let singers = singers();
    let neutral = singers
        .iter()
        .find(|s| s.id == "neutral")
        .expect("it is there");
    let mut bare = neutral.clone();
    let layer = &mut bare.layers[0];
    (layer.vibrato, layer.tremolo, layer.scoop, layer.breath) = (None, None, None, None);
    (layer.lowpass, layer.highpass, layer.bright) = (None, None, None);
    layer.formants = [None; FORMANT_PLACES];
    // The two edge filters turn the phase a little: the levels are compared.
    let power = |x: &[f32]| (x.iter().map(|&x| f64::from(x) * f64::from(x))).sum::<f64>();
    let ratio = power(&heard(neutral)) / power(&heard(&bare));
    assert!((0.95..1.05).contains(&ratio), "{ratio}");
    // It has every number any other singer has, vowels to move to and a drive apart.
    let names = |sound: &Sound| -> Vec<String> {
        numbers(sound)
            .into_iter()
            .map(|number| number.name)
            .collect()
    };
    let all = names(neutral);
    for name in singers.iter().flat_map(names) {
        let apart = [".vowels.", ".drive", ".lowpass."]
            .iter()
            .any(|x| name.contains(x));
        assert!(apart || all.contains(&name), "{name}");
    }
}
