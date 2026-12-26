//! Stage 1 of the expansion: each voice's written music, in the order written.
//! Unit lengths, broken rhythm, tuplets, chords, bar rests, and overlays become items with
//! lengths; the bars they stand in are kept with their repeat signs, endings, and parts, for
//! stage 2 to unroll. Keys and accidentals are read here too: they follow the text (a key
//! signature is in force where it is written, and an accidental only to its bar's end, and a
//! bar is unrolled whole), so they come out as stage 3 would have them; only a
//! tie's second note waits for the played order (`place.rs`).
//!
//! This module holds the state and reads the header and the fields; `notes.rs` reads the
//! items (notes, chords, rests, graces, tuplets, broken rhythm, decorations), `bars.rs` the
//! bar lines, bar rests, endings, and overlays, `lyrics.rs` the words under the notes.

mod bars;
mod lyrics;
mod notes;

use alloc::collections::BTreeMap;

use super::Problem;
use super::key::{self, BarAccidentals, Shift, Signature};
use super::timeline::{Grace, Mark};
use crate::abc::ast::{
    BodyLine, Element, Field, FieldValue, HeaderLine, Meter, PartItem, Propagate, Span, Tempo,
    TempoRate, Tune,
};
use crate::time::Time;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use notes::factor;

type R<T> = Result<T, Problem>;

/// A note as written, its pitch read.
#[derive(Clone, Debug)]
pub(crate) struct WNote {
    pub pitch: i64,
    pub letter: usize,
    pub octave: i64,
    /// An accidental was written on it.
    pub explicit: bool,
    pub length: Time,
    pub tie: bool,
    pub marks: Vec<Mark>,
    /// The sounding pitches of the scale degrees below and above it (see
    /// [`crate::expand::ChordNote::lower`]).
    pub lower: i64,
    pub upper: i64,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub(crate) struct WItem {
    /// From the start of its bar.
    pub offset: Time,
    pub advance: Time,
    pub layer: u32,
    pub notes: Vec<WNote>,
    pub rest: bool,
    pub marks: Vec<Mark>,
    pub graces: Vec<Grace>,
    pub syllable: Option<(String, Span)>,
    pub span: Span,
}

/// A bar as written: from one bar line of the voice's own music to the next.
#[derive(Clone, Debug)]
pub(crate) struct WBar {
    /// Its time in the written order (before any repeat).
    pub start: Time,
    /// The music of layer 0: the bar's length.
    pub length: Time,
    pub meter: Option<Time>,
    /// The meter's beat, one over its denominator (`M:6/8`: 1/8); `None` in free meter.
    pub beat: Option<Time>,
    pub number: u32,
    pub items: Vec<WItem>,
    /// `|:` (1), `|::` (2) before it.
    pub start_repeat: Option<(u32, Span)>,
    /// `:|` (1), `::|` (2) after it.
    pub end_repeat: Option<(u32, Span)>,
    /// A double bar or a thick one after it (`||`, `|]`, `[|`).
    pub section_end: bool,
    /// A variant ending starts with it (§4.10).
    pub ending: Option<(Vec<(u32, u32)>, Span)>,
    /// Tempo marks: where in the bar, the beat, beats a minute.
    pub tempo: Vec<(Time, Time, u32, Span)>,
    /// Where it was written: its first element, or its closing bar line.
    pub span: Span,
}

impl WBar {
    fn new(start: Time, meter: Option<Time>, beat: Option<Time>) -> WBar {
        WBar {
            start,
            length: Time::ZERO,
            meter,
            beat,
            number: 0,
            items: Vec::new(),
            start_repeat: None,
            end_repeat: None,
            section_end: false,
            ending: None,
            tempo: Vec::new(),
            span: Span::default(),
        }
    }

