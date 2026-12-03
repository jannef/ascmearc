//! The sound table's tests: the shipped numbers, the files, each refusal naming its file, and
//! that no rule reads a sound. Each range of the vocabulary is the synthesiser's to test
//! (`ascmearc-synth`'s `check_tests.rs`); here only that its refusal reaches the file.

use super::*;
use crate::World;
use crate::content::{Content, ContentError, ContentFiles};
use ascmearc_sfx::Category;
use std::sync::Arc;

const SHIPPED_LIMITS: &str = include_str!("../../../../../assets/data/sounds/limits.toml");
const SHIPPED_MIX: &str = include_str!("../../../../../assets/data/sounds/mix.toml");

const BEEP: &str = "\
[[sound]]
id = \"beep\"
category = \"interface\"
spatial = false

[[sound.layer]]
wave = \"square\"
freq = 880
decay = 0.03
";

/// The shipped limits and mix files, with the sound files `sounds` (`(path, text)`).
fn files(sounds: &[(&str, &str)]) -> ContentFiles {
    let mut files = ContentFiles::default();
    files.insert("data/sounds/limits.toml", SHIPPED_LIMITS);
    files.insert("data/sounds/mix.toml", SHIPPED_MIX);
    for (path, text) in sounds {
        files.insert(path, text);
    }
    files
}

/// The refusal of `files`, as `(file, message)`.
fn refusal(files: &ContentFiles) -> (String, String) {
    let ContentError { file, message } = load(files).expect_err("refused");
    (file, message)
}

/// The refusal of the shipped files with `from` replaced by `to` in the file `path`, and a beep.
fn refused_with(path: &str, from: &str, to: &str) -> (String, String) {
    let mut files = files(&[("data/sounds/interface.toml", BEEP)]);
    let text = files.get_optional(path).expect("shipped").to_string();
    assert!(text.contains(from), "{from}");
    files.insert(path, &text.replacen(from, to, 1));
    refusal(&files)
}

#[test]
fn the_shipped_files_hold_the_defaults_and_the_first_sounds() {
    let content = crate::test_support::builtin();
    let sounds = content.sounds();
    assert_eq!(sounds.limits(), &SoundLimits::default(), "limits.toml");
    assert_eq!(sounds.mix(), &SoundMix::default(), "mix.toml");
    // The design's first twelve (docs/design/audio.md §9.2), by family.
    let ids: Vec<&str> = sounds
        .all()
        .iter()
        .map(|sound| sound.sound.id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "descend",
            "hit",
            "miss",
            "beep",
            "tick",
            "lightning",
            "thunder_roll",
            "fire",
            "frost",
            "step",
            "door",
            "pickup"
        ]
    );
    assert_eq!(sounds.file_of("lightning"), Some("data/sounds/magic.toml"));
    // Every rendering is a buffer, in every slot: 28 of the sounds' own, and the 14 slots of
    // the four the heard rules play (`step`, `door`, `hit`, `thunder_roll`) at the two muffle
    // classes.
    assert_eq!(sounds.buffers(), 28 + 14 * 2);
    assert_eq!(sounds.mix().heard.muffles(), [3000.0, 1200.0]);
    assert_eq!(
        sounds.map().heard_sounds(),
        ["step", "door", "hit", "thunder_roll"]
    );
    assert_eq!(sounds.mix().duck.spares, vec![Category::Alerts]);
    assert_eq!(sounds.mix().heard.loud.lowpass, None);
}

#[test]
fn content_with_no_sound_folder_loads_with_the_defaults() {
    let sounds = load(&ContentFiles::default()).expect("no folder loads");
    assert!(sounds.all().is_empty());
    assert_eq!(sounds.limits(), &SoundLimits::default());
    assert_eq!(sounds.mix(), &SoundMix::default());
}

#[test]
fn sounds_load_in_the_tables_order_with_their_files() {
    let other = BEEP.replace("\"beep\"", "\"chirp\"");
    let campaign = "campaigns/showcase/data/sounds/extra.toml";
    let sounds = load(&files(&[
        ("data/sounds/interface.toml", BEEP),
        (campaign, &other),
    ]))
    .expect("loads");
    let ids: Vec<&str> = sounds.all().iter().map(|s| s.sound.id.as_str()).collect();
    assert_eq!(ids, ["beep", "chirp"]);
    assert_eq!(
        sounds.get("chirp").map(|s| s.mix.category),
        Some(Category::Interface)
    );
    assert_eq!(sounds.file_of("beep"), Some("data/sounds/interface.toml"));
    assert_eq!(sounds.file_of("chirp"), Some(campaign));
    assert_eq!(sounds.get("thunder"), None);
    assert_eq!(sounds.buffers(), 2);
}

