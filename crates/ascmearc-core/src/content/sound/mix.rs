//! The mix file (`data/sounds/mix.toml`; docs/design/audio.md §3.5): how the sounds are put
//! together. Every number is data and required; what is fixed here is the range each must be in,
//! so a typing mistake cannot ask for a voice pool of millions or a negative fade. The
//! `[loudness]` table and `[lfe].crossover` are the synthesiser's [`Loudness`], checked by it.
//!
//! Core reads none of it: the client's director and the engine's mixer do (§5, §6).

use ascmearc_synth::{Category, Loudness};
use serde::Deserialize;

/// The mix file's numbers. Seconds, decibels, hertz, and cells.
#[derive(Clone, Debug, PartialEq)]
pub struct SoundMix {
    /// How every rendering is made equal, where a spaced sound's silent end is cut, and the LFE
    /// feed's corner (`[loudness]`, `[lfe]`).
    pub loudness: Loudness,
    pub voices: Voices,
    pub turn: Turn,
    pub place: Place,
    pub heard: Heard,
    pub levels: Levels,
    pub duck: Duck,
    pub limiter: Limiter,
    pub reduced: Reduced,
    pub setup: Setup,
}

/// `[voices]`: the mixer's pool (§6.1).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Voices {
    /// Sounds at once.
    pub count: u32,
    /// Seconds a voice that gives way takes to go.
    pub steal_fade: f64,
}

/// `[turn]`: one turn's starts (§5.5).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    /// Sounds one turn may start.
    pub plays: u32,
    /// Seconds between two that fall on the same moment.
    pub stagger: f64,
}

/// `[place]`: where a spatial sound is put and how far quieter (§5.4).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    /// The farthest left or right a sound is put.
    pub pan_width: f64,
    /// Cells to the side at which it is that far.
    pub pan_cells: f64,
    /// dB quieter for each cell away.
    pub distance_db: f64,
    /// And at most this much.
    pub distance_max: f64,
}

/// `[heard.*]`: the three volumes core gives an unseen sound (§5.4).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Heard {
    pub loud: HeardVolume,
    pub clear: HeardVolume,
    pub faint: HeardVolume,
}

impl Heard {
    /// The numbers of `volume`.
    pub fn of(&self, volume: crate::noise::Volume) -> HeardVolume {
        match volume {
            crate::noise::Volume::Faint => self.faint,
            crate::noise::Volume::Clear => self.clear,
            crate::noise::Volume::Loud => self.loud,
        }
    }

    /// The muffle classes (§5.4): the low-passes the volumes give, each once, from `loud` to
    /// `faint`. Each sound a `heard` rule plays has a rendering at each.
    pub fn muffles(&self) -> Vec<f64> {
        let mut corners: Vec<f64> = Vec::new();
        for volume in [self.loud, self.clear, self.faint] {
            if let Some(corner) = volume.lowpass
                && !corners.contains(&corner)
            {
                corners.push(corner);
            }
        }
        corners
    }
}

/// One volume of a heard sound.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeardVolume {
    /// dB.
    pub gain: f64,
    /// Hz: the muffle class's low-pass, rendered into a buffer of its own; none, unfiltered.
    #[serde(default)]
    pub lowpass: Option<f64>,
}

/// `[levels]` (§6.2).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Levels {
    /// Seconds a bus's or the master's gain takes to arrive.
    pub smooth: f64,
}

/// `[duck]` (§6.3).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Duck {
    /// Seconds down.
    pub attack: f64,
    /// Seconds back.
    pub release: f64,
    /// The buses a duck never holds down.
    pub spares: Vec<Category>,
}

/// `[limiter]` (§6.4).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limiter {
    /// dBFS.
    pub ceiling: f64,
    /// Seconds.
    pub lookahead: f64,
    /// Seconds.
    pub release: f64,
}

/// `[reduced]`: the reduced audio setting (§7).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reduced {
    /// Only sounds of at least this priority.
    pub priority: u32,
    /// A turn's cap.
    pub plays: u32,
}

