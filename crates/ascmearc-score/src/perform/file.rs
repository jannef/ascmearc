//! The performance file's types (design §6.1) and the defaults' (§6.2): what the toml says,
//! before anything is checked against the score. Every value keeps its place in its file, so
//! that an error names the line; a value built in code has the place `0..0`.
//!
//! A piece's file and the defaults share the mark tables (`[dynamics]`, `[gate]`, `[time]`,
//! `[grace]`, `[ornament]`): the defaults give every field, and a piece may restate any of them,
//! an ornament's fields one by one. Unknown fields are errors. Numbers that reach time (tempos,
//! the rest, the fermata, the breath, every gate, and every length of `[grace]` and
//! `[ornament]`) are [`Exact`]: an integer or a fraction in a string, never a decimal. Every
//! other number is a [`Fixed`].

use std::fmt;

pub use serde_spanned::Spanned;

use crate::fixed::Fixed;
use crate::time::{Ratio, Time};

/// A piece's performance (design §6.1): read from its file (`toml`, behind the `serde` feature),
/// or built in code ([`Performance::voice`]). It needs a `[[voice]]` for each voice of the score.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Performance {
    pub piece: Option<Spanned<PieceTable>>,
    pub tempo: Option<Spanned<TempoTable>>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub voice: Vec<Spanned<VoiceEntry>>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub lane: Vec<Spanned<LaneEntry>>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub expression: Vec<Spanned<ExpressionEntry>>,
    #[cfg_attr(feature = "serde", serde(rename = "loop"))]
    pub looped: Option<Spanned<LoopTable>>,
    pub dynamics: Option<Spanned<DynamicsTable>>,
    pub gate: Option<Spanned<GateTable>>,
    pub time: Option<Spanned<TimeTable>>,
    pub grace: Option<Spanned<GraceTable>>,
    pub ornament: Option<Spanned<OrnamentTable>>,
}

/// The performance every piece starts from (design §6.2): each mark table's every field, which a
/// piece's performance may restate. [`Defaults::standard`] is the crate's own; a program may
/// read its own file instead (the game's is `defaults.toml`).
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Defaults {
    pub dynamics: Option<Spanned<DynamicsTable>>,
    pub gate: Option<Spanned<GateTable>>,
    pub time: Option<Spanned<TimeTable>>,
    pub grace: Option<Spanned<GraceTable>>,
    pub ornament: Option<Spanned<OrnamentTable>>,
}

#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct PieceTable {
    /// The `X:` number in the `.abc`; may be left out when there is one tune.
    pub tune: Option<Spanned<u32>>,
    /// dB, a trim after the loudness reference.
    pub gain: Option<Spanned<Fixed>>,
    /// Whether the piece plays with the hall in the rear speakers, the mix's `[music.hall]`
    /// (#2452). Read by the loader, not by the performance.
    pub hall: Option<Spanned<bool>>,
}

/// `[tempo]`: replaces every `Q:` of the score when it has a `beat` and a `bpm`. Its ramps
/// apply over whichever base there is.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct TempoTable {
    pub beat: Option<Spanned<Exact>>,
    pub bpm: Option<Spanned<Exact>>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub ramp: Vec<Spanned<RampEntry>>,
}

/// `[[tempo.ramp]]`: a ritardando or an accelerando, compiled into steps (design §7.3).
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct RampEntry {
    pub from: Spanned<String>,
    pub to: Spanned<String>,
    /// The tempo it ends on, and holds after, in beats of `[tempo].beat` (or of the score's
    /// `Q:` in force at `from`) a minute.
    pub bpm: Spanned<Exact>,
    /// Whole notes; must divide the span.
    pub step: Spanned<Exact>,
}

