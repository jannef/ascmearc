//! The performance's hand fixtures (design §15.3): each a few bars, with its expected events
//! typed in as fractions and raw fixed point. The numbers that need more than a line of
//! arithmetic (a hairpin's value at a note's end) were computed apart from this code, with
//! Python's `fractions` and the rounding the design names (half up), and are written here.

use super::file::{Defaults, Performance};
use super::{Sources, compile_piece};
use crate::diagnostic::Diagnostics;
use crate::expand::Limits;
use crate::fixed::Fixed;
use crate::report::Compiled;
use crate::score::{ChanParam, ChannelRamp, Loop, Note, NoteParam, NoteRamp, Score, WireEvent};
use crate::time::{Segment, Time};

/// `assets/music/defaults.toml`, as the loader will read it.
pub(super) const DEFAULTS: &str = include_str!("../../../../assets/music/defaults.toml");

pub(super) fn try_piece(abc: &str, perf: &str) -> Result<Score, Diagnostics> {
    try_with(abc, perf, DEFAULTS)
}

pub(super) fn try_with(abc: &str, perf: &str, defaults: &str) -> Result<Score, Diagnostics> {
    try_limited(abc, perf, defaults, &Limits::DEFAULT)
}

pub(super) fn try_limited(
    abc: &str,
    perf: &str,
    defaults: &str,
    limits: &Limits,
) -> Result<Score, Diagnostics> {
    try_compiled(abc, perf, defaults, limits).map(|c| c.score)
}

/// The score with the compile's report.
pub(super) fn try_compiled(
    abc: &str,
    perf: &str,
    defaults: &str,
    limits: &Limits,
) -> Result<Compiled, Diagnostics> {
    let p: Performance = toml::from_str(perf).expect("the performance is toml");
    let d: Defaults = toml::from_str(defaults).expect("the defaults are toml");
    compile_piece(&Sources::new(abc, perf, defaults), &p, &d, limits)
}

/// A piece of the game's (`assets/music/`): its file's `[score]` half, the score's performance
/// (the game's loader reads the file whole, with its `[play]`).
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

pub(super) fn piece(abc: &str, perf: &str) -> Score {
    compiled(abc, perf).score
}

pub(super) fn compiled(abc: &str, perf: &str) -> Compiled {
    match try_compiled(abc, perf, DEFAULTS, &Limits::DEFAULT) {
        Ok(c) => c,
        Err(e) => panic!("{}", e.first()),
    }
}

pub(super) fn t(n: i64, d: i64) -> Time {
    Time::new(n, d).expect("a time")
}

/// dB in tenths, as fixed point: `db(-33)` is -3.3 dB.
pub(super) fn db(tenths: i32) -> Fixed {
    Fixed::nearest(t(i64::from(tenths), 10)).expect("fits")
}

/// A written length times the default gate, `[gate].default = "23/25"`.
fn gated(written: Time) -> Time {
    written.checked_scale(23, 25).expect("fits")
}

const ONE_VOICE: &str = "[[voice]]\nid = \"1\"\n";

/// (onset, length, MIDI pitch, gain) of each note, in order.
fn events(s: &Score) -> Vec<(Time, Time, i32, Fixed)> {
    s.notes
        .iter()
        .map(|n| (n.onset, n.length, n.pitch.0 >> 16, n.gain))
        .collect()
}

