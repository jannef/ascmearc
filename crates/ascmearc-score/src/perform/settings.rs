//! The mark tables, merged: each field from the piece's performance when it
//! restates it, else from the defaults, which must give every one. Every number is checked against
//! its range; nothing is clamped.

use super::file::{
    Defaults, DynamicsTable, Exact, GateTable, GraceTable, OrnamentTable, Performance, Spanned,
    StepTable, TimeTable,
};
use super::{Fault, Origin};
use crate::fixed::Fixed;
use crate::time::{Share, Time};
use alloc::string::String;

/// What a range is of, for its message.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Range {
    /// Raw fixed point, both ends inside.
    pub min: i32,
    pub max: i32,
    /// The lower end is outside: a hairpin must move.
    pub above_min: bool,
    pub unit: &'static str,
}

const fn db(min: i32, max: i32) -> Range {
    Range {
        min: min << 16,
        max: max << 16,
        above_min: false,
        unit: "dB",
    }
}

/// A dynamic's gain, a voice's, a lane's, an expression's (dB).
pub(crate) const GAIN: Range = db(-60, 12);
/// The piece's trim (dB).
pub(crate) const PIECE_GAIN: Range = db(-24, 12);
/// An accent's and an sfz's bump (dB).
pub(crate) const BUMP: Range = db(0, 24);
/// How far a hairpin with no mark at its far end moves (dB), above 0.
pub(crate) const HAIRPIN: Range = Range {
    above_min: true,
    ..db(0, 24)
};
/// A pan, and a pan with its lanes added.
pub(crate) const PAN: Range = Range {
    min: -(1 << 16),
    max: 1 << 16,
    above_min: false,
    unit: "",
};
/// What is left of a vibrato.
pub(crate) const VIBRATO: Range = Range { min: 0, ..PAN };
/// A slide's start (semitones from its note).
const SLIDE: Range = Range {
    min: -24 << 16,
    max: 24 << 16,
    above_min: false,
    unit: "semitones",
};
/// An ornament's step, an arpeggio's spread, a slide's length, in whole notes. The
/// floor bounds how many notes an ornament makes of one (bounded).
fn ornament_step() -> (Time, Time) {
    (Time::new(1, 256).expect("a fraction"), Time::WHOLE)
}
/// A trill's step: up to longer than any tied note, so that a drum's roll, written as a trill,
/// can be its one main note, held.
fn trill_step() -> (Time, Time) {
    (ornament_step().0, Time::whole(64))
}
/// A gate: a share above 0, at most 1, exact (it reaches time).
pub(crate) fn check_gate(v: &Spanned<Exact>, from: Origin, what: &str) -> Result<Share, Fault> {
    let x = v.get_ref().0;
    Share::new(x).ok_or_else(|| {
        Fault::at(
            from,
            v.span(),
            format!("{what} is {x}, outside above 0 to 1"),
        )
    })
}
/// `[gate].breath`, in whole notes.
const BREATH: (Time, Time) = (Time::ZERO, Time::WHOLE);
/// `[time].fermata`, in times its length.
const FERMATA: (Time, Time) = (Time::WHOLE, Time::whole(8));
/// `[loop].rest`, in seconds.
pub(crate) const REST: (Time, Time) = (Time::ZERO, Time::whole(60));
/// `[[voice]].players`: a section, up to the synthesiser's `section::MOST`.
pub(crate) const PLAYERS: (u32, u32) = (1, 32);
/// `[[voice]].gm`: a General MIDI program.
pub(crate) const GM: (u32, u32) = (0, 127);

impl Range {
    pub(crate) fn check(
        &self,
        v: &Spanned<Fixed>,
        from: Origin,
        what: &str,
    ) -> Result<Fixed, Fault> {
        let x = *v.get_ref();
        let low = if self.above_min {
            x.0 > self.min
        } else {
            x.0 >= self.min
        };
        if low && x.0 <= self.max {
            return Ok(x);
        }
        let unit = if self.unit.is_empty() {
            String::new()
        } else {
            format!(" {}", self.unit)
        };
        Err(Fault::at(
            from,
            v.span(),
            format!(
                "{what} is {}, outside {}{} to {}{unit}",
                x,
                if self.above_min { "above " } else { "" },
                Fixed(self.min),
                Fixed(self.max)
            ),
        ))
    }
}