/// `[setup]` (§2.3).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    /// Seconds between the set-up thread's wakes, and the longest the host waits for it at exit.
    pub wake: f64,
}

/// `[loudness]` as the file writes it.
#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct LoudnessForm {
    reference: f64,
    ceiling: f64,
    window: [f64; 2],
    trim: f64,
}

/// `[lfe]` as the file writes it.
#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct LfeForm {
    crossover: f64,
}

/// The mix file as it is written. Every table is required.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MixFile {
    loudness: LoudnessForm,
    lfe: LfeForm,
    voices: Voices,
    turn: Turn,
    place: Place,
    heard: Heard,
    levels: Levels,
    duck: Duck,
    limiter: Limiter,
    reduced: Reduced,
    setup: Setup,
}

/// The ranges of the numbers the synthesiser does not check, inclusive. A fade or a smoothing is
/// never 0: a level never jumps.
mod range {
    pub(super) const COUNT: (f64, f64) = (1.0, 64.0);
    pub(super) const STEAL_FADE: (f64, f64) = (0.001, 0.1);
    pub(super) const PLAYS: (f64, f64) = (1.0, 32.0);
    pub(super) const STAGGER: (f64, f64) = (0.0, 0.2);
    pub(super) const PAN_WIDTH: (f64, f64) = (0.0, 1.0);
    pub(super) const PAN_CELLS: (f64, f64) = (1.0, 100.0);
    pub(super) const DISTANCE_DB: (f64, f64) = (0.0, 6.0);
    pub(super) const DISTANCE_MAX: (f64, f64) = (0.0, 48.0);
    pub(super) const HEARD_GAIN: (f64, f64) = (-48.0, 0.0);
    /// The synthesiser's own: what a muffled rendering takes.
    pub(super) const HEARD_LOWPASS: (f64, f64) = (
        ascmearc_synth::check::range::MUFFLE.min,
        ascmearc_synth::check::range::MUFFLE.max,
    );
    pub(super) const SMOOTH: (f64, f64) = (0.001, 0.5);
    pub(super) const DUCK_ATTACK: (f64, f64) = (0.001, 0.5);
    pub(super) const DUCK_RELEASE: (f64, f64) = (0.01, 4.0);
    pub(super) const LIMITER_CEILING: (f64, f64) = (-12.0, 0.0);
    pub(super) const LOOKAHEAD: (f64, f64) = (0.0, 0.01);
    pub(super) const LIMITER_RELEASE: (f64, f64) = (0.01, 1.0);
    pub(super) const PRIORITY: (f64, f64) = (0.0, 9.0);
    pub(super) const WAKE: (f64, f64) = (0.01, 1.0);
}

/// `value` of the field `name`, if it is in `(min, max)`. A NaN is in no range.
fn within(name: &str, value: f64, (min, max): (f64, f64)) -> Result<(), String> {
    if value >= min && value <= max {
        Ok(())
    } else {
        Err(format!("`{name}` is {value}: it goes from {min} to {max}"))
    }
}

