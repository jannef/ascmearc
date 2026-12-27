//! Each refusal of the performance (design §6.1's list, §6.3, §7.4), by a fixture that names
//! its file and line.

use super::file::Performance;
use super::tests::{DEFAULTS, try_limited, try_piece, try_with};
use crate::diagnostic::{Diagnostic, Origin};
use crate::expand::Limits;

const ABC: &str = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nG|C D|E F|]\n";

const VOICE: &str = "[[voice]]\nid = \"1\"\n";

fn error(abc: &str, perf: &str) -> Diagnostic {
    match try_piece(abc, perf) {
        Ok(_) => panic!("accepted:\n{perf}"),
        Err(mut e) => e.errors.remove(0),
    }
}

/// An error of the performance file on `line`, whose message holds `words`.
#[track_caller]
fn in_performance(perf: &str, line: u32, words: &str) {
    in_performance_of(ABC, perf, line, words);
}

#[track_caller]
fn in_performance_of(abc: &str, perf: &str, line: u32, words: &str) {
    match error(abc, perf) {
        p if p.origin == Origin::Performance => {
            assert_eq!(p.line, line, "{}", p.message);
            assert!(p.message.contains(words), "{}", p.message);
        }
        other => panic!("not the performance's: {other}"),
    }
}

/// An error of the score on `line`, whose message holds `words`.
#[track_caller]
fn in_score(abc: &str, perf: &str, line: u32, words: &str) {
    match error(abc, perf) {
        d if d.origin == Origin::Score => {
            assert_eq!(d.line, line, "{d}");
            assert!(d.message.contains(words), "{d}");
        }
        other => panic!("not the score's: {other}"),
    }
}

#[test]
fn every_voice_has_one_entry_and_every_entry_a_voice() {
    in_performance(
        "[[voice]]\nid = \"1\"\n[[voice]]\nid = \"Vl\"\n",
        4,
        "no voice \"Vl\"",
    );
    in_performance(
        "[[voice]]\nid = \"1\"\n[[voice]]\nid = \"1\"\n",
        4,
        "second [[voice]]",
    );
    // A voice with no entry is placed in the score: at its first bar when the score has no
    // V:, else at the V: field that first names it, in the header or the body.
    in_score(
        ABC,
        "[piece]\ngain = 0.0\n",
        8,
        "voice \"1\" has no [[voice]]",
    );
    let only_a = "[[voice]]\nid = \"A\"\n";
    in_score(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nV:A\nV:B\nK:C\nV:A\nC D|\nV:B\nE F|\n",
        only_a,
        8,
        "voice \"B\" has no [[voice]]",
    );
    in_score(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nV:A\nC D|\nV:B\nE F|\n",
        only_a,
        10,
        "voice \"B\" has no [[voice]]",
    );
}

#[test]
fn voice_numbers_have_ranges() {
    in_performance(&format!("{VOICE}pan = 1.5\n"), 3, "outside -1.00 to 1.00");
    in_performance(
        &format!("{VOICE}gain = 13.0\n"),
        3,
        "[[voice]].gain is 13.00",
    );
    in_performance(&format!("{VOICE}gate = 0\n"), 3, "outside above 0 to 1");
    in_performance(
        &format!("{VOICE}gate = \"5/4\"\n"),
        3,
        "outside above 0 to 1",
    );
    in_performance(&format!("{VOICE}players = 33\n"), 3, "outside 1 to 32");
    in_performance(&format!("{VOICE}players = 0\n"), 3, "outside 1 to 32");
    in_performance(&format!("{VOICE}gm = 128\n"), 3, "outside 0 to 127");
    in_performance(
        &format!("[piece]\ngain = -30.0\n{VOICE}"),
        2,
        "[piece].gain is -30.00",
    );
}

#[test]
fn positions_must_be_in_the_score() {
    let lane = |at: &str| {
        format!(
            "{VOICE}[[lane]]\nvoices = \"all\"\nparam = \"gain\"\npoints = [\n  {{ at = \"1\", value = 0.0 }},\n  {{ at = \"{at}\", value = -6.0 }},\n]\n"
        )
    };
    in_performance(&lane("3"), 8, "the score has no bar 3");
    in_performance(&lane("1:3"), 8, "beat 3 is past it");
    in_performance(&lane("1:2+1/2+"), 8, "is not a position");
    in_performance(&lane("2@2"), 8, "no pass 2");
    in_performance(&lane("1:1+3/2"), 8, "below 1");
}

