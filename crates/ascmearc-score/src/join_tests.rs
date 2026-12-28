//! Halves joined are the piece written whole; what crosses the line, and what does not.

use super::*;
use crate::expand::Limits;
use crate::perform::file::{Defaults, Performance};
use crate::perform::{Sources, compile_piece};

fn t(n: i64, d: i64) -> Time {
    Time::new(n, d).expect("a time")
}

fn db(n: i32) -> Fixed {
    Fixed::int(n).expect("dB")
}

/// `voices` in 4/4 at `tempo` quarters, every note at its whole length, with `perf` after them.
fn piece(tempo: u32, voices: &[(&str, &str)], perf: &str) -> Score {
    let mut abc = format!("%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4={tempo}\nK:C\n");
    let mut text = String::new();
    for (id, music) in voices {
        abc.push_str(&format!("V:{id}\n{music}\n"));
        text.push_str(&format!("[[voice]]\nid = \"{id}\"\ngate = 1\n"));
    }
    let perf: Performance = toml::from_str(&(text + perf)).expect("toml");
    let defaults = Defaults::standard();
    let sources = Sources::code(&abc);
    compile_piece(&sources, &perf, &defaults, &Limits::DEFAULT)
        .unwrap_or_else(|e| panic!("{}", e.first()))
        .score
}

fn seam(leave: Time, enter: Time, same: &[(u16, u16)], tied: &[u16]) -> Seam {
    Seam {
        leave,
        enter,
        same: same.to_vec(),
        tied: tied.to_vec(),
    }
}

/// What a listener could tell two scores apart by: the notes with their ramps, and the seconds they
/// begin and end at, the loop, and each channel's gain and pan at each eighth.
fn heard(s: &Score) -> impl PartialEq + fmt::Debug + use<> {
    let seconds = |at: Time| {
        let s = s.tempo.seconds_at(at).expect("in the piece");
        // Whatever the grid and the base it was counted over.
        let den = 1 << 20;
        s.num() * den / s.den()
    };
    let notes: Vec<_> = (s.notes.iter())
        .map(|n| (*n, seconds(n.onset), seconds(n.end())))
        .collect();
    let mut levels = Vec::new();
    for c in 0..s.channels.len() as u16 {
        for param in [ChanParam::Gain, ChanParam::Pan] {
            let lane = s.lane(c, param);
            for k in 0..=(s.length.num() * 8 / s.length.den()) {
                levels.push(value_at(&lane, t(k, 8), true).expect("fits"));
            }
        }
    }
    (notes, s.note_ramps.clone(), s.looped, s.length, levels)
}

#[test]
fn halves_joined_are_the_piece_written_whole() {
    let lane = |points: &str| {
        format!("[[lane]]\nvoices = [\"A\"]\nparam = \"gain\"\npoints = [{points}]\n")
    };
    let looped = |rest: u32| format!("[loop]\nfrom = \"1\"\nrest = {rest}\n");
    let whole = piece(
        120,
        &[
            ("A", "C D E2|F2 G2-|[Q:1/4=90]G2 E2|C4|"),
            ("B", "C,4|C,4-|C,4|C,4|"),
        ],
        &(lane(
            "{ at = \"1\", value = -6 }, { at = \"3\", value = 0 }, { at = \"4\", value = -3 }",
        ) + &looped(2)),
    );
    let first = piece(
        120,
        &[("A", "C D E2|F2 G2|"), ("B", "C,4|C,4|")],
        &(lane("{ at = \"1\", value = -6 }, { at = \"end\", value = 0 }") + &looped(0)),
    );
    // The second half has a bar before the line, its voices the other way about.
    let second = piece(
        90,
        &[("B", "z4|C,4|C,4|"), ("A", "c4|G2 E2|C4|")],
        &(lane("{ at = \"2\", value = 0 }, { at = \"3\", value = -3 }") + &looped(2)),
    );
    let seam = seam(t(2, 1), t(1, 1), &[(0, 1), (1, 0)], &[0, 1]);
    let joined = first.join(&second, &seam).expect("they join");
    assert_eq!(heard(&joined), heard(&whole));
    assert_eq!(joined.channels, whole.channels);
}

