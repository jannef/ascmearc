//! The music loader's tests: the shipped pieces, the pairing, each refusal naming its file and
//! line, and the warnings. The compile's own refusals are the score
//! crate's to test (`perform/errors_tests.rs`); here only that each reaches its file.

use super::*;
use crate::files::tests::{Files, insert, load, shipped, shipped_files, under};
use crate::files::{Refused, SoundMix};

const SOUND_LIMITS: &str = include_str!("../../../../../assets/data/sounds/limits.toml");
const SOUND_MIX: &str = include_str!("../../../../../assets/data/sounds/mix.toml");
const PATCHES: &str = include_str!("../../../../../assets/data/sounds/music.toml");
const LIMITS: &str = include_str!("../../../../../assets/music/limits.toml");
const DEFAULTS: &str = include_str!("../../../../../assets/music/defaults.toml");

/// Four notes and a held one, two voices: `A` on the sine, `B` on the sine.
pub(super) const SCORE: &str = "\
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

pub(super) const PERFORMANCE: &str = "\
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
pub(super) fn files(score: &str, performance: &str) -> Files {
    let mut files = Files::new();
    insert(&mut files, "data/sounds/limits.toml", SOUND_LIMITS);
    insert(&mut files, "data/sounds/mix.toml", SOUND_MIX);
    insert(&mut files, "data/sounds/music.toml", PATCHES);
    insert(&mut files, "music/limits.toml", LIMITS);
    insert(&mut files, "music/defaults.toml", DEFAULTS);
    insert(&mut files, "music/t.abc", score);
    insert(&mut files, "music/t.toml", performance);
    files
}

pub(super) fn loaded(files: &Files) -> Result<Pieces, Refused> {
    Pieces::load(under(files, "music/"), &load(files)?, &[])
}

/// The pieces as they ship.
fn shipped_music() -> Pieces {
    let files = shipped_files("music");
    Pieces::load(under(&files, "music/"), &shipped(), &[]).expect("the shipped pieces load")
}

/// The refusal of `files`, as `(file, message)`.
fn refusal(files: &Files) -> (String, String) {
    let Refused { file, message } = loaded(files).expect_err("refused");
    (file, message)
}

/// The refusal of the test piece with `from` replaced by `to` in the file `path`.
fn refused_with(path: &str, from: &str, to: &str) -> (String, String) {
    let mut files = files(SCORE, PERFORMANCE);
    let text = files[&(false, path.to_string())].clone();
    assert!(text.contains(from), "{path}: {from}");
    insert(&mut files, path, &text.replacen(from, to, 1));
    refusal(&files)
}

#[test]
fn the_shipped_pieces_load_and_pack() {
    let music = shipped_music();
    assert_eq!(music.limits(), &MusicLimits::default(), "limits.toml");
    assert!(music.warnings().is_empty(), "{:?}", music.warnings());
    let every = |piece| scenes(piece).into_iter().map(move |scene| (piece, scene));
    for (piece, read) in music.all().iter().flat_map(every) {
        assert_eq!(read.limits.voices, music.limits().voices, "{}", piece.id);
        // `PlaybackLimits::DEFAULT`, what the music crate's tests pack with, are the shipped
        // numbers but for the hall, which the orchestral pieces ask for.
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
    }
    // The patches are not sounds: the map cannot name one, and the set holds none.
    let sounds = shipped();
    for patch in sounds.patches() {
        assert!(sounds.get(&patch.id).is_none(), "{} is a sound", patch.id);
    }
    assert_eq!(sounds.patch_file("sine"), Some("data/sounds/music.toml"));
}

#[test]
fn a_piece_loads_with_its_peak() {
    let pieces = loaded(&files(SCORE, PERFORMANCE)).expect("loads");
    let piece = pieces.get("t").expect("the piece");
    // Each written line holds one note and the tail of the one before.
    assert_eq!(piece.peak, 3);
}

#[test]
fn content_with_no_music_loads_without_its_files() {
    let mut files = files(SCORE, PERFORMANCE);
    files.retain(|(_, path), _| !path.starts_with("music/"));
    let pieces = loaded(&files).expect("loads");
    assert!(pieces.all().is_empty());
    assert_eq!(pieces.limits(), &MusicLimits::default());
}

