//! A voice's items to notes: each note's gain from the voice's dynamics, its
//! hairpins, an accent, an sfz, and an expression; its sounding length from its gate; and a
//! gain ramp for a note held across a hairpin.
//!
//! **A dynamic belongs to its voice**, whichever layer writes it. The voice's level is a
//! function of the position: before any mark, `[dynamics].start`; from a mark, its level; under
//! a hairpin, a straight line from the level where it starts to the first dynamic mark after its
//! start and up to its end (and from there that mark's level), or, with no such mark, to
//! `[dynamics].hairpin` dB louder or softer at its end, which then holds. So does one with a mark
//! on the note after it that lies the other way: a crescendo, then a sudden `p`. A note takes the level
//! at its onset ("per-note gains for notes that start under it"). Only a note
//! **held across** a hairpin, one that starts where the hairpin starts or before it and still
//! sounds after, gets a ramp of the difference ("a note ramp for a note held across it": a
//! horn's long note swells); a note that starts inside a hairpin keeps its onset's gain.
//!
//! **A note's gate** is, in this order: the shortest of its articulations (`staccato`, `wedge`,
//! `tenuto`, on the note or its chord); `[gate].slur` when a slur that holds it goes on past it
//! (slurs nest); an expression's gate; its voice's `gate`, 1 for one that sings words; `[gate].default`. A
//! breath mark (`!breath!`, and the phrase marks) cuts `[gate].breath` from the end of each note
//! that ends where the marked item starts, in its layer, unless the gate cut more.

use super::file::{OPEN, Performance};
use super::ornaments::{self, Degree};
use super::position::Position;
use super::settings::{self, Settings};
use super::{Fault, Origin, voice_list};
use crate::abc::ast::Span;
use crate::expand::{ChordNote, Item, Limits, Mark, Pitch, Timeline};
use crate::fixed::Fixed;
use crate::score::{Marked, Marks, Note, NoteParam, NoteRamp, Word};
use crate::time::{Share, Time};
use alloc::string::String;
use alloc::vec::Vec;

/// An expression, resolved against the score.
#[derive(Clone, Debug)]
pub(crate) struct Expr {
    pub word: String,
    pub at_text: String,
    pub names: Vec<String>,
    /// Channels, in the score's order.
    pub voices: Vec<usize>,
    /// Where it starts: one a pass of its bar.
    pub times: Vec<Time>,
    pub gain: Option<Fixed>,
    pub gate: Option<Share>,
    pub vibrato: Option<Fixed>,
    pub tone: Option<String>,
    /// How many notes it reached.
    pub reached: u32,
}

pub(crate) fn expressions(timeline: &Timeline, perf: &Performance) -> Result<Vec<Expr>, Fault> {
    let mut out: Vec<Expr> = Vec::new();
    for e in &perf.expression {
        let x = e.get_ref();
        let voices = voice_list(timeline, &x.voices)?;
        let at = Position::parse(x.at.get_ref())
            .and_then(|p| p.times(&timeline.bars, timeline.length))
            .map_err(|m| Fault::perf(x.at.span(), m))?;
        let gain = x
            .gain
            .as_ref()
            .map(|g| settings::GAIN.check(g, Origin::Performance, "[[expression]].gain"))
            .transpose()?;
        let gate = x
            .gate
            .as_ref()
            .map(|g| settings::check_gate(g, Origin::Performance, "[[expression]].gate"))
            .transpose()?;
        let vibrato = (x.vibrato.as_ref())
            .map(|v| settings::VIBRATO.check(v, Origin::Performance, "[[expression]].vibrato"))
            .transpose()?;
        let tone = x.tone.as_ref().map(|tone| tone.get_ref().clone());
        if gain.is_none() && gate.is_none() && vibrato.is_none() && tone.is_none() {
            return Err(Fault::perf(
                e.span(),
                format!(
                    "the expression \"{}\" says nothing: give it a gain, a gate, a vibrato, or a tone",
                    x.word.get_ref()
                ),
            ));
        }
        for other in &out {
            if let Some(v) = voices.iter().find(|v| other.voices.contains(v))
                && let Some(t) = at.iter().find(|t| other.times.contains(t))
            {
                return Err(Fault::perf(
                    x.at.span(),
                    format!(
                        "the expressions \"{}\" and \"{}\" both start on voice {} at {}: one at a time",
                        other.word,
                        x.word.get_ref(),
                        timeline.voices[*v].id,
                        super::position_name(*t, &timeline.bars, timeline.length)
                    ),
                ));
            }
        }
        out.push(Expr {
            word: x.word.get_ref().clone(),
            at_text: x.at.get_ref().clone(),
            names: voices
                .iter()
                .map(|&k| timeline.voices[k].id.clone())
                .collect(),
            voices,
            times: at,
            gain,
            gate,
            vibrato,
            tone,
            reached: 0,
        });
    }
    Ok(out)
}

