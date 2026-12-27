//! The mix file (`data/sounds/mix.toml`; docs/design/audio.md §3.5): how the sounds are put
//! together. Every number is data and required; what is fixed here is the range each must be in,
//! so a typing mistake cannot ask for a voice pool of millions or a negative fade. The
//! `[loudness]` table and `[lfe].crossover` are the synthesiser's [`Loudness`], checked by it.
//!
//! The client's director and the engine's mixer read it (§5, §6).
//! The music loader takes `[music]`'s numbers that a piece is timed and played with into its
//! packed bytes (docs/design/music.md §10.5).

use crate::Category;
use ascmearc_synth::Loudness;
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
    pub music: MusicMix,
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

/// `[music]` (docs/design/music.md §10.5, §11.5, §11.6, §12.3): the music's level, what a
/// stream may cost, and its fades.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicMix {
    /// LUFS a patch's root note is brought to: the music's level against the effects'.
    pub reference: f64,
    /// Voice-samples a second one stream may cost: its peak times its rate.
    pub budget: u64,
    /// Hz: a piece is never timed under this rate to fit the budget.
    pub least_rate: u32,
    /// Seconds a piece fades in over when its place begins it.
    pub fade_in: f64,
    /// Seconds it fades out over when its place is left.
    pub fade_out: f64,
    /// Seconds it fades out over when the Music row reaches 0 or the sound is switched off.
    pub mute_fade: f64,
    /// Seconds of a place before its piece begins.
    pub start_delay: f64,
    /// Seconds a piece resumed after a device change fades in over.
    pub resume_fade: f64,
    /// Each music quality tier's share of a section's written players, in thousandths, rising
    /// to 1000, Max (docs/dev/music.md "Section players").
    pub quality: [u16; ascmearc_music::packed::TIERS],
    /// How a section's players differ.
    pub players: PlayersMix,
    /// How the desktop renders the music ahead of the audio thread.
    pub ahead: AheadMix,
    /// The hall in the rear speakers, for a piece whose performance asks for it; a
    /// mix without one gives none.
    #[serde(default)]
    pub hall: Option<HallMix>,
    /// A piece placed in the world, a performer's.
    pub placed: PlacedMix,
    /// The levels' music.
    pub levels: LevelsMix,
}

/// `[music.levels]` (docs/dev/music.md "The levels' music"): how the music follows the player from
/// place to place.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelsMix {
    /// Seconds a piece fades out over in a place with no music.
    pub fade_out: f64,
    /// Seconds it fades out over under another place's piece, and that one in; and a piece taken
    /// up again in.
    pub crossfade: f64,
    /// Seconds a looped piece's last time through fades out over, before its end.
    pub ending: f64,
    /// Seconds a place's music is remembered after the player leaves: later it begins anew.
    pub remember: f64,
    /// Actions past a border, walked over, before the music follows: on the land, and on the map.
    pub border: [u32; 2],
    /// Turns a boss is out of the player's sight before its music gives way to the place's.
    pub lost: u32,
}

/// `[music.placed]` (docs/dev/music.md "A piece placed in the world"): how a performer's
/// piece comes and goes as the player hears it, and how it follows them.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedMix {
    /// Seconds it fades in over when the player begins to hear it, and out over when they no
    /// longer do (or the performer stops).
    pub fade: f64,
    /// Seconds its gain takes to move to a new place's (a step, a door opened).
    pub glide: f64,
}

/// `[music.hall]` (docs/dev/music.md "The hall"): the room whose late answer the rear
/// speakers carry, in a sound's room's numbers and ranges (`ascmearc_synth::Hall`).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HallMix {
    pub size: f64,
    pub decay: f64,
    pub damp: f64,
    pub mix: f64,
    pub width: f64,
}

impl HallMix {
    /// The synthesiser's numbers.
    pub fn reverb(&self) -> ascmearc_synth::Reverb {
        ascmearc_synth::Reverb {
            size: self.size,
            decay: self.decay,
            damp: self.damp,
            mix: self.mix,
            width: self.width,
        }
    }
}

