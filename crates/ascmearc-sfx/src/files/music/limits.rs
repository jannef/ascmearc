//! The music's limits (`music/limits.toml`; docs/design/music.md §9.4): what a piece may ask
//! for. Every number is data; what is fixed is only the ceiling each may not pass, the most the
//! code holds, and each ceiling's home is the crate that enforces the limit: the voices the
//! synthesiser's player (`player::NOTES`), the channels the packed piece (`packed::CHANNELS`),
//! a patch's layers the synthesiser (`PatchLimits::CEILING`), the bars and the notes the score's
//! unrolling (`expand::Limits::CEILING`), and the two sizes this loader, which holds the timed
//! scores to them.

use ascmearc_music::packed::CHANNELS;
use ascmearc_score::expand::Limits;
use ascmearc_synth::player::NOTES as VOICES;
use ascmearc_synth::sound::PatchLimits;
use serde::Deserialize;

/// KiB of one piece's timed score at most: 64 MiB.
const PIECE_KIB: u32 = 65_536;
/// KiB of every piece's timed score together at most: 128 MiB, what the web module's music
/// region is ever made for.
const MUSIC_KIB: u32 = 131_072;

/// The limits file's numbers. Every one is required.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicLimits {
    /// Note voices sounding at once, tails and the loop's turn counted: the player's pool.
    pub voices: u32,
    /// Voices (channels) of one score.
    pub channels: u32,
    /// Layers of a sound used as a patch.
    pub patch_layers: u32,
    /// Notes of one unrolled piece, graces and ornaments' steps counted.
    pub notes: u32,
    /// Bars of one unrolled piece.
    pub bars: u32,
    /// KiB of one piece's timed score.
    pub piece_kib: u32,
    /// KiB of every piece's timed score together: what the web module's music region holds.
    pub music_kib: u32,
}

/// The limits file: `[limits]` and nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LimitsFile {
    limits: MusicLimits,
}

impl MusicLimits {
    /// The numbers of a limits file's text, if it reads and each is under its ceiling.
    pub fn from_toml(text: &str) -> Result<MusicLimits, String> {
        let file: LimitsFile = toml::from_str(text).map_err(|e| e.to_string())?;
        file.limits.check().map_err(|m| format!("`[limits]`: {m}"))
    }

    /// The patch limits the synthesiser checks a patch against.
    pub fn patch(&self) -> PatchLimits {
        PatchLimits {
            layers: self.patch_layers as usize,
        }
    }

    /// The limits, if every number is 1 or more and under its ceiling.
    fn check(self) -> Result<MusicLimits, String> {
        let most = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        for (name, value, ceiling) in [
            ("voices", self.voices, most(VOICES)),
            ("channels", self.channels, most(CHANNELS)),
            (
                "patch_layers",
                self.patch_layers,
                most(PatchLimits::CEILING.layers),
            ),
            ("notes", self.notes, Limits::CEILING.notes),
            ("bars", self.bars, Limits::CEILING.bars),
            ("piece_kib", self.piece_kib, PIECE_KIB),
            ("music_kib", self.music_kib, MUSIC_KIB),
        ] {
            if value == 0 {
                return Err(format!("`{name}` is 0: it must be 1 or more"));
            }
            if value > ceiling {
                return Err(format!("`{name}` is {value}: its ceiling is {ceiling}"));
            }
        }
        Ok(self)
    }
}

impl Default for MusicLimits {
    /// Content with no piece in it has no limits file: the numbers the file holds (a test holds
    /// the two equal). A piece is never checked against these: content with a piece must have
    /// the file. The patches are, when no piece needs the file.
    fn default() -> Self {
        MusicLimits {
            voices: 120,
            channels: 48,
            patch_layers: 2,
            notes: 200_000,
            bars: 4000,
            piece_kib: 8192,
            music_kib: 16_384,
        }
    }
}
