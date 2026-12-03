//! Timeline + performance → [`Score`] and its [`Report`] (design §5.1's third stage, §6, §7):
//! what is ours to decide. Channels and patches, dynamics to gains, marks to gates, hairpins to
//! ramps, expressions, lanes, the tempo map, and the loop.
//!
//! The performance file's types are in [`file`](mod@file); the caller reads the toml (core, with the
//! content; the tests, with `toml`) and hands them here with the texts, so that every error
//! names its file's line. The score is checked against the performance (design §6.1's list),
//! and the performance against the score; the first error stops the compile, as the
//! expander's does.
//!
//! Or the caller builds them in code, with no toml: [`file::Defaults::standard`] and
//! [`file::Performance::voice`], with [`Texts::code`]:
//!
//! ```
//! use ascmearc_score::expand::Limits;
//! use ascmearc_score::perform::file::{Defaults, Performance};
//! use ascmearc_score::perform::{Texts, compile};
//!
//! let abc = "X:1\nT:Scale\nM:4/4\nL:1/8\nQ:1/4=120\nK:C\nCDEF GABc|\n";
//! let perf = Performance::default().voice("1", "piano");
//! let compiled = compile(&Texts::code(abc), &perf, &Defaults::standard(), &Limits::DEFAULT)
//!     .expect("a score");
//! assert_eq!(compiled.score.notes.len(), 8);
//! let bars = &compiled.report.bars;
//! let mid: Vec<u8> = ascmearc_score::midi::smf(&compiled.score, bars).expect("a .mid");
//! assert!(mid.starts_with(b"MThd"));
//! ```
//!
//! Grace notes and ornaments become notes in `ornaments.rs`. What a player makes of the score
//! (how many voices it needs, whether its pool holds them) is the player's: the game counts
//! them in `ascmearc-music`'s `voices`.

pub mod file;
mod lanes;
mod notes;
mod ornaments;
mod position;
mod settings;
mod standard;
#[cfg(test)]
mod standard_tests;
mod tempo;

#[cfg(test)]
mod errors_tests;
#[cfg(test)]
mod ornament_tests;
#[cfg(test)]
pub(crate) mod proptests;
#[cfg(test)]
mod tests;

use std::fmt;
use std::ops::Range;

use self::file::{Defaults, Performance, VoiceList};
use self::settings::Settings;
use crate::abc::ast::Span;
use crate::abc::{Diagnostic, diagnostic};
use crate::expand::{Limits, Timeline};
use crate::fixed::Fixed;
use crate::report::{Compiled, Expression, Report};
use crate::score::{Channel, Score};

pub(crate) use position::name as position_name;

/// The texts the errors' places are counted in.
#[derive(Clone, Copy, Debug)]
pub struct Texts<'a> {
    pub score: &'a str,
    pub performance: &'a str,
    pub defaults: &'a str,
}

impl<'a> Texts<'a> {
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
    ) -> PieceError {
        Fault::score(span, section, construct, message).place(self)
    }

    /// An error at the byte range `span` of the performance's text (a value's
    /// [`Spanned::span`](file::Spanned::span)), with its line and column.
    pub fn performance_error(&self, span: Range<usize>, message: String) -> PieceError {
        Fault::perf(span, message).place(self)
    }

    /// The score's text alone, for a performance and defaults built in code
    /// ([`file::Defaults::standard`], [`file::Performance::voice`]), which have no text.
    pub fn code(score: &'a str) -> Texts<'a> {
        Texts {
            score,
            performance: "",
            defaults: "",
        }
    }
}

/// An error in one of a piece's three files, with its line and column. The caller writes the
/// file's name before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PieceError {
    /// In the `.abc`: the parser's, the expander's, or the performance's about a written note.
    Score(Diagnostic),
    /// In the piece's `.toml`.
    Performance(Place),
    /// In the defaults.
    Defaults(Place),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl fmt::Display for PieceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PieceError::Score(d) => d.fmt(f),
            PieceError::Performance(p) | PieceError::Defaults(p) => {
                write!(f, "{}:{}: {}", p.line, p.column, p.message)
            }
        }
    }
}

impl std::error::Error for PieceError {}

/// Which file a fault is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum From {
    Score,
    Performance,
    Defaults,
}

/// An error before it is given its line: a file, a byte offset into it, and the message. A
/// fault in the score has the ABC standard's section and construct too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Fault {
    pub from: From,
    pub offset: usize,
    pub section: &'static str,
    pub construct: &'static str,
    pub message: String,
}

impl Fault {
    pub(crate) fn at(from: From, span: Range<usize>, message: String) -> Fault {
        Fault {
            from,
            offset: span.start,
            section: "",
            construct: "",
            message,
        }
    }

    pub(crate) fn perf(span: Range<usize>, message: String) -> Fault {
        Fault::at(From::Performance, span, message)
    }

    /// About a written note or mark of the score.
    pub(crate) fn score(
        span: Span,
        section: &'static str,
        construct: &'static str,
        message: String,
    ) -> Fault {
        Fault {
            from: From::Score,
            offset: span.start as usize,
            section,
            construct,
            message,
        }
    }