#[test]
fn a_sound_needs_both_files_and_the_refusal_names_the_sound_file() {
    for (gone, name) in [
        ("data/sounds/limits.toml", "limits"),
        ("data/sounds/mix.toml", "mix"),
    ] {
        let mut files = files(&[("data/sounds/interface.toml", BEEP)]);
        files.remove(gone);
        let (file, message) = refusal(&files);
        assert_eq!(file, "data/sounds/interface.toml", "{name}");
        assert_eq!(
            message,
            format!("sounds are checked against {gone}, and it is missing")
        );
    }
}

#[test]
fn a_sound_the_synthesiser_refuses_names_its_file_and_field() {
    let path = "data/sounds/interface.toml";
    let bad = BEEP.replace("decay = 0.03", "decay = 0.001");
    let (file, message) = refusal(&files(&[(path, &bad)]));
    assert_eq!(file, path);
    assert_eq!(
        message,
        "sound `beep`: layer 1: `decay` is 0.001, outside 0.002 to 4"
    );
    // The limits file's numbers, not the synthesiser's: a layer past the file's `layers`.
    let two = BEEP.to_string() + "[[sound.layer]]\nwave = \"white\"\n";
    let mut files = files(&[(path, &two)]);
    files.insert(
        "data/sounds/limits.toml",
        &SHIPPED_LIMITS.replacen("layers = 5", "layers = 1", 1),
    );
    let (file, message) = refusal(&files);
    assert_eq!(file, path);
    assert_eq!(message, "sound `beep`: 2 `layer`, outside 1 to 1");
    // A patch's mix's fields are passed over by the music, but held to their ranges.
    let path = "data/sounds/music.toml";
    let patch = BEEP.replace("\"interface\"", "\"music\"\nroot = \"A5\"\nduck = 13");
    let (file, message) = refusal(&self::files(&[(path, &patch)]));
    assert_eq!(file, path);
    assert_eq!(message, "sound `beep`: `duck` is 13, outside 0 to 12");
}

#[test]
fn a_file_of_the_wrong_shape_names_itself() {
    let path = "data/sounds/world.toml";
    let wrong = BEEP.replace("spatial = false", "spatial = false\nloudness = 3");
    let (file, message) = refusal(&files(&[(path, &wrong)]));
    assert_eq!(file, path);
    assert!(message.contains("unknown field `loudness`"), "{message}");
    // The form's own refusal: a square says no duty.
    let duty = BEEP.replace("freq = 880", "freq = 880\nduty = 0.3");
    let (file, message) = refusal(&files(&[(path, &duty)]));
    assert_eq!(file, path);
    assert!(message.contains("`duty` needs a pulse wave"), "{message}");
}

#[test]
fn an_id_twice_names_both_files() {
    let (file, message) = refusal(&files(&[
        ("data/sounds/interface.toml", BEEP),
        ("data/sounds/world.toml", BEEP),
    ]));
    assert_eq!(file, "data/sounds/world.toml");
    assert_eq!(
        message,
        "duplicate sound id `beep` (also in data/sounds/interface.toml)"
    );
}

#[test]
fn the_counts_past_the_limits_name_the_limits_file() {
    let chirp = BEEP.replace("\"beep\"", "\"chirp\"");
    let mut both = files(&[
        ("data/sounds/interface.toml", BEEP),
        ("data/sounds/world.toml", &chirp),
    ]);
    let one = SHIPPED_LIMITS.replacen("sounds = 256", "sounds = 1", 1);
    both.insert("data/sounds/limits.toml", &one);
    let (file, message) = refusal(&both);
    assert_eq!(file, "data/sounds/limits.toml");
    assert_eq!(message, "the content has 2 sounds: the limit `sounds` is 1");

    let varied = BEEP.replace(
        "spatial = false",
        "spatial = false\nvariations = 3\njitter = { pitch = 1 }",
    );
    let mut files = files(&[("data/sounds/interface.toml", &varied)]);
    let two = SHIPPED_LIMITS.replacen("buffers = 2048", "buffers = 2", 1);
    files.insert("data/sounds/limits.toml", &two);
    let (file, message) = refusal(&files);
    assert_eq!(file, "data/sounds/limits.toml");
    assert_eq!(
        message,
        "the sounds' variations and muffle classes make 3 buffers: the limit `buffers` is 2"
    );
    // A sound a `heard` rule plays has its slots again at each muffle class (two in the shipped
    // mix): the beep's one slot is three buffers.
    let mut files = self::files(&[("data/sounds/interface.toml", BEEP)]);
    files.insert(
        "data/sounds/map.toml",
        "[[on]]\nevent = \"heard\"\nkind = \"bell\"\nsound = \"beep\"\n",
    );
    files.insert("data/sounds/limits.toml", &two);
    let (file, message) = refusal(&files);
    assert_eq!(file, "data/sounds/limits.toml");
    assert_eq!(
        message,
        "the sounds' variations and muffle classes make 3 buffers: the limit `buffers` is 2"
    );
}

