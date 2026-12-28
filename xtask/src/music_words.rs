//! How the sung words of the built-in pieces are spelt, where the phonetic alphabet leaves a choice:
//! `cargo xtask music --check` holds the pieces to it, and with `--bless` writes them so.
//!
//! A German word that begins with a vowel begins with a glottal stop (ʔ) where it is said alone. Sung, the
//! small words are bound to the one before, "soll ich" as one: on stage recordings, after a voiced sound,
//! hardly any of 243 of them had the stop, and nearly all of 207 other words. So [`BOUND`] and [`PREFIXES`]
//! have none inside a phrase, after a voiceless sound neither, where the recordings can't tell. They keep it
//! where a phrase begins, after a rest or a `!breath!`, and where the syllable is stressed (ˈ).

use std::collections::BTreeMap;

use ascmearc_score::abc::parse;
use ascmearc_score::expand::{Limits, Mark, expand, tunes};

/// The small words that are bound where they have no stress: ich, ichs, und, in, ihn, im, es, euch, ist, ists,
/// uns, um, an, am, ob. Not er, ihr, and ihm, which had the stop about as often as not, and not auch, auf,
/// aus, als, or ein, which mostly had it.
const BOUND: &[&str] = &[
    "ɪç", "ɪçs", "ʊnt", "ɪn", "in", "ɪm", "ɛs", "ɔø̯ç", "ɪst", "ɪsts", "ʊns", "ʊm", "an", "am", "ɔp",
];

/// The beginnings of longer words that are bound as well: er- and ent-.
const PREFIXES: &[&str] = &["ɛr-", "ɛnt-"];

/// `abc` with its small words bound, and what was changed, each `line: syllable`.
pub(crate) fn bind(abc: &str) -> Result<(String, Vec<String>), String> {
    let parsed = parse(abc).map_err(|e| e.first().to_string())?;
    // By where each line of words is: its notes that have a syllable, and whether each goes on in a phrase.
    let mut lines: BTreeMap<u32, Vec<(u32, bool)>> = BTreeMap::new();
    for tune in tunes(&parsed.file) {
        let played = expand(abc, &parsed.file, Some(tune), &Limits::DEFAULT)
            .map_err(|e| e.first().to_string())?;
        for voice in &played.voices {
            let mut resting = true;
            for item in &voice.items {
                let breath = |mark: &Mark| matches!(mark, Mark::Decoration(d) if d == "breath");
                if let Some((_, line)) = &item.syllable {
                    let inside = !resting && !item.marks.iter().any(breath);
                    let notes = lines.entry(line.start).or_default();
                    match notes.iter_mut().find(|(at, _)| *at == item.span.start) {
                        // Sung again in a repeat, where a phrase may begin.
                        Some((_, before)) => *before &= inside,
                        None => notes.push((item.span.start, inside)),
                    }
                }
                resting = item.rest || resting && item.notes.is_empty();
            }
        }
    }
    let (mut out, mut from, mut changed) = (String::new(), 0, Vec::new());
    for (at, notes) in lines {
        let at = at as usize;
        let line = &abc[at..at + abc[at..].find('\n').unwrap_or(abc.len() - at)];
        let words = at + line.find(':').map_or(0, |colon| colon + 1);
        let text = &abc[words..at + line.len()];
        let mut notes = notes.into_iter();
        for syllable in text.split([' ', '|', '_', '*']).filter(|s| !s.is_empty()) {
            let start = syllable.as_ptr() as usize - abc.as_ptr() as usize;
            let number = abc[..start].matches('\n').count() + 1;
            let (_, inside) = notes.next().ok_or_else(|| {
                format!(
                    "{number}: {syllable} has no note, so it can't be told where its phrase begins"
                )
            })?;
            let bound = syllable.strip_prefix('ʔ');
            let bound = bound.filter(|s| BOUND.contains(s) || PREFIXES.contains(s));
            if let Some(bound) = bound.filter(|_| inside) {
                out.push_str(&abc[from..start]);
                from = start + syllable.len() - bound.len();
                changed.push(format!("{number}: {syllable}"));
            }
        }
    }
    out.push_str(&abc[from..]);
    Ok((out, changed))
}

#[cfg(test)]
mod tests {
    use super::bind;

    #[test]
    fn small_words_are_bound_inside_a_phrase_alone() {
        let abc = "%abc-2.1\nX:1\nT:t\nL:1/4\nM:4/4\nK:C\nCDEF|z!breath!CDE|GGz2|\n\
                   w: Ich soll ich euch | und ihr in | er- greift |\n\
                   w: ʔɪç zɔl ʔɪç ʔɔø̯ç | ʔʊnt ʔir ʔɪn | ʔɛr- ˈɡrae̯ft |\n\
                   zCCC|C2C2|\nw: ˈʔʊns _ ʔʊns | ʔɪn- ˈʔɪç |\n";
        let (bound, changed) = bind(abc).unwrap();
        assert!(
            bound.contains("w: ʔɪç zɔl ɪç ɔø̯ç | ʔʊnt ʔir ɪn | ɛr- ˈɡrae̯ft |"),
            "{bound}"
        );
        assert!(bound.contains("w: ˈʔʊns _ ʊns | ʔɪn- ˈʔɪç |"), "{bound}");
        assert_eq!(
            changed,
            ["9: ʔɪç", "9: ʔɔø̯ç", "9: ʔɪn", "9: ʔɛr-", "11: ʔʊns"]
        );
        assert_eq!(bind(&bound).unwrap(), (bound, Vec::new()));
    }
}