    fn is_empty(&self) -> bool {
        self.items.is_empty() && self.length.is_zero()
    }
}

/// A voice's written music.
#[derive(Clone, Debug)]
pub(crate) struct WVoice {
    pub id: String,
    pub name: String,
    /// Where it is first named: its `V:` field, or its first bar for the voice of a score with
    /// none.
    pub span: Span,
    pub bars: Vec<WBar>,
    /// Part marks (§3.1.9): the written time, the part, where.
    pub parts: Vec<(Time, char, Span)>,
}

/// An overlay in progress (§7.4: each `&` returns to the start of the bar and adds exactly one
/// whole bar of music).
#[derive(Clone, Debug)]
struct Overlay {
    layer: u32,
    /// The time the music was set back from: the overlay ends here.
    origin: Time,
    /// Where it now is, in the written order.
    time: Time,
    /// The bar it is in.
    bar: usize,
    span: Span,
}

/// A broken rhythm waiting for its second note.
#[derive(Clone, Debug)]
struct Broken {
    /// The second note's factor.
    factor: Time,
    /// The first note's length before the rhythm, which the second's must equal.
    first: Time,
    span: Span,
}

#[derive(Clone, Debug)]
struct VoiceWalk {
    id: String,
    name: String,
    /// The `V:` field that first named it; `None` for the voice of a score with none.
    named: Option<Span>,
    key: Signature,
    shift: Shift,
    unit: Time,
    meter: Option<Time>,
    /// The meter's beat (a performance's positions count in it).
    beat: Option<Time>,
    /// 6/8, 9/8, 12/8: the meters §4.13 calls compound.
    compound: bool,
    /// The last is the open bar.
    bars: Vec<WBar>,
    /// Layer 0's time in the open bar.
    time: Time,
    /// Per layer.
    accidentals: Vec<BarAccidentals>,
    marks: Vec<(Mark, Span)>,
    graces: Vec<Grace>,
    /// Active tuplets: notes left, `q`, `p`.
    tuplets: Vec<(u32, i64, i64, Span)>,
    broken: Option<Broken>,
    /// The last item of the current layer: its bar, its index there. For `)` and `>`.
    last: Option<(usize, usize)>,
    /// The last item was the second of a broken rhythm.
    last_broken: bool,
    overlay: Option<Overlay>,
    /// `Z4` in the open bar: how many bars, where.
    bar_rest: Option<(u32, Span)>,
    parts: Vec<(Time, char, Span)>,
    /// The bar and item the last `w:` line began at, and the first it did not reach.
    sung: (usize, usize),
    unsung: (usize, usize),
    /// The next bar's number.
    number: u32,
}

/// The tune-wide state the header sets, and what is read from line to line.
pub(crate) struct Walker {
    voices: Vec<VoiceWalk>,
    current: Option<usize>,
    /// The state each voice starts from: the header's.
    base: VoiceWalk,
    /// Voices the header declares, with their properties, before they have music.
    propagate: Propagate,
    pub ignored: BTreeMap<String, u32>,
    pub header_tempo: Option<(Time, u32, Span)>,
    pub part_order: Option<(Vec<char>, Span)>,
    /// The most bars and notes a voice may write (the limits' bars, times a margin, bound
    /// the work before stage 2 counts exactly).
    max_bars: u64,
}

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
        "the length is too long or too finely divided to be counted exactly".into(),
    )
}

/// The length a meter gives a bar, whether it is compound, and its beat (one over its
/// denominator: `C` is 4/4, `C|` 2/2); `None` in free meter.
fn meter_length(meter: &Meter) -> Option<(Time, bool, Time)> {
    match meter {
        Meter::None => None,
        Meter::Common => Some((Time::WHOLE, false, Time::new(1, 4)?)),
        Meter::Cut => Some((Time::WHOLE, false, Time::new(1, 2)?)),
        Meter::Fraction {
            numerator,
            denominator,
            ..
        } => {
            let sum: i64 = numerator.iter().map(|n| i64::from(*n)).sum();
            let compound = *denominator == 8 && numerator.len() == 1 && [6, 9, 12].contains(&sum);
            Some((
                Time::new(sum, i64::from(*denominator))?,
                compound,
                Time::new(1, i64::from(*denominator))?,
            ))
        }
    }
}