#[test]
fn plain_notes_take_the_default_gate_and_the_start_dynamic() {
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nL:1/4\nQ:1/4=60\nK:C\nCDE z|\n",
        ONE_VOICE,
    );
    let q = t(1, 4);
    let mf = db(-60);
    assert_eq!(
        events(&s),
        vec![
            (Time::ZERO, gated(q), 60, mf),
            (q, gated(q), 62, mf),
            (t(1, 2), gated(q), 64, mf),
        ]
    );
    assert_eq!(gated(q), t(23, 100));
    assert_eq!(
        s.notes
            .iter()
            .map(|n| (n.id, n.channel))
            .collect::<Vec<_>>(),
        vec![(0, 0), (1, 0), (2, 0)]
    );
    // Q:1/4=60: a whole note is 4 seconds; the grid holds the gated ends.
    assert_eq!(s.tempo.grid, 100);
    assert_eq!(s.tempo.base, 1);
    assert_eq!(s.tempo.segments, vec![Segment { from: 0, period: 4 }]);
    assert_eq!(s.length, Time::WHOLE);
    assert_eq!(s.channels[0].gain, Fixed::ZERO);
    assert_eq!(s.looped, None);
    assert!(s.note_ramps.is_empty() && s.channel_ramps.is_empty());
}

#[test]
fn the_wire_view_pairs_every_note_on_with_its_off() {
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nL:1/4\nQ:1/4=60\nK:C\nCDE z|\n",
        ONE_VOICE,
    );
    let q = t(1, 4);
    assert_eq!(
        s.wire(),
        vec![
            (Time::ZERO, WireEvent::Tempo { period: t(4, 1) }),
            (Time::ZERO, WireEvent::NoteOn { note: 0 }),
            (gated(q), WireEvent::NoteOff { note: 0 }),
            (q, WireEvent::NoteOn { note: 1 }),
            (
                q.checked_add(gated(q)).expect("fits"),
                WireEvent::NoteOff { note: 1 }
            ),
            (t(1, 2), WireEvent::NoteOn { note: 2 }),
            (
                t(1, 2).checked_add(gated(q)).expect("fits"),
                WireEvent::NoteOff { note: 2 }
            ),
        ]
    );
}

#[test]
fn dynamics_accents_and_sfz_set_the_gains() {
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=120\nK:C\n!p!C D !f!E !sfz!F|!accent!G2 !mp!z2|A4|\n",
        ONE_VOICE,
    );
    let gains: Vec<Fixed> = s.notes.iter().map(|n| n.gain).collect();
    assert_eq!(
        gains,
        vec![
            db(-130),
            db(-130),
            db(-33),
            // sfz: 6 dB over f on its note, then back.
            Fixed(-216_269 + 393_216),
            // An accent: 3 dB over f.
            Fixed(-216_269 + 196_608),
            // A dynamic on a rest is the voice's from there: mp, 40 log10(75 / 127) =
            // -9.1497..., rounded to a tenth (#2431).
            db(-91),
        ]
    );
}

#[test]
fn articulations_and_slurs_set_the_gates() {
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/8\nQ:1/4=60\nK:C\n.C D !tenuto!E !wedge!F (G A) B c|\n",
        ONE_VOICE,
    );
    let e = t(1, 8);
    let lengths: Vec<Time> = s.notes.iter().map(|n| n.length).collect();
    assert_eq!(
        lengths,
        vec![
            t(1, 16), // staccato: a half
            gated(e), // the default
            e,        // tenuto: whole
            t(1, 32), // wedge: a quarter
            e,        // a slur goes on past it
            gated(e), // the slur's last note takes its own gate
            gated(e),
            gated(e),
        ]
    );
}

#[test]
fn a_voice_gate_is_over_the_default_and_under_the_marks() {
    let perf = "[[voice]]\nid = \"1\"\ngate = \"1/2\"\n";
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:3/4\nL:1/4\nQ:1/4=60\nK:C\nC (D E)|\n",
        perf,
    );
    let lengths: Vec<Time> = s.notes.iter().map(|n| n.length).collect();
    assert_eq!(lengths, vec![t(1, 8), t(1, 4), t(1, 8)]);
}

#[test]
fn nested_slurs_join_every_note_one_of_them_goes_on_past() {
    // A bow slur's last note under a phrase slur is joined; only the last under every slur
    // takes its own gate. (x) ends one slur and begins the next: joined.
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/8\nQ:1/4=60\nK:C\n((CD)(EF)) (G(A)B) z|\n",
        ONE_VOICE,
    );
    let e = t(1, 8);
    let lengths: Vec<Time> = s.notes.iter().map(|n| n.length).collect();
    assert_eq!(lengths, vec![e, e, e, gated(e), e, e, gated(e)]);
}