/// The notes of every voice, before they are ordered: ids are provisional indices.
#[derive(Clone, Debug)]
pub(crate) struct Built {
    pub notes: Vec<Note>,
    /// The written note each of `notes` came from, by index.
    pub spans: Vec<Span>,
    /// [`Report::sung`](crate::report::Report::sung).
    pub sung: Vec<(u16, Time, Span)>,
    /// The most notes the piece may perform, graces and ornament steps included
    /// ([`Limits::notes`]).
    pub limit: u32,
    pub ramps: Vec<NoteRamp>,
    /// The syllables sung ([`super::words`]), and their lines' places.
    pub words: Vec<(Word, Span)>,
    pub marks: Vec<Marked>,
    /// [`Score::tones`](crate::score::Score::tones).
    pub tones: Vec<String>,
    /// Where the levels go astray ([`astray`]): warnings, not refusals.
    pub astray: Vec<Fault>,
    /// The stretches under fermatas, with the written mark's place.
    pub fermatas: Vec<(Time, Time, Span)>,
}

/// The marks that cut a breath before their item.
const BREATHS: &[&str] = &["breath", "longphrase", "mediumphrase", "shortphrase"];

/// Whether an item cuts a breath from the notes that end where it starts.
pub(crate) fn breathes(item: &Item) -> bool {
    names(&item.marks).any(|m| BREATHS.contains(&m))
}

fn names(marks: &[Mark]) -> impl Iterator<Item = &str> {
    marks.iter().filter_map(|m| match m {
        Mark::Decoration(n) => Some(n.as_str()),
        _ => None,
    })
}

/// A stretch of a voice's level: a mark's constant (`from == to`) or a hairpin's line.
#[derive(Clone, Copy, Debug)]
struct Piece {
    from: Time,
    to: Time,
    start: Fixed,
    end: Fixed,
    ramp: bool,
}

impl Piece {
    fn value(&self, t: Time) -> Fixed {
        if !self.ramp || t >= self.to {
            return self.end;
        }
        if t <= self.from {
            return self.start;
        }
        let share = t
            .checked_sub(self.from)
            .and_then(|x| x.checked_div(self.to.checked_sub(self.from)?))
            .expect("inside the piece");
        self.start
            .lerp(self.end, share)
            .expect("between two fixed values")
    }
}

/// A voice's level as a function of the position.
struct Level {
    start: Fixed,
    /// Sorted by (from, marks before ramps).
    pieces: Vec<Piece>,
}

impl Level {
    fn at(&self, t: Time) -> Fixed {
        let k = self.pieces.partition_point(|p| p.from <= t);
        match k.checked_sub(1) {
            None => self.start,
            Some(k) => self.pieces[k].value(t),
        }
    }

    fn insert(&mut self, p: Piece) {
        let k = self
            .pieces
            .partition_point(|q| (q.from, q.ramp) <= (p.from, p.ramp));
        self.pieces.insert(k, p);
    }
}

/// How far hairpins with no mark to reach may take a voice from its last mark before [`astray`]
/// warns: three of the default step. A long fade or swell to a mark passes at any length.
const FAR: Fixed = Fixed::from_raw(12 * crate::fixed::ONE);

/// A hairpin of a voice: `[from, to)`, louder or softer.
#[derive(Clone, Copy, Debug)]
struct Hairpin {
    from: Time,
    to: Time,
    up: bool,
    span: Span,
}

impl Hairpin {
    /// The mark it leads to from the level `start`, with its place: the first after its start and
    /// up to its end. A mark on the note after it that does not lie its way (a crescendo, then a
    /// sudden `p`) is not one: the hairpin goes its step, and the mark comes after.
    fn target(&self, marks: &[(Time, u32, usize, Fixed)], start: Fixed) -> Option<(Time, Fixed)> {
        let mark = marks.iter().find(|m| m.0 > self.from && m.0 <= self.to)?;
        let (at, to) = (mark.0, mark.3);
        let on_its_way = if self.up { to > start } else { to < start };
        (at < self.to || on_its_way).then_some((at, to))
    }
}

