//! The game's pieces and defaults through the music crates. The score and music crates' own tests
//! read fixtures of their own and nothing of `assets/`; what holds the shipped pieces
//! themselves is here, beside the loader's tests (`tests.rs`, which loads every piece the way
//! the game does: parse, expand, compile, pack, the voices' join, the budget).

use crate::files::tests::shipped_files;
use ascmearc_music::voices::{cost, count};
use ascmearc_score::abc::parse;
use ascmearc_score::expand::{Limits, expand};
use ascmearc_score::fixed::Fixed;
use ascmearc_score::perform::file::{Defaults, Performance};
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_score::report::Compiled;
use ascmearc_score::score::{NoteParam, Score};
use ascmearc_score::time::Time;

const DEFAULTS: &str = include_str!("../../../../../assets/music/defaults.toml");
const VORSPIEL: &str = include_str!("../../../../../assets/music/rheingold_vorspiel.abc");
const MAIDENS: &str = include_str!("../../../../../assets/music/rheingold_rhinemaidens.abc");
const MAIDENS_FILE: &str = include_str!("../../../../../assets/music/rheingold_rhinemaidens.toml");
const ALBERICH: &str = include_str!("../../../../../assets/music/rheingold_alberich.abc");
const ALBERICH_FILE: &str = include_str!("../../../../../assets/music/rheingold_alberich.toml");
const GOLD: &str = include_str!("../../../../../assets/music/rheingold_gold.abc");
const GOLD_FILE: &str = include_str!("../../../../../assets/music/rheingold_gold.toml");
const CHANGE: &str = include_str!("../../../../../assets/music/rheingold_change.abc");
const CHANGE_FILE: &str = include_str!("../../../../../assets/music/rheingold_change.toml");
const MORNING: &str = include_str!("../../../../../assets/music/rheingold_morning.abc");
const MORNING_FILE: &str = include_str!("../../../../../assets/music/rheingold_morning.toml");
const GIANTS: &str = include_str!("../../../../../assets/music/rheingold_giants.abc");
const GIANTS_FILE: &str = include_str!("../../../../../assets/music/rheingold_giants.toml");
const LOGE: &str = include_str!("../../../../../assets/music/rheingold_loge.abc");
const LOGE_FILE: &str = include_str!("../../../../../assets/music/rheingold_loge.toml");
const OFFER: &str = include_str!("../../../../../assets/music/rheingold_offer.abc");
const OFFER_FILE: &str = include_str!("../../../../../assets/music/rheingold_offer.toml");
const APPLES: &str = include_str!("../../../../../assets/music/rheingold_apples.abc");
const APPLES_FILE: &str = include_str!("../../../../../assets/music/rheingold_apples.toml");
const TARNHELM: &str = include_str!("../../../../../assets/music/rheingold_tarnhelm.abc");
const TARNHELM_FILE: &str = include_str!("../../../../../assets/music/rheingold_tarnhelm.toml");
const MIME: &str = include_str!("../../../../../assets/music/rheingold_mime.abc");
const MIME_FILE: &str = include_str!("../../../../../assets/music/rheingold_mime.toml");
const HOARD: &str = include_str!("../../../../../assets/music/rheingold_hoard.abc");
const HOARD_FILE: &str = include_str!("../../../../../assets/music/rheingold_hoard.toml");
const BOAST: &str = include_str!("../../../../../assets/music/rheingold_boast.abc");
const BOAST_FILE: &str = include_str!("../../../../../assets/music/rheingold_boast.toml");
const SERPENT: &str = include_str!("../../../../../assets/music/rheingold_serpent.abc");
const SERPENT_FILE: &str = include_str!("../../../../../assets/music/rheingold_serpent.toml");
const ASCENT: &str = include_str!("../../../../../assets/music/rheingold_ascent.abc");
const RANSOM: &str = include_str!("../../../../../assets/music/rheingold_ransom.abc");
const ASCENT_FILE: &str = include_str!("../../../../../assets/music/rheingold_ascent.toml");
const RANSOM_FILE: &str = include_str!("../../../../../assets/music/rheingold_ransom.toml");
const RING: &str = include_str!("../../../../../assets/music/rheingold_ring.abc");
const RING_FILE: &str = include_str!("../../../../../assets/music/rheingold_ring.toml");
const CURSE: &str = include_str!("../../../../../assets/music/rheingold_curse.abc");
const CURSE_FILE: &str = include_str!("../../../../../assets/music/rheingold_curse.toml");
const FREIA: &str = include_str!("../../../../../assets/music/rheingold_freia.abc");
const FREIA_FILE: &str = include_str!("../../../../../assets/music/rheingold_freia.toml");
const MEASURE: &str = include_str!("../../../../../assets/music/rheingold_measure.abc");
const MEASURE_FILE: &str = include_str!("../../../../../assets/music/rheingold_measure.toml");
const ERDA: &str = include_str!("../../../../../assets/music/rheingold_erda.abc");
const ERDA_FILE: &str = include_str!("../../../../../assets/music/rheingold_erda.toml");
const FAFNER: &str = include_str!("../../../../../assets/music/rheingold_fafner.abc");
const FAFNER_FILE: &str = include_str!("../../../../../assets/music/rheingold_fafner.toml");
const HORN: &str = include_str!("../../../../../assets/music/siegfried_horn_call.abc");
const HORN_FILE: &str = include_str!("../../../../../assets/music/siegfried_horn_call.toml");
const FORGING: &str = include_str!("../../../../../assets/music/siegfried_forging.abc");
const FORGING_FILE: &str = include_str!("../../../../../assets/music/siegfried_forging.toml");
const FOREST: &str = include_str!("../../../../../assets/music/siegfried_forest_murmurs.abc");
const FOREST_FILE: &str = include_str!("../../../../../assets/music/siegfried_forest_murmurs.toml");
const MARCH: &str = include_str!("../../../../../assets/music/goetterdaemmerung_funeral_march.abc");
const MARCH_FILE: &str =
    include_str!("../../../../../assets/music/goetterdaemmerung_funeral_march.toml");
const MAGIC_FIRE: &str = include_str!("../../../../../assets/music/walkuere_magic_fire.abc");
const MAGIC_FIRE_FILE: &str = include_str!("../../../../../assets/music/walkuere_magic_fire.toml");
const STORM: &str = include_str!("../../../../../assets/music/walkuere_storm.abc");
const STORM_FILE: &str = include_str!("../../../../../assets/music/walkuere_storm.toml");
const NIBELHEIM: &str = include_str!("../../../../../assets/music/rheingold_nibelheim.abc");
const NIBELHEIM_FILE: &str = include_str!("../../../../../assets/music/rheingold_nibelheim.toml");
const BRIDGE: &str = include_str!("../../../../../assets/music/rheingold_rainbow_bridge.abc");
const BRIDGE_FILE: &str = include_str!("../../../../../assets/music/rheingold_rainbow_bridge.toml");
const FAREWELL: &str = include_str!("../../../../../assets/music/walkuere_farewell.abc");
const FAREWELL_FILE: &str = include_str!("../../../../../assets/music/walkuere_farewell.toml");
const VALHALLA: &str = include_str!("../../../../../assets/music/rheingold_valhalla.abc");
const VALHALLA_FILE: &str = include_str!("../../../../../assets/music/rheingold_valhalla.toml");
const HAGEN: &str = include_str!("../../../../../assets/music/goetterdaemmerung_hagen_call.abc");
const HAGEN_FILE: &str =
    include_str!("../../../../../assets/music/goetterdaemmerung_hagen_call.toml");
const DAWN: &str = include_str!("../../../../../assets/music/goetterdaemmerung_dawn.abc");
const DAWN_FILE: &str = include_str!("../../../../../assets/music/goetterdaemmerung_dawn.toml");
const JOURNEY: &str =
    include_str!("../../../../../assets/music/goetterdaemmerung_rhine_journey.abc");
const JOURNEY_FILE: &str =
    include_str!("../../../../../assets/music/goetterdaemmerung_rhine_journey.toml");
const RIDE: &str = include_str!("../../../../../assets/music/walkuere_ride.abc");
const RIDE_FILE: &str = include_str!("../../../../../assets/music/walkuere_ride.toml");

/// `abc` compiled with the performance `perf` and the shipped defaults.
fn compiled(abc: &str, perf: &str) -> Compiled {
    let p: Performance = toml::from_str(perf).expect("the performance is toml");
    let d: Defaults = toml::from_str(DEFAULTS).expect("the defaults are toml");
    compile_piece(&Sources::new(abc, perf, DEFAULTS), &p, &d, &Limits::DEFAULT)
        .unwrap_or_else(|e| panic!("{}", e.first()))
}

fn piece(abc: &str, perf: &str) -> Score {
    compiled(abc, perf).score
}

/// A piece of the game's: its file's `[score]` half, the score's performance (the loader reads
/// the file whole, with its `[play]`).
fn game_piece(abc: &str, file: &str) -> Score {
    #[derive(serde::Deserialize)]
    struct GameFile {
        score: Performance,
        #[serde(rename = "play")]
        _play: toml::Table,
    }
    let f: GameFile = toml::from_str(file).expect("the game's file is toml");
    let d: Defaults = toml::from_str(DEFAULTS).expect("the defaults are toml");
    match compile_piece(
        &Sources::new(abc, file, DEFAULTS),
        &f.score,
        &d,
        &Limits::DEFAULT,
    ) {
        Ok(c) => c.score,
        Err(e) => panic!("{}", e.first()),
    }
}

/// dB in tenths, as fixed point: `db(-33)` is -3.3 dB.
fn db(tenths: i32) -> Fixed {
    Fixed::nearest(Time::new(i64::from(tenths), 10).expect("a time")).expect("fits")
}

/// A written length times the default gate, `[gate].default = "23/25"`.
fn gated(written: Time) -> Time {
    written.checked_scale(23, 25).expect("fits")
}