#[test]
fn every_limit_is_present_positive_and_under_its_ceiling() {
    let limits = "data/sounds/limits.toml";
    for (from, to, why) in [
        (
            "sounds = 256",
            "sounds = 0",
            "`[limits]`: `sounds` is 0: it must be 1 or more",
        ),
        (
            "sounds = 256",
            "sounds = 1025",
            "`[limits]`: `sounds` is 1025: its ceiling is 1024",
        ),
        (
            "layers = 5",
            "layers = 9",
            "`[limits]`: `layers` is 9: its ceiling is 8",
        ),
        (
            "variations = 8",
            "variations = 17",
            "`[limits]`: `variations` is 17: its ceiling is 16",
        ),
        (
            "buffers = 2048",
            "buffers = 4097",
            "`[limits]`: `buffers` is 4097: its ceiling is 4096",
        ),
        (
            "cache_mb = 32",
            "cache_mb = 257",
            "`[limits]`: `cache_mb` is 257: its ceiling is 256",
        ),
        (
            "length = 8.0",
            "length = 10.5",
            "`[limits]`: `length` is 10.5: it must be above 0, and its ceiling is 10",
        ),
        (
            "length = 8.0",
            "length = nan",
            "`[limits]`: `length` is NaN: it must be above 0, and its ceiling is 10",
        ),
    ] {
        assert_eq!(
            refused_with(limits, from, to),
            (limits.to_string(), why.to_string())
        );
    }
    for (line, field) in [("cache_mb = 32", "cache_mb"), ("sounds = 256", "sounds")] {
        let (file, message) = refused_with(limits, line, "");
        assert_eq!(file, limits);
        assert!(
            message.contains(&format!("missing field `{field}`")),
            "{message}"
        );
    }
    let (_, message) = refused_with(limits, "cache_mb = 32", "cache_mb = 32\nrows = 3");
    assert!(message.contains("unknown field `rows`"), "{message}");
}

#[test]
fn every_mix_number_is_in_its_range_and_the_refusal_names_the_mix_file() {
    let mix = "data/sounds/mix.toml";
    for (from, to, why) in [
        (
            "reference = -18.0",
            "reference = -3.0",
            "`loudness.reference` is -3, outside -40 to -6",
        ),
        (
            "crossover = 120.0",
            "crossover = 300.0",
            "`lfe.crossover` is 300, outside 40 to 250",
        ),
        (
            "count = 24",
            "count = 65",
            "`voices.count` is 65: it goes from 1 to 64",
        ),
        (
            "steal_fade = 0.008",
            "steal_fade = 0.0",
            "`voices.steal_fade` is 0: it goes from 0.001 to 0.1",
        ),
        (
            "plays = 8",
            "plays = 0",
            "`turn.plays` is 0: it goes from 1 to 32",
        ),
        (
            "pan_width = 0.6",
            "pan_width = 1.5",
            "`place.pan_width` is 1.5: it goes from 0 to 1",
        ),
        (
            "gain = -14.0",
            "gain = 3.0",
            "`heard.faint.gain` is 3: it goes from -48 to 0",
        ),
        (
            "gain = -8.0",
            "gain = -2.0",
            "`heard`: the gains must fall from `loud` to `clear` to `faint`, and they are -3, \
             -2, and -14",
        ),
        (
            "gain = -14.0",
            "gain = -8.0",
            "`heard`: the gains must fall from `loud` to `clear` to `faint`, and they are -3, \
             -8, and -8",
        ),
        (
            "lowpass = 3000.0",
            "lowpass = 30000.0",
            "`heard.clear.lowpass` is 30000: it goes from 20 to 20000",
        ),
        (
            "smooth = 0.02",
            "smooth = nan",
            "`levels.smooth` is NaN: it goes from 0.001 to 0.5",
        ),
        (
            "spares = [\"alerts\"]",
            "spares = [\"alerts\", \"alerts\"]",
            "`duck.spares` names `alerts` twice",
        ),
        (
            "ceiling = -1.0",
            "ceiling = 1.0",
            "`limiter.ceiling` is 1: it goes from -12 to 0",
        ),
        (
            "priority = 7",
            "priority = 10",
            "`reduced.priority` is 10: it goes from 0 to 9",
        ),
        (
            "plays = 2",
            "plays = 9",
            "`reduced.plays` is 9: it goes from 1 to 8",
        ),
        (
            "wake = 0.25",
            "wake = 2.0",
            "`setup.wake` is 2: it goes from 0.01 to 1",
        ),
        (
            "lead = 0.3",
            "lead = 0.6",
            "`music.ahead.lead` is 0.6: it goes from 0 to 0.5",
        ),
        (
            "spare_cores = 2",
            "spare_cores = 65",
            "`music.ahead.spare_cores` is 65: it goes from 0 to 64",
        ),
        (
            "most_threads = 8",
            "most_threads = 0",
            "`music.ahead.most_threads` is 0: it goes from 1 to 64",
        ),
    ] {
        assert_eq!(
            refused_with(mix, from, to),
            (mix.to_string(), why.to_string()),
            "{to}"
        );
    }
    let (file, message) = refused_with(mix, "[setup]", "[sleep]");
    assert_eq!(file, mix);
    assert!(message.contains("unknown field `sleep`"), "{message}");
    let (_, message) = refused_with(mix, "spares = [\"alerts\"]", "spares = [\"ambience\"]");
    assert!(message.contains("unknown variant `ambience`"), "{message}");
}