#[test]
fn a_tied_note_takes_the_slur_where_it_ends() {
    // The slur ends on the tie's second half: the joined note is the slur's last, so it takes
    // its own gate, though the slur went on past its first half.
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\n(C2-|C2)|D2|\n",
        ONE_VOICE,
    );
    assert_eq!(s.notes[0].length, gated(Time::WHOLE));
    // And a slur that goes on past the tie's end joins it.
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\n(C2-|C2|D2)|\n",
        ONE_VOICE,
    );
    assert_eq!(s.notes[0].length, Time::WHOLE);
    assert_eq!(s.notes[1].length, gated(t(1, 2)));
}

#[test]
fn a_breath_cuts_the_note_before_it() {
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\nC !breath!D E2|\n",
        ONE_VOICE,
    );
    // 1/4 − 1/16 is shorter than the gate's 1/4 × 23/25.
    assert_eq!(s.notes[0].length, t(3, 16));
    assert_eq!(s.notes[1].length, gated(t(1, 4)));
    // Under a staccato the gate cut more, and stands.
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n.C !breath!D E2|\n",
        ONE_VOICE,
    );
    assert_eq!(s.notes[0].length, t(1, 8));
}

#[test]
fn a_hairpin_between_two_marks_joins_them() {
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n!p!C !<(!D E!<)! !f!F|\n",
        ONE_VOICE,
    );
    let (p, f) = (db(-130), db(-33));
    let gains: Vec<Fixed> = s.notes.iter().map(|n| n.gain).collect();
    // E is half way from D's onset to the f.
    assert_eq!(gains, vec![p, p, Fixed(-534_118), f]);
    // D, on which the hairpin starts, is held across it: a ramp to the line's value at its
    // sounding end, 12/25 (23/50 of the way: -851968 + 635699 × 23/50 = -559546.46, half up
    // -559546). E starts under it: its onset's gain, and no ramp (design §6.2).
    assert_eq!(
        s.note_ramps,
        vec![NoteRamp {
            note: 1,
            param: NoteParam::Gain,
            from: t(1, 4),
            to: t(12, 25),
            start: Fixed::ZERO,
            end: Fixed(292_422),
        }]
    );
}

#[test]
fn a_note_sounding_into_a_hairpin_from_before_follows_it() {
    // A whole note in one layer, the hairpin in the other: the note started before the hairpin
    // and is held across it, so it ramps over the hairpin (1/4 to the f at 3/4) by the line's
    // whole rise, 635699. D, where it starts, ramps to 12/25 as above; E starts under it.
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n!p!C4 & z !<(!D E!<)! !f!F|\n",
        ONE_VOICE,
    );
    assert_eq!(
        s.note_ramps,
        vec![
            NoteRamp {
                note: 0,
                param: NoteParam::Gain,
                from: t(1, 4),
                to: t(3, 4),
                start: Fixed::ZERO,
                end: Fixed(635_699),
            },
            NoteRamp {
                note: 1,
                param: NoteParam::Gain,
                from: t(1, 4),
                to: t(12, 25),
                start: Fixed::ZERO,
                end: Fixed(292_422),
            },
        ]
    );
}

#[test]
fn a_hairpin_with_no_mark_at_its_end_moves_by_the_default() {
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n!mf!C !>(!D E!>)! F|G4|\n",
        ONE_VOICE,
    );
    let gains: Vec<Fixed> = s.notes.iter().map(|n| n.gain).collect();
    // From -6 at D's onset to -12 at E's end, which then holds. Only D, where it starts, is
    // held across it: -393216 × 23/50 = -180879.36, half up -180879.
    assert_eq!(gains, vec![db(-60), db(-60), db(-90), db(-120), db(-120)]);
    assert_eq!(s.note_ramps.len(), 1);
    assert_eq!(
        (s.note_ramps[0].note, s.note_ramps[0].end),
        (1, Fixed(-180_879))
    );
}