#[test]
fn a_repeated_bar_names_its_pass_where_one_time_is_meant() {
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\n|:C D:|E F|]\n";
    in_performance_of(
        abc,
        &format!("{VOICE}[loop]\nfrom = \"1\"\nrest = 0\n"),
        4,
        "name the pass, as \"1@1\"",
    );
    // A lane may mean every pass: each pass of the repeat falls from 0 to -6 dB.
    let perf = format!(
        "{VOICE}[[lane]]\nvoices = \"all\"\nparam = \"gain\"\npoints = [{{ at = \"1\", value = 0.0 }}, {{ at = \"1:2\", value = -6.0 }}]\n"
    );
    let s = try_piece(abc, &perf).expect("every pass");
    let ramps: Vec<String> = s
        .channel_ramps
        .iter()
        .map(|r| format!("{}..{} {} {}", r.from, r.to, r.start, r.end))
        .collect();
    assert_eq!(
        ramps,
        [
            "0..1/4 0.00 -6.00",
            "1/4..1/2 -6.00 0.00",
            "1/2..3/4 0.00 -6.00",
            "3/4..3/2 -6.00 -6.00",
        ]
    );
}

#[test]
fn lanes_rise_and_name_a_param() {
    in_performance(
        &format!(
            "{VOICE}[[lane]]\nvoices = \"all\"\nparam = \"gain\"\npoints = [\n  {{ at = \"2\", value = 0.0 }},\n  {{ at = \"1\", value = -6.0 }},\n]\n"
        ),
        8,
        "must rise in time",
    );
    in_performance(
        &format!("{VOICE}[[lane]]\nvoices = \"all\"\nparam = \"cutoff\"\npoints = []\n"),
        5,
        "\"gain\" or \"pan\"",
    );
    in_performance(
        &format!("{VOICE}[[lane]]\nvoices = \"all\"\nparam = \"gain\"\npoints = []\n"),
        3,
        "no points",
    );
    in_performance(
        &format!("{VOICE}[[lane]]\nvoices = [\"Hr1\"]\nparam = \"gain\"\npoints = []\n"),
        4,
        "no voice \"Hr1\"",
    );
    in_performance(
        &format!("{VOICE}[[lane]]\nvoices = \"every\"\nparam = \"gain\"\npoints = []\n"),
        4,
        "write \"all\"",
    );
    // A pan lane may not take its voice past the side.
    in_performance(
        &format!(
            "{VOICE}pan = 0.5\n[[lane]]\nvoices = \"all\"\nparam = \"pan\"\npoints = [{{ at = \"end\", value = 0.75 }}]\n"
        ),
        4,
        "add up past -1 to 1",
    );
}

#[test]
fn a_lane_point_off_the_grid_is_refused_at_the_point() {
    // 65521 and 65519 are primes: the points' times have denominators 4 × 65521 and
    // 4 × 65519, whose lcm passes 2^32, so the second point is refused, on its own line.
    in_performance(
        &format!(
            "{VOICE}[[lane]]\nvoices = \"all\"\nparam = \"gain\"\npoints = [\n\
             {{ at = \"1:1+1/65521\", value = 0.0 }},\n\
             {{ at = \"1:1+1/65519\", value = -1.0 }},\n]\n"
        ),
        8,
        "this lane point takes the piece's times past",
    );
}

#[test]
fn a_piece_too_long_without_a_loop_is_refused_at_its_tempo() {
    // Five whole notes at 30720 seconds each (a 1/512 beat once a minute) is 153600 s, past
    // 2^17 = 131072. With no [loop], the place is the tempo that sets the length: the
    // [tempo]'s bpm when it gives one, else the score's Q:.
    let abc = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/1\nK:C\nC|C|C|C|C|]\n";
    in_performance_of(
        abc,
        &format!("{VOICE}[tempo]\nbeat = \"1/512\"\nbpm = 1\n"),
        5,
        "past 2^17 seconds",
    );
    let abc = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/1\nQ:1/512=1\nK:C\nC|C|C|C|C|]\n";
    in_score(abc, VOICE, 6, "past 2^17 seconds");
    // With a loop, at the loop, whose rest counts too.
    in_performance_of(
        abc,
        &format!("{VOICE}[loop]\nfrom = \"1\"\nrest = 0\n"),
        3,
        "past 2^17 seconds",
    );
}