/// `[[voice]]`: one for each voice of the score.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct VoiceEntry {
    pub id: Spanned<String>,
    pub patch: Spanned<String>,
    pub pan: Option<Spanned<Fixed>>,
    pub gain: Option<Spanned<Fixed>>,
    /// This voice's gate, over `[gate].default`.
    pub gate: Option<Spanned<Exact>>,
    pub voices: Option<Spanned<u32>>,
    /// The section's players: each written note played by this many voices (#2451).
    pub players: Option<Spanned<u32>>,
    pub gm: Option<Spanned<u32>>,
}

/// `[[lane]]`: automation of channels' gain or pan, keyed by position.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct LaneEntry {
    pub voices: Spanned<VoiceList>,
    /// `"gain"` (dB) or `"pan"`.
    pub param: Spanned<String>,
    pub points: Vec<Spanned<Point>>,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Point {
    pub at: Spanned<String>,
    pub value: Spanned<Fixed>,
}

/// `[[expression]]`: a printed word ABC has no decoration for (design §3.4).
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct ExpressionEntry {
    /// As printed: for the reader and the dump.
    pub word: Spanned<String>,
    pub at: Spanned<String>,
    pub voices: Spanned<VoiceList>,
    /// dB on these voices' notes from `at`, until each voice's next dynamic.
    pub gain: Option<Spanned<Fixed>>,
    /// Their gate over the same notes.
    pub gate: Option<Spanned<Exact>>,
}

/// `[loop]` (design §7.4).
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct LoopTable {
    /// A bar line.
    pub from: Spanned<String>,
    /// Seconds of silence before the turn.
    pub rest: Spanned<Exact>,
}

/// `"all"`, or a list of voice ids.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(untagged))]
pub enum VoiceList {
    /// Must say `"all"`.
    All(String),
    Some(Vec<String>),
}

/// `[dynamics]`: what a dynamic mark means, in dB.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct DynamicsTable {
    pub pppp: Option<Spanned<Fixed>>,
    pub ppp: Option<Spanned<Fixed>>,
    pub pp: Option<Spanned<Fixed>>,
    pub p: Option<Spanned<Fixed>>,
    pub mp: Option<Spanned<Fixed>>,
    pub mf: Option<Spanned<Fixed>>,
    pub f: Option<Spanned<Fixed>>,
    pub ff: Option<Spanned<Fixed>>,
    pub fff: Option<Spanned<Fixed>>,
    pub ffff: Option<Spanned<Fixed>>,
    /// The dynamic before any mark, by its name.
    pub start: Option<Spanned<String>>,
    /// dB on its note, then back.
    pub sfz: Option<Spanned<Fixed>>,
    /// dB on its note.
    pub accent: Option<Spanned<Fixed>>,
    /// dB a hairpin with no mark at its far end moves.
    pub hairpin: Option<Spanned<Fixed>>,
}

/// `[gate]`: the share of a note's written length that sounds. A gate reaches time (every
/// sounding end is its note's length times it), so it is [`Exact`].
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct GateTable {
    pub default: Option<Spanned<Exact>>,
    pub slur: Option<Spanned<Exact>>,
    pub tenuto: Option<Spanned<Exact>>,
    pub staccato: Option<Spanned<Exact>>,
    pub wedge: Option<Spanned<Exact>>,
    /// Whole notes cut from the end of the note before a breath mark.
    pub breath: Option<Spanned<Exact>>,
}

/// `[time]`.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct TimeTable {
    /// How many times its length a note or rest under a fermata lasts.
    pub fermata: Option<Spanned<Exact>>,
}

/// `[grace]`: how grace notes take their time (design §6.2).
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct GraceTable {
    /// Whole notes each grace note of `{...}` lasts, a written `{g}` once; `{g2}` twice that.
    pub length: Option<Spanned<Exact>>,
    /// The same, for an acciaccatura, `{/...}`.
    pub acciaccatura: Option<Spanned<Exact>>,
    /// `"before"`: the time comes off the note before; `"on"`: off the graced note.
    pub takes: Option<Spanned<String>>,
    /// The largest share of a note that graces may take from it.
    pub most: Option<Spanned<Exact>>,
}