#[test]
fn a_note_held_across_a_hairpin_swells() {
    // The Vorspiel's horns: the wedge starts on a held note and ends after it.
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n!p!!<(!C4!<)!|\n",
        ONE_VOICE,
    );
    assert_eq!(s.notes[0].gain, db(-130));
    assert_eq!(
        s.note_ramps,
        vec![NoteRamp {
            note: 0,
            param: NoteParam::Gain,
            from: Time::ZERO,
            to: gated(Time::WHOLE),
            start: Fixed::ZERO,
            // 393216 × 23/25 = 361758.72 over -851968, half up: -490209.28 → -490209.
            end: Fixed(361_759),
        }]
    );
}

#[test]
fn an_expression_holds_until_its_voice_marks_a_dynamic() {
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nV:A\n!p!C D|E F|!f!G A|\nV:B\nC, D,|E, F,|G, A,|\n";
    let perf = "[[voice]]\nid = \"A\"\n[[voice]]\nid = \"B\"\n\
                [[expression]]\nword = \"sehr zart\"\nat = \"2\"\nvoices = [\"A\", \"B\"]\n\
                gain = -4.0\ngate = 1\n";
    let c = compiled(abc, perf);
    let s = &c.score;
    let by_voice = |c: u16| -> Vec<(Time, Fixed)> {
        s.notes
            .iter()
            .filter(|n| n.channel == c)
            .map(|n| (n.length, n.gain))
            .collect()
    };
    let (q, gq) = (t(1, 4), gated(t(1, 4)));
    assert_eq!(
        by_voice(0),
        vec![
            (gq, db(-130)),
            (gq, db(-130)),
            (q, db(-170)),
            (q, db(-170)),
            (gq, db(-33)),
            (gq, db(-33)),
        ]
    );
    // B marks no dynamic: the expression holds to the end.
    assert_eq!(
        by_voice(1),
        vec![
            (gq, db(-60)),
            (gq, db(-60)),
            (q, db(-100)),
            (q, db(-100)),
            (q, db(-100)),
            (q, db(-100)),
        ]
    );
    assert_eq!(c.report.expressions.len(), 1);
    assert_eq!(c.report.expressions[0].notes, 6);
    assert_eq!(c.report.expressions[0].voices, vec!["A", "B"]);
}

#[test]
fn lanes_add_up_into_ramps_over_the_whole_piece() {
    let perf = format!(
        "{ONE_VOICE}pan = 0.25\n\
         [[lane]]\nvoices = \"all\"\nparam = \"gain\"\npoints = [{{ at = \"1\", value = 0.0 }}, \
         {{ at = \"2\", value = -6.0 }}, {{ at = \"2\", value = -12.0 }}, {{ at = \"end\", value = -12.0 }}]\n\
         [[lane]]\nvoices = [\"1\"]\nparam = \"gain\"\npoints = [{{ at = \"1:2\", value = -2.0 }}]\n\
         [[lane]]\nvoices = \"all\"\nparam = \"pan\"\npoints = [{{ at = \"1\", value = -0.5 }}, \
         {{ at = \"end\", value = 0.5 }}]\n"
    );
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nC D|E F|\n",
        &perf,
    );
    let ramp = |param, from, to, start, end| ChannelRamp {
        channel: 0,
        param,
        from,
        to,
        start,
        end,
    };
    let half = Fixed(32768);
    assert_eq!(
        s.channel_ramps,
        vec![
            ramp(ChanParam::Gain, Time::ZERO, t(1, 4), db(-20), db(-50)),
            ramp(ChanParam::Gain, t(1, 4), t(1, 2), db(-50), db(-80)),
            ramp(ChanParam::Gain, t(1, 2), Time::WHOLE, db(-140), db(-140)),
            ramp(
                ChanParam::Pan,
                Time::ZERO,
                Time::WHOLE,
                Fixed(-half.0),
                half
            ),
        ]
    );
    assert_eq!(s.channels[0].pan, Fixed(16384));
}