#[test]
fn ramps_lie_after_their_start_and_divide_their_span() {
    let ramp = |from: &str, to: &str, step: &str| {
        format!(
            "{VOICE}[[tempo.ramp]]\nfrom = \"{from}\"\nto = \"{to}\"\nbpm = 50\nstep = \"{step}\"\n"
        )
    };
    in_performance(&ramp("2", "1", "1/4"), 5, "not after its start");
    in_performance(&ramp("1", "end", "3/8"), 3, "does not divide its span");
    in_performance(&ramp("1", "end", "0"), 7, "step must be above 0");
    in_performance(
        &format!(
            "{}[[tempo.ramp]]\nfrom = \"1:2\"\nto = \"2:2\"\nbpm = 40\nstep = \"1/4\"\n",
            ramp("1", "2", "1/4")
        ),
        8,
        "overlaps ramp 1",
    );
}

#[test]
fn tempo_numbers_are_exact() {
    let perf = format!("{VOICE}[tempo]\nbeat = \"1/4\"\nbpm = 60.5\n");
    let err = toml::from_str::<Performance>(&perf).expect_err("a decimal reaches time");
    let text = err.to_string();
    assert!(text.contains("line 5"), "{text}");
    assert!(text.contains("never a decimal"), "{text}");
    // So are a grace's and an ornament's lengths.
    for perf in [
        format!("{VOICE}[grace]\nlength = 0.03125\n"),
        format!("{VOICE}[ornament]\ntrill = {{ step = 0.03125 }}\n"),
    ] {
        let err = toml::from_str::<Performance>(&perf).expect_err("a decimal reaches time");
        assert!(err.to_string().contains("never a decimal"), "{err}");
    }
    in_performance(
        &format!("{VOICE}[tempo]\nbeat = \"1/4\"\n"),
        3,
        "a beat and a bpm",
    );
    in_performance(
        &format!("{VOICE}[tempo]\nbeat = \"1/4\"\nbpm = 0\n"),
        5,
        "above 0",
    );
}

#[test]
fn unknown_fields_are_errors() {
    for perf in [
        format!("{VOICE}colour = \"red\"\n"),
        format!("{VOICE}[piece]\ntempo = 1\n"),
        format!("{VOICE}[gate]\nlegato = 1.0\n"),
        format!("{VOICE}[sauce]\n"),
        format!("{VOICE}[grace]\nslash = 1\n"),
        format!("{VOICE}[ornament]\nmordent = {{ step = \"1/32\", from = \"main\" }}\n"),
        format!("{VOICE}[ornament]\nshake = {{ step = \"1/32\" }}\n"),
    ] {
        let err = toml::from_str::<Performance>(&perf).expect_err("unknown");
        assert!(err.to_string().contains("unknown field"), "{err}");
    }
}

#[test]
fn the_loop_starts_on_a_bar_line_before_the_end() {
    in_performance(
        &format!("{VOICE}[loop]\nfrom = \"1:2\"\nrest = 0\n"),
        4,
        "must be a bar line",
    );
    in_performance(
        &format!("{VOICE}[loop]\nfrom = \"end\"\nrest = 0\n"),
        4,
        "nothing to loop",
    );
    in_performance(
        &format!("{VOICE}[loop]\nfrom = \"1\"\nrest = 61\n"),
        5,
        "outside 0 to 60",
    );
}

#[test]
fn nothing_sounds_across_the_loops_start_after_a_lead() {
    // The pickup's chord rings past bar 1's line under tenuto.
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\n!tenuto![Gc2]|C D|E F|]\n";
    in_score(
        abc,
        &format!("{VOICE}[loop]\nfrom = \"1\"\nrest = 0\n"),
        8,
        "sounds across the loop's from",
    );
}

#[test]
fn an_expression_says_something_to_voices_that_exist() {
    in_performance(
        &format!("{VOICE}[[expression]]\nword = \"dolce\"\nat = \"1\"\nvoices = [\"1\"]\n"),
        3,
        "says nothing",
    );
    in_performance(
        &format!(
            "{VOICE}[[expression]]\nword = \"dolce\"\nat = \"1\"\nvoices = [\"Tr1\"]\ngain = -2.0\n"
        ),
        6,
        "no voice \"Tr1\"",
    );
    for vibrato in ["-0.1", "1.5"] {
        in_performance(
            &format!(
                "{VOICE}[[expression]]\nword = \"dolce\"\nat = \"1\"\nvoices = \"all\"\n\
                 vibrato = {vibrato}\n"
            ),
            7,
            "outside 0.00 to 1.00",
        );
    }
    in_performance(
        &format!(
            "{VOICE}[[expression]]\nword = \"dolce\"\nat = \"1\"\nvoices = \"all\"\ngain = -2.0\n\
             [[expression]]\nword = \"zart\"\nat = \"1\"\nvoices = \"all\"\ngate = 1\n"
        ),
        10,
        "both start on voice 1",
    );
}