/// `[music.ahead]` (docs/dev/client.md "Rendered ahead"): how far ahead of the audio
/// thread the desktop renders the music, and on how many threads. The web renders it on its
/// audio thread whatever these say.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AheadMix {
    /// Seconds rendered ahead of what is heard.
    pub lead: f64,
    /// Cores left to the rest of the game: the music's voices are rendered on the others, on
    /// at least one thread.
    pub spare_cores: u32,
    /// And on at most this many.
    pub most_threads: u32,
    /// Of them, at most so many that only make what networks sing and play.
    pub most_workers: u32,
}

/// `[music.players]`: how a section's players differ (`ascmearc_synth::section::Players`, whose
/// ranges hold them).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayersMix {
    pub tuning: f64,
    pub drift: f64,
    pub period: f64,
    pub vibrato_rate: f64,
    pub vibrato_depth: f64,
    pub onset: f64,
    pub level: f64,
    pub bright: f64,
}

impl PlayersMix {
    /// The synthesiser's numbers.
    pub fn players(&self) -> ascmearc_synth::section::Players {
        ascmearc_synth::section::Players {
            tuning: self.tuning,
            drift: self.drift,
            period: self.period,
            vibrato_rate: self.vibrato_rate,
            vibrato_depth: self.vibrato_depth,
            onset: self.onset,
            level: self.level,
            bright: self.bright,
        }
    }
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
    music: MusicMix,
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
    /// The synthesiser's own: what a patch's level is measured against.
    pub(super) const MUSIC_REFERENCE: (f64, f64) = (
        ascmearc_synth::loudness::range::REFERENCE.min,
        ascmearc_synth::loudness::range::REFERENCE.max,
    );
    pub(super) const BUDGET: (f64, f64) = (1_000_000.0, 1_000_000_000.0);
    /// The synthesiser's rates.
    pub(super) const LEAST_RATE: (f64, f64) = (
        ascmearc_synth::check::range::RATE.min,
        ascmearc_synth::check::range::RATE.max,
    );
    pub(super) const MUSIC_FADE: (f64, f64) = (0.0, 10.0);
    pub(super) const MUTE_FADE: (f64, f64) = (0.001, 2.0);
    pub(super) const START_DELAY: (f64, f64) = (0.0, 10.0);
    pub(super) const RESUME_FADE: (f64, f64) = (0.0, 2.0);
    pub(super) const LEAD: (f64, f64) = (0.05, 0.5);
    pub(super) const SPARE_CORES: (f64, f64) = (0.0, 64.0);
    pub(super) const MOST_THREADS: (f64, f64) = (1.0, 64.0);
    pub(super) const MOST_WORKERS: (f64, f64) = (0.0, 64.0);
    pub(super) const PLACED_FADE: (f64, f64) = (0.001, 10.0);
    pub(super) const PLACED_GLIDE: (f64, f64) = (0.001, 2.0);
    pub(super) const LEVELS_FADE: (f64, f64) = (0.1, 60.0);
    pub(super) const REMEMBER: (f64, f64) = (0.0, 86_400.0);
    pub(super) const BORDER: (f64, f64) = (1.0, 1000.0);
}

/// `value` of the field `name`, if it is in `(min, max)`. A NaN is in no range.
pub(super) fn within(name: &str, value: f64, (min, max): (f64, f64)) -> Result<(), String> {
    if value >= min && value <= max {
        Ok(())
    } else {
        Err(format!("`{name}` is {value}: it goes from {min} to {max}"))
    }
}

