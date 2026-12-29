//! A parsed ABC tune to its [`Timeline`]: the second stage of text → syntax tree → timeline →
//! score.
//!
//! In three steps: (1) each voice's written music, with unit lengths, broken rhythm, tuplets,
//! chords, bar rests, and overlays; (2) repeats, endings, and parts unrolled into the played
//! order; (3) the bars laid end to end and ties joined on the played order, with every bar
//! checked to add up. Keys and accidentals are read in (1), which comes to the same as reading
//! them on the played order: an accidental lasts to the end of its bar, and a bar is unrolled
//! whole. The expander stops at its first error, which names its written place and, for what
//! only the played order shows, the bar and the pass.

mod key;
mod place;
pub mod timeline;
mod unroll;
mod written;

#[cfg(test)]
pub(crate) mod corpus_tests;
#[cfg(test)]
pub(crate) mod proptests;
#[cfg(test)]
mod tests;

pub use key::{Signature, signature};
pub use timeline::{
    Bar, ChordNote, Grace, GraceNote, Item, Mark, Pitch, TempoMark, Timeline, TimelineVoice,
};

use crate::abc::ast::Reading;
use crate::abc::ast::{AbcFile, FieldValue, HeaderLine, Section, Span, Tune};
use crate::abc::{MAX_ERRORS, diagnostic};
use crate::diagnostic::{Diagnostics, Severity};
use crate::time::{Time, lcm};
use alloc::string::String;
use alloc::vec::Vec;

/// What a piece may hold once unrolled, so that a hostile file cannot ask for unbounded
/// memory or time: a few repeats can multiply a short text many times over.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Bars, as played.
    pub bars: u32,
    /// Notes, as played, each note of a chord one, ties joined.
    pub notes: u32,
}

impl Limits {
    /// The default: room for any real piece.
    pub const DEFAULT: Limits = Limits {
        bars: 4096,
        notes: 262_144,
    };

    /// The most a caller may allow. Past them the unrolling's memory and time are more than
    /// anything here is made for or tested at; a program that reads its limits from data holds
    /// them under these (the game's `music/limits.toml`). A piece's player holds the same
    /// notes: `ascmearc_music::packed::NOTES` is this one.
    pub const CEILING: Limits = Limits {
        bars: 20_000,
        notes: 1_000_000,
    };
}

impl Default for Limits {
    fn default() -> Limits {
        Limits::DEFAULT
    }
}

/// The finest grid a piece's times may need: every time is a multiple of one over a number no
/// larger than this, which keeps the tempo map's arithmetic in bounds
/// ([`crate::time::tempo`]).
pub const GRID: u64 = 1 << 32;

/// An error found by the expander, before it is given its line and column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Problem {
    pub span: Span,
    pub section: &'static str,
    pub construct: &'static str,
    /// May name a second place with [`place_marker`].
    pub message: String,
}

/// Stands for a second place in a [`Problem`]'s message, made into "line L, column C" when the
/// problem becomes a diagnostic.
pub(crate) fn place_marker(span: Span) -> String {
    format!("\u{1}{}\u{1}", span.start)
}

fn problem(span: Span, section: &'static str, construct: &'static str, message: String) -> Problem {
    Problem {
        span,
        section,
        construct,
        message,
    }
}

/// Expands tune `tune` (by its `X:` number; `None`: the file's only tune) of a parsed file.
/// `text` is the file's text, for the lines and columns of an error. The expander stops at its
/// first error: the [`Diagnostics`] hold one.
///
/// ```
/// use ascmearc_score::expand::{Limits, Pitch, expand};
///
/// let abc = "X:1\nM:3/4\nL:1/4\nK:G\n|: GAF :|\n";
/// let parsed = ascmearc_score::abc::parse(abc)?;
/// let timeline = expand(abc, &parsed.file, None, &Limits::DEFAULT)?;
///
/// // The repeat is played twice: two bars of three quarter notes.
/// assert_eq!(timeline.bars.len(), 2);
/// assert_eq!(timeline.bars[1].pass, 2);
/// let voice = &timeline.voices[0];
/// assert_eq!(voice.items.len(), 6);
/// // The third note starts half a whole note in, and in G major its F sounds F sharp.
/// let f = &voice.items[2];
/// assert_eq!(f.at.to_string(), "1/2");
/// assert_eq!(f.notes[0].pitch, Pitch(66));
/// assert_eq!(timeline.length.to_string(), "3/2");
/// # Ok::<(), ascmearc_score::Diagnostics>(())
/// ```
pub fn expand(
    text: &str,
    file: &AbcFile,
    tune: Option<u32>,
    limits: &Limits,
) -> Result<Timeline, Diagnostics> {
    let to_diagnostic = |severity, p: Problem| {
        let message = resolve_markers(text, &p.message);
        diagnostic(text, severity, p.span, p.section, p.construct, message)
    };
    let (mut timeline, warnings) = expand_tune(file, tune, limits)
        .map_err(|p| Diagnostics::one(to_diagnostic(Severity::Error, p)))?;
    timeline.warnings = warnings
        .into_iter()
        .take(MAX_ERRORS)
        .map(|p| to_diagnostic(Severity::Warning, p))
        .collect();
    Ok(timeline)
}

