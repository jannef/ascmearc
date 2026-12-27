//! Graces and ornaments, by hand (design §15.3: "a grace in each case of §6.2's table, each
//! ornament and one that does not fill its note"): each fixture a bar or two with its whole
//! event list typed in as fractions. Most set `[gate].default = 1`, so that the numbers are
//! the ornament's alone; the ones with the default gate say so.

use super::tests::{compiled, db, piece, t};
use crate::fixed::Fixed;
use crate::score::{NoteParam, NoteRamp, Score};
use crate::time::Time;

/// One voice, every gate whole.
const WHOLE: &str = "[[voice]]\nid = \"1\"\n[gate]\ndefault = 1\n";

fn abc(meter: &str, unit: &str, key: &str, music: &str) -> String {
    format!("%abc-2.1\nX:1\nT:t\nM:{meter}\nL:{unit}\nQ:1/4=60\nK:{key}\n{music}\n")
}

/// (onset, length, MIDI pitch) of each note, in the list's order.
fn events(s: &Score) -> Vec<(Time, Time, i32)> {
    s.notes
        .iter()
        .map(|n| (n.onset, n.length, n.pitch.0 >> 16))
        .collect()
}

/// `(onset, length, pitch)` from fractions.
fn e(on: (i64, i64), len: (i64, i64), pitch: i32) -> (Time, Time, i32) {
    (t(on.0, on.1), t(len.0, len.1), pitch)
}

/// The seven steps of a trill on a quarter from the main note at the default step of 1/32:
/// six whole steps, and the last main note holds the 1/16 left.
fn trill_on_a_quarter(at: Time, main: i32, upper: i32) -> Vec<(Time, Time, i32)> {
    let step = t(1, 32);
    let mut out = Vec::new();
    for k in 0..6 {
        let on = at.checked_add(step.checked_scale(k, 1).expect("fits"));
        out.push((
            on.expect("fits"),
            step,
            if k % 2 == 0 { main } else { upper },
        ));
    }
    out.push((at.checked_add(t(3, 16)).expect("fits"), t(1, 16), main));
    out
}

// Graces: each row of design §6.2's table.

#[test]
fn a_grace_takes_its_time_from_the_note_before() {
    let s = piece(&abc("2/4", "1/4", "C", "C {d}E|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (7, 32), 60),
            e((7, 32), (1, 32), 74),
            e((1, 4), (1, 4), 64),
        ]
    );
}

#[test]
fn a_grace_on_the_first_note_takes_it_from_its_own() {
    let s = piece(&abc("2/4", "1/4", "C", "{d}C E|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (1, 32), 74),
            e((1, 32), (7, 32), 60),
            e((1, 4), (1, 4), 64),
        ]
    );
}

#[test]
fn a_grace_after_a_rest_leaves_the_rest_whole() {
    let s = piece(&abc("2/4", "1/4", "C", "z {d}E|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![e((1, 4), (1, 32), 74), e((9, 32), (7, 32), 64)]
    );
}

#[test]
fn graces_longer_than_most_of_the_note_before_take_their_own() {
    // The C is 1/16, so half of it is 1/32; the two graces are 1/16 together.
    let s = piece(&abc("2/4", "1/16", "C", "C {de}E7|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (1, 16), 60),
            e((1, 16), (1, 32), 74),
            e((3, 32), (1, 32), 76),
            e((1, 8), (3, 8), 64),
        ]
    );
}

#[test]
fn graces_on_their_own_note_are_shortened_alike_to_most_of_it() {
    // Four graces of 1/32 on a 1/16 note: half of it, 1/32, is a quarter of them.
    let perf = format!("{WHOLE}[grace]\ntakes = \"on\"\n");
    let s = piece(&abc("2/4", "1/16", "C", "{defg}C D7|"), &perf);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (1, 128), 74),
            e((1, 128), (1, 128), 76),
            e((2, 128), (1, 128), 77),
            e((3, 128), (1, 128), 79),
            e((1, 32), (1, 32), 60),
            e((1, 16), (7, 16), 62),
        ]
    );
}