#[test]
fn defaults_give_every_field() {
    let defaults = DEFAULTS.replace("wedge = \"1/4\"\n", "");
    match try_with(ABC, VOICE, &defaults) {
        Err(e) => match e.first() {
            p if p.origin == Origin::Defaults => {
                assert!(p.message.contains("[gate].wedge"), "{}", p.message);
                // The [gate] table's line.
                assert_eq!(p.line, 17, "{}", p.message);
            }
            other => panic!("not the defaults': {other}"),
        },
        Ok(_) => panic!("accepted"),
    }
    // A piece's file may give what the defaults lack.
    assert!(
        try_with(
            ABC,
            &format!("{VOICE}[gate]\nwedge = \"3/10\"\n"),
            &defaults
        )
        .is_ok()
    );
    in_performance(
        &format!("{VOICE}[dynamics]\nstart = \"loud\"\n"),
        4,
        "must name a dynamic",
    );
    in_performance(
        &format!("{VOICE}[dynamics]\nhairpin = 0.0\n"),
        4,
        "above 0.00",
    );
    in_performance(
        &format!("{VOICE}[time]\nfermata = 9\n"),
        4,
        "outside 1 to 8",
    );
    in_performance(
        &format!("{VOICE}[gate]\nbreath = \"2\"\n"),
        4,
        "outside 0 to 1",
    );
}

#[test]
fn hairpins_open_and_close_in_their_voice() {
    let abc = |music: &str| format!("%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\n{music}\n");
    in_score(&abc("!<(!C D|E F|]"), VOICE, 8, "never ended");
    in_score(&abc("C !<)!D|E F|]"), VOICE, 8, "none is open");
    in_score(&abc("!<(!C !<(!D|E F!<)!|]"), VOICE, 8, "starts inside");
    in_score(&abc("!<(!C D!>)!|E F|]"), VOICE, 8, "of the other kind");
    in_score(
        &abc("!<(!C2!<)! & !>(!E2!>)!|F2|]"),
        VOICE,
        8,
        "a voice has one dynamic",
    );
}

#[test]
fn graces_need_a_whole_note_to_grace() {
    let abc = |music: &str| format!("%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\n{music}\n");
    in_score(&abc("C D|{g}z F|]"), VOICE, 8, "grace notes before a rest");
    // A tie makes two notes one: a grace has no place between them (the expander's).
    in_score(
        &abc("C D-|\n{e}D F|]"),
        VOICE,
        9,
        "grace notes inside a tied note",
    );
}

#[test]
fn ornaments_are_one_to_a_note_inside_midis_range() {
    let abc = |music: &str| format!("%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\n{music}\n");
    in_score(&abc("C D|\nE TMF|]"), VOICE, 9, "two ornaments on one note");
    // g'''' is MIDI 127: its upper neighbour is not a note.
    in_score(
        &abc("C D|\nE Tg''''|]"),
        VOICE,
        9,
        "reaches MIDI number 129",
    );
    // An extended trill opens and closes in its layer.
    in_score(&abc("!trill(!C D|E F|]"), VOICE, 8, "never ended");
    in_score(&abc("C D|\nE !trill)!F|]"), VOICE, 9, "none is open");
    // A rest has no ornament: a trill's end marks on one are refused at the mark.
    in_score(&abc("C D|\n!trill(!z F|]"), VOICE, 9, "is on a rest");
    in_score(
        &abc("!trill(!C D|\nE !trill)!z|]"),
        VOICE,
        9,
        "is on a rest",
    );
    in_score(
        &abc("!trill(!C !trill(!D|E !trill)!F|]"),
        VOICE,
        8,
        "starts inside",
    );
}