pub(crate) fn check_exact(
    v: &Spanned<Exact>,
    (min, max): (Time, Time),
    from: Origin,
    what: &str,
) -> Result<Time, Fault> {
    let x = v.get_ref().0;
    if x >= min && x <= max {
        Ok(x)
    } else {
        Err(Fault::at(
            from,
            v.span(),
            format!("{what} is {x}, outside {min} to {max}"),
        ))
    }
}

pub(crate) fn check_count(
    v: &Spanned<u32>,
    (min, max): (u32, u32),
    from: Origin,
    what: &str,
) -> Result<u32, Fault> {
    let x = *v.get_ref();
    if (min..=max).contains(&x) {
        Ok(x)
    } else {
        Err(Fault::at(
            from,
            v.span(),
            format!("{what} is {x}, outside {min} to {max}"),
        ))
    }
}

/// The dynamics' names, softest first: the order of [`Settings::levels`].
pub(crate) const DYNAMICS: [&str; 10] = [
    "pppp", "ppp", "pp", "p", "mp", "mf", "f", "ff", "fff", "ffff",
];

/// The mark tables, every field given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Settings {
    /// dB of each of [`DYNAMICS`].
    pub levels: [Fixed; 10],
    /// The dynamic before any mark.
    pub start: Fixed,
    pub sfz: Fixed,
    pub accent: Fixed,
    pub hairpin: Fixed,
    pub gate: Share,
    pub slur: Share,
    pub tenuto: Share,
    pub staccato: Share,
    pub wedge: Share,
    pub breath: Time,
    pub fermata: Time,
    pub grace: Grace,
    pub ornament: Ornaments,
}

/// `[grace]`, merged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Grace {
    /// Whole notes a written grace note of one unit lasts: `{g}`, and `{/g}`.
    pub length: Time,
    pub acciaccatura: Time,
    /// `takes = "on"`.
    pub on: bool,
    pub most: Time,
}

/// `[ornament]`, merged: each step, spread, and slide in whole notes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ornaments {
    pub trill: Time,
    /// `from = "upper"`.
    pub trill_upper: bool,
    pub mordent: Time,
    pub pralltriller: Time,
    pub turn: Time,
    pub invertedturn: Time,
    pub roll: Time,
    pub spread: Time,
    pub slide_from: Fixed,
    pub slide_over: Time,
}

/// A field of `[dynamics]`.
type DynamicField = fn(&DynamicsTable) -> Option<&Spanned<Fixed>>;

/// A field of a table in the piece's file, or else in the defaults'.
fn pick<'a, T, U>(
    piece: Option<&'a Spanned<T>>,
    defaults: Option<&'a Spanned<T>>,
    field: impl Fn(&'a T) -> Option<&'a Spanned<U>>,
    table: &str,
    name: &str,
) -> Result<(&'a Spanned<U>, Origin), Fault> {
    if let Some(v) = piece.and_then(|t| field(t.get_ref())) {
        return Ok((v, Origin::Performance));
    }
    if let Some(v) = defaults.and_then(|t| field(t.get_ref())) {
        return Ok((v, Origin::Defaults));
    }
    Err(Fault::at(
        Origin::Defaults,
        defaults.map_or(0..0, |t| t.span()),
        format!("the defaults give no [{table}].{name}: they must give every field"),
    ))
}

