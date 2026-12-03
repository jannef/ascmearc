//! Grace notes and ornaments to notes: every one is expanded here into notes of
//! the event list, with the span of the note it decorates; nothing after the compiler knows what
//! a trill is.
//!
//! **Graces** take their time from the note before them in their layer (`takes = "before"`), or
//! from the note they grace (`"on"`) when there is nothing to take it from: the graced note is
//! the first of its layer, the item before is a rest, or the graces are longer than `most` of the
//! note before. Under `"on"`, graces longer than `most` of their own note are shortened alike,
//! exactly, to take `most` of it. A grace inside a tied note is refused by the expander, and a
//! grace before a rest here: neither has a note to grace. Each grace note sounds its whole
//! length.
//!
//! **Ornaments** are made of whole steps over the note's sounding length (its gate applied). A
//! trill fills the note with as many whole steps as fit, and what is left joins the last step,
//! which is always the main note. A mordent, a turn, and a roll play at their step and the main
//! note holds what remains; a note shorter than all their steps has them shortened alike. An
//! arpeggio delays a chord's notes, low to high; a slide is a pitch ramp into the note.

use super::Fault;
use super::notes::breathes;
use super::settings::{Grace, Ornaments};
use crate::abc::ast::Span;
use crate::expand::{ChordNote, Item, Mark, Pitch};
use crate::time::Time;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

fn names(marks: &[Mark]) -> impl Iterator<Item = &str> {
    marks.iter().filter_map(|m| match m {
        Mark::Decoration(n) => Some(n.as_str()),
        _ => None,
    })
}

fn overflow(span: Span) -> Fault {
    Fault::score(
        span,
        "4.12",
        "grace notes",
        "the grace notes of this note run past the exact arithmetic".into(),
    )
}

/// A grace note, a chord of them, placed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GraceSound {
    pub onset: Time,
    pub length: Time,
    pub pitches: Vec<Pitch>,
}

/// Where a layer's graces go, item by item.
#[derive(Clone, Debug, Default)]
pub(crate) struct Graces {
    /// How far each item's notes start late, its graces before them (`"on"`).
    pub shift: Vec<Time>,
    /// Whole notes cut from the end of each note of each item: the graces after it took them
    /// (`"before"`).
    pub cut: Vec<Vec<Time>>,
    /// Each item's grace notes.
    pub sounds: Vec<Vec<GraceSound>>,
}