#[test]
fn the_files_pair_by_stem() {
    let mut alone = files(SCORE, PERFORMANCE);
    alone.remove(&(false, "music/t.toml".to_string()));
    let (file, message) = refusal(&alone);
    assert_eq!(file, "music/t.abc");
    assert!(message.contains("music/t.toml"), "{message}");

    let mut alone = files(SCORE, PERFORMANCE);
    alone.remove(&(false, "music/t.abc".to_string()));
    let (file, message) = refusal(&alone);
    assert_eq!(file, "music/t.toml");
    assert!(message.contains("music/t.abc is missing"), "{message}");

    let mut own = files(SCORE, PERFORMANCE);
    insert(&mut own, "music/limits.abc", SCORE);
    let (file, message) = refusal(&own);
    assert_eq!(file, "music/limits.abc");
    assert!(message.contains("not a piece"), "{message}");

    let mut nested = files(SCORE, PERFORMANCE);
    insert(&mut nested, "music/more/u.toml", PERFORMANCE);
    let (file, message) = refusal(&nested);
    assert_eq!(file, "music/more/u.toml");
    assert!(message.contains("no folders"), "{message}");
}

#[test]
fn the_shipped_cues_name_a_piece_for_the_title_and_for_death() {
    let music = shipped_music();
    let (index, piece) = music.cue(Place::Title).expect("the title has a cue");
    assert_eq!(music.all()[index].id, piece.id);
    let (index, piece) = music.cue(Place::Death).expect("death has a cue");
    assert_eq!(music.all()[index].id, piece.id);
}

#[test]
fn a_cue_names_a_piece_of_the_folder_and_a_place_once() {
    let cue =
        |place: &str, piece: &str| format!("[[cue]]\nplace = \"{place}\"\npiece = \"{piece}\"\n");
    let mut named = files(SCORE, PERFORMANCE);
    insert(&mut named, "music/cues.toml", &cue("title", "t"));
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
        insert(&mut files, "music/cues.toml", &text);
        let (file, message) = refusal(&files);
        assert_eq!(file, "music/cues.toml", "{text}");
        assert!(message.contains(&says), "{message}");
    }
    // A cue with no piece in the folder at all.
    let mut none = Files::new();
    insert(&mut none, "data/sounds/limits.toml", SOUND_LIMITS);
    insert(&mut none, "data/sounds/mix.toml", SOUND_MIX);
    insert(&mut none, "data/sounds/music.toml", PATCHES);
    insert(&mut none, "music/cues.toml", &cue("title", "t"));
    assert_eq!(refusal(&none).0, "music/cues.toml");
}

/// [`files`] with the piece `u` beside `t`, a seam from `t` into it, and the cue `t+u`. A note of `t`'s
/// B is held into `u`'s, whose A is on another patch.
fn programme(seam: &str) -> Files {
    let mut files = files(&SCORE.replace("G,,4 |]", "C,4 |]"), PERFORMANCE);
    let other = PERFORMANCE.replacen("patch = \"sine\"", "patch = \"violins\"", 1);
    insert(&mut files, "music/u.abc", SCORE);
    insert(&mut files, "music/u.toml", &other);
    let seam = format!("[[seam]]\nfrom = \"t\"\ninto = \"u\"\n{seam}\n");
    insert(&mut files, "music/seams.toml", &seam);
    let cue = "[[cue]]\nplace = \"title\"\npiece = \"t+u\"\n";
    insert(&mut files, "music/cues.toml", cue);
    files
}

/// The scenes of a cue's piece, read.
fn scenes(piece: &super::MusicPiece) -> Vec<ascmearc_music::PackedPiece> {
    let packed = ascmearc_music::unbind(&piece.packed).expect("a programme");
    let read = |scene| ascmearc_music::PackedPiece::read(scene).expect("reads");
    packed.into_iter().map(read).collect()
}