/// The game's `defaults.toml` plays the ABC standard's dynamics (§4.14, the score crate's
/// `Defaults::standard`) flatter: each mark is as loud as the one before it or louder, none is under
/// the standard's, and a note before any mark is `mf`, as the standard has it.
#[test]
fn the_shipped_defaults_flatten_the_standards_dynamics_and_keep_their_order() {
    let abc = "%abc-2.1\nX:1\nT:t\nL:1/4\nQ:1/4=60\nK:C\n\
               C !pppp!C !ppp!C !pp!C !p!C !mp!C !mf!C !f!C !ff!C !fff!C !ffff!C|]\n";
    let perf = "[[voice]]\nid = \"1\"\n";
    let shipped = piece(abc, perf);
    let p: Performance = toml::from_str(perf).expect("toml");
    let standard = compile_piece(
        &Sources::new(abc, perf, ""),
        &p,
        &Defaults::standard(),
        &Limits::DEFAULT,
    )
    .unwrap_or_else(|e| panic!("{}", e.first()))
    .score;
    let gains = |s: &Score| s.notes.iter().map(|n| n.gain).collect::<Vec<_>>();
    assert_eq!(shipped.notes.len(), 11);
    let (shipped, standard) = (gains(&shipped), gains(&standard));
    assert_eq!(shipped[0], shipped[6], "no mark is mf");
    assert!(shipped[1..].is_sorted(), "{shipped:?}");
    let flatter = shipped
        .iter()
        .zip(&standard)
        .all(|(ours, theirs)| ours >= theirs);
    assert!(flatter, "{shipped:?} under {standard:?}");
}

#[test]
fn the_vorspiels_sehr_zart_softens_and_joins_the_trumpets_from_bar_113() {
    // The score's PERFORMANCE NOTES: "113 Tr1 Tr2 Tr3 BTr "sehr zart"". The trumpets write no
    // dynamic, so it holds to the end (design §6.1): every note of theirs from bar 113 is 4 dB
    // under the start dynamic, sounds its whole written length unless a slur already joined it,
    // and nothing else of the piece moves.
    let abc = VORSPIEL;
    let parsed = parse(abc).expect("the Vorspiel parses");
    let timeline = expand(abc, &parsed.file, None, &Limits::DEFAULT).expect("the Vorspiel expands");
    let mut perf = String::new();
    for v in &timeline.voices {
        perf.push_str(&format!("[[voice]]\nid = \"{}\"\n", v.id));
    }
    let plain = piece(abc, &perf);
    perf.push_str(
        "[[expression]]\nword = \"sehr zart\"\nat = \"113\"\n\
         voices = [\"Tr1\", \"Tr2\", \"Tr3\", \"BTr\"]\ngain = -4.0\ngate = 1\n",
    );
    let zart_compiled = compiled(abc, &perf);
    let zart = &zart_compiled.score;
    let trumpets = ["Tr1", "Tr2", "Tr3", "BTr"];
    // Bar 113 of 6/8 starts after 112 bars of 3/4.
    let from = Time::whole(84);
    let mut reached = 0;
    let mut joined = 0;
    assert_eq!(plain.notes.len(), zart.notes.len());
    for (a, b) in plain.notes.iter().zip(&zart.notes) {
        let id = zart.channels[usize::from(b.channel)].id.as_str();
        if !trumpets.contains(&id) || b.onset < from {
            assert_eq!(a, b);
            continue;
        }
        reached += 1;
        assert_eq!((a.onset, a.pitch), (b.onset, b.pitch));
        assert_eq!(a.gain, db(-48));
        assert_eq!(b.gain, db(-88));
        assert!(b.length >= a.length);
        if b.length > a.length {
            assert_eq!(a.length, gated(b.length));
            joined += 1;
        }
    }
    assert_eq!(zart_compiled.report.expressions[0].notes, reached);
    assert!(reached > 0 && joined > 0);
}

/// The print's own shape: the horn alone, on the notes of F major, until the tubas enter in bar
/// 44; they play one line an octave apart, as the cellos and basses do from one staff.
#[test]
fn siegfrieds_horn_calls_alone_until_the_tubas_wake_an_octave_apart() {
    let s = game_piece(HORN, HORN_FILE);
    let line = |id: &str| -> Vec<(Time, Time, i64)> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        s.notes
            .iter()
            .filter(|n| usize::from(n.channel) == channel)
            .map(|n| (n.onset, n.length, n.pitch.ratio().num()))
            .collect()
    };
    // Bar 44 of 6/8 starts after 43 bars of 3/4.
    let wakes = Time::new(43 * 3, 4).expect("a time");
    let horn = line("Hr");
    assert!(horn.iter().any(|n| n.0 < wakes));
    for (at, _, pitch) in horn {
        assert!(
            [0, 2, 4, 5, 7, 9, 10].contains(&(pitch % 12)),
            "{at:?}: {pitch}"
        );
    }
    for (upper, lower) in [("BT", "CBT"), ("Vc", "CB")] {
        let upper = line(upper);
        assert!(upper[0].0 >= wakes);
        let octave_down: Vec<_> = upper.iter().map(|n| (n.0, n.1, n.2 - 12)).collect();
        assert_eq!(line(lower), octave_down);
    }
    assert_eq!(line("BT")[0].0, wakes);
}

/// The print's hammer: one note in three strengths, from the first beat until the last stroke in bar
/// 80. From bar 84 the sword hisses in the water: the kettledrum rolls one held note, and the
/// cellos and basses run an octave apart.
#[test]
fn siegfrieds_hammer_strikes_three_strengths_until_the_sword_is_in_the_water() {
    let s = game_piece(FORGING, FORGING_FILE);
    let bar = |n: i64| Time::whole(n - 1);
    let line = |id: &str| -> Vec<(Time, Time, i64, Fixed)> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        s.notes
            .iter()
            .filter(|n| usize::from(n.channel) == channel)
            .map(|n| (n.onset, n.length, n.pitch.ratio().num(), n.gain))
            .collect()
    };
    let hammer = line("Ham");
    assert!(hammer.iter().all(|n| n.2 == 77));
    assert_eq!(hammer[0].0, bar(1));
    let last = hammer.last().expect("strokes").0;
    assert!(bar(80) < last && last < bar(81));
    let mut strengths: Vec<Fixed> = hammer.iter().map(|n| n.3).collect();
    strengths.sort_unstable();
    strengths.dedup();
    assert_eq!(strengths, [db(-80), db(-48), db(-10)]);

    let roll: Vec<_> = line("Pk").into_iter().filter(|n| n.0 >= bar(84)).collect();
    assert_eq!(roll.len(), 1);
    let from_84 = |id: &str| -> Vec<(Time, i64)> {
        let notes = line(id).into_iter().filter(|n| n.0 >= bar(84));
        notes.map(|n| (n.0, n.2)).collect()
    };
    let octave_down: Vec<_> = from_84("Vc").iter().map(|n| (n.0, n.1 - 12)).collect();
    assert_eq!(octave_down.len(), 7 * 16);
    assert_eq!(from_84("CB"), octave_down);
}

/// The funeral march: the timpani alone strike the death rhythm of bar 1, the tubas in E-flat and
/// B-flat double the horns in C an octave apart, the sword is the first trumpet's C major chord, and
/// horns in F, trumpets in B-flat and the bass trumpet in C sound Siegfried's theme on the same notes.
#[test]
fn the_funeral_march_begins_with_the_death_rhythm_and_its_brass_agrees_on_the_themes() {
    let s = game_piece(MARCH, MARCH_FILE);
    let line = |id: &str, from: i64, to: i64| -> Vec<(Time, i64)> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|n| {
            usize::from(n.channel) == channel
                && Time::whole(from - 1) <= n.onset
                && n.onset < Time::whole(to)
        });
        notes.map(|n| (n.onset, n.pitch.ratio().num())).collect()
    };
    let sixteenth = |n: i64| Time::new(n, 16).expect("a time");
    let rhythm = [0, 1, 7, 8].map(|n| (sixteenth(n), 49));
    assert_eq!(line("PkB", 1, 1), rhythm);
    let first_bar = s.notes.iter().filter(|n| n.onset < Time::whole(1));
    assert_eq!(first_bar.count(), 4);

    let up = |line: Vec<(Time, i64)>, by: i64| -> Vec<(Time, i64)> {
        line.into_iter().map(|n| (n.0, n.1 + by)).collect()
    };
    assert_eq!(up(line("BT", 4, 8), 12), line("TT", 4, 8));
    let mut octaves = [line("TT", 4, 8), line("BT", 4, 8)].concat();
    octaves.sort_unstable();
    let mut horns = line("HrA", 4, 8);
    horns.sort_unstable();
    assert_eq!(horns, octaves);

    let sword: Vec<i64> = line("TrA", 41, 43).iter().map(|n| n.1).collect();
    assert_eq!(sword, [67, 72, 60, 64, 67, 72, 76, 72, 72]);

    let theme = line("TrA", 57, 57);
    assert_eq!(theme.len(), 6);
    assert_eq!(line("HrA", 57, 57), theme);
    assert_eq!(up(line("BTr", 57, 57), 12), theme);
}