impl Walker {
    /// The state the tune header leaves: what the file header and the defaults before the tune
    /// set, then the tune's own header.
    pub fn new(inherited: &[&HeaderLine], tune: &Tune, max_bars: u64) -> R<Walker> {
        let base = VoiceWalk {
            id: String::new(),
            name: String::new(),
            named: None,
            key: [0; 7],
            shift: Shift::default(),
            unit: Time::new(1, 8).expect("1/8"),
            meter: None,
            beat: None,
            compound: false,
            bars: Vec::new(),
            time: Time::ZERO,
            accidentals: vec![BarAccidentals::default()],
            marks: Vec::new(),
            graces: Vec::new(),
            tuplets: Vec::new(),
            broken: None,
            last: None,
            last_broken: false,
            overlay: None,
            bar_rest: None,
            parts: Vec::new(),
            sung: (0, 0),
            unsung: (0, 0),
            number: 1,
        };
        let mut walker = Walker {
            voices: Vec::new(),
            current: None,
            base,
            propagate: Propagate::Pitch,
            ignored: BTreeMap::new(),
            header_tempo: None,
            part_order: None,
            max_bars,
        };
        let mut unit = None;
        let mut meter = None;
        let lines = inherited.iter().copied().chain(tune.header.iter());
        let mut tempo = None;
        let mut voices = Vec::new();
        for line in lines {
            match line {
                HeaderLine::Directive(d) => walker.directive(&d.value),
                HeaderLine::Field(field) => match &field.value {
                    FieldValue::Meter(m) => meter = Some(m.clone()),
                    FieldValue::UnitLength(f) => {
                        unit = Some(
                            Time::new(i64::from(f.num), i64::from(f.den))
                                .ok_or_else(|| overflow(field.span))?,
                        )
                    }
                    // A text alone (`Q:"Andante"`) sets no tempo; a later tempo replaces an
                    // earlier one.
                    FieldValue::Tempo(t) if t.rate != TempoRate::None => {
                        tempo = Some((t.clone(), field.span))
                    }
                    FieldValue::Key(k) => {
                        if let Some(s) = key::signature(k) {
                            walker.base.key = s;
                        }
                        walker.base.shift.apply(&k.properties);
                    }
                    FieldValue::PartOrder(items) => {
                        let mut order = Vec::new();
                        parts(items, &mut order, max_bars, field.span)?;
                        walker.part_order = Some((order, field.span));
                    }
                    FieldValue::Instruction(d) => walker.directive(d),
                    FieldValue::Voice(v) => voices.push((v.clone(), field.span)),
                    _ => {}
                },
            }
        }
        // §3.1.7: with no L:, the meter decides: under 3/4, a sixteenth; else an eighth.
        // M:C, M:C|, M:none, and no M: at all give an eighth.
        let measured = meter.as_ref().and_then(meter_length);
        walker.base.meter = measured.map(|(m, _, _)| m);
        walker.base.beat = measured.map(|(_, _, b)| b);
        walker.base.compound = measured.is_some_and(|(_, c, _)| c);
        walker.base.unit = match unit {
            Some(u) => u,
            None => match (&meter, measured) {
                (Some(Meter::Fraction { .. }), Some((m, _, _)))
                    if m < Time::new(3, 4).expect("3/4") =>
                {
                    Time::new(1, 16).expect("1/16")
                }
                _ => Time::new(1, 8).expect("1/8"),
            },
        };
        if let Some((t, span)) = tempo {
            walker.header_tempo = walker.base_tempo(&t, span)?;
        }
        for (v, span) in voices {
            let index = walker.voice(&v.id, Some(span));
            walker.voices[index].shift.apply(&v.properties);
            walker.name(index, &v.properties);
        }
        Ok(walker)
    }

    fn directive(&mut self, d: &crate::abc::ast::DirectiveValue) {
        if let crate::abc::ast::DirectiveArgs::PropagateAccidentals(p) = d.args {
            self.propagate = p;
        }
    }

    fn base_tempo(&self, tempo: &Tempo, span: Span) -> R<Option<(Time, u32, Span)>> {
        tempo_of(tempo, self.base.unit, span)
    }

    /// The index of a voice, made on its first mention from the header's state.
    fn voice(&mut self, id: &str, named: Option<Span>) -> usize {
        if let Some(i) = self.voices.iter().position(|v| v.id == id) {
            return i;
        }
        let mut v = self.base.clone();
        v.id = id.to_string();
        v.named = named;
        v.name = id.to_string();
        v.bars = vec![WBar::new(Time::ZERO, v.meter, v.beat)];
        self.voices.push(v);
        self.voices.len() - 1
    }

    fn name(&mut self, index: usize, properties: &[crate::abc::ast::Property]) {
        for p in properties {
            if let crate::abc::ast::Property::Name(n) = p {
                self.voices[index].name = n.clone();
            }
        }
    }

    /// The voice music goes to: the current one, else the first the header declares, else
    /// one called `1`.
    fn current(&mut self) -> usize {
        if let Some(i) = self.current {
            return i;
        }
        let i = if self.voices.is_empty() {
            self.voice("1", None)
        } else {
            0
        };
        self.current = Some(i);
        i
    }