#[test]
fn the_numbers_files_belong_to_the_base_folder_alone() {
    let path = "campaigns/showcase/data/sounds/limits.toml";
    let (file, message) = refusal(&files(&[(path, SHIPPED_LIMITS)]));
    assert_eq!(file, path);
    assert!(
        message.starts_with("the sound limits, the mix, and the map are"),
        "{message}"
    );
}

#[test]
fn the_rules_never_read_a_sound() {
    // The same run with the sounds, the mix, and the map changed plays out the same, and a save
    // stays valid: no rule reads the folder and it is not in the fingerprint.
    let mut files = ContentFiles::builtin();
    files.insert("data/sounds/interface.toml", BEEP);
    files.insert("data/sounds/magic.toml", "");
    files.insert("data/sounds/map.toml", MAP_BEEP);
    let mix = files.get_optional("data/sounds/mix.toml").expect("shipped");
    let changed = mix
        .replace("count = 24", "count = 4")
        .replace("reference = -18.0", "reference = -24.0");
    assert_ne!(mix, changed);
    files.insert("data/sounds/mix.toml", &changed);
    let other = Content::load(&files).expect("changed sounds load");
    assert_eq!(other.sounds().all().len(), 1 + 6);
    let builtin = crate::test_support::builtin();
    assert_eq!(
        other.fingerprint_for("showcase"),
        builtin.fingerprint_for("showcase"),
        "saves stay valid"
    );
    let actions = crate::action::parse_actions("effect:fireball@20,18 wait move:N wait*3 move:S")
        .expect("actions parse");
    let mut a = World::new(builtin, "arena", None).expect("arena");
    let mut b = World::new(Arc::new(other), "arena", None).expect("arena");
    for action in &actions {
        assert_eq!(a.apply(action), b.apply(action), "{action}");
        assert_eq!(a.state_hash(), b.state_hash(), "{action}");
    }
}

// The event map (`map.toml`).

const MAP_BEEP: &str = r#"
[[on]]
event = "ui"
act = "refused"
sound = "beep"
"#;

/// A beep's files with the map `map`.
fn with_map(map: &str) -> ContentFiles {
    files(&[
        ("data/sounds/interface.toml", BEEP),
        ("data/sounds/map.toml", map),
    ])
}

/// The map of a beep and `map`.
fn map_of(map: &str) -> SoundMap {
    load(&with_map(map)).expect("the map loads").map().clone()
}

#[test]
fn the_shipped_map_beeps_at_a_refusal_and_a_volume_and_ticks_at_a_move() {
    let content = crate::test_support::builtin();
    let map = content.sounds().map();
    let sounds = |act| -> Vec<&str> { map.ui(act).iter().map(|e| e.sound.as_str()).collect() };
    assert_eq!(sounds(UiAct::Refused), ["beep"]);
    assert_eq!(sounds(UiAct::Volume), ["beep"]);
    assert_eq!(sounds(UiAct::Move), ["tick"]);
    for silent in [UiAct::Choose, UiAct::Back, UiAct::Open, UiAct::More] {
        assert!(map.ui(silent).is_empty(), "{silent:?}");
    }
    // `sound = "x"` is one play, at once, at its own level.
    let entry = &map.ui(UiAct::Refused)[0];
    let numbers = (entry.delay, entry.delay_per_cell, entry.gain);
    assert_eq!(numbers, (0.0, 0.0, 0.0));
}

