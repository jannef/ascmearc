//! The sound files' tests: the shipped numbers, the files, and each refusal naming its file. Each
//! range of the vocabulary is the synthesiser's to test (`ascmearc-synth`'s `check_tests.rs`);
//! here only that its refusal reaches the file.

use super::*;
use crate::Category;
use std::path::Path;

const SHIPPED_LIMITS: &str = include_str!("../../../../assets/data/sounds/limits.toml");
const SHIPPED_MIX: &str = include_str!("../../../../assets/data/sounds/mix.toml");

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

/// Files as the content hands them over: `(path, text)`, the base folder's before a campaign's.
pub(super) type Files = BTreeMap<(bool, String), String>;

pub(super) fn insert(files: &mut Files, path: &str, text: &str) {
    files.insert((path.starts_with("campaigns/"), path.into()), text.into());
}

/// The files under `dir`, as a loader takes them.
pub(super) fn under<'a>(files: &'a Files, dir: &str) -> Vec<(&'a str, &'a str)> {
    (files.iter().filter(|((_, path), _)| path.contains(dir)))
        .map(|((_, path), text)| (path.as_str(), text.as_str()))
        .collect()
}

pub(super) fn load(files: &Files) -> Result<Sounds, Refused> {
    Sounds::load(under(files, "data/sounds/"))
}

/// The files of `assets/<dir>/` as they ship.
pub(super) fn shipped_files(dir: &str) -> Files {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut files = Files::new();
    for entry in std::fs::read_dir(assets.join(dir)).expect("the folder") {
        let path = entry.expect("a file").path();
        let name = path.file_name().expect("a name").to_string_lossy();
        if name.ends_with(".abc") || (name.ends_with(".toml") && name != "README.toml") {
            let text = std::fs::read_to_string(&path).expect("reads");
            insert(&mut files, &format!("{dir}/{name}"), &text);
        }
    }
    files
}

/// The sounds as they ship.
pub(super) fn shipped() -> Sounds {
    load(&shipped_files("data/sounds")).expect("the shipped sounds load")
}

/// The shipped limits and mix files, with the sound files `sounds` (`(path, text)`).
fn files(sounds: &[(&str, &str)]) -> Files {
    let mut files = Files::new();
    let numbers = [
        ("data/sounds/limits.toml", SHIPPED_LIMITS),
        ("data/sounds/mix.toml", SHIPPED_MIX),
    ];
    for (path, text) in numbers.iter().chain(sounds) {
        insert(&mut files, path, text);
    }
    files
}

/// The refusal of `files`, as `(file, message)`.
fn refusal(files: &Files) -> (String, String) {
    let Refused { file, message } = load(files).expect_err("refused");
    (file, message)
}

/// The refusal of the shipped files with `from` replaced by `to` in the file `path`, and a beep.
fn refused_with(path: &str, from: &str, to: &str) -> (String, String) {
    let mut files = files(&[("data/sounds/interface.toml", BEEP)]);
    let text = files[&(false, path.to_string())].clone();
    assert!(text.contains(from), "{from}");
    insert(&mut files, path, &text.replacen(from, to, 1));
    refusal(&files)
}

