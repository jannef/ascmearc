//! `cargo xtask music PIECE.abc --against FOLDER`: a transcription as it is played, against the
//! pages it was typed from. `music_compare` sets what is written against what was read; this mode
//! sets what sounds against it: the performed score's notes, after ties, ornaments, and rolls. So
//! it hears what a reader of the `.abc` cannot see: an accidental that reaches further than the
//! print's, a roll that turns into a trill.
//!
//! A note of the pages must start where it stands and be struck once, however many ties hold it;
//! a tremolo or a trill may strike it again. Any other note the piece plays is a difference: the
//! only ones allowed are those of an ornament the pages have (small notes, the second note of a
//! trill or tremolo). Lengths, loudness, and marks are not compared, since the performance shapes
//! them. A voice of the pages is compared in all their bars, resting where a system leaves it out.
//!
//! The pages are the folder's `p*.txt`, in the order of their names, typed as printed; the form is
//! in `assets/music/README.md` "Proofreading".

use std::collections::{BTreeMap, BTreeSet};

use ascmearc_score::expand::Pitch;
use ascmearc_score::report::Compiled;
use ascmearc_score::time::Time;

/// A note of the pages: its ties joined.
struct Held {
    from: Time,
    to: Time,
    pitch: i32,
    /// Small notes before it, or a chord broken: it may start late.
    late: bool,
    /// A tremolo's or a trill's: struck again as long as it lasts.
    again: bool,
    /// The second note of a trill, or of a tremolo between two.
    with: BTreeSet<i32>,
}

impl Held {
    /// Whether the sound at a time and pitch is its start.
    fn starts(&self, (at, pitch): &(Time, i32)) -> bool {
        let late = self.late && *at > self.from && *at < self.to;
        *pitch == self.pitch && (*at == self.from || late)
    }
}

/// A small note, to be heard between the notes beside it.
struct Small {
    from: Time,
    to: Time,
    pitch: i32,
}

/// What the pages have for one voice of the score.
#[derive(Default)]
struct Part {
    held: Vec<Held>,
    small: Vec<Small>,
}

/// What the pages have.
#[derive(Default)]
struct Pages {
    parts: BTreeMap<String, Part>,
    /// Each bar's length, from bar 1.
    bars: Vec<Time>,
}

/// The performed piece against its pages, each a name and its text: a line for each place they
/// differ, and the summary.
pub fn compare(
    played: &Compiled,
    pages: &[(String, String)],
) -> Result<(Vec<String>, String), String> {
    let pages = read(pages)?;
    let mut starts = BTreeMap::new();
    for bar in &played.report.bars {
        starts.entry(bar.number).or_insert(bar.start);
    }
    let mut clock = Vec::new();
    let mut at = Time::ZERO;
    for (i, length) in pages.bars.iter().enumerate() {
        let number = i as u32 + 1;
        if starts.get(&number) != Some(&at) {
            return Err(format!(
                "bar {number} of the pages is at {at}, not the score's"
            ));
        }
        clock.push(at);
        at = plus(at, *length)?;
    }
    let mut differ = Vec::new();
    let mut absent = Vec::new();
    let mut count = 0;
    for (id, part) in &pages.parts {
        let Some(channel) = played.score.channels.iter().position(|c| c.id == *id) else {
            absent.push(id.as_str());
            continue;
        };
        let sounds: Vec<(Time, i32)> = (played.score.notes.iter())
            .filter(|n| usize::from(n.channel) == channel && n.onset < at)
            .map(|n| (n.onset, n.pitch.raw() >> 16))
            .collect();
        count += part.held.len() + part.small.len();
        let mut wrong: Vec<(Time, String)> = Vec::new();
        for held in &part.held {
            let inside = |n: &&(Time, i32)| n.0 >= held.from && n.0 < held.to;
            if !sounds.iter().any(|n| held.starts(n)) {
                wrong.push((held.from, format!("{} is not played", Pitch(held.pitch))));
            }
            for with in &held.with {
                if !sounds.iter().filter(inside).any(|n| n.1 == *with) {
                    wrong.push((held.from, format!("{} is not played", Pitch(*with))));
                }
            }
        }
        // What the pages do not account for: first their notes struck once, then the small notes,
        // which may be of the same pitch as the trill they end, then the trills and tremolos.
        let mut left = sounds;
        for held in part.held.iter().filter(|h| !h.again) {
            if let Some(i) = left.iter().position(|n| held.starts(n)) {
                left.remove(i);
            }
        }
        for small in &part.small {
            let near = |n: &(Time, i32)| n.1 == small.pitch && n.0 >= small.from && n.0 < small.to;
            match left.iter().position(near) {
                Some(i) => drop(left.remove(i)),
                None => {
                    let line = format!("the small {} is not played", Pitch(small.pitch));
                    wrong.push((small.from, line));
                }
            }
        }
        for held in part.held.iter().filter(|h| h.again) {
            left.retain(|(at, pitch)| {
                *at < held.from
                    || *at >= held.to
                    || (*pitch != held.pitch && !held.with.contains(pitch))
            });
        }
        let extra = |(at, pitch)| (at, format!("{} is played and not typed", Pitch(pitch)));
        wrong.extend(left.into_iter().map(extra));
        wrong.sort();
        for (at, what) in wrong {
            let bar = clock.partition_point(|start| *start <= at);
            let into = at.checked_sub(clock[bar - 1]).ok_or(TOO_LARGE)?;
            differ.push(format!("{id} {bar}: {what}, at {into}"));
        }
    }
    let mut summary = format!(
        "{count} notes of {} voices in {} bars as played; {} differences",
        pages.parts.len() - absent.len(),
        clock.len(),
        differ.len()
    );
    let untyped = (played.score.channels.iter()).filter(|c| !pages.parts.contains_key(&c.id));
    let untyped: Vec<&str> = untyped.map(|c| c.id.as_str()).collect();
    for (whose, ids) in [("the pages", absent), ("the score", untyped)] {
        if !ids.is_empty() {
            summary += &format!("; only {whose} have: {}", ids.join(" "));
        }
    }
    Ok((differ, summary))
}

