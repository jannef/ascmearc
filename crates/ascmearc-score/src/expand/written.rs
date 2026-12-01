//! Stage 1 of the expansion (design §5.1): each voice's written music, in the order written.
//! Unit lengths, broken rhythm, tuplets, chords, bar rests, and overlays become items with
//! lengths; the bars they stand in are kept with their repeat signs, endings, and parts, for
//! stage 2 to unroll. Keys and accidentals are read here too: they follow the text (a key
//! signature is in force where it is written, and an accidental only to its bar's end, and a
//! bar is unrolled whole), so they come out as stage 3 of design §5.1 would have them; only a
//! tie's second note waits for the played order (`place.rs`).

use std::collections::BTreeMap;

use super::Problem;
use super::key::{self, BarAccidentals, Shift, Signature};
use super::timeline::{Grace, GraceNote, Mark};
use crate::abc::ast::{
    BarLine, BodyLine, BrokenRhythm, Chord, Decoration, Element, Ending, Field, FieldValue,
    GraceItem, HeaderLine, Length, Mark as AstMark, Meter, Note, PartItem, Propagate, Span,
    Tempo, TempoRate, Tune, Tuplet,
};
use crate::abc::decoration::{self, Answer};
use crate::time::Time;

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
    fn new(start: Time, meter: Option<Time>) -> WBar {
        WBar {
            start,
            length: Time::ZERO,
            meter,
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
    pub bars: Vec<WBar>,
    /// Part marks (§3.1.9): the written time, the part, where.
    pub parts: Vec<(Time, char, Span)>,
}

/// An overlay in progress (§7.4: "Each & operator sets the time point of the music back by
/// one bar line ... This may only be used to add one complete bar's worth of music for each
/// &").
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
    key: Signature,
    shift: Shift,
    unit: Time,
    meter: Option<Time>,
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

/// The length a meter gives a bar, and whether it is compound; `None` in free meter.
fn meter_length(meter: &Meter) -> Option<(Time, bool)> {
    match meter {
        Meter::None => None,
        Meter::Common => Some((Time::WHOLE, false)),
        Meter::Cut => Some((Time::WHOLE, false)),
        Meter::Fraction {
            numerator,
            denominator,
            ..
        } => {
            let sum: i64 = numerator.iter().map(|n| i64::from(*n)).sum();
            let compound = *denominator == 8 && numerator.len() == 1 && [6, 9, 12].contains(&sum);
            Some((Time::new(sum, i64::from(*denominator))?, compound))
        }
    }
}

/// `2`, `/`, `//`, `/4`, `3/2` as a multiple of the unit.
fn factor(length: &Length) -> Option<Time> {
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
fn played(d: &Decoration) -> bool {
    match &d.mark {
        AstMark::Staccato => true,
        AstMark::Named(name) => decoration::answer(name) == Answer::Played,
    }
}

/// The canonical name of a played decoration (design §4.4).
fn canonical(name: &str) -> &str {
    match name {
        "<(" => "crescendo(",
        "<)" => "crescendo)",
        ">(" => "diminuendo(",
        ">)" => "diminuendo)",
        ">" | "emphasis" => "accent",
        other => other,
    }
}

fn is_dynamic(name: &str) -> bool {
    matches!(
        name,
        "pppp" | "ppp" | "pp" | "p" | "mp" | "mf" | "f" | "ff" | "fff" | "ffff" | "sfz"
    )
}

fn is_hairpin(name: &str) -> bool {
    matches!(
        name,
        "crescendo(" | "crescendo)" | "diminuendo(" | "diminuendo)"
    )
}

fn is_fermata(name: &str) -> bool {
    matches!(name, "fermata" | "invertedfermata")
}

impl Walker {
    /// The state the tune header leaves: what the file header and the defaults before the tune
    /// set, then the tune's own header.
    pub fn new(inherited: &[&HeaderLine], tune: &Tune, max_bars: u64) -> R<Walker> {
        let base = VoiceWalk {
            id: String::new(),
            name: String::new(),
            key: [0; 7],
            shift: Shift::default(),
            unit: Time::new(1, 8).expect("1/8"),
            meter: None,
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
                    FieldValue::Voice(v) => voices.push(v.clone()),
                    _ => {}
                },
            }
        }
        // §3.1.7: with no L:, the meter decides: under 3/4, a sixteenth; else an eighth.
        // M:C, M:C|, M:none, and no M: at all give an eighth.
        let measured = meter.as_ref().and_then(meter_length);
        walker.base.meter = measured.map(|(m, _)| m);
        walker.base.compound = measured.is_some_and(|(_, c)| c);
        walker.base.unit = match unit {
            Some(u) => u,
            None => match (&meter, measured) {
                (Some(Meter::Fraction { .. }), Some((m, _)))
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
        for v in voices {
            let index = walker.voice(&v.id);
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
    fn voice(&mut self, id: &str) -> usize {
        if let Some(i) = self.voices.iter().position(|v| v.id == id) {
            return i;
        }
        let mut v = self.base.clone();
        v.id = id.to_string();
        v.name = id.to_string();
        v.bars = vec![WBar::new(Time::ZERO, v.meter)];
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
            self.voice("1")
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
                let i = self.voice(&v.id);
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
                if !v.open().is_empty() || v.overlay.is_some() {
                    return Err(problem(
                        field.span,
                        "3.1.6",
                        "M: field",
                        "the meter changes in the middle of a bar: change it at a bar line".into(),
                    ));
                }
                let measured = meter_length(m);
                v.meter = measured.map(|(m, _)| m);
                v.compound = measured.is_some_and(|(_, c)| c);
                let meter = v.meter;
                v.open_mut().meter = meter;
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
            _ => {}
        }
        Ok(())
    }

    fn element(&mut self, element: &Element) -> R<()> {
        match element {
            Element::Note(n) => self.item(Some(std::slice::from_ref(n)), None, None, n.span),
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

    fn decoration(&mut self, d: &Decoration) -> R<()> {
        let name = match &d.mark {
            AstMark::Staccato => "staccato".to_string(),
            AstMark::Named(n) => n.clone(),
        };
        if played(d) {
            let i = self.current();
            let v = &mut self.voices[i];
            let name = canonical(&name);
            if matches!(name, "crescendo)" | "diminuendo)") {
                // §4.14: "end of a < crescendo mark, placed after the last note".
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

    fn tuplet(&mut self, t: &Tuplet) -> R<()> {
        let i = self.current();
        let v = &mut self.voices[i];
        let p = i64::from(t.p);
        // §4.13: "If q is not given, it defaults as above": 3 for 2, 4, and 8; 2 for 3 and 6;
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

    fn grace(&mut self, g: &crate::abc::ast::Grace) -> R<()> {
        let i = self.current();
        let propagate = self.propagate;
        let _ = propagate;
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
                pitches.push(super::timeline::Pitch(sounding(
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

    fn broken(&mut self, b: &BrokenRhythm) -> R<()> {
        let i = self.current();
        let v = &mut self.voices[i];
        let Some((bar, item)) = v.last.filter(|_| v.marks.is_empty() || true) else {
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
            n.length = n.length.checked_mul(first).ok_or_else(|| overflow(b.span))?;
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
    fn item(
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
        // Pitches.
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
            notes.push(WNote {
                pitch: i64::from(pitch),
                letter,
                octave,
                explicit: n.accidental.is_some(),
                length,
                tie: tie_all || n.tie.is_some(),
                marks,
                span: n.span,
            });
        }
        // Marks: on a rest, only what a rest can carry.
        let mut marks = Vec::new();
        let pending = std::mem::take(&mut v.marks);
        let is_rest = rest.is_some();
        let mut dropped = Vec::new();
        for (m, _) in pending {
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
        let graces = std::mem::take(&mut v.graces);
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

    fn bar_rest(&mut self, bars: u32, span: Span) -> R<()> {
        let i = self.current();
        let v = &mut self.voices[i];
        if v.meter.is_none() {
            return Err(problem(
                span,
                "4.5",
                "bar rest",
                "a bar rest in free meter: a bar has no length here, so write a rest's".into(),
            ));
        }
        if !v.open().is_empty() || v.overlay.is_some() || !v.graces.is_empty() {
            return Err(bar_rest_alone(span));
        }
        if bars == 0 {
            return Err(problem(
                span,
                "4.5",
                "bar rest",
                "a rest of no bars".into(),
            ));
        }
        if u64::from(bars) > self.max_bars {
            return Err(problem(
                span,
                "4.5",
                "bar rest",
                format!("{bars} bars of rest: more than a piece may hold"),
            ));
        }
        v.bar_rest = Some((bars, span));
        Ok(())
    }

    fn ending(&mut self, e: &Ending) -> R<()> {
        let i = self.current();
        let v = &mut self.voices[i];
        if !v.open().is_empty() || v.overlay.is_some() || v.bar_rest.is_some() {
            return Err(problem(
                e.span,
                "4.10",
                "ending",
                "an ending starts at a bar line".into(),
            ));
        }
        v.open_mut().ending = Some((e.passes.clone(), e.span));
        Ok(())
    }

    fn overlay(&mut self, span: Span, count: u32) -> R<()> {
        let i = self.current();
        let v = &mut self.voices[i];
        v.check_clean(span, "voice overlay")?;
        let origin = match &v.overlay {
            Some(o) => {
                if o.time != o.origin {
                    return Err(problem(
                        span,
                        "7.4",
                        "voice overlay",
                        format!(
                            "the overlay holds {} of music where its bars hold {}: an overlay \
                             adds one complete bar's worth for each &",
                            o.time.checked_sub(v.bars[o.bar].start).unwrap_or(Time::ZERO),
                            o.origin.checked_sub(v.bars[o.bar].start).unwrap_or(Time::ZERO)
                        ),
                    ));
                }
                o.origin
            }
            None => v.now(),
        };
        let layer = v.overlay.as_ref().map_or(1, |o| o.layer + 1);
        // §7.4: set back by `count` bar lines, counting the bar lines before the time point.
        let starts: Vec<(usize, Time)> = v
            .bars
            .iter()
            .enumerate()
            .map(|(i, b)| (i, b.start))
            .filter(|(_, s)| *s < origin)
            .collect();
        let Some(&(bar, rewind)) = starts.iter().rev().nth(count as usize - 1) else {
            return Err(problem(
                span,
                "7.4",
                "voice overlay",
                format!("an overlay set back by {count} bar lines goes back past the music"),
            ));
        };
        let _ = rewind;
        while v.accidentals.len() <= layer as usize {
            v.accidentals.push(BarAccidentals::default());
        }
        v.accidentals[layer as usize].clear();
        v.overlay = Some(Overlay {
            layer,
            origin,
            time: v.bars[bar].start,
            bar,
            span,
        });
        v.last = None;
        Ok(())
    }

    fn bar_line(&mut self, b: &BarLine) -> R<()> {
        let i = self.current();
        let max_bars = self.max_bars;
        let v = &mut self.voices[i];
        // Decorations waiting for a note are on the bar line (§4.14).
        let pending = std::mem::take(&mut v.marks);
        let mut dropped = Vec::new();
        for (m, span) in pending {
            match &m {
                Mark::Decoration(name) if is_fermata(name) => {
                    return Err(problem(
                        span,
                        "4.14",
                        "decoration",
                        "a fermata on a bar line is not played yet: it would add time where \
                         the score has none (put it on the note or rest before)"
                            .into(),
                    ));
                }
                // A dynamic or a hairpin's end holds from here on: it goes to the next note.
                Mark::Decoration(name) if is_dynamic(name) || is_hairpin(name) => {
                    v.marks.push((m, span))
                }
                Mark::Decoration(name) => dropped.push(name.clone()),
                // A slur that starts before a bar line starts on the next note.
                _ => v.marks.push((m, span)),
            }
        }
        if !v.graces.is_empty() {
            let span = v.graces[0].span;
            return Err(graces_alone(span));
        }
        if let Some(broken) = &v.broken {
            return Err(problem(
                broken.span,
                "4.4",
                "broken rhythm",
                "a broken rhythm across a bar line".into(),
            ));
        }
        v.last_broken = false;
        let shape: String = b.shape.chars().filter(|c| *c != ':').collect();
        let section = shape.chars().count() >= 2 && shape != "[|]";
        let (end, start) = (b.repeat_end(), b.repeat_start());
        if let Some(o) = v.overlay.clone() {
            // A bar line in an overlay: the overlay must have reached the main music's next
            // bar line.
            let next = v.bars.get(o.bar + 1).map_or(o.origin, |n| n.start);
            if o.time != next {
                return Err(problem(
                    b.span,
                    "7.4",
                    "voice overlay",
                    format!(
                        "the overlay holds {} of music in a bar of {}: an overlay adds one \
                         complete bar's worth for each &",
                        o.time
                            .checked_sub(v.bars[o.bar].start)
                            .unwrap_or(Time::ZERO),
                        next.checked_sub(v.bars[o.bar].start).unwrap_or(Time::ZERO)
                    ),
                ));
            }
            let layer = o.layer as usize;
            v.accidentals[layer].clear();
            if o.time < o.origin {
                // Inside: on into the next bar.
                if end > 0 || start > 0 {
                    return Err(overlay_repeat(b.span));
                }
                v.overlay.as_mut().expect("an overlay").bar += 1;
                v.last = None;
                return Ok(());
            }
            // The overlay ends here. If the main bar was still open, this is its bar line
            // too; if it had closed, the main music is at a bar line already.
            v.overlay = None;
            v.last = None;
            let open_start = v.open().start;
            if o.origin == open_start {
                if end > 0 || start > 0 || section {
                    return Err(overlay_repeat(b.span));
                }
                return Ok(());
            }
        }
        let _ = max_bars;
        if v.open().is_empty() && v.bar_rest.is_none() {
            // Two bar lines with nothing between (`|` at a line's end, `|:` at the next
            // line's start) are one.
            if end > 0 || section {
                let Some(previous) = v.closed_mut() else {
                    return Err(problem(
                        b.span,
                        "4.8",
                        "repeat",
                        "a repeat or a section ends before any music".into(),
                    ));
                };
                if end > 0 {
                    if let Some((_, at)) = previous.end_repeat {
                        let _ = at;
                        return Err(problem(
                            b.span,
                            "4.8",
                            "repeat",
                            "two repeat ends with no music between".into(),
                        ));
                    }
                    previous.end_repeat = Some((end, b.span));
                }
                previous.section_end |= section;
            }
            if start > 0 {
                v.open_mut().start_repeat = Some((start, b.span));
            }
            for a in &mut v.accidentals {
                a.clear();
            }
            for name in dropped {
                self.ignore(&format!("!{name}! on a bar line"));
            }
            return Ok(());
        }
        v.close(b.span)?;
        let closed = v.bars.len() - 2;
        if end > 0 {
            v.bars[closed].end_repeat = Some((end, b.span));
        }
        v.bars[closed].section_end = section;
        if start > 0 {
            v.open_mut().start_repeat = Some((start, b.span));
        }
        for name in dropped {
            self.ignore(&format!("!{name}! on a bar line"));
        }
        Ok(())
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
            v.check_clean(end, "the end of the music")?;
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
                id: std::mem::take(&mut v.id),
                name: std::mem::take(&mut v.name),
                bars: std::mem::take(&mut v.bars),
                parts: std::mem::take(&mut v.parts),
            });
        }
        Ok((out, self.ignored))
    }
}

impl VoiceWalk {
    fn open(&self) -> &WBar {
        self.bars.last().expect("the open bar")
    }

    fn open_mut(&mut self) -> &mut WBar {
        self.bars.last_mut().expect("the open bar")
    }

    fn closed_mut(&mut self) -> Option<&mut WBar> {
        let n = self.bars.len();
        if n >= 2 {
            self.bars.get_mut(n - 2)
        } else {
            None
        }
    }

    fn layer(&self) -> u32 {
        self.overlay.as_ref().map_or(0, |o| o.layer)
    }

    /// The time point, in the written order.
    fn now(&self) -> Time {
        match &self.overlay {
            Some(o) => o.time,
            None => self
                .open()
                .start
                .checked_add(self.time)
                .unwrap_or(self.time),
        }
    }

    fn now_in_bar(&self) -> Time {
        match &self.overlay {
            Some(o) => o
                .time
                .checked_sub(self.bars[o.bar].start)
                .unwrap_or(Time::ZERO),
            None => self.time,
        }
    }

    /// Moves the time point on.
    fn advance(&mut self, by: Time, span: Span) -> R<()> {
        match &mut self.overlay {
            Some(o) => {
                o.time = o.time.checked_add(by).ok_or_else(|| overflow(span))?;
                let end = self.bars.get(o.bar + 1).map_or(o.origin, |n| n.start);
                if o.time > end {
                    return Err(problem(
                        span,
                        "7.4",
                        "voice overlay",
                        "the overlay runs past its bar: an overlay adds one complete bar's \
                         worth for each &"
                            .into(),
                    ));
                }
            }
            None => {
                self.time = self.time.checked_add(by).ok_or_else(|| overflow(span))?;
                let open = self.bars.last_mut().expect("the open bar");
                open.length = self.time;
            }
        }
        Ok(())
    }

    /// Nothing may wait for a note here.
    fn check_clean(&self, span: Span, at: &'static str) -> R<()> {
        if let Some(g) = self.graces.first() {
            return Err(graces_alone(g.span));
        }
        if let Some(b) = &self.broken {
            return Err(problem(
                b.span,
                "4.4",
                "broken rhythm",
                "a broken rhythm needs a note after it".into(),
            ));
        }
        if let Some((left, _, _, tspan)) = self.tuplets.first() {
            return Err(problem(
                *tspan,
                "4.13",
                "tuplet",
                format!("the tuplet wants {left} more notes before {at}"),
            ));
        }
        if let Some((m, mspan)) = self.marks.first() {
            let what = match m {
                Mark::Decoration(n) => format!("the decoration !{n}!"),
                _ => "the slur".to_string(),
            };
            let _ = span;
            return Err(problem(
                *mspan,
                "4.14",
                "decoration",
                format!("{what} has no note after it before {at}"),
            ));
        }
        Ok(())
    }

    /// Closes the open bar, and opens the next.
    fn close(&mut self, span: Span) -> R<()> {
        let meter = self.meter;
        let bar_rest = self.bar_rest.take();
        let first = self.bars.len() == 1;
        let open = self.bars.last_mut().expect("the open bar");
        if open.items.is_empty() && bar_rest.is_none() {
            open.span = span;
        }
        if let Some((count, rspan)) = bar_rest {
            // `Z4`: four bars of rest, each a bar of its own.
            let m = meter.expect("a bar rest has a meter");
            let template = open.clone();
            self.bars.pop();
            let mut start = template.start;
            for k in 0..count {
                let mut bar = WBar::new(start, Some(m));
                bar.length = m;
                bar.span = rspan;
                if k == 0 {
                    bar.start_repeat = template.start_repeat;
                    bar.ending = template.ending.clone();
                    bar.tempo = template.tempo.clone();
                }
                bar.items.push(WItem {
                    offset: Time::ZERO,
                    advance: m,
                    layer: 0,
                    notes: Vec::new(),
                    rest: true,
                    marks: if k == 0 {
                        std::mem::take(&mut self.marks)
                            .into_iter()
                            .map(|(m, _)| m)
                            .collect()
                    } else {
                        Vec::new()
                    },
                    graces: Vec::new(),
                    span: rspan,
                });
                bar.number = self.number;
                self.number += 1;
                start = start.checked_add(m).ok_or_else(|| overflow(rspan))?;
                self.bars.push(bar);
            }
        } else {
            // A first bar shorter than its meter is a pickup: bar 0.
            let pickup = first
                && open.meter.is_some_and(|m| open.length < m);
            if pickup {
                open.number = 0;
            } else {
                open.number = self.number;
                self.number += 1;
            }
        }
        let start = {
            let last = self.bars.last().expect("a bar");
            last.start
                .checked_add(last.length)
                .ok_or_else(|| overflow(span))?
        };
        self.bars.push(WBar::new(start, meter));
        self.time = Time::ZERO;
        for a in &mut self.accidentals {
            a.clear();
        }
        self.last = None;
        Ok(())
    }
}

fn tempo_of(tempo: &Tempo, unit: Time, span: Span) -> R<Option<(Time, u32, Span)>> {
    match &tempo.rate {
        TempoRate::None => Ok(None),
        TempoRate::Beats { beats, bpm } => {
            let mut beat = Time::ZERO;
            for b in beats {
                let f = Time::new(i64::from(b.num), i64::from(b.den)).ok_or_else(|| overflow(span))?;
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

/// The factors of a broken rhythm (§4.4): `>` is 3/2 and 1/2, `>>` 7/4 and 1/4, `>>>` 15/8
/// and 1/8; `<` the other way round.
fn broken_factors(b: &BrokenRhythm) -> (Time, Time) {
    let den = 1_i64 << b.count;
    let long = Time::new(2 * den - 1, den).expect("a factor");
    let short = Time::new(1, den).expect("a factor");
    if b.dots_first {
        (long, short)
    } else {
        (short, long)
    }
}

fn unequal(span: Span, first: Time, second: Time) -> Problem {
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

fn bar_rest_alone(span: Span) -> Problem {
    problem(
        span,
        "4.5",
        "bar rest",
        "a bar rest fills its bars alone: put a bar line after it".into(),
    )
}

fn graces_alone(span: Span) -> Problem {
    problem(
        span,
        "4.12",
        "grace notes",
        "grace notes need a note after them".into(),
    )
}

fn overlay_repeat(span: Span) -> Problem {
    problem(
        span,
        "7.4",
        "voice overlay",
        "a repeat or a section line inside an overlay: write it in the voice's own music".into(),
    )
}

/// The sounding pitch: the written one moved by the voice's transposition, within MIDI's
/// range.
fn sounding(written: i64, shift: Shift, span: Span) -> R<i32> {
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

/// A header `P:` as the parts in order (§3.1.9), at most `max` of them.
fn parts(items: &[PartItem], out: &mut Vec<char>, max: u64, span: Span) -> R<()> {
    for item in items {
        let (repeat, body): (u32, Box<dyn Fn(&mut Vec<char>) -> R<()>>) = match item {
            PartItem::Part { name, repeat } => {
                let name = *name;
                (repeat.unwrap_or(1), Box::new(move |out| {
                    out.push(name);
                    Ok(())
                }))
            }
            PartItem::Group { items, repeat } => (
                repeat.unwrap_or(1),
                Box::new(move |out| parts(items, out, max, span)),
            ),
        };
        for _ in 0..repeat {
            body(out)?;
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