#[test]
fn the_grace_and_ornament_tables_are_checked_where_they_are_written() {
    in_performance(
        &format!("{VOICE}[grace]\ntakes = \"after\"\n"),
        4,
        "[grace].takes is \"after\"",
    );
    in_performance(
        &format!("{VOICE}[grace]\nmost = 1\n"),
        4,
        "[grace].most is 1, outside above 0 to below 1",
    );
    in_performance(
        &format!("{VOICE}[grace]\nlength = \"0\"\n"),
        4,
        "[grace].length is 0",
    );
    in_performance(
        &format!("{VOICE}[ornament]\ntrill = {{ from = \"lower\" }}\n"),
        4,
        "[ornament].trill.from is \"lower\"",
    );
    in_performance(
        &format!("{VOICE}[ornament]\nturn = {{ step = \"1/512\" }}\n"),
        4,
        "[ornament].turn.step is 1/512, outside 1/256 to 1",
    );
    in_performance(
        &format!("{VOICE}[ornament]\nturn = {{ step = \"2\" }}\n"),
        4,
        "[ornament].turn.step is 2",
    );
    in_performance(
        &format!("{VOICE}[ornament]\ntrill = {{ step = \"65\" }}\n"),
        4,
        "[ornament].trill.step is 65, outside 1/256 to 64",
    );
    in_performance(
        &format!("{VOICE}[ornament]\nslide = {{ from = -25.0 }}\n"),
        4,
        "[ornament].slide.from is -25",
    );
    // A defaults file missing a field is refused in its own file.
    let defaults = DEFAULTS.replace("takes = \"before\"", "");
    match try_with(ABC, VOICE, &defaults) {
        Err(e) => match e.first() {
            p if p.origin == Origin::Defaults => {
                assert!(p.message.contains("[grace].takes"), "{}", p.message)
            }
            other => panic!("not the defaults': {other}"),
        },
        Ok(_) => panic!("accepted"),
    }
}

#[test]
fn a_breath_must_leave_its_note_some_length() {
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/16\nQ:1/4=60\nK:C\nC !breath!D7|]\n";
    in_score(abc, VOICE, 8, "leaves it no length");
}

#[test]
fn fermatas_over_different_stretches_at_once_are_refused() {
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nV:1\n!fermata!C2|]\nV:2\nC !fermata!D|]\n";
    let perf = "[[voice]]\nid = \"1\"\n[[voice]]\nid = \"2\"\n";
    in_score(abc, perf, 11, "line 9, column 1");
}

#[test]
fn a_piece_needs_a_tempo() {
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nK:C\nC D|]\n";
    in_score(abc, VOICE, 1, "no default tempo");
    // A [tempo] gives one.
    assert!(try_piece(abc, &format!("{VOICE}[tempo]\nbeat = \"1/4\"\nbpm = 60\n")).is_ok());
    // A ramp counts beats of the tempo in force where it starts.
    in_performance_of(
        abc,
        &format!("{VOICE}[[tempo.ramp]]\nfrom = \"1\"\nto = \"end\"\nbpm = 50\nstep = \"1/4\"\n"),
        3,
        "no tempo yet",
    );
}

#[test]
fn the_tune_must_be_in_the_score() {
    in_performance(&format!("[piece]\ntune = 2\n{VOICE}"), 2, "no tune X:2");
}

#[test]
fn graces_and_ornament_steps_count_toward_the_note_limit() {
    // Design §5.4: the limit is on the notes performed, not only the ones written.
    let abc = |music: &str| format!("%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\n{music}\n");
    let limited = |music: &str, notes: u32| {
        let limits = Limits {
            notes,
            ..Limits::DEFAULT
        };
        try_limited(&abc(music), VOICE, DEFAULTS, &limits)
    };
    let refused = |music: &str, notes: u32| match limited(music, notes) {
        Ok(_) => panic!("accepted: {music}"),
        Err(mut e) => match e.errors.remove(0) {
            d if d.origin == Origin::Score => {
                assert_eq!(d.line, 9, "{d}");
                assert!(
                    d.message
                        .contains(&format!("performs more than {notes} notes")),
                    "{d}"
                );
            }
            other => panic!("not the score's: {other}"),
        },
    };
    // Four written notes; the trill on a quarter plays seven: ten in all, at the trilled note.
    assert_eq!(
        limited("C D|\nE TF|]", 10)
            .expect("at the limit")
            .notes
            .len(),
        10
    );
    refused("C D|\nE TF|]", 9);
    // Six grace notes before the last: ten in all, at the graced note.
    assert_eq!(
        limited("C D|\nE {abcdef}F|]", 10)
            .expect("at the limit")
            .notes
            .len(),
        10
    );
    refused("C D|\nE {abcdef}F|]", 9);
}
