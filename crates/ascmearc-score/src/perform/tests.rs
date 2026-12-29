//! The performance's hand fixtures (design §15.3): each a few bars, with its expected events
//! typed in as fractions and raw fixed point. The numbers that need more than a line of
//! arithmetic (a hairpin's value at a note's end) were computed apart from this code, with
//! Python's `fractions` and the rounding the design names (half up), and are written here.

use super::file::{Defaults, Performance};
use super::{Sources, compile_piece};
use crate::diagnostic::{Diagnostics, Severity};
use crate::expand::Limits;
use crate::fixed::Fixed;
use crate::report::Compiled;
use crate::score::{ChanParam, ChannelRamp, Loop, Note, NoteParam, NoteRamp, Score, WireEvent};
use crate::time::{Segment, Time};

/// [`Defaults::standard`] as a text, for the tests that take a field out of it or place an
/// error in it (`standard_tests.rs` holds the two equal).
pub(super) const DEFAULTS: &str = r#"[dynamics]
pppp = -25.1
ppp = -25.1
pp = -18.0
p = -13.0
mp = -9.1
mf = -6.0
f = -3.3
ff = -1.0
fff = 0.0
ffff = 0.0
start = "mf"
sfz = 6.0
accent = 3.0
hairpin = 6.0

[gate]
default = "23/25"
slur = 1
tenuto = 1
staccato = "1/2"
wedge = "1/4"
breath = "1/16"

[time]
fermata = 2

[grace]
length = "1/32"
acciaccatura = "1/64"
takes = "before"
most = "1/2"