#[test]
fn takes_on_puts_every_grace_on_its_own_note() {
    let perf = format!("{WHOLE}[grace]\ntakes = \"on\"\n");
    let s = piece(&abc("2/4", "1/4", "C", "C {d}E|"), &perf);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (1, 4), 60),
            e((1, 4), (1, 32), 74),
            e((9, 32), (7, 32), 64),
        ]
    );
}

#[test]
fn an_acciaccatura_is_shorter() {
    let s = piece(&abc("2/4", "1/4", "C", "C {/d}E|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (15, 64), 60),
            e((15, 64), (1, 64), 74),
            e((1, 4), (1, 4), 64),
        ]
    );
}

#[test]
fn grace_lengths_and_chords_are_multiples_of_the_grace_unit() {
    // {d2[ce]}: a grace of two units, then a chord of one: 3/32 off the C.
    let s = piece(&abc("2/4", "1/4", "C", "C {d2[ce]}E|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (5, 32), 60),
            e((5, 32), (1, 16), 74),
            e((7, 32), (1, 32), 72),
            e((7, 32), (1, 32), 76),
            e((1, 4), (1, 4), 64),
        ]
    );
}

#[test]
fn the_note_before_takes_its_gate_on_what_the_graces_left() {
    // The default gate, 23/25: the C's 7/32 is gated; the grace sounds whole.
    let perf = "[[voice]]\nid = \"1\"\n";
    let s = piece(&abc("2/4", "1/4", "C", "C {d}E|"), perf);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (161, 800), 60),
            e((7, 32), (1, 32), 74),
            e((1, 4), (23, 100), 64),
        ]
    );
}

#[test]
fn a_grace_after_a_tie_shortens_the_tied_note() {
    // The C of bar 1 is joined to bar 2's: the grace takes its time off the joined note's end.
    let s = piece(&abc("2/4", "1/4", "C", "C2-|C {d}E|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (23, 32), 60),
            e((23, 32), (1, 32), 74),
            e((3, 4), (1, 4), 64),
        ]
    );
}

#[test]
fn graces_after_a_breath_share_the_note_with_it() {
    // The breath cuts 1/16 from the eighth before it, leaving 1/16, half of which is 1/32: one
    // grace of 1/32 still comes off the C, before the breath's gap…
    let s = piece(&abc("2/8", "1/8", "C", "C !breath!{e}D|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (1, 32), 60),
            e((3, 32), (1, 32), 76),
            e((1, 8), (1, 8), 62),
        ]
    );
    // …and two of them, 1/16, are too long for it: they come off the D.
    let s = piece(&abc("2/8", "1/8", "C", "C !breath!{ef}D|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (1, 16), 60),
            e((1, 8), (1, 32), 76),
            e((5, 32), (1, 32), 77),
            e((3, 16), (1, 16), 62),
        ]
    );
}

#[test]
fn a_grace_takes_the_level_where_it_sounds() {
    // The grace sounds under the p of the note before; the f is on the graced note.
    let s = piece(&abc("2/4", "1/4", "C", "!p!C {d}!f!E|"), WHOLE);
    let gains: Vec<Fixed> = s.notes.iter().map(|n| n.gain).collect();
    assert_eq!(gains, vec![db(-130), db(-130), db(-33)]);
}

// Ornaments.

#[test]
fn a_trill_alternates_with_the_degree_above_and_ends_on_its_note() {
    let s = piece(&abc("2/4", "1/4", "C", "TC D|"), WHOLE);
    let mut want = trill_on_a_quarter(Time::ZERO, 60, 62);
    want.push(e((1, 4), (1, 4), 62));
    assert_eq!(events(&s), want);
}

