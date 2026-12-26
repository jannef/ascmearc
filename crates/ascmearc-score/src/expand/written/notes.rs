//! Notes, chords, rests, grace notes, tuplets, broken rhythm, and decorations: the items of
//! a voice's written music, their lengths and pitches (§4.1 to §4.17).

use super::bars::bar_rest_alone;
use super::{Broken, R, WItem, WNote, Walker, overflow, problem};
use crate::abc::ast::{
    BrokenRhythm, Chord, Decoration, GraceItem, Length, Mark as AstMark, Note, Span, Tuplet,
};
use crate::abc::decoration::{self, Support};
use crate::expand::Problem;
use crate::expand::key::{self, Shift};
use crate::expand::timeline::{Grace, GraceNote, Mark, Pitch};
use crate::time::Time;
use alloc::string::ToString;
use alloc::vec::Vec;

impl Walker {
    pub(super) fn decoration(&mut self, d: &Decoration) -> R<()> {
        let name = match &d.mark {
            AstMark::Staccato => "staccato".to_string(),
            AstMark::Named(n) => n.clone(),
        };
        if played(d) {
            let i = self.current();
            let v = &mut self.voices[i];
            let name = canonical(&name);
            if matches!(name, "crescendo)" | "diminuendo)") {
                // §4.14: `!crescendo)!` ends a crescendo and stands after its last note.
                let Some((bar, item)) = v.last else {
                    return Err(problem(
                        d.span,
                        "4.14",
                        "decoration",
                        format!(
                            "!{name}! ends a hairpin, and stands after its last note: here no \
                             note of the bar comes before it"
                        ),
                    ));
                };
                v.bars[bar].items[item]
                    .marks
                    .push(Mark::Decoration(name.to_string()));
            } else {
                v.marks.push((Mark::Decoration(name.to_string()), d.span));
            }
        } else {
            self.ignore(&format!("!{name}!"));
        }
        Ok(())
    }

    pub(super) fn tuplet(&mut self, t: &Tuplet) -> R<()> {
        let i = self.current();
        let v = &mut self.voices[i];
        let p = i64::from(t.p);
        // §4.13: an unwritten q takes the default of its p: 3 for 2, 4, and 8; 2 for 3 and 6;
        // and for 5, 7, and 9, 3 in compound time and 2 otherwise.
        let q = match t.q {
            Some(q) => i64::from(q),
            None => match t.p {
                2 | 4 | 8 => 3,
                3 | 6 => 2,
                _ if v.compound => 3,
                _ => 2,
            },
        };
        let r = t.r.unwrap_or(t.p);
        if q == 0 || r == 0 {
            return Err(problem(
                t.span,
                "4.13",
                "tuplet",
                "a tuplet of no notes or no time".into(),
            ));
        }
        v.tuplets.push((r, q, p, t.span));
        Ok(())
    }

