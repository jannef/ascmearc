//! The music loader's tests: the shipped pieces, the pairing, each refusal naming its file and
//! line, the warnings, and that no rule reads a piece. The compile's own refusals are the score
//! crate's to test (`perform/errors_tests.rs`); here only that each reaches its file.

use super::*;
use crate::World;
use crate::content::sound;
use crate::content::{Content, ContentError, ContentFiles, is_content_file};

const SOUND_LIMITS: &str = include_str!("../../../../../assets/data/sounds/limits.toml");
const SOUND_MIX: &str = include_str!("../../../../../assets/data/sounds/mix.toml");
const PATCHES: &str = include_str!("../../../../../assets/data/sounds/music.toml");
const LIMITS: &str = include_str!("../../../../../assets/music/limits.toml");
const DEFAULTS: &str = include_str!("../../../../../assets/music/defaults.toml");

/// Four notes and a held one, two voices: `A` on the sine, `B` on the sine.
const SCORE: &str = "\
%abc-2.1
X:1
T:Test
M:4/4
L:1/4
Q:1/4=120
K:C
V:A
C D E F | G4 |]
V:B
C,4 | G,,4 |]
";

const PERFORMANCE: &str = "\
[[score.voice]]
id = \"A\"

[[score.voice]]
id = \"B\"

[[play.voice]]
id = \"A\"
patch = \"sine\"

[[play.voice]]
id = \"B\"
patch = \"sine\"
";

/// The shipped sound and music numbers and patches, with the piece `t` (`music/t.abc` and
/// `.toml`).
fn files(score: &str, performance: &str) -> ContentFiles {
    let mut files = ContentFiles::default();
    files.insert("data/sounds/limits.toml", SOUND_LIMITS);
    files.insert("data/sounds/mix.toml", SOUND_MIX);
    files.insert("data/sounds/music.toml", PATCHES);
    files.insert("music/limits.toml", LIMITS);
    files.insert("music/defaults.toml", DEFAULTS);
    files.insert("music/t.abc", score);
    files.insert("music/t.toml", performance);
    files
}

fn loaded(files: &ContentFiles) -> Result<Pieces, ContentError> {
    let sounds = sound::load(files)?;
    load(files, &sounds)
}

/// The refusal of `files`, as `(file, message)`.
fn refusal(files: &ContentFiles) -> (String, String) {
    let ContentError { file, message } = loaded(files).expect_err("refused");
    (file, message)
}

/// The refusal of the test piece with `from` replaced by `to` in the file `path`.
fn refused_with(path: &str, from: &str, to: &str) -> (String, String) {
    let mut files = files(SCORE, PERFORMANCE);
    let text = files.get_optional(path).expect("given").to_string();
    assert!(text.contains(from), "{path}: {from}");
    files.insert(path, &text.replacen(from, to, 1));
    refusal(&files)
}

#[test]
fn the_shipped_pieces_load_and_pack() {
    let content = crate::test_support::builtin();
    let music = content.music();
    assert_eq!(music.limits(), &MusicLimits::default(), "limits.toml");
    let ids: Vec<&str> = music.all().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "fixture",
            "rheingold_vorspiel",
            "tavern_set",
            "wagner_death"
        ]
    );
    // With their patches (M4b): the peaks `limits.toml`'s `voices` is set from (design §9.4).
    assert_eq!(music.get("rheingold_vorspiel").expect("loaded").peak, 63);
    // The death music: bar 22's chord under the tails of bar 21's last eighths.
    assert_eq!(music.get("wagner_death").expect("loaded").peak, 94);
    // The tavern's set (#2457): the estampie's chords in both hands under their tails.
    assert_eq!(music.get("tavern_set").expect("loaded").peak, 6);
    assert!(music.warnings().is_empty(), "{:?}", music.warnings());
    let mut total = 0;
    for piece in music.all() {
        // The bytes read back, and their size is the one formula's.
        let read = ascmearc_music::PackedPiece::read(&piece.packed).expect("packed bytes read");
        assert_eq!(read.peak, piece.peak, "{}", piece.id);
        assert_eq!(read.limits.voices, music.limits().voices, "{}", piece.id);
        // `PlaybackLimits::DEFAULT` is what `cargo xtask music` and the music crate's tests pack with: the
        // shipped numbers, so a piece the game loads renders there too (#2419's seam audit); but
        // for the hall, which the orchestral pieces ask for (#2452).
        let music_numbers = ascmearc_music::PlaybackLimits {
            hall: None,
            ..read.limits
        };
        assert_eq!(
            music_numbers,
            ascmearc_music::PlaybackLimits::DEFAULT,
            "{}",
            piece.id
        );
        let orchestral = matches!(piece.id.as_str(), "rheingold_vorspiel" | "wagner_death");
        assert_eq!(read.limits.hall.is_some(), orchestral, "{}", piece.id);
        assert_eq!(
            ascmearc_music::timed_size(&piece.packed),
            Ok(piece.timed_size)
        );
        total += piece.timed_size;
    }
    assert!(total <= music.limits().music_kib as usize * 1024);
    // The patches are not sounds: the map cannot name one, and the set holds none.
    assert!(content.sounds().get("sine").is_none());
    let patches: Vec<&str> = (content.sounds().patches().iter())
        .map(|p| p.id.as_str())
        .collect();
    assert!(patches.contains(&"sine") && patches.contains(&"violins") && patches.contains(&"harp"));
    for id in patches {
        assert!(content.sounds().get(id).is_none(), "{id} is a sound");
        // The orchestra's file, and the portative's own (a patch may stand in any sounds file).
        let file = if id == "portative" { "organ" } else { "music" };
        let file = format!("data/sounds/{file}.toml");
        assert_eq!(content.sounds().patch_file(id), Some(file.as_str()));
    }
}