impl MixFile {
    /// The mix's numbers, if each is in its range.
    fn check(self) -> Result<SoundMix, String> {
        let loudness = Loudness {
            reference: self.loudness.reference,
            ceiling: self.loudness.ceiling,
            window: self.loudness.window,
            trim: self.loudness.trim,
            crossover: self.lfe.crossover,
        };
        loudness.validate().map_err(|e| e.to_string())?;
        let (voices, turn, place) = (self.voices, self.turn, self.place);
        within("voices.count", f64::from(voices.count), range::COUNT)?;
        within("voices.steal_fade", voices.steal_fade, range::STEAL_FADE)?;
        within("turn.plays", f64::from(turn.plays), range::PLAYS)?;
        within("turn.stagger", turn.stagger, range::STAGGER)?;
        within("place.pan_width", place.pan_width, range::PAN_WIDTH)?;
        within("place.pan_cells", place.pan_cells, range::PAN_CELLS)?;
        within("place.distance_db", place.distance_db, range::DISTANCE_DB)?;
        within(
            "place.distance_max",
            place.distance_max,
            range::DISTANCE_MAX,
        )?;
        for (name, volume) in [
            ("loud", self.heard.loud),
            ("clear", self.heard.clear),
            ("faint", self.heard.faint),
        ] {
            within(
                &format!("heard.{name}.gain"),
                volume.gain,
                range::HEARD_GAIN,
            )?;
            if let Some(lowpass) = volume.lowpass {
                let field = format!("heard.{name}.lowpass");
                within(&field, lowpass, range::HEARD_LOWPASS)?;
            }
        }
        // A louder volume is louder: core's three are in that order.
        let heard = &self.heard;
        if !(heard.loud.gain > heard.clear.gain && heard.clear.gain > heard.faint.gain) {
            return Err(format!(
                "`heard`: the gains must fall from `loud` to `clear` to `faint`, and they are \
                 {}, {}, and {}",
                heard.loud.gain, heard.clear.gain, heard.faint.gain
            ));
        }
        within("levels.smooth", self.levels.smooth, range::SMOOTH)?;
        let duck = &self.duck;
        within("duck.attack", duck.attack, range::DUCK_ATTACK)?;
        within("duck.release", duck.release, range::DUCK_RELEASE)?;
        for (index, category) in duck.spares.iter().enumerate() {
            if duck.spares[..index].contains(category) {
                let name = format!("{category:?}").to_lowercase();
                return Err(format!("`duck.spares` names `{name}` twice"));
            }
        }
        let limiter = self.limiter;
        within("limiter.ceiling", limiter.ceiling, range::LIMITER_CEILING)?;
        within("limiter.lookahead", limiter.lookahead, range::LOOKAHEAD)?;
        within("limiter.release", limiter.release, range::LIMITER_RELEASE)?;
        let reduced = self.reduced;
        within(
            "reduced.priority",
            f64::from(reduced.priority),
            range::PRIORITY,
        )?;
        // The reduced setting only ever cuts the turn's cap.
        let plays = (1.0, f64::from(turn.plays));
        within("reduced.plays", f64::from(reduced.plays), plays)?;
        within("setup.wake", self.setup.wake, range::WAKE)?;
        Ok(SoundMix {
            loudness,
            voices,
            turn,
            place,
            heard: self.heard,
            levels: self.levels,
            duck: self.duck,
            limiter,
            reduced,
            setup: self.setup,
        })
    }
}

impl SoundMix {
    /// The numbers of a mix file's text, if it reads and each is in its range: for the loader,
    /// and for the tools that render the sounds with the game's own numbers.
    pub fn from_toml(text: &str) -> Result<SoundMix, String> {
        let file: MixFile = toml::from_str(text).map_err(|e| e.to_string())?;
        file.check()
    }
}

impl Default for SoundMix {
    /// Content with no sound in it has no mix file: the numbers the file holds (a test holds the
    /// two equal).
    fn default() -> Self {
        let volume = |gain, lowpass| HeardVolume { gain, lowpass };
        SoundMix {
            loudness: Loudness::DEFAULT,
            voices: Voices {
                count: 24,
                steal_fade: 0.008,
            },
            turn: Turn {
                plays: 8,
                stagger: 0.03,
            },
            place: Place {
                pan_width: 0.6,
                pan_cells: 20.0,
                distance_db: 0.5,
                distance_max: 12.0,
            },
            heard: Heard {
                loud: volume(-3.0, None),
                clear: volume(-8.0, Some(3000.0)),
                faint: volume(-14.0, Some(1200.0)),
            },
            levels: Levels { smooth: 0.02 },
            duck: Duck {
                attack: 0.01,
                release: 0.4,
                spares: vec![Category::Alerts],
            },
            limiter: Limiter {
                ceiling: -1.0,
                lookahead: 0.0015,
                release: 0.08,
            },
            reduced: Reduced {
                priority: 7,
                plays: 2,
            },
            setup: Setup { wake: 0.25 },
        }
    }
}