pub(super) fn overflow(span: Span) -> Fault {
    Fault::score(
        span,
        "4.14",
        "note",
        "the performance of this note runs past the exact arithmetic".into(),
    )
}

pub(crate) fn build(
    timeline: &Timeline,
    s: &Settings,
    voice_gates: &[Option<Share>],
    exprs: &mut [Expr],
    limits: &Limits,
) -> Result<Built, Fault> {
    let mut built = Built {
        notes: Vec::new(),
        spans: Vec::new(),
        sung: Vec::new(),
        limit: limits.notes,
        ramps: Vec::new(),
        words: Vec::new(),
        marks: Vec::new(),
        tones: Vec::new(),
        fermatas: Vec::new(),
        astray: Vec::new(),
    };
    for (c, voice) in timeline.voices.iter().enumerate() {
        let items = &voice.items;
        // The voice's dynamic marks, in time order (then by layer, then as written).
        let mut marks: Vec<(Time, u32, usize, Fixed)> = Vec::new();
        for (k, item) in items.iter().enumerate() {
            let all = names(&item.marks).chain(item.notes.iter().flat_map(|n| names(&n.marks)));
            for name in all {
                if let Some(level) = s.level(name) {
                    marks.push((item.at, item.layer, k, level));
                }
            }
        }
        marks.sort_by_key(|m| (m.0, m.1, m.2));
        let hairpins = hairpins(items)?;
        let level = level(s, &marks, &hairpins, &sounding(items))?;
        astray(s, &voice.id, &marks, &hairpins, &level, &mut built.astray);
        let windows = expression_windows(c, exprs, &marks, timeline.length);
        let vibratos = starts(c, exprs, |e| e.vibrato.is_some());
        let tones = starts(c, exprs, |e| e.tone.is_some());
        let gate = voice_gates[c].unwrap_or(s.gate);
        // Each layer in turn: the items are sorted by layer, then by time.
        let mut start = 0;
        while start < items.len() {
            let layer = items[start].layer;
            let end = start + items[start..].partition_point(|i| i.layer == layer);
            let run = &items[start..end];
            let joined = slurs(run);
            let trilled = ornaments::extended_trills(run)?;
            let graces = ornaments::graces(run, &s.grace, s.breath)?;
            for (k, item) in run.iter().enumerate() {
                fermatas(item, &mut built.fermatas)?;
                let window = windows
                    .iter()
                    .find(|w| w.0 <= item.at && item.at < w.1)
                    .map(|w| w.2);
                let holds =
                    |starts: &[(Time, usize)]| starts.iter().rfind(|s| s.0 <= item.at).map(|s| s.1);
                let (vibrato, tone) = (holds(&vibratos), holds(&tones));
                let shift = graces.shift[k];
                let mut sounds: Vec<Sound> = Vec::new();
                for (j, n) in item.notes.iter().enumerate() {
                    let on = item.at.checked_add(shift).ok_or_else(|| overflow(n.span))?;
                    // Where the note ends as written: where its slur and a breath are read.
                    let wend = item
                        .at
                        .checked_add(n.length)
                        .ok_or_else(|| overflow(n.span))?;
                    // Less what graces took, its own and the next note's.
                    let written = n
                        .length
                        .checked_sub(shift)
                        .and_then(|x| x.checked_sub(graces.cut[k][j]))
                        .ok_or_else(|| overflow(n.span))?;
                    let all: Vec<&str> = names(&item.marks).chain(names(&n.marks)).collect();
                    // The item where the note ends: its last that starts before the end.
                    let last = k + run[k..].partition_point(|i| i.at < wend) - 1;
                    // The items of the layer that start where the note ends (the run is
                    // sorted by time).
                    let mut after = run[last + 1..].iter().take_while(|i| i.at == wend);
                    let sounds_on = after.clone().any(|i| !i.rest);
                    let breath = after.any(breathes);
                    let mut marks = Marks::default();
                    // Over a rest or a breath it goes on to nothing.
                    if joined[last] && sounds_on && !breath {
                        marks = Marks::SLUR;
                    }
                    for (name, mark) in [
                        ("staccato", Marks::STACCATO),
                        ("wedge", Marks::WEDGE),
                        ("tenuto", Marks::TENUTO),
                        ("accent", Marks::ACCENT),
                        ("sfz", Marks::SFZ),
                    ] {
                        if all.contains(&name) {
                            marks = marks.and(mark);
                        }
                    }
                    let articulation = [
                        (Marks::STACCATO, s.staccato),
                        (Marks::WEDGE, s.wedge),
                        (Marks::TENUTO, s.tenuto),
                    ]
                    .into_iter()
                    .filter(|&(m, _)| marks.has(m))
                    .map(|(_, g)| g)
                    .min();
                    let g = articulation
                        .or(joined[last].then_some(s.slur))
                        .or(window.and_then(|e| exprs[e].gate))
                        .unwrap_or(gate);
                    let mut length = g.of(written).ok_or_else(|| overflow(n.span))?;
                    if breath {
                        let cut = written
                            .checked_sub(s.breath)
                            .ok_or_else(|| overflow(n.span))?;
                        if !cut.is_positive() {
                            return Err(Fault::score(
                                n.span,
                                "4.14",
                                "!breath!",
                                format!(
                                    "the breath after this note ([gate].breath, {}) leaves it no \
                                     length",
                                    s.breath
                                ),
                            ));
                        }
                        length = length.min(cut);
                    }
                    let mut bump = Fixed::ZERO;
                    if marks.has(Marks::ACCENT) {
                        bump = bump.checked_add(s.accent).ok_or_else(|| overflow(n.span))?;
                    }
                    if marks.has(Marks::SFZ) {
                        bump = bump.checked_add(s.sfz).ok_or_else(|| overflow(n.span))?;
                    }
                    for e in window
                        .into_iter()
                        .chain(vibrato.filter(|&v| Some(v) != window))
                        .chain(tone.filter(|&t| Some(t) != window && Some(t) != vibrato))
                    {
                        exprs[e].reached += 1;
                    }
                    sounds.push(Sound {
                        note: n,
                        on,
                        length,
                        bump,
                        marks,
                    });
                }
                if sounds.len() > 1 && ornaments::has(item, "arpeggio") {
                    let pitches: Vec<_> = sounds.iter().map(|x| (x.note.pitch, x.length)).collect();
                    let delays = ornaments::arpeggio(&pitches, s.ornament.spread)
                        .ok_or_else(|| overflow(item.span))?;
                    for (x, d) in sounds.iter_mut().zip(delays) {
                        x.on = x.on.checked_add(d).ok_or_else(|| overflow(item.span))?;
                        x.length = x.length.checked_sub(d).ok_or_else(|| overflow(item.span))?;
                    }
                }
                let extra = window.and_then(|e| exprs[e].gain).unwrap_or(Fixed::ZERO);
                let vibrato = vibrato.and_then(|e| exprs[e].vibrato);
                let vibrato = vibrato.unwrap_or(Fixed::ONE);
                let tone = tone.and_then(|e| built.tone(exprs[e].tone.as_deref()?));
                let slide = ornaments::has(item, "slide");
                for x in &sounds {
                    let n = x.note;
                    let kind = ornaments::ornament(item, n, trilled[k])?;
                    let steps = ornaments::steps(kind, &s.ornament, x.length)
                        .ok_or_else(|| overflow(n.span))?;
                    let end = steps.len() - 1;
                    for (i, (offset, len, degree)) in steps.into_iter().enumerate() {
                        let pitch = match degree {
                            Degree::Main => n.pitch,
                            Degree::Upper => n.upper,
                            Degree::Lower => n.lower,
                        };
                        if !(0..=127).contains(&pitch.0) {
                            return Err(Fault::score(
                                n.span,
                                "4.14",
                                "decoration",
                                format!(
                                    "this note's ornament reaches MIDI number {}, outside 0 to 127",
                                    pitch.0
                                ),
                            ));
                        }
                        let onset = x.on.checked_add(offset).ok_or_else(|| overflow(n.span))?;
                        let bump = if i == 0 { x.bump } else { Fixed::ZERO };
                        let note = sound(
                            &mut built, c, onset, len, pitch, n.span, &level, extra, bump,
                        )?;
                        // How it begins is its first step's, how it ends its last one's.
                        let begins = Marks::ACCENT.and(Marks::SFZ);
                        let mut marks = x.marks;
                        if i > 0 {
                            marks = marks.without(begins);
                        }
                        if i < end {
                            marks = Marks::of_bits(marks.bits() & begins.bits()).and(Marks::SLUR);
                        }
                        built.mark(&note, marks, (vibrato, tone));
                        if i == 0 && slide && s.ornament.slide_from != Fixed::ZERO {
                            built.ramps.push(NoteRamp {
                                note: note.id,
                                param: NoteParam::Pitch,
                                from: onset,
                                to: onset
                                    .checked_add(s.ornament.slide_over.min(len))
                                    .ok_or_else(|| overflow(n.span))?,
                                start: s.ornament.slide_from,
                                end: Fixed::ZERO,
                                eased: false,
                            });
                        }
                    }
                }
                let span = item.notes.first().map_or(item.span, |n| n.span);
                for g in &graces.sounds[k] {
                    for &p in &g.pitches {
                        let note = sound(
                            &mut built,
                            c,
                            g.onset,
                            g.length,
                            p,
                            span,
                            &level,
                            extra,
                            Fixed::ZERO,
                        )?;
                        built.mark(&note, Marks::SLUR, (vibrato, tone));
                    }
                }
            }
            start = end;
        }
    }
    Ok(built)
}