#[test]
fn the_shipped_limits_file_holds_the_defaults() {
    assert_eq!(MusicLimits::from_toml(LIMITS), Ok(MusicLimits::default()));
}

#[test]
fn a_piece_loads_with_its_bytes_and_size() {
    let pieces = loaded(&files(SCORE, PERFORMANCE)).expect("loads");
    let piece = pieces.get("t").expect("the piece");
    // Each written line holds one note and the tail of the one before.
    assert_eq!(piece.peak, 3);
    assert_eq!(
        ascmearc_music::timed_size(&piece.packed),
        Ok(piece.timed_size)
    );
}

#[test]
fn content_with_no_music_loads_without_its_files() {
    let mut files = files(SCORE, PERFORMANCE);
    files.remove("music/");
    let pieces = loaded(&files).expect("loads");
    assert!(pieces.all().is_empty());
    assert_eq!(pieces.limits(), &MusicLimits::default());
}

#[test]
fn the_files_pair_by_stem() {
    let mut alone = files(SCORE, PERFORMANCE);
    alone.remove("music/t.toml");
    let (file, message) = refusal(&alone);
    assert_eq!(file, "music/t.abc");
    assert!(message.contains("music/t.toml"), "{message}");

    let mut alone = files(SCORE, PERFORMANCE);
    alone.remove("music/t.abc");
    let (file, message) = refusal(&alone);
    assert_eq!(file, "music/t.toml");
    assert!(message.contains("music/t.abc is missing"), "{message}");

    let mut own = files(SCORE, PERFORMANCE);
    own.insert("music/limits.abc", SCORE);
    let (file, message) = refusal(&own);
    assert_eq!(file, "music/limits.abc");
    assert!(message.contains("not a piece"), "{message}");

    let mut nested = files(SCORE, PERFORMANCE);
    nested.insert("music/more/u.toml", PERFORMANCE);
    let (file, message) = refusal(&nested);
    assert_eq!(file, "music/more/u.toml");
    assert!(message.contains("no folders"), "{message}");
}

#[test]
fn the_shipped_cues_name_the_vorspiel_for_the_title_and_the_death_music_for_death() {
    let content = crate::test_support::builtin();
    let music = content.music();
    let (index, piece) = music.cue(Place::Title).expect("the title has a cue");
    assert_eq!(piece.id, "rheingold_vorspiel");
    assert_eq!(music.all()[index].id, piece.id);
    let (index, piece) = music.cue(Place::Death).expect("death has a cue");
    assert_eq!(piece.id, "wagner_death");
    assert_eq!(music.all()[index].id, piece.id);
}

