//! The words of a piece as its score prints them, over the sounds that are sung: of two `w:` lines under one line of
//! music the first is for the eye.

use ascmearc_score::abc::ast::{BodyLine, FieldValue, LyricToken, Section, Span};
use ascmearc_score::abc::parse;
use ascmearc_score::report::Compiled;
use std::collections::BTreeMap;

/// A syllable where its vowel is written.
#[derive(Clone, Debug, PartialEq)]
pub struct Syllable {
    pub channel: u16,
    /// Seconds into the piece.
    pub at: f64,
    /// As printed, with the hyphen that leads on; empty where only its sounds are written.
    pub text: String,
    /// In the phonetic alphabet, as sung.
    pub ipa: String,
    /// The line of the score that it is sung from.
    pub line: Span,
}

/// A bar of its line, a note in that, and the syllable there.
type Placed = ((usize, usize), String, bool);

fn placed(tokens: &[LyricToken]) -> Vec<Placed> {
    let (mut place, mut all) = ((0, 0), Vec::new());
    for token in tokens {
        match token {
            LyricToken::Bar => {
                place = (place.0 + 1, 0);
                continue;
            }
            LyricToken::Syllable { text, hyphen } if !text.is_empty() => {
                all.push((place, text.clone(), *hyphen));
            }
            _ => {}
        }
        place.1 += 1;
    }
    all
}

/// All that is sung in a piece, voice by voice.
pub fn words(abc: &str, compiled: &Compiled) -> Vec<Syllable> {
    let file = parse(abc).map(|parsed| parsed.file).unwrap_or_default();
    // Each line of words, by where it begins, with the one right over it.
    let mut lines = BTreeMap::new();
    for section in &file.sections {
        let Section::Tune(tune) = section else {
            continue;
        };
        let mut over = Vec::new();
        for line in &tune.body {
            over = match line {
                BodyLine::Field(field) => match &field.value {
                    FieldValue::Lyrics(tokens) => {
                        let own = placed(tokens);
                        lines.insert(field.span.start, (own.clone(), over, 0));
                        own
                    }
                    _ => over,
                },
                BodyLine::Music(_) => Vec::new(),
                _ => over,
            };
        }
    }
    let score = &compiled.score;
    let sung = score.words.iter().zip(&compiled.report.words);
    let mut all: Vec<_> = (sung.filter_map(|(word, line)| {
        let at = score.tempo.seconds_at(word.at)?;
        Some(Syllable {
            channel: score.notes[word.note as usize].channel,
            at: at.num() as f64 / at.den() as f64,
            text: String::new(),
            ipa: word.text.clone(),
            line: *line,
        })
    }))
    .collect();
    all.sort_by(|a, b| a.channel.cmp(&b.channel).then(a.at.total_cmp(&b.at)));
    for syllable in &mut all {
        let Some((own, over, next)) = lines.get_mut(&syllable.line.start) else {
            continue;
        };
        // A line that is played again begins again, and a part of it may be left out.
        let mut from = (0..own.len()).map(|k| (*next + k) % own.len());
        let Some(k) = from.find(|k| own[*k].1 == syllable.ipa) else {
            continue;
        };
        *next = k + 1;
        if let Some((_, text, hyphen)) = over.iter().find(|(place, ..)| *place == own[k].0) {
            syllable.text = format!("{text}{}", if *hyphen { "-" } else { "" });
        }
    }
    all
}

/// Some of [`words`], one voice's, from `from` to `to`, run together, with the rest of a word that they begin or end in.
pub fn joined(all: &[Syllable], [mut from, mut to]: [usize; 2]) -> String {
    let leads = |k: usize| all[k].text.ends_with('-');
    while from > 0 && all[from - 1].channel == all[from].channel && leads(from - 1) {
        from -= 1;
    }
    while leads(to)
        && all
            .get(to + 1)
            .is_some_and(|one| one.channel == all[to].channel)
    {
        to += 1;
    }
    let mut out = String::new();
    for one in &all[from..=to] {
        match one.text.strip_suffix('-') {
            Some(text) => out += text,
            None if one.text.is_empty() => out += &format!("{} ", one.ipa),
            None => out += &format!("{} ", one.text),
        }
    }
    let end = |c: char| !c.is_alphanumeric();
    out.trim_end_matches(end).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece;

    #[test]
    fn a_syllable_is_as_the_score_prints_it() {
        let made = piece::open("rheingold_loge", None).expect("it opens").made;
        let all = &made.words;
        let sung = |ipa: &str| all.iter().position(|one| one.ipa == ipa);
        let k = sung("ˈzɔrkt").expect("it is sung");
        assert_eq!([&*all[k - 1].text, &all[k].text], ["be-", "sorgt,"]);
        assert_eq!(joined(all, [k, k]), "besorgt");
        assert_eq!(joined(all, [k - 1, k + 1]), "besorgt, sah");
        let without: Vec<_> = all.iter().filter(|one| one.text.is_empty()).collect();
        assert!(all.len() > 500 && without.is_empty(), "{without:?}");
    }
}
