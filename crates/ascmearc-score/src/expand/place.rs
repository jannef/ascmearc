//! Stage 3 of the expansion: the played bars laid end to end, ties
//! joined on the played order, and every bar checked to add up.

use super::Problem;
use super::timeline::{ChordNote, Item, Pitch};
use super::unroll::Played;
use super::written::{WBar, WVoice};
use crate::abc::MAX_ERRORS;
use crate::abc::ast::Span;
use crate::time::Time;
use alloc::string::String;
use alloc::vec::Vec;

type R<T> = Result<T, Problem>;

fn problem(span: Span, section: &'static str, construct: &'static str, message: String) -> Problem {
    Problem {
        span,
        section,
        construct,
        message,
    }
}

fn overflow(span: Span) -> Problem {
    problem(
        span,
        "4.3",
        "length",
        "the piece is too long to be counted exactly".into(),
    )
}

/// A tie waiting for its note: the note it started on (item and note), what it must reach.
#[derive(Clone, Copy, Debug)]
struct Tie {
    item: usize,
    note: usize,
    pitch: i64,
    letter: usize,
    octave: i64,
    span: Span,
    /// Where it was played: bar number, pass.
    bar: u32,
    pass: u32,
    /// The index of the played bar it was written in.
    placed: usize,
}

const LETTERS: [char; 7] = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];

/// A voice laid out: its items, its played bars with their starts and passes, its length.
pub(crate) struct Placed {
    pub items: Vec<Item>,
    /// Written bar index, start, pass.
    pub bars: Vec<(usize, Time, u32)>,
    pub length: Time,
    pub enharmonic_ties: u32,
    /// Tempo marks met: time, beat, bpm, where.
    pub tempo: Vec<(Time, Time, u32, Span)>,
    /// Read loosely: the ties dropped because they could not be joined.
    pub warnings: Vec<Problem>,
}

/// A tie that cannot be joined: an error, or, read loosely (§12.2), a warning (once for each
/// written tie, and at most [`MAX_ERRORS`]), and the tie is dropped.
fn tie_fault(loose: bool, warnings: &mut Vec<Problem>, fault: Problem) -> R<()> {
    if !loose {
        return Err(fault);
    }
    if warnings.len() < MAX_ERRORS && !warnings.iter().any(|w| w.span == fault.span) {
        warnings.push(Problem {
            message: format!("{}: read loosely, the tie is left out", fault.message),
            ..fault
        });
    }
    Ok(())
}