#[test]
fn a_cue_names_a_piece_of_the_folder_and_a_place_once() {
    let cue =
        |place: &str, piece: &str| format!("[[cue]]\nplace = \"{place}\"\npiece = \"{piece}\"\n");
    let mut named = files(SCORE, PERFORMANCE);
    named.insert("music/cues.toml", &cue("title", "t"));
    let pieces = loaded(&named).expect("loads");
    assert_eq!(
        pieces.cue(Place::Title).map(|(i, p)| (i, p.id.as_str())),
        Some((0, "t"))
    );
    // With no cues file, nothing has a cue.
    assert!(
        loaded(&files(SCORE, PERFORMANCE))
            .expect("loads")
            .cue(Place::Title)
            .is_none()
    );

    for (text, says) in [
        (
            cue("title", "u"),
            "names the piece `u`, and there is no music/u.abc".to_string(),
        ),
        (
            format!("{}{}", cue("title", "t"), cue("title", "t")),
            "the place `title` has two cues".to_string(),
        ),
        (cue("dungeon", "t"), "unknown variant `dungeon`".to_string()),
        (
            format!("{}loud = true\n", cue("title", "t")),
            "unknown field `loud`".to_string(),
        ),
    ] {
        let mut files = files(SCORE, PERFORMANCE);
        files.insert("music/cues.toml", &text);
        let (file, message) = refusal(&files);
        assert_eq!(file, "music/cues.toml", "{text}");
        assert!(message.contains(&says), "{message}");
    }
    // A cue with no piece in the folder at all.
    let mut none = ContentFiles::default();
    none.insert("data/sounds/limits.toml", SOUND_LIMITS);
    none.insert("data/sounds/mix.toml", SOUND_MIX);
    none.insert("data/sounds/music.toml", PATCHES);
    none.insert("music/cues.toml", &cue("title", "t"));
    assert_eq!(refusal(&none).0, "music/cues.toml");
}

#[test]
fn the_organist_performs_the_tavern_set_at_the_portative_organ() {
    let content = crate::test_support::builtin();
    let music = content.music();
    let organist = content.creature_id("organist").expect("an organist");
    let (performer, index) = music.performed_by(organist).expect("he performs");
    assert_eq!(music.all()[index].id, "tavern_set");
    let organ = content.terrain_id("portative_organ").expect("an organ");
    assert_eq!(performer.ids, Some((organist, organ)));
    assert!(music.cue(Place::Title).is_some());
}

#[test]
fn a_performers_cue_names_a_creature_an_instrument_and_a_loudness() {
    let performer =
        |extra: &str| format!("[[cue]]\nperformer = \"organist\"\npiece = \"t\"\n{extra}");
    let whole = performer("instrument = \"portative_organ\"\nloudness = 80\n");
    let mut files = files(SCORE, PERFORMANCE);
    files.insert("music/cues.toml", &whole);
    let pieces = loaded(&files).expect("loads");
    assert_eq!(pieces.performers().len(), 1);
    assert_eq!(pieces.performers()[0].loudness, 80);
    // Not found until the creatures and the terrain are loaded.
    assert_eq!(pieces.performers()[0].ids, None);
    for (text, says) in [
        (
            performer("loudness = 80\n"),
            "needs an `instrument` and a `loudness`",
        ),
        (
            performer("instrument = \"portative_organ\"\nloudness = 0\n"),
            "`loudness` is 0: 1 to 300",
        ),
        (
            format!("{whole}{whole}"),
            "the performer `organist` has two cues",
        ),
        (
            format!("{whole}place = \"title\"\n"),
            "names a `place` or a `performer`, and not both",
        ),
        (
            "[[cue]]\nplace = \"title\"\npiece = \"t\"\nloudness = 3\n".to_string(),
            "only a performer's has",
        ),
        (
            "[[cue]]\nperformer = \"organist\"\ninstrument = \"portative_organ\"\nloudness = 80\npiece = \"u\"\n"
                .to_string(),
            "the performer `organist` names the piece `u`",
        ),
    ] {
        let mut files = self::files(SCORE, PERFORMANCE);
        files.insert("music/cues.toml", &text);
        let (file, message) = refusal(&files);
        assert_eq!(file, "music/cues.toml", "{text}");
        assert!(message.contains(says), "{message}");
    }
    // A creature or an instrument the content does not have (a world without the organist's
    // campaign): the content loads, and the performer plays nowhere.
    let cues = include_str!("../../../../../assets/music/cues.toml");
    for (from, to) in [
        ("performer = \"organist\"", "performer = \"bagpiper\""),
        (
            "instrument = \"portative_organ\"",
            "instrument = \"bagpipes\"",
        ),
    ] {
        let mut files = ContentFiles::builtin();
        files.insert("music/cues.toml", &cues.replacen(from, to, 1));
        let content = Content::load(&files).expect("loads");
        assert_eq!(content.music().performers()[0].ids, None, "{to}");
        // A warning, which the game logs and `cargo xtask music --check` fails on (a typo).
        let warnings = content.music().warnings();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].starts_with("music/cues.toml: the performer `"));
        assert!(warnings[0].ends_with("it plays nowhere"), "{warnings:?}");
        let organist = content.creature_id("organist").expect("an organist");
        assert!(content.music().performed_by(organist).is_none());
    }
}