#[test]
fn a_tempo_table_replaces_every_q_of_the_score() {
    let c = compiled(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nC D|[Q:1/4=120] E F|\n",
        &format!("{ONE_VOICE}[tempo]\nbeat = \"1/4\"\nbpm = 90\n"),
    );
    let s = &c.score;
    // 60 / (1/4 × 90) = 8/3 seconds a whole note, over the whole piece.
    assert_eq!(s.tempo.base, 3);
    assert_eq!(s.tempo.segments, vec![Segment { from: 0, period: 8 }]);
    assert_eq!(c.report.replaced.len(), 2);
    assert_eq!(c.report.replaced[1].at, t(1, 2));
    // Without it, the score's two.
    let c = compiled(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nC D|[Q:1/4=120] E F|\n",
        ONE_VOICE,
    );
    let s = &c.score;
    let half = s.tempo.ticks(t(1, 2)).expect("on the grid");
    assert_eq!(
        s.tempo.segments,
        vec![
            Segment { from: 0, period: 4 },
            Segment {
                from: half,
                period: 2
            }
        ]
    );
    assert!(c.report.replaced.is_empty());
}

#[test]
fn a_fermata_slows_its_stretch_for_every_voice() {
    let abc = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\nV:1\nC !fermata!D E F|\nV:2\nC, !fermata!z E, F,|\n";
    let perf = "[[voice]]\nid = \"1\"\n[[voice]]\nid = \"2\"\n";
    let s = piece(abc, perf);
    let at = |x: Time| s.tempo.ticks(x).expect("on the grid");
    // The two marks hold one stretch: one fermata, twice as slow.
    assert_eq!(
        s.tempo.segments,
        vec![
            Segment { from: 0, period: 4 },
            Segment {
                from: at(t(1, 4)),
                period: 8
            },
            Segment {
                from: at(t(1, 2)),
                period: 4
            },
        ]
    );
    let end = s.tempo.seconds(s.tempo.end).expect("fits");
    assert_eq!(end.num, 5 * end.den);
}

#[test]
fn the_worked_example_of_the_tempo_map_from_the_files() {
    // Design §7.3: 136 bars of 6/8 at Q:3/8=60, a ramp from bar 125 to the end to 52, in
    // eighths.
    let mut abc = String::from("%abc-2.1\nX:1\nT:t\nM:6/8\nL:1/8\nQ:3/8=60\nK:C\n");
    for _ in 0..136 {
        abc.push_str("C6|");
    }
    abc.push('\n');
    let perf = format!(
        "{ONE_VOICE}[[tempo.ramp]]\nfrom = \"125\"\nto = \"end\"\nbpm = 52\nstep = \"1/8\"\n"
    );
    let s = piece(&abc, &perf);
    assert_eq!(s.tempo.base, 351);
    let seconds = |x: Time| {
        let u = s.tempo.seconds_at(x).expect("fits");
        Time::new(
            i64::try_from(u.num).expect("fits"),
            i64::try_from(u.den).expect("fits"),
        )
        .expect("a time")
    };
    assert_eq!(seconds(Time::whole(93)), Time::whole(248));
    assert_eq!(seconds(s.length), t(10681, 39));
    assert_eq!(
        seconds(s.length).checked_sub(Time::whole(248)),
        Some(t(1009, 39))
    );
    assert_eq!(s.length, Time::whole(102));
}