/// The Ride of the Valkyries: the theme is one line in the print's three transpositions, bass trumpet
/// in D, horns in E and trombones as they sound, first in B minor and from bar 59 in B major, and the
/// bassoons ride with the cellos.
#[test]
fn the_ride_of_the_valkyries_has_one_theme_in_minor_and_then_in_major() {
    let s = game_piece(RIDE, RIDE_FILE);
    let eighths = |n: i64| Time::new(n, 8).expect("a time");
    let line = |id: &str, from: i64, to: i64| -> Vec<(Time, i64)> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|n| {
            usize::from(n.channel) == channel
                && eighths(9 * from - 8) <= n.onset
                && n.onset < eighths(9 * to + 1)
        });
        notes.map(|n| (n.onset, n.pitch.ratio().num())).collect()
    };
    let pitches = |line: &[(Time, i64)]| -> Vec<i64> { line.iter().map(|n| n.1).collect() };

    let minor = line("BTr", 13, 14);
    assert_eq!(pitches(&minor), [59, 54, 59, 62, 59, 62, 59, 62, 66, 62]);
    assert_eq!(line("HrD", 13, 14), minor);

    let major = line("BTr", 59, 60);
    assert_eq!(pitches(&major), [59, 54, 59, 63, 59, 63, 59, 63, 66, 63]);
    assert_eq!(line("PosA", 59, 60), major);
    let octave_down: Vec<_> = major.iter().map(|n| (n.0, n.1 - 12)).collect();
    assert_eq!(line("PosB", 59, 60), octave_down);

    assert_eq!(line("Fag", 6, 44), line("Vc", 6, 44));
    assert_eq!(line("Fag", 60, 73), line("Vc", 60, 73));
}

#[test]
fn the_magic_fire_music_has_wotans_last_words_and_the_slumber_motif() {
    let s = game_piece(MAGIC_FIRE, MAGIC_FIRE_FILE);
    let bar = |n: i64| Time::new(n - 1, 1).expect("a time");
    let line = |id: &str, from: i64, to: i64| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|n| {
            usize::from(n.channel) == channel && bar(from) <= n.onset && n.onset < bar(to + 1)
        });
        notes.map(|n| n.pitch.ratio().num()).collect()
    };
    let down = |line: &[i64], by: i64| -> Vec<i64> { line.iter().map(|p| p - by).collect() };

    // "Wer meines Speeres Spitze fuerchtet": horns and bass trumpet with him, then the brass alone.
    let words = [
        52, 57, 57, 60, 59, 57, 65, 57, 55, 53, 60, 60, 62, 60, 62, 64,
    ];
    assert_eq!(line("HrC", 47, 54), words);
    assert_eq!(line("BTr", 47, 54), words);
    let brass = line("PosA", 55, 62);
    assert_eq!(brass[..6], [47, 52, 52, 55, 54, 52]);
    assert_eq!(line("CPos", 55, 62), brass);
    assert_eq!(line("Tub", 55, 62), down(&brass, 12));

    // The slumber motif goes down through the orchestra.
    let slumber = [76, 85, 83, 80, 78];
    assert_eq!(line("Fl1", 45, 45), slumber);
    assert_eq!(line("VcA", 72, 72), down(&slumber, 12));
    assert_eq!(line("BrA", 73, 73), down(&slumber, 24));
    // Its fourth note is A here.
    assert_eq!(line("VcA", 75, 75), [40, 49, 47, 45, 42]);
}

#[test]
fn wotans_farewell_has_his_song_the_sleep_and_the_slumber_motif() {
    let s = game_piece(FAREWELL, FAREWELL_FILE);
    let bar = |n: i64| Time::new(n - 1, 1).expect("a time");
    let line = |id: &str, from: i64, to: i64| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|n| {
            usize::from(n.channel) == channel && bar(from) <= n.onset && n.onset < bar(to + 1)
        });
        notes.map(|n| n.pitch.ratio().num()).collect()
    };
    let down = |line: &[i64], by: i64| -> Vec<i64> { line.iter().map(|p| p - by).collect() };

    // "Der Augen leuchtendes Paar"; from "zum letzten Mal" the second violins have his line.
    assert_eq!(line("Wot", 26, 28), [55, 55, 55, 57, 52, 54, 55, 55]);
    assert_eq!(line("Wot", 43, 46), []);
    assert_eq!(line("Vl2", 43, 43), [59, 60, 61]);

    // The sleep: the tune comes down by half tones, the bass goes up.
    let sleep = [76, 75, 74, 73, 72, 71, 70, 69, 68];
    assert_eq!(line("Vl1b", 66, 70), sleep);
    assert_eq!(line("Vl1", 66, 68), sleep[..5]);
    let bass = [36, 39, 42, 43, 44, 47, 50, 51, 52];
    assert_eq!(line("Vcb", 66, 70), bass);

    // The slumber motif from desk to desk, its fourth note A in the violas and the cellos.
    let slumber = [64, 73, 71, 68, 66, 64];
    assert_eq!(line("Vl1", 71, 72), slumber);
    assert_eq!(line("Br", 72, 72), [52, 61, 59, 57, 54, 52]);
    assert_eq!(line("Vc", 72, 73), down(&line("Br", 72, 72), 12));

    // The low strings alone lead to the Magic Fire.
    let spear = line("Vc", 89, 91);
    assert_eq!(spear, [47, 49, 50, 49, 47, 53, 54, 56, 57, 56, 54, 61]);
    assert_eq!(line("Vcb", 89, 91), spear);
    assert_eq!(line("CB", 89, 91), down(&spear, 12));
}

#[test]
fn the_storm_has_its_bass_figure_and_donners_call_rising_through_the_brass() {
    let s = game_piece(STORM, STORM_FILE);
    let bar = |n: i64| Time::new(3 * (n - 1), 2).expect("a time");
    let line = |id: &str, from: i64, to: i64| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|n| {
            usize::from(n.channel) == channel && bar(from) <= n.onset && n.onset < bar(to + 1)
        });
        notes.map(|n| n.pitch.ratio().num()).collect()
    };
    let up = |line: &[i64], by: i64| -> Vec<i64> { line.iter().map(|p| p + by).collect() };

    // The figure under the tremolo: the first basses at the cellos' pitch, from 17 all an octave below.
    let figure = [38, 40, 41, 43, 45, 46, 45, 43, 41, 40];
    assert_eq!(line("Vc", 1, 1), figure);
    assert_eq!(line("CB1", 1, 16), line("Vc", 1, 16));
    assert_eq!(line("CB1", 17, 109), up(&line("Vc", 17, 109), -12));
    assert_eq!(line("CB2", 17, 113), up(&line("Vc", 17, 113), -12));
    assert_eq!(line("Vl2", 1, 60), [62; 60 * 18]);
    assert_eq!(line("Br", 1, 60), [50; 60 * 18]);

    // Donner's call, higher each time.
    let call = [53, 58, 53, 62, 53, 58];
    assert_eq!(line("BTb1", 62, 64), call);
    assert_eq!(line("TTb1", 66, 68), up(&call, 2));
    assert_eq!(line("Pos3", 70, 72), up(&call, 4));
    assert_eq!(line("BTr", 73, 74), up(&call, 5));
    assert_eq!(line("Pos1", 73, 74), up(&call, 5));

    // The one plucked chord has voices of its own: the bow does not play it.
    for (bowed, plucked, chord) in [
        ("Vl1", "Vl1p", vec![65, 74, 82]),
        ("Vl2", "Vl2p", vec![68, 77]),
        ("Br", "Brp", vec![65, 74]),
        ("Vc", "Vcp", vec![65]),
        ("CB1", "CBp", vec![53]),
    ] {
        assert_eq!(line(plucked, 1, 121), chord);
        assert_eq!(line(bowed, 86, 86), []);
    }

    // The storm dies away to the cellos and the timpani.
    assert_eq!(line("Vc", 116, 116), figure);
    assert_eq!(line("CB1", 110, 120), [28]);
    assert_eq!(line("CB2", 114, 120), []);
}

#[test]
fn nibelheims_eighteen_anvils_beat_in_three_sizes_and_alone_in_the_middle() {
    let s = game_piece(NIBELHEIM, NIBELHEIM_FILE);
    // 18 bars of 4/4, then 3/4: a bar's start in quarters.
    let bar = |n: i64| {
        if n <= 19 {
            4 * (n - 1)
        } else {
            72 + 3 * (n - 19)
        }
    };
    // The voice's strokes in a bar, in twelfths of a quarter from its start, and their pitches.
    let bar_of = |id: &str, n: i64| -> Vec<(i64, i64)> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let from = Time::new(bar(n), 4).expect("a time");
        let to = Time::new(bar(n + 1), 4).expect("a time");
        let notes = (s.notes.iter())
            .filter(|n| usize::from(n.channel) == channel && from <= n.onset && n.onset < to);
        notes
            .map(|n| {
                let at = n.onset.checked_sub(from).expect("inside the bar");
                assert_eq!(48 % at.den(), 0, "{id}: a stroke off the grid");
                (at.num() * 48 / at.den(), n.pitch.ratio().num())
            })
            .collect()
    };
    let strokes = |id: &str, n: i64| -> Vec<i64> {
        let pitch = match id {
            "A1" | "A2" | "A3" => 77,
            "A4" | "A5" | "A6" => 65,
            _ => 53,
        };
        let notes = bar_of(id, n);
        assert!(
            notes.iter().all(|&(_, p)| p == pitch),
            "{id} {n}: {notes:?}"
        );
        notes.into_iter().map(|(at, _)| at).collect()
    };

    // One beat is a dotted triplet, the next an even one, and the larger sizes pass a stroke round.
    for n in [64, 70, 73, 75, 80, 87] {
        assert_eq!(strokes("A1", n), [0, 6, 8, 12], "bar {n}");
        assert_eq!(strokes("A2", n), [12, 16, 20, 24], "bar {n}");
        let landing: &[i64] = if n == 64 { &[] } else { &[0] };
        assert_eq!(
            strokes("A3", n),
            [landing, &[24, 30, 32]].concat(),
            "bar {n}"
        );
        for (large, great, at) in [("A4", "A7", 0), ("A5", "A8", 12), ("A6", "A9", 24)] {
            assert_eq!(strokes(large, n), [at + 6], "bar {n}");
            assert_eq!(strokes(great, n), [at], "bar {n}");
        }
    }
    // All together from 76 to 79.
    for n in 76..=79 {
        for id in ["A1", "A2", "A3"] {
            assert_eq!(
                strokes(id, n),
                [0, 6, 8, 12, 16, 20, 24, 30, 32],
                "{id} {n}"
            );
        }
        for id in ["A4", "A5", "A6"] {
            assert_eq!(strokes(id, n), [6, 18, 30], "{id} {n}");
        }
        for id in ["A7", "A8", "A9"] {
            assert_eq!(strokes(id, n), [0, 12, 24], "{id} {n}");
        }
    }
    // They beat alone from 73 to 79, and not before 64 nor after 91.
    for channel in &s.channels {
        let anvil = channel.id.starts_with('A');
        let silent = |n: &i64| {
            if anvil {
                *n < 64 || *n > 91
            } else {
                (73..=79).contains(n)
            }
        };
        for n in (1..=96).filter(silent) {
            assert_eq!(bar_of(&channel.id, n), [], "{} {n}", channel.id);
        }
    }
    // Wotan ends his word, and Donner, Froh, and Fricka bid him farewell.
    let farewell = |id: &str| {
        let end = Time::new(bar(6), 4).expect("a time");
        sung(&s, id, Time::new(0, 1).expect("a time"), end)
    };
    assert_eq!(farewell("Wotan"), [52]);
    assert_eq!(farewell("Donner"), [59, 59, 59, 59, 52]);
    assert_eq!(farewell("Froh"), [59, 64, 59, 64]);
    assert_eq!(farewell("Fricka"), [76, 76, 76, 76, 74, 72, 71, 69, 76]);
}

