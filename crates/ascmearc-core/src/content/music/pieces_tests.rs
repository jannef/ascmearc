//! The game's pieces through the music crates (#2444): each expands, performs, and is counted
//! as its transcription and the design's tables state. The score and music crates' own tests
//! read fixtures of their own and nothing of `assets/`; what holds the shipped pieces
//! themselves is here, beside the loader's tests (`tests.rs`, which loads every piece the way
//! the game does: parse, expand, compile, pack, the voices' join, the budget).

use ascmearc_music::voices::{cost, count};
use ascmearc_score::abc::parse;
use ascmearc_score::dump;
use ascmearc_score::expand::{Limits, expand, parse_and_expand};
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
const TAVERN: &str = include_str!("../../../../../assets/music/tavern_set.abc");
const TAVERN_FILE: &str = include_str!("../../../../../assets/music/tavern_set.toml");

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

/// A stand-in performance: an entry for every voice of `abc`, then `tail`.
fn stand_in(abc: &str, tail: &str) -> String {
    let parsed = parse(abc).expect("the piece parses");
    let timeline = expand(abc, &parsed.file, None, &Limits::DEFAULT).expect("the piece expands");
    let mut perf = String::new();
    for v in &timeline.voices {
        perf.push_str(&format!("[[voice]]\nid = \"{}\"\n", v.id));
    }
    perf.push_str(tail);
    perf
}

/// dB in tenths, as fixed point: `db(-33)` is -3.3 dB.
fn db(tenths: i32) -> Fixed {
    Fixed::nearest(Time::new(i64::from(tenths), 10).expect("a time")).expect("fits")
}