#[test]
fn a_loop_after_a_pickup_has_a_lead() {
    let perf = format!("{ONE_VOICE}[loop]\nfrom = \"1\"\nrest = \"1/2\"\n");
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nG|C D|E F|\n",
        &perf,
    );
    assert_eq!(
        s.looped,
        Some(Loop {
            from: t(1, 4),
            rest: t(1, 2)
        })
    );
    // One pass: from bar 1 to the end (1 whole note, 4 s), and the rest.
    let pass = s.pass_seconds().expect("a loop");
    assert_eq!(pass.num * 2, 9 * pass.den);
    // From the start: no lead.
    let perf = format!("{ONE_VOICE}[loop]\nfrom = \"0\"\nrest = 4\n");
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nG|C D|E F|\n",
        &perf,
    );
    assert_eq!(s.looped.map(|l| l.from), Some(Time::ZERO));
}

#[test]
fn a_chord_of_unequal_notes_gates_each_note() {
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:3/4\nL:1/4\nQ:1/4=60\nK:C\n[CE2] D z|\n",
        ONE_VOICE,
    );
    assert_eq!(
        events(&s),
        vec![
            (Time::ZERO, gated(t(1, 4)), 60, db(-60)),
            (Time::ZERO, gated(t(1, 2)), 64, db(-60)),
            (t(1, 4), gated(t(1, 4)), 62, db(-60)),
        ]
    );
}

#[test]
fn notes_are_ordered_by_onset_channel_and_pitch() {
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nV:A\nE G|\nV:B\n[CE] D|\n";
    let perf = "[[voice]]\nid = \"A\"\n[[voice]]\nid = \"B\"\n";
    let s = piece(abc, perf);
    let order: Vec<(u32, u16, i32)> = s
        .notes
        .iter()
        .map(|n| (n.id, n.channel, n.pitch.0 >> 16))
        .collect();
    assert_eq!(
        order,
        vec![(0, 0, 64), (1, 1, 60), (2, 1, 64), (3, 0, 67), (4, 1, 62)]
    );
}

#[test]
fn a_dynamic_in_an_overlay_is_its_voices() {
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nC2 & !p!E2|G2|\n",
        ONE_VOICE,
    );
    let gains: Vec<Fixed> = s.notes.iter().map(|n| n.gain).collect();
    assert_eq!(gains, vec![db(-130), db(-130), db(-130)]);
}

#[test]
fn a_piece_restates_a_default() {
    let perf =
        format!("{ONE_VOICE}[dynamics]\nstart = \"p\"\nmf = -7.0\n[gate]\ndefault = \"1/2\"\n");
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nC !mf!D|\n",
        &perf,
    );
    assert_eq!(
        events(&s),
        vec![
            (Time::ZERO, t(1, 8), 60, db(-130)),
            (t(1, 4), t(1, 8), 62, db(-70)),
        ]
    );
}

#[test]
fn channels_carry_their_voice_entries() {
    let perf = "[piece]\ngain = -1.5\n[[voice]]\nid = \"1\"\npan = -0.2\n\
                gain = -3.0\nplayers = 6\ngm = 60\n";
    let all = compiled("%abc-2.1\nX:1\nT:t\nL:1/4\nQ:1/4=60\nK:C\nC|\n", perf);
    let s = &all.score;
    let c = &s.channels[0];
    assert_eq!(
        (c.pan, c.gain, c.players, c.gm),
        (Fixed(-13107), db(-30), 6, Some(60))
    );
    assert_eq!(s.gain, db(-15));
    assert_eq!(all.report.tune, 1);
}

#[test]
fn the_query_answers_by_onset_half_open() {
    let s = piece(
        "%abc-2.1\nX:1\nT:t\nL:1/4\nQ:1/4=60\nK:C\nCDEF|\n",
        ONE_VOICE,
    );
    let mut out = Vec::new();
    s.query(t(1, 4), t(3, 4), &mut out);
    assert_eq!(out.iter().map(|n| n.id).collect::<Vec<_>>(), vec![1, 2]);
    out.clear();
    s.query(t(3, 4), t(3, 4), &mut out);
    assert!(out.is_empty());
    let first: &Note = &s.notes[0];
    s.query(Time::ZERO, t(1, 8), &mut out);
    assert_eq!(out, vec![*first]);
}

