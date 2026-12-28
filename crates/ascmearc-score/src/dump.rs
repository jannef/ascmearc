//! The text forms of a piece, for snapshots and for reading: stable, one thing a line,
//! diffable.

use core::fmt::Write;

use crate::expand::{Grace, Item, Mark, Pitch, Timeline};
use crate::perform;
use crate::report::Compiled;
use crate::score::{ChanParam, NoteParam};
use crate::time::Time;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

/// The whole Timeline: its bars, tempos, every item of every voice with its marks and
/// graces, and what was ignored. Read as below (the notes on the right are not printed):
///
/// ```text
/// timeline  1 voices  2 bars  length 2  notes 5   the counts
/// bar     1    pass 1   at 0          meter 1     each bar as played: number, pass, start, meter (or free)
/// tempo   0          1/4=100                     a tempo mark: time, beat = beats a minute
/// voice 1 "Name"                                 a voice: its id and name
///   0          +1/4      C4 !p! (                an item: time, +advance, notes, marks
///   1/4        +1/4      [C4+1/2 E4]             a chord; a note's own length after + when it is not the advance
///   1/2        +1/4 &1   grace{G4*1/2} D4        a layer (overlay); grace notes with their written lengths
///   3/4        +1/4      held )                  every note tied into the item before
///   1          +1        rest                    a rest
/// ignored !upbow! 1, chord symbol 1              what was read and not played, or `none`
/// ```
pub fn timeline(t: &Timeline) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "timeline  {} voices  {} bars  length {}  notes {}",
        t.voices.len(),
        t.bars.len(),
        t.length,
        t.note_count()
    );
    for b in &t.bars {
        let meter = b.meter.map_or("free".to_string(), |m| m.to_string());
        let _ = writeln!(
            out,
            "bar     {:<4} pass {:<3} at {:<10} meter {meter}",
            b.number,
            b.pass,
            b.start.to_string()
        );
    }
    for q in &t.tempo {
        let _ = writeln!(out, "tempo   {:<10} {}={}", q.at.to_string(), q.beat, q.bpm);
    }
    for v in &t.voices {
        let _ = writeln!(out, "voice {} \"{}\"", v.id, v.name);
        for item in &v.items {
            let _ = writeln!(out, "  {}", self::item(item));
        }
    }
    if t.ignored.is_empty() {
        out.push_str("ignored none\n");
    } else {
        let list: Vec<String> = t.ignored.iter().map(|(n, c)| format!("{n} {c}")).collect();
        let _ = writeln!(out, "ignored {}", list.join(", "));
    }
    for w in &t.warnings {
        let _ = writeln!(out, "warning {w}");
    }
    if t.enharmonic_ties > 0 {
        let _ = writeln!(out, "enharmonic ties {}", t.enharmonic_ties);
    }
    out
}

/// One item: `1/4  +1/8  [C4 E4+1/4] !staccato! (`. A note's own length follows it when it
/// is not the item's advance; `&1` is an overlay's layer.
fn item(item: &Item) -> String {
    let mut s = format!(
        "{:<10} +{:<8}",
        item.at.to_string(),
        item.length.to_string()
    );
    if item.layer > 0 {
        let _ = write!(s, " &{}", item.layer);
    }
    for g in &item.graces {
        s.push(' ');
        s.push_str(&grace(g));
    }
    s.push(' ');
    if item.rest {
        s.push_str("rest");
    } else if item.notes.is_empty() {
        s.push_str("held");
    } else {
        let notes: Vec<String> = item
            .notes
            .iter()
            .map(|n| {
                let mut x = n.pitch.to_string();
                if n.length != item.length {
                    let _ = write!(x, "+{}", n.length);
                }
                for m in &n.marks {
                    let _ = write!(x, "{}", mark(m));
                }
                x
            })
            .collect();
        if notes.len() == 1 {
            s.push_str(&notes[0]);
        } else {
            let _ = write!(s, "[{}]", notes.join(" "));
        }
    }
    for m in &item.marks {
        s.push(' ');
        s.push_str(&mark(m));
    }
    s
}

