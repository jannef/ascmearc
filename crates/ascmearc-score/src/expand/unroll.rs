//! Stage 2 of the expansion (design §5.1, §5.5): repeats, endings, and parts unrolled into the
//! order the bars are played in.

use super::Problem;
use super::written::{WBar, WVoice};
use crate::abc::ast::Span;
use crate::time::Time;

type R<T> = Result<T, Problem>;

fn problem(span: Span, section: &'static str, construct: &'static str, message: String) -> Problem {
    Problem {
        span,
        section,
        construct,
        message,
    }
}

/// A voice's bars in the played order: indices into its written bars, and which of them
/// begin a part (or the tune).
#[derive(Clone, Debug, Default)]
pub(crate) struct Played {
    pub bars: Vec<usize>,
    pub section_starts: Vec<usize>,
}

/// The parts of a tune: where each starts (in the written order), from every voice's marks
/// (design §4.3: "a part mark applies to every voice at that moment").
pub(crate) fn part_marks(voices: &[WVoice]) -> R<Vec<(Time, char, Span)>> {
    let mut marks: Vec<(Time, char, Span)> = Vec::new();
    for v in voices {
        for &(at, name, span) in &v.parts {
            if let Some(&(t, n, _)) = marks.iter().find(|(t, n, _)| *t == at || *n == name) {
                if t == at && n == name {
                    continue;
                }
                return Err(problem(
                    span,
                    "3.1.9",
                    "P: field",
                    if t == at {
                        format!("part {name} is marked where part {n} starts")
                    } else {
                        format!("part {name} is marked twice, at two different times")
                    },
                ));
            }
            marks.push((at, name, span));
        }
    }
    marks.sort_by_key(|m| m.0);
    Ok(marks)
}

/// Unrolls one voice. `order` is the header's `P:`, if it has one; `marks` the tune's part
/// marks; `max` the most bars a piece may play.
pub(crate) fn unroll(
    voice: &WVoice,
    marks: &[(Time, char, Span)],
    order: Option<&(Vec<char>, Span)>,
    max: u64,
) -> R<Played> {
    let bars = &voice.bars;
    let end = bars.last().map_or(Time::ZERO, |b| {
        b.start.checked_add(b.length).unwrap_or(b.start)
    });
    // The voice's bars cut at the part marks: (name, first bar, past the last bar). The
    // music before the first mark has no name.
    let mut cuts: Vec<(Option<char>, usize, Span)> = vec![(None, 0, Span::default())];
    for &(at, name, span) in marks {
        let index = if at == end {
            bars.len()
        } else {
            match bars.iter().position(|b| b.start == at) {
                Some(i) => i,
                None => {
                    return Err(problem(
                        span,
                        "3.1.9",
                        "P: field",
                        format!(
                            "part {name} starts where voice {} has no bar line",
                            voice.id
                        ),
                    ));
                }
            }
        };
        cuts.push((Some(name), index, span));
    }
    let segment = |k: usize| -> (usize, usize) {
        let from = cuts[k].1;
        let to = cuts.get(k + 1).map_or(bars.len(), |c| c.1);
        (from, to)
    };
    let mut played = Played::default();
    let mut reached = vec![false; bars.len()];
    let mut run = |from: usize, to: usize, playing: u32, played: &mut Played| -> R<()> {
        if from < to {
            played.section_starts.push(played.bars.len());
        }
        section(bars, from, to, playing, played, &mut reached, max)
    };
    match order {
        None => {
            // Without an order, the parts play as written, each once; a mark is still where
            // a repeat with no start goes back to.
            for k in 0..cuts.len() {
                let (from, to) = segment(k);
                run(from, to, 1, &mut played)?;
            }
        }
        Some((order, span)) => {
            let (from, to) = segment(0);
            run(from, to, 1, &mut played)?;
            let mut playings: Vec<(char, u32)> = Vec::new();
            for &name in order {
                let Some(k) = cuts.iter().position(|c| c.0 == Some(name)) else {
                    return Err(problem(
                        *span,
                        "3.1.9",
                        "P: field",
                        format!("the parts' order plays part {name}, which no P: marks"),
                    ));
                };
                let playing = match playings.iter_mut().find(|p| p.0 == name) {
                    Some(p) => {
                        p.1 += 1;
                        p.1
                    }
                    None => {
                        playings.push((name, 1));
                        1
                    }
                };
                let (from, to) = segment(k);
                run(from, to, playing, &mut played)?;
            }
        }
    }
    for (k, bar) in bars.iter().enumerate() {
        if let Some((passes, span)) = &bar.ending
            && !reached[k]
        {
            let list: Vec<String> = passes
                .iter()
                .map(|(a, b)| {
                    if a == b {
                        a.to_string()
                    } else {
                        format!("{a}-{b}")
                    }
                })
                .collect();
            return Err(problem(
                *span,
                "4.10",
                "ending",
                format!(
                    "no pass reaches the ending [{}: its section is not played that often",
                    list.join(",")
                ),
            ));
        }
    }
    Ok(played)
}