#[test]
fn a_note_past_the_line_ends_there_and_a_voice_of_its_own_is_one_more() {
    let first = piece(120, &[("A", "C4-|C4|")], "");
    let second = piece(120, &[("A", "C4|")], "");
    let joined = (first.join(&second, &seam(t(1, 1), Time::ZERO, &[], &[]))).expect("they join");
    let ids: Vec<&str> = joined.channels.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["A", "A'"]);
    let notes: Vec<_> = (joined.notes.iter())
        .map(|n| (n.id, n.channel, n.onset, n.length))
        .collect();
    let bar = Time::WHOLE;
    assert_eq!(notes, [(0, 0, Time::ZERO, bar), (1, 1, bar, bar)]);
}

#[test]
fn a_tied_note_moves_from_its_level_to_the_seconds() {
    let trim = |n: i32| format!("[piece]\ngain = {n}\n");
    let first = piece(120, &[("A", "!p!C4|")], &trim(-2));
    let second = piece(120, &[("A", "!f!C4|C4|")], &trim(-4));
    let tied = seam(t(1, 1), Time::ZERO, &[(0, 0)], &[0]);
    let joined = first.join(&second, &tied).expect("they join");
    let (p, f) = (first.notes[0].gain, second.notes[0].gain);
    let louder = (f.checked_sub(p)).and_then(|d| d.checked_sub(db(2)));
    let louder = louder.expect("fits");
    let to = p.checked_add(louder).expect("fits");
    assert_eq!(
        joined.notes.iter().map(|n| n.gain).collect::<Vec<_>>(),
        [p, to],
        "the second's trim is in its notes"
    );
    let mut ramp = NoteRamp::new(
        0,
        NoteParam::Gain,
        (t(1, 1), t(2, 1)),
        (Fixed::ZERO, louder),
    );
    ramp.eased = true;
    // The trims' part of it is the mix's.
    let mut mix = NoteRamp::new(0, NoteParam::Mix, (t(1, 1), t(2, 1)), (Fixed::ZERO, db(-2)));
    mix.eased = true;
    assert_eq!(joined.note_ramps, [ramp, mix]);
    let mixes: Vec<_> = joined.notes.iter().map(|n| n.mix).collect();
    assert_eq!(mixes, [Fixed::ZERO, db(-2)]);
}

#[test]
fn a_tied_note_does_not_jump_with_its_voices_lane() {
    let lane = |db: i32| {
        format!(
            "[[lane]]\nvoices = [\"A\"]\nparam = \"gain\"\n\
             points = [{{ at = \"1\", value = {db} }}, {{ at = \"end\", value = {db} }}]\n"
        )
    };
    let first = piece(120, &[("A", "C4|")], &lane(-6));
    let second = piece(120, &[("A", "C4|")], &lane(0));
    let tied = seam(t(1, 1), Time::ZERO, &[(0, 0)], &[0]);
    let joined = first.join(&second, &tied).expect("they join");
    let near = [
        (Time::ZERO, true),
        (t(1, 1), false),
        (t(1, 1), true),
        (t(2, 1), false),
    ];
    let mf = first.notes[0].gain.ratio();
    let soft = mf.checked_sub(t(6, 1)).expect("fits");
    let levels = near.map(|(at, right)| level(&joined, 0, at, right));
    assert_eq!(levels, [soft, soft, soft, mf]);
}

/// How loud note `id` is at `at`, from the left or the right, as the player reads its ramps: the last
/// begun holds until the next, and the first holds before it begins too.
fn level(s: &Score, id: NoteId, at: Time, right: bool) -> Time {
    let note = s.notes[id as usize];
    let ramps: Vec<_> = (s.ramps_of(id).iter())
        .filter(|r| r.param == NoteParam::Gain)
        .collect();
    let begun = |r: &&&NoteRamp| r.from < at || (right && r.from == at);
    let ramp = ramps.iter().rev().find(begun).or(ramps.first());
    let line = ramp.map(|r| knots([(r.from, r.to, r.start, r.end)].into_iter()));
    let own = line.map(|l| value_at(&l, at, right).expect("fits"));
    let lane = value_at(&s.lane(note.channel, ChanParam::Gain), at, right).expect("fits");
    [own.unwrap_or(Time::ZERO), lane]
        .into_iter()
        .fold(note.gain.ratio(), |sum, x| {
            sum.checked_add(x).expect("fits")
        })
}