fn mark(m: &Mark) -> String {
    match m {
        Mark::Decoration(name) => format!("!{name}!"),
        Mark::SlurStart { dotted: false } => "(".into(),
        Mark::SlurStart { dotted: true } => ".(".into(),
        Mark::SlurEnd { dotted: false } => ")".into(),
        Mark::SlurEnd { dotted: true } => ".)".into(),
    }
}

/// `grace{G4 A4*1/2}`, `acciaccatura{G4}`; a chord of grace notes in brackets.
fn grace(g: &Grace) -> String {
    let notes: Vec<String> = g
        .notes
        .iter()
        .map(|n| {
            let pitches: Vec<String> = n.pitches.iter().map(|p| p.to_string()).collect();
            let mut x = if pitches.len() == 1 {
                pitches[0].clone()
            } else {
                format!("[{}]", pitches.join(" "))
            };
            if n.length != crate::time::Time::WHOLE {
                let _ = write!(x, "*{}", n.length);
            }
            x
        })
        .collect();
    let kind = if g.acciaccatura {
        "acciaccatura"
    } else {
        "grace"
    };
    format!("{kind}{{{}}}", notes.join(" "))
}

/// The notes alone: for each voice, `voice ID`, then one line a sounding note, `onset length
/// pitch`, in the voice's order. The crate's conformance tests hold their expected notes in
/// this form.
pub fn notes(t: &Timeline) -> String {
    let mut out = String::new();
    for v in &t.voices {
        let _ = writeln!(out, "voice {}", v.id);
        for item in &v.items {
            for n in &item.notes {
                let _ = writeln!(out, "{} {} {}", item.at, n.length, n.pitch);
            }
        }
    }
    out
}