    fn ignore(&mut self, what: &str) {
        *self.ignored.entry(what.to_string()).or_insert(0) += 1;
    }

    /// Reads a tune's body.
    pub fn body(&mut self, tune: &Tune) -> R<()> {
        for line in &tune.body {
            match line {
                BodyLine::Directive(d) => self.directive(&d.value),
                BodyLine::Field(f) => self.field(f)?,
                BodyLine::Music(m) => {
                    for element in &m.elements {
                        self.element(element)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// A field in the body, as a line or inline.
    fn field(&mut self, field: &Field) -> R<()> {
        match &field.value {
            FieldValue::Voice(v) => {
                let i = self.voice(&v.id, Some(field.span));
                self.voices[i].shift.apply(&v.properties);
                self.name(i, &v.properties);
                self.current = Some(i);
            }
            FieldValue::Key(k) => {
                let i = self.current();
                let v = &mut self.voices[i];
                if let Some(s) = key::signature(k) {
                    v.key = s;
                }
                v.shift.apply(&k.properties);
            }
            FieldValue::UnitLength(f) => {
                let i = self.current();
                self.voices[i].unit = Time::new(i64::from(f.num), i64::from(f.den))
                    .ok_or_else(|| overflow(field.span))?;
            }
            FieldValue::Meter(m) => {
                let i = self.current();
                let v = &mut self.voices[i];
                if !v.open().is_empty() || v.overlay.is_some() || v.bar_rest.is_some() {
                    return Err(problem(
                        field.span,
                        "3.1.6",
                        "M: field",
                        "the meter changes in the middle of a bar: change it at a bar line".into(),
                    ));
                }
                let measured = meter_length(m);
                v.meter = measured.map(|(m, _, _)| m);
                v.beat = measured.map(|(_, _, b)| b);
                v.compound = measured.is_some_and(|(_, c, _)| c);
                let (meter, beat) = (v.meter, v.beat);
                v.open_mut().meter = meter;
                v.open_mut().beat = beat;
            }
            FieldValue::Tempo(t) => {
                let i = self.current();
                let unit = self.voices[i].unit;
                if let Some((beat, bpm, span)) = tempo_of(t, unit, field.span)? {
                    let v = &mut self.voices[i];
                    let at = v.now_in_bar();
                    let bar = v.overlay.as_ref().map_or(v.bars.len() - 1, |o| o.bar);
                    // A second tempo at one place replaces the first.
                    let marks = &mut v.bars[bar].tempo;
                    marks.retain(|m| m.0 != at);
                    marks.push((at, beat, bpm, span));
                }
            }
            FieldValue::PartLabel(name) => {
                let i = self.current();
                let v = &mut self.voices[i];
                if !v.open().is_empty() || v.overlay.is_some() {
                    return Err(problem(
                        field.span,
                        "3.1.9",
                        "P: field",
                        "a part starts in the middle of a bar: mark it at a bar line".into(),
                    ));
                }
                let name = name.chars().next().unwrap_or(' ');
                let at = v.open().start;
                v.parts.push((at, name, field.span));
            }
            FieldValue::Instruction(d) => self.directive(d),
            FieldValue::Lyrics(tokens) => self.lyrics(tokens, field.span),
            _ => {}
        }
        Ok(())
    }

    fn element(&mut self, element: &Element) -> R<()> {
        match element {
            Element::Note(n) => self.item(Some(core::slice::from_ref(n)), None, None, n.span),
            Element::Chord(c) => self.item(None, Some(c), None, c.span),
            Element::Rest(r) => {
                let f = factor(&r.length).ok_or_else(|| overflow(r.span))?;
                self.item(None, None, Some(f), r.span)
            }
            Element::BarRest(b) => self.bar_rest(b.bars.unwrap_or(1), b.span),
            Element::Bar(b) => self.bar_line(b),
            Element::Ending(e) => self.ending(e),
            Element::Tuplet(t) => self.tuplet(t),
            Element::SlurStart { span, dotted } => {
                let i = self.current();
                self.voices[i]
                    .marks
                    .push((Mark::SlurStart { dotted: *dotted }, *span));
                Ok(())
            }
            Element::SlurEnd { span, dotted } => {
                let i = self.current();
                let v = &mut self.voices[i];
                match v.last {
                    Some((bar, item)) => {
                        v.bars[bar].items[item]
                            .marks
                            .push(Mark::SlurEnd { dotted: *dotted });
                        Ok(())
                    }
                    None => Err(problem(
                        *span,
                        "4.11",
                        "slur",
                        "a slur ends before any note".into(),
                    )),
                }
            }
            Element::Grace(g) => self.grace(g),
            Element::Decoration(d) => self.decoration(d),
            Element::Text(t) => {
                self.ignore(if t.placement.is_some() {
                    "annotation"
                } else {
                    "chord symbol"
                });
                Ok(())
            }
            Element::BrokenRhythm(b) => self.broken(b),
            Element::InlineField(f) => self.field(f),
            Element::Overlay { span, count } => self.overlay(*span, *count),
            Element::Space { .. }
            | Element::BeamJoin { .. }
            | Element::Spacer { .. }
            | Element::LineBreak { .. }
            | Element::Reserved { .. } => Ok(()),
        }
    }

    /// The end of the tune: each voice's last bar is closed.
    pub fn finish(mut self) -> R<(Vec<WVoice>, BTreeMap<String, u32>)> {
        let mut out = Vec::new();
        for v in &mut self.voices {
            let end = v.bars.last().map_or(Span::default(), |b| b.span);
            if let Some(o) = &v.overlay {
                if o.time != o.origin {
                    return Err(problem(
                        o.span,
                        "7.4",
                        "voice overlay",
                        "the overlay does not fill its bars before the music ends".into(),
                    ));
                }
                v.overlay = None;
            }
            v.check_clean("the end of the music")?;
            if !v.open().is_empty() || v.bar_rest.is_some() {
                v.close(end)?;
            }
            // A `|:` with no music after it repeats nothing (the standard's own list of bar
            // lines ends with one, §4.8).
            let open = v.bars.pop().expect("the open bar");
            if let Some((_, span)) = open.ending {
                return Err(problem(
                    span,
                    "4.10",
                    "ending",
                    "an ending starts where the music ends".into(),
                ));
            }
            if v.bars.is_empty() {
                continue;
            }
            out.push(WVoice {
                id: core::mem::take(&mut v.id),
                name: core::mem::take(&mut v.name),
                span: v.named.unwrap_or(v.bars[0].span),
                bars: core::mem::take(&mut v.bars),
                parts: core::mem::take(&mut v.parts),
            });
        }
        Ok((out, self.ignored))
    }
}

fn tempo_of(tempo: &Tempo, unit: Time, span: Span) -> R<Option<(Time, u32, Span)>> {
    match &tempo.rate {
        TempoRate::None => Ok(None),
        TempoRate::Beats { beats, bpm } => {
            let mut beat = Time::ZERO;
            for b in beats {
                let f =
                    Time::new(i64::from(b.num), i64::from(b.den)).ok_or_else(|| overflow(span))?;
                beat = beat.checked_add(f).ok_or_else(|| overflow(span))?;
            }
            Ok(Some((beat, *bpm, span)))
        }
        TempoRate::UnitLengths { count, bpm, .. } => {
            let beat = unit
                .checked_scale(i64::from(count.unwrap_or(1)), 1)
                .ok_or_else(|| overflow(span))?;
            Ok(Some((beat, *bpm, span)))
        }
    }
    .and_then(|t| match t {
        Some((beat, bpm, _)) if beat.is_zero() || bpm == 0 => Err(problem(
            span,
            "3.1.8",
            "Q: field",
            "a tempo of no beat or no beats a minute".into(),
        )),
        t => Ok(t),
    })
}

/// A header `P:` as the parts in order (§3.1.9), at most `max` of them. The parser nests
/// groups at most 16 deep, so the recursion is bounded.
fn parts(items: &[PartItem], out: &mut Vec<char>, max: u64, span: Span) -> R<()> {
    for item in items {
        let (PartItem::Part { repeat, .. } | PartItem::Group { repeat, .. }) = item;
        for _ in 0..repeat.unwrap_or(1) {
            let before = out.len();
            match item {
                PartItem::Part { name, .. } => out.push(*name),
                PartItem::Group { items, .. } => parts(items, out, max, span)?,
            }
            if out.len() == before {
                break; // a group of nothing, however often, is nothing
            }
            if out.len() as u64 > max {
                return Err(problem(
                    span,
                    "3.1.9",
                    "P: field",
                    format!("the parts are played more than {max} times"),
                ));
            }
        }
    }
    Ok(())
}