/// A written note, its onset, sounding length, and accent and sfz decided, before its
/// ornament.
struct Sound<'a> {
    note: &'a ChordNote,
    on: Time,
    length: Time,
    /// An accent's and an sfz's dB, on its first step.
    bump: Fixed,
    marks: Marks,
}

impl Built {
    /// The place of the tone `name` among [`Built::tones`]; `None` for [`OPEN`].
    fn tone(&mut self, name: &str) -> Option<u16> {
        if name == OPEN {
            return None;
        }
        let known = self.tones.iter().position(|tone| tone == name);
        let place = known.unwrap_or_else(|| {
            self.tones.push(name.into());
            self.tones.len() - 1
        });
        // A performance names a handful.
        u16::try_from(place).ok()
    }

    fn mark(&mut self, note: &Note, marks: Marks, (vibrato, tone): (Fixed, Option<u16>)) {
        let marked = Marked {
            vibrato,
            tone,
            ..Marked::new(note.id, note.onset, marks)
        };
        if marked.says() {
            self.marks.push(marked);
        }
    }
}

/// Adds a note of the event list on channel `c`: its gain the voice's level at its onset with
/// `extra` (an expression's) and `bump`, and a ramp when it is held across a hairpin.
#[allow(clippy::too_many_arguments)]
fn sound(
    built: &mut Built,
    c: usize,
    onset: Time,
    length: Time,
    pitch: Pitch,
    span: Span,
    level: &Level,
    extra: Fixed,
    bump: Fixed,
) -> Result<Note, Fault> {
    let base = level.at(onset);
    let gain = base
        .checked_add(extra)
        .and_then(|g| g.checked_add(bump))
        .ok_or_else(|| overflow(span))?;
    let id = u32::try_from(built.notes.len()).map_err(|_| overflow(span))?;
    if id >= built.limit {
        return Err(Fault::score(
            span,
            "4.1",
            "note",
            format!(
                "the piece performs more than {} notes, its graces and ornaments counted",
                built.limit
            ),
        ));
    }
    let note = Note {
        id,
        channel: u16::try_from(c).expect("checked: at most u16::MAX voices"),
        onset,
        length,
        pitch: Fixed::int(pitch.0).ok_or_else(|| overflow(span))?,
        gain,
        // Only the score says how it is played.
        mix: extra,
    };
    held_across(&note, base, level, &mut built.ramps);
    built.notes.push(note);
    built.spans.push(span);
    Ok(note)
}