#[test]
fn a_programme_is_one_piece_more_of_its_pieces_scenes() {
    let files = programme("leave = \"end\"\nenter = \"1\"\ntied = [\"B\"]");
    let pieces = loaded(&files).expect("loads");
    let ids: Vec<&str> = pieces.all().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["t", "t+u", "u"]);
    let (index, piece) = pieces.cue(Place::Title).expect("the cue");
    assert_eq!((index, piece.length), (1, (0, 8000)));
    // Seven notes each, the held one once, in the scene it begins in; `u`'s A is no player of `t`'s.
    let of = |scene: &ascmearc_music::PackedPiece| (scene.notes.len(), scene.channels.len());
    let scenes: Vec<_> = scenes(piece).iter().map(of).collect();
    assert_eq!(scenes, [(7, 3), (6, 3)]);
}

/// What only a troupe's programme plays counts once against `music_kib`.
#[test]
fn a_troupes_scenes_are_not_counted_again_as_pieces() {
    let mut files = programme("leave = \"end\"\nenter = \"1\"\ntied = [\"B\"]");
    let whole = loaded(&files)
        .expect("loads")
        .get("t+u")
        .expect("the programme")
        .timed_size;
    let limits = LIMITS.replace(
        "music_kib = 32768",
        &format!("music_kib = {}", whole.div_ceil(1024)),
    );
    insert(&mut files, "music/limits.toml", &limits);
    assert!(refusal(&files).1.contains("`music_kib`"), "a place's");
    let troupe =
        "[[cue]]\nperformers = { king = [\"A\", \"A'\"], knight = [\"B\"] }\npiece = \"t+u\"\n";
    insert(&mut files, "music/cues.toml", troupe);
    loaded(&files).expect("a troupe's");
    let alone = format!("{troupe}[[cue]]\nplace = \"title\"\npiece = \"t\"\n");
    insert(&mut files, "music/cues.toml", &alone);
    assert!(
        refusal(&files).1.contains("`music_kib`"),
        "one that is played alone too"
    );
}

#[test]
fn a_seam_names_what_is_in_its_pieces() {
    let end = "leave = \"end\"\nenter = \"1\"\n";
    for (seam, says) in [
        ("leave = \"9\"\nenter = \"1\"".into(), "no bar 9"),
        (
            "leave = \"2:3\"\nenter = \"1\"".into(),
            "must be a bar line",
        ),
        (format!("{end}tied = [\"Q\"]"), "`t` has no voice `Q`"),
        (
            format!("{end}tied = [\"A\"]"),
            "voice A is tied, and no voice of `u`",
        ),
        (
            format!("{end}voices = [[\"A\", \"Q\"]]"),
            "`u` has no voice `Q`",
        ),
        (
            format!("{end}voices = [[\"A\", \"A\"]]"),
            "`voices` names A and A, whose patches or players differ",
        ),
        (
            format!("{end}voices = [[\"B\", \"B\"], [\"A\", \"B\"]]"),
            "`voices` names A and B, and one of them is in another pair",
        ),
        (
            "leave = \"end\"\nenter = \"2\"\ntied = [\"B\"]".into(),
            "none of its notes held to the line begins again",
        ),
        (
            format!("{end}[[seam]]\nfrom = \"t\"\ninto = \"u\"\n{end}"),
            "two seams into `u`",
        ),
    ] {
        let (file, message) = refusal(&programme(&seam));
        assert_eq!(file, "music/seams.toml", "{message}");
        assert!(message.contains(says), "{message}");
    }
    // The cue's pieces the other way about have none.
    let mut files = programme(end);
    let cue = "[[cue]]\nplace = \"title\"\npiece = \"u+t\"\n";
    insert(&mut files, "music/cues.toml", cue);
    assert!(refusal(&files).1.contains("no such seam"));
    insert(&mut files, "music/cues.toml", &cue.replace("u+t", "t+v"));
    assert!(refusal(&files).1.contains("there is no music/v.abc"));
}

