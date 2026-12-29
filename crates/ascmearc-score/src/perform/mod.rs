//! Timeline + performance → [`Score`] and its [`Report`]: the third stage, and what the ABC
//! standard leaves to the player. Channels, dynamics to gains, marks to gates, hairpins to
//! ramps, expressions, lanes, the tempo map, and the loop.
//!
//! The performance file's types are in [`file`](mod@file); the caller reads the toml (with the
//! `serde` feature) and hands them here with the texts, so that every error names its file's
//! line. The score is checked against the performance (every voice has its `[[voice]]`, every
//! position is in the piece), and the performance against the score; the first error stops
//! the compile, as the expander's does.
//!
//! Or the caller builds them in code, with no toml: [`file::Defaults::standard`] and
//! [`file::Performance::voice`], with [`Sources::code`]:
//!
//! ```
//! use ascmearc_score::expand::Limits;
//! use ascmearc_score::perform::file::{Defaults, Performance};
//! use ascmearc_score::perform::{Sources, compile_piece};
//!
//! let abc = "X:1\nT:Scale\nM:4/4\nL:1/8\nQ:1/4=120\nK:C\nCDEF GABc|\n";
//! let perf = Performance::default().voice("1");
//! let defaults = Defaults::standard();
//! let compiled = compile_piece(&Sources::code(abc), &perf, &defaults, &Limits::DEFAULT)
//!     .expect("a score");
//! assert_eq!(compiled.score.notes.len(), 8);
//! let bars = &compiled.report.bars;
//! let mid: Vec<u8> = ascmearc_score::midi::smf(&compiled.score, bars).expect("a .mid");
//! assert!(mid.starts_with(b"MThd"));
//! ```
//!
//! Grace notes and ornaments become notes here too. What a player makes of the score (how
//! many voices it needs, whether its pool holds them) is the player's.

pub mod file;
pub(crate) mod lanes;
mod notes;
mod ornaments;
mod position;
mod settings;
mod standard;
#[cfg(test)]
mod standard_tests;
mod tempo;
mod words;

#[cfg(all(test, feature = "serde"))]
mod errors_tests;
#[cfg(all(test, feature = "serde"))]
mod ornament_tests;
#[cfg(all(test, feature = "serde"))]
pub(crate) mod proptests;
#[cfg(all(test, feature = "serde"))]
mod tests;
#[cfg(all(test, feature = "serde"))]
mod words_tests;

use core::ops::Range;

use self::file::{Defaults, Performance, VoiceList};
use self::settings::Settings;
use crate::abc::ast::Span;
use crate::abc::diagnostic;
use crate::diagnostic::{Diagnostic, Diagnostics, Origin, Severity};
use crate::expand::{Limits, Timeline};
use crate::fixed::Fixed;
use crate::report::{Compiled, Expression, Report};
use crate::score::{Channel, Score};
use crate::time::{Share, Time};

use alloc::string::String;
use alloc::vec::Vec;
pub(crate) use position::{Position, name as position_name};

/// The texts of a piece, which the diagnostics' places are counted in: the score's ABC, its
/// performance file's, and the defaults'.
#[non_exhaustive]
#[derive(Clone, Copy, Debug)]
pub struct Sources<'a> {
    /// The score's ABC text.
    pub score: &'a str,
    /// The performance file's text; empty for a performance built in code.
    pub performance: &'a str,
    /// The defaults' text; empty for defaults built in code.
    pub defaults: &'a str,
}