/// The pitches that a singer sings from `from` and before `to`: a breath is one note, with a flat ramp for
/// each that is written.
fn sung(s: &Score, id: &str, from: Time, to: Time) -> Vec<i64> {
    let channel = s.channels.iter().position(|c| c.id == id).expect(id);
    let steps = (s.note_ramps.iter()).filter(|r| r.param == NoteParam::Pitch && from <= r.from);
    let pitches = steps.filter(|r| r.from < to).filter_map(|r| {
        let mut notes = s.notes.iter();
        let note = notes.find(|n| n.id == r.note && usize::from(n.channel) == channel)?;
        Some(note.pitch.ratio().num() + r.start.ratio().num())
    });
    pitches.collect()
}

#[test]
fn donner_calls_the_brass_answers_the_hammer_falls_once_and_the_bridge_climbs() {
    let s = game_piece(BRIDGE, BRIDGE_FILE);
    // 41 bars of 4/4, then 3/4: a bar's start in quarters.
    let bar = |n: i64| Time::new(4 * (n - 1) - (n - 42).max(0), 4).expect("a time");
    let line = |id: &str, from: i64, to: i64| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|n| {
            usize::from(n.channel) == channel && bar(from) <= n.onset && n.onset < bar(to + 1)
        });
        notes.map(|n| n.pitch.ratio().num()).collect()
    };
    let up = |line: &[i64], by: i64| -> Vec<i64> { line.iter().map(|p| p + by).collect() };

    // "Heda! Heda! Hedo!": the voice, then the horns a step higher and a step higher again, the
    // voice once more, and the tubas.
    let call = [53, 58, 53, 62, 53, 58];
    assert_eq!(sung(&s, "Donner", bar(4), bar(7))[..6], call);
    for horns in ["Hr12", "Hr34"] {
        assert_eq!(line(horns, 10, 12), [55, 60, 55, 64, 55, 60], "{horns}");
        assert_eq!(line(horns, 14, 16), [57, 62, 57, 66, 57, 62], "{horns}");
    }
    assert_eq!(sung(&s, "Donner", bar(20), bar(23))[1..], call);
    assert_eq!(line("TT", 26, 28), [61, 66, 61, 70, 61, 66]);
    assert_eq!(line("BT", 26, 28), up(&line("TT", 26, 28), -12));
    assert_eq!(line("Tr", 29, 30), [61, 70, 67, 73, 64, 67]);
    assert_eq!(line("Po", 29, 30), up(&line("Tr", 29, 30), -12));

    // The hammer: one stroke, on the first beat of 35, after which the winds and strings flash up.
    let hammer = s.channels.iter().position(|c| c.id == "Ham");
    let strokes = (s.notes.iter()).filter(|n| Some(usize::from(n.channel)) == hammer);
    assert_eq!(strokes.map(|n| n.onset).collect::<Vec<_>>(), [bar(35)]);
    assert_eq!(line("V1h", 35, 35), [70, 74, 77, 82, 86, 89]);

    // The bridge: its theme a step of the chord higher every four bars, from horn to horn, the
    // cellos with each.
    for (horn, from, theme) in [
        ("Hr34", 42, [42, 46, 49, 54, 58, 61, 58]),
        ("Hr12", 46, [46, 49, 54, 58, 61, 66, 61]),
        ("Hr34", 50, [49, 54, 58, 61, 66, 70, 66]),
        ("Hr12", 54, [54, 58, 61, 66, 70, 73, 70]),
    ] {
        assert_eq!(line(horn, from, from + 1), theme, "{horn} {from}");
        assert_eq!(line("Vch", from, from + 1), theme, "cellos {from}");
    }
    // Under it nothing but G flat major, in all twelve hands of the harps.
    for harp in ["H1", "H2", "H3", "H4", "H5", "H6"] {
        let notes = line(harp, 42, 61);
        assert_eq!(notes.len(), 20 * 3 * 6 * 2, "{harp}");
        assert!(
            notes.iter().all(|p| [1, 6, 10].contains(&(p % 12))),
            "{harp}"
        );
    }
}

#[test]
fn valhalla_has_its_theme_the_sword_the_lament_and_the_close_in_unison() {
    let s = game_piece(VALHALLA, VALHALLA_FILE);
    // 46 bars of 3/4, 8 of 4/4, then 3/4: a bar's start in quarters.
    let bar = |n: i64| Time::new(3 * (n - 1) + (n - 47).clamp(0, 8), 4).expect("a time");
    let line = |id: &str, from: i64, to: i64| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|n| {
            usize::from(n.channel) == channel && bar(from) <= n.onset && n.onset < bar(to + 1)
        });
        notes.map(|n| n.pitch.ratio().num()).collect()
    };
    let up = |line: &[i64], by: i64| -> Vec<i64> { line.iter().map(|p| p + by).collect() };

    // The theme of the castle: the first tenor tuba, and the first horn as Fricka asks its name.
    let theme = [68, 65, 61, 58, 61, 61, 63, 65];
    assert_eq!(line("TT1", 1, 2), theme);
    assert_eq!(line("TT1", 3, 4), theme);
    // The sword, in C.
    assert_eq!(line("Tr2", 47, 48), [72, 60, 64, 67, 72, 76]);
    assert_eq!(line("Tr2", 52, 53), [72, 60, 64, 67, 72, 76]);
    // The Rhinemaidens' lament, three parts.
    for (maid, call) in [
        ("Woglinde", [77, 75]),
        ("Wellgunde", [71, 72]),
        ("Flosshilde", [67, 68]),
    ] {
        assert_eq!(sung(&s, maid, bar(95), bar(96)), call, "{maid}");
        assert_eq!(sung(&s, maid, bar(96), bar(97)), call, "{maid}");
    }

    // Loge's fire: the low strings climb by half steps, every flat and natural of it.
    assert_eq!(line("VcA", 82, 82), (39..=54).collect::<Vec<i64>>());

    // The close: one line, three octaves of it, over the roll and the repeated chords.
    let close = line("CP", 151, 154);
    assert_eq!(
        close,
        [37, 41, 44, 49, 53, 56, 53, 49, 44, 41, 42, 44, 41, 37, 39]
    );
    for (id, by) in [
        ("TT1", 12),
        ("TT2", 12),
        ("BTr", 12),
        ("BT", 0),
        ("VcA", 0),
        ("CB", -12),
    ] {
        assert_eq!(line(id, 151, 154), up(&close, by), "{id}");
    }
    // The last bar is D flat major and nothing else, and the end.
    for channel in &s.channels {
        for p in line(&channel.id, 165, 165) {
            assert!([1, 5, 8].contains(&(p % 12)), "{}: {p}", channel.id);
        }
    }
    assert_eq!(s.notes.iter().map(|n| n.onset).max(), Some(bar(165)));
}

#[test]
fn dawn_grows_from_one_tune_and_one_call_whatever_the_instrument_is_written_in() {
    let s = game_piece(DAWN, DAWN_FILE);
    let line = |id: &str, from: i64, to: i64| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let bar = |n: i64| Time::new(n - 1, 1).expect("a time");
        let notes = s.notes.iter().filter(|n| {
            usize::from(n.channel) == channel && bar(from) <= n.onset && n.onset < bar(to + 1)
        });
        notes.map(|n| n.pitch.ratio().num()).collect()
    };
    let up = |line: &[i64], by: i64| -> Vec<i64> { line.iter().map(|p| p + by).collect() };

    // The drum's roll under the sunrise, eight bars, is one held B flat.
    assert_eq!(line("PkR", 46, 53), [46]);
    // The tune with the turn: clarinet, bass clarinet, violins, cellos.
    let tune = [0, -1, 0, 2, 0, 9, 4];
    for (id, bar, from) in [
        ("Cl1", 30, 63),
        ("BCl", 32, 51),
        ("Vl1", 37, 68),
        ("Vc", 39, 56),
    ] {
        assert_eq!(line(id, bar, bar), up(&tune, from), "{id}");
    }
    // The hero's call: far horns in F sharp, in B flat, and the whole brass in E flat.
    let call = [0, 7, 4, 0];
    for (id, bar, from) in [
        ("Hr2", 12, 54),
        ("Hr1", 27, 58),
        ("Hr1", 54, 63),
        ("Hr3", 54, 63),
        ("Tr1", 54, 63),
    ] {
        assert_eq!(line(id, bar, bar + 1)[..4], up(&call, from), "{id} {bar}");
    }
    // The low horns are the low B flat's: with the bass trumpet, and under everybody at 27.
    assert_eq!(line("Hr7", 57, 57), line("BTr", 57, 57));
    assert_eq!(line("Hr8", 27, 27), [41]);
    // It stops on the chord of F with its seventh, and nothing else but the violins' G on the way on.
    for channel in &s.channels {
        for p in line(&channel.id, 60, 61).iter().rev().take(1) {
            assert!([0, 3, 5, 7, 9].contains(&(p % 12)), "{}: {p}", channel.id);
        }
    }
}