/// A piece with no words leads into one of any language; one of another language does not.
#[test]
fn a_seam_is_in_one_language() {
    let sounds = shipped_files("data/sounds");
    let both = |first: &str, second: &str| {
        let mut files = programme("leave = \"end\"\nenter = \"1\"\n");
        for (path, more) in [("vowels", ""), ("ipa", "\n[language.other]\n")] {
            let path = format!("data/sounds/{path}.toml");
            let text = &sounds[&(false, path.clone())];
            insert(&mut files, &path, &format!("{text}{more}"));
        }
        for (piece, language) in [("t", first), ("u", second)] {
            let path = format!("music/{piece}.toml");
            let text = files[&(false, path.clone())].clone();
            let play = format!("[play]\n{language}\n\n[[play.voice]]\n");
            insert(
                &mut files,
                &path,
                &text.replacen("[[play.voice]]\n", &play, 1),
            );
        }
        loaded(&files).map(|_| ())
    };
    let (german, other) = ("language = \"german\"", "language = \"other\"");
    for (first, second) in [("", german), (german, ""), (german, german)] {
        both(first, second).unwrap_or_else(|e| panic!("{first}, {second}: {}", e.message));
    }
    let refused = both(german, other).expect_err("two languages");
    assert!(
        refused.message.contains("two languages"),
        "{}",
        refused.message
    );
}

#[test]
fn a_middle_piece_is_entered_before_it_is_left() {
    let three = |enter: &str, leave: &str| {
        let mut files = programme(&format!(
            "leave = \"end\"\nenter = \"{enter}\"\n\
             [[seam]]\nfrom = \"u\"\ninto = \"t\"\nleave = \"{leave}\"\nenter = \"1\""
        ));
        let cue = "[[cue]]\nplace = \"title\"\npiece = \"t+u+t\"\n";
        insert(&mut files, "music/cues.toml", cue);
        files
    };
    let pieces = loaded(&three("1", "2")).expect("loads");
    assert_eq!(
        pieces.cue(Place::Title).expect("the cue").1.length,
        (0, 10000)
    );
    let (file, message) = refusal(&three("2", "2"));
    assert_eq!(file, "music/seams.toml");
    let says = "`t` into `u`: entered at bar line 2, where `u` has already been left";
    assert!(message.contains(says), "{message}");
}

/// Two scenes are held at once, however many there are, and a scene knows its neighbours alone.
#[test]
fn a_programme_is_as_big_as_two_of_its_scenes() {
    let mut files = programme(
        "leave = \"end\"\nenter = \"1\"\n\
         [[seam]]\nfrom = \"u\"\ninto = \"t\"\nleave = \"end\"\nenter = \"1\"",
    );
    let mut of = |times: usize| {
        let id = vec!["t+u"; times].join("+");
        let cue = format!("[[cue]]\nplace = \"title\"\npiece = \"{id}\"\n");
        insert(&mut files, "music/cues.toml", &cue);
        let pieces = loaded(&files).expect("loads");
        let sizes: Vec<_> = pieces.all().iter().map(|p| p.timed_size).collect();
        (pieces.cue(Place::Title).expect("the cue").1.clone(), sizes)
    };
    let ((four, sizes), (twelve, _)) = (of(2), of(6));
    assert_eq!(four.timed_size, twelve.timed_size);
    assert!(four.timed_size < 2 * sizes.iter().sum::<usize>());
    assert_eq!(scenes(&four)[1].notes, scenes(&twelve)[5].notes);
    assert_eq!(scenes(&twelve).len(), 12);
}

#[test]
fn every_shipped_seam_joins_its_pieces() {
    let mut files = shipped_files("music");
    let seams = seams::read(&files[&(false, "music/seams.toml".to_string())]).expect("reads");
    assert!(!seams.is_empty());
    let cues: String = (seams.iter())
        .map(|s| {
            let id = format!("{}+{}", s.from, s.into);
            format!("[[cue]]\nperformer = \"{id}\"\npiece = \"{id}\"\n")
        })
        .collect();
    insert(&mut files, "music/cues.toml", &cues);
    // Every seam's two pieces once more, beside the pieces: far more than a game's cues hold.
    let limits = &files[&(false, "music/limits.toml".to_string())];
    let limits = limits.replace("music_kib = 32768", "music_kib = 131072");
    insert(&mut files, "music/limits.toml", &limits);
    let music = Pieces::load(under(&files, "music/"), &shipped(), &[]).expect("they join");
    assert_eq!(music.performers().len(), seams.len());
}