/// Pairs each layer's hairpin marks; the hairpins of a voice may not overlap.
fn hairpins(items: &[Item]) -> Result<Vec<Hairpin>, Fault> {
    let mut out: Vec<Hairpin> = Vec::new();
    let mut open: Option<(u32, Time, bool, Span)> = None;
    for item in items {
        if let Some((layer, _, up, span)) = open
            && layer != item.layer
        {
            return Err(unclosed(span, up));
        }
        for name in names(&item.marks) {
            let (up, starts) = match name {
                "crescendo(" => (true, true),
                "diminuendo(" => (false, true),
                "crescendo)" => (true, false),
                "diminuendo)" => (false, false),
                _ => continue,
            };
            if starts {
                if let Some((_, _, _, s)) = open {
                    return Err(Fault::score(
                        item.span,
                        "4.14",
                        "decoration",
                        format!(
                            "a hairpin starts inside the one that starts at {}: end that one first",
                            crate::expand::place_marker(s)
                        ),
                    ));
                }
                open = Some((item.layer, item.at, up, item.span));
            } else {
                let Some((_, from, was_up, span)) = open.take() else {
                    return Err(Fault::score(
                        item.span,
                        "4.14",
                        "decoration",
                        format!("!{name}! ends a hairpin, and none is open in this voice"),
                    ));
                };
                if was_up != up {
                    return Err(Fault::score(
                        item.span,
                        "4.14",
                        "decoration",
                        format!("!{name}! ends a hairpin of the other kind"),
                    ));
                }
                let to = item
                    .at
                    .checked_add(item.length)
                    .ok_or_else(|| overflow(item.span))?;
                out.push(Hairpin { from, to, up, span });
            }
        }
    }
    if let Some((_, _, up, span)) = open {
        return Err(unclosed(span, up));
    }
    out.sort_by_key(|h| h.from);
    for pair in out.windows(2) {
        if pair[1].from < pair[0].to {
            return Err(Fault::score(
                pair[1].span,
                "4.14",
                "decoration",
                format!(
                    "this hairpin starts under the one at {}, in another layer of the voice: a \
                     voice has one dynamic",
                    crate::expand::place_marker(pair[0].span)
                ),
            ));
        }
    }
    Ok(out)
}