#[test]
fn a_trills_neighbour_is_in_the_key_with_the_bars_accidentals() {
    // In E-flat major a trill on G reaches A-flat; after a written A natural, A. The next bar
    // forgets the natural.
    let s = piece(&abc("3/4", "1/4", "Eb", "TG =A TG|TG z2|"), WHOLE);
    let mut want = trill_on_a_quarter(Time::ZERO, 67, 68);
    want.push(e((1, 4), (1, 4), 69));
    want.extend(trill_on_a_quarter(t(1, 2), 67, 69));
    want.extend(trill_on_a_quarter(t(3, 4), 67, 68));
    assert_eq!(events(&s), want);
}

#[test]
fn a_trill_from_the_upper_note_restates_one_field() {
    // `from` restated; the step stays the defaults' 1/32. Eight steps fit and eight end on
    // the main note.
    let perf = format!("{WHOLE}[ornament]\ntrill = {{ from = \"upper\" }}\n");
    let s = piece(&abc("1/4", "1/4", "C", "TC|"), &perf);
    let want: Vec<_> = (0..8)
        .map(|k| e((k, 32), (1, 32), if k % 2 == 0 { 62 } else { 60 }))
        .collect();
    assert_eq!(events(&s), want);
}

#[test]
fn a_trill_whose_step_outlasts_its_tied_notes_is_one_held_note() {
    let perf = format!("{WHOLE}[ornament]\ntrill = {{ step = 64 }}\n");
    let s = piece(&abc("4/4", "1/1", "C", "TC-|TC-|TC-|TC|"), &perf);
    assert_eq!(events(&s), vec![e((0, 1), (4, 1), 60)]);
}

#[test]
fn a_trill_that_does_not_fill_its_note_gives_the_rest_to_its_last() {
    // 3/16: six steps fit, the sixth would be the upper note, so five, the last of two steps.
    let s = piece(&abc("3/16", "1/16", "C", "TC3|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (1, 32), 60),
            e((1, 32), (1, 32), 62),
            e((1, 16), (1, 32), 60),
            e((3, 32), (1, 32), 62),
            e((1, 8), (1, 16), 60),
        ]
    );
}

#[test]
fn a_trill_fills_the_gated_length() {
    // The default gate: 23/100 sounds, seven whole steps fit (7.36), and the last holds
    // 23/100 − 6/32 = 17/400.
    let perf = "[[voice]]\nid = \"1\"\n";
    let s = piece(&abc("1/4", "1/4", "C", "TC|"), perf);
    let mut want: Vec<_> = (0..6)
        .map(|k| e((k, 32), (1, 32), if k % 2 == 0 { 60 } else { 62 }))
        .collect();
    want.push(e((3, 16), (17, 400), 60));
    assert_eq!(events(&s), want);
}

#[test]
fn a_mordent_dips_to_the_degree_below() {
    let s = piece(&abc("1/4", "1/4", "C", "MC|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (1, 32), 60),
            e((1, 32), (1, 32), 59),
            e((1, 16), (3, 16), 60),
        ]
    );
}

#[test]
fn a_pralltriller_reaches_the_degree_above() {
    // In F major E's upper neighbour is F; its lower one would be D.
    let s = piece(&abc("1/4", "1/4", "F", "PE|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (1, 32), 64),
            e((1, 32), (1, 32), 65),
            e((1, 16), (3, 16), 64),
        ]
    );
}

#[test]
fn a_turn_goes_round_its_note() {
    let s = piece(&abc("1/4", "1/4", "C", "!turn!C|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (1, 16), 62),
            e((1, 16), (1, 16), 60),
            e((1, 8), (1, 16), 59),
            e((3, 16), (1, 16), 60),
        ]
    );
}

#[test]
fn an_inverted_turn_starts_below_and_the_main_note_holds_the_rest() {
    let s = piece(&abc("2/4", "1/4", "C", "!invertedturn!C2|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (1, 16), 59),
            e((1, 16), (1, 16), 60),
            e((1, 8), (1, 16), 62),
            e((3, 16), (5, 16), 60),
        ]
    );
}