    pub(super) fn grace(&mut self, g: &crate::abc::ast::Grace) -> R<()> {
        let i = self.current();
        let v = &mut self.voices[i];
        let layer = v.layer() as usize;
        let mut notes: Vec<GraceNote> = Vec::new();
        let mut pending: Option<(Time, Time)> = None;
        for item in &g.items {
            let (written, mut length) = match item {
                GraceItem::Note(n) => {
                    let f = factor(&n.length).ok_or_else(|| overflow(n.span))?;
                    (vec![n], f)
                }
                GraceItem::Chord(c) => {
                    let f = factor(&c.length).ok_or_else(|| overflow(c.span))?;
                    let first = c
                        .notes
                        .first()
                        .and_then(|n| factor(&n.note.length))
                        .unwrap_or(Time::WHOLE);
                    (
                        c.notes.iter().map(|n| &n.note).collect(),
                        f.checked_mul(first).ok_or_else(|| overflow(c.span))?,
                    )
                }
                GraceItem::BrokenRhythm(b) => {
                    let Some(last) = notes.last_mut() else {
                        return Err(problem(
                            b.span,
                            "4.4",
                            "broken rhythm",
                            "a broken rhythm needs a note before it".into(),
                        ));
                    };
                    let (first, second) = broken_factors(b);
                    let before = last.length;
                    last.length = before.checked_mul(first).ok_or_else(|| overflow(b.span))?;
                    pending = Some((second, before));
                    continue;
                }
            };
            if let Some((second, first_length)) = pending.take() {
                if length != first_length {
                    return Err(unequal(g.span, first_length, length));
                }
                length = length.checked_mul(second).ok_or_else(|| overflow(g.span))?;
            }
            let mut pitches = Vec::new();
            for n in written {
                // A grace note reads the bar's accidentals and the key; its own accidental is
                // its own and reaches no other note.
                let letter = key::letter_index(n.letter);
                let octave = key::written_octave(n.letter, n.octave);
                let alter = match n.accidental {
                    Some(a) => key::alteration(a),
                    None => v.accidentals[layer]
                        .get(letter, octave as i32)
                        .unwrap_or(v.key[letter]),
                };
                pitches.push(Pitch(sounding(
                    key::midi(letter, octave, alter),
                    v.shift,
                    n.span,
                )?));
            }
            notes.push(GraceNote { pitches, length });
        }
        if pending.is_some() {
            return Err(problem(
                g.span,
                "4.4",
                "broken rhythm",
                "a broken rhythm needs a note after it".into(),
            ));
        }
        v.graces.push(Grace {
            acciaccatura: g.acciaccatura,
            notes,
            span: g.span,
        });
        Ok(())
    }

    pub(super) fn broken(&mut self, b: &BrokenRhythm) -> R<()> {
        let i = self.current();
        let v = &mut self.voices[i];
        let Some((bar, item)) = v.last else {
            return Err(problem(
                b.span,
                "4.4",
                "broken rhythm",
                "a broken rhythm needs a note before it".into(),
            ));
        };
        if v.broken.is_some() || v.last_broken {
            return Err(problem(
                b.span,
                "4.4",
                "broken rhythm",
                "a note in two broken rhythms: the standard does not say what that plays".into(),
            ));
        }
        let current_bar = v.overlay.as_ref().map_or(v.bars.len() - 1, |o| o.bar);
        if bar != current_bar {
            return Err(problem(
                b.span,
                "4.4",
                "broken rhythm",
                "a broken rhythm across a bar line".into(),
            ));
        }
        let (first, second) = broken_factors(b);
        let it = &mut v.bars[bar].items[item];
        let before = it.advance;
        it.advance = before.checked_mul(first).ok_or_else(|| overflow(b.span))?;
        for n in &mut it.notes {
            n.length = n
                .length
                .checked_mul(first)
                .ok_or_else(|| overflow(b.span))?;
        }
        let delta = it
            .advance
            .checked_sub(before)
            .ok_or_else(|| overflow(b.span))?;
        v.advance(delta, b.span)?;
        v.broken = Some(Broken {
            factor: second,
            first: before,
            span: b.span,
        });
        Ok(())
    }