fn unclosed(span: Span, up: bool) -> Fault {
    let end = if up { "!crescendo)!" } else { "!diminuendo)!" };
    Fault::score(
        span,
        "4.14",
        "decoration",
        format!("this hairpin is never ended: write {end} after its last note, in its layer"),
    )
}

/// Where notes of `items` sound as written, in time order.
fn sounding(items: &[Item]) -> Vec<(Time, Time)> {
    let notes = |item: &Item| {
        let at = item.at;
        let lengths = item.notes.iter().map(|n| n.length);
        let end = lengths.max().and_then(|length| at.checked_add(length));
        end.map(|end| (at, end))
    };
    let mut all: Vec<(Time, Time)> = items.iter().filter_map(notes).collect();
    all.sort();
    all
}

/// Where the first note after the voice's next rest from `t` on that is longer than a quarter begins. A shorter one
/// ends no phrase: broken figures have it between them, and one crescendo over them all.
fn after_rest(sounding: &[(Time, Time)], t: Time) -> Option<Time> {
    let short = Time::new(1, 4).expect("a quarter");
    let mut to = t;
    for &(on, end) in sounding {
        if on.checked_sub(to).is_some_and(|rest| rest > short) {
            return Some(on);
        }
        to = to.max(end);
    }
    None
}

/// The voice's level: its marks, then its hairpins in order. A hairpin with no mark to reach goes its step,
/// but never past the loudest mark or the softest, and is its phrase's own: after the voice's next long rest its last
/// mark holds again, unless a hairpin the other way begins there. One that follows another the other way ends where that
/// one began.
fn level(
    s: &Settings,
    marks: &[(Time, u32, usize, Fixed)],
    hairpins: &[Hairpin],
    sounding: &[(Time, Time)],
) -> Result<Level, Fault> {
    let mut level = Level {
        start: s.start,
        pieces: Vec::new(),
    };
    for &(t, _, _, l) in marks {
        level.insert(Piece {
            from: t,
            to: t,
            start: l,
            end: l,
            ramp: false,
        });
    }
    let (softest, loudest) = s.range();
    // The hairpin before, if it had no mark to reach: its way, and the levels it began and ended at.
    let mut before: Option<(Time, bool, Fixed, Fixed)> = None;
    for (k, h) in hairpins.iter().enumerate() {
        let l0 = level.at(h.from);
        let arch = before.take().filter(|&(from, up, _, end)| {
            up != h.up && end == l0 && !marks.iter().any(|m| m.0 > from && m.0 <= h.from)
        });
        let (to, l1) = match h.target(marks, l0) {
            Some(t) => t,
            None => {
                let l1 = if let Some((_, _, start, _)) = arch {
                    Some(start)
                } else if h.up {
                    l0.checked_add(s.hairpin).map(|l| l.min(loudest.max(l0)))
                } else {
                    l0.checked_sub(s.hairpin).map(|l| l.max(softest.min(l0)))
                };
                // A swell goes on over the rest into the fall that begins there, and a fall into the swell.
                let next = hairpins.get(k + 1);
                let goes_on = |back: Time| {
                    next.is_some_and(|n| n.from < back || (n.from == back && n.up != h.up))
                };
                let back = after_rest(sounding, h.to)
                    .filter(|back| !goes_on(*back))
                    .filter(|back| !marks.iter().any(|m| m.0 > h.from && m.0 <= *back));
                if let Some(from) = back {
                    let last = marks.iter().rfind(|m| m.0 <= h.from);
                    let last = last.map_or(s.start, |m| m.3);
                    level.insert(Piece {
                        from,
                        to: from,
                        start: last,
                        end: last,
                        ramp: false,
                    });
                }
                let l1 = l1.ok_or_else(|| overflow(h.span))?;
                before = Some((h.from, h.up, l0, l1));
                (h.to, l1)
            }
        };
        level.insert(Piece {
            from: h.from,
            to,
            start: l0,
            end: l1,
            ramp: true,
        });
    }
    Ok(level)
}