const TOO_LARGE: &str = "a time too large";

fn plus(a: Time, b: Time) -> Result<Time, String> {
    a.checked_add(b).ok_or_else(|| TOO_LARGE.to_string())
}

/// A voice across the pages.
struct Line {
    /// Its voice in the score.
    id: String,
    /// Semitones from written to sounding, but where `T=` says otherwise.
    shift: i32,
    held: Vec<Held>,
    small: Vec<Small>,
    /// Where the last note or rest started.
    last: Time,
    /// The last notes, as written: their places in `held`, and whether a tie leads on from them.
    before: Vec<(Written, usize, bool)>,
}

/// A written note: its letter and octave, and its alteration in semitones.
type Written = ((char, i32), i32);

/// One voice's music in one system.
struct Music {
    voice: String,
    /// `p20.txt: line 7`.
    place: String,
    /// The number of its first bar, from 0, and how many there are.
    first: usize,
    bars: usize,
    words: Vec<String>,
}

fn read(files: &[(String, String)]) -> Result<Pages, String> {
    let mut lines: BTreeMap<String, Line> = BTreeMap::new();
    let mut bars: Vec<Time> = Vec::new();
    let mut meter = None;
    let mut music: Vec<Music> = Vec::new();
    let (mut first, mut open) = (0, false);
    for (file, text) in files {
        for (i, line) in text.lines().enumerate() {
            let place = format!("{file}: line {}", i + 1);
            let wants = |what: &str| format!("{place}: {what}");
            let line = if line.starts_with('#') { "" } else { line };
            let words = split(line.split(" #").next().unwrap_or(""));
            let Some(head) = words.first() else { continue };
            let number = |i: usize| words.get(i).and_then(|w| w.parse::<usize>().ok());
            match head.as_str() {
                "voice" => {
                    let id = words.get(1).cloned().unwrap_or_default();
                    let shift = words.get(2).and_then(|n| n.parse().ok());
                    let shift = shift.ok_or_else(|| wants("voice ID SEMITONES"))?;
                    let of = words.get(3).unwrap_or(&id).clone();
                    lines.insert(id, Line::new(of, shift));
                }
                "bars" => {
                    let count = number(1).ok_or_else(|| wants("bars COUNT"))?;
                    (first, open) = (bars.len(), false);
                    bars.resize(first + count, meter.unwrap_or(Time::ZERO));
                }
                "meter" => {
                    let bar = number(1).filter(|n| (1..=bars.len() - first).contains(n));
                    let length = words.get(2).and_then(|w| time(w));
                    let (Some(bar), Some(length)) = (bar, length) else {
                        return Err(wants("meter BAR 6/8, its bar counted in the system"));
                    };
                    meter = Some(length);
                    bars[first + bar - 1..].fill(length);
                }
                "w:" | "i:" => {}
                head => match head.strip_prefix('@') {
                    Some(voice) => {
                        open = true;
                        music.push(Music {
                            voice: voice.to_string(),
                            place,
                            first,
                            bars: bars.len() - first,
                            words: words[1..].to_vec(),
                        });
                    }
                    None if open => music.last_mut().expect("open").words.extend(words),
                    None => return Err(wants("music before its @VOICE")),
                },
            }
        }
    }
    let mut clock = vec![Time::ZERO];
    for length in &bars {
        clock.push(plus(clock[clock.len() - 1], *length)?);
    }
    for m in &music {
        let line = (lines.entry(m.voice.clone())).or_insert_with(|| Line::new(m.voice.clone(), 0));
        let clock = &clock[m.first..=m.first + m.bars];
        play(line, m, clock).map_err(|e| format!("{}: {} {e}", m.place, m.voice))?;
    }
    let mut pages = Pages {
        bars,
        ..Pages::default()
    };
    for line in lines
        .into_values()
        .filter(|l| l.last > Time::ZERO || !l.held.is_empty())
    {
        let part = pages.parts.entry(line.id).or_default();
        part.held.extend(line.held);
        part.small.extend(line.small);
    }
    Ok(pages)
}