#[test]
fn content_with_no_sound_folder_loads_with_the_defaults() {
    let sounds = load(&Files::new()).expect("no folder loads");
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
        files.remove(&(false, gone.to_string()));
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
    insert(
        &mut files,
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
fn a_vowel_twice_for_one_part_is_refused() {
    let vowels = shipped_files("data/sounds")[&(false, "data/sounds/vowels.toml".into())].clone();
    let (file, message) = refusal(&files(&[
        ("data/sounds/vowels.toml", &vowels),
        ("data/sounds/world.toml", &vowels),
    ]));
    assert_eq!(file, "data/sounds/world.toml");
    assert_eq!(message, "a second row for the vowel Ah of a Soprano");
}

#[test]
fn the_counts_past_the_limits_name_the_limits_file() {
    let chirp = BEEP.replace("\"beep\"", "\"chirp\"");
    let mut both = files(&[
        ("data/sounds/interface.toml", BEEP),
        ("data/sounds/world.toml", &chirp),
    ]);
    let one = SHIPPED_LIMITS.replacen("sounds = 256", "sounds = 1", 1);
    insert(&mut both, "data/sounds/limits.toml", &one);
    let (file, message) = refusal(&both);
    assert_eq!(file, "data/sounds/limits.toml");
    assert_eq!(message, "the content has 2 sounds: the limit `sounds` is 1");

    let varied = BEEP.replace(
        "spatial = false",
        "spatial = false\nvariations = 3\njitter = { pitch = 1 }",
    );
    let mut files = files(&[("data/sounds/interface.toml", &varied)]);
    let two = SHIPPED_LIMITS.replacen("buffers = 2048", "buffers = 2", 1);
    insert(&mut files, "data/sounds/limits.toml", &two);
    let (file, message) = refusal(&files);
    assert_eq!(file, "data/sounds/limits.toml");
    assert_eq!(
        message,
        "the sounds' variations and muffle classes make 3 buffers: the limit `buffers` is 2"
    );
    // A sound a `heard` rule plays has its slots again at each muffle class (two in the shipped
    // mix): the beep's one slot is three buffers.
    let mut files = self::files(&[("data/sounds/interface.toml", BEEP)]);
    insert(
        &mut files,
        "data/sounds/map.toml",
        "[[on]]\nevent = \"heard\"\nkind = \"bell\"\nsound = \"beep\"\n",
    );
    insert(&mut files, "data/sounds/limits.toml", &two);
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
            "lead = 0",
            "`music.ahead.lead` is 0: it goes from 0.05 to 0.5",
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
        (
            "crossfade = 5.0",
            "crossfade = 0.0",
            "`music.levels.crossfade` is 0: it goes from 0.1 to 60",
        ),
        (
            "border = [20, 2]",
            "border = [20, 0]",
            "`music.levels.border` is 0: it goes from 1 to 1000",
        ),
        (
            "lost = 20",
            "lost = 0",
            "`music.levels.lost` is 0: it goes from 1 to 1000",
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

// The event map (`map.toml`).

const MAP_BEEP: &str = r#"
[[on]]
event = "ui"
act = "volume"
sound = "beep"
"#;

/// A beep's files with the map `map`.
fn with_map(map: &str) -> Files {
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
fn a_single_sound_plays_at_once_at_its_own_level() {
    let map = map_of(MAP_BEEP);
    let entry = &map.ui(UiAct::Volume)[0];
    let numbers = (entry.delay, entry.delay_per_cell, entry.gain);
    assert_eq!(numbers, (0.0, 0.0, 0.0));
}

#[test]
fn content_with_no_map_plays_nothing() {
    let sounds = load(&files(&[("data/sounds/interface.toml", BEEP)])).expect("loads");
    assert!(sounds.map().rules().is_empty());
    assert!(sounds.map().ui(UiAct::Volume).is_empty());
}

#[test]
fn the_rule_with_the_most_selectors_wins() {
    // The particular rule first: the last that matches is not what wins.
    let map = map_of(
        r#"
[[on]]
event = "ui"
act = "move"
play = [{ sound = "beep", gain = -12, delay = 0.5 }]

[[on]]
event = "ui"
sound = "beep"
"#,
    );
    let entry = &map.ui(UiAct::Move)[0];
    assert_eq!((entry.gain, entry.delay), (-12.0, 0.5));
    let other = &map.ui(UiAct::Open)[0];
    assert_eq!(other.gain, 0.0, "the rule with no selector");
}

#[test]
fn each_refusal_of_the_map_names_the_map_file() {
    let rule = |body: &str| format!("[[on]]\nevent = \"ui\"\n{body}\n");
    let cases = [
        (
            rule("act = \"volume\"\nsound = \"boop\""),
            "rule 1: no sound is `boop`",
        ),
        (
            rule("act = \"refsed\"\nsound = \"beep\""),
            "rule 1: `act` `refsed` is not one of move, choose, back, open, more, volume",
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
fn the_numbers_files_and_the_map_belong_to_the_base_folder_alone() {
    for (name, text) in [
        ("limits", SHIPPED_LIMITS),
        ("map", MAP_BEEP),
        ("ipa", ""),
        ("artists", ""),
        ("tones", ""),
    ] {
        let path = format!("campaigns/showcase/data/sounds/{name}.toml");
        let (file, message) = refusal(&files(&[(&path, text)]));
        assert_eq!(file, path);
        let start = "the sound limits, the mix, the map, the signs of sung words, the networks' artists, and the \
                     instruments' other tones";
        assert!(message.starts_with(start), "{message}");
    }
}

#[test]
fn a_sign_out_of_its_range_is_refused_by_its_name() {
    let shipped = include_str!("../../../../assets/data/sounds/ipa.toml");
    let cases = [
        (
            "share = 0.65",
            "share = 1.5",
            "share: 1.5 is not from 0 to 1",
        ),
        ("glide = 0.09", "glide = inf", "glide: inf is not"),
        ("last = [2, 1.3, 1]", "last = [2, 9, 1]", "last: 9 is not"),
        (
            "ipa = \"w\"",
            "ipa = \"j\"",
            "a second row for the sign \"j\"",
        ),
        ("ipa = \"w\"", "ipa = \"\"", "the 6. sign is empty"),
        ("hold = 0.108", "hold = 0", "the sign \"w\": hold: 0 is not"),
        (
            "hold = 0.108",
            "hold = nan",
            "the sign \"w\": hold: NaN is not",
        ),
        (
            "[330, 0, -5.5]",
            "[330, 7, -5.5]",
            "the sign \"w\": a lean: 7 is not",
        ),
        (
            "[330, 0, -5.5]",
            "[3, 0, -5.5]",
            "the sign \"w\": a place: 3 is not",
        ),
        (
            "breath = [-15, 1]",
            "breath = [-15, 2]",
            "the sign \"ʰ\": the breath's share: 2 is not",
        ),
        (
            "rolled = \"rː\"",
            "rolled = \"a\"",
            "the sign \"r\": it rolls, and one of it and \"a\" is a vowel",
        ),
        (
            "ipa = \"o\"\n",
            "ipa = \"o\"\nrolled = \"rː\"\n",
            "the sign \"o\": it rolls, and one of it and \"rː\" is a vowel",
        ),
        (
            "breath = [-15, 1]",
            "breath = [15, 1]",
            "the sign \"ʰ\": the breath's dB: 15 is not from -100 to 0",
        ),
        (
            "beats = [25, 15",
            "beats = [25, -15",
            "the sign \"r\": the beats' dB: -15 is not from 0 to 100",
        ),
        (
            "burst = 0.022",
            "burst = 0.22",
            "the sign \"t\": burst: 0.22 is not from 0 to 0.09",
        ),
        (
            "weak = \"ə\"",
            "weak = \"t\"",
            "weak: \"t\" is no vowel of the table",
        ),
        (
            "rolled = \"rː\"",
            "rolled = \"R\"",
            "the sign \"r\": no sign \"R\" to roll as",
        ),
        (
            "dip = [1000, 300]",
            "dip = [1000, 0]",
            "the sign \"m\": dip: 0 is not",
        ),
        (
            "ipa = \"a\"\nvowel = { ah = 1 }",
            "ipa = \"a\"\nvowel = {}",
            "the sign \"a\": the vowels' shares: 0 is not",
        ),
        (
            "ipa = \"a\"\nvowel = { ah = 1 }",
            "ipa = \"a\"",
            "the sign \"a\": neither a vowel nor a consonant",
        ),
        (
            "ipa = \"a\"\nvowel = { ah = 1 }",
            "ipa = \"a\"\nvowel = { ah = 1 }\nconsonant = { into = 0.1 }",
            "the sign \"a\": a vowel and a consonant",
        ),
        (
            "ipa = \"m\"\n",
            "ipa = \"m\"\nfollows = [0.5, -27]\n",
            "the sign \"m\": it follows or ends as a hiss, and has no noise",
        ),
        (
            "ipa = \"m\"\n",
            "ipa = \"m\"\nends = 0.045\n",
            "the sign \"m\": it follows or ends as a hiss, and has no noise",
        ),
        (
            "ipa = \"t\"\n",
            "ipa = \"t\"\nends = 0.045\n",
            "the sign \"t\": ends: a burst has its own length",
        ),
        (
            "follows = [0.27, -27]",
            "follows = [1.27, -27]",
            "the sign \"s\": follows' share: 1.27 is not from 0 to 1",
        ),
        (
            "follows = [0.27, -27]",
            "follows = [0.27, 27]",
            "the sign \"s\": follows' loudness: 27 is not",
        ),
        ("ends = 0.045", "ends = 0", "the sign \"s\": ends: 0 is not"),
        ("gone = 0.4", "gone = 4", "language german: gone: 4 is not"),
        ("beside = -7.3", "beside = 7.3", "beside: 7.3 is not"),
        (
            "weak_stop = { hold = 0.055",
            "weak_stop = { hold = 5",
            "language german: weak_stop: hold: 5 is not",
        ),
        (
            "burst = 0.009",
            "burst = 0.09",
            "language german: weak_stop: burst: 0.09 is not from 0 to 0.055",
        ),
        (
            "softer = 8",
            "softer = -8",
            "language german: weak_stop: softer: -8 is not",
        ),
        (
            "leak = -36",
            "leak = 36",
            "language german: weak_stop: leak: 36 is not",
        ),
        (
            "hiss = 0.1,",
            "hiss = -1,",
            "language german: weak_stop: hiss: -1 is not",
        ),
        (
            "all = 0.25",
            "all = 0.5",
            "language german: weak_stop: all: 0.5 is not from 0 to 0.45",
        ),
        (
            "all = 0.25",
            "all = 0.45",
            "language german: weak_stop: all is none",
        ),
        (
            "none = 0.45",
            "none = 45",
            "language german: weak_stop: none: 45 is not",
        ),
    ];
    for (from, to, expected) in cases {
        assert_eq!(shipped.matches(from).count(), 1, "{from}");
        let text = shipped.replacen(from, to, 1);
        let (file, message) = refusal(&files(&[("data/sounds/ipa.toml", &text)]));
        assert_eq!(file, "data/sounds/ipa.toml", "{to}");
        assert!(message.starts_with(expected), "{to}: {message}");
    }
    load(&files(&[("data/sounds/ipa.toml", shipped)])).expect("the shipped signs load");
}

#[test]
fn the_shipped_signs_are_with_a_voice_and_without() {
    let shipped = include_str!("../../../../assets/data/sounds/ipa.toml");
    let sounds =
        load(&files(&[("data/sounds/ipa.toml", shipped)])).expect("the shipped signs load");
    let voiced = |ipa: &str| {
        let mut signs = sounds.ipa.sign.iter();
        let sign = signs.find(|sign| sign.ipa == ipa);
        sign.expect(ipa).consonant.voiced()
    };
    for ipa in ["s", "ʃ", "ç", "x", "f", "θ", "p", "t", "k", "ʔ"] {
        assert!(!voiced(ipa), "{ipa}");
    }
    for ipa in [
        "z", "ʒ", "v", "ð", "b", "d", "ɡ", "m", "n", "ŋ", "l", "r", "j",
    ] {
        assert!(voiced(ipa), "{ipa}");
    }
    // The networks, which are told the signs by name, take the voice for the same ones.
    for sign in &sounds.ipa.sign {
        if let Some(said) = ascmearc_neural::Sign::of(&sign.ipa)
            && sign.vowel.is_none()
        {
            assert_eq!(said.is_voiced(), voiced(&sign.ipa), "{}", sign.ipa);
        }
    }
}
