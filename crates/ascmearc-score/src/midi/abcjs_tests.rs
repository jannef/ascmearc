//! abcjs's MIDI against ours (design §15.3): for each corpus case with no performance-layer
//! marks, abcjs's `.mid` (its `getMidiFile`, kept as hex in the case's `.abcjs.json`) and
//! ours, both read by `midi-msg`, hold the same notes, voice by voice: each pitch, and each
//! onset and end in whole notes. abcjs counts 480 ticks a quarter note, so a time off that grid
//! (a seven-tuplet, a 1/512 note) it rounds: there its tick must be within less than one of
//! our exact time, and everywhere else equal to it. Ours is performed with every voice's gate
//! at 1, so a note sounds its written length, as abcjs's do.
//!
//! abcjs also sums its rounded lengths, so after a seven- or nine-tuplet its later notes drift
//! by up to three ticks from the true time: the cases in [`DRIFT`] are held to the same notes
//! and pitches in the same order, each time within less than [`DRIFT_TICKS`] of their ticks,
//! and must still drift (so the list stays exact).
//!
//! The cases `corpus/differences.toml` lists are left out: abcjs plays them otherwise already,
//! for the reason written there.

use crate::abc::corpus_tests::{beside, parsing_cases, read};
use crate::expand::corpus_tests::{differences, name};
use crate::expand::{Limits, Timeline, expand, tunes};
use crate::time::Time;

use super::read::{Read, smf as read_smf};
use super::smf;
use super::smf_tests::try_compile;

/// A voice's notes, sorted: (onset, length, MIDI key).
type Notes = Vec<(Time, Time, u32)>;

/// Each non-empty track's notes, in whole notes.
fn voices(r: &Read) -> Vec<Notes> {
    let whole = i64::try_from(r.per_quarter * 4).expect("fits");
    let at = |ticks: u64| Time::new(i64::try_from(ticks).expect("fits"), whole).expect("not 0");
    let tracks = r.notes.iter().map(|n| n.voice).max().map_or(0, |m| m + 1);
    (0..tracks)
        .map(|k| {
            let mut notes: Notes = r
                .notes
                .iter()
                .filter(|n| n.voice == k)
                .map(|n| (at(n.on), at(n.length), n.pitch >> 9))
                .collect();
            notes.sort();
            notes
        })
        .filter(|n| !n.is_empty())
        .collect()
}

/// Each note of `ours` is the note of `theirs` at its place, its onset and end within less
/// than `within` of their ticks (`per_whole` a whole note), its pitch the same.
fn agree(ours: &[Notes], theirs: &[Notes], per_whole: u64, within: i128) -> bool {
    let per_whole = i128::from(per_whole);
    // |exact × per_whole − tick| < within, with exact = n / d:
    // |n × per_whole − tick × d| < within × d.
    let near = |exact: Time, tick: Time| {
        let tick = i128::from(tick.num()) * per_whole / i128::from(tick.den());
        let (n, d) = (i128::from(exact.num()), i128::from(exact.den()));
        (n * per_whole - tick * d).abs() < within * d
    };
    let end = |n: &(Time, Time, u32)| n.0.checked_add(n.1).expect("fits");
    ours.len() == theirs.len()
        && ours.iter().zip(theirs).all(|(a, b)| {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(x, y)| x.2 == y.2 && near(x.0, y.0) && near(end(x), end(y)))
        })
}

/// The cases where abcjs's rounded lengths, summed, move later notes off the true time.
const DRIFT: &[&str] = &["standard/4.13-tuplet-n-3-8", "standard/4.13-tuplet-n-6-4"];

/// How far, in abcjs's ticks, a [`DRIFT`] case's times may be from ours: less than this.
const DRIFT_TICKS: i128 = 4;

/// No mark, no grace note: nothing a performance reads.
fn unmarked(t: &Timeline) -> bool {
    t.voices.iter().flat_map(|v| &v.items).all(|i| {
        i.marks.is_empty() && i.graces.is_empty() && i.notes.iter().all(|n| n.marks.is_empty())
    })
}

#[test]
fn abcjs_midi_holds_our_notes() {
    let listed = differences();
    let mut compared = Vec::new();
    let mut failures = Vec::new();
    for case in parsing_cases() {
        let name = name(&case);
        if listed.contains(&name) {
            continue;
        }
        let text = read(&case);
        let Ok(parsed) = crate::abc::parse(&text) else {
            continue;
        };
        let first = tunes(&parsed.file).first().copied();
        let Ok(timeline) = expand(&text, &parsed.file, first, &Limits::DEFAULT) else {
            continue;
        };
        // A piece of no length (only instructions) has nothing to export.
        if !unmarked(&timeline) || timeline.length == Time::ZERO {
            continue;
        }
        let json: serde_json::Value =
            serde_json::from_str(&read(&beside(&case, "abcjs.json"))).expect("JSON");
        let Some(hex) = json
            .get("midi")
            .and_then(|m| m.as_str())
            .filter(|h| !h.is_empty())
        else {
            continue;
        };
        let theirs: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
            .collect();
        let score = match try_compile(&text, None, "gate = 1\n") {
            Ok(s) => s,
            Err(e) => {
                failures.push(format!("{name}: does not perform: {e}"));
                continue;
            }
        };
        let ours = match smf(&score) {
            Ok(b) => b,
            Err(e) => {
                failures.push(format!("{name}: does not export: {e}"));
                continue;
            }
        };
        let theirs = read_smf(&theirs);
        let (a, b) = (voices(&read_smf(&ours)), voices(&theirs));
        let per_whole = theirs.per_quarter * 4;
        let agrees = agree(&a, &b, per_whole, 1);
        if DRIFT.contains(&name.as_str()) {
            if agrees {
                failures.push(format!("{name}: no longer drifts: take it out of DRIFT"));
            } else if !agree(&a, &b, per_whole, DRIFT_TICKS) {
                failures.push(format!(
                    "{name}: other notes, or drifts further\n--- ours\n{a:?}\n--- abcjs\n{b:?}"
                ));
            }
        } else if !agrees {
            failures.push(format!("{name}:\n--- ours\n{a:?}\n--- abcjs\n{b:?}"));
        }
        compared.push(name);
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    assert!(
        compared.len() >= 30,
        "compared {}: {compared:?}",
        compared.len()
    );
}
