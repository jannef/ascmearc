//! The sound limits (`data/sounds/limits.toml`; docs/design/audio.md §3.5): what the content may
//! ask for. Every number is data; what is fixed here is only the ceiling each may not pass, so a
//! typing mistake cannot ask for gigabytes. The three a single sound is checked against are the
//! synthesiser's [`Limits`], and their ceilings its [`Limits::CEILING`]: what its voice is made
//! to hold.

use ascmearc_synth::Limits;
use serde::Deserialize;

/// The ceilings of the limits file.
const SOUNDS: u32 = 1024;
const BUFFERS: u32 = 4096;
const CACHE_MB: u32 = 256;

/// The limits file's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundLimits {
    /// Sounds in the content.
    pub sounds: u32,
    /// What one sound may ask for: its layers, its length in seconds, its slots.
    pub sound: Limits,
    /// Buffers of one set: the sounds' slots, each in each of its muffle classes.
    pub buffers: u32,
    /// Megabytes of rendered buffers kept, counted at 48 000 Hz and scaled with the device's rate
    /// (docs/design/audio.md §2.6).
    pub cache_mb: u32,
}

/// `[limits]` as the file writes it. Every number is required.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LimitsForm {
    sounds: u32,
    layers: u32,
    length: f64,
    variations: u32,
    buffers: u32,
    cache_mb: u32,
}

/// The limits file: `[limits]` and nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LimitsFile {
    limits: LimitsForm,
}

impl SoundLimits {
    /// The numbers of a limits file's text, if it reads and each is under its ceiling: for the
    /// loader, and for the tools that check sounds against the game's own limits.
    pub fn from_toml(text: &str) -> Result<SoundLimits, String> {
        let file: LimitsFile = toml::from_str(text).map_err(|e| e.to_string())?;
        file.limits.check().map_err(|m| format!("`[limits]`: {m}"))
    }
}

impl Default for SoundLimits {
    /// Content with no sound in it has no limits file: the numbers the file holds (a test holds
    /// the two equal). Sounds are never checked against these: content with a sound must have
    /// the file.
    fn default() -> Self {
        SoundLimits {
            sounds: 256,
            sound: Limits {
                layers: 5,
                length: 8.0,
                variations: 8,
            },
            buffers: 2048,
            cache_mb: 32,
        }
    }
}

impl LimitsForm {
    /// The limits, if every number is 1 or more and under its ceiling.
    fn check(self) -> Result<SoundLimits, String> {
        let ceiling = Limits::CEILING;
        for (name, value, most) in [
            ("sounds", self.sounds, SOUNDS),
            ("layers", self.layers, ceiling.layers as u32),
            ("variations", self.variations, ceiling.variations),
            ("buffers", self.buffers, BUFFERS),
            ("cache_mb", self.cache_mb, CACHE_MB),
        ] {
            if value == 0 {
                return Err(format!("`{name}` is 0: it must be 1 or more"));
            }
            if value > most {
                return Err(format!("`{name}` is {value}: its ceiling is {most}"));
            }
        }
        let length = self.length;
        // Written so that a NaN fails it too.
        if !(length > 0.0 && length <= ceiling.length) {
            return Err(format!(
                "`length` is {length}: it must be above 0, and its ceiling is {}",
                ceiling.length
            ));
        }
        Ok(SoundLimits {
            sounds: self.sounds,
            sound: Limits {
                layers: self.layers as usize,
                length,
                variations: self.variations,
            },
            buffers: self.buffers,
            cache_mb: self.cache_mb,
        })
    }
}