    fn place(self, texts: &Texts<'_>) -> PieceError {
        let text = match self.from {
            From::Score => {
                let offset = u32::try_from(self.offset).unwrap_or(u32::MAX);
                let span = Span {
                    start: offset,
                    end: offset,
                };
                let message = crate::expand::resolve_markers(texts.score, &self.message);
                return PieceError::Score(diagnostic(
                    texts.score,
                    span,
                    self.section,
                    self.construct,
                    message,
                ));
            }
            From::Performance => texts.performance,
            From::Defaults => texts.defaults,
        };
        let before = text.get(..self.offset).unwrap_or(text);
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
        let place = Place {
            line: u32::try_from(line).unwrap_or(u32::MAX),
            column: u32::try_from(column).unwrap_or(u32::MAX),
            message: self.message,
        };
        match self.from {
            From::Defaults => PieceError::Defaults(place),
            _ => PieceError::Performance(place),
        }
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
/// each already read from its toml. The result is the score and the compile's report.
pub fn compile(
    texts: &Texts<'_>,
    perf: &Performance,
    defaults: &Defaults,
    limits: &Limits,
) -> Result<Compiled, Vec<PieceError>> {
    let parsed = crate::abc::parse(texts.score).map_err(|e| {
        e.errors
            .into_iter()
            .map(PieceError::Score)
            .collect::<Vec<_>>()
    })?;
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
        return Err(vec![
            Fault::perf(span, format!("the score has no tune X:{n}")).place(texts),
        ]);
    }
    let timeline = crate::expand::expand(texts.score, &parsed.file, wanted, limits)
        .map_err(|d| vec![PieceError::Score(d)])?;
    let number = wanted.unwrap_or_else(|| tunes.first().copied().unwrap_or(1));
    let mut compiled =
        perform(&timeline, number, perf, defaults, texts, limits).map_err(|e| vec![e])?;
    compiled.report.warnings = parsed.warnings;
    Ok(compiled)
}

/// Performs a Timeline (tune `tune` of its file). The performed notes, graces and ornament
/// steps included, are held to `limits.notes` (design §5.4).
pub fn perform(
    timeline: &Timeline,
    tune: u32,
    perf: &Performance,
    defaults: &Defaults,
    texts: &Texts<'_>,
    limits: &Limits,
) -> Result<Compiled, PieceError> {
    perform_faults(timeline, tune, perf, defaults, limits).map_err(|f| f.place(texts))
}

fn perform_faults(
    timeline: &Timeline,
    tune: u32,
    perf: &Performance,
    defaults: &Defaults,
    limits: &Limits,
) -> Result<Compiled, Fault> {
    let settings = Settings::merge(perf, defaults)?;
    let channels = channels(timeline, perf)?;
    let gain = match perf.piece.as_ref().and_then(|p| p.get_ref().gain.as_ref()) {
        Some(g) => settings::PIECE_GAIN.check(g, From::Performance, "[piece].gain")?,
        None => Fixed::ZERO,
    };
    let gates: Vec<Option<crate::time::Ratio>> = perf
        .voice
        .iter()
        .map(|v| v.get_ref().gate.as_ref())
        .map(|g| {
            g.map(|g| settings::check_gate(g, From::Performance, "[[voice]].gate"))
                .transpose()
        })
        .collect::<Result<_, _>>()?;
    // The voice entries in the score's order.
    let voice_gates: Vec<Option<crate::time::Ratio>> = timeline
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
    let built = notes::build(timeline, &settings, &voice_gates, &mut expressions, limits)?;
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
    let (notes, note_ramps, spans) = notes::order(built);
    let score = Score {
        channels,
        notes,
        note_ramps,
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
        expressions: expressions
            .iter()
            .map(|e| Expression {
                word: e.word.clone(),
                at: e.at_text.clone(),
                voices: e.names.clone(),
                gain: e.gain,
                gate: e.gate,
                notes: e.reached,
            })
            .collect(),
        replaced: tempo.replaced,
        ignored: timeline.ignored.clone(),
        warnings: Vec::new(),
    };
    Ok(Compiled { score, report })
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
            x.map(|x| range.check(x, From::Performance, what))
                .transpose()
                .map(Option::unwrap_or_default)
        };
        out.push(Channel {
            id: v.id.clone(),
            name: v.name.clone(),
            patch: e.patch.get_ref().clone(),
            pan: check(e.pan.as_ref(), settings::PAN, "[[voice]].pan")?,
            gain: check(e.gain.as_ref(), settings::GAIN, "[[voice]].gain")?,
            players: e
                .players
                .as_ref()
                .map(|n| {
                    settings::check_count(
                        n,
                        settings::PLAYERS,
                        From::Performance,
                        "[[voice]].players",
                    )
                })
                .transpose()?
                .map_or(1, |n| u16::try_from(n).expect("at most 32")),
            gm: e
                .gm
                .as_ref()
                .map(|n| settings::check_count(n, settings::GM, From::Performance, "[[voice]].gm"))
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