    /// A note, a chord, or a rest (`rest` is its written factor).
    pub(super) fn item(
        &mut self,
        note: Option<&[Note]>,
        chord: Option<&Chord>,
        rest: Option<Time>,
        span: Span,
    ) -> R<()> {
        let i = self.current();
        let propagate = self.propagate;
        let v = &mut self.voices[i];
        if let Some((_, at)) = v.bar_rest {
            return Err(bar_rest_alone(at));
        }
        let layer = v.layer();
        // Written lengths, as multiples of the unit.
        let mut written: Vec<(&Note, Time, Vec<Mark>)> = Vec::new();
        let mut tie_all = false;
        let advance_factor;
        if let Some(notes) = note {
            let f = factor(&notes[0].length).ok_or_else(|| overflow(span))?;
            written.push((&notes[0], f, Vec::new()));
            advance_factor = f;
        } else if let Some(c) = chord {
            let cf = factor(&c.length).ok_or_else(|| overflow(span))?;
            tie_all = c.tie.is_some();
            for n in &c.notes {
                let f = factor(&n.note.length)
                    .and_then(|f| f.checked_mul(cf))
                    .ok_or_else(|| overflow(span))?;
                let mut marks = Vec::new();
                for d in &n.decorations {
                    let name = match &d.mark {
                        AstMark::Staccato => "staccato".to_string(),
                        AstMark::Named(n) => n.clone(),
                    };
                    if played(d) {
                        marks.push(Mark::Decoration(canonical(&name).to_string()));
                    } else {
                        *self.ignored.entry(format!("!{name}!")).or_insert(0) += 1;
                    }
                }
                written.push((&n.note, f, marks));
            }
            advance_factor = written.first().map_or(cf, |w| w.1);
        } else {
            advance_factor = rest.unwrap_or(Time::WHOLE);
        }
        let v = &mut self.voices[i];
        // The unit, then the tuplets in force.
        let mut multiplier = v.unit;
        for (_, q, p, _) in &v.tuplets {
            multiplier = multiplier
                .checked_scale(*q, *p)
                .ok_or_else(|| overflow(span))?;
        }
        for t in &mut v.tuplets {
            t.0 -= 1;
        }
        v.tuplets.retain(|t| t.0 > 0);
        let mut advance = advance_factor
            .checked_mul(multiplier)
            .ok_or_else(|| overflow(span))?;
        let mut lengths: Vec<Time> = written
            .iter()
            .map(|w| w.1.checked_mul(multiplier).ok_or_else(|| overflow(span)))
            .collect::<R<_>>()?;
        if advance.is_zero() || lengths.iter().any(|l| l.is_zero()) {
            return Err(problem(
                span,
                "4.3",
                "length",
                "a note or rest of no length".into(),
            ));
        }
        let second = v.broken.take();
        v.last_broken = second.is_some();
        if let Some(b) = second {
            if advance != b.first {
                return Err(unequal(b.span, b.first, advance));
            }
            advance = advance
                .checked_mul(b.factor)
                .ok_or_else(|| overflow(span))?;
            for l in &mut lengths {
                *l = l.checked_mul(b.factor).ok_or_else(|| overflow(span))?;
            }
        }
        let mut notes = Vec::new();
        for ((n, _, marks), length) in written.into_iter().zip(lengths) {
            let letter = key::letter_index(n.letter);
            let octave = key::written_octave(n.letter, n.octave);
            let accidentals = &mut v.accidentals[layer as usize];
            let alter = match n.accidental {
                Some(a) => {
                    let alter = key::alteration(a);
                    accidentals.set(propagate, letter, octave as i32, alter);
                    alter
                }
                None => accidentals
                    .get(letter, octave as i32)
                    .unwrap_or(v.key[letter]),
            };
            let pitch = sounding(key::midi(letter, octave, alter), v.shift, n.span)?;
            // The scale degrees around it (design §6.2: an ornament's neighbours), in the key
            // in force with the bar's accidentals.
            let degree = |letter: usize, octave: i64| {
                let alter = accidentals
                    .get(letter, octave as i32)
                    .unwrap_or(v.key[letter]);
                key::midi(letter, octave, alter) + v.shift.semitones()
            };
            let (above, below) = ((letter + 1) % 7, (letter + 6) % 7);
            let upper = degree(above, octave + i64::from(above == 0));
            let lower = degree(below, octave - i64::from(below == 6));
            notes.push(WNote {
                pitch: i64::from(pitch),
                letter,
                octave,
                explicit: n.accidental.is_some(),
                length,
                tie: tie_all || n.tie.is_some(),
                marks,
                lower,
                upper,
                span: n.span,
            });
        }
        // Marks: on a rest, only what a rest can carry.
        let mut marks = Vec::new();
        let pending = core::mem::take(&mut v.marks);
        let is_rest = rest.is_some();
        let mut dropped = Vec::new();
        for (m, at) in pending {
            if let Mark::Decoration(name) = &m
                && is_rest
                && matches!(name.as_str(), "trill(" | "trill)")
            {
                return Err(problem(
                    at,
                    "4.14",
                    "decoration",
                    format!("!{name}! is on a rest: an extended trill starts and ends on a note"),
                ));
            }
            let keep = match &m {
                Mark::Decoration(name) if is_rest => {
                    is_dynamic(name) || is_hairpin(name) || is_fermata(name)
                }
                _ => true,
            };
            if keep {
                marks.push(m);
            } else if let Mark::Decoration(name) = m {
                dropped.push(name);
            }
        }
        let graces = core::mem::take(&mut v.graces);
        let offset = v.now_in_bar();
        let bar = v.overlay.as_ref().map_or(v.bars.len() - 1, |o| o.bar);
        let item = WItem {
            offset,
            advance,
            layer,
            notes,
            rest: is_rest,
            marks,
            graces,
            syllable: None,
            span,
        };
        let target = &mut v.bars[bar];
        if target.items.is_empty() && layer == 0 {
            target.span = span;
        }
        target.items.push(item);
        v.last = Some((bar, target.items.len() - 1));
        v.advance(advance, span)?;
        for name in dropped {
            self.ignore(&format!("!{name}! on a rest"));
        }
        Ok(())
    }
}