#[test]
fn a_performers_cue_names_a_creature_and_a_piece() {
    let whole = "[[cue]]\nperformer = \"organist\"\npiece = \"t\"\n";
    let mut files = files(SCORE, PERFORMANCE);
    insert(&mut files, "music/cues.toml", whole);
    let pieces = loaded(&files).expect("loads");
    assert_eq!(pieces.performed_by("organist"), Some(0));
    assert_eq!(pieces.performed_by("bagpiper"), None);
    for (text, says) in [
        (
            format!("{whole}{whole}"),
            "the performer `organist` has two cues",
        ),
        (
            format!("{whole}place = \"title\"\n"),
            "names a `place`, a `performer`, or `performers`, and one of them",
        ),
        (
            whole.replace("\"t\"", "\"u\""),
            "the performer `organist` names the piece `u`",
        ),
    ] {
        let mut files = self::files(SCORE, PERFORMANCE);
        insert(&mut files, "music/cues.toml", &text);
        let (file, message) = refusal(&files);
        assert_eq!(file, "music/cues.toml", "{text}");
        assert!(message.contains(says), "{message}");
    }
    // A creature the content does not have, or one that makes no music: a warning.
    let mut pieces = pieces;
    pieces.check_performers(|id| id == "organist");
    assert!(pieces.warnings().is_empty(), "{:?}", pieces.warnings());
    pieces.check_performers(|_| false);
    assert_eq!(pieces.warnings().len(), 1);
    assert!(pieces.warnings()[0].starts_with("music/cues.toml: `organist`"));
}

#[test]
fn a_troupes_cue_gives_each_voice_to_one_performer() {
    let whole = "[[cue]]\nperformers = { king = [\"A\"], knight = [\"B\"] }\npiece = \"t\"\n";
    let mut files = files(SCORE, PERFORMANCE);
    insert(&mut files, "music/cues.toml", whole);
    let pieces = loaded(&files).expect("loads");
    let piece = pieces.get("t").expect("the piece");
    assert_eq!(pieces.performed_by("knight"), Some(0));
    assert_eq!(pieces.shares(piece), [[0, 1]]);
    for (from, to, says) in [
        ("[\"B\"]", "[\"C\"]", "`t` has no voice `C`"),
        (
            "[\"B\"]",
            "[\"A\", \"B\"]",
            "the voice `A` of `t` is named twice",
        ),
        (", knight = [\"B\"]", "", "the voice `B` of `t` is nobody's"),
        (
            "[\"B\"]",
            "[]",
            "each of the `performers` of `t` has a voice",
        ),
        (
            " king = [\"A\"], knight = [\"B\"] ",
            "",
            "the `performers` of `t` are nobody",
        ),
        (
            "piece",
            "performer = \"organist\"\npiece",
            "and one of them",
        ),
        (
            "[[cue]]",
            "[[cue]]\nplace = \"title\"\npiece = \"t\"\n[[cue]]",
            "the place `title` cannot play it",
        ),
        (
            "[[cue]]",
            "[[cue]]\nperformer = \"organist\"\npiece = \"t\"\n[[cue]]",
            "`organist` has no voice of `t`",
        ),
        (
            "[[cue]]",
            "[[cue]]\nperformer = \"king\"\npiece = \"t\"\n[[cue]]",
            "the performer `king` has two cues",
        ),
    ] {
        insert(&mut files, "music/cues.toml", &whole.replace(from, to));
        let (file, message) = refusal(&files);
        assert_eq!(file, "music/cues.toml", "{to}");
        assert!(message.contains(says), "{message}");
    }
}

