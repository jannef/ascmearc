//! The text forms of a piece, for snapshots and for reading (design §7.5): stable, one thing
//! a line, diffable. `docs/dev/music.md` "The timeline's dump" explains the notation.

use std::fmt::Write;

use crate::expand::{Grace, Item, Mark, Timeline};

/// The whole Timeline: its bars, tempos, every item of every voice with its marks and
/// graces, and what was ignored.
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

/// The notes alone, the corpus's `.expect` notation (design §15.2): for each voice, one line
/// a sounding note, `onset length pitch`, in the voice's order.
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