/// The event list: the piece's summary, the tempo map's segments, the channels,
/// every note, every ramp, the expressions, the replaced tempos, what was ignored, and the
/// warnings, one a line (`warning none` without): the score's events and the compile's
/// report together. `abc` is the score's text, for each note's line and column; `name` the
/// piece's.
pub fn score(compiled: &Compiled, name: &str, abc: &str) -> String {
    let (s, r) = (&compiled.score, &compiled.report);
    let mut out = String::new();
    let looped = match (s.looped, s.pass_seconds()) {
        (Some(l), Some(pass)) => format!(
            "loop from {} rest {} s  pass {} s",
            perform::position_name(l.from, &r.bars, s.length),
            l.rest,
            fraction(pass.num, pass.den)
        ),
        _ => "no loop".to_string(),
    };
    let end = s.tempo.seconds(s.tempo.end);
    let _ = writeln!(
        out,
        "score {name}  tune {}  {} bars  length {}  {}  {looped}  gain {}",
        r.tune,
        r.bars.len(),
        s.length,
        end.map_or("?".to_string(), |e| format!("{} s", fraction(e.num, e.den))),
        s.gain
    );
    let _ = writeln!(out, "grid {}  base {}", s.tempo.grid, s.tempo.base);
    let (grid, base) = (
        i64::try_from(s.tempo.grid).unwrap_or(1),
        i64::try_from(s.tempo.base).unwrap_or(1),
    );
    for seg in &s.tempo.segments {
        let at = Time::new(i64::try_from(seg.from).unwrap_or(0), grid).unwrap_or(Time::ZERO);
        let period = Time::new(i64::try_from(seg.period).unwrap_or(0), base).unwrap_or(Time::ZERO);
        let _ = writeln!(
            out,
            "tempo   {:<10} period {:<10} bar {}",
            at.to_string(),
            period.to_string(),
            perform::position_name(at, &r.bars, s.length)
        );
    }
    for (k, c) in s.channels.iter().enumerate() {
        let mut line = format!("channel {k:<3} {:<6} pan {}  gain {}", c.id, c.pan, c.gain);
        if c.players > 1 {
            let _ = write!(line, "  players {}", c.players);
        }
        if let Some(g) = c.gm {
            let _ = write!(line, "  gm {g}");
        }
        let _ = writeln!(out, "{line}");
    }
    let lines = LineTable::new(abc);
    for n in &s.notes {
        let start = r.span(n.id).map_or(0, |span| span.start);
        let (l, c) = lines.place(start as usize);
        let pitch = Pitch(n.pitch.0 >> 16);
        let _ = writeln!(
            out,
            "note    #{:<6} {:<10} +{:<10} ch{:<3} {:<5} {:>8}  {:>7} dB  bar {:<10} @{l}:{c}",
            n.id,
            n.onset.to_string(),
            n.length.to_string(),
            n.channel,
            pitch.to_string(),
            n.pitch.decimal(4),
            n.gain.to_string(),
            perform::position_name(n.onset, &r.bars, s.length)
        );
    }
    for ramp in &s.note_ramps {
        let param = match ramp.param {
            NoteParam::Gain => "gain",
            NoteParam::Pitch => "pitch",
            NoteParam::Mix => "mix",
        };
        let _ = writeln!(
            out,
            "ramp    #{:<6} {param:<5} {:<10} ..{:<10} {} → {}",
            ramp.note,
            ramp.from.to_string(),
            ramp.to.to_string(),
            ramp.start,
            ramp.end
        );
    }
    for word in &s.words {
        let (at, text) = (word.at.to_string(), &word.text);
        let _ = writeln!(out, "word    #{:<6} {at:<10} {text}", word.note);
    }
    for ramp in &s.channel_ramps {
        let param = match ramp.param {
            ChanParam::Gain => "gain",
            ChanParam::Pan => "pan",
        };
        let _ = writeln!(
            out,
            "lane    ch{:<5} {param:<5} {:<10} ..{:<10} {} → {}  bar {}",
            ramp.channel,
            ramp.from.to_string(),
            ramp.to.to_string(),
            ramp.start,
            ramp.end,
            perform::position_name(ramp.from, &r.bars, s.length)
        );
    }
    for e in &r.expressions {
        let mut line = format!(
            "expr    \"{}\"  at {}  {}",
            e.word,
            e.at,
            e.voices.join(" ")
        );
        if let Some(g) = e.gain {
            let _ = write!(line, "  gain {g}");
        }
        if let Some(g) = e.gate {
            let _ = write!(line, "  gate {g}");
        }
        if let Some(v) = e.vibrato {
            let _ = write!(line, "  vibrato {v}");
        }
        if let Some(tone) = &e.tone {
            let _ = write!(line, "  tone {tone}");
        }
        let _ = writeln!(out, "{line}  notes {}", e.notes);
    }
    for q in &r.replaced {
        let _ = writeln!(out, "replaced {} {}={}", q.at, q.beat, q.bpm);
    }
    if r.ignored.is_empty() {
        out.push_str("ignored none\n");
    } else {
        let list: Vec<String> = r.ignored.iter().map(|(n, c)| format!("{n} {c}")).collect();
        let _ = writeln!(out, "ignored {}", list.join(", "));
    }
    if r.warnings.is_empty() {
        out.push_str("warning none\n");
    }
    for w in &r.warnings {
        let _ = writeln!(out, "warning {w}");
    }
    out
}

/// `num/den` reduced, or the integer.
fn fraction(num: i128, den: i128) -> String {
    let (mut a, mut b) = (num.unsigned_abs(), den.unsigned_abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let g = i128::try_from(a.max(1)).unwrap_or(1);
    let (n, d) = (num / g, den / g);
    if d == 1 {
        n.to_string()
    } else {
        format!("{n}/{d}")
    }
}

/// Where each line of a text starts, to place a byte offset by line and column (in characters).
struct LineTable<'a> {
    text: &'a str,
    starts: Vec<usize>,
}

impl<'a> LineTable<'a> {
    fn new(text: &'a str) -> LineTable<'a> {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        LineTable { text, starts }
    }

    fn place(&self, offset: usize) -> (usize, usize) {
        let line = self.starts.partition_point(|&s| s <= offset);
        let start = self.starts[line - 1];
        let column = self
            .text
            .get(start..offset)
            .map_or(0, |s| s.chars().count());
        (line, column + 1)
    }
}