impl Settings {
    pub(crate) fn merge(perf: &Performance, defaults: &Defaults) -> Result<Settings, Fault> {
        let (pd, dd) = (perf.dynamics.as_ref(), defaults.dynamics.as_ref());
        let dynamic = |f: DynamicField, name: &str, range: Range| {
            let (v, from) = pick(pd, dd, f, "dynamics", name)?;
            range.check(v, from, &format!("[dynamics].{name}"))
        };
        let fields: [DynamicField; 10] = [
            |t| t.pppp.as_ref(),
            |t| t.ppp.as_ref(),
            |t| t.pp.as_ref(),
            |t| t.p.as_ref(),
            |t| t.mp.as_ref(),
            |t| t.mf.as_ref(),
            |t| t.f.as_ref(),
            |t| t.ff.as_ref(),
            |t| t.fff.as_ref(),
            |t| t.ffff.as_ref(),
        ];
        let mut levels = [Fixed::ZERO; 10];
        for (k, f) in fields.into_iter().enumerate() {
            levels[k] = dynamic(f, DYNAMICS[k], GAIN)?;
        }
        let (start, from) = pick(pd, dd, |t| t.start.as_ref(), "dynamics", "start")?;
        let start = match DYNAMICS.iter().position(|d| d == start.get_ref()) {
            Some(k) => levels[k],
            None => {
                return Err(Fault::at(
                    from,
                    start.span(),
                    format!(
                        "[dynamics].start is \"{}\": it must name a dynamic, \"pppp\" to \"ffff\"",
                        start.get_ref()
                    ),
                ));
            }
        };
        let sfz = dynamic(|t| t.sfz.as_ref(), "sfz", BUMP)?;
        let accent = dynamic(|t| t.accent.as_ref(), "accent", BUMP)?;
        let hairpin = dynamic(|t| t.hairpin.as_ref(), "hairpin", HAIRPIN)?;

        let (pg, dg) = (perf.gate.as_ref(), defaults.gate.as_ref());
        let gate = |f: fn(&GateTable) -> Option<&Spanned<Exact>>, name: &str| {
            let (v, from) = pick(pg, dg, f, "gate", name)?;
            check_gate(v, from, &format!("[gate].{name}"))
        };
        let (breath, from) = pick(pg, dg, |t| t.breath.as_ref(), "gate", "breath")?;
        let breath = check_exact(breath, BREATH, from, "[gate].breath")?;

        let (pt, dt) = (perf.time.as_ref(), defaults.time.as_ref());
        let (fermata, from) = pick(
            pt,
            dt,
            |t: &TimeTable| t.fermata.as_ref(),
            "time",
            "fermata",
        )?;
        let fermata = check_exact(fermata, FERMATA, from, "[time].fermata")?;
        let grace = grace(perf, defaults)?;
        let ornament = ornaments(perf, defaults)?;
        Ok(Settings {
            levels,
            start,
            sfz,
            accent,
            hairpin,
            gate: gate(|t| t.default.as_ref(), "default")?,
            slur: gate(|t| t.slur.as_ref(), "slur")?,
            tenuto: gate(|t| t.tenuto.as_ref(), "tenuto")?,
            staccato: gate(|t| t.staccato.as_ref(), "staccato")?,
            wedge: gate(|t| t.wedge.as_ref(), "wedge")?,
            breath,
            fermata,
            grace,
            ornament,
        })
    }

    /// The level of a dynamic mark, by name; `None` for a name that is not one.
    pub(crate) fn level(&self, name: &str) -> Option<Fixed> {
        DYNAMICS
            .iter()
            .position(|d| *d == name)
            .map(|k| self.levels[k])
    }

    /// The softest mark's level, and the loudest's.
    pub(crate) fn range(&self) -> (Fixed, Fixed) {
        let levels = self.levels.iter().copied();
        levels.fold((self.start, self.start), |(low, high), l| {
            (low.min(l), high.max(l))
        })
    }
}

/// One of two words, named in the message: `false` for the first.
fn word(v: &Spanned<String>, from: Origin, what: &str, words: [&str; 2]) -> Result<bool, Fault> {
    match v.get_ref().as_str() {
        w if w == words[0] => Ok(false),
        w if w == words[1] => Ok(true),
        w => Err(Fault::at(
            from,
            v.span(),
            format!(
                "{what} is \"{w}\": it must be \"{}\" or \"{}\"",
                words[0], words[1]
            ),
        )),
    }
}

