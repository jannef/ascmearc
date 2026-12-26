//! What the networks are told, against the lessons' own layout of the same phrases (`laid.toml`).

use std::cell::RefCell;
use std::collections::BTreeMap;

use serde::Deserialize;

use crate::packed::{PlaybackLimits, pack_sung};
use crate::playback::Playback;
use crate::test_support::{patches, score};
use crate::timed::{Quality, TimedScore};
use crate::told::Usual;
use crate::words::Alphabet;

const RATE: u32 = 48_000;
/// The lessons' notes are as long as they are written.
const WORDS: &str = "[[voice]]\nid = \"1\"\nwords = true\ngate = \"1\"\n";

#[derive(Deserialize)]
struct Phrase {
    what: String,
    notes: String,
    told: Vec<[f64; 3]>,
    held: Vec<(String, [f64; 7])>,
    vowels: Vec<[f64; 5]>,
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
        let packed = pack_sung(&score, &play, &patches(), &limits, &ipa).expect("it packs");
        let timed = TimedScore::build(&packed, RATE, Quality::Auto).expect("it is timed");
        let networks = timed.networks().expect("they read");
        let (mut told, mut held) = (Vec::new(), Vec::new());
        let mut vowels = vec![[0.0; 5]; phrase.vowels.len()];
        for breath in (0..timed.breaths()).filter_map(|k| timed.breath(k)) {
            let from = breath.at as f64 / f64::from(RATE);
            for one in timed.told(&networks, &breath, Usual::default()) {
                let [on, off] = [one.note.on, one.note.off].map(|t| from + f64::from(t));
                told.push([on, off, one.note.key.into()]);
            }
            for (one, sag) in timed.consonants(&networks, &breath) {
                let (at, to) = (from + f64::from(one.at), from + f64::from(one.to));
                let (burst, noise) = (one.made.burst.into(), one.made.noise[2].into());
                let leak = one.leak.unwrap_or(0.0).into();
                held.push([at, to, one.pace.into(), burst, noise, leak, sag.into()]);
            }
            let shares = timed.vowels(&networks, &breath, 2000);
            let hop = ascmearc_neural::HOP as f64 / f64::from(ascmearc_neural::RATE);
            let end = from + breath.length as f64 / f64::from(RATE);
            for (k, vowel) in vowels.iter_mut().enumerate() {
                let at = 0.1 * k as f64;
                if at >= from && at <= end + 0.07 {
                    *vowel = shares[((at - from) / hop) as usize].map(f64::from);
                }
            }
        }
        let what = &phrase.what;
        assert_eq!(told.len(), phrase.told.len(), "{what}");
        for (k, (a, b)) in told.iter().zip(&phrase.told).enumerate() {
            for i in 0..3 {
                near(&format!("{what}: told {k}.{i}"), a[i], b[i], 0.002);
            }
        }
        assert_eq!(held.len(), phrase.held.len(), "{what}");
        for (k, (a, b)) in held.iter().zip(&phrase.held).enumerate() {
            let what = format!("{what}: the {}. consonant, {}", k + 1, b.0);
            let most = [0.002, 0.002, 0.02, 0.0005, 0.1, 0.5, 0.03];
            for i in 0..7 {
                near(&format!("{what}: {i}"), a[i], b.1[i], most[i]);
            }
        }
        for (k, (a, b)) in vowels.iter().zip(&phrase.vowels).enumerate() {
            for i in 0..5 {
                near(&format!("{what}: vowels {k}.{i}"), a[i], b[i], 0.15);
            }
        }
    }
    let wrong = wrong.into_inner();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
