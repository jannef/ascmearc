//! The expander's own cases: small tunes with their notes written out by hand, and the
//! game's scores.

use super::{Limits, compile};
use crate::dump;

/// The notes of a one-tune file, in the corpus's `.expect` notation, or its first error.
fn notes(body: &str) -> String {
    let text = format!("%abc-2.1\nX:1\nT:t\n{body}");
    match compile(&text, None, &Limits::DEFAULT) {
        Ok(t) => dump::notes(&t),
        Err(e) => format!("error: {}\n", e[0]),
    }
}

#[test]
fn the_vorspiel_expands() {
    let text = include_str!("../../../../assets/music/rheingold_vorspiel.abc");
    let t = match compile(text, None, &Limits::DEFAULT) {
        Ok(t) => t,
        Err(e) => panic!("{}", e[0]),
    };
    assert_eq!(t.voices.len(), 37);
    assert_eq!(t.bars.len(), 136);
    assert_eq!(t.length, crate::time::Time::whole(102));
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target-m2a-vorspiel.txt"), dump::timeline(&t)).ok();
}

#[test]
fn lengths_and_rests() {
    assert_eq!(
        notes("M:4/4\nL:1/8\nK:C\nC2 D/ E/ F3/2 G// A3// z x/ B|\n"),
        "voice 1\n0 1/4 C4\n1/4 1/16 D4\n5/16 1/16 E4\n3/8 3/16 F4\n9/16 1/32 G4\n19/32 3/32 A4\n7/8 1/8 B4\n"
    );
}

#[test]
#[ignore]
fn scratch_write_ours() {
    let dir = std::env::var("M2A_OUT").unwrap();
    for case in crate::abc::corpus_tests::cases("refused", &["err"]) {
        let text = std::fs::read_to_string(&case).unwrap();
        let out = super::corpus_tests::ours(&text);
        let name = case.file_name().unwrap().to_string_lossy().replace(".abc", ".rours");
        std::fs::write(format!("{dir}/{name}"), out).unwrap();
    }
    for case in crate::abc::corpus_tests::parsing_cases() {
        let text = std::fs::read_to_string(&case).unwrap();
        let out = super::corpus_tests::ours(&text);
        let name = case.file_name().unwrap().to_string_lossy().replace(".abc", ".ours");
        std::fs::write(format!("{dir}/{name}"), out).unwrap();
    }
}