#[test]
fn content_with_no_map_plays_nothing() {
    let sounds = load(&files(&[("data/sounds/interface.toml", BEEP)])).expect("loads");
    assert!(sounds.map().rules().is_empty());
    assert!(sounds.map().ui(UiAct::Refused).is_empty());
}

#[test]
fn the_rule_with_the_most_selectors_wins() {
    let map = map_of(
        r#"
[[on]]
event = "ui"
sound = "beep"

[[on]]
event = "ui"
act = "move"
play = [{ sound = "beep", gain = -12, delay = 0.5 }]
"#,
    );
    let entry = &map.ui(UiAct::Move)[0];
    assert_eq!((entry.gain, entry.delay), (-12.0, 0.5));
    assert_eq!(
        map.ui(UiAct::Open)[0].gain,
        0.0,
        "the rule with no selector"
    );
}

#[test]
fn each_refusal_of_the_map_names_the_map_file() {
    let rule = |body: &str| format!("[[on]]\nevent = \"ui\"\n{body}\n");
    let cases = [
        (
            rule("act = \"refused\"\nsound = \"boop\""),
            "rule 1: no sound is `boop`",
        ),
        (
            rule("act = \"refsed\"\nsound = \"beep\""),
            "rule 1: `act` `refsed` is not one of refused, move, choose, back, open, more, volume",
        ),
        (
            rule("act = []\nsound = \"beep\""),
            "rule 1: `act` is empty: leave it out to match every one",
        ),
        (
            rule("who = \"player\"\nsound = \"beep\""),
            "rule 1: `who` is no selector of `ui`: its selectors are act",
        ),
        (
            rule("act = [\"move\", \"move\"]\nsound = \"beep\""),
            "rule 1: `act` names `move` twice",
        ),
        (
            rule(""),
            "rule 1: a rule has `sound` or `play`, one of the two",
        ),
        (
            rule("sound = \"beep\"\nplay = [{ sound = \"beep\" }]"),
            "rule 1: a rule has `sound` or `play`, one of the two",
        ),
        (rule("play = []"), "rule 1: `play` is empty"),
        (
            rule("play = [{ sound = \"beep\", delay = 3 }]"),
            "rule 1: `delay` is 3: it goes from 0 to 2",
        ),
        (
            rule("play = [{ sound = \"beep\", delay_per_cell = 0.5 }]"),
            "rule 1: `delay_per_cell` is 0.5: it goes from 0 to 0.1",
        ),
        (
            rule("play = [{ sound = \"beep\", gain = 3 }]"),
            "rule 1: `gain` is 3: it goes from -24 to 0",
        ),
        (
            rule("act = [\"move\", \"back\"]\nsound = \"beep\"")
                + &rule("act = \"back\"\nsound = \"beep\""),
            "rules 1 and 2 answer the same happening with as many selectors",
        ),
        (
            rule("sound = \"beep\"") + &rule("sound = \"beep\""),
            "rules 1 and 2 answer the same happening with as many selectors",
        ),
    ];
    for (text, expected) in cases {
        let (file, message) = refusal(&with_map(&text));
        assert_eq!(file, "data/sounds/map.toml", "{text}");
        assert!(message.starts_with(expected), "{text}: {message}");
    }
    // A trigger no one knows: the file's shape.
    let text = "[[on]]\nevent = \"smelled\"\nsound = \"beep\"\n";
    let (file, message) = refusal(&with_map(text));
    assert_eq!(file, "data/sounds/map.toml", "{text}");
    assert!(
        message.contains("unknown variant `smelled`"),
        "{text}: {message}"
    );
    // Rules that never meet are no clash.
    let apart =
        rule("act = \"move\"\nsound = \"beep\"") + &rule("act = \"back\"\nsound = \"beep\"");
    assert_eq!(map_of(&apart).rules().len(), 2);
}

#[test]
fn the_map_belongs_to_the_base_folder_alone() {
    let path = "campaigns/showcase/data/sounds/map.toml";
    let (file, message) = refusal(&files(&[(path, MAP_BEEP)]));
    assert_eq!(file, path);
    let start = "the sound limits, the mix, and the map are";
    assert!(message.starts_with(start), "{message}");
}