/// Warns of the hairpins of a voice whose level goes where nobody means it to: one with a mark under it on
/// the other side of where it began, one that leaves the voice [`FAR`] or more from its last mark,
/// and one that starts past the mark it leads to. A hairpin with no mark to reach moves the level
/// a step, which holds to the next long rest, so a figure that the print repeats without one sinks further each time
/// unless its mark is said again.
fn astray(
    s: &Settings,
    voice: &str,
    marks: &[(Time, u32, usize, Fixed)],
    hairpins: &[Hairpin],
    level: &Level,
    out: &mut Vec<Fault>,
) {
    for h in hairpins {
        let kind = if h.up { "crescendo" } else { "diminuendo" };
        let from = level.at(h.from);
        let message = match h.target(marks, from) {
            Some((_, to)) if to != from && (to > from) != h.up => format!(
                "this {kind} of voice {voice} goes from {} dB to its mark's {} dB",
                from.decimal(1),
                to.decimal(1)
            ),
            Some(_) => continue,
            None => {
                let last = marks.iter().rfind(|m| m.0 <= h.from);
                let last = last.map_or(s.start, |m| m.3);
                // Where a mark follows at once, the level just before it is the hairpin's own.
                let step = if h.up {
                    s.hairpin.raw()
                } else {
                    -s.hairpin.raw()
                };
                let away = i64::from(from.raw()) + i64::from(step) - i64::from(last.raw());
                // The mark on the next note is on its way from the last mark, and passed already.
                let passed = marks
                    .iter()
                    .any(|m| m.0 == h.to && m.3 != last && (m.3 > last) == h.up && from != last);
                if away.abs() < i64::from(FAR.raw()) && !passed {
                    continue;
                }
                format!(
                    "this {kind} of voice {voice} starts at {} dB, and its last mark is {} dB: \
                     hairpins in a row add up, so say the mark again where one begins anew",
                    from.decimal(1),
                    last.decimal(1)
                )
            }
        };
        out.push(Fault::score(h.span, "4.14", "decoration", message));
    }
}

/// Where the expressions on channel `c` that are `wanted` begin, in time order.
fn starts(c: usize, exprs: &[Expr], wanted: impl Fn(&Expr) -> bool) -> Vec<(Time, usize)> {
    let mut starts: Vec<(Time, usize)> = exprs
        .iter()
        .enumerate()
        .filter(|(_, e)| e.voices.contains(&c) && wanted(e))
        .flat_map(|(k, e)| e.times.iter().map(move |&t| (t, k)))
        .collect();
    starts.sort();
    starts
}

/// Where the gain and the gate of each expression on channel `c` hold: from its start to the voice's next dynamic mark
/// or the next expression on the voice, whichever is first. `(from, to, expression)`.
fn expression_windows(
    c: usize,
    exprs: &[Expr],
    marks: &[(Time, u32, usize, Fixed)],
    length: Time,
) -> Vec<(Time, Time, usize)> {
    let starts = starts(c, exprs, |_| true);
    starts
        .iter()
        .enumerate()
        .map(|(i, &(from, e))| {
            let mark = marks.iter().map(|m| m.0).find(|&t| t > from);
            let next = starts.get(i + 1).map(|s| s.0);
            let to = [mark, next, Some(length)]
                .into_iter()
                .flatten()
                .min()
                .unwrap_or(length);
            (from, to, e)
        })
        .collect()
}

