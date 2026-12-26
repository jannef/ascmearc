//! The tempo map's plan from the score and the performance, and the loop.
//!
//! The base is the score's `Q:` marks, or the performance's `[tempo]`, which replaces all of
//! them; `[[tempo.ramp]]`s go over it, each to a `bpm` of `[tempo].beat` (or of the beat of the
//! score's `Q:` in force where the ramp starts); the fermatas of every voice multiply what is
//! under their stretches by `[time].fermata`. `TempoMap::build` does the arithmetic and
//! its limits; here each of its refusals is given the place in the file that caused it.

use super::file::Performance;
use super::notes::Built;
use super::position::Position;
use super::settings::{self, Settings};
use super::{Fault, Origin};
use crate::expand::{GRID, TempoMark, Timeline, place_marker};
use crate::score::{Loop, Note};
use crate::time::{
    Fermata, Ramp, Source, Tempo, TempoError, TempoMap, TempoPlan, Time, lcm, period,
};
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

/// The loop, checked: its `from` is a bar line before the end, and with a lead nothing sounds
/// across it.
pub(crate) fn looped(
    timeline: &Timeline,
    perf: &Performance,
    built: &Built,
) -> Result<Option<Loop>, Fault> {
    let Some(l) = &perf.looped else {
        return Ok(None);
    };
    let l = l.get_ref();
    let position = Position::parse(l.from.get_ref()).map_err(|m| Fault::perf(l.from.span(), m))?;
    if !position.is_bar_line() {
        return Err(Fault::perf(
            l.from.span(),
            format!(
                "the loop's from is \"{}\": it must be a bar line, a bar with no beat",
                l.from.get_ref()
            ),
        ));
    }
    let from = position
        .time(&timeline.bars, timeline.length)
        .map_err(|m| Fault::perf(l.from.span(), m))?;
    if from >= timeline.length {
        return Err(Fault::perf(
            l.from.span(),
            "the loop's from is the end of the piece: there is nothing to loop".into(),
        ));
    }
    let rest = settings::check_exact(&l.rest, settings::REST, Origin::Performance, "[loop].rest")?;
    if from.is_positive()
        && let Some(n) = built
            .notes
            .iter()
            .find(|n| n.onset < from && n.end() > from)
    {
        return Err(Fault::score(
            built.spans[n.id as usize],
            "4.11",
            "note",
            format!(
                "this note sounds across the loop's from ({}): it would sound on the first pass \
                 and be missing from every other",
                l.from.get_ref()
            ),
        ));
    }
    Ok(Some(Loop { from, rest }))
}

pub(crate) struct Map {
    pub map: TempoMap,
    pub replaced: Vec<TempoMark>,
}

