//! The mark tables, merged (design §6.2): each field from the piece's file when it restates
//! it, else from `defaults.toml`, which must give every one. Every number is checked against
//! its range; nothing is clamped.

use super::file::{Defaults, DynamicsTable, Exact, GateTable, Performance, Spanned, TimeTable};
use super::{Fault, From};
use crate::fixed::Fixed;
use crate::time::{Ratio, Time};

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
/// A gate: a share above 0, at most 1, exact (it reaches time).
pub(crate) fn check_gate(v: &Spanned<Exact>, from: From, what: &str) -> Result<Ratio, Fault> {
    let x = v.get_ref().0;
    if x.is_positive() && x <= Time::WHOLE {
        Ok(x)
    } else {
        Err(Fault::at(
            from,
            v.span(),
            format!("{what} is {x}, outside above 0 to 1"),
        ))
    }
}
/// `[gate].breath`: whole notes, 0 to 1.
const BREATH: (Ratio, Ratio) = (Time::ZERO, Time::WHOLE);
/// `[time].fermata`: 1 to 8 times.
const FERMATA: (Ratio, Ratio) = (Time::WHOLE, Time::whole(8));
/// `[loop].rest`: 0 to 60 seconds.
pub(crate) const REST: (Ratio, Ratio) = (Time::ZERO, Time::whole(60));
/// `[[voice]].voices`: the code's ceiling (design §9.4).
pub(crate) const VOICES: (u32, u32) = (1, 128);
/// `[[voice]].gm`: a General MIDI program.
pub(crate) const GM: (u32, u32) = (0, 127);

impl Range {
    pub(crate) fn check(&self, v: &Spanned<Fixed>, from: From, what: &str) -> Result<Fixed, Fault> {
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
    (min, max): (Ratio, Ratio),
    from: From,
    what: &str,
) -> Result<Ratio, Fault> {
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
    from: From,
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
    pub gate: Ratio,
    pub slur: Ratio,
    pub tenuto: Ratio,
    pub staccato: Ratio,
    pub wedge: Ratio,
    pub breath: Time,
    pub fermata: Ratio,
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
) -> Result<(&'a Spanned<U>, From), Fault> {
    if let Some(v) = piece.and_then(|t| field(t.get_ref())) {
        return Ok((v, From::Performance));
    }
    if let Some(v) = defaults.and_then(|t| field(t.get_ref())) {
        return Ok((v, From::Defaults));
    }
    Err(Fault::at(
        From::Defaults,
        defaults.map_or(0..0, |t| t.span()),
        format!("defaults.toml gives no [{table}].{name}: it must give every field"),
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
        })
    }

    /// The level of a dynamic mark, by name; `None` for a name that is not one.
    pub(crate) fn level(&self, name: &str) -> Option<Fixed> {
        DYNAMICS
            .iter()
            .position(|d| *d == name)
            .map(|k| self.levels[k])
    }
}