impl<'a> Sources<'a> {
    /// The three texts.
    pub fn new(score: &'a str, performance: &'a str, defaults: &'a str) -> Sources<'a> {
        Sources {
            score,
            performance,
            defaults,
        }
    }

    /// The score's text alone, for a performance and defaults built in code
    /// ([`file::Defaults::standard`], [`file::Performance::voice`]), which have no text.
    pub fn code(score: &'a str) -> Sources<'a> {
        Sources::new(score, "", "")
    }

    /// An error about the written note or mark at `span` of the score, placed as the
    /// compile's own are: with its line and column, the standard's `section` (`"4.1"`), and
    /// the `construct` (`"note"`). For a caller that checks a compiled score further (a
    /// player's limits) and refuses it in the compile's terms.
    pub fn score_error(
        &self,
        span: Span,
        section: &'static str,
        construct: &'static str,
        message: String,
    ) -> Diagnostic {
        Fault::score(span, section, construct, message).place(self)
    }

    /// An error at the byte range `span` of the performance's text (a value's
    /// [`Spanned::span`](file::Spanned::span)), with its line and column.
    pub fn performance_error(&self, span: Range<usize>, message: String) -> Diagnostic {
        Fault::perf(span, message).place(self)
    }
}

/// An error before it is given its line: a text, a byte offset into it, and the message. A
/// fault in the score has the ABC standard's section and construct too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Fault {
    pub from: Origin,
    pub offset: usize,
    pub section: &'static str,
    pub construct: &'static str,
    pub message: String,
}

impl Fault {
    pub(crate) fn at(from: Origin, span: Range<usize>, message: String) -> Fault {
        Fault {
            from,
            offset: span.start,
            section: "",
            construct: "",
            message,
        }
    }

    pub(crate) fn perf(span: Range<usize>, message: String) -> Fault {
        Fault::at(Origin::Performance, span, message)
    }

    /// About a written note or mark of the score.
    pub(crate) fn score(
        span: Span,
        section: &'static str,
        construct: &'static str,
        message: String,
    ) -> Fault {
        Fault {
            from: Origin::Score,
            offset: span.start as usize,
            section,
            construct,
            message,
        }
    }

