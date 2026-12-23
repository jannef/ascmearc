//! The game's pieces and defaults through the music crates. The score and music crates' own tests
//! read fixtures of their own and nothing of `assets/`; what holds the shipped pieces
//! themselves is here, beside the loader's tests (`tests.rs`, which loads every piece the way
//! the game does: parse, expand, compile, pack, the voices' join, the budget).

use ascmearc_music::voices::{cost, count};
use ascmearc_score::abc::parse;
use ascmearc_score::expand::{Limits, expand};
use ascmearc_score::fixed::Fixed;
use ascmearc_score::perform::file::{Defaults, Performance};
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_score::report::Compiled;
use ascmearc_score::score::Score;
use ascmearc_score::time::Time;

const DEFAULTS: &str = include_str!("../../../../../assets/music/defaults.toml");
const VORSPIEL: &str = include_str!("../../../../../assets/music/rheingold_vorspiel.abc");
const VORSPIEL_FILE: &str = include_str!("../../../../../assets/music/rheingold_vorspiel.toml");
const DEATH: &str = include_str!("../../../../../assets/music/wagner_death.abc");
const DEATH_FILE: &str = include_str!("../../../../../assets/music/wagner_death.toml");
const HORN: &str = include_str!("../../../../../assets/music/siegfried_horn_call.abc");
const HORN_FILE: &str = include_str!("../../../../../assets/music/siegfried_horn_call.toml");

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

/// The fields the ABC standard defines (§4.14's dynamics and `mf` before any mark) are the
/// score crate's `Defaults::standard`'s in the game's `defaults.toml`, which keeps its own copy
/// and may tune the rest: a note before any mark and one under each mark sound alike with both.
#[test]
fn the_shipped_defaults_play_the_standards_dynamics() {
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
    assert_eq!(gains(&shipped), gains(&standard));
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
        assert_eq!(a.gain, db(-60));
        assert_eq!(b.gain, db(-100));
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

#[test]
fn the_cost_with_every_weight_one_is_the_peak_of_every_piece() {
    for (abc, file) in [
        (VORSPIEL, VORSPIEL_FILE),
        (DEATH, DEATH_FILE),
        (HORN, HORN_FILE),
    ] {
        let s = game_piece(abc, file);
        for tail in [7_000, 105_000, 405_000] {
            let tails = vec![tail; s.channels.len()];
            let ones = vec![1; s.channels.len()];
            let peak = count(&s, &tails).expect("counted").piece.voices;
            assert_eq!(cost(&s, &tails, &ones), Ok(u64::from(peak)));
        }
    }
}