/// `loose`: the tune is read loosely, and a tie that cannot be joined is left out with a
/// warning instead of refused.
pub(crate) fn place(voice: &WVoice, played: &Played, loose: bool) -> R<Placed> {
    let bars = &voice.bars;
    let mut passes = vec![0_u32; bars.len()];
    let mut items: Vec<Item> = Vec::new();
    // Which notes of `items` were tied into an earlier one, to be taken out at the end.
    let mut absorbed: Vec<Vec<bool>> = Vec::new();
    let layers = bars
        .iter()
        .flat_map(|b| b.items.iter().map(|i| i.layer))
        .max()
        .unwrap_or(0) as usize;
    let mut pending: Vec<Vec<Tie>> = vec![Vec::new(); layers + 1];
    let mut placed_bars = Vec::new();
    let mut tempo = Vec::new();
    let mut enharmonic = 0;
    let mut warnings = Vec::new();
    let mut t = Time::ZERO;
    for &b in &played.bars {
        let bar = &bars[b];
        passes[b] += 1;
        let pass = passes[b];
        placed_bars.push((b, t, pass));
        for &(at, beat, bpm, span) in &bar.tempo {
            tempo.push((
                t.checked_add(at).ok_or_else(|| overflow(span))?,
                beat,
                bpm,
                span,
            ));
        }
        for (layer, waiting) in pending.iter_mut().enumerate() {
            let mut in_layer = bar
                .items
                .iter()
                .filter(|i| i.layer as usize == layer)
                .peekable();
            if in_layer.peek().is_none() {
                for tie in waiting.drain(..) {
                    let fault = problem(
                        tie.span,
                        "4.11",
                        "tie",
                        format!(
                            "bar {}, pass {}: the tie leaves an overlay that the next bar does \
                             not have",
                            tie.bar, tie.pass
                        ),
                    );
                    tie_fault(loose, &mut warnings, fault)?;
                }
                continue;
            }
            for w in in_layer {
                let at = t.checked_add(w.offset).ok_or_else(|| overflow(w.span))?;
                let index = items.len();
                let mut taken = vec![false; w.notes.len()];
                // The ties into this item.
                let ties = core::mem::take(waiting);
                for tie in ties {
                    let name = name(tie.letter, tie.pitch);
                    if w.rest {
                        let fault = problem(
                            tie.span,
                            "4.11",
                            "tie",
                            format!(
                                "bar {}, pass {}: the tie on {name} reaches a rest",
                                tie.bar, tie.pass
                            ),
                        );
                        tie_fault(loose, &mut warnings, fault)?;
                        continue;
                    }
                    // The same sounding pitch; or, in a later bar, the same note written
                    // without an accidental (the tied note keeps its pitch, design §4.3).
                    let here = placed_bars.len() - 1;
                    let found = (0..w.notes.len())
                        .find(|&k| !taken[k] && w.notes[k].pitch == tie.pitch)
                        .or_else(|| {
                            (0..w.notes.len()).find(|&k| {
                                let n = &w.notes[k];
                                !taken[k]
                                    && here != tie.placed
                                    && n.letter == tie.letter
                                    && n.octave == tie.octave
                                    && !n.explicit
                            })
                        });
                    let Some(k) = found else {
                        let fault = problem(
                            tie.span,
                            "4.11",
                            "tie",
                            format!(
                                "bar {}, pass {}: the tie on {name} has no {name} to reach",
                                tie.bar, tie.pass
                            ),
                        );
                        tie_fault(loose, &mut warnings, fault)?;
                        continue;
                    };
                    taken[k] = true;
                    if let Some(g) = w.graces.first() {
                        return Err(problem(
                            g.span,
                            "4.12",
                            "grace notes",
                            format!(
                                "bar {}, pass {}: grace notes inside a tied note: the tie makes \
                                 the two one note, and a grace has no place in the middle of one",
                                tie.bar, tie.pass
                            ),
                        ));
                    }
                    let n = &w.notes[k];
                    if n.letter != tie.letter {
                        enharmonic += 1;
                    }
                    let origin = &mut items[tie.item].notes[tie.note];
                    origin.length = origin
                        .length
                        .checked_add(n.length)
                        .ok_or_else(|| overflow(n.span))?;
                    if n.tie {
                        waiting.push(Tie {
                            span: n.span,
                            bar: bar.number,
                            pass,
                            placed: here,
                            ..tie
                        });
                    }
                }
                let mut notes = Vec::new();
                for (k, n) in w.notes.iter().enumerate() {
                    notes.push(ChordNote {
                        pitch: Pitch(n.pitch as i32),
                        length: n.length,
                        marks: n.marks.clone(),
                        lower: Pitch(n.lower as i32),
                        upper: Pitch(n.upper as i32),
                        span: n.span,
                    });
                    if !taken[k] && n.tie {
                        waiting.push(Tie {
                            item: index,
                            note: k,
                            pitch: n.pitch,
                            letter: n.letter,
                            octave: n.octave,
                            span: n.span,
                            bar: bar.number,
                            pass,
                            placed: placed_bars.len() - 1,
                        });
                    }
                }
                items.push(Item {
                    at,
                    length: w.advance,
                    layer: w.layer,
                    notes,
                    rest: w.rest,
                    marks: w.marks.clone(),
                    graces: w.graces.clone(),
                    syllable: w.syllable.clone(),
                    span: w.span,
                });
                absorbed.push(taken);
            }
        }
        t = t
            .checked_add(bar.length)
            .ok_or_else(|| overflow(bar.span))?;
    }
    for tie in pending.iter().flatten() {
        let fault = problem(
            tie.span,
            "4.11",
            "tie",
            format!(
                "bar {}, pass {}: a tie on the last note, with nothing after it to reach",
                tie.bar, tie.pass
            ),
        );
        tie_fault(loose, &mut warnings, fault)?;
    }
    for (item, taken) in items.iter_mut().zip(&absorbed) {
        let mut k = 0;
        item.notes.retain(|_| {
            let keep = !taken[k];
            k += 1;
            keep
        });
    }
    // Layer by layer, each in time (its written order where that is equal): the performance
    // reads a layer's items as one run.
    items.sort_by_key(|i| (i.layer, i.at));
    Ok(Placed {
        items,
        bars: placed_bars,
        length: t,
        enharmonic_ties: enharmonic,
        tempo,
        warnings,
    })
}