/// Unrolls bars `from..to`, a part on its `playing`th playing (or the music outside parts).
fn section(
    bars: &[WBar],
    from: usize,
    to: usize,
    playing: u32,
    played: &mut Played,
    reached: &mut [bool],
    max: u64,
) -> R<()> {
    // Whether each ending is under a repeat (a `:|` closes it, or it follows one): if not, it
    // is chosen by the part's playing (§4.10).
    let under_repeat: Vec<bool> = (from..to)
        .map(|j| {
            if j > from && bars[j - 1].end_repeat.is_some() {
                return true;
            }
            for (m, bar) in bars.iter().enumerate().take(to).skip(j) {
                if m > j && bar.start_repeat.is_some() {
                    return false;
                }
                if bar.end_repeat.is_some() {
                    return true;
                }
                if bar.section_end {
                    return false;
                }
            }
            false
        })
        .collect();
    let mut i = from;
    let mut target = from;
    let mut pass = 1_u32;
    // An explicit `|:` that is open: where, its count.
    let mut open: Option<(usize, u32, Span)> = None;
    // The ending in force: its passes, the bar it started on.
    let mut ending: Option<usize> = None;
    let mut finished = false;
    let mut returned = false;
    while i < to {
        let bar = &bars[i];
        if let Some((count, span)) = bar.start_repeat
            && !returned
        {
            if let Some((_, _, outer)) = open {
                return Err(problem(
                    span,
                    "4.8",
                    "repeat",
                    format!(
                        "a repeat starts inside the repeat that starts at {}: nested repeats \
                         are not defined",
                        place(outer)
                    ),
                ));
            }
            open = Some((i, count, span));
            target = i;
            pass = 1;
            ending = None;
            finished = false;
        }
        returned = false;
        if bar.ending.is_some() {
            ending = Some(i);
        } else if finished {
            // The repeat and its endings are over: the next repeat with no start comes back
            // here.
            finished = false;
            pass = 1;
            target = i;
            ending = None;
        }
        if let Some(e) = ending {
            let (passes, _) = bars[e].ending.as_ref().expect("an ending");
            let chooser = if under_repeat[e - from] {
                pass
            } else {
                playing
            };
            if !passes.iter().any(|(a, b)| (*a..=*b).contains(&chooser)) {
                // Skipped. If it ends the repeat on its last pass, the repeat is over.
                if let Some((count, _)) = bar.end_repeat {
                    let times = open.map_or(count, |o| o.1) + 1;
                    if pass >= times {
                        open = None;
                        finished = true;
                    }
                }
                i += 1;
                continue;
            }
            reached[e] = true;
        }
        played.bars.push(i);
        if played.bars.len() as u64 > max {
            return Err(problem(
                bar.span,
                "4.8",
                "repeat",
                format!("the piece plays more than {max} bars"),
            ));
        }
        if let Some((count, span)) = bar.end_repeat {
            let times = match open {
                Some((_, start, start_span)) => {
                    if start != count {
                        return Err(problem(
                            span,
                            "4.8",
                            "repeat",
                            format!(
                                "the repeat that starts at {} plays {} times and ends here \
                                 playing {} times",
                                place(start_span),
                                start + 1,
                                count + 1
                            ),
                        ));
                    }
                    start + 1
                }
                None => count + 1,
            };
            if pass < times {
                pass += 1;
                i = target;
                ending = None;
                returned = true;
                continue;
            }
            open = None;
            finished = true;
        }
        if bar.section_end && open.is_none() {
            target = i + 1;
            ending = None;
            if finished {
                finished = false;
                pass = 1;
            }
        }
        i += 1;
    }
    if let Some((_, _, span)) = open
        && to < bars.len()
    {
        return Err(problem(
            span,
            "4.8",
            "repeat",
            "a repeat runs on past the start of a part: repeats that overlap parts are not \
             defined"
                .into(),
        ));
    }
    Ok(())
}

/// A second place in a message: `Problem::place` turns it into a line and a column.
fn place(span: Span) -> String {
    super::place_marker(span)
}