/// The quality tiers of the shipped pieces (docs/dev/music.md "Section players"): each costs more
/// than the one below, and the one Auto plays at a rate is within the budget there; Max always
/// plays as it is.
#[test]
fn auto_plays_each_shipped_piece_within_the_budget() {
    use ascmearc_music::Quality;
    use ascmearc_music::timed::tier;
    let music = shipped_music();
    let every = |piece| scenes(piece).into_iter().map(move |scene| (piece, scene));
    for (piece, read) in music.all().iter().flat_map(every) {
        assert!(read.costs.is_sorted(), "{}: {:?}", piece.id, read.costs);
        let budget = u128::from(read.limits.budget) * 1000;
        for rate in [44_100, 48_000, 96_000, 192_000] {
            let (played, at, _) = tier(&read, rate, Quality::Auto).expect("a tier");
            let cost = u128::from(read.costs[played]) * u128::from(at);
            assert!(cost <= budget, "{} at {rate} Hz: {cost}", piece.id);
        }
        assert_eq!(tier(&read, 192_000, Quality::MAX), Some((3, 192_000, 1)));
    }
}

#[test]
fn the_mix_numbers_are_packed_with_the_piece() {
    let mix = SOUND_MIX.replace("least_rate = 44100", "least_rate = 48000");
    let mut files = files(SCORE, PERFORMANCE);
    insert(&mut files, "data/sounds/mix.toml", &mix);
    let piece = loaded(&files).expect("loads").all()[0].clone();
    let read = ascmearc_music::PackedPiece::read(&piece.packed).expect("reads");
    assert_eq!(read.limits.least_rate, 48_000);
    assert_eq!(read.limits.budget, 12_000_000);
    assert_eq!(read.limits.reference, -23.0);
}

/// A piece whose `[play]` asks for the hall is packed with the mix's `[music.hall]`;
/// one that does not, or says `false`, has none; one that asks when the mix has none is refused
/// at its `hall`; and a hall number out of its range is refused in the mix.
#[test]
fn a_piece_asks_for_the_hall_and_gets_the_mixs() {
    let hall = |files: &Files| {
        let piece = loaded(files).expect("loads").all()[0].clone();
        ascmearc_music::PackedPiece::read(&piece.packed)
            .expect("reads")
            .limits
            .hall
    };
    let asking = format!("[play]\nhall = true\n\n{PERFORMANCE}");
    let shipped = SoundMix::from_toml(SOUND_MIX).expect("the mix reads");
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
    insert(&mut without, "data/sounds/mix.toml", &mix);
    let (file, message) = refusal(&without);
    assert_eq!(file, "music/t.toml");
    assert!(message.starts_with("2:8: `hall = true`"), "{message}");
    assert_eq!(
        hall(&{
            let mut files = files(SCORE, PERFORMANCE);
            insert(&mut files, "data/sounds/mix.toml", &mix);
            files
        }),
        None
    );
    // A hall number out of its range.
    let wide = SOUND_MIX.replace("decay = 2.2 ", "decay = 9.0 ");
    assert!(
        SoundMix::from_toml(&wide)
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
        files.remove(&(false, missing.to_string()));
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
        ("voices = 128", "voices = 0", "`voices` is 0"),
        (
            "voices = 128",
            "voices = 257",
            "`voices` is 257: its ceiling is 256",
        ),
        ("channels = 80", "channels = 257", "its ceiling is 256"),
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
            "music_kib = 32768",
            "music_kib = 131073",
            "its ceiling is 131072",
        ),
        (
            "music_kib = 32768",
            "music_kib = 32768\ntempo = 1",
            "unknown field",
        ),
        ("music_kib = 32768", "", "missing field `music_kib`"),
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
    // One that a network plays has a patch too.
    let (_, message) = refused_with("music/t.toml", "patch = \"sine\"", "network = \"woglinde\"");
    assert!(
        message.starts_with("9:11: voice A: beside the network `woglinde` it wants a `patch`"),
        "{message}"
    );
    // Then it is packed twice, and without the networks as if it named none.
    let one = |performance: &str| {
        let pieces = loaded(&files(SCORE, performance)).expect("loads");
        pieces.get("t").expect("the piece").clone()
    };
    let both = PERFORMANCE.replacen("patch", "network = \"woglinde\"\npatch", 1);
    let (plain, both) = (one(PERFORMANCE), one(&both));
    assert!(plain.sung.is_none() && both.packed == plain.packed);
    assert!(both.sung.is_some_and(|sung| sung != both.packed));
    let voice = "[[play.voice]]";
    let play = format!("[play]\nlanguage = \"x\"\n\n{voice}");
    let (_, message) = refused_with("music/t.toml", voice, &play);
    assert!(
        message.contains("no language `x` in data/sounds/ipa.toml"),
        "{message}"
    );
    let sung = PERFORMANCE.replacen("id = \"A\"\n", "id = \"A\"\nwords = true\n", 1);
    let score = SCORE.replacen("G4 |]\n", "G4 |]\nw: la la la la la\n", 1);
    let (file, message) = refusal(&files(&score, &sung));
    assert_eq!(file, "music/t.toml");
    assert!(
        message.contains("the piece has words: `language` in [play] says which"),
        "{message}"
    );
    let (_, message) = refused_with("music/t.toml", "patch = \"sine\"", "");
    assert!(
        message.starts_with("8:6: voice A: no `patch` says what plays it"),
        "{message}"
    );
    // A sound, but not a patch.
    let beep = "[[sound]]\nid = \"beep\"\ncategory = \"interface\"\n\n[[sound.layer]]\n\
                wave = \"square\"\nfreq = 880\ndecay = 0.03\n";
    let mut files = files(SCORE, &PERFORMANCE.replacen("\"sine\"", "\"beep\"", 1));
    insert(&mut files, "data/sounds/interface.toml", beep);
    let (file, message) = refusal(&files);
    assert_eq!(file, "music/t.toml");
    assert!(message.contains("`beep` is not a patch"), "{message}");
}