#[test]
fn the_rhine_journey_carries_one_horn_call_through_the_orchestra_into_the_dark() {
    let s = game_piece(JOURNEY, JOURNEY_FILE);
    // The meters: 4/4, 6/8 from 36, 3/4 from 54, 9/8 from 209, 3/4 from 234; the fermata of 38 adds none.
    let bar = |n: i64| -> Time {
        let spans = [(36, 8), (54, 6), (209, 6), (234, 9), (259, 6)];
        let (mut at, mut first) = (0, 1);
        for (end, each) in spans {
            at += (n.min(end) - first).max(0) * each;
            first = end;
        }
        Time::new(at, 8).expect("a time")
    };
    let line = |id: &str, from: i64, to: i64| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|n| {
            usize::from(n.channel) == channel && bar(from) <= n.onset && n.onset < bar(to + 1)
        });
        notes.map(|n| n.pitch.ratio().num()).collect()
    };
    let up = |line: &[i64], by: i64| -> Vec<i64> { line.iter().map(|p| p + by).collect() };

    // The hero's horn from below, and who takes it up: horn, oboe, the low horns with cellos and basses.
    let call = [0, 7, 4, 0, 2, 4, 5];
    for (id, bar, from) in [
        ("HrT", 36, 65),
        ("HrT", 39, 65),
        ("HrT", 49, 65),
        ("Hr1", 83, 65),
        ("Ob1", 93, 72),
        ("Pzl", 103, 53),
        ("Hr7", 113, 48),
        ("Vc", 113, 48),
    ] {
        assert_eq!(line(id, bar, bar + 3)[..7], up(&call, from), "{id} {bar}");
    }
    // The Gibichungs' call in the dark, each lower or stranger: horn, low horn, bass trumpet in minor.
    let gibichungs = |third: i64| [0, 0, 5, 0, 0, 5, 5 + third, 12];
    for (id, bar, from, third) in [
        ("Hr2", 239, 53, 4),
        ("Hr4", 242, 41, 4),
        ("BTr", 246, 47, 3),
    ] {
        assert_eq!(line(id, bar, bar + 2), up(&gibichungs(third), from), "{id}");
    }
    // The strings have gone, and the brass closes on F sharp.
    for id in ["Vl1", "Vl2", "Br", "Vc", "CB"] {
        assert_eq!(line(id, 241, 258), Vec::<i64>::new(), "{id}");
    }
    for channel in &s.channels {
        for p in line(&channel.id, 258, 258) {
            assert!([1, 6, 10].contains(&(p % 12)), "{}: {p}", channel.id);
        }
    }
}

#[test]
fn hagens_call_has_three_keys_of_horns_and_the_theme_that_closes_the_loop() {
    let s = game_piece(HAGEN, HAGEN_FILE);
    // Quarters before a bar: 3/4 but for 14, 15, 22, 23, 26 and 27 in 4/4, and 2/4 from 54 to 120.
    let bar = |n: i64| {
        let longer = [14, 15, 22, 23, 26, 27].iter().filter(|b| **b < n).count();
        let shorter = (n - 54).clamp(0, 67);
        let long = i64::try_from(longer).expect("a few");
        Time::new(3 * (n - 1) + long - shorter, 4).expect("a time")
    };
    let line = |id: &str, from: i64, to: i64| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|n| {
            usize::from(n.channel) == channel && bar(from) <= n.onset && n.onset < bar(to + 1)
        });
        notes.map(|n| n.pitch.ratio().num()).collect()
    };

    // Each steer horn has one note, a half tone from the next: C, D flat, D.
    for (id, pitch, calls) in [("StH", 60, 5), ("StL", 61, 2), ("StR", 62, 2)] {
        assert_eq!(line(id, 1, 122), vec![pitch; calls], "{id}");
    }
    // "Hoiho! Hoihohoho!", and the same again.
    let hoiho = [61, 60, 61, 60, 60, 60];
    assert_eq!(line("Hag", 10, 13), hoiho);
    assert_eq!(line("Hag", 44, 47), hoiho);

    // The low strings lead from the horns' theme back to the call: 122, then the C of 4.
    let down = [54, 52, 50, 48, 47, 45, 43];
    for (id, by) in [("Vc", 0), ("CB", 12)] {
        let run: Vec<i64> = line(id, 122, 122).iter().map(|p| p + by).collect();
        assert_eq!(run, down, "{id}");
    }
    let theme = [67, 60, 62, 64, 67, 67];
    for id in ["Hr1", "Hr3"] {
        assert_eq!(line(id, 24, 25), theme, "{id}");
        assert_eq!(line(id, 121, 122), theme, "{id}");
    }
    // The strings' running, in unison over four octaves.
    let run = line("Vl1", 73, 88);
    assert!(run.len() > 100);
    assert_eq!(line("Vl2", 73, 88), run);
}

#[test]
fn the_forest_murmurs_under_one_tune_and_the_birds_answer_each_other() {
    let s = game_piece(FOREST, FOREST_FILE);
    // Sixteenths before a bar: the metre changes at 29, 40 and 68.
    let bar = |n: i64| {
        let before = match n {
            ..29 => 12 * (n - 1),
            29..40 => 12 * 28 + 16 * (n - 29),
            40..68 => 12 * 28 + 16 * 11 + 12 * (n - 40),
            _ => 12 * 56 + 16 * 11 + 18 * (n - 68),
        };
        Time::new(before, 16).expect("a time")
    };
    let line = |id: &str, from: i64, to: i64| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|n| {
            usize::from(n.channel) == channel && bar(from) <= n.onset && n.onset < bar(to + 1)
        });
        notes.map(|n| n.pitch.ratio().num()).collect()
    };

    // It begins with the violas' and cellos' murmur on E, and ends on A over the same low E.
    assert_eq!(line("Brb", 1, 1), [52, 54].repeat(6));
    assert_eq!(line("Vcb", 1, 1), [44, 47].repeat(6));
    assert_eq!(line("V1m", 97, 97), [76, 78].repeat(9));
    assert_eq!(line("Vca", 97, 97), [61, 57].repeat(9));
    assert_eq!(line("Vcd", 94, 97), [40]);

    // The first violas and the first cellos have one tune.
    let tune = line("Bra", 11, 23);
    assert_eq!(tune[..8], [54, 53, 54, 63, 59, 55, 55, 56]);
    assert_eq!(line("Vca", 11, 23), tune);

    // The birds: the oboe calls twice, and the clarinet answers a fifth lower.
    let call = [83, 80, 78, 76, 73, 76, 80, 76, 80, 83];
    assert_eq!(line("Ob", 86, 86), call);
    assert_eq!(
        line("Ob", 88, 88),
        [83, 80, 78, 76, 73, 76, 80, 83, 83, 83, 83]
    );
    let answer: Vec<i64> = call[1..].iter().map(|p| p - 7).collect();
    assert_eq!(line("Cl", 90, 90)[1..], answer);
    assert_eq!(line("Fl", 71, 72), line("Fl", 73, 74));
}

#[test]
fn the_rhinemaidens_waves_pass_between_the_violins_over_the_vorspiels_e_flat() {
    let s = game_piece(MAIDENS, MAIDENS_FILE);
    let line = |id: &str, bar: i64| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let at = |bar: i64| Time::new(3 * (bar - 1), 4).expect("a time");
        let notes = s.notes.iter().filter(|n| {
            usize::from(n.channel) == channel && at(bar) <= n.onset && n.onset < at(bar + 1)
        });
        notes.map(|n| n.pitch.ratio().num()).collect()
    };

    // The first violins' wave on A-flat, then the seconds' half a bar later; the horns' E-flat holds.
    assert_eq!(line("Vl1", 1), [68, 63, 60, 63, 68, 72, 75]);
    assert_eq!(line("Vl2", 1), [63, 60, 56, 60, 63, 68]);
    assert_eq!([line("Hr1", 1), line("Hr2", 1)], [[51], [39]]);
    assert!(line("Hr1", 9).is_empty());

    // Flosshilde's dive at 30: B-flat, plucked under the woodwinds, the bassoons leaning on it.
    assert_eq!([line("Vcp", 30), line("CBp", 30)], [[46], [34]]);
    assert_eq!(line("Fag3", 30), [33, 34]);
    assert_eq!(line("Ob1", 30), [70, 72, 74, 75]);
    assert_eq!(line("Fl1", 31), [77, 82, 86]);

    // Alberich's G minor: the basses' plucked octaves and the violas' limp.
    assert_eq!(line("CBp", 47), [43, 31, 43, 31]);
    assert_eq!(line("Br", 46), [49, 50, 51]);
}

#[test]
fn alberich_is_mocked_climbs_falls_and_shakes_his_fist() {
    let s = game_piece(ALBERICH, ALBERICH_FILE);
    // The meters: 6/8, 2/4 from 47, 6/8 from 65, 9/8 at 214, 6/8 from 215, 9/8 from 317.
    let bar = |n: i64| -> Time {
        let spans = [(47, 6), (65, 4), (214, 6), (215, 9), (317, 6), (330, 9)];
        let (mut at, mut first) = (0, 1);
        for (end, each) in spans {
            at += (n.min(end) - first).max(0) * each;
            first = end;
        }
        Time::new(at, 8).expect("a time")
    };
    let line = |id: &str, n: i64| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel && bar(n) <= note.onset && note.onset < bar(n + 1)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    let up = |line: &[i64], by: i64| -> Vec<i64> { line.iter().map(|p| p + by).collect() };

    // The maidens' mocking tune, in A-flat, and in E-flat over the small flute and the English horn.
    let tune = [5, 3, 0, -2];
    assert_eq!(line("Fl1", 237), up(&tune, 84));
    for (id, from) in [("Fl1", 79), ("Pic", 91), ("EH", 67)] {
        assert_eq!(line(id, 307), up(&tune, from), "{id}");
    }
    // His limping climb, from the cellos and violas to the second violins, higher at each start.
    let climb = [0, 3, 6, 9, 8, 11];
    for (id, n, from) in [("Vc", 311, 42), ("Br", 311, 51), ("Vl2", 313, 55)] {
        assert_eq!(line(id, n), up(&climb, from), "{id}");
    }
    // The fist: the flute's highest A over F sharp in the depth.
    assert_eq!(line("Fl1", 318), [93; 5]);
    assert_eq!([line("Fag3", 318), line("CB2", 318)], [[42], [30]]);
    // Speechless: the bass trumpet's G over the drum's, before the gold is seen.
    assert_eq!([line("BTr", 322), line("BTr", 328)], [[55, 55], [55, 55]]);
    assert!(line("Pk", 329).iter().all(|&p| p == 43));
}