/// `[ornament]`: what each ornament plays (design §6.2).
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct OrnamentTable {
    pub trill: Option<Spanned<TrillTable>>,
    /// `!mordent!`, `!lowermordent!`, `M`: main, lower, main.
    pub mordent: Option<Spanned<StepTable>>,
    /// `!pralltriller!`, `!uppermordent!`, `P`: main, upper, main.
    pub pralltriller: Option<Spanned<StepTable>>,
    /// `!turn!`, `!invertedturnx!`: upper, main, lower, main.
    pub turn: Option<Spanned<StepTable>>,
    /// `!invertedturn!`, `!turnx!` (a stroke inverts a turn): lower, main, upper, main.
    pub invertedturn: Option<Spanned<StepTable>>,
    /// `!roll!`, `~`: main, upper, main, lower, main.
    pub roll: Option<Spanned<StepTable>>,
    pub arpeggio: Option<Spanned<ArpeggioTable>>,
    pub slide: Option<Spanned<SlideTable>>,
}

/// A trill: its step, and the note it starts on.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct TrillTable {
    /// Whole notes each note of the trill lasts.
    pub step: Option<Spanned<Exact>>,
    /// `"main"` or `"upper"`.
    pub from: Option<Spanned<String>>,
}

/// An ornament of fixed length: whole notes each of its notes lasts.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct StepTable {
    pub step: Option<Spanned<Exact>>,
}

/// `!arpeggio!`: how far apart a chord's notes enter, low to high, in whole notes.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct ArpeggioTable {
    pub spread: Option<Spanned<Exact>>,
}

/// `!slide!`: a pitch ramp into the note.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct SlideTable {
    /// Semitones from the note's pitch where the ramp starts.
    pub from: Option<Spanned<Fixed>>,
    /// Whole notes the ramp lasts.
    pub over: Option<Spanned<Exact>>,
}

/// A number that reaches time: an integer, or a fraction in a string (`"121/2"`); never a
/// decimal (design §6.1: "write 121/2, not 60.5").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exact(pub Ratio);

impl Exact {
    /// `"7/2"`, `"3"`, `"-1/2"`; `None` for anything else.
    pub fn parse(text: &str) -> Option<Exact> {
        let (num, den) = match text.split_once('/') {
            Some((n, d)) => (n, d),
            None => (text, "1"),
        };
        let digits = |s: &str| {
            let s = s.strip_prefix('-').unwrap_or(s);
            !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
        };
        if !digits(num) || !digits(den) || den.starts_with('-') {
            return None;
        }
        Time::new(num.parse().ok()?, den.parse().ok()?).map(Exact)
    }
}

impl fmt::Display for Exact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Exact {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Exact, D::Error> {
        struct Visitor;
        impl serde::de::Visitor<'_> for Visitor {
            type Value = Exact;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(
                    "an integer or a fraction in a string, such as \"121/2\": a number that \
                     reaches time is never a decimal",
                )
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Exact, E> {
                Ok(Exact(Time::whole(v)))
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Exact, E> {
                i64::try_from(v)
                    .map(|v| Exact(Time::whole(v)))
                    .map_err(|_| E::custom(format!("{v} is too large")))
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Exact, E> {
                Exact::parse(v).ok_or_else(|| {
                    E::custom(format!(
                        "\"{v}\" is not an integer or a fraction such as \"121/2\""
                    ))
                })
            }
        }
        d.deserialize_any(Visitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_numbers_are_integers_and_fractions() {
        assert_eq!(Exact::parse("7/2"), Time::new(7, 2).map(Exact));
        assert_eq!(Exact::parse("4"), Some(Exact(Time::whole(4))));
        assert_eq!(Exact::parse("-1/2"), Time::new(-1, 2).map(Exact));
        assert_eq!(Exact::parse("6/4"), Time::new(3, 2).map(Exact));
        for bad in ["", "1/", "/2", "1/0", "0.5", "1/-2", "a", "1 /2", "+1"] {
            assert_eq!(Exact::parse(bad), None, "{bad}");
        }
    }
}