[ornament]
trill = { step = "1/32", from = "main" }
mordent = { step = "1/32" }
pralltriller = { step = "1/32" }
turn = { step = "1/16" }
invertedturn = { step = "1/16" }
roll = { step = "1/16" }
arpeggio = { spread = "1/32" }
slide = { from = -2, over = "1/32" }
"#;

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
            // -9.1497..., rounded to a tenth.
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
            eased: false,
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
                eased: false,
            },
            NoteRamp {
                note: 1,
                param: NoteParam::Gain,
                from: t(1, 4),
                to: t(12, 25),
                start: Fixed::ZERO,
                end: Fixed(292_422),
                eased: false,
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

/// The gains of `music`'s notes, quarters in C.
fn gains(music: &str) -> Vec<Fixed> {
    let score = format!("%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n{music}|\n");
    let s = piece(&score, ONE_VOICE);
    s.notes.iter().map(|n| n.gain).collect()
}

#[test]
fn a_hairpin_with_no_mark_at_its_end_is_its_phrases_own() {
    let (mf, up, p) = (db(-60), db(0), db(-130));
    // To the next rest the level it reached holds, after it the last mark's.
    assert_eq!(
        gains("!mf!!<(!C!<)! D z2|E !<(!C!<)! D z|z D z2"),
        [mf, up, mf, mf, up, mf]
    );
    // A quarter's rest between two figures ends nothing.
    assert_eq!(gains("!mf!!<(!C!<)! z D z"), [mf, up]);
    // A rest under the hairpin is not one after it, and a mark after the rest holds.
    assert_eq!(gains("!mf!!<(!C z D!<)! E"), [mf, db(-20), up]);
    assert_eq!(gains("!mf!!<(!C!<)! D z2|!p!E z3"), [mf, up, p]);
    // One that began before the rest goes on from where the first came to.
    assert_eq!(gains("!mf!!<(!C!<)! !>(!D z E!>)!")[1], up);
    // Over the rest a swell goes on into the fall that begins there, but not into another swell.
    assert_eq!(gains("!mf!!<(!C!<)! z2 !>(!D!>)!|E z3"), [mf, up, mf]);
    assert_eq!(gains("!mf!!<(!C!<)! z2 !<(!D!<)!|E z3"), [mf, mf, up]);
    // The other layer still sounds: there is no rest.
    assert_eq!(gains("!mf!!<(!C!<)! z2 D & c4")[2], up);
}

#[test]
fn a_hairpin_goes_past_no_mark() {
    let (ff, fff, pp, ppp) = (db(-10), db(0), db(-180), db(-251));
    assert_eq!(gains("!ff!!<(!C!<)! D E F"), [ff, fff, fff, fff]);
    assert_eq!(
        gains("!pp!!>(!C!>)! !>(!D!>)! E F"),
        [pp, db(-240), ppp, ppp]
    );
    // The fall after a swell that the loudest mark cut short ends where the swell began.
    assert_eq!(gains("!ff!!<(!C!<)! !>(!D!>)! E F"), [ff, fff, ff, ff]);
}

#[test]
fn a_mark_after_a_hairpin_that_lies_the_other_way_is_sudden() {
    // A swell, then p: D and E swell by the default step, and F is p again. So it is before a
    // mark where it began, and before a louder one after a fall.
    for (first, hairpin, then) in [("p", "<", "p"), ("mf", "<", "p"), ("p", ">", "f")] {
        let gains = |then: &str| -> Vec<Fixed> {
            let s = piece(
                &format!(
                    "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n!{first}!C \
                     !{hairpin}(!D E!{hairpin})! {then}F|\n"
                ),
                ONE_VOICE,
            );
            s.notes.iter().map(|n| n.gain).collect()
        };
        let (free, sudden) = (gains(""), gains(&format!("!{then}!")));
        assert_eq!(free[..3], sudden[..3], "{first} {hairpin} {then}");
        assert_ne!(free[3], sudden[3], "{first} {hairpin} {then}");
    }
}

#[test]
fn hairpins_that_lead_a_voice_astray_warn() {
    let warnings = |music: &str| {
        let score = format!("%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n{music}|\n");
        compiled(&score, ONE_VOICE).report.warnings
    };
    // Two steps of 6 dB from the last mark, and the mark said again.
    let fall = "!>(!C D!>)!";
    let twice = warnings(&format!("!p!{fall} {fall}"));
    assert_eq!(twice.len(), 1, "{twice:?}");
    assert_eq!(twice[0].severity(), Severity::Warning);
    assert!(twice[0].message().contains("hairpins in a row add up"));
    assert_eq!(warnings(&format!("!p!{fall} !p!{fall}")), []);
    // A mark under a hairpin that lies the other way.
    let against = warnings("!f!!<(!C !p!D E!<)! F");
    assert_eq!(against.len(), 1, "{against:?}");
    assert!(against[0].message().contains("to its mark's"));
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
            eased: false,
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

/// The tone of each note that begins, by its onset.
fn tones(s: &Score) -> Vec<(Time, Option<&str>)> {
    let of = |n: &Note| {
        let marked = s.marks_of(n.id).iter().find(|m| m.at == n.onset);
        let tone = marked.and_then(|m| m.tone);
        (
            n.onset,
            tone.map(|tone| s.tones[usize::from(tone)].as_str()),
        )
    };
    s.notes.iter().map(of).collect()
}

#[test]
fn a_tone_holds_past_a_dynamic_and_begins_with_a_note() {
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nV:A\nC D-|D !f!F|G A|\n";
    let mute = |at: &str, tone: &str| {
        format!(
            "[[expression]]\nword = \"D\"\nat = \"{at}\"\nvoices = [\"A\"]\ntone = \"{tone}\"\n"
        )
    };
    let perf = format!(
        "[[voice]]\nid = \"A\"\n{}{}",
        mute("2", "muted"),
        mute("3:2", "open")
    );
    let c = compiled(abc, &perf);
    // The D held over the bar line keeps the tone that it began with.
    assert_eq!(
        tones(&c.score),
        [
            (t(0, 1), None),
            (t(1, 4), None),
            (t(3, 4), Some("muted")),
            (t(1, 1), Some("muted")),
            (t(5, 4), None),
        ]
    );
    assert_eq!(c.report.expressions[0].notes, 2);
    let said: Vec<_> = c.report.expressions.iter().map(|e| &e.tone).collect();
    assert_eq!(said, [&Some("muted".into()), &Some("open".into())]);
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
fn an_overlay_leaves_its_voices_hairpin_and_slur_whole() {
    let head = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n";
    // The overlay's C is held across the hairpin, C to E: it ramps by the default 6 dB.
    let s = piece(&format!("{head}!<(!C D E !<)!F & C,4|\n"), ONE_VOICE);
    let held: Vec<&NoteRamp> = s.note_ramps.iter().filter(|r| r.note == 0).collect();
    assert_eq!(held.len(), 1);
    assert_eq!((held[0].from, held[0].to), (Time::ZERO, t(3, 4)));
    assert_eq!(held[0].end, db(60));
    // The slur's gate is on the notes under it alone.
    let s = piece(&format!("{head}(C D E F) & C,4|\n"), ONE_VOICE);
    let lengths: Vec<Time> = s.notes.iter().map(|n| n.length).collect();
    let q = t(1, 4);
    assert_eq!(lengths, vec![gated(t(1, 1)), q, q, q, gated(q)]);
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
fn the_dump_names_the_parsers_and_the_expanders_warnings() {
    // Q:120 is deprecated (the standard's §3.1.8): read and played, with a warning. So is, in a
    // file with no version line, the bar that does not add up.
    let abc = "%abc\nX:1\nT:t\nM:2/4\nL:1/4\nQ:120\nK:C\nC D|\nC|\nC D|\n";
    let s = compiled(abc, ONE_VOICE);
    assert_eq!(s.report.warnings.len(), 2);
    let dump = crate::dump::score(&s, "fixture", abc);
    let warnings: Vec<&str> = dump.lines().filter(|l| l.starts_with("warning")).collect();
    assert_eq!(warnings.len(), 2, "{dump}");
    assert!(warnings[0].starts_with("warning 6:"), "{dump}");
    assert!(warnings[1].starts_with("warning 9:"), "{dump}");
}