#[test]
fn the_gold_wakes_shines_and_is_stolen() {
    let s = game_piece(GOLD, GOLD_FILE);
    // The meters: 9/8, 4/4 from 104, 9/8 from 111, 4/4 at 158, 6/8 from 159, 9/8 from 177, 4/4 at
    // 189, 9/8 from 190.
    let bar = |n: i64| -> Time {
        let spans = [
            (104, 9),
            (111, 8),
            (158, 9),
            (159, 8),
            (177, 6),
            (189, 9),
            (190, 8),
            (201, 9),
        ];
        let (mut at, mut first) = (0, 1);
        for (end, each) in spans {
            at += (n.min(end) - first).max(0) * each;
            first = end;
        }
        Time::new(at, 8).expect("a time")
    };
    assert_eq!(s.length, bar(201));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The gold's fanfare: from the horn's depth, on the trumpet, and in minor before the theft.
    assert_eq!(line("Hr2", 2..5), [50, 50, 55, 50, 50, 55, 59, 62]);
    assert_eq!(line("Tr1", 20..26), [67, 67, 72, 67, 67, 72, 76, 79]);
    assert_eq!(line("Tr1", 180..182), [72, 67, 67, 72, 75, 79]);
    // Love forsworn, first told softly by the tubas, under Woglinde.
    assert_eq!(line("TTb1", 105..109), [63, 60, 63, 61]);
    // Under his plan the drum rolls on G: held notes, not strokes.
    assert!(line("PkR", 150..158).len() <= 8);
    // The flood falls: the cellos' last run ends on the A flat it began above.
    assert_eq!(line("Vc", 200..201).first(), Some(&60));
    assert_eq!(line("Vc", 200..201).last(), Some(&44));
}

#[test]
fn the_flood_turns_to_mist_and_the_horns_reach_valhalla() {
    let s = game_piece(CHANGE, CHANGE_FILE);
    // The meters: 9/8, 12/8 from 31.
    let bar = |n: i64| Time::new(9 * (n - 1) + 3 * (n - 31).max(0), 8).expect("a time");
    assert_eq!(s.length, bar(56));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The cellos shake in four parts under the laughter, then run up from the drum's G.
    assert_eq!(line("Vc4a", 1..3), [45, 42].repeat(18));
    assert_eq!(line("Vc", 3..4)[..5], [43, 48, 51, 50, 48]);
    assert!(line("PkR", 3..10).iter().all(|&pitch| pitch == 43));
    // The bassoons have the ring's falling thirds; the horns, in E flat, Valhalla's.
    assert_eq!(line("Fag1", 40..42), [64, 60, 57, 54, 57, 59, 60]);
    assert_eq!(line("Hr1", 48..50), [65, 61, 58, 55, 58, 60, 61]);
}

#[test]
fn the_castle_stands_in_the_morning_and_the_spear_holds_its_treaties() {
    let s = game_piece(MORNING, MORNING_FILE);
    // The meters: 3/4, but 4/4 in 21, 31, 32, 58-119, and from 130.
    let fours = |n: &i64| matches!(n, 21 | 31 | 32 | 58..=119 | 130..);
    let bar =
        |n: i64| Time::new(3 * (n - 1) + (1..n).filter(fours).count() as i64, 4).expect("a time");
    assert_eq!(s.length, bar(154));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // Valhalla in the first tuba, and again as Wotan wakes.
    let valhalla = [68, 65, 61, 58, 61, 61, 63, 65];
    assert_eq!(line("TTb1", 1..3), valhalla);
    assert_eq!(line("TTb1", 36..38), valhalla);
    // "Vollendet das ewige Werk!" goes down the castle's chord and up again; Fricka asks for a woman's worth.
    let work = [61, 56, 53, 49, 44, 49, 53, 56];
    assert_eq!(sung(&s, "Wotan", bar(38), bar(41)), work);
    let worth = [74, 69, 69, 77, 76, 74];
    assert_eq!(sung(&s, "Fricka", bar(133), bar(135)), worth);
    // The treaties go down the scale in the cellos, and an octave lower in the basses.
    let treaties = [58, 57, 55, 53, 52, 50, 48, 46, 45, 43, 41, 40];
    assert_eq!(line("Vc1", 135..139), treaties);
    assert_eq!(line("CB1", 135..139), treaties.map(|pitch| pitch - 12));
    // The drum is tuned to B for Freia's flight.
    assert_eq!(line("PkR", 146..151), [47; 6]);
}

#[test]
fn the_giants_stamp_in_and_the_spear_parts_them() {
    let s = game_piece(GIANTS, GIANTS_FILE);
    let bar = |n: i64| Time::new(n - 1, 1).expect("a time");
    assert_eq!(s.length, bar(263));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The giants' steps, C and G, in the brass and an octave lower in the contrabass trombone; the drum stamps with them.
    let steps = [43, 48, 43, 48, 43, 48, 43];
    assert_eq!(line("Pos3", 63..65), steps);
    assert_eq!(line("CBP", 63..65), steps.map(|pitch| pitch - 12));
    assert_eq!(line("Pk", 64..65), [48, 48, 48, 43, 48, 48, 48, 43]);
    // The golden apples in the first horn, over the drum.
    assert_eq!(line("Hr1", 190..191), [66, 64, 62, 57]);
    // Wotan's spear: the treaties go down the scale in the trombones, the contrabass trombone an octave under the first.
    let spear = [
        67, 65, 64, 62, 60, 59, 57, 55, 53, 52, 50, 48, 47, 45, 43, 41, 40,
    ];
    assert_eq!(line("Pos1", 242..247), spear);
    assert_eq!(line("CBP", 242..247), spear.map(|pitch| pitch - 12));
    // Freia cries for help, Fafner wants the golden apples, and Wotan holds his spear out: "Halt, du Wilder!"
    assert_eq!(sung(&s, "Freia", bar(4), bar(5)), [76, 76, 76, 69]);
    let apples = [54, 52, 50, 45, 42, 45, 50];
    assert_eq!(sung(&s, "Fafner", bar(190), bar(192))[..7], apples);
    assert_eq!(sung(&s, "Wotan", bar(243), bar(245)), [64, 60, 60, 55]);
}

#[test]
fn loge_comes_up_like_a_flame_and_tells_of_the_gold() {
    let s = game_piece(LOGE, LOGE_FILE);
    // The meters, in eighths: 2/4, 3/4 from 38, 2/4 from 54, C from 80, 2/4 from 91, C from 131, 3/4 from 155 with 9/8
    // among it from 198.
    let eighths = |n: i64| match n {
        38..=53 | 155..=197 | 207..=208 | 213..=216 | 226..=230 | 236.. => 6,
        198..=235 => 9,
        80..=90 | 131..=154 => 8,
        _ => 4,
    };
    let bar = |n: i64| Time::new((1..n).map(eighths).sum(), 8).expect("a time");
    assert_eq!(s.length, bar(243));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The treaties go down the scale in the cellos, and an octave lower in the basses, as Wotan calls on them.
    let treaties = [46, 45, 43, 41, 40, 38, 36, 35, 33, 32];
    assert_eq!(line("CB1", 80..83)[1..], treaties);
    assert_eq!(line("Vc1", 80..83)[1..], treaties.map(|pitch| pitch + 12));
    // The Rhine's gold: its call in the bass trumpet, then in the trumpet.
    assert_eq!(line("BTr", 224..227), [55, 55, 60, 55, 55, 60, 64, 67]);
    assert_eq!(line("Tr1", 228..231), [69, 69, 72, 67, 67, 72, 76, 79]);
    // Loge sings of the Rhine's bright children, and of what is to be theirs for ever.
    let children = [59, 59, 59, 59, 57, 55, 57, 55, 60, 55, 55, 55, 59];
    assert_eq!(sung(&s, "Loge", bar(199), bar(203)), children);
    let ever = [65, 64, 62, 60, 55, 60, 62, 64, 62, 60];
    assert_eq!(sung(&s, "Loge", bar(228), bar(232)), ever);
}

#[test]
fn the_giants_offer_to_take_the_gold_and_carry_freia_off() {
    let s = game_piece(OFFER, OFFER_FILE);
    // The meters, in eighths: 3/4, with 9/8 at 22, 75, 129, and 159; C at 80 and from 162.
    let eighths = |n: i64| match n {
        22..=43 | 75..=79 | 129..=141 | 159..=161 => 9,
        80..=83 | 162.. => 8,
        _ => 6,
    };
    let bar = |n: i64| Time::new((1..n).map(eighths).sum(), 8).expect("a time");
    assert_eq!(s.length, bar(244));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The Rhine's gold: its call in the trumpet in D, as Loge pleads for the Rhine's daughters, then low in the bass
    // trumpet, as the giants see its worth.
    assert_eq!(line("Tr1", 126..129), [69, 69, 74, 69, 69, 74, 78, 81]);
    assert_eq!(line("BTr", 155..158), [50, 50, 55, 50, 50, 55, 58, 62]);
    // The giants step up to Wotan: their tread in the bassoons, an octave apart.
    let tread = [58, 53, 58, 53, 58];
    assert_eq!(line("Fag1", 162..165), tread);
    assert_eq!(line("Fag3", 162..165), tread.map(|pitch| pitch - 12));
    // Fafner names the price; Freia cries out as they take her.
    let price = [60, 57, 53, 52, 50, 57, 52];
    assert_eq!(sung(&s, "Fafner", bar(166), bar(168)), price);
    let cries = [77, 74, 78, 75, 81];
    assert_eq!(sung(&s, "Freia", bar(195), bar(198)), cries);
}