/// Whether a slur goes on past each item of a layer: the slurs that hold it, less those that
/// end on it, are more than none.
fn slurs(run: &[Item]) -> Vec<bool> {
    let mut depth: u32 = 0;
    run.iter()
        .map(|item| {
            for m in &item.marks {
                if matches!(m, Mark::SlurStart { .. }) {
                    depth += 1;
                }
            }
            for m in &item.marks {
                if matches!(m, Mark::SlurEnd { .. }) {
                    depth = depth.saturating_sub(1);
                }
            }
            depth > 0
        })
        .collect()
}

/// The stretches an item's fermatas hold: a note's own length (ties joined), or the item's for a
/// rest.
fn fermatas(item: &Item, out: &mut Vec<(Time, Time, Span)>) -> Result<(), Fault> {
    let is = |m: &str| matches!(m, "fermata" | "invertedfermata");
    let stretch = |len: Time| -> Result<(Time, Time, Span), Fault> {
        Ok((
            item.at,
            item.at
                .checked_add(len)
                .ok_or_else(|| overflow(item.span))?,
            item.span,
        ))
    };
    if names(&item.marks).any(is) {
        let len = item.notes.first().map_or(item.length, |n| n.length);
        out.push(stretch(len)?);
    }
    for n in &item.notes {
        if names(&n.marks).any(is) {
            out.push(stretch(n.length)?);
        }
    }
    Ok(())
}

/// A ramp for a note held across a hairpin (it starts at the hairpin's start or before, and
/// sounds into it): the voice's level, less the note's own, over the part of the hairpin the
/// note sounds through. A note that starts inside a hairpin has its onset's gain and no ramp.
fn held_across(note: &Note, base: Fixed, level: &Level, out: &mut Vec<NoteRamp>) {
    let end = note.end();
    for p in level
        .pieces
        .iter()
        .filter(|p| p.ramp && note.onset <= p.from)
    {
        let from = p.from;
        let to = p.to.min(end);
        if from >= to {
            continue;
        }
        let (a, b) = (p.value(from), p.value(to));
        let start = a.checked_sub(base).expect("two gains apart fit");
        let finish = b.checked_sub(base).expect("two gains apart fit");
        if start == finish {
            continue;
        }
        out.push(NoteRamp {
            note: note.id,
            param: NoteParam::Gain,
            from,
            to,
            start,
            end: finish,
            eased: false,
        });
    }
}

/// Sorts the notes by (onset, channel, pitch, the place written, length) and gives each its
/// index as its id; the ramps, the words, and the marks follow their notes and are sorted by
/// (note, from).
/// The spans come back in the notes' new order.
#[allow(clippy::type_complexity)]
pub(crate) fn order(
    built: Built,
) -> (
    Vec<Note>,
    Vec<NoteRamp>,
    Vec<(Word, Span)>,
    Vec<Marked>,
    Vec<Span>,
) {
    let mut placed: Vec<(Note, Span)> = built.notes.into_iter().zip(built.spans).collect();
    placed.sort_by_key(|(n, span)| (n.onset, n.channel, n.pitch, span.start, n.length));
    let (mut notes, spans): (Vec<Note>, Vec<Span>) = placed.into_iter().unzip();
    let mut new_id = vec![0; notes.len()];
    for (k, n) in notes.iter_mut().enumerate() {
        let k = u32::try_from(k).expect("ids fit: checked when made");
        new_id[n.id as usize] = k;
        n.id = k;
    }
    let mut ramps = built.ramps;
    for r in &mut ramps {
        r.note = new_id[r.note as usize];
    }
    ramps.sort_by_key(|r| (r.note, r.from, r.param));
    let mut words = built.words;
    for (w, _) in &mut words {
        w.note = new_id[w.note as usize];
    }
    words.sort_by_key(|(w, _)| (w.note, w.at));
    let mut marks = built.marks;
    for m in &mut marks {
        m.note = new_id[m.note as usize];
    }
    marks.sort_by_key(|m| (m.note, m.at));
    (notes, ramps, words, marks, spans)
}