/// Places the graces of a layer's items, which are sorted by time. A note's room for graces
/// is its written length less what a breath after it cuts (`breath`, `[gate].breath`), so that
/// the two together never leave it without length.
pub(crate) fn graces(run: &[Item], s: &Grace, breath: Time) -> Result<Graces, Fault> {
    let mut out = Graces {
        shift: vec![Time::ZERO; run.len()],
        cut: run
            .iter()
            .map(|i| vec![Time::ZERO; i.notes.len()])
            .collect(),
        sounds: vec![Vec::new(); run.len()],
    };
    // Where each note ends, and where a breath is: looked up, never scanned, so that a layer
    // of many graces stays linear.
    let mut ends: BTreeMap<Time, Vec<(usize, usize)>> = BTreeMap::new();
    for (j, item) in run.iter().enumerate() {
        for (m, n) in item.notes.iter().enumerate() {
            if let Some(end) = item.at.checked_add(n.length) {
                ends.entry(end).or_default().push((j, m));
            }
        }
    }
    let breaths: BTreeSet<Time> = run.iter().filter(|i| breathes(i)).map(|i| i.at).collect();
    // A note's written length less the breath after it, if that leaves some.
    let room = |at: Time, length: Time| -> Option<Time> {
        let end = at.checked_add(length)?;
        let cut = if breaths.contains(&end) {
            breath
        } else {
            Time::ZERO
        };
        length.checked_sub(cut)
    };
    for (k, item) in run.iter().enumerate() {
        let Some(first) = item.graces.first() else {
            continue;
        };
        let span = first.span;
        if item.notes.is_empty() {
            return Err(Fault::score(
                span,
                "4.12",
                "grace notes",
                "grace notes before a rest: they grace the note after them, and a rest has none"
                    .into(),
            ));
        }
        // Each grace note's length, as written times the grace unit.
        let mut written: Vec<(Time, &[Pitch])> = Vec::new();
        for g in &item.graces {
            let unit = if g.acciaccatura {
                s.acciaccatura
            } else {
                s.length
            };
            for n in &g.notes {
                let len = n.length.checked_mul(unit).ok_or_else(|| overflow(span))?;
                written.push((len, &n.pitches));
            }
        }
        let total = written
            .iter()
            .try_fold(Time::ZERO, |a, w| a.checked_add(w.0))
            .ok_or_else(|| overflow(span))?;
        // The notes before that end where this item starts, and the room in the shortest (less
        // what graces of its own took, and the breath before this item).
        let mut before: Vec<(usize, usize)> = Vec::new();
        let mut shortest: Option<Time> = None;
        let previous = k.checked_sub(1).map(|j| &run[j]);
        if previous.is_some_and(|p| !p.rest) {
            for &(j, m) in ends.get(&item.at).into_iter().flatten() {
                let other = &run[j];
                let n = &other.notes[m];
                before.push((j, m));
                let own = room(other.at, n.length)
                    .and_then(|x| x.checked_sub(out.shift[j]))
                    .ok_or_else(|| overflow(span))?;
                shortest = Some(shortest.map_or(own, |x: Time| x.min(own)));
            }
        }
        let space = shortest
            .map(|x| x.checked_mul(s.most).ok_or_else(|| overflow(span)))
            .transpose()?;
        let takes_before = !s.on && space.is_some_and(|r| r.is_positive() && total <= r);
        let (start, scale) = if takes_before {
            for &(j, m) in &before {
                out.cut[j][m] = total;
            }
            let start = item.at.checked_sub(total).ok_or_else(|| overflow(span))?;
            (start, Time::WHOLE)
        } else {
            // A note the breath after it leaves no room is refused for the breath, later.
            let own = item
                .notes
                .iter()
                .map(|n| {
                    room(item.at, n.length)
                        .filter(|r| r.is_positive())
                        .unwrap_or(n.length)
                })
                .min()
                .expect("a note: checked above");
            let most = own.checked_mul(s.most).ok_or_else(|| overflow(span))?;
            let taken = total.min(most);
            out.shift[k] = taken;
            let scale = taken.checked_div(total).ok_or_else(|| overflow(span))?;
            (item.at, scale)
        };
        let mut at = start;
        for (len, pitches) in written {
            let len = len.checked_mul(scale).ok_or_else(|| overflow(span))?;
            out.sounds[k].push(GraceSound {
                onset: at,
                length: len,
                pitches: pitches.to_vec(),
            });
            at = at.checked_add(len).ok_or_else(|| overflow(span))?;
        }
    }
    Ok(out)
}

/// Which items of a layer an extended trill holds: from the item with `!trill(!` to the one
/// with `!trill)!`, both included.
pub(crate) fn extended_trills(run: &[Item]) -> Result<Vec<bool>, Fault> {
    let mut out = vec![false; run.len()];
    let mut open: Option<Span> = None;
    for (k, item) in run.iter().enumerate() {
        let all: Vec<&str> = names(&item.marks)
            .chain(item.notes.iter().flat_map(|n| names(&n.marks)))
            .collect();
        if all.contains(&"trill(") {
            if let Some(s) = open {
                return Err(Fault::score(
                    item.span,
                    "4.14",
                    "decoration",
                    format!(
                        "an extended trill starts inside the one that starts at {}: end that one \
                         first",
                        crate::expand::place_marker(s)
                    ),
                ));
            }
            open = Some(item.span);
        }
        if open.is_some() {
            out[k] = true;
        }
        if all.contains(&"trill)") && open.take().is_none() {
            return Err(Fault::score(
                item.span,
                "4.14",
                "decoration",
                "!trill)! ends an extended trill, and none is open in this layer".into(),
            ));
        }
    }
    if let Some(s) = open {
        return Err(Fault::score(
            s,
            "4.14",
            "decoration",
            "this extended trill is never ended: write !trill)! on its last note, in its layer"
                .into(),
        ));
    }
    Ok(out)
}

/// An ornament of steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ornament {
    Trill,
    Mordent,
    Pralltriller,
    Turn,
    InvertedTurn,
    Roll,
}