/// The shipped mute is a violin's and no flute's: a cue on a voice that lacks its tone is refused at
/// the tone.
#[test]
fn a_cue_names_a_tone_that_its_voice_has() {
    let cue = |voice: &str| {
        format!(
            "[[score.expression]]\nword = \"D\"\nat = \"1\"\nvoices = [\"{voice}\"]\ntone = \"muted\"\n\n"
        )
    };
    let muted = |patch: &str| {
        let play = PERFORMANCE.replacen("patch = \"sine\"", &format!("patch = \"{patch}\""), 1);
        let play = play.replacen("patch = \"sine\"", "patch = \"violins\"", 1);
        let mut files = files(SCORE, &format!("{}{}{play}", cue("B"), cue("A")));
        let tones = include_str!("../../../../../assets/data/sounds/tones.toml");
        insert(&mut files, "data/sounds/tones.toml", tones);
        files
    };
    for patch in ["violins", "violas", "cellos", "basses", "pizzicato_low"] {
        loaded(&muted(patch)).unwrap_or_else(|e| panic!("{patch}: {e}"));
    }
    let (file, message) = refusal(&muted("flute"));
    assert_eq!(file, "music/t.toml");
    // Its own cue, not the first with that tone.
    let why = "11:8: voice A: `flute` has no tone `muted` in data/sounds/tones.toml";
    assert_eq!(message, why);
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
    insert(&mut files, "data/sounds/music.toml", &three);
    let (file, message) = refusal(&files);
    assert_eq!(file, "data/sounds/music.toml");
    assert!(message.contains("layer"), "{message}");
}

#[test]
fn the_voices_are_counted_against_the_limit() {
    let (file, message) = refused_with("music/limits.toml", "voices = 128", "voices = 2");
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
    let (file, message) = refused_with("music/limits.toml", "channels = 80", "channels = 1");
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
    for (from, to, file, says) in [
        (
            "piece_kib = 8192",
            "piece_kib = 1",
            "music/t.abc",
            format!(
                "the timed score of `t` is {} KiB: the limit `piece_kib` is 1",
                size.div_ceil(1024)
            ),
        ),
        (
            "music_kib = 32768",
            "music_kib = 1",
            "music/limits.toml",
            "the limit `music_kib` is 1".to_string(),
        ),
    ] {
        let mut files = files(&longer, PERFORMANCE);
        insert(&mut files, "music/limits.toml", &LIMITS.replace(from, to));
        let (refused, message) = refusal(&files);
        assert_eq!(refused, file);
        assert!(message.contains(&says), "{message}");
    }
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
