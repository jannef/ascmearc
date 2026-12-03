//! The conformance corpus's notes (design §15.2), and abcjs's.
//!
//! Beside each case of `corpus/standard/` and `corpus/deprecated/`, `.expect` holds the notes it
//! plays, **written by hand** from the standard's text: for each voice, a line a sounding note,
//! `onset length pitch` (whole notes, and the MIDI name: `C4` is middle C), or the one line
//! `error: ...` the expander must give. `corpus/refused/` holds, besides the parser's
//! refusals, the ones only the notes show (`abc/corpus_tests.rs` reads it).
//!
//! `.abcjs.json` is what abcjs plays, written by `cargo xtask abc-oracle` and committed. Our
//! notes must equal abcjs's, but for the differences `corpus/differences.toml` lists, case by
//! case, with which of the two the standard supports; a listed case that no longer differs
//! fails too, so the list stays exact.

use std::path::Path;

use super::{Limits, Timeline, expand, parse_and_expand, tunes};
use crate::abc::corpus_tests::{beside, corpus, parsing_cases, read};
use crate::dump;

pub(crate) fn name(case: &Path) -> String {
    let folder = case
        .parent()
        .and_then(|p| p.file_name())
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_default();
    let file = case.file_name().expect("a file").to_string_lossy();
    format!("{folder}/{}", file.strip_suffix(".abc").unwrap_or(&file))
}

/// A case's notes in the `.expect` notation, or its error. A file of several tunes gives
/// each under `tune N`.
pub(crate) fn ours(text: &str) -> String {
    let notes = |tune: Option<u32>| match crate::abc::parse(text) {
        Ok(parsed) => match expand(text, &parsed.file, tune, &Limits::DEFAULT) {
            Ok(t) => dump::notes(&t),
            Err(e) => format!("error: {e}\n"),
        },
        Err(e) => format!("error: {}\n", e.errors[0]),
    };
    let numbers = crate::abc::parse(text)
        .map(|p| tunes(&p.file))
        .unwrap_or_default();
    if numbers.len() < 2 {
        return notes(None);
    }
    numbers
        .iter()
        .map(|&n| format!("tune {n}\n{}", notes(Some(n))))
        .collect()
}

/// The first tune, which is the one abcjs's file holds.
fn first_tune(text: &str) -> Option<Timeline> {
    let parsed = crate::abc::parse(text).ok()?;
    let first = tunes(&parsed.file).first().copied();
    expand(text, &parsed.file, first, &Limits::DEFAULT).ok()
}

