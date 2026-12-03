//! The expander's own cases, each with its notes or its error written out by hand: what the
//! corpus's cases (which quote the standard) leave out, and the game's score.

use super::{Limits, parse_and_expand};
use crate::dump;
use crate::time::Time;

fn t(num: i64, den: i64) -> Time {
    Time::new(num, den).expect("a time")
}

/// The notes of a one-tune file, in the corpus's `.expect` notation, or its first error.
fn notes(body: &str) -> String {
    notes_within(body, &Limits::DEFAULT)
}

fn notes_within(body: &str, limits: &Limits) -> String {
    let text = format!("%abc-2.1\nX:1\nT:t\n{body}");
    match parse_and_expand(&text, None, limits) {
        Ok(t) => dump::notes(&t),
        Err(e) => format!("error: {}\n", e.first()),
    }
}

/// The error a tune gives, which must be one.
fn error(body: &str) -> String {
    let out = notes(body);
    assert!(out.starts_with("error: "), "expanded: {out}");
    out
}

fn timeline(body: &str) -> super::Timeline {
    let text = format!("%abc-2.1\nX:1\nT:t\n{body}");
    parse_and_expand(&text, None, &Limits::DEFAULT).unwrap_or_else(|e| panic!("{}", e.first()))
}

#[test]
fn the_vorspiel_expands() {
    let text = include_str!("../../../../assets/music/rheingold_vorspiel.abc");
    let t =
        parse_and_expand(text, None, &Limits::DEFAULT).unwrap_or_else(|e| panic!("{}", e.first()));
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

#[test]
fn lengths_and_rests() {
    assert_eq!(
        notes("M:4/4\nL:1/8\nK:C\nC2 D/ E/ F3/2 G// A3// z x/ B|\n"),
        "voice 1\n0 1/4 C4\n1/4 1/16 D4\n5/16 1/16 E4\n3/8 3/16 F4\n9/16 1/32 G4\n\
         19/32 3/32 A4\n7/8 1/8 B4\n"
    );
}

#[test]
fn the_unit_length_defaults_from_the_meter() {
    // §3.1.7: under 3/4, a sixteenth; 3/4 and over, an eighth; M:C| an eighth.
    assert_eq!(notes("M:2/4\nK:C\nC8|\n"), "voice 1\n0 1/2 C4\n");
    assert_eq!(notes("M:3/4\nK:C\nC6|\n"), "voice 1\n0 3/4 C4\n");
    assert_eq!(notes("M:C|\nK:C\nC8|\n"), "voice 1\n0 1 C4\n");
}

#[test]
fn how_far_an_accidental_reaches() {
    // §11.3: pitch (the default) reaches every octave to the bar's end; octave its own
    // octave; not only its note. A bar line ends them all.
    let body =
        |p: &str| format!("M:4/4\nL:1/4\nK:C\n%%propagate-accidentals {p}\n^c c c' C|c c c c|\n");
    let pitch = "voice 1\n0 1/4 C#5\n1/4 1/4 C#5\n1/2 1/4 C#6\n3/4 1/4 C#4\n\
                 1 1/4 C5\n5/4 1/4 C5\n3/2 1/4 C5\n7/4 1/4 C5\n";
    assert_eq!(notes(&body("pitch")), pitch);
    assert_eq!(
        notes(&body("octave")),
        pitch.replace("1/2 1/4 C#6\n3/4 1/4 C#4", "1/2 1/4 C6\n3/4 1/4 C4")
    );
    assert_eq!(
        notes(&body("not")),
        pitch.replace(
            "1/4 1/4 C#5\n1/2 1/4 C#6\n3/4 1/4 C#4",
            "1/4 1/4 C5\n1/2 1/4 C6\n3/4 1/4 C4"
        )
    );
}

#[test]
fn a_key_in_a_first_ending_does_not_reach_back_to_the_repeat() {
    // Keys are read in the written order: on the second pass the F at the repeat's start is
    // still in C, as it is printed, though the first ending changed the key to G.
    assert_eq!(
        notes("M:1/4\nL:1/4\nK:C\n|: F |1 [K:G] G :|2 F |]\n"),
        "voice 1\n0 1/4 F4\n1/4 1/4 G4\n1/2 1/4 F4\n3/4 1/4 F#4\n"
    );
}

#[test]
fn voices_keep_their_own_keys_and_transpositions() {
    let t = timeline(
        "M:2/4\nL:1/4\nV:A name=\"Upper\"\nV:B transpose=-12\nK:G\n[V:A] F2|\n[V:B] F2|\n\
         [V:A] [K:C] F2|\n[V:B] F2|\n",
    );
    let pitches: Vec<Vec<i32>> = t
        .voices
        .iter()
        .map(|v| v.items.iter().map(|i| i.notes[0].pitch.0).collect())
        .collect();
    // A: F sharp, then F natural after its own [K:C]; B: an octave down, its key still G.
    assert_eq!(pitches, vec![vec![66, 65], vec![54, 54]]);
    assert_eq!(t.voices[0].name, "Upper");
    assert_eq!(t.voices[1].name, "B");
}

#[test]
fn a_pickup_and_a_bar_split_by_a_repeat_add_up() {
    // §5.3's exceptions: the first bar is a pickup; the bar before :| and the pickup it goes
    // back to make one bar between them; the last bar and the pickup make one too.
    let out = notes("M:3/4\nL:1/4\nK:C\n|: C | D E F | G A :|\n");
    assert_eq!(
        out,
        "voice 1\n0 1/4 C4\n1/4 1/4 D4\n1/2 1/4 E4\n3/4 1/4 F4\n1 1/4 G4\n5/4 1/4 A4\n\
         3/2 1/4 C4\n7/4 1/4 D4\n2 1/4 E4\n9/4 1/4 F4\n5/2 1/4 G4\n11/4 1/4 A4\n"
    );
    let t = timeline("M:3/4\nL:1/4\nK:C\n|: C | D E F | G A :|\n");
    let numbers: Vec<(u32, u32)> = t.bars.iter().map(|b| (b.number, b.pass)).collect();
    assert_eq!(
        numbers,
        vec![(0, 1), (1, 1), (2, 1), (0, 2), (1, 2), (2, 2)]
    );
}

#[test]
fn bars_that_do_not_add_up_are_refused() {
    assert!(
        error("M:3/4\nL:1/4\nK:C\nA B C|A B C D|\n")
            .contains("bar 2, pass 1, voice 1: 1 of music in a bar of 3/4")
    );
    // A short bar that is not a pickup and not cut by a repeat.
    assert!(
        error("M:3/4\nL:1/4\nK:C\nA B C|A B|A B C|\n").contains("1/2 of music in a bar of 3/4")
    );
    // In free meter, nothing is counted.
    assert_eq!(notes("M:none\nL:1/4\nK:C\nA B C|A|\n").lines().count(), 5);
}

#[test]
fn parts_play_in_the_headers_order() {
    // §3.1.9; the ending outside a repeat is chosen by the part's playing (§4.10).
    let out = notes("M:4/4\nL:1/4\nP:ABA\nK:C\nP:A\nC4|[1 D4|[2 E4|]\nP:B\nF4|]\n");
    assert_eq!(out, "voice 1\n0 1 C4\n1 1 D4\n2 1 F4\n3 1 C4\n4 1 E4\n");
    let t = timeline("M:4/4\nL:1/4\nP:ABA\nK:C\nP:A\nC4|[1 D4|[2 E4|]\nP:B\nF4|]\n");
    let passes: Vec<(u32, u32)> = t.bars.iter().map(|b| (b.number, b.pass)).collect();
    assert_eq!(passes, vec![(1, 1), (2, 1), (4, 1), (1, 2), (3, 1)]);
}

#[test]
fn endings_count_the_passes_unless_the_playing_chooses_them() {
    // A part played twice whose endings close with `:|` and no `|:`: the playing chooses
    // (§4.10's P:A4.B4), and the `:|` goes back nowhere.
    let out = notes("L:1/4\nP:A2\nK:C\nP:A\nC|[1 D:|[2 E|]\n");
    assert_eq!(
        out,
        "voice 1\n0 1/4 C4\n1/4 1/4 D4\n1/2 1/4 C4\n3/4 1/4 E4\n"
    );
    // The same part with a `|:` of its own repeats on each playing.
    let out = notes("L:1/4\nP:A2\nK:C\nP:A\n|:C|[1 D:|[2 E|]\n");
    assert_eq!(
        out,
        "voice 1\n0 1/4 C4\n1/4 1/4 D4\n1/2 1/4 C4\n3/4 1/4 E4\n1 1/4 C4\n5/4 1/4 D4\n3/2 1/4 C4\n7/4 1/4 E4\n"
    );
    // Played once, a `:|` with no `|:` goes back as ever (§4.8), as often as the endings name.
    let out = notes("L:1/4\nK:C\nC|[1 D:|[2 E:|[3 F|]\n");
    assert_eq!(
        out,
        "voice 1\n0 1/4 C4\n1/4 1/4 D4\n1/2 1/4 C4\n3/4 1/4 E4\n1 1/4 C4\n5/4 1/4 F4\n"
    );
    // `::|` and three endings agree; an ending that no pass reaches is still refused.
    let out = notes("L:1/4\nK:C\n|::C|[1 D::|[2 E::|[3 F|]\n");
    assert_eq!(
        out,
        "voice 1\n0 1/4 C4\n1/4 1/4 D4\n1/2 1/4 C4\n3/4 1/4 E4\n1 1/4 C4\n5/4 1/4 F4\n"
    );
    assert!(error("L:1/4\nK:C\n|:C|[1 D:|[3 E|]\n").contains("no pass reaches the ending [3"));
}

#[test]
fn a_part_the_order_names_must_be_marked() {
    assert!(
        error("M:4/4\nL:1/4\nP:AB\nK:C\nP:A\nC4|\n").contains("plays part B, which no P: marks")
    );
}

#[test]
fn fields_that_need_a_bar_line() {
    assert!(
        error("M:4/4\nL:1/4\nK:C\nC2 [M:3/4] D|\n")
            .contains("the meter changes in the middle of a bar")
    );
    assert!(
        error("M:4/4\nL:1/4\nK:C\nC2 [P:A] D2|\n").contains("a part starts in the middle of a bar")
    );
}

#[test]
fn tempo_marks_at_their_times() {
    let tl = timeline("M:4/4\nL:1/4\nQ:1/4=100\nK:C\nC4|[Q:1/2=60] D4|\n");
    let marks: Vec<(Time, Time, u32)> = tl.tempo.iter().map(|q| (q.at, q.beat, q.bpm)).collect();
    assert_eq!(
        marks,
        vec![(Time::ZERO, t(1, 4), 100), (Time::WHOLE, t(1, 2), 60)]
    );
    // §3.1.8: several beats are their sum; the deprecated Q:120 counts unit lengths.
    let t2 = timeline("M:4/4\nL:1/4\nQ:1/4 3/8=40\nK:C\nC4|\n");
    assert_eq!(t2.tempo[0].beat, t(5, 8));
    // Two voices that disagree at one time are refused.
    assert!(
        error("M:4/4\nL:1/4\nK:C\n[V:1] [Q:1/4=60] C4|\n[V:2] [Q:1/4=80] C4|\n")
            .contains("two tempos at one time")
    );
}

#[test]
fn a_tie_error_names_its_pass() {
    // The tie before :| reaches the c after |: on the first pass, and the d on the second.
    let e = error("M:4/4\nL:1/4\nK:C\n|: c2 d2 | e2 c2- :| d4 |]\n");
    assert!(
        e.contains("bar 2, pass 2: the tie on C5 has no C5 to reach"),
        "{e}"
    );
}

#[test]
fn a_tie_across_a_bar_keeps_its_pitch_and_a_written_natural_breaks_it() {
    assert_eq!(notes("M:2/4\nL:1/4\nK:C\n^c2-|c2|\n"), "voice 1\n0 1 C#5\n");
    assert!(error("M:2/4\nL:1/4\nK:C\n^c2-|=c2|\n").contains("the tie on C#5 has no C#5"));
}

#[test]
fn marks_land_on_their_notes() {
    let t = timeline("M:4/4\nL:1/4\nK:C\n!p! z !<(! (C D !<)! .E)|\n");
    let items = &t.voices[0].items;
    use super::Mark;
    let dec = |s: &str| Mark::Decoration(s.to_string());
    // A dynamic on a rest is kept; a hairpin's end stands after its last note (§4.14).
    assert_eq!(items[0].marks, vec![dec("p")]);
    assert_eq!(
        items[1].marks,
        vec![dec("crescendo("), Mark::SlurStart { dotted: false }]
    );
    assert_eq!(items[2].marks, vec![dec("crescendo)")]);
    assert_eq!(
        items[3].marks,
        vec![dec("staccato"), Mark::SlurEnd { dotted: false }]
    );
}

#[test]
fn what_is_ignored_is_counted() {
    let t = timeline("M:4/4\nL:1/4\nK:C\n\"Am\"C !upbow!D !nosuchthing!E !trill!z|\n");
    let ignored: Vec<(&str, u32)> = t.ignored.iter().map(|(n, c)| (n.as_str(), *c)).collect();
    assert_eq!(
        ignored,
        vec![
            ("!nosuchthing!", 1),
            ("!trill! on a rest", 1),
            ("!upbow!", 1),
            ("chord symbol", 1)
        ]
    );
}

#[test]
fn what_waits_for_a_note_must_find_one() {
    assert!(
        error("M:4/4\nL:1/4\nK:C\nC D E {g}|F4|\n").contains("grace notes need a note after them")
    );
    assert!(
        error("M:4/4\nL:1/4\nK:C\nC D E F>|G4|\n").contains("a broken rhythm across a bar line")
    );
    assert!(
        error("M:4/4\nL:1/8\nK:C\na>b>c d e f g a|\n").contains("a note in two broken rhythms")
    );
    assert!(error("M:4/4\nL:1/4\nK:C\nC D (3E F|\n").contains("the tuplet wants 1 more notes"));
    // A trill before a bar line is on the bar line: it ornaments nothing, and is ignored.
    assert_eq!(
        notes("M:4/4\nL:1/4\nK:C\nC D E F !trill!|\n")
            .lines()
            .count(),
        5
    );
    assert!(error("M:4/4\nL:1/4\nK:C\nC D E F !p!|]\n").contains("!p! has no note after it"));
}

#[test]
fn bar_rests_need_a_meter_and_a_bar_of_their_own() {
    assert!(error("M:4/4\nL:1/4\nK:C\nC Z|\n").contains("a bar rest fills its bars alone"));
    assert!(error("M:4/4\nL:1/4\nK:C\nZ C|\n").contains("a bar rest fills its bars alone"));
    let t = timeline("M:4/4\nL:1/4\nK:C\nZ3|C4|\n");
    let numbers: Vec<u32> = t.bars.iter().map(|b| b.number).collect();
    assert_eq!(numbers, vec![1, 2, 3, 4]);
}

#[test]
fn the_bounds() {
    // Design §5.4: the unrolled bars and notes are counted; a time's grid is bounded.
    let few = Limits {
        bars: 3,
        notes: 100,
    };
    assert!(
        notes_within("M:4/4\nL:1/4\nK:C\n|:C4|D4:|\n", &few).contains("plays more than 3 bars")
    );
    let fewer = Limits {
        bars: 100,
        notes: 3,
    };
    assert!(notes_within("M:4/4\nL:1/4\nK:C\nC D E F|\n", &fewer).contains("more than 3 notes"));
    // Tuplets of seven primes put every time on a grid finer than 2^32 a whole note.
    let mut music = String::from("M:none\nL:1/8\nK:C\n");
    for p in [11, 13, 17, 19, 23, 29, 31] {
        music.push_str(&format!("({p}:1:{p} {}", "C".repeat(p)));
        music.push(' ');
    }
    music.push_str("|\n");
    assert!(
        notes(&music).contains("too finely divided"),
        "{}",
        notes(&music)
    );
}

#[test]
fn which_tune_plays() {
    let text = "%abc-2.1\n\nX:1\nT:a\nK:C\nC|\n\nX:2\nT:b\nK:C\nD|\n";
    let e = parse_and_expand(text, None, &Limits::DEFAULT).expect_err("two tunes");
    assert!(e.first().message.contains("2 tunes"));
    let two = parse_and_expand(text, Some(2), &Limits::DEFAULT).expect("tune 2");
    assert_eq!(two.voices[0].items[0].notes[0].pitch.0, 62);
    assert!(parse_and_expand(text, Some(3), &Limits::DEFAULT).is_err());
}

#[test]
fn a_chord_note_sounds_its_own_length() {
    // §4.17: each note sounds its own length, the chord advances by its first; at the end, a
    // longer note rings on past where the advances end (the piece's `length`).
    assert_eq!(
        notes("M:4/4\nL:1/4\nK:C\n[C2E4] D2|\n"),
        "voice 1\n0 1/2 C4\n0 1 E4\n1/2 1/2 D4\n"
    );
    let tl = timeline("M:4/4\nL:1/4\nK:C\nD2 [C2E4]|\n");
    assert_eq!(tl.length, Time::WHOLE);
    assert_eq!(tl.voices[0].items[1].notes[1].length, t(1, 1));
}

#[test]
fn an_overlay_must_fill_its_bar() {
    assert!(
        error("M:2/4\nL:1/4\nK:C\nc d & e|\n").contains("an overlay adds one complete bar's worth")
    );
    assert!(error("M:2/4\nL:1/4\nK:C\nc d & e f g|\n").contains("runs past its bar"));
}