/// Each quality tier of the shipped pieces (#2451, docs/dev/music.md "Section players"): its
/// peak cost, in thousandths of a planning voice, and the tier Auto plays at each rate. Low is
/// the unison form, the cost the pieces had before their sections had players.
#[test]
fn each_tier_of_the_shipped_pieces_costs_its_players() {
    use ascmearc_music::Quality;
    use ascmearc_music::timed::tier;
    let content = crate::test_support::builtin();
    let music = content.music();
    let read = |id: &str| {
        let piece = music.get(id).expect("loaded");
        ascmearc_music::PackedPiece::read(&piece.packed).expect("packed bytes read")
    };
    let vorspiel = read("rheingold_vorspiel");
    assert_eq!(vorspiel.costs, [77_735, 106_185, 148_045, 239_105]);
    let death = read("wagner_death");
    assert_eq!(death.costs, [109_895, 124_500, 136_210, 180_515]);
    for piece in [&vorspiel, &death] {
        // Auto: Max up to 48 kHz, Medium at 96 kHz, Low held above; Max always as it is.
        for (rate, auto) in [(44_100, 3), (48_000, 3), (96_000, 1)] {
            assert_eq!(tier(piece, rate, Quality::Auto), Some((auto, rate, 1)));
        }
        assert_eq!(tier(piece, 192_000, Quality::Auto), Some((0, 96_000, 2)));
        assert_eq!(tier(piece, 192_000, Quality::MAX), Some((3, 192_000, 1)));
        // Within the budget, each tier where Auto plays it.
        let budget = u128::from(piece.limits.budget) * 1000;
        assert!(u128::from(piece.costs[3]) * 48_000 <= budget);
        assert!(u128::from(piece.costs[1]) * 96_000 <= budget);
    }
}

#[test]
fn the_mix_numbers_are_packed_with_the_piece() {
    let mix = SOUND_MIX.replace("least_rate = 44100", "least_rate = 48000");
    let mut files = files(SCORE, PERFORMANCE);
    files.insert("data/sounds/mix.toml", &mix);
    let piece = loaded(&files).expect("loads").all()[0].clone();
    let read = ascmearc_music::PackedPiece::read(&piece.packed).expect("reads");
    assert_eq!(read.limits.least_rate, 48_000);
    assert_eq!(read.limits.budget, 12_000_000);
    assert_eq!(read.limits.reference, -23.0);
}

/// #2452: a piece whose `[play]` asks for the hall is packed with the mix's `[music.hall]`;
/// one that does not, or says `false`, has none; one that asks when the mix has none is refused
/// at its `hall`; and a hall number out of its range is refused in the mix.
#[test]
fn a_piece_asks_for_the_hall_and_gets_the_mixs() {
    let hall = |files: &ContentFiles| {
        let piece = loaded(files).expect("loads").all()[0].clone();
        ascmearc_music::PackedPiece::read(&piece.packed)
            .expect("reads")
            .limits
            .hall
    };
    let asking = format!("[play]\nhall = true\n\n{PERFORMANCE}");
    let shipped = sound::SoundMix::from_toml(SOUND_MIX).expect("the mix reads");
    let want = shipped
        .music
        .hall
        .expect("the shipped mix has a hall")
        .reverb();
    assert_eq!(hall(&files(SCORE, &asking)), Some(want));
    assert_eq!(hall(&files(SCORE, PERFORMANCE)), None);
    let not = format!("[play]\nhall = false\n\n{PERFORMANCE}");
    assert_eq!(hall(&files(SCORE, &not)), None);
    // A mix without a hall: the piece that asks is refused at its line.
    let start = SOUND_MIX
        .find("[music.hall]")
        .expect("the shipped mix has a hall");
    let end = start + SOUND_MIX[start..].find("\n\n").expect("the table ends");
    let mix = format!("{}{}", &SOUND_MIX[..start], &SOUND_MIX[end + 2..]);
    let mut without = files(SCORE, &asking);
    without.insert("data/sounds/mix.toml", &mix);
    let (file, message) = refusal(&without);
    assert_eq!(file, "music/t.toml");
    assert!(message.starts_with("2:8: `hall = true`"), "{message}");
    assert_eq!(
        hall(&{
            let mut files = files(SCORE, PERFORMANCE);
            files.insert("data/sounds/mix.toml", &mix);
            files
        }),
        None
    );
    // A hall number out of its range.
    let wide = SOUND_MIX.replace("decay = 2.2 ", "decay = 9.0 ");
    assert!(
        sound::SoundMix::from_toml(&wide)
            .expect_err("refused")
            .contains("music.hall.decay")
    );
}