fn grace(perf: &Performance, defaults: &Defaults) -> Result<Grace, Fault> {
    let (p, d) = (perf.grace.as_ref(), defaults.grace.as_ref());
    let exact = |f: fn(&GraceTable) -> Option<&Spanned<Exact>>, name: &str| {
        let (v, from) = pick(p, d, f, "grace", name)?;
        // A grace's length is whole notes in the same range, above 0 to 1.
        check_gate(v, from, &format!("[grace].{name}")).map(Share::get)
    };
    let (takes, from) = pick(p, d, |t| t.takes.as_ref(), "grace", "takes")?;
    // Below a whole share: graces never leave a note with no length.
    let (most, from_most) = pick(p, d, |t| t.most.as_ref(), "grace", "most")?;
    let x = most.get_ref().0;
    if !x.is_positive() || x >= Time::WHOLE {
        return Err(Fault::at(
            from_most,
            most.span(),
            format!("[grace].most is {x}, outside above 0 to below 1: a note keeps some length"),
        ));
    }
    Ok(Grace {
        length: exact(|t| t.length.as_ref(), "length")?,
        acciaccatura: exact(|t| t.acciaccatura.as_ref(), "acciaccatura")?,
        on: word(takes, from, "[grace].takes", ["before", "on"])?,
        most: x,
    })
}

/// An ornament's table in the piece's file and in the defaults'.
type Sub<'a, T> = (Option<&'a Spanned<T>>, Option<&'a Spanned<T>>);

fn sub<'a, T>(
    p: Option<&'a OrnamentTable>,
    d: Option<&'a OrnamentTable>,
    f: fn(&OrnamentTable) -> Option<&Spanned<T>>,
) -> Sub<'a, T> {
    (p.and_then(f), d.and_then(f))
}

/// `[ornament]`, each field of each ornament from the piece's file or else the defaults'.
fn ornaments(perf: &Performance, defaults: &Defaults) -> Result<Ornaments, Fault> {
    let (p, d) = (
        perf.ornament.as_ref().map(Spanned::get_ref),
        defaults.ornament.as_ref().map(Spanned::get_ref),
    );
    let length = |v: &Spanned<Exact>, from: Origin, name: &str| {
        check_exact(v, ornament_step(), from, &format!("[ornament].{name}"))
    };
    let step = |f: fn(&OrnamentTable) -> Option<&Spanned<StepTable>>, name: &str| {
        let (ps, ds) = sub(p, d, f);
        let name = format!("{name}.step");
        let (v, from) = pick(ps, ds, |t| t.step.as_ref(), "ornament", &name)?;
        length(v, from, &name)
    };
    let (ps, ds) = sub(p, d, |t| t.trill.as_ref());
    let (v, from) = pick(ps, ds, |t| t.step.as_ref(), "ornament", "trill.step")?;
    let trill = check_exact(v, trill_step(), from, "[ornament].trill.step")?;
    let (v, from) = pick(ps, ds, |t| t.from.as_ref(), "ornament", "trill.from")?;
    let trill_upper = word(v, from, "[ornament].trill.from", ["main", "upper"])?;
    let (ps, ds) = sub(p, d, |t| t.arpeggio.as_ref());
    let (v, from) = pick(ps, ds, |t| t.spread.as_ref(), "ornament", "arpeggio.spread")?;
    let spread = length(v, from, "arpeggio.spread")?;
    let (ps, ds) = sub(p, d, |t| t.slide.as_ref());
    let (v, from) = pick(ps, ds, |t| t.from.as_ref(), "ornament", "slide.from")?;
    let slide_from = SLIDE.check(v, from, "[ornament].slide.from")?;
    let (v, from) = pick(ps, ds, |t| t.over.as_ref(), "ornament", "slide.over")?;
    let slide_over = length(v, from, "slide.over")?;
    Ok(Ornaments {
        trill,
        trill_upper,
        mordent: step(|t| t.mordent.as_ref(), "mordent")?,
        pralltriller: step(|t| t.pralltriller.as_ref(), "pralltriller")?,
        turn: step(|t| t.turn.as_ref(), "turn")?,
        invertedturn: step(|t| t.invertedturn.as_ref(), "invertedturn")?,
        roll: step(|t| t.roll.as_ref(), "roll")?,
        spread,
        slide_from,
        slide_over,
    })
}