impl MixFile {
    /// The mix's numbers, if each is in its range.
    fn check(self) -> Result<SoundMix, String> {
        let mut loudness = Loudness::DEFAULT;
        loudness.reference = self.loudness.reference;
        loudness.ceiling = self.loudness.ceiling;
        loudness.window = self.loudness.window;
        loudness.trim = self.loudness.trim;
        loudness.crossover = self.lfe.crossover;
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
        let music = self.music;
        within("music.reference", music.reference, range::MUSIC_REFERENCE)?;
        within("music.budget", music.budget as f64, range::BUDGET)?;
        within(
            "music.least_rate",
            f64::from(music.least_rate),
            range::LEAST_RATE,
        )?;
        within("music.fade_in", music.fade_in, range::MUSIC_FADE)?;
        within("music.fade_out", music.fade_out, range::MUSIC_FADE)?;
        within("music.mute_fade", music.mute_fade, range::MUTE_FADE)?;
        within("music.start_delay", music.start_delay, range::START_DELAY)?;
        within("music.resume_fade", music.resume_fade, range::RESUME_FADE)?;
        let ahead = music.ahead;
        within("music.ahead.lead", ahead.lead, range::LEAD)?;
        within(
            "music.ahead.spare_cores",
            f64::from(ahead.spare_cores),
            range::SPARE_CORES,
        )?;
        within(
            "music.ahead.most_threads",
            f64::from(ahead.most_threads),
            range::MOST_THREADS,
        )?;
        within(
            "music.ahead.most_workers",
            f64::from(ahead.most_workers),
            range::MOST_WORKERS,
        )?;
        within("music.placed.fade", music.placed.fade, range::PLACED_FADE)?;
        within(
            "music.placed.glide",
            music.placed.glide,
            range::PLACED_GLIDE,
        )?;
        let levels = music.levels;
        within("music.levels.fade_out", levels.fade_out, range::LEVELS_FADE)?;
        within(
            "music.levels.crossfade",
            levels.crossfade,
            range::LEVELS_FADE,
        )?;
        within("music.levels.ending", levels.ending, range::LEVELS_FADE)?;
        within("music.levels.remember", levels.remember, range::REMEMBER)?;
        for actions in levels.border {
            within("music.levels.border", f64::from(actions), range::BORDER)?;
        }
        within("music.levels.lost", f64::from(levels.lost), range::BORDER)?;
        let q = music.quality;
        if !q.windows(2).all(|pair| pair[0] <= pair[1]) || q[q.len() - 1] != 1000 {
            return Err(format!(
                "music.quality is {q:?}: rising thousandths, the last 1000"
            ));
        }
        if let Err((field, value, r)) = music.players.players().check() {
            return Err(format!(
                "music.players.{field} is {value}: outside {} to {}",
                r.min, r.max
            ));
        }
        if let Some(hall) = &music.hall
            && let Err((field, value, r)) = ascmearc_synth::Hall::check(&hall.reverb())
        {
            return Err(format!(
                "music.hall.{field} is {value}: outside {} to {}",
                r.min, r.max
            ));
        }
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
            music,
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
            music: MusicMix {
                reference: -23.0,
                budget: 12_000_000,
                least_rate: 44_100,
                fade_in: 0.0,
                fade_out: 2.0,
                mute_fade: 0.1,
                start_delay: 1.0,
                resume_fade: 0.25,
                quality: [0, 250, 500, 1000],
                players: PlayersMix {
                    tuning: 4.0,
                    drift: 3.0,
                    period: 9.0,
                    vibrato_rate: 0.12,
                    vibrato_depth: 0.3,
                    onset: 0.012,
                    level: 1.0,
                    bright: 3.0,
                },
                ahead: AheadMix {
                    lead: 0.3,
                    spare_cores: 2,
                    most_threads: 8,
                    most_workers: 4,
                },
                hall: Some(HallMix {
                    size: 2.5,
                    decay: 2.2,
                    damp: 5000.0,
                    mix: 0.5,
                    width: 1.0,
                }),
                placed: PlacedMix {
                    fade: 0.5,
                    glide: 0.25,
                },
                levels: LevelsMix {
                    fade_out: 15.0,
                    crossfade: 5.0,
                    ending: 5.0,
                    remember: 240.0,
                    border: [20, 2],
                    lost: 20,
                },
            },
        }
    }
}