/// A message with each [`place_marker`] in it made into "line L, column C" of `text`.
pub(crate) fn resolve_markers(text: &str, message: &str) -> String {
    let mut out = String::new();
    let mut parts = message.split('\u{1}');
    out.push_str(parts.next().unwrap_or(""));
    while let (Some(offset), Some(rest)) = (parts.next(), parts.next()) {
        let span = Span {
            start: offset.parse().unwrap_or(0),
            end: offset.parse().unwrap_or(0),
        };
        let d = diagnostic(text, Severity::Error, span, "", "", String::new());
        out.push_str(&format!("line {}, column {}", d.line, d.column));
        out.push_str(rest);
    }
    out
}

/// Parses and expands in one: the parser's errors, or the expander's one.
pub fn parse_and_expand(
    text: &str,
    tune: Option<u32>,
    limits: &Limits,
) -> Result<Timeline, Diagnostics> {
    let parsed = crate::abc::parse(text)?;
    expand(text, &parsed.file, tune, limits)
}

/// The `X:` numbers of a file's tunes, in order (a tune without one is 1, ABC 2.1 §10.5.1).
pub fn tunes(file: &AbcFile) -> Vec<u32> {
    file.sections
        .iter()
        .filter_map(|s| match s {
            Section::Tune(t) => Some(tune_number(t).unwrap_or(1)),
            _ => None,
        })
        .collect()
}

fn tune_number(tune: &Tune) -> Option<u32> {
    tune.header.iter().find_map(|line| match line {
        HeaderLine::Field(f) => match f.value {
            FieldValue::Reference(n) => Some(n.unwrap_or(1)),
            _ => None,
        },
        _ => None,
    })
}