pub(crate) fn map(
    timeline: &Timeline,
    perf: &Performance,
    s: &Settings,
    built: &Built,
    lanes: &[(Time, core::ops::Range<usize>)],
    looped: Option<&Loop>,
) -> Result<Map, Fault> {
    let table = perf.tempo.as_ref();
    let own = match table.map(|t| (t.get_ref().beat.as_ref(), t.get_ref().bpm.as_ref())) {
        None | Some((None, None)) => None,
        Some((Some(beat), Some(bpm))) => {
            let p = period(beat.get_ref().0, bpm.get_ref().0).ok_or_else(|| {
                Fault::perf(bpm.span(), "a tempo's beat and bpm must be above 0".into())
            })?;
            Some((beat.get_ref().0, p, bpm.span()))
        }
        Some(_) => {
            return Err(Fault::perf(
                table.map_or(0..0, |t| t.span()),
                "[tempo] gives a beat and a bpm, or neither (to keep the score's Q: under its \
                 ramps)"
                    .into(),
            ));
        }
    };
    let (tempos, replaced) = match &own {
        Some((_, p, _)) => (
            vec![Tempo {
                at: Time::ZERO,
                period: *p,
            }],
            timeline.tempo.clone(),
        ),
        None => (
            timeline
                .tempo
                .iter()
                .map(|m| {
                    Ok(Tempo {
                        at: m.at,
                        period: m.period().ok_or_else(|| {
                            Fault::score(
                                m.span,
                                "3.1.8",
                                "Q: field",
                                "this tempo is past the exact arithmetic".into(),
                            )
                        })?,
                    })
                })
                .collect::<Result<Vec<_>, Fault>>()?,
            Vec::new(),
        ),
    };
    let entries = table.map_or(&[][..], |t| &t.get_ref().ramp[..]);
    let mut ramps = Vec::new();
    for r in entries {
        let e = r.get_ref();
        let at = |p: &super::file::Spanned<String>| {
            Position::parse(p.get_ref())
                .and_then(|x| x.time(&timeline.bars, timeline.length))
                .map_err(|m| Fault::perf(p.span(), m))
        };
        let (from, to) = (at(&e.from)?, at(&e.to)?);
        let beat = match &own {
            Some((beat, _, _)) => *beat,
            None => match timeline.tempo.iter().rev().find(|m| m.at <= from) {
                Some(m) => m.beat,
                None => {
                    return Err(Fault::perf(
                        r.span(),
                        "the ramp starts where the score has no tempo yet: its bpm counts beats \
                         of the tempo in force"
                            .into(),
                    ));
                }
            },
        };
        let p = period(beat, e.bpm.get_ref().0)
            .ok_or_else(|| Fault::perf(e.bpm.span(), "a ramp's bpm must be above 0".into()))?;
        if !e.step.get_ref().0.is_positive() {
            return Err(Fault::perf(
                e.step.span(),
                "a ramp's step must be above 0".into(),
            ));
        }
        if from >= to {
            return Err(Fault::perf(
                e.to.span(),
                format!(
                    "the ramp ends at {}, which is not after its start, {}",
                    e.to.get_ref(),
                    e.from.get_ref()
                ),
            ));
        }
        ramps.push(Ramp {
            from,
            to,
            period: p,
            step: e.step.get_ref().0,
        });
    }
    let fermatas: Vec<Fermata> = built
        .fermatas
        .iter()
        .map(|&(from, to, _)| Fermata { from, to })
        .collect();
    let plan = TempoPlan {
        length: timeline.length,
        grid: grid(timeline, perf, built, lanes, looped)?,
        tempos,
        ramps,
        fermatas,
        fermata: s.fermata,
        rest: looped.map_or(Time::ZERO, |l| l.rest),
    };
    let map = TempoMap::build(&plan).map_err(|e| blame(e, timeline, perf, built, &own))?;
    Ok(Map { map, replaced })
}

/// `D`'s start: the lcm of the denominators of every time the score will ask the map, naming
/// the first to take it past 2^32.
fn grid(
    timeline: &Timeline,
    perf: &Performance,
    built: &Built,
    lanes: &[(Time, core::ops::Range<usize>)],
    looped: Option<&Loop>,
) -> Result<u64, Fault> {
    let mut d: u64 = 1;
    if !built.words.is_empty() {
        // A word's sounds begin off the beat: under a millisecond apart at any tempo sung.
        d = 4096;
    }
    let mut join = |t: Time, fault: &dyn Fn() -> Fault| {
        d = lcm(d, t.den().unsigned_abs())
            .filter(|&g| g <= GRID)
            .ok_or_else(fault)?;
        Ok::<(), Fault>(())
    };
    for b in &timeline.bars {
        join(b.start, &|| {
            Fault::perf(0..0, "the bars run past the grid".into())
        })?;
    }
    let note_fault = |n: &Note| {
        let span = built.spans[n.id as usize];
        move || {
            Fault::score(
                span,
                "4.1",
                "note",
                "this note's sounding end, after its gate, takes the piece's times past a \
                 common denominator of 2^32: use a rounder gate"
                    .into(),
            )
        }
    };
    for n in &built.notes {
        join(n.onset, &note_fault(n))?;
        join(n.end(), &note_fault(n))?;
    }
    for r in &built.ramps {
        let n = &built.notes[r.note as usize];
        join(r.from, &note_fault(n))?;
        join(r.to, &note_fault(n))?;
    }
    for (t, span) in lanes {
        join(*t, &|| {
            Fault::perf(
                span.clone(),
                "this lane point takes the piece's times past a common denominator of 2^32: \
                 use a rounder position"
                    .into(),
            )
        })?;
    }
    if let (Some(l), Some(entry)) = (looped, perf.looped.as_ref()) {
        join(l.from, &|| {
            Fault::perf(
                entry.get_ref().from.span(),
                "the loop's from is off the grid".into(),
            )
        })?;
    }
    Ok(d)
}