#[test]
fn the_gods_grow_old_without_the_golden_apples() {
    let s = game_piece(APPLES, APPLES_FILE);
    let bar = |n: i64| Time::new((n - 1) * 8, 8).expect("a time");
    assert_eq!(s.length, bar(131));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The apples' tune in the second horn, as Loge sees what the gods lack.
    let apples = [59, 57, 55, 50, 47, 50, 55, 57, 55, 57, 59, 62, 62];
    assert_eq!(line("Hr2", 49..51), apples);
    assert_eq!(line("Hr2", 51..53), apples);
    // And Loge takes it up: "gold'nen Aepfel".
    let golden = sung(&s, "Loge", bar(50), bar(51));
    assert_eq!(golden, [55, 59, 57, 55, 57, 59, 62, 62]);
    // The way down opens: the violas climb by half steps from their lowest C.
    assert_eq!(line("Br1", 119..120), (48..=63).collect::<Vec<_>>());
}

#[test]
fn the_tarnhelm_takes_alberich_out_of_sight_and_the_hammers_begin() {
    let s = game_piece(TARNHELM, TARNHELM_FILE);
    // 2/4, then 6/8 from 91 and 9/8 from 121: a bar's start in eighths.
    let bar = |n: i64| {
        let eighths = match n {
            ..=90 => 4 * (n - 1),
            91..=120 => 360 + 6 * (n - 91),
            _ => 540 + 9 * (n - 121),
        };
        Time::new(eighths, 8).expect("a time")
    };
    assert_eq!(s.length, bar(142));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The Tarnhelm: from G sharp minor to E minor in the four muted horns.
    for (horn, notes) in [
        ("Hr1", [63, 64]),
        ("Hr2", [56, 59]),
        ("Hr3", [59, 55]),
        ("Hr4", [56, 52]),
    ] {
        assert_eq!(line(horn, 37..39), notes, "{horn}");
        assert_eq!(line(horn, 60..62), notes, "{horn}");
    }
    // Alberich's spell on two notes, E and B: "Nacht und Nebel, Niemand gleich!".
    let spell = sung(&s, "Alberich", bar(68), bar(72));
    assert_eq!(spell, [52, 52, 52, 47, 52, 52, 59]);
    // The Nibelungs' hammers, in the violins and then deep in the cellos.
    let hammers = [65, 65, 65, 65, 61, 63, 65, 65, 65];
    assert_eq!(line("Vl1", 124..125), hammers);
    assert_eq!(line("Vc1", 133..134), hammers.map(|pitch| pitch - 24));
}

#[test]
fn mime_tells_of_the_ring_and_of_the_tarnhelm() {
    let s = game_piece(MIME, MIME_FILE);
    // A bar's start in eighths: 4/4, 3/4 at 4, 4/4 at 7, 2/4 at 10, 4/4 at 12, 2/4 at 19, and 6/8 from 50.
    let bar = |n: i64| {
        let eighths = match n {
            ..=3 => 8 * (n - 1),
            4..=6 => 24 + 6 * (n - 4),
            7..=9 => 42 + 8 * (n - 7),
            10..=11 => 66 + 4 * (n - 10),
            12..=18 => 74 + 8 * (n - 12),
            19..=49 => 130 + 4 * (n - 19),
            _ => 254 + 6 * (n - 50),
        };
        Time::new(eighths, 8).expect("a time")
    };
    assert_eq!(s.length, bar(187));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The smiths' tune of old, in the horn.
    assert_eq!(line("Hr1", 51..52), [62, 58, 60, 62, 62, 62]);
    // And Mime of what they made then: "Sorglose Schmiede, schufen wir sonst wohl".
    let carefree = sung(&s, "Mime", bar(52), bar(56));
    assert_eq!(carefree, [62, 60, 60, 58, 57, 58, 58, 57, 55, 54]);
    // The Tarnhelm, half a step lower than when Alberich put it on: from G minor to E flat minor.
    for (horn, notes) in [
        ("Hr1", [62, 63]),
        ("Hr2", [55, 58]),
        ("Hr3", [58, 54]),
        ("Hr4", [55, 51]),
    ] {
        assert_eq!(line(horn, 102..104), notes, "{horn}");
    }
}

#[test]
fn alberich_scatters_the_nibelungs_with_the_ring() {
    let s = game_piece(HOARD, HOARD_FILE);
    // Six eighths a bar throughout, 6/8 or 3/4.
    let bar = |n: i64| Time::new(6 * (n - 1), 8).expect("a time");
    assert_eq!(s.length, bar(100));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The ring's lord is to be obeyed: the brass alone, over the low F the whole crowd scatters on.
    assert_eq!(line("Tr1", 73..76), [65, 67, 69]);
    assert_eq!(line("Pos1", 73..76), [53, 49, 51, 53, 49, 48]);
    assert_eq!(line("CBT", 73..76), [31, 28, 29]);
    // And Alberich with them: "Rasch gehorcht des Ringes Herrn!".
    let from = Time::new(6 * 71 + 3, 8).expect("a time");
    let obey = sung(&s, "Alberich", from, bar(76));
    assert_eq!(obey, [58, 58, 58, 58, 61, 58, 65]);
    // They cry out as they scatter, each up and down again, and are gone before bar 82.
    let cry = sung(&s, "Nb1", bar(76), bar(77));
    assert_eq!(cry, [66, 69, 71, 69, 67, 66, 64]);
    for nibelung in ["Nb1", "Nb2", "Nb3", "Nb4", "Nb5", "Nb6", "Nb7", "Nb8"] {
        assert!(!sung(&s, nibelung, bar(76), bar(82)).is_empty());
        assert_eq!(sung(&s, nibelung, bar(82), bar(100)), []);
    }
    // The tam-tam's roll is one note, from there on.
    assert_eq!(line("TT", 73..100).len(), 1);
}

#[test]
fn alberich_foretells_the_gods_their_renunciation() {
    let s = game_piece(BOAST, BOAST_FILE);
    // 34 bars of 4/4, 134 of 3/4, 9 of 4/4, and 22 of 3/4.
    let bar = |n: i64| {
        let of_four = (n - 1).min(34) + (n - 169).clamp(0, 9);
        Time::new(6 * (n - 1) + 2 * of_four, 8).expect("a time")
    };
    assert_eq!(s.length, bar(200));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // Who forswore love: the tubas' quiet song over the held G, and again, a third higher, for all that lives.
    assert_eq!(line("TTb1", 129..134), [63, 62, 60, 55, 56]);
    assert_eq!(line("CBT", 129..134), [31, 29]);
    assert_eq!(line("TTb1", 137..142), [63, 62, 60, 58, 56, 55]);
    // And Alberich over the first: "Wie ich der Liebe abgesagt".
    let forswore = sung(&s, "Alberich", bar(127), bar(134));
    assert_eq!(forswore, [54, 54, 60, 60, 60, 55, 55, 55, 55, 56]);
    // The host that rises from the night: the basses' creeping steps.
    assert_eq!(
        line("CB1", 183..187),
        [34, 36, 37, 33, 34, 36, 37, 39, 35, 36]
    );
}

#[test]
fn alberich_is_a_serpent_and_then_a_toad() {
    let s = game_piece(SERPENT, SERPENT_FILE);
    // 145 bars of 3/4, 15 of 4/4, and 66 of 3/4.
    let bar = |n: i64| {
        let of_four = (n - 146).clamp(0, 15);
        Time::new(6 * (n - 1) + 2 * of_four, 8).expect("a time")
    };
    assert_eq!(s.length, bar(227));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The Tarnhelm's horns, for the serpent and again for the toad.
    assert_eq!(line("Hr1", 142..144), [67, 66, 67, 66]);
    assert_eq!(line("Hr1", 202..204), line("Hr1", 142..144));
    // The serpent: the tubas creep up by half tones.
    assert_eq!(line("CBT", 146..148), [27, 28, 27, 30, 29, 30, 29, 32]);
    assert_eq!(line("BTb1", 146..147), [39, 40, 39, 42]);
    // The toad hops: the clarinet's pairs.
    assert_eq!(line("Cl1", 207..209), [64, 61, 61, 58]);
    // "Nun schnell hinauf: dort ist er unser!"
    let up = sung(&s, "Loge", bar(224), bar(227));
    assert_eq!(up, [57, 57, 57, 64, 57, 57, 57, 64, 57]);
}

#[test]
fn the_way_up_from_nibelheim_passes_the_anvils() {
    let s = game_piece(ASCENT, ASCENT_FILE);
    // 50 bars of 3/4, 38 of 4/4, 16 of 6/4, and 8 of 4/4.
    let bar = |n: i64| {
        let quarters = 3 * (n - 1).min(50)
            + 4 * (n - 51).clamp(0, 38)
            + 6 * (n - 89).clamp(0, 16)
            + 4 * (n - 105).max(0);
        Time::new(quarters, 4).expect("a time")
    };
    assert_eq!(s.length, bar(113));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The anvils stand as they stood on the way down, and die away one after another.
    assert_eq!(line("A1", 31..32), [77; 4]);
    assert_eq!(line("A4", 31..47), [65; 13]);
    assert_eq!(line("A9", 31..47), [53; 13]);
    // Below them the horns' song of the Nibelungs' need, falling a third at a time.
    assert_eq!(line("Hr1", 39..41), [65, 64, 58]);
    // The ring's chain of thirds in the tubas' key, and the way out.
    assert_eq!(line("Hr1", 83..84), [68, 67, 65, 60]);
    assert_eq!(line("Vl1", 111..113).len(), 9);
}