#[test]
fn every_case_plays_its_hand_written_notes() {
    let cases = parsing_cases();
    let mut failures = Vec::new();
    for case in &cases {
        let name = name(case);
        let expect = beside(case, "expect");
        if !expect.exists() {
            failures.push(format!("{name}: no .expect"));
            continue;
        }
        let expected = read(&expect);
        let got = ours(&read(case));
        if got != expected {
            failures.push(format!(
                "{name}: the notes differ\n--- expected\n{expected}--- got\n{got}"
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// A voice's notes as `(onset, length, MIDI number)`, sorted: the order of notes that start
/// together is no one's meaning.
type Notes = Vec<(String, String, i64)>;

fn our_notes(text: &str) -> Option<Vec<Notes>> {
    let t = first_tune(text)?;
    Some(
        t.voices
            .iter()
            .map(|v| {
                let mut notes: Notes = v
                    .items
                    .iter()
                    .flat_map(|i| {
                        i.notes.iter().map(move |n| {
                            (i.at.to_string(), n.length.to_string(), i64::from(n.pitch.0))
                        })
                    })
                    .collect();
                notes.sort();
                notes
            })
            .collect(),
    )
}

fn abcjs_notes(json: &serde_json::Value) -> Option<Vec<Notes>> {
    if json.get("error").is_some() {
        return None;
    }
    let tracks = json.get("tracks")?.as_array()?;
    Some(
        tracks
            .iter()
            .map(|track| {
                let mut notes: Notes = track
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|n| {
                        let n = n.as_array()?;
                        Some((
                            n.first()?.as_str()?.to_string(),
                            n.get(1)?.as_str()?.to_string(),
                            n.get(2)?.as_i64()?,
                        ))
                    })
                    .collect();
                notes.sort();
                notes
            })
            .filter(|notes| !notes.is_empty())
            .collect(),
    )
}

/// The cases `differences.toml` lists.
pub(crate) fn differences() -> Vec<String> {
    let path = corpus("differences.toml");
    let table: toml::Table = read(&path).parse().expect("differences.toml is TOML");
    let mut out = Vec::new();
    for entry in table
        .get("difference")
        .and_then(|d| d.as_array())
        .into_iter()
        .flatten()
    {
        let field = |key: &str| {
            entry
                .get(key)
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| panic!("a difference has its {key}: {entry:?}"))
                .to_string()
        };
        let case = field("case");
        // Each says what differs, which side the standard is on, and why.
        let standard = field("standard");
        assert!(
            ["ours", "abcjs", "silent"].contains(&standard.as_str()),
            "{case}: standard is ours, abcjs, or silent"
        );
        for key in ["what", "why"] {
            field(key);
        }
        out.push(case);
    }
    out
}

#[test]
fn our_notes_are_abcjs_notes_but_for_the_listed_differences() {
    let listed = differences();
    // `refused/` is not compared: abcjs has no strict reading, and plays what it can of every
    // file (differences.toml says so).
    let all = parsing_cases();
    let ours_folder = corpus("ours");
    let mut failures = Vec::new();
    let mut seen = Vec::new();
    let mut compared = 0;
    let mut check = |name: String, text: &str, json: &Path| {
        if !json.exists() {
            failures.push(format!("{name}: no .abcjs.json (cargo xtask abc-oracle)"));
            return;
        }
        let value: serde_json::Value =
            serde_json::from_str(&read(json)).expect("an .abcjs.json is JSON");
        let same = our_notes(text) == abcjs_notes(&value);
        compared += 1;
        let is_listed = listed.contains(&name);
        seen.push(name.clone());
        match (same, is_listed) {
            (true, true) => failures.push(format!(
                "{name}: listed in differences.toml, and plays as abcjs does: take it out"
            )),
            (false, false) => failures.push(format!(
                "{name}: plays otherwise than abcjs, and differences.toml does not say why\n\
                 --- ours\n{:?}\n--- abcjs\n{:?}",
                our_notes(text),
                abcjs_notes(&value)
            )),
            _ => {}
        }
    };
    for case in &all {
        check(name(case), &read(case), &beside(case, "abcjs.json"));
    }
    // The game's own pieces: their abcjs notes are in `corpus/ours/`.
    let music = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/music");
    let mut pieces: Vec<_> = std::fs::read_dir(&music)
        .expect("assets/music")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "abc"))
        .collect();
    pieces.sort();
    for piece in &pieces {
        let stem = piece
            .file_stem()
            .expect("a stem")
            .to_string_lossy()
            .to_string();
        check(
            format!("ours/{stem}"),
            &read(piece),
            &ours_folder.join(format!("{stem}.abcjs.json")),
        );
    }
    for case in &listed {
        if !seen.contains(case) {
            failures.push(format!("differences.toml lists {case}, which is no case"));
        }
    }
    assert!(compared >= 60, "the corpus was found: {compared} cases");
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// The Timeline's full dump for every case that expands, as a snapshot on top of the
/// hand-written notes: marks, graces, bars, tempo, and layers, which `.expect` leaves out.
#[test]
fn the_corpus_timelines() {
    let mut out = String::new();
    for case in &parsing_cases() {
        if let Some(t) = first_tune(&read(case)) {
            out.push_str(&format!("=== {}\n{}", name(case), dump::timeline(&t)));
        }
    }
    insta::assert_snapshot!("corpus_timelines", out);
}

#[test]
fn the_vorspiel_timeline() {
    let text = read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/music/rheingold_vorspiel.abc"),
    );
    let t =
        parse_and_expand(&text, None, &Limits::DEFAULT).unwrap_or_else(|e| panic!("{}", e.first()));
    insta::assert_snapshot!("rheingold_vorspiel_timeline", dump::timeline(&t));
}