#[test]
fn a_piece_needs_the_limits_and_the_defaults() {
    for (missing, named) in [
        ("music/limits.toml", "music/limits.toml"),
        ("music/defaults.toml", "music/defaults.toml"),
    ] {
        let mut files = files(SCORE, PERFORMANCE);
        files.remove(missing);
        let (file, message) = refusal(&files);
        assert_eq!(file, "music/t.abc", "{missing}");
        assert!(
            message.contains(named) && message.ends_with("missing"),
            "{message}"
        );
    }
}

#[test]
fn every_limit_is_held_to_its_range() {
    for (from, to, says) in [
        ("voices = 120", "voices = 0", "`voices` is 0"),
        (
            "voices = 120",
            "voices = 129",
            "`voices` is 129: its ceiling is 128",
        ),
        ("channels = 48", "channels = 65", "its ceiling is 64"),
        ("patch_layers = 2", "patch_layers = 5", "its ceiling is 4"),
        (
            "notes = 200000",
            "notes = 1000001",
            "its ceiling is 1000000",
        ),
        ("bars = 4000", "bars = 20001", "its ceiling is 20000"),
        (
            "piece_kib = 8192",
            "piece_kib = 65537",
            "its ceiling is 65536",
        ),
        (
            "music_kib = 16384",
            "music_kib = 131073",
            "its ceiling is 131072",
        ),
        (
            "music_kib = 16384",
            "music_kib = 16384\ntempo = 1",
            "unknown field",
        ),
        ("music_kib = 16384", "", "missing field `music_kib`"),
    ] {
        let (file, message) = refused_with("music/limits.toml", from, to);
        assert_eq!(file, "music/limits.toml", "{to}");
        assert!(message.contains(says), "{to}: {message}");
    }
}

#[test]
fn a_compile_error_names_its_file_and_line() {
    // In the score: a bar that does not add up, on line 9.
    let (file, message) = refused_with("music/t.abc", "C D E F", "C D E F G");
    assert_eq!(file, "music/t.abc");
    assert!(message.starts_with("9:"), "{message}");
    // In the performance: a voice the score does not have, at its line.
    let (file, message) = refused_with("music/t.toml", "id = \"B\"", "id = \"Q\"");
    assert_eq!(file, "music/t.toml");
    assert!(message.starts_with("5:"), "{message}");
    // A performance that is not toml.
    let (file, message) = refused_with("music/t.toml", "id = \"B\"", "id = ");
    assert_eq!(file, "music/t.toml");
    assert!(message.contains("line 5"), "{message}");
    // A field neither half has, in either.
    for (from, to) in [
        (
            "[[score.voice]]\nid = \"A\"\n",
            "[[score.voice]]\nid = \"A\"\npatch = \"sine\"\n",
        ),
        ("patch = \"sine\"\n", "patch = \"sine\"\npan = 0.5\n"),
        ("[[score.voice]]", "[piece]\ngain = 1.0\n\n[[score.voice]]"),
    ] {
        let (file, message) = refused_with("music/t.toml", from, to);
        assert_eq!(file, "music/t.toml");
        assert!(message.contains("unknown field"), "{message}");
    }
    // In the defaults: a gate written as a decimal, refused as the toml is read.
    let (file, message) = refused_with(
        "music/defaults.toml",
        "default = \"23/25\"",
        "default = 0.92",
    );
    assert_eq!(file, "music/defaults.toml");
    let line = DEFAULTS
        .lines()
        .position(|l| l.starts_with("default = \"23/25\""))
        .expect("the gate's line")
        + 1;
    assert!(message.contains(&format!("line {line}")), "{message}");
}