/// A note's name for a message: its letter, and a sharp or a flat when it sounds off it.
fn name(letter: usize, pitch: i64) -> String {
    const NATURAL: [i64; 7] = [0, 2, 4, 5, 7, 9, 11];
    let off = (pitch.rem_euclid(12) - NATURAL[letter]).rem_euclid(12);
    let mark = match off {
        0 => "",
        1 => "#",
        2 => "##",
        11 => "b",
        10 => "bb",
        _ => "?",
    };
    format!("{}{mark}{}", LETTERS[letter], pitch.div_euclid(12) - 1)
}

/// Every played bar adds up to its meter, but for a pickup, and for a bar cut
/// by a repeat or a section line whose two halves together are whole. Read loosely (§12.2), a
/// bar that does not add up is played as written, and is a warning, once for each written
/// bar, instead of an error.
pub(crate) fn check_bars(voice: &WVoice, played: &Played, loose: bool) -> R<Vec<Problem>> {
    let bars = &voice.bars;
    let order = &played.bars;
    let mut passes = vec![0_u32; bars.len()];
    let pass_of: Vec<u32> = order
        .iter()
        .map(|&b| {
            passes[b] += 1;
            passes[b]
        })
        .collect();
    let mut second_half = vec![false; order.len()];
    let mut warned = vec![false; bars.len()];
    let mut warnings = Vec::new();
    for (k, &b) in order.iter().enumerate() {
        let bar = &bars[b];
        let Some(meter) = bar.meter else { continue };
        if bar.length == meter || second_half[k] {
            continue;
        }
        let what = |bar: &WBar| {
            format!(
                "bar {}, pass {}, voice {}: {} of music in a bar of {}",
                bar.number, pass_of[k], voice.id, bar.length, meter
            )
        };
        let mut wrong = |bar: &WBar| -> R<()> {
            if !loose {
                return Err(problem(bar.span, "4.8", "bar", what(bar)));
            }
            if !warned[b] && warnings.len() < MAX_ERRORS {
                warned[b] = true;
                warnings.push(problem(
                    bar.span,
                    "4.8",
                    "bar",
                    format!("{}: read loosely, it plays as written", what(bar)),
                ));
            }
            Ok(())
        };
        if bar.length > meter {
            wrong(bar)?;
            continue;
        }
        if played.section_starts.contains(&k) {
            continue; // a pickup
        }
        let jumps = order.get(k + 1).is_some_and(|&n| n != b + 1);
        let at_line = bar.end_repeat.is_some() || bar.section_end || jumps || k + 1 == order.len();
        if at_line {
            if let Some(&n) = order.get(k + 1) {
                let next = &bars[n];
                if next.meter == Some(meter)
                    && next.length < meter
                    && bar.length.checked_add(next.length) == Some(meter)
                {
                    second_half[k + 1] = true;
                    continue;
                }
            } else if let Some(&first) = order.first() {
                // The last bar, the other half of the first.
                let first = &bars[first];
                if first.length < meter && bar.length.checked_add(first.length) == Some(meter) {
                    continue;
                }
            }
        }
        wrong(bar)?;
    }
    Ok(warnings)
}