#[test]
fn the_last_goes_back_to_the_firsts_beginning_whatever_the_middle_does() {
    let looped = |from: &str, rest: u32| format!("[loop]\nfrom = \"{from}\"\nrest = {rest}\n");
    let first = piece(120, &[("A", "C4|D4|")], &looped("2", 1));
    let last = piece(120, &[("A", "G4|A4|")], &looped("2", 3));
    let once = piece(120, &[("A", "G4|A4|")], "");
    for middle in [String::new(), looped("1", 0), looped("2", 0)] {
        let middle = piece(120, &[("A", "E4|F4|")], &middle);
        let joined = |last: &Score| {
            let two = middle.join(last, &seam(t(1, 1), Time::ZERO, &[(0, 0)], &[]));
            let two = two.expect("they join");
            let three = first.join(&two, &seam(t(2, 1), Time::ZERO, &[(0, 0)], &[]));
            three.expect("they join")
        };
        let whole = joined(&last);
        assert_eq!((whole.notes.len(), whole.length), (5, t(5, 1)));
        let (from, rest) = (Time::ZERO, t(3, 1));
        assert_eq!(whole.looped, Some(Loop { from, rest }));
        assert_eq!(joined(&once).looped, None);
    }
}

#[test]
fn a_voice_takes_the_seconds_seat_and_gain_at_the_line() {
    // The helper's text ends in the voice's own table.
    let first = piece(120, &[("A", "C4|")], "pan = -0.5\ngain = -3\n");
    let second = piece(120, &[("A", "C4|")], "pan = 0.25\ngain = -1\n");
    let joined =
        (first.join(&second, &seam(t(1, 1), Time::ZERO, &[(0, 0)], &[]))).expect("they join");
    let seat = joined.lane(0, ChanParam::Pan);
    let at = |t, right| value_at(&seat, t, right).expect("fits");
    let bar = Time::WHOLE;
    assert_eq!((at(bar, false), at(bar, true)), (Time::ZERO, t(3, 4)));
    let mf = first.notes[0].gain;
    let gains: Vec<Fixed> = joined.notes.iter().map(|n| n.gain).collect();
    assert_eq!(gains, [mf, mf.checked_add(db(2)).expect("fits")]);
}

#[test]
fn a_seam_outside_the_music_or_with_nothing_to_tie_is_refused() {
    let first = piece(120, &[("A", "C4|D4|")], "");
    let second = piece(120, &[("A", "C4|")], "");
    let refused = |leave, enter, tied: &[u16]| {
        first
            .join(&second, &seam(leave, enter, &[(0, 0)], tied))
            .expect_err("refused")
    };
    assert_eq!(refused(Time::ZERO, Time::ZERO, &[]), JoinError::Place);
    assert_eq!(refused(t(3, 1), Time::ZERO, &[]), JoinError::Place);
    assert_eq!(refused(t(2, 1), t(1, 1), &[]), JoinError::Place);
    assert_eq!(refused(t(2, 1), Time::ZERO, &[0]), JoinError::Untied(0));
    // A bar of rest before the line: nothing is held over it.
    let rests = piece(120, &[("A", "C4|z4|")], "");
    let tied = rests.join(&second, &seam(t(2, 1), Time::ZERO, &[(0, 0)], &[0]));
    assert_eq!(tied.expect_err("refused"), JoinError::Untied(0));
}

#[test]
fn a_performance_onward_is_without_what_it_does_for_the_turn() {
    let compiled = |perf: &Performance| {
        let abc = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=120\nK:C\nC D E F|G F E D|C4|\n";
        let (sources, defaults) = (Sources::code(abc), Defaults::standard());
        compile_piece(&sources, perf, &defaults, &Limits::DEFAULT)
            .unwrap_or_else(|e| panic!("{}", e.first()))
            .score
    };
    let perf = |turn: &str, point: &str, ramp: &str| -> Performance {
        let text = format!(
            "[[voice]]\nid = \"1\"\n[loop]\nfrom = \"1\"\nrest = 1\n{turn}\n\
             [[lane]]\nvoices = \"all\"\nparam = \"gain\"\n\
             points = [{{ at = \"1\", value = -1 }}, {{ at = \"1:3\", value = 0 }}{point}]\n\
             [[tempo.ramp]]\nfrom = \"1\"\nto = \"2\"\nbpm = 100\nstep = \"1/4\"\n{ramp}"
        );
        toml::from_str(&text).expect("toml")
    };
    let slowing = "[[tempo.ramp]]\nfrom = \"2:3\"\nto = \"end\"\nbpm = 60\nstep = \"1/4\"\n";
    let fade = ", { at = \"2\", value = 0 }, { at = \"end\", value = -30 }";
    let whole = perf("turn = \"2\"", fade, slowing);
    let without = heard(&compiled(&perf("", "", "")));
    assert_eq!(heard(&compiled(&whole.onward())), without);
    assert_ne!(heard(&compiled(&whole)), without);
}

