//! What the networks are told, against the lessons' own layout of the same phrases (`laid.toml`).

use std::cell::RefCell;
use std::collections::BTreeMap;

use serde::Deserialize;

use crate::packed::{PlaybackLimits, pack_sung};
use crate::playback::Playback;
use crate::test_support::{patches, score};
use crate::timed::{Quality, TimedScore};
use crate::tones::Tones;
use crate::words::Alphabet;

const RATE: u32 = 48_000;
const WORDS: &str = "[[voice]]\nid = \"1\"\nwords = true\n";

#[derive(Deserialize)]
struct Phrase {
    what: String,
    notes: String,
    told: Vec<[f64; 3]>,
}

/// `notes` as ABC, a second a quarter.
fn abc(notes: &str) -> String {
    let (mut music, mut words) = (String::new(), String::new());
    for token in notes.split(' ') {
        let (note, syllable) = token.split_once('=').unwrap_or((token, "_"));
        let (key, long) = note.split_once(':').expect("a length");
        let hold = long.strip_suffix('^');
        let long: f64 = hold.unwrap_or(long).parse().expect("seconds");
        let hold = if hold.is_some() { "!fermata!" } else { "" };
        let key = key.trim_end_matches('4');
        music += &format!("{hold}{key}{}/16 ", (long * 16.0) as u32);
        if key != "z" {
            words += &format!("{syllable} ");
        }
    }
    format!("X:1\nL:1/4\nM:none\nQ:1/4=60\nK:C\n{music}|\nw: {words}\n")
}

#[test]
fn it_is_as_the_lessons_had_it() {
    let text = include_str!("laid.toml");
    let (table, _) = text.split_once("[[phrase]]").expect("phrases");
    let ipa: Alphabet = toml::from_str(table).expect("the table reads");
    let (_, phrases) = text.split_at(table.len());
    let phrases: BTreeMap<String, Vec<Phrase>> = toml::from_str(phrases).expect("they read");
    let wrong = RefCell::new(Vec::new());
    let near = |what: &str, a: f64, b: f64, most: f64| {
        if (a - b).abs() > most {
            wrong
                .borrow_mut()
                .push(format!("{what}: {a:.4}, and the lessons had {b}"));
        }
    };
    for phrase in &phrases["phrase"] {
        let score = score(&abc(&phrase.notes), WORDS);
        let play = Playback::default().network("1", "x").language("german");
        let limits = PlaybackLimits::DEFAULT;
        let packed = pack_sung(&score, &play, &patches(), &limits, &ipa, &Tones::default())
            .expect("it packs");
        let timed = TimedScore::build(&packed, RATE, Quality::Auto).expect("it is timed");
        // Where one note goes over into the next is the piece's; where the first begins and the last ends is
        // the words' that are sung.
        let mut told = Vec::new();
        for breath in (0..timed.breaths()).filter_map(|k| timed.breath(k)) {
            let from = breath.at as f64 / f64::from(RATE);
            let time = |at: i64| from + at as f64 / f64::from(RATE);
            let written: Vec<_> = timed.written(&breath).collect();
            for (k, note) in written.iter().enumerate() {
                let on = (k > 0).then(|| time(note.leaves));
                let off = written.get(k + 1).map(|next| time(next.leaves));
                told.push((on, off, note.key));
            }
        }
        let what = &phrase.what;
        assert_eq!(told.len(), phrase.told.len(), "{what}");
        for (k, ((on, off, key), b)) in told.iter().zip(&phrase.told).enumerate() {
            for (a, b) in [(on, b[0]), (off, b[1]), (&Some(*key), b[2])] {
                if let Some(a) = a {
                    near(&format!("{what}: told {k}"), *a, b, 0.002);
                }
            }
        }
    }
    let wrong = wrong.into_inner();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