    fn place(self, sources: &Sources<'_>) -> Diagnostic {
        let offset = u32::try_from(self.offset).unwrap_or(u32::MAX);
        let span = Span {
            start: offset,
            end: offset,
        };
        let text = match self.from {
            Origin::Score => {
                let message = crate::expand::resolve_markers(sources.score, &self.message);
                return diagnostic(
                    sources.score,
                    Severity::Error,
                    span,
                    self.section,
                    self.construct,
                    message,
                );
            }
            Origin::Performance => sources.performance,
            Origin::Defaults => sources.defaults,
        };
        let before = text.get(..self.offset).unwrap_or(text);
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
        Diagnostic {
            origin: self.from,
            severity: Severity::Error,
            span,
            line: u32::try_from(line).unwrap_or(u32::MAX),
            column: u32::try_from(column).unwrap_or(u32::MAX),
            section: "",
            construct: "",
            message: self.message,
            in_macro: None,
        }
    }
}

impl Performance {
    /// The performance of a piece that runs on into another instead of looping: what it does from
    /// `[loop].turn` on for the turn's sake is left out. With no `turn`, the same.
    #[must_use]
    pub fn onward(&self) -> Performance {
        let mut onward = self.clone();
        let turn = (self.looped.as_ref()).and_then(|l| l.get_ref().turn.as_ref());
        let Some(turn) = turn.and_then(|t| Position::parse(t.get_ref()).ok()) else {
            return onward;
        };
        // What does not parse stays, for the compile to refuse.
        let before = |at: &file::Spanned<String>| {
            Position::parse(at.get_ref()).map_or(true, |at| !at.reaches(&turn))
        };
        if let Some(tempo) = &mut onward.tempo {
            tempo.get_mut().ramp.retain(|r| before(&r.get_ref().from));
        }
        onward.lane.retain_mut(|lane| {
            let points = &mut lane.get_mut().points;
            points.retain(|p| before(&p.get_ref().at));
            !points.is_empty()
        });
        onward
    }
}

/// The `X:` number the performance names, if it names one.
pub fn tune(perf: &Performance) -> Option<u32> {
    perf.piece
        .as_ref()
        .and_then(|p| p.get_ref().tune.as_ref())
        .map(|t| *t.get_ref())
}

/// Parses, expands, and performs a piece: the score's text, its performance, and the defaults,
/// each already read from its toml. The result is the score and the compile's report; the
/// refusal, the parser's errors or the first of a later stage, each placed in its text.
pub fn compile_piece(
    sources: &Sources<'_>,
    perf: &Performance,
    defaults: &Defaults,
    limits: &Limits,
) -> Result<Compiled, Diagnostics> {
    let parsed = crate::abc::parse(sources.score)?;
    let wanted = tune(perf);
    let tunes = crate::expand::tunes(&parsed.file);
    if let Some(n) = wanted
        && !tunes.contains(&n)
    {
        let span = perf
            .piece
            .as_ref()
            .and_then(|p| p.get_ref().tune.as_ref())
            .map_or(0..0, |t| t.span());
        return Err(Diagnostics::one(
            Fault::perf(span, format!("the score has no tune X:{n}")).place(sources),
        ));
    }
    let timeline = crate::expand::expand(sources.score, &parsed.file, wanted, limits)?;
    let number = wanted.unwrap_or_else(|| tunes.first().copied().unwrap_or(1));
    let mut compiled = perform(&timeline, number, perf, defaults, sources, limits)?;
    let astray = core::mem::replace(&mut compiled.report.warnings, parsed.warnings);
    compiled.report.warnings.extend(timeline.warnings);
    compiled.report.warnings.extend(astray);
    Ok(compiled)
}

/// Performs a Timeline (tune `tune` of its file). The performed notes, graces and ornament
/// steps included, are held to `limits.notes`. The first error stops it.
pub fn perform(
    timeline: &Timeline,
    tune: u32,
    perf: &Performance,
    defaults: &Defaults,
    sources: &Sources<'_>,
    limits: &Limits,
) -> Result<Compiled, Diagnostics> {
    let (mut compiled, astray) = perform_faults(timeline, tune, perf, defaults, limits)
        .map_err(|f| Diagnostics::one(f.place(sources)))?;
    compiled.report.warnings = (astray.into_iter())
        .map(|f| Diagnostic {
            severity: Severity::Warning,
            ..f.place(sources)
        })
        .collect();
    Ok(compiled)
}

fn perform_faults(
    timeline: &Timeline,
    tune: u32,
    perf: &Performance,
    defaults: &Defaults,
    limits: &Limits,
) -> Result<(Compiled, Vec<Fault>), Fault> {
    let settings = Settings::merge(perf, defaults)?;
    let channels = channels(timeline, perf)?;
    let gain = match perf.piece.as_ref().and_then(|p| p.get_ref().gain.as_ref()) {
        Some(g) => settings::PIECE_GAIN.check(g, Origin::Performance, "[piece].gain")?,
        None => Fixed::ZERO,
    };
    let gates: Vec<Option<Share>> = perf
        .voice
        .iter()
        .map(|v| {
            let voice = v.get_ref();
            // Who sings holds a note as long as it is written.
            let own = voice.words.then(|| Share::new(Time::WHOLE)).flatten();
            let gate = voice.gate.as_ref();
            let gate = gate.map(|g| settings::check_gate(g, Origin::Performance, "[[voice]].gate"));
            Ok(gate.transpose()?.or(own))
        })
        .collect::<Result<_, _>>()?;
    // The voice entries in the score's order.
    let voice_gates: Vec<Option<Share>> = timeline
        .voices
        .iter()
        .map(|v| {
            let k = perf
                .voice
                .iter()
                .position(|e| *e.get_ref().id.get_ref() == v.id)
                .expect("checked by channels()");
            gates[k]
        })
        .collect();
    let mut expressions = notes::expressions(timeline, perf)?;
    let mut built = notes::build(timeline, &settings, &voice_gates, &mut expressions, limits)?;
    words::sing(timeline, perf, &mut built)?;
    let astray = core::mem::take(&mut built.astray);
    let lanes = lanes::build(timeline, perf, &channels)?;
    let looped = tempo::looped(timeline, perf, &built)?;
    let tempo = tempo::map(
        timeline,
        perf,
        &settings,
        &built,
        &lanes.points,
        looped.as_ref(),
    )?;
    let tones = core::mem::take(&mut built.tones);
    let sung = core::mem::take(&mut built.sung);
    let (notes, note_ramps, words, marks, spans) = notes::order(built);
    let (words, word_spans) = words.into_iter().unzip();
    let score = Score {
        channels,
        notes,
        note_ramps,
        words,
        marks,
        tones,
        channel_ramps: lanes.ramps,
        tempo: tempo.map,
        length: timeline.length,
        looped,
        gain,
    };
    let report = Report {
        tune,
        bars: timeline.bars.clone(),
        spans,
        sung,
        words: word_spans,
        expressions: expressions
            .iter()
            .map(|e| Expression {
                word: e.word.clone(),
                at: e.at_text.clone(),
                times: e.times.clone(),
                voices: e.names.clone(),
                gain: e.gain,
                gate: e.gate,
                vibrato: e.vibrato,
                tone: e.tone.clone(),
                notes: e.reached,
            })
            .collect(),
        replaced: tempo.replaced,
        ignored: timeline.ignored.clone(),
        warnings: Vec::new(),
    };
    Ok((Compiled { score, report }, astray))
}

/// One channel a voice of the score, from its `[[voice]]`; each voice must have exactly one.
fn channels(timeline: &Timeline, perf: &Performance) -> Result<Vec<Channel>, Fault> {
    for (k, v) in perf.voice.iter().enumerate() {
        let id = &v.get_ref().id;
        if !timeline.voices.iter().any(|t| t.id == *id.get_ref()) {
            return Err(Fault::perf(
                id.span(),
                format!(
                    "the score has no voice \"{}\" (its voices: {})",
                    id.get_ref(),
                    voice_names(timeline)
                ),
            ));
        }
        if perf.voice[..k]
            .iter()
            .any(|o| o.get_ref().id.get_ref() == id.get_ref())
        {
            return Err(Fault::perf(
                id.span(),
                format!("voice \"{}\" has a second [[voice]]", id.get_ref()),
            ));
        }
    }
    if let Some(v) = timeline.voices.get(usize::from(u16::MAX)) {
        return Err(Fault::score(
            v.span,
            "7",
            "V: field",
            format!("the score has more than {} voices", u16::MAX),
        ));
    }
    let mut out = Vec::new();
    for v in &timeline.voices {
        let Some(entry) = perf
            .voice
            .iter()
            .find(|e| *e.get_ref().id.get_ref() == v.id)
        else {
            return Err(Fault::score(
                v.span,
                "7",
                "V: field",
                format!(
                    "voice \"{}\" has no [[voice]] in the performance: give each voice one",
                    v.id
                ),
            ));
        };
        let e = entry.get_ref();
        let check = |x: Option<&file::Spanned<Fixed>>, range: settings::Range, what: &str| {
            x.map(|x| range.check(x, Origin::Performance, what))
                .transpose()
                .map(Option::unwrap_or_default)
        };
        out.push(Channel {
            id: v.id.clone(),
            name: v.name.clone(),
            pan: check(e.pan.as_ref(), settings::PAN, "[[voice]].pan")?,
            gain: check(e.gain.as_ref(), settings::GAIN, "[[voice]].gain")?,
            players: e
                .players
                .as_ref()
                .map(|n| {
                    settings::check_count(
                        n,
                        settings::PLAYERS,
                        Origin::Performance,
                        "[[voice]].players",
                    )
                })
                .transpose()?
                .map_or(1, |n| u16::try_from(n).expect("at most 32")),
            gm: e
                .gm
                .as_ref()
                .map(|n| {
                    settings::check_count(n, settings::GM, Origin::Performance, "[[voice]].gm")
                })
                .transpose()?
                .map(|n| u8::try_from(n).expect("at most 127")),
        });
    }
    Ok(out)
}

fn voice_names(timeline: &Timeline) -> String {
    timeline
        .voices
        .iter()
        .map(|v| v.id.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The channels a list names, in the score's order; every id must be a voice.
pub(crate) fn voice_list(
    timeline: &Timeline,
    list: &file::Spanned<VoiceList>,
) -> Result<Vec<usize>, Fault> {
    match list.get_ref() {
        VoiceList::All(s) if s == "all" => Ok((0..timeline.voices.len()).collect()),
        VoiceList::All(s) => Err(Fault::perf(
            list.span(),
            format!("voices is \"{s}\": write \"all\" or a list of voice ids"),
        )),
        VoiceList::Some(ids) => {
            if ids.is_empty() {
                return Err(Fault::perf(
                    list.span(),
                    "the list of voices is empty".into(),
                ));
            }
            let mut out = Vec::new();
            for id in ids {
                let Some(k) = timeline.voices.iter().position(|v| v.id == *id) else {
                    return Err(Fault::perf(
                        list.span(),
                        format!(
                            "the score has no voice \"{id}\" (its voices: {})",
                            voice_names(timeline)
                        ),
                    ));
                };
                if out.contains(&k) {
                    return Err(Fault::perf(
                        list.span(),
                        format!("voice \"{id}\" is named twice"),
                    ));
                }
                out.push(k);
            }
            out.sort_unstable();
            Ok(out)
        }
    }
}