#[test]
fn words_go_over_the_line_with_their_notes() {
    let sung = |music: &str| piece(120, &[("A", music)], "words = true\n");
    let second = sung("G4|z2 A2|B4|\nw: no ma me");
    let whole = sung("C2 D2|E2 F2|z2 A2|B4|\nw: la le lu ni ma me");
    let place = seam(t(2, 1), t(1, 1), &[(0, 0)], &[]);
    // The first breath ends at the line, by itself or because it is left there.
    for after in ["z4|", "G4|"] {
        let first = sung(&format!("C2 D2|E2 F2|{after}\nw: la le lu ni so"));
        let joined = first.join(&second, &place).expect("they join");
        assert_eq!(heard(&joined), heard(&whole), "{after}");
        assert_eq!(joined.words, whole.words, "{after}");
    }
    // Tied, one breath goes on over the line with the next syllable.
    let (first, second) = (
        sung("(.C4|C4)|\nw: la la"),
        sung("!accent!C2 D2|\nw: ma me"),
    );
    let tied = seam(t(1, 1), Time::ZERO, &[(0, 0)], &[0]);
    let joined = first.join(&second, &tied).expect("they join");
    let words: Vec<_> = (joined.words.iter())
        .map(|w| (w.note, w.at, w.text.as_str()))
        .collect();
    assert_eq!(
        words,
        [
            (0, Time::ZERO, "la"),
            (0, t(1, 1), "ma"),
            (0, t(3, 2), "me")
        ]
    );
    // The held note is one still: C, and D after it.
    let pitches: Vec<_> = (joined.note_ramps.iter())
        .filter(|r| r.param == NoteParam::Pitch)
        .map(|r| (r.from, r.to))
        .collect();
    let end = joined.notes[0].end();
    assert_eq!(pitches, [(Time::ZERO, t(3, 2)), (t(3, 2), end)]);
    // Its marks are its first part's, and the slur ends with the second.
    let marks: Vec<_> = joined.marks.iter().map(|m| (m.at, m.marks)).collect();
    assert_eq!(marks, [(Time::ZERO, Marks::STACCATO)]);
}

#[test]
fn a_seam_begins_with_the_next_piece_s_own_tones_and_a_held_note_keeps_its_own() {
    let tone = |name: &str| {
        format!("[[expression]]\nword = \"D\"\nat = \"1\"\nvoices = [\"A\"]\ntone = \"{name}\"\n")
    };
    let first = piece(120, &[("A", "C2 D2-|D4|")], &tone("muted"));
    let tones = |s: &Score| -> Vec<Option<String>> {
        let of = |m: &Marked| m.tone.map(|tone| s.tones[usize::from(tone)].clone());
        let each = s
            .notes
            .iter()
            .map(|n| s.marks_of(n.id).first().and_then(of));
        each.collect()
    };
    let (muted, other) = (Some("muted".into()), Some("other".into()));
    // What the first piece left on is not the second's.
    let second = piece(120, &[("A", "E2 F2|")], "");
    let place = seam(t(1, 1), Time::ZERO, &[(0, 0)], &[]);
    let joined = first.join(&second, &place).expect("they join");
    assert_eq!(tones(&joined), [muted.clone(), muted.clone(), None, None]);
    // A note held over the line has the tone it began with, and the next one the second's.
    let second = piece(120, &[("A", "D2 F2|")], &tone("other"));
    let place = seam(t(1, 1), Time::ZERO, &[(0, 0)], &[0]);
    let joined = first.join(&second, &place).expect("they join");
    assert_eq!(joined.tones, ["muted", "other"]);
    assert_eq!(tones(&joined), [muted.clone(), muted, other]);
}
