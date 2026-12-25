//! The singers of `singers.toml`: each a patch that sounds, all its numbers one bounded list, and
//! the choir's sound held to the bit.

use ascmearc_synth::numbers::{numbers, set_numbers};
use ascmearc_synth::player::{NoTables, Patch, Player, Setup};
use ascmearc_synth::section::Players;
use ascmearc_synth::stats::hash;
use ascmearc_synth::{File, PatchLimits, Sound, validate_patch};

fn singers() -> Vec<Sound> {
    let read = |text| toml::from_str::<File>(text).expect("it reads");
    let rows = read(include_str!("../../../assets/data/sounds/vowels.toml")).vowels;
    let mut sounds = read(include_str!("singers.toml")).sounds;
    for sound in &mut sounds {
        sound.give_vowels(&rows);
    }
    sounds
}

/// Half a second of a section of four on the patch's own root.
fn heard(sound: &Sound) -> Vec<f32> {
    let setup = Setup {
        patches: vec![Patch {
            sound: sound.clone(),
            level: 0.0,
        }],
        voices: 4,
        steal_fade: 0.01,
        players: Players::DEFAULT,
    };
    let mut player = Player::new(&setup, 48000).expect("a player");
    let root = f64::from(sound.root.expect("a root"));
    let mut note = player.note_start(0, root, 0.4, 0.0, 0);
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
    layer.formants = [None; 3];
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
