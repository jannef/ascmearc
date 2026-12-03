//! The crate's own defaults and a performance built in code (design §6.2): what lets a program
//! turn ABC into a [`crate::score::Score`] with no file of its own.
//!
//! [`Defaults::standard`] gives every field of the mark tables. Its dynamics are ABC 2.1
//! §4.14's: the standard's velocities (30, 30, 45, 60, 75, 90, 105, 120, 127, 127, `pppp` to
//! `ffff`) read as `40 log10(v / 127)` dB, rounded to a tenth, from `mf`. The standard says
//! nothing of the rest; those fields are a plain performance: notes sound 23/25 of their
//! written length, articulations shorten them by the usual shares, and every ornament plays at
//! a thirty-second (a turn and a roll at a sixteenth).
//!
//! A value made here has no place in a text, so its span is `0..0`: an error in it is placed
//! at line 1, column 1 of the text given in its place in [`super::Texts`] (empty, with
//! [`super::Texts::code`]).

use super::file::{
    ArpeggioTable, Defaults, DynamicsTable, Exact, GateTable, GraceTable, OrnamentTable,
    Performance, SlideTable, Spanned, StepTable, TimeTable, TrillTable, VoiceEntry,
};
use crate::fixed::Fixed;
use crate::time::Time;

/// A value made in code, with no place in a text.
fn here<T>(value: T) -> Spanned<T> {
    Spanned::new(0..0, value)
}

/// `n / d`, exact.
fn exact(n: i64, d: i64) -> Option<Spanned<Exact>> {
    Some(here(Exact(Time::new(n, d).expect("a fraction"))))
}

/// `tenths / 10`, in 16.16: dB and semitones.
fn tenths(tenths: i64) -> Option<Spanned<Fixed>> {
    let x = Time::new(tenths, 10).expect("a fraction");
    Some(here(Fixed::nearest(x).expect("fits")))
}

fn step(n: i64, d: i64) -> Option<Spanned<StepTable>> {
    Some(here(StepTable { step: exact(n, d) }))
}

impl Defaults {
    /// Every field of the mark tables: ABC 2.1 §4.14's dynamics and a plain performance (the
    /// module's documentation lists them). A performance may restate any field over it, as it
    /// may over a defaults file.
    pub fn standard() -> Defaults {
        Defaults {
            dynamics: Some(here(DynamicsTable {
                pppp: tenths(-250),
                ppp: tenths(-250),
                pp: tenths(-180),
                p: tenths(-130),
                mp: tenths(-90),
                mf: tenths(-60),
                f: tenths(-33),
                ff: tenths(-10),
                fff: tenths(0),
                ffff: tenths(0),
                start: Some(here("mf".to_owned())),
                sfz: tenths(60),
                accent: tenths(30),
                hairpin: tenths(60),
            })),
            gate: Some(here(GateTable {
                default: exact(23, 25),
                slur: exact(1, 1),
                tenuto: exact(1, 1),
                staccato: exact(1, 2),
                wedge: exact(1, 4),
                breath: exact(1, 16),
            })),
            time: Some(here(TimeTable {
                fermata: exact(2, 1),
            })),
            grace: Some(here(GraceTable {
                length: exact(1, 32),
                acciaccatura: exact(1, 64),
                takes: Some(here("before".to_owned())),
                most: exact(1, 2),
            })),
            ornament: Some(here(OrnamentTable {
                trill: Some(here(TrillTable {
                    step: exact(1, 32),
                    from: Some(here("main".to_owned())),
                })),
                mordent: step(1, 32),
                pralltriller: step(1, 32),
                turn: step(1, 16),
                invertedturn: step(1, 16),
                roll: step(1, 16),
                arpeggio: Some(here(ArpeggioTable {
                    spread: exact(1, 32),
                })),
                slide: Some(here(SlideTable {
                    from: tenths(-20),
                    over: exact(1, 32),
                })),
            })),
        }
    }
}

impl VoiceEntry {
    /// A voice of the score, `id` (its `V:` id; `"1"` in a tune with no `V:`), played on
    /// `patch`, with nothing else said: centred, at 0 dB, the default gate, one player.
    pub fn new(id: &str, patch: &str) -> VoiceEntry {
        VoiceEntry {
            id: here(id.to_owned()),
            patch: here(patch.to_owned()),
            pan: None,
            gain: None,
            gate: None,
            voices: None,
            players: None,
            gm: None,
        }
    }
}

impl Performance {
    /// This performance with one more voice: `Performance::default().voice("1", "piano")`. A
    /// performance needs one for each voice of the score.
    #[must_use]
    pub fn voice(mut self, id: &str, patch: &str) -> Performance {
        self.voice.push(here(VoiceEntry::new(id, patch)));
        self
    }
}