/// The two halves are joined by the voices' ids: every `[[play.voice]]` names a voice of the
/// score, once, and every voice of the score has one, each refusal at the reference's line.
#[test]
fn the_play_half_is_joined_to_the_score_by_the_voices_ids() {
    // An entry for a voice the score does not have: at its `id`, line 12.
    let (file, message) = refused_with("music/t.toml", "id = \"B\"\npatch", "id = \"Q\"\npatch");
    assert_eq!(file, "music/t.toml");
    assert!(
        message.starts_with("12:6: the score has no voice \"Q\" (its voices: A, B)"),
        "{message}"
    );
    // A second entry for a voice: at the second's `id`.
    let (file, message) = refused_with("music/t.toml", "id = \"B\"\npatch", "id = \"A\"\npatch");
    assert_eq!(file, "music/t.toml");
    assert!(
        message.starts_with("12:6: voice \"A\" has a second [[play.voice]]"),
        "{message}"
    );
    // A voice of the score with no entry: at its `[[score.voice]]`'s `id`, line 5.
    let (file, message) = refused_with(
        "music/t.toml",
        "\n[[play.voice]]\nid = \"B\"\npatch = \"sine\"\n",
        "",
    );
    assert_eq!(file, "music/t.toml");
    assert!(
        message.starts_with("5:6: voice \"B\" has no [[play.voice]]"),
        "{message}"
    );
}

#[test]
fn a_voice_names_a_patch() {
    // No sound of that name: placed at the voice's `patch`.
    let (file, message) =
        refused_with("music/t.toml", "patch = \"sine\"", "patch = \"ophicleide\"");
    assert_eq!(file, "music/t.toml");
    assert!(
        message.starts_with("9:9: voice A: no patch is named `ophicleide`"),
        "{message}"
    );
    // A sound, but not a patch.
    let beep = "[[sound]]\nid = \"beep\"\ncategory = \"interface\"\n\n[[sound.layer]]\n\
                wave = \"square\"\nfreq = 880\ndecay = 0.03\n";
    let mut files = files(SCORE, &PERFORMANCE.replacen("\"sine\"", "\"beep\"", 1));
    files.insert("data/sounds/interface.toml", beep);
    let (file, message) = refusal(&files);
    assert_eq!(file, "music/t.toml");
    assert!(message.contains("`beep` is not a patch"), "{message}");
}

#[test]
fn every_patch_is_checked_as_one() {
    // No root: named or not, a sound of category "music" must be a patch.
    let (file, message) = refused_with("data/sounds/music.toml", "root = \"A4\"\n", "");
    assert_eq!(file, "data/sounds/music.toml");
    assert!(message.starts_with("patch `sine`:"), "{message}");
    assert!(message.contains("root"), "{message}");
    // More layers than `patch_layers`.
    let mut files = files(SCORE, PERFORMANCE);
    let three = format!(
        "{PATCHES}\n[[sound.layer]]\nwave = \"sine\"\nfreq = 880\ndecay = 0.1\n\n\
         [[sound.layer]]\nwave = \"sine\"\nfreq = 1320\ndecay = 0.1\n"
    );
    files.insert("data/sounds/music.toml", &three);
    let (file, message) = refusal(&files);
    assert_eq!(file, "data/sounds/music.toml");
    assert!(message.contains("layer"), "{message}");
}

#[test]
fn the_voices_are_counted_against_the_limit() {
    let (file, message) = refused_with("music/limits.toml", "voices = 120", "voices = 2");
    assert_eq!(file, "music/t.abc");
    // The first note that reaches 3: the second of voice A, with A's first ringing and B's.
    assert!(
        message.contains("bar 1:2: 3 notes sound at once, the limit is 2"),
        "{message}"
    );
    assert!(message.starts_with("9:"), "{message}");
    // A voice's own limit, from its `[[play.voice]].voices`.
    let (file, message) = refused_with(
        "music/t.toml",
        "patch = \"sine\"\n",
        "patch = \"sine\"\nvoices = 1\n",
    );
    assert_eq!(file, "music/t.abc");
    assert!(
        message.contains("voice A sounds 2 notes at once"),
        "{message}"
    );
}