#[test]
fn the_cost_with_every_weight_one_is_the_peak_of_every_piece() {
    let files = shipped_files("music");
    let scores = files.keys().filter(|(_, path)| path.ends_with(".abc"));
    assert!(scores.clone().count() > 0);
    for key in scores {
        let performance = (key.0, key.1.replace(".abc", ".toml"));
        let s = game_piece(&files[key], &files[&performance]);
        for tail in [7_000, 105_000, 405_000] {
            let tails = vec![tail; s.channels.len()];
            let ones = vec![1; s.channels.len()];
            let peak = count(&s, &tails).expect("counted").piece.voices;
            assert_eq!(cost(&s, &tails, &ones), Ok(u64::from(peak)));
        }
    }
}

#[test]
fn alberich_pays_with_his_hoard() {
    let s = game_piece(RANSOM, RANSOM_FILE);
    // 60 bars of 4/4 and 71 of 3/4.
    let bar = |n: i64| Time::new(4 * (n - 1) - (n - 61).max(0), 4).expect("a time");
    assert_eq!(s.length, bar(132));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The hammers' rhythm of the Nibelungs, in the cellos and then the drum.
    assert_eq!(line("Vc1", 71..72), [41, 41, 41, 41, 37, 39, 41, 41, 41]);
    assert_eq!(line("Pk", 98..99), [46; 9]);
    // They climb up with the hoard: the tubas step by step.
    assert_eq!(line("TTb1", 86..88), [46, 48, 49]);
    assert_eq!(line("BTb1", 86..88), [34, 36, 37]);
    // The ring held out: all the woodwinds fall by half tones.
    assert_eq!(line("Fl1", 112..115), [79, 78, 77]);
    // "Auf den Fersen folg' ich euch nach!"
    let heels = sung(&s, "Alberich", bar(111), bar(113));
    assert_eq!(heels, [58, 58, 61, 58, 58, 60, 61, 52]);
}

#[test]
fn wotan_takes_the_ring() {
    let s = game_piece(RING, RING_FILE);
    // 129 bars of 4/4.
    let bar = |n: i64| Time::new(n - 1, 1).expect("a time");
    assert_eq!(s.length, bar(130));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The violins storm down on Alberich's "den Ring!".
    let storm = [
        84, 81, 76, 72, 69, 64, 62, 60, 88, 83, 80, 76, 71, 68, 65, 64,
    ];
    assert_eq!(line("Vl1", 95..96), storm);
    // The spear's scale, all the low strings: down to it, and up again to seize the ring.
    assert_eq!(line("Vc1", 97..98), [53, 52, 50, 48]);
    assert_eq!(line("CB1", 103..104), [41, 42, 44, 45, 47, 48, 50, 52]);
    // Alberich is undone: nothing is left but the low drum.
    assert_eq!(line("PkR", 106..107), [41]);
    // "Zertrümmert! Zerknickt!"
    let undone = sung(&s, "Alberich", bar(107), bar(110));
    assert_eq!(undone[..5], [58, 58, 54, 54, 51]);
}

#[test]
fn alberich_curses_the_ring() {
    let s = game_piece(CURSE, CURSE_FILE);
    // 91 bars, of four quarters or two halves.
    let bar = |n: i64| Time::new(n - 1, 1).expect("a time");
    assert_eq!(s.length, bar(92));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The Nibelungs' beat under him, and the cellos' run up to the ring's C sharp.
    assert_eq!(line("Cl1", 1..2), [55; 4]);
    assert_eq!(line("Vc1", 2..4), [43, 45, 47, 48, 49]);
    // He is alone: nothing plays.
    let silent = |n: i64| {
        s.notes
            .iter()
            .all(|x| x.onset < bar(n) || bar(n + 1) <= x.onset)
    };
    assert!([48, 49, 50, 62].into_iter().all(silent));
    // Gone into the cleft: the violins fall from the heights, and the basses' three steps under them.
    assert_eq!(line("Vl1", 73..74), [95, 90, 86, 83, 78, 74, 73, 71]);
    assert_eq!(line("CB1", 70..73), [32, 31, 30, 31, 32, 31]);
    // The first horn's soft line down, as Wotan looks at the ring.
    assert_eq!(line("Hr1", 89..92), [69, 62, 64, 65, 62, 59, 57]);
}

#[test]
fn freia_comes_back() {
    let s = game_piece(FREIA, FREIA_FILE);
    // 56 bars of four quarters.
    let bar = |n: i64| Time::new(n - 1, 1).expect("a time");
    assert_eq!(s.length, bar(57));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The first violins climb out of the mist, over the horn's held G.
    assert_eq!(line("Vl1", 1..5), [55, 60, 64, 67, 72, 72, 76, 81, 84, 88]);
    assert_eq!(line("Hr4", 1..2), [43]);
    // Freia's line on the third horn, down and up again.
    assert_eq!(
        line("Hr3", 16..18),
        [64, 62, 60, 55, 52, 55, 60, 62, 60, 62, 64, 67, 67]
    );
    // The cellos' run: the first with C, the second with C sharp at its end.
    assert_eq!(
        line("Vc1", 26..29),
        [
            49, 43, 45, 47, 48, 49, 43, 45, 47, 49, 50, 43, 45, 47, 48, 50
        ]
    );
    // The giants' step under Fasolt's "Halt!", in the cellos and an octave under them.
    assert_eq!(line("Vc1", 54..56), [56, 56, 56, 59, 53, 53, 53, 56]);
    assert_eq!(line("CB1", 54..56), [44, 44, 44, 47, 41, 41, 41, 44]);
}

#[test]
fn the_giants_measure_the_hoard() {
    let s = game_piece(MEASURE, MEASURE_FILE);
    // 192 bars of four quarters.
    let bar = |n: i64| Time::new(n - 1, 1).expect("a time");
    assert_eq!(s.length, bar(193));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The horns set the measure, and the drum beats it into the ground.
    assert_eq!(line("Hr1", 16..18), [51, 55, 58, 63, 62, 60, 58, 56, 55]);
    assert_eq!(line("Pk", 46..47), [51; 6]);
    // The heaping, in the tubas: the bass tubas an octave under the tenors.
    assert_eq!(line("TTb1", 61..62), [48, 51, 55, 60, 58]);
    assert_eq!(line("BTb1", 61..62), [36, 39, 43, 48, 46]);
    // The Tarnhelm, in the muted horns, in D.
    assert_eq!(line("Hr1", 112..113), [66, 64, 62, 57]);
    // Freia's eye through the gap, in the oboe.
    assert_eq!(
        line("Ob1", 132..134),
        [65, 66, 67, 68, 73, 77, 80, 82, 80, 73]
    );
    // The end: the basses climb two octaves and fall again.
    assert_eq!(
        line("CB1", 189..193),
        [29, 32, 36, 41, 44, 48, 53, 48, 44, 41, 36]
    );
}

#[test]
fn erda_warns_wotan() {
    let s = game_piece(ERDA, ERDA_FILE);
    // 73 bars of four quarters.
    let bar = |n: i64| Time::new(n - 1, 1).expect("a time");
    assert_eq!(s.length, bar(74));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // Erda's motif: the Rhine's, in C sharp minor, in the bassoons, and the tubas after it.
    assert_eq!(line("Fag1", 3..5), [49, 51, 52, 54, 56, 61, 64]);
    assert_eq!(line("TTb1", 3..5), [49, 51, 52, 54, 56, 61, 64]);
    // The gods' end: the same turned over, down through the violins to D.
    assert_eq!(
        line("Vl1", 47..50),
        [81, 80, 78, 76, 74, 69, 66, 64, 63, 66, 69]
    );
    // The tubas' chord of G sharp comes to rest on A.
    assert_eq!(line("TTb1", 55..57), [54, 52]);
    assert_eq!(line("BTb1", 55..57), [48, 49]);
    assert_eq!(line("CBT", 55..57), [32, 33]);
    // The seam into the giants' quarrel: two clarinets alone, on a held third.
    assert_eq!(line("Cl1", 73..74), [58, 63, 66]);
    assert_eq!(line("Cl2", 73..74), [54, 58, 63]);
}

#[test]
fn fafner_slays_fasolt() {
    let s = game_piece(FAFNER, FAFNER_FILE);
    // 143 bars of four quarters.
    let bar = |n: i64| Time::new(n - 1, 1).expect("a time");
    assert_eq!(s.length, bar(144));
    let line = |id: &str, bars: std::ops::Range<i64>| -> Vec<i64> {
        let channel = s.channels.iter().position(|c| c.id == id).expect(id);
        let notes = s.notes.iter().filter(|note| {
            usize::from(note.channel) == channel
                && bar(bars.start) <= note.onset
                && note.onset < bar(bars.end)
        });
        notes.map(|note| note.pitch.ratio().num()).collect()
    };
    // The third bassoon's F, on a staff to which the plate gives a treble clef.
    assert_eq!(line("Fag3", 13..15), [41]);
    // The curse, in the three trombones over Fasolt's body.
    for pos in ["Pos1", "Pos2", "Pos3"] {
        assert_eq!(line(pos, 89..93), [54, 57, 60, 60, 64, 52, 48, 55]);
    }
    // Erda's motif in the violins, as Wotan thinks of her.
    assert_eq!(
        line("Vl1", 117..120),
        [60, 64, 65, 69, 70, 73, 74, 76, 77, 81, 82, 86]
    );
    // The seam into the bridge: the tubas' chord over the contrabass tuba's held F.
    let tubas = ["TTb1", "TTb2", "BTb1", "BTb2"].map(|id| line(id, 143..144));
    assert_eq!(tubas, [[52], [49], [46], [43]]);
    assert_eq!(line("CBT", 138..144), [41]);
}
