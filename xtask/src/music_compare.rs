//! `cargo xtask music PIECE.abc --against READING`: a transcription proofread against a second
//! reading of the print, typed from the scan and not from the `.abc`. Every bar the reading
//! holds is compared with the score's notes as the `.mid` export is made from them, but at
//! their written lengths: pitch, place, length, and ties. The bars the reading leaves
//! out are counted; grace notes and marks (dynamics, ornaments, slurs) are not compared: proofread
//! those by eye.
//!
//! The reading is plain text, `%` starting a remark:
//!
//! ```text
//! unit 1/8                      what a length counts, in whole notes
//! voice Hr -7                   a voice of the score, and the semitones from written to sounding
//! 1 C5 G5:3/2 E5:1/2 C5 D5 E5   a bar by its number, its notes as printed, filling it
//! 2 F5 E5 D5 G5-:3              a tie leaves a note after it...
//! 3 -G5:6                       ...and reaches a note before it, across a bar line too
//! 4 r:3 C5+E5b:3                a rest; a chord
//! 4 C4:6                        a second line of one bar: a part of its own beside the first
//! ```
//!
//! Every accidental is typed (`#`, `b`, after the letter or the octave), the key signature's too.
//! `voice` again, later, changes the transposition (a change of crook). A bar of a repeat is
//! compared on its first pass.

use std::collections::{BTreeMap, BTreeSet};

use ascmearc_score::expand::{Limits, Timeline, expand};
use ascmearc_score::time::Time;

/// A note's part in one bar: where in it, how long there, the MIDI number, whether a tie holds
/// it from the bar before and into the next.
type Part = (Time, Time, i32, bool, bool);

/// Voice and bar.
type Place<'a> = (&'a str, u32);

/// The score `abc` against the reading `text`: a line for each place they differ, and the summary.
pub fn compare(abc: &str, text: &str) -> Result<(Vec<String>, String), String> {
    let parsed = ascmearc_score::abc::parse(abc).map_err(|e| format!("the score: {e}"))?;
    let score =
        expand(abc, &parsed.file, None, &Limits::DEFAULT).map_err(|e| format!("the score: {e}"))?;
    let bars = bars(&score);
    let reading = read(text, &score, &bars).map_err(|e| format!("the reading: {e}"))?;
    let mut differ = Vec::new();
    for (&(voice, bar), read) in &reading {
        let (from, to) = bars[&bar];
        let mut read = read.clone();
        let mut ours = parts(&score, voice, from, to)?;
        read.sort_unstable();
        ours.sort_unstable();
        for (who, these, those) in [("score", &ours, &read), ("reading", &read, &ours)] {
            let mut left = those.clone();
            for part in these {
                match left.iter().position(|p| p == part) {
                    Some(i) => drop(left.remove(i)),
                    None => {
                        differ.push(format!("{voice} {bar}: only the {who} has {}", name(*part)))
                    }
                }
            }
        }
    }
    let voices: BTreeSet<&str> = reading.keys().map(|(voice, _)| *voice).collect();
    let all = bars.len() * score.voices.len();
    let summary = format!(
        "{} bars of {} voices read, of {all} of {}; {} differences",
        reading.len(),
        voices.len(),
        score.voices.len(),
        differ.len()
    );
    Ok((differ, summary))
}

/// Each written bar's first pass: from, to.
fn bars(score: &Timeline) -> BTreeMap<u32, (Time, Time)> {
    let ends = (score.bars.iter().skip(1).map(|b| b.start)).chain([score.length]);
    let mut bars = BTreeMap::new();
    for (bar, end) in score.bars.iter().zip(ends) {
        bars.entry(bar.number).or_insert((bar.start, end));
    }
    bars
}