#[test]
fn a_roll_is_main_upper_main_lower_main() {
    let s = piece(&abc("2/4", "1/4", "C", "~C2|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (1, 16), 60),
            e((1, 16), (1, 16), 62),
            e((1, 8), (1, 16), 60),
            e((3, 16), (1, 16), 59),
            e((1, 4), (1, 4), 60),
        ]
    );
}

#[test]
fn a_turn_on_a_note_shorter_than_its_steps_is_shortened_alike() {
    // Four steps of 1/16 on 3/16: each 3/64.
    let s = piece(&abc("1/4", "1/16", "C", "!turn!C3 D|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (3, 64), 62),
            e((3, 64), (3, 64), 60),
            e((3, 32), (3, 64), 59),
            e((9, 64), (3, 64), 60),
            e((3, 16), (1, 16), 62),
        ]
    );
}

#[test]
fn an_extended_trill_trills_every_note_it_holds() {
    let s = piece(&abc("3/4", "1/4", "C", "!trill(!C !trill)!D E|"), WHOLE);
    let mut want = trill_on_a_quarter(Time::ZERO, 60, 62);
    want.extend(trill_on_a_quarter(t(1, 4), 62, 64));
    want.push(e((1, 2), (1, 4), 64));
    assert_eq!(events(&s), want);
}

#[test]
fn an_arpeggio_enters_low_to_high() {
    let s = piece(&abc("1/4", "1/4", "C", "!arpeggio![GCE]|"), WHOLE);
    assert_eq!(
        events(&s),
        vec![
            e((0, 1), (1, 4), 60),
            e((1, 32), (7, 32), 64),
            e((1, 16), (3, 16), 67),
        ]
    );
}

#[test]
fn a_slide_is_a_pitch_ramp_into_its_note() {
    let s = piece(&abc("1/4", "1/4", "C", "!slide!C|"), WHOLE);
    assert_eq!(events(&s), vec![e((0, 1), (1, 4), 60)]);
    assert_eq!(
        s.note_ramps,
        vec![NoteRamp {
            note: 0,
            param: NoteParam::Pitch,
            from: Time::ZERO,
            to: t(1, 32),
            start: Fixed::int(-2).expect("fits"),
            end: Fixed::ZERO,
            eased: false,
        }]
    );
}

#[test]
fn an_accent_on_an_ornament_is_on_its_first_note() {
    let s = piece(&abc("1/4", "1/4", "C", "!accent!MC|"), WHOLE);
    let mf = db(-60);
    let gains: Vec<Fixed> = s.notes.iter().map(|n| n.gain).collect();
    assert_eq!(
        gains,
        vec![mf.checked_add(Fixed(3 << 16)).expect("fits"), mf, mf]
    );
}

#[test]
fn the_dump_reads_graces_and_ornaments_as_notes() {
    let abc = abc("4/4", "1/4", "Eb", "!p!C {d}MD !slide!E !arpeggio![CEG]|");
    let s = compiled(&abc, WHOLE);
    insta::assert_snapshot!(crate::dump::score(&s, "ornaments", &abc));
}

#[test]
fn graces_and_a_trill_on_one_note() {
    // The grace comes off the C; the D's trill fills the D.
    let s = piece(&abc("2/4", "1/4", "C", "C {e}TD|"), WHOLE);
    let mut want = vec![e((0, 1), (7, 32), 60), e((7, 32), (1, 32), 76)];
    want.extend(trill_on_a_quarter(t(1, 4), 62, 64));
    assert_eq!(events(&s), want);
}

#[test]
fn a_stroke_through_a_turn_inverts_it() {
    let plain = |deco: &str| {
        events(&piece(
            &abc("2/4", "1/4", "C", &format!("{deco}C2|")),
            WHOLE,
        ))
    };
    assert_eq!(plain("!turnx!"), plain("!invertedturn!"));
    assert_eq!(plain("!invertedturnx!"), plain("!turn!"));
    assert_ne!(plain("!turn!"), plain("!invertedturn!"));
}