/// `2`, `/`, `//`, `/4`, `3/2` as a multiple of the unit.
pub(super) fn factor(length: &Length) -> Option<Time> {
    let num = i64::from(length.numerator.unwrap_or(1));
    let den = match (length.slashes, length.denominator) {
        (0, _) => 1,
        (_, Some(d)) => i64::from(d),
        (s, None) => 1_i64.checked_shl(u32::from(s))?,
    };
    Time::new(num, den)
}

/// Whether a decoration is played: `.` (staccato, which §4.14 does not list by name) and the
/// names `decoration::answer` plays.
pub(super) fn played(d: &Decoration) -> bool {
    match &d.mark {
        AstMark::Staccato => true,
        AstMark::Named(name) => decoration::answer(name) == Support::Played,
    }
}

/// The canonical name of a played decoration.
pub(super) fn canonical(name: &str) -> &str {
    match name {
        "<(" => "crescendo(",
        "<)" => "crescendo)",
        ">(" => "diminuendo(",
        ">)" => "diminuendo)",
        ">" | "emphasis" => "accent",
        other => other,
    }
}

pub(super) fn is_dynamic(name: &str) -> bool {
    matches!(
        name,
        "pppp" | "ppp" | "pp" | "p" | "mp" | "mf" | "f" | "ff" | "fff" | "ffff" | "sfz"
    )
}

pub(super) fn is_hairpin(name: &str) -> bool {
    matches!(
        name,
        "crescendo(" | "crescendo)" | "diminuendo(" | "diminuendo)"
    )
}

pub(super) fn is_fermata(name: &str) -> bool {
    matches!(name, "fermata" | "invertedfermata")
}

/// The factors of a broken rhythm (§4.4): `>` is 3/2 and 1/2, `>>` 7/4 and 1/4, `>>>` 15/8
/// and 1/8; `<` the other way round.
pub(super) fn broken_factors(b: &BrokenRhythm) -> (Time, Time) {
    let den = 1_i64 << b.count;
    let long = Time::new(2 * den - 1, den).expect("a factor");
    let short = Time::new(1, den).expect("a factor");
    if b.dots_first {
        (long, short)
    } else {
        (short, long)
    }
}

pub(super) fn unequal(span: Span, first: Time, second: Time) -> Problem {
    problem(
        span,
        "4.4",
        "broken rhythm",
        format!(
            "a broken rhythm between notes of {first} and {second}: the standard defines it \
             only between notes of one length"
        ),
    )
}

pub(super) fn graces_alone(span: Span) -> Problem {
    problem(
        span,
        "4.12",
        "grace notes",
        "grace notes need a note after them".into(),
    )
}

/// The sounding pitch: the written one moved by the voice's transposition, within MIDI's
/// range.
pub(super) fn sounding(written: i64, shift: Shift, span: Span) -> R<i32> {
    let p = written + shift.semitones();
    if (0..=127).contains(&p) {
        Ok(p as i32)
    } else {
        Err(problem(
            span,
            "4.1",
            "note",
            format!("this note sounds at MIDI number {p}, outside 0 to 127"),
        ))
    }
}
