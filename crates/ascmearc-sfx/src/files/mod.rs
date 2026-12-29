//! The sound files (`data/sounds/`; docs/design/audio.md §3, docs/dev/audio.md): how each sound
//! is made and how the mixer plays it ([`GameSound`]), with the limits the files may ask for, the
//! mix's numbers, and the event map. The files come as texts, and the simulation's things (a
//! terrain, a message) as the names the files give them: whoever knows the content gives those
//! their numbers ([`Sounds::resolve`]).
//!
//! A sound of category `music` is a **patch** (docs/design/music.md §9.1): an instrument the
//! pieces' notes play, never a sound of its own. The patches are kept apart
//! from the sounds: the map cannot name one, the sound set holds none, and the limits' `sounds`
//! and `buffers` do not count them.
//!
//! - `load.rs`: the files, which is which, the synthesiser's checks with the file blamed.
//! - `artists.rs`: `artists.toml`, who sings and plays by networks.
//! - `folder.rs`: a folder of networks in place of the game's, for development.
//! - `limits.rs`: `limits.toml`, every number under a ceiling in the code.
//! - `mix.rs`: `mix.toml`, every number in a range in the code.
//! - `map.rs`: `map.toml`, the event map: which happening plays which sound.
//! - `music/`: the pieces, `music/`'s scores and cues, against the patches.
//! - `render_tests.rs`: the game's sounds rendered, held by their hashes and the same at every
//!   rate.
//! - `finish_tests.rs`: the game's sounds finished in steps, as the maker will, the same bits as
//!   `render`, each step timed.

mod artists;
#[cfg(test)]
mod artists_tests;
#[cfg(test)]
mod finish_tests;
mod folder;
mod limits;
mod load;
mod map;
mod mix;
pub mod music;
#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod tests;

use crate::GameSound;
use ascmearc_music::{Alphabet, Tones};
use ascmearc_synth::Sound;
use std::collections::BTreeMap;

pub use folder::Folder;
pub use limits::SoundLimits;
pub use map::{Entry, Happening, Key, Rule, Selector, SoundMap, Trigger, UiAct};
pub use mix::{
    Duck, Heard, HeardVolume, Levels, LevelsMix, Limiter, MusicMix, Place, Reduced, Setup,
    SoundMix, Turn, Voices,
};

/// A file refused: which, and why (with its line and column, where it has them).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub file: String,
    pub message: String,
}

impl Refused {
    fn new(file: &str, message: impl Into<String>) -> Refused {
        Refused {
            file: file.to_string(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.file, self.message)
    }
}

/// The content's sounds, in the table's order, with the limits and the mix's numbers. Content
/// with no sound in it has the numbers the shipped files hold.
#[derive(Clone, Debug, Default)]
pub struct Sounds {
    sounds: Vec<GameSound>,
    ids: BTreeMap<String, usize>,
    /// The patches (category `music`), in the table's order, with their files: the
    /// synthesiser's sounds alone, the music playing them on its own bus.
    patches: Vec<Sound>,
    patch_files: Vec<String>,
    limits: SoundLimits,
    mix: SoundMix,
    map: SoundMap,
    /// The signs sung words are written in.
    ipa: Alphabet,
    /// What a mute, or a hand in the bell, does to each instrument.
    tones: Tones,
    /// Who sings and plays by networks.
    artists: artists::ArtistsFile,
    /// Every file's text: what a piece packed ahead was packed from (`music/load.rs`).
    texts: TextHash,
}

/// A 64-bit FNV-1a hash of texts, each fed with its length first, so no two runs of texts
/// hash as one.
#[derive(Clone, Debug)]
struct TextHash(u64);

impl Default for TextHash {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl TextHash {
    fn feed(&mut self, text: &str) -> &mut Self {
        let length = (text.len() as u64).to_le_bytes();
        for &b in length.iter().chain(text.as_bytes()) {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        self
    }
}

impl Sounds {
    /// Every sound, in the table's order: `data/sounds/` in path order, then each campaign's.
    pub fn all(&self) -> &[GameSound] {
        &self.sounds
    }

    /// The sound `id`, if the content has one.
    pub fn get(&self, id: &str) -> Option<&GameSound> {
        self.ids.get(id).map(|&index| &self.sounds[index])
    }

    /// The patches, category `music`, in the table's order: not among [`Sounds::all`].
    pub fn patches(&self) -> &[Sound] {
        &self.patches
    }

    /// The file the patch `id` came from.
    pub fn patch_file(&self, id: &str) -> Option<&str> {
        let index = self.patches.iter().position(|p| p.id == id)?;
        Some(self.patch_files[index].as_str())
    }

    /// What the content may ask for (`limits.toml`).
    pub fn limits(&self) -> &SoundLimits {
        &self.limits
    }

    /// How the sounds are put together (`mix.toml`).
    pub fn mix(&self) -> &SoundMix {
        &self.mix
    }

    /// Which happening plays which sound (`map.toml`); content with no map plays nothing.
    pub fn map(&self) -> &SoundMap {
        &self.map
    }

    /// The renderings the set holds: each sound's slots, and each slot of a sound a `heard`
    /// rule plays again at each muffle class (docs/design/audio.md §5.4).
    pub fn buffers(&self) -> u64 {
        let slots = |sound: &GameSound| u64::from(sound.sound.variations.max(1));
        let own: u64 = self.sounds.iter().map(slots).sum();
        let heard: u64 = (self.map.heard_sounds().into_iter())
            .filter_map(|id| self.get(id))
            .map(slots)
            .sum();
        own + heard * self.mix.heard.muffles().len() as u64
    }

    /// Gives what the map names of the simulation its numbers ([`SoundMap::resolve`]), the
    /// error naming `map.toml`.
    pub fn resolve(
        &mut self,
        ids: impl Fn(Key, &str) -> Result<Vec<u32>, String>,
    ) -> Result<(), Refused> {
        (self.map.resolve(ids)).map_err(|e| Refused::new(load::MAP, e))
    }
}