impl Ornament {
    fn of(name: &str) -> Option<Ornament> {
        Some(match name {
            "trill" => Ornament::Trill,
            "mordent" | "lowermordent" => Ornament::Mordent,
            "pralltriller" | "uppermordent" => Ornament::Pralltriller,
            // A stroke through a turn inverts it (common practice; ABC 2.1 states no
            // equivalence for these two).
            "turn" | "invertedturnx" => Ornament::Turn,
            "invertedturn" | "turnx" => Ornament::InvertedTurn,
            "roll" => Ornament::Roll,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Ornament::Trill => "trill",
            Ornament::Mordent => "mordent",
            Ornament::Pralltriller => "pralltriller",
            Ornament::Turn => "turn",
            Ornament::InvertedTurn => "invertedturn",
            Ornament::Roll => "roll",
        }
    }
}

/// The ornament of steps on a note (its own marks and its chord's), if any; two are refused.
pub(crate) fn ornament(
    item: &Item,
    note: &ChordNote,
    extended: bool,
) -> Result<Option<Ornament>, Fault> {
    let mut found = extended.then_some(Ornament::Trill);
    for name in names(&item.marks).chain(names(&note.marks)) {
        let Some(o) = Ornament::of(name) else {
            continue;
        };
        match found {
            Some(f) if f != o => {
                return Err(Fault::score(
                    note.span,
                    "4.14",
                    "decoration",
                    format!(
                        "two ornaments on one note, a {} and a {}: one plays the note",
                        f.name(),
                        o.name()
                    ),
                ));
            }
            _ => found = Some(o),
        }
    }
    Ok(found)
}

/// Whether an item or one of its notes carries a mark.
pub(crate) fn has(item: &Item, mark: &str) -> bool {
    names(&item.marks)
        .chain(item.notes.iter().flat_map(|n| names(&n.marks)))
        .any(|m| m == mark)
}

/// The most steps one trill may make (a note of 4096 whole notes at the shortest step, 1/256):
/// more is refused as past the arithmetic, before anything is made of it.
const MOST_STEPS: i64 = 1 << 20;

/// Which pitch a step plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Degree {
    Main,
    Upper,
    Lower,
}

/// The steps of an ornament over a note of `length`: each its offset from the note's onset, its
/// length, and its pitch. `None` is the plain note, one step.
pub(crate) fn steps(
    ornament: Option<Ornament>,
    s: &Ornaments,
    length: Time,
) -> Option<Vec<(Time, Time, Degree)>> {
    use Degree::{Lower as L, Main as M, Upper as U};
    let (step, pattern): (Time, Vec<Degree>) = match ornament {
        None => (length, vec![M]),
        Some(Ornament::Trill) => {
            // Whole steps that fit, the count chosen so that the last is the main note.
            let q = length.checked_div(s.trill)?;
            let fit = q.num().div_euclid(q.den());
            if fit > MOST_STEPS {
                return None;
            }
            let first = if s.trill_upper { U } else { M };
            let least = if s.trill_upper { 2 } else { 1 };
            let count = if (fit - least) % 2 == 0 { fit } else { fit - 1 };
            let count = count.max(least);
            let pattern = (0..count)
                .map(|k| match (k % 2 == 0, first) {
                    (true, d) => d,
                    (false, U) => M,
                    (false, _) => U,
                })
                .collect();
            (s.trill, pattern)
        }
        Some(Ornament::Mordent) => (s.mordent, vec![M, L, M]),
        Some(Ornament::Pralltriller) => (s.pralltriller, vec![M, U, M]),
        Some(Ornament::Turn) => (s.turn, vec![U, M, L, M]),
        Some(Ornament::InvertedTurn) => (s.invertedturn, vec![L, M, U, M]),
        Some(Ornament::Roll) => (s.roll, vec![M, U, M, L, M]),
    };
    let n = i64::try_from(pattern.len()).ok()?;
    let all = step.checked_scale(n, 1)?;
    // Shorter than its steps: each shortened alike. Else the last holds what remains.
    let step = if length < all {
        length.checked_scale(1, n)?
    } else {
        step
    };
    let mut out = Vec::with_capacity(pattern.len());
    let mut at = Time::ZERO;
    for (k, d) in pattern.iter().enumerate() {
        let len = if k + 1 == pattern.len() {
            length.checked_sub(at)?
        } else {
            step
        };
        out.push((at, len, *d));
        at = at.checked_add(len)?;
    }
    Some(out)
}