#[test]
fn the_channels_and_the_sizes_are_held_to_the_limits() {
    let (file, message) = refused_with("music/limits.toml", "channels = 48", "channels = 1");
    assert_eq!(file, "music/t.abc");
    assert!(
        message.contains("2 voices: the limit `channels` is 1"),
        "{message}"
    );
    // The piece three times as long: a timed score over a KiB.
    let longer = SCORE
        .replace("C D E F |", "C D E F | C D E F | C D E F |")
        .replace("C,4 |", "C,4 | C,4 | C,4 |");
    let size = loaded(&files(&longer, PERFORMANCE)).expect("loads").all()[0].timed_size;
    assert!(size > 1024, "the piece's {size} bytes pass a KiB");
    // Only the pieces a cue names count together.
    let cued = "[[cue]]\nplace = \"title\"\npiece = \"t\"\n";
    for (from, to, file, says) in [
        (
            "piece_kib = 8192",
            "piece_kib = 1",
            "music/t.abc",
            format!(
                "its timed score is {} KiB: the limit `piece_kib` is 1",
                size.div_ceil(1024)
            ),
        ),
        (
            "music_kib = 16384",
            "music_kib = 1",
            "music/limits.toml",
            "the limit `music_kib` is 1".to_string(),
        ),
    ] {
        let mut files = files(&longer, PERFORMANCE);
        files.insert("music/limits.toml", &LIMITS.replace(from, to));
        files.insert("music/cues.toml", cued);
        let (refused, message) = refusal(&files);
        assert_eq!(refused, file);
        assert!(message.contains(&says), "{message}");
    }
    let mut uncued = files(&longer, PERFORMANCE);
    uncued.insert(
        "music/limits.toml",
        &LIMITS.replace("music_kib = 16384", "music_kib = 1"),
    );
    assert!(
        loaded(&uncued).is_ok(),
        "a piece no cue names is not held by the audio side"
    );
}

#[test]
fn a_warning_is_kept_with_its_file_and_line() {
    // `Q:120`, deprecated (ABC 2.1 §10): read, with a warning, and the piece plays.
    let score = SCORE.replace("Q:1/4=120", "Q:120");
    let pieces = loaded(&files(&score, PERFORMANCE)).expect("a warning stops nothing");
    assert_eq!(pieces.all().len(), 1);
    let warnings = pieces.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("music/t.abc:6:"), "{warnings:?}");
}

#[test]
fn only_toml_and_the_scores_are_content() {
    assert!(is_content_file("data/creatures/rat.toml"));
    assert!(is_content_file("music/t.toml"));
    assert!(is_content_file("music/t.abc"));
    assert!(!is_content_file("music/README.md"));
    assert!(!is_content_file("music/more/t.abc"));
    assert!(!is_content_file("data/t.abc"));
    assert!(!is_content_file("campaigns/showcase/music/t.abc"));
}

#[test]
fn the_rules_never_read_a_piece() {
    // The same run with the pieces changed, one added, and the limits changed plays out the
    // same, and a save stays valid: no rule reads the folder and it is not in the fingerprint.
    let mut files = ContentFiles::builtin();
    files.insert("music/t.abc", SCORE);
    files.insert("music/t.toml", PERFORMANCE);
    let fixture = files.get_optional("music/fixture.toml").expect("shipped");
    files.insert(
        "music/fixture.toml",
        &fixture.replace("rest = 1", "rest = 3"),
    );
    let limits = files.get_optional("music/limits.toml").expect("shipped");
    files.insert(
        "music/limits.toml",
        &limits.replace("voices = 120", "voices = 124"),
    );
    let other = Content::load(&files).expect("changed music loads");
    assert_eq!(other.music().all().len(), 5);
    let builtin = crate::test_support::builtin();
    assert_ne!(
        other.music().get("fixture").map(|p| &p.packed),
        builtin.music().get("fixture").map(|p| &p.packed)
    );
    assert_eq!(
        other.fingerprint_for("showcase"),
        builtin.fingerprint_for("showcase"),
        "saves stay valid"
    );
    let actions = crate::action::parse_actions("effect:fireball@20,18 wait move:N wait*3 move:S")
        .expect("actions parse");
    let mut a = World::new(builtin, "arena", None).expect("arena");
    let mut b = World::new(std::sync::Arc::new(other), "arena", None).expect("arena");
    for action in &actions {
        assert_eq!(a.apply(action), b.apply(action), "{action}");
        assert_eq!(a.state_hash(), b.state_hash(), "{action}");
    }
}