impl Line {
    fn new(id: String, shift: i32) -> Line {
        Line {
            id,
            shift,
            held: Vec::new(),
            small: Vec::new(),
            last: Time::ZERO,
            before: Vec::new(),
        }
    }
}

/// The words of a line: `[tr Bb]` is one, each closing brace stands alone.
fn split(line: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut inside = false;
    for c in line.chars() {
        inside = (inside || c == '[') && c != ']';
        match c {
            '}' => words.extend(["}".to_string(), String::new()]),
            c if c.is_whitespace() && !inside => words.push(String::new()),
            c => words.last_mut().expect("never empty").push(c),
        }
    }
    words.retain(|w| !w.is_empty());
    words
}

/// Adds the music of one system, whose bar lines are at `clock`, to `line`.
fn play(line: &mut Line, music: &Music, clock: &[Time]) -> Result<(), String> {
    let mut words: Vec<&str> = music.words.iter().rev().map(String::as_str).collect();
    let mut signature = BTreeMap::new();
    let mut marked: BTreeMap<(char, i32), i32> = BTreeMap::new();
    let mut shift = line.shift;
    let mut length = Time::ZERO;
    let (mut strokes, mut tuplet, mut trill) = (false, None, None);
    let mut broken = false;
    // Small notes: whether we read them, and those that wait for the end of the next note.
    let (mut small, mut waiting) = (false, Vec::new());
    let mut bar = 0;
    let mut at = clock[0];
    let (mut this, mut before): (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
    if line.before.iter().any(|(_, i, _)| line.held[*i].to != at) {
        line.before.clear();
    }
    while let Some(word) = words.pop() {
        let wrong = |what: &str| format!("bar {}: {word:?} {what}", music.first + bar + 1);
        if bar == music.bars {
            return Err(wrong("after the system's last bar"));
        }
        let end = clock[bar + 1];
        if word == "%" {
            words.extend(before.iter().rev());
            continue;
        }
        let rests = word.strip_prefix('R').and_then(|n| n.parse::<usize>().ok());
        if let Some(rests) = rests {
            if at != clock[bar] || bar + rests > music.bars {
                return Err(wrong("does not rest whole bars of the system"));
            }
            bar += rests - 1;
            (line.last, at) = (clock[bar], clock[bar + 1]);
            line.before.clear();
            this = vec!["R1"];
            // The bar line after it may be left out.
            if words.last() != Some(&"|") {
                words.push("|");
            }
            continue;
        }
        if word == "|" {
            if at != clock[bar + 1] {
                let long = at.checked_sub(clock[bar]).ok_or(TOO_LARGE)?;
                return Err(wrong(&format!("after {long}, which does not fill the bar")));
            }
            bar += 1;
            marked.clear();
            before = std::mem::take(&mut this);
            continue;
        }
        this.push(word);
        // The marks before a note say nothing here but for the trills.
        let mut word = word;
        while let Some((mark, rest)) = word.strip_prefix('[').and_then(|w| w.split_once(']')) {
            broken |= mark == "arp";
            if let Some(upper) = mark.strip_prefix("tr") {
                trill = Some(upper.trim());
            }
            word = rest;
        }
        match word {
            "" | "(" | ")" => continue,
            "}" if small => {
                small = false;
                continue;
            }
            "}" if tuplet.take().is_some() => continue,
            "gr{" => {
                small = true;
                continue;
            }
            "/" | "/8" | "/16" | "/32" => {
                strokes = word != "/";
                continue;
            }
            "sig" => {
                let sharps = words.pop().unwrap_or("");
                this.push(sharps);
                let sharps: i32 = sharps.parse().map_err(|_| wrong("SHARPS, flats below 0"))?;
                let (order, by) = if sharps < 0 {
                    ("BEADGCF", -1)
                } else {
                    ("FCGDAEB", 1)
                };
                let altered = order.chars().take(sharps.unsigned_abs() as usize);
                signature = altered.map(|c| (c, by)).collect();
                continue;
            }
            _ => {}
        }
        if let Some(to) = word.strip_prefix("T=") {
            shift = crook(to).ok_or_else(|| wrong("is no transposition"))?;
            continue;
        }
        if let Some(count) = word.strip_prefix('{') {
            tuplet = Some(times(count).ok_or_else(|| wrong("is no tuplet"))?);
            continue;
        }
        // A note, a chord, or a rest.
        let (notes, long) = word.split_once(':').unwrap_or((word, ""));
        let (long, tie) = long.strip_suffix('-').map_or((long, false), |l| (l, true));
        let (notes, tie) = notes.strip_suffix('-').map_or((notes, tie), |n| (n, true));
        let notes = notes.strip_prefix('-').unwrap_or(notes);
        // A small note's length says nothing, not even of the next note's.
        if !long.is_empty() && !small {
            let whole = end.checked_sub(clock[bar]).ok_or(TOO_LARGE)?;
            length = lasts(long, whole).ok_or_else(|| wrong("has no length we know"))?;
        }
        let two = notes.matches('~').count() == 2;
        let mut chord = Vec::new();
        let mut only = Vec::new();
        for note in notes
            .split(['+', '~'])
            .filter(|n| !n.is_empty() && *n != "r")
        {
            let (place, mark) = written(note).ok_or_else(|| wrong("is no note"))?;
            // As a player reads: its own accidental, the bar's, the tied note's, the signature's.
            let held = (line.before.iter())
                .find(|((p, _), _, tie)| *tie && *p == place && at == clock[bar]);
            let bend = mark
                .or_else(|| marked.get(&place).copied())
                .or_else(|| held.map(|((_, bend), ..)| *bend))
                .unwrap_or_else(|| signature.get(&place.0).copied().unwrap_or(0));
            if mark.is_some() {
                marked.insert(place, bend);
            }
            if notes.contains(&format!("~{note}")) {
                only.push(place);
            }
            chord.push((place, bend));
        }
        let sounds = |(place, bend): Written| sounding(place, bend) + shift;
        if small {
            line.small.extend(chord.iter().map(|n| Small {
                from: line.last,
                to: end,
                pitch: sounds(*n),
            }));
            waiting.extend(line.small.len() - chord.len()..line.small.len());
            continue;
        }
        let lasts = tuplet.map_or(Some(length), |t: Time| length.checked_mul(t));
        let to = plus(at, lasts.ok_or(TOO_LARGE)?)?;
        if to > end || to == at {
            return Err(wrong("does not fit into the bar"));
        }
        let from = std::mem::replace(&mut at, to);
        line.last = from;
        let late = std::mem::take(&mut broken) || !waiting.is_empty();
        for i in waiting.drain(..) {
            line.small[i].to = to;
        }
        let trill = trill.take();
        let mut with = BTreeSet::new();
        if two {
            with.insert(sounds(chord.pop().ok_or_else(|| wrong("is no tremolo"))?));
        }
        if let (Some(upper), Some(((letter, octave), _))) =
            (trill.filter(|u| !u.is_empty()), chord.last())
        {
            // The upper note stands beside the trilled one, in the next octave above a B.
            let octave = octave + i32::from(*letter == 'B');
            let upper = written(&format!("{upper}{octave}")).ok_or_else(|| wrong("[tr NOTE]"))?;
            with.insert(sounds((upper.0, upper.1.unwrap_or(0))));
        }
        let again = strokes || two || trill.is_some();
        let old = std::mem::take(&mut line.before);
        for note in chord {
            // `~` is a tie to that note alone, and to no other of its chord.
            let chosen = !two && !only.is_empty();
            let held = old.iter().find(|(before, _, tie)| {
                *before == note && if chosen { only.contains(&note.0) } else { *tie }
            });
            let i = match held {
                Some((_, i, _)) => {
                    line.held[*i].to = to;
                    line.held[*i].again |= again;
                    line.held[*i].with.extend(&with);
                    *i
                }
                None => {
                    line.held.push(Held {
                        from,
                        to,
                        pitch: sounds(note),
                        late,
                        again,
                        with: with.clone(),
                    });
                    line.held.len() - 1
                }
            };
            line.before.push((note, i, tie));
        }
    }
    if bar != music.bars {
        return Err(format!("has {bar} bars of the system's {}", music.bars));
    }
    Ok(())
}

/// `C4` (middle C), `Bb3`, `An2`, `F##5`: the place, and the accidental if it has one.
fn written(note: &str) -> Option<((char, i32), Option<i32>)> {
    let letter = note.chars().next().filter(|c| ('A'..='G').contains(c))?;
    let octave = note.chars().last()?.to_digit(10)? as i32;
    let bend = match &note[1..note.len() - 1] {
        "" => None,
        "n" => Some(0),
        "#" => Some(1),
        "x" | "##" => Some(2),
        "b" => Some(-1),
        "bb" => Some(-2),
        _ => return None,
    };
    Some(((letter, octave), bend))
}

/// The MIDI number, before the transposition.
fn sounding((letter, octave): (char, i32), bend: i32) -> i32 {
    let degree = "C D EF G A B".find(letter).unwrap_or(0) as i32;
    12 * (octave + 1) + degree + bend
}

/// What a tuplet's note is of its written length: `3` in the time of 2, or `7:4`.
fn times(count: &str) -> Option<Time> {
    let mut numbers = count.split(':').map(|n| n.parse::<i64>().ok());
    let count = numbers.next()??;
    let of = match numbers.next() {
        Some(of) => of?,
        None => match count {
            2 => 3,
            3 => 2,
            5..=7 => 4,
            _ => return None,
        },
    };
    Time::new(of, count)
}

/// `q.`: a note's name and its dots; `bar`: the whole bar; `5/16`.
fn lasts(name: &str, bar: Time) -> Option<Time> {
    if name == "bar" {
        return Some(bar);
    }
    if name.contains('/') {
        return time(name);
    }
    let bare = name.trim_end_matches('.');
    let part = match bare {
        "w" => 1,
        "h" => 2,
        "q" => 4,
        "e" => 8,
        "s" => 16,
        "t" => 32,
        "x" => 64,
        _ => return None,
    };
    let dots = 1 << (name.len() - bare.len());
    Time::new(2 * dots - 1, dots * part)
}

/// `T=F`, a horn's crook, all of them downward; or the semitones, `T=-7`.
fn crook(name: &str) -> Option<i32> {
    Some(match name {
        "F" => -7,
        "E" => -8,
        "Eb" => -9,
        "D" => -10,
        "C" => -12,
        _ => return name.parse().ok(),
    })
}

/// `6/8`.
fn time(text: &str) -> Option<Time> {
    let (num, den) = text.split_once('/')?;
    Time::new(num.parse().ok()?, den.parse().ok()?)
}

#[cfg(test)]
mod tests {
    use ascmearc_score::expand::Limits;
    use ascmearc_score::perform::file::{Defaults, Performance};
    use ascmearc_score::perform::{Sources, compile_piece};
    use ascmearc_score::report::Compiled;

    /// `music` for voice Pk in 6/8 and F major, a trill's step `step` whole notes.
    fn played(music: &str, step: &str) -> Compiled {
        let abc = format!("%abc-2.1\nX:1\nT:t\nM:6/8\nL:1/8\nQ:1/4=60\nK:F\nV:Pk\n{music}\n");
        let perf = format!("[[voice]]\nid = \"Pk\"\n[ornament]\ntrill = {{ step = {step} }}\n");
        let sources = Sources::new(&abc, &perf, "");
        let path = crate::workspace_root().join("assets/music/defaults.toml");
        let defaults: Defaults = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let file: Performance = toml::from_str(&perf).unwrap();
        compile_piece(&sources, &file, &defaults, &Limits::DEFAULT).unwrap()
    }

    fn differ(played: &Compiled, pages: &str) -> Vec<String> {
        let pages = [("p1.txt".to_string(), pages.to_string())];
        super::compare(played, &pages).unwrap().0
    }

    const ROLL: &str = "bars 3 # a roll\nmeter 1 6/8\n@Pk sig -1\n[tr] C3:h.- | C3:h.- | C3:h. |\n";

    #[test]
    fn a_tied_roll_is_one_stroke_and_its_upper_note_a_difference() {
        let music = "TC,6-|TC,6-|TC,6|]";
        assert_eq!(differ(&played(music, "64"), ROLL), Vec::<String>::new());
        let trilled = differ(&played(music, "\"1/2\""), ROLL);
        assert_eq!(trilled, ["Pk 1: D3 is played and not typed, at 1/2"]);
        // The pages' own trill may have it.
        let trill = ROLL.replace("[tr]", "[tr D]");
        assert_eq!(
            differ(&played(music, "\"1/2\""), &trill),
            Vec::<String>::new()
        );
        // Struck again, where the print has a tie.
        let struck = differ(&played("C,6|C,6-|C,6|]", "64"), &ROLL.replace("[tr] ", ""));
        assert_eq!(struck, ["Pk 2: C3 is played and not typed, at 0"]);
    }

    #[test]
    fn a_missed_natural_is_named() {
        // The print's natural holds for its bar and its octave, and no further.
        let pages = "bars 2\nmeter 1 6/8\n@Pk sig -1\nBn3:q B3:e B2:q. | B3:h. |\n";
        let right = "=B,2B,_B,,3|B,6|]";
        assert_eq!(differ(&played(right, "64"), pages), Vec::<String>::new());
        assert_eq!(
            differ(&played("=B,2_B,B,,3|B,6|]", "64"), pages),
            [
                "Pk 1: A#3 is played and not typed, at 1/4",
                "Pk 1: B3 is not played, at 1/4"
            ]
        );
    }

    #[test]
    fn small_notes_tuplets_and_transpositions_are_read() {
        let music = "C{D}C(3C{E}DEz z|!fermata!D6|]";
        let pages = "voice Drum 0 Pk\nbars 2\nmeter 1 6/8\n@Drum sig 0 T=F\n\
                     G4:e gr{ A4:s } G4 {3 G4:e gr{ B4:s } [più f] A4 B4 } r r | \
                     A4:h. |\n";
        assert_eq!(differ(&played(music, "64"), pages), Vec::<String>::new());
        let plain = pages.replace("gr{ A4:s }", "");
        assert_eq!(differ(&played(music, "64"), &plain).len(), 1);
    }

    #[test]
    fn pages_that_cannot_be_read_are_refused_at_their_place() {
        for (from, to, message) in [
            (
                "C3:h. |",
                "C3:h |",
                "p1.txt: line 3: Pk bar 3: \"|\" after 1/2, which does not fill the bar",
            ),
            (
                "[tr] C3",
                "[tr] H3",
                "p1.txt: line 3: Pk bar 1: \"H3:h.-\" is no note",
            ),
            (
                "C3:h. |",
                "",
                "p1.txt: line 3: Pk has 2 bars of the system's 3",
            ),
            ("@Pk", "Pk", "p1.txt: line 3: music before its @VOICE"),
            ("6/8", "3/4 ", ""),
            (
                "6/8",
                "4/4",
                "p1.txt: line 3: Pk bar 1: \"|\" after 3/4, which does not fill the bar",
            ),
        ] {
            let pages = [("p1.txt".to_string(), ROLL.replacen(from, to, 1))];
            let refused = super::compare(&played("C,6-|C,6-|C,6|]", "64"), &pages);
            assert_eq!(refused.err().unwrap_or_default(), message);
        }
    }
}