/// The delays of an arpeggiated chord's notes, by their index: each `spread` after the one
/// below it (unisons in written order), the spread shortened alike so that the highest enters
/// before the shortest note ends.
pub(crate) fn arpeggio(pitches: &[(Pitch, Time)], spread: Time) -> Option<Vec<Time>> {
    let n = i64::try_from(pitches.len()).ok()?;
    let shortest = pitches.iter().map(|p| p.1).min()?;
    let spread = spread.min(shortest.checked_scale(1, n)?);
    let mut order: Vec<usize> = (0..pitches.len()).collect();
    order.sort_by_key(|&k| (pitches[k].0, k));
    let mut out = vec![Time::ZERO; pitches.len()];
    for (rank, k) in order.into_iter().enumerate() {
        out[k] = spread.checked_scale(i64::try_from(rank).ok()?, 1)?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixed::Fixed;

    fn t(n: i64, d: i64) -> Time {
        Time::new(n, d).expect("a time")
    }

    fn defaults(trill_upper: bool) -> Ornaments {
        Ornaments {
            trill: t(1, 32),
            trill_upper,
            mordent: t(1, 32),
            pralltriller: t(1, 32),
            turn: t(1, 16),
            invertedturn: t(1, 16),
            roll: t(1, 16),
            spread: t(1, 32),
            slide_from: Fixed::int(-2).expect("fits"),
            slide_over: t(1, 32),
        }
    }

    fn degrees(o: Option<Ornament>, upper: bool, length: Time) -> Vec<(Time, Time, Degree)> {
        steps(o, &defaults(upper), length).expect("fits")
    }

    #[test]
    fn a_trill_always_ends_on_its_main_note() {
        use Degree::{Main as M, Upper as U};
        // 7/64: three whole steps fit, and three end on the main note; the rest joins it.
        assert_eq!(
            degrees(Some(Ornament::Trill), false, t(7, 64)),
            vec![
                (Time::ZERO, t(1, 32), M),
                (t(1, 32), t(1, 32), U),
                (t(1, 16), t(3, 64), M),
            ]
        );
        // 1/8: four fit; the last would be the upper, so three, the last of two steps.
        assert_eq!(
            degrees(Some(Ornament::Trill), false, t(1, 8)),
            vec![
                (Time::ZERO, t(1, 32), M),
                (t(1, 32), t(1, 32), U),
                (t(1, 16), t(1, 16), M),
            ]
        );
        // From the upper: an even count.
        assert_eq!(
            degrees(Some(Ornament::Trill), true, t(7, 64)),
            vec![(Time::ZERO, t(1, 32), U), (t(1, 32), t(5, 64), M)]
        );
        // Shorter than a step: the main note alone; from the upper, two halves.
        assert_eq!(
            degrees(Some(Ornament::Trill), false, t(1, 64)),
            vec![(Time::ZERO, t(1, 64), M)]
        );
        assert_eq!(
            degrees(Some(Ornament::Trill), true, t(3, 64)),
            vec![(Time::ZERO, t(3, 128), U), (t(3, 128), t(3, 128), M)]
        );
    }

    #[test]
    fn a_short_note_shortens_a_fixed_ornament_alike() {
        use Degree::{Lower as L, Main as M, Upper as U};
        // A turn is four steps of 1/16: on 3/16 each is 3/64.
        assert_eq!(
            degrees(Some(Ornament::Turn), false, t(3, 16)),
            vec![
                (Time::ZERO, t(3, 64), U),
                (t(3, 64), t(3, 64), M),
                (t(3, 32), t(3, 64), L),
                (t(9, 64), t(3, 64), M),
            ]
        );
        // Exactly its steps: no shortening, the last a whole step.
        assert_eq!(
            degrees(Some(Ornament::Mordent), false, t(3, 32)),
            vec![
                (Time::ZERO, t(1, 32), M),
                (t(1, 32), t(1, 32), L),
                (t(1, 16), t(1, 32), M),
            ]
        );
    }

    #[test]
    fn an_arpeggio_spreads_low_to_high_and_fits_the_shortest_note() {
        let p = |n: i32, l: Time| (Pitch(n), l);
        assert_eq!(
            arpeggio(&[p(67, t(1, 2)), p(60, t(1, 2)), p(64, t(1, 2))], t(1, 32)),
            Some(vec![t(1, 16), Time::ZERO, t(1, 32)])
        );
        // Three notes, the shortest 1/16: the spread becomes 1/48.
        assert_eq!(
            arpeggio(&[p(60, t(1, 16)), p(64, t(1, 2)), p(64, t(1, 2))], t(1, 32)),
            Some(vec![Time::ZERO, t(1, 48), t(1, 24)])
        );
    }
}