/// The Timeline, and the warnings of a tune read loosely.
fn expand_tune(
    file: &AbcFile,
    number: Option<u32>,
    limits: &Limits,
) -> Result<(Timeline, Vec<Problem>), Problem> {
    // The tune, and the defaults the file sets before it (§2.2.2, §10.5.2).
    let mut inherited: Vec<&HeaderLine> = file.header.iter().collect();
    let mut chosen = None;
    let mut count = 0;
    for section in &file.sections {
        match section {
            Section::Defaults { lines, .. } if chosen.is_none() => inherited.extend(lines),
            Section::Tune(tune) => {
                count += 1;
                // §10.5.1: a file's one tune without `X:` is tune 1.
                let n = tune_number(tune).unwrap_or(1);
                if chosen.is_none() && number.is_none_or(|want| want == n) {
                    chosen = Some(tune);
                }
            }
            _ => {}
        }
    }
    let Some(tune) = chosen else {
        return Err(problem(
            Span::default(),
            "2.2",
            "tune",
            match number {
                Some(n) => format!("the file has no tune X:{n}"),
                None => "the file has no tune".into(),
            },
        ));
    };
    if number.is_none() && count > 1 {
        return Err(problem(
            tune.span,
            "2.2",
            "tune",
            format!("the file has {count} tunes: say which one plays"),
        ));
    }
    let mut walker = written::Walker::new(&inherited, tune, u64::from(limits.bars))?;
    walker.body(tune)?;
    let header_tempo = walker.header_tempo;
    let order = walker.part_order.clone();
    let (voices, ignored) = walker.finish()?;
    let marks = unroll::part_marks(&voices)?;
    let mut out = Vec::new();
    let mut bar_map = Vec::new();
    let mut tempo: Vec<TempoMark> = Vec::new();
    let header_span = header_tempo.map_or(Span::default(), |h| h.2);
    if let Some((beat, bpm, span)) = header_tempo {
        tempo.push(TempoMark {
            at: Time::ZERO,
            beat,
            bpm,
            span,
        });
    }
    let mut enharmonic_ties = 0;
    let mut warnings = Vec::new();
    let mut length: Option<(Time, &str)> = None;
    for (k, voice) in voices.iter().enumerate() {
        let played = unroll::unroll(voice, &marks, order.as_ref(), u64::from(limits.bars))?;
        let loose = tune.reading == Reading::Loose;
        let mut placed = place::place(voice, &played, loose)?;
        warnings.append(&mut placed.warnings);
        warnings.extend(place::check_bars(voice, &played, loose)?);
        match length {
            None => length = Some((placed.length, &voice.id)),
            Some((l, first)) if l != placed.length => {
                let span = voice.bars.last().map_or(tune.span, |b| b.span);
                return Err(problem(
                    span,
                    "7",
                    "voice",
                    format!(
                        "voice {} lasts {} whole notes and voice {first} {l}: all voices end \
                         together",
                        voice.id, placed.length
                    ),
                ));
            }
            _ => {}
        }
        if k == 0 {
            bar_map = placed
                .bars
                .iter()
                .map(|&(b, start, pass)| Bar {
                    number: voice.bars[b].number,
                    pass,
                    start,
                    meter: voice.bars[b].meter,
                    beat: voice.bars[b].beat,
                })
                .collect();
        }
        for (at, beat, bpm, span) in placed.tempo {
            let mark = TempoMark {
                at,
                beat,
                bpm,
                span,
            };
            match tempo.iter_mut().enumerate().find(|(_, t)| t.at == at) {
                Some((_, t)) if t.beat == beat && t.bpm == bpm => {}
                // The body's tempo at the start replaces the header's.
                Some((0, t)) if header_tempo.is_some() && t.span == header_span => *t = mark,
                Some((_, t)) => {
                    return Err(problem(
                        span,
                        "3.1.8",
                        "Q: field",
                        format!(
                            "two tempos at one time: this one and the one at {}",
                            place_marker(t.span)
                        ),
                    ));
                }
                None => tempo.push(mark),
            }
        }
        enharmonic_ties += placed.enharmonic_ties;
        out.push(TimelineVoice {
            id: voice.id.clone(),
            name: voice.name.clone(),
            span: voice.span,
            items: placed.items,
        });
    }
    tempo.sort_by_key(|t| t.at);
    let timeline = Timeline {
        voices: out,
        bars: bar_map,
        tempo,
        length: length.map_or(Time::ZERO, |l| l.0),
        ignored: ignored.into_iter().collect(),
        enharmonic_ties,
        warnings: Vec::new(),
    };
    bounds(&timeline, limits)?;
    Ok((timeline, warnings))
}

/// The notes are within the limits, and every time is on one grid.
fn bounds(timeline: &Timeline, limits: &Limits) -> Result<(), Problem> {
    let mut notes = 0_u64;
    let mut grid = 1_u64;
    let mut on_grid = |t: Time, span: Span| -> Result<(), Problem> {
        grid = lcm(grid, t.den().unsigned_abs())
            .filter(|g| *g <= GRID)
            .ok_or_else(|| {
                problem(
                    span,
                    "4.13",
                    "length",
                    "the piece's times are too finely divided: together they need a grid \
                     of more than 2^32 steps to a whole note"
                        .into(),
                )
            })?;
        Ok(())
    };
    for voice in &timeline.voices {
        for item in &voice.items {
            on_grid(item.at, item.span)?;
            on_grid(item.length, item.span)?;
            for n in &item.notes {
                on_grid(n.length, n.span)?;
                notes += 1;
                if notes > u64::from(limits.notes) {
                    return Err(problem(
                        n.span,
                        "4.1",
                        "note",
                        format!("the piece plays more than {} notes", limits.notes),
                    ));
                }
            }
        }
    }
    for t in &timeline.tempo {
        on_grid(t.at, t.span)?;
        on_grid(t.beat, t.span)?;
    }
    Ok(())
}