/// The notes of `voice` that sound in the bar `from..to`, cut to it.
fn parts(score: &Timeline, voice: &str, from: Time, to: Time) -> Result<Vec<Part>, String> {
    let voice = score.voices.iter().find(|v| v.id == voice);
    let mut parts = Vec::new();
    for item in voice.into_iter().flat_map(|v| &v.items) {
        for note in &item.notes {
            let end = item.at.checked_add(note.length).ok_or(TOO_LARGE)?;
            if item.at < to && end > from {
                let start = item.at.max(from);
                let part = (minus(start, from)?, minus(end.min(to), start)?);
                parts.push((part.0, part.1, note.pitch.0, item.at < from, end > to));
            }
        }
    }
    Ok(parts)
}

const TOO_LARGE: &str = "a time too large";

fn minus(a: Time, b: Time) -> Result<Time, String> {
    a.checked_sub(b).ok_or_else(|| TOO_LARGE.to_string())
}

fn name((at, length, pitch, before, after): Part) -> String {
    let tie = |yes| if yes { "-" } else { "" };
    let pitch = ascmearc_score::expand::Pitch(pitch);
    format!(
        "{}{pitch}{} of {length} at {at} (sounding)",
        tie(before),
        tie(after)
    )
}

/// The reading's bars. A refusal names its line.
fn read<'a>(
    text: &'a str,
    score: &Timeline,
    bars: &BTreeMap<u32, (Time, Time)>,
) -> Result<BTreeMap<Place<'a>, Vec<Part>>, String> {
    let mut unit = None;
    let mut voice = None;
    let mut reading: BTreeMap<Place, Vec<Part>> = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        let at = |e: String| format!("line {}: {e}", i + 1);
        let mut words = line.split('%').next().unwrap_or("").split_whitespace();
        let Some(first) = words.next() else { continue };
        match first {
            "unit" => {
                unit = Some(
                    words
                        .next()
                        .and_then(time)
                        .ok_or_else(|| at("unit 1/8".into()))?,
                );
            }
            "voice" => {
                let id = words.next().unwrap_or("");
                let shift = words.next().and_then(|n| n.parse::<i32>().ok());
                if !score.voices.iter().any(|v| v.id == id) {
                    return Err(at(format!("the score has no voice {id:?}")));
                }
                voice = Some((id, shift.ok_or_else(|| at("voice ID SEMITONES".into()))?));
            }
            number => {
                let bar = number.parse().ok().filter(|n| bars.contains_key(n));
                let bar = bar.ok_or_else(|| at(format!("no bar {number}")))?;
                let (Some(unit), Some((id, shift))) = (unit, voice) else {
                    return Err(at("a bar before its unit and voice".into()));
                };
                let (from, to) = bars[&bar];
                let length = minus(to, from)?;
                let line = layer(words, unit, shift, length).map_err(at)?;
                reading.entry((id, bar)).or_default().extend(line);
            }
        }
    }
    Ok(reading)
}

/// One line of a bar, which must fill `length`. Ties inside it are joined.
fn layer<'a>(
    words: impl Iterator<Item = &'a str>,
    unit: Time,
    shift: i32,
    length: Time,
) -> Result<Vec<Part>, String> {
    let mut parts: Vec<Part> = Vec::new();
    let mut at = Time::ZERO;
    for word in words {
        let bad = || format!("{word:?} is no note");
        let (notes, units) = word.split_once(':').unwrap_or((word, "1"));
        let long = (time(units).and_then(|n| n.checked_mul(unit)))
            .filter(|n| n.is_positive())
            .ok_or_else(bad)?;
        for note in notes.split('+').filter(|n| *n != "r") {
            let (bare, before) = note.strip_prefix('-').map_or((note, false), |n| (n, true));
            let (bare, after) = bare.strip_suffix('-').map_or((bare, false), |n| (n, true));
            let pitch = pitch(bare).ok_or_else(bad)? + shift;
            if before && !at.is_zero() {
                let held = (parts.iter_mut())
                    .find(|p| p.4 && p.2 == pitch && p.0.checked_add(p.1) == Some(at))
                    .ok_or_else(|| format!("{word:?} is tied to nothing"))?;
                held.1 = held.1.checked_add(long).ok_or(TOO_LARGE)?;
                held.4 = after;
            } else {
                parts.push((at, long, pitch, before, after));
            }
        }
        at = at.checked_add(long).ok_or(TOO_LARGE)?;
    }
    if at != length {
        return Err(format!("the notes last {at}, the bar {length}"));
    }
    if parts
        .iter()
        .any(|p| p.4 && p.0.checked_add(p.1) != Some(length))
    {
        return Err("a tie inside the bar reaches no note".into());
    }
    Ok(parts)
}