/// A tempo map's refusal, at the place that caused it.
fn blame(
    e: TempoError,
    timeline: &Timeline,
    perf: &Performance,
    built: &Built,
    own: &Option<(Time, Time, core::ops::Range<usize>)>,
) -> Fault {
    let ramp = |i: usize| {
        perf.tempo
            .as_ref()
            .and_then(|t| t.get_ref().ramp.get(i))
            .map_or(0..0, |r| r.span())
    };
    let fermata = |i: usize| built.fermatas.get(i).map_or_else(Default::default, |f| f.2);
    let source = |s: Source, message: String| match s {
        Source::Ramp(i) => Fault::perf(ramp(i), message),
        Source::Fermata(i) => Fault::score(fermata(i), "4.14", "!fermata!", message),
        Source::Tempo(i) => match own {
            Some((_, _, span)) => Fault::perf(span.clone(), message),
            None => Fault::score(
                timeline
                    .tempo
                    .get(i)
                    .map_or_else(Default::default, |m| m.span),
                "3.1.8",
                "Q: field",
                message,
            ),
        },
        // The piece's length, grid, or rest: at the loop, whose rest joins them, or else at
        // the tempo the piece starts in, which sets how long it lasts.
        Source::Plan => match (&perf.looped, own) {
            (Some(l), _) => Fault::perf(l.span(), message),
            (None, Some((_, _, span))) => Fault::perf(span.clone(), message),
            (None, None) => Fault::score(
                timeline
                    .tempo
                    .first()
                    .map_or_else(Default::default, |m| m.span),
                "3.1.8",
                "Q: field",
                message,
            ),
        },
    };
    let what = |s: Source| match s {
        Source::Ramp(_) => "this ramp",
        Source::Fermata(_) => "this fermata",
        Source::Tempo(_) => "this tempo",
        Source::Plan => "the piece",
    };
    match e {
        TempoError::NoTempo => Fault::score(
            Default::default(),
            "3.1.8",
            "Q: field",
            "the score has no Q: at its start and the performance no [tempo]: the standard \
             gives no default tempo"
                .into(),
        ),
        TempoError::RampSpan(i) => Fault::perf(
            ramp(i),
            "the ramp must lie inside the piece and end after it starts".into(),
        ),
        TempoError::RampStep(i) => Fault::perf(
            ramp(i),
            "the ramp's step does not divide its span: the steps must fill it exactly".into(),
        ),
        TempoError::RampsOverlap(a, b) => Fault::perf(
            ramp(b),
            format!("this ramp overlaps ramp {} of [tempo]", a + 1),
        ),
        TempoError::FermataSpan(i) => Fault::score(
            fermata(i),
            "4.14",
            "!fermata!",
            "the fermata's stretch is empty".into(),
        ),
        TempoError::FermatasOverlap(a, b) => Fault::score(
            fermata(b),
            "4.14",
            "!fermata!",
            format!(
                "this fermata's stretch overlaps the one at {} without being the same: two \
                 pauses at one moment, and a conductor would have to choose",
                place_marker(fermata(a))
            ),
        ),
        TempoError::Grid(s) => source(
            s,
            format!(
                "{} takes the times' common denominator past 2^32: use a coarser step",
                what(s)
            ),
        ),
        TempoError::Base(s) => source(
            s,
            format!(
                "{} takes the periods' common denominator past 2^48: use a rounder tempo or a \
                 coarser step",
                what(s)
            ),
        ),
        TempoError::Period(s) => source(
            s,
            format!(
                "{} makes a whole note last outside 2^-14 to 2^15 seconds",
                what(s)
            ),
        ),
        TempoError::Segments(s) => source(
            s,
            format!(
                "{} takes the tempo map past {} segments: use a coarser step",
                what(s),
                crate::time::tempo::SEGMENTS_MAX
            ),
        ),
        TempoError::Overflow(s) => source(s, format!("{} runs past the exact arithmetic", what(s))),
        other => source(Source::Plan, other.to_string()),
    }
}