#[test]
fn the_dump_reads_as_the_list() {
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nV:A\nG|!p!C !<(!D!<)!|!f!E F|\nV:B\nz|C, D,|E, F,|\n";
    let perf = "[[voice]]\nid = \"A\"\npan = 0.15\n[[voice]]\nid = \"B\"\n\
                gain = -3.0\nplayers = 4\ngm = 44\n\
                [[lane]]\nvoices = [\"B\"]\nparam = \"gain\"\npoints = [{ at = \"2\", value = 0.0 }, { at = \"end\", value = -60.0 }]\n\
                [[expression]]\nword = \"sehr zart\"\nat = \"2\"\nvoices = [\"B\"]\ngain = -4.0\n\
                [loop]\nfrom = \"1\"\nrest = 4\n";
    let s = compiled(abc, perf);
    insta::assert_snapshot!(crate::dump::score(&s, "fixture", abc));
}

#[test]
fn the_dump_names_the_parsers_warnings() {
    // Q:120 is deprecated (the standard's §3.1.8): read and played, with a warning.
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:120\nK:C\nC D|\n";
    let s = compiled(abc, ONE_VOICE);
    assert_eq!(s.report.warnings.len(), 1);
    let dump = crate::dump::score(&s, "fixture", abc);
    let warnings: Vec<&str> = dump.lines().filter(|l| l.starts_with("warning")).collect();
    assert_eq!(warnings.len(), 1, "{dump}");
    assert!(warnings[0].starts_with("warning 6:"), "{dump}");
}

#[test]
fn the_vorspiel_performs() {
    // The transcription with a stand-in performance: an entry for every voice, the loop from
    // the start (M4b writes the real one). Its compile time is measured in the PR (design §17).
    let abc = include_str!("../../../../assets/music/rheingold_vorspiel.abc");
    let parsed = crate::abc::parse(abc).expect("the Vorspiel parses");
    let timeline = crate::expand::expand(abc, &parsed.file, None, &Limits::DEFAULT)
        .expect("the Vorspiel expands");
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
    assert_eq!(s.tempo.grid, 1200);
    // Only the notes held across a hairpin ramp (design §6.2); the rest take their onset's gain.
    assert_eq!(s.note_ramps.len(), 39);
}

#[test]
fn the_death_music_performs_with_its_performance() {
    // The death scene's score (#2392) with the performance that sits beside it (M4b): looped
    // from bar 16 after the held close.
    let abc = include_str!("../../../../assets/music/wagner_death.abc");
    let file = include_str!("../../../../assets/music/wagner_death.toml");
    let parsed = crate::abc::parse(abc).expect("the death music parses");
    let timeline = crate::expand::expand(abc, &parsed.file, None, &Limits::DEFAULT)
        .expect("the death music expands");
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
    let abc = include_str!("../../../../assets/music/tavern_set.abc");
    let file = include_str!("../../../../assets/music/tavern_set.toml");
    let parsed = crate::abc::parse(abc).expect("the set parses");
    let timeline =
        crate::expand::expand(abc, &parsed.file, None, &Limits::DEFAULT).expect("the set expands");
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
    let grid = i64::try_from(s.tempo.grid).expect("a grid");
    let starts: Vec<Time> = s
        .tempo
        .segments
        .iter()
        .map(|seg| Time::new(i64::try_from(seg.from).expect("a time"), grid).expect("a time"))
        .collect();
    assert_eq!(starts, [Time::ZERO, estampie, at_salt]);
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
    let abc = include_str!("../../../../assets/music/rheingold_vorspiel.abc");
    let parsed = crate::abc::parse(abc).expect("the Vorspiel parses");
    let timeline = crate::expand::expand(abc, &parsed.file, None, &Limits::DEFAULT)
        .expect("the Vorspiel expands");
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