/// The most notes sounding at once as played, each from its onset to its end, half-open, with
/// no tail and no guard: what the player hears with no tail.
fn written_peak(s: &Score) -> u32 {
    let mut events: Vec<(Time, i32)> = (s.notes.iter())
        .flat_map(|n| [(n.onset, 1), (n.end(), -1)])
        .collect();
    // At one time, the ends first.
    events.sort();
    let (mut held, mut most) = (0_i32, 0_i32);
    for (_, d) in events {
        held += d;
        most = most.max(held);
    }
    u32::try_from(most).expect("not below 0")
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
fn the_vorspiel_expands() {
    let t = parse_and_expand(VORSPIEL, None, &Limits::DEFAULT)
        .unwrap_or_else(|e| panic!("{}", e.first()));
    assert_eq!(t.voices.len(), 37);
    assert_eq!(t.voices[0].id, "Fl1");
    assert_eq!(t.voices[0].name, "Flute 1");
    // 136 bars of 6/8: 102 whole notes (design §7.2).
    assert_eq!(t.bars.len(), 136);
    assert!(
        t.bars
            .iter()
            .all(|b| b.meter == Some(Time::new(3, 4).expect("6/8")))
    );
    assert_eq!(t.length, Time::whole(102));
    // The second contrabasses' low E flat (`E,,,`, in E flat major: MIDI 27), tied through
    // eight bars: six whole notes.
    let cb2 = t.voices.iter().find(|v| v.id == "CB2").expect("CB2");
    let first = &cb2.items[0].notes[0];
    assert_eq!((first.pitch.0, first.length), (27, Time::whole(6)));
    assert!(t.ignored.is_empty(), "{:?}", t.ignored);
    assert_eq!(t.enharmonic_ties, 0);
    // The score's one tempo: 3/8 = 60.
    assert_eq!(t.tempo.len(), 1);
    assert_eq!(
        (t.tempo[0].beat, t.tempo[0].bpm),
        (Time::new(3, 8).expect("3/8"), 60)
    );
}

/// The Timeline's full dump of the *Vorspiel*: marks, graces, bars, tempo, and layers.
#[test]
fn the_vorspiel_timeline() {
    let t = parse_and_expand(VORSPIEL, None, &Limits::DEFAULT)
        .unwrap_or_else(|e| panic!("{}", e.first()));
    insta::assert_snapshot!("rheingold_vorspiel_timeline", dump::timeline(&t));
}

#[test]
fn the_vorspiel_performs() {
    // The transcription with a stand-in performance: an entry for every voice, the loop from
    // the start (M4b writes the real one). Its compile time is measured in the PR (design §17).
    let abc = VORSPIEL;
    let parsed = parse(abc).expect("the Vorspiel parses");
    let timeline = expand(abc, &parsed.file, None, &Limits::DEFAULT).expect("the Vorspiel expands");
    let mut perf = String::new();
    for v in &timeline.voices {
        perf.push_str(&format!("[[voice]]\nid = \"{}\"\n", v.id));
    }
    perf.push_str("[loop]\nfrom = \"1\"\nrest = 4\n");
    let s = piece(abc, &perf);
    assert_eq!(s.channels.len(), timeline.voices.len());
    assert_eq!(s.notes.len(), timeline.note_count());
    assert_eq!(s.length, Time::whole(102));
    assert!(s.notes.iter().all(|n| n.length.is_positive()));
    // Exact gates keep the grid small (design §7.3): 2^4 × 3 from the score's tuplets and
    // sixteenths, 25 from the default gate, 23/25. (A gate in 16.16 fixed point took it to
    // 3 × 2^20.)
    assert_eq!(s.tempo.grid(), 1200);
    // Only the notes held across a hairpin ramp (design §6.2); the rest take their onset's gain.
    assert_eq!(s.note_ramps.len(), 39);
}

#[test]
fn the_death_music_performs_with_its_performance() {
    // The death scene's score (#2392) with the performance that sits beside it (M4b): looped
    // from bar 16 after the held close.
    let abc = DEATH;
    let file = DEATH_FILE;
    let parsed = parse(abc).expect("the death music parses");
    let timeline =
        expand(abc, &parsed.file, None, &Limits::DEFAULT).expect("the death music expands");
    let s = game_piece(abc, file);
    assert_eq!(s.channels.len(), timeline.voices.len());
    // The timpani's rolls (`!trill!`, the only trills) are each one held note: the performance
    // sets the trill's step to a whole note, and a trill's last step is the main note.
    assert_eq!(s.notes.len(), timeline.note_count());
    // 15 bars of 4/4, 3 of 12/8 and 5 of 4/4: 20 + 3 × 3/2 whole notes.
    assert_eq!(s.length, Time::new(49, 2).expect("a time"));
    assert!(s.notes.iter().all(|n| n.length.is_positive()));
}

#[test]
fn the_tavern_set_plays_its_three_tunes_in_turn_and_loops_to_the_first() {
    // The tavern's set (#2457): the estampie with its two endings (bars 1-46 twice, then each
    // ending, and our bar of rest: 118 bars of 4/4), the saltarello's four partes each
    // repeated (82 bars of 6/8), and the rota's 48 bars of 3/2; then round to bar 1.
    let abc = TAVERN;
    let file = TAVERN_FILE;
    let parsed = parse(abc).expect("the set parses");
    let timeline = expand(abc, &parsed.file, None, &Limits::DEFAULT).expect("the set expands");
    let s = game_piece(abc, file);
    assert_eq!(s.channels.len(), 3);
    // The estampie's ornament signs (!pralltriller!) are three notes each.
    let ornaments: usize = abc
        .lines()
        .filter(|line| !line.starts_with('%'))
        .map(|line| line.matches("!pralltriller!").count())
        .sum();
    assert_eq!(ornaments, 10);
    assert!(s.notes.len() > timeline.note_count());
    let estampie = Time::whole(118);
    let saltarello = Time::new(82 * 3, 4).expect("a time");
    let rota = Time::new(48 * 3, 2).expect("a time");
    let at_salt = estampie.checked_add(saltarello).expect("a time");
    assert_eq!(s.length, at_salt.checked_add(rota).expect("a time"));
    // Each tune starts on its own tempo.
    // (A segment's start is the crate's own: its debug form names it, in the map's ticks.)
    let starts: Vec<String> = (s.tempo.segments().iter())
        .map(|seg| format!("{seg:?}"))
        .collect();
    assert_eq!(starts.len(), 3, "{starts:?}");
    for (seg, at) in starts.iter().zip([Time::ZERO, estampie, at_salt]) {
        let ticks = s.tempo.ticks(at).expect("on the grid");
        assert!(seg.contains(&format!("from: {ticks},")), "{seg} at {at}");
    }
    let turn = s.looped.as_ref().expect("the set loops");
    assert_eq!(turn.from, Time::ZERO);
    assert!(s.notes.iter().all(|n| n.length.is_positive()));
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

#[test]
fn the_cost_with_every_weight_one_is_the_peak_of_both_pieces() {
    for (abc, file) in [(VORSPIEL, VORSPIEL_FILE), (DEATH, DEATH_FILE)] {
        let s = game_piece(abc, file);
        for tail in [7_000, 105_000, 405_000] {
            let tails = vec![tail; s.channels.len()];
            let ones = vec![1; s.channels.len()];
            let peak = count(&s, &tails).expect("counted").piece.voices;
            assert_eq!(cost(&s, &tails, &ones), Ok(u64::from(peak)));
        }
    }
}

/// The *Vorspiel* with the stand-in performance of `perform/tests.rs` (every voice on one
/// patch, looped from bar 1 with 4 s of rest), counted with one tail for every voice: a decay
/// of 2 ms (the least a sound may have), 0.1 s (the sounds' default), 0.25, 0.5, 1, 2, and 4 s,
/// each with the 5 ms. The patches are M4b's; these are the peaks design §9.4's rule is applied
/// to until then, and its table.
#[test]
fn the_vorspiels_peak_by_tail() {
    let all = compiled(
        VORSPIEL,
        &stand_in(VORSPIEL, "[loop]\nfrom = \"1\"\nrest = 4\n"),
    );
    let s = &all.score;
    let tails = |us: u32| vec![us; s.channels.len()];
    let mut found = Vec::new();
    for tail in [
        7_000, 105_000, 255_000, 505_000, 1_005_000, 2_005_000, 4_005_000,
    ] {
        let v = count(s, &tails(tail)).expect("counted");
        let at = v.piece.at.expect("notes sound");
        let n = &s.notes[at.note as usize];
        let bar = all.position(n.onset);
        found.push((tail, v.piece.voices, bar, at.pass));
    }
    let expected = [
        (7_000, 56, "116:4", 0),
        (105_000, 62, "115:1", 0),
        (255_000, 76, "128:1", 0),
        (505_000, 96, "130:4", 0),
        (1_005_000, 129, "132:3+1/2", 0),
        (2_005_000, 198, "130:4", 0),
        (4_005_000, 329, "134:3+1/2", 0),
    ]
    .map(|(t, n, bar, pass)| (t, n, bar.to_string(), pass));
    assert_eq!(found, expected);
    // The written lines never sound more than 37 notes at once (the peak with no tail); what
    // passes it is a tail under the next note of a joined line. (That the player reaches the
    // count is the music crate's to test: `voices_tests.rs`, `voices_proptests.rs`.)
    assert_eq!(written_peak(s), 37);
}

/// The death music (#2392) with a stand-in performance (every voice on one patch, the defaults,
/// looped from bar 16 with 3 s of rest), counted as the *Vorspiel*'s above: its peak at the
/// sine's decay is what `limits.toml`'s `voices` was first set from (design §9.4).
#[test]
fn the_death_musics_peak_by_tail() {
    let all = compiled(DEATH, &stand_in(DEATH, "[loop]\nfrom = \"16\"\nrest = 3\n"));
    let s = &all.score;
    let tails = |us: u32| vec![us; s.channels.len()];
    let mut found = Vec::new();
    for tail in [7_000, 105_000, 255_000] {
        let v = count(s, &tails(tail)).expect("counted");
        let at = v.piece.at.expect("notes sound");
        let n = &s.notes[at.note as usize];
        let bar = all.position(n.onset);
        found.push((tail, v.piece.voices, bar, at.pass));
    }
    let expected = [
        (7_000, 57, "22:1+1/8", 0),
        (105_000, 89, "22:1", 0),
        (255_000, 91, "22:1", 0),
    ]
    .map(|(t, n, bar, pass)| (t, n, bar.to_string(), pass));
    assert_eq!(found, expected);
    // The closing chord alone is 55 written notes; the rest of the 89 is bar 21's last eighths
    // ringing under it.
    assert_eq!(written_peak(s), 55);
}
