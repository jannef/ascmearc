//! The crate's own defaults and a performance built in code: a score from ABC with no file,
//! and the standard's numbers held against the game's `defaults.toml`.

use super::file::{Defaults, Performance, Spanned, VoiceEntry};
use super::settings::Settings;
use super::{Sources, compile_piece};
use crate::diagnostic::Origin;
use crate::expand::Limits;
use crate::fixed::Fixed;
use crate::time::Time;

const SCALE: &str = "X:1\nT:Scale\nM:4/4\nL:1/8\nQ:1/4=120\nK:C\nCDEF GABc|\n";

fn t(n: i64, d: i64) -> Time {
    Time::new(n, d).expect("a time")
}

/// ABC text to a `Score` and to `.mid` bytes with what the crate ships and nothing else: no
/// toml, no file, no text but the score's.
#[test]
fn a_score_and_its_midi_with_no_file() {
    let perf = Performance::default().voice("1", "piano");
    let compiled = compile_piece(
        &Sources::code(SCALE),
        &perf,
        &Defaults::standard(),
        &Limits::DEFAULT,
    )
    .unwrap_or_else(|e| panic!("{}", e.first()));
    let score = &compiled.score;
    assert_eq!(score.channels.len(), 1);
    assert_eq!(score.channels[0].patch, "piano");
    let pitches: Vec<i32> = score.notes.iter().map(|n| n.pitch.0 >> 16).collect();
    assert_eq!(pitches, [60, 62, 64, 65, 67, 69, 71, 72]);
    for (k, n) in score.notes.iter().enumerate() {
        let k = i64::try_from(k).expect("eight notes");
        assert_eq!(n.onset, t(k, 8));
        // An eighth at the standard's gate, 23/25.
        assert_eq!(n.length, t(23, 200));
        // `mf`, the standard's start: 40 log10(90 / 127) is -5.98 dB.
        assert_eq!(n.gain, Fixed::int(-6).expect("fits"));
    }
    let mid = crate::midi::smf(score, &compiled.report.bars).expect("a .mid");
    assert!(mid.starts_with(b"MThd"));
}

/// The standard defaults give every field: an empty performance merges over them.
#[test]
fn the_standard_defaults_give_every_field() {
    Settings::merge(&Performance::default(), &Defaults::standard())
        .expect("the standard defaults are complete and in range");
}

/// A performance built in code restates a field over the standard, as a file does.
#[test]
fn a_performance_in_code_restates_a_field() {
    let mut perf = Performance::default();
    perf.voice.push(Spanned::new(
        0..0,
        VoiceEntry {
            gate: Some(Spanned::new(0..0, super::file::Exact(Time::WHOLE))),
            ..VoiceEntry::new("1", "organ")
        },
    ));
    let score = compile_piece(
        &Sources::code(SCALE),
        &perf,
        &Defaults::standard(),
        &Limits::DEFAULT,
    )
    .unwrap_or_else(|e| panic!("{}", e.first()))
    .score;
    assert!(score.notes.iter().all(|n| n.length == t(1, 8)));
}

/// A voice the performance in code does not name is refused at the score's line, as with a
/// file; a voice it names that the score has not, at line 1 of its (empty) text.
#[test]
fn a_performance_in_code_is_checked_against_the_score() {
    let two = "X:1\nM:4/4\nL:1/4\nK:C\nV:a\nCDEF|\nV:b\nCDEF|\n";
    let defaults = Defaults::standard();
    let only_a = Performance::default().voice("a", "piano");
    let e = compile_piece(&Sources::code(two), &only_a, &defaults, &Limits::DEFAULT)
        .expect_err("voice b has no entry");
    let d = e.first();
    assert_eq!(d.origin, Origin::Score, "{e:?}");
    assert!(d.message.contains("voice \"b\""), "{}", d.message);
    let extra = only_a.voice("b", "piano").voice("c", "piano");
    let e = compile_piece(&Sources::code(two), &extra, &defaults, &Limits::DEFAULT)
        .expect_err("the score has no voice c");
    let p = e.first();
    assert_eq!(p.origin, Origin::Performance, "{e:?}");
    assert_eq!((p.line, p.column), (1, 1));
    assert!(p.message.contains("no voice \"c\""), "{}", p.message);
}

/// The fields the ABC standard defines (§4.14's dynamics and `mf` before any mark) agree with
/// the game's `defaults.toml`, which keeps its own copy and may tune the rest.
#[cfg(feature = "serde")]
#[test]
fn the_standard_dynamics_agree_with_the_games_defaults() {
    use super::settings::DYNAMICS;
    let text = include_str!("../../../../assets/music/defaults.toml");
    let game: Defaults = toml::from_str(text).expect("the game's defaults are toml");
    let game = Settings::merge(&Performance::default(), &game).expect("complete");
    let ours = Settings::merge(&Performance::default(), &Defaults::standard()).expect("complete");
    for (k, name) in DYNAMICS.iter().enumerate() {
        assert_eq!(ours.levels[k], game.levels[k], "[dynamics].{name}");
    }
    assert_eq!(ours.start, game.start, "[dynamics].start");
}