/// `3`, `3/2`.
fn time(text: &str) -> Option<Time> {
    let (num, den) = text.split_once('/').unwrap_or((text, "1"));
    Time::new(num.parse().ok()?, den.parse().ok()?)
}

/// `C4` (middle C), `Eb3`, `E3b`, `F#5`: the MIDI number.
fn pitch(text: &str) -> Option<i32> {
    let mut chars = text.chars();
    let degree = "C D EF G A B".find(chars.next()?)? as i32;
    let (marks, octave): (String, String) = chars.partition(|c| matches!(c, '#' | 'b'));
    let bend: i32 = marks.chars().map(|c| if c == '#' { 1 } else { -1 }).sum();
    Some(12 * (octave.parse::<i32>().ok()? + 1) + degree + bend)
}

#[cfg(test)]
mod tests {
    use super::compare;

    const ABC: &str = "%abc-2.1\nX:1\nT:t\nM:3/4\nL:1/8\nQ:1/4=60\nK:F\n\
                       V:Hr\nF2 B2 c2- | c4 [FA]2 |]\nV:CB\nz6 | F,,6 |]\n";
    /// The same, the horn as written in F.
    const READING: &str = "unit 1/8\nvoice Hr -7 % in F\n1 C5:2 F5:2 G5-:2\n2 -G5:4 C5+E5:2\n\
                           voice CB -12\n1 r:6\n2 F3-:4 -F3:2\n";

    #[test]
    fn a_reading_agrees_or_each_difference_is_named() {
        let (differ, summary) = compare(ABC, READING).unwrap();
        assert_eq!(differ, Vec::<String>::new());
        assert_eq!(summary, "4 bars of 2 voices read, of 4 of 2; 0 differences");
        for (from, to, place) in [
            ("F5:2", "F#5:2", "Hr 1"),
            ("F5:2", "F5:1 r", "Hr 1"),
            ("G5-:2", "G5:2", "Hr 1"),
            ("-G5:4", "G5:4", "Hr 2"),
            ("C5+E5", "C5", "Hr 2"),
            ("-F3:2", "F3:2", ""),
        ] {
            let changed = READING.replacen(from, to, 1);
            assert_ne!(changed, READING);
            match compare(ABC, &changed) {
                Ok((differ, _)) => assert!(
                    !differ.is_empty() && differ.iter().all(|d| d.starts_with(place)),
                    "{to}: {differ:?}"
                ),
                Err(e) => assert_eq!(
                    (place, e.as_str()),
                    (
                        "",
                        "the reading: line 7: a tie inside the bar reaches no note"
                    )
                ),
            }
        }
    }

    #[test]
    fn a_reading_that_cannot_be_read_is_refused_at_its_line() {
        for (from, to, message) in [
            ("unit 1/8\n", "", "line 2: a bar before its unit and voice"),
            (
                "voice CB",
                "voice X",
                "line 5: the score has no voice \"X\"",
            ),
            ("1 C5", "7 C5", "line 3: no bar 7"),
            ("1 C5", "1 H5", "line 3: \"H5:2\" is no note"),
            ("r:6", "r:5", "line 6: the notes last 5/8, the bar 3/4"),
            ("F3-:4", "F3:4", "line 7: \"-F3:2\" is tied to nothing"),
        ] {
            let text = READING.replacen(from, to, 1);
            let refused = compare(ABC, &text).unwrap_err();
            assert_eq!(refused, format!("the reading: {message}"));
        }
        let keyless = ABC.replacen("K:F\n", "", 1);
        let refused = compare(&keyless, READING).unwrap_err();
        assert!(refused.starts_with("the score: "), "{refused}");
    }
}
