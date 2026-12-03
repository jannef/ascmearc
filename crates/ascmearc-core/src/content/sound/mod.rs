//! The sounds (`data/sounds/`; docs/design/audio.md §3, docs/dev/audio.md): how each sound is
//! made, in the synthesiser's own types, and how the mixer plays it (`ascmearc_sfx`'s
//! [`GameSound`]: the sound and its [`ascmearc_sfx::Mix`]), with the limits the content may ask
//! for and the mix's numbers. Presentation only: no rule reads it and it is not in the content fingerprint.
//!
//! A sound of category `music` is a **patch** (docs/design/music.md §9.1): an instrument the
//! pieces' notes play (`content/music/`), never a sound of its own. The patches are kept apart
//! from the sounds: the map cannot name one, the sound set holds none, and the limits' `sounds`
//! and `buffers` do not count them.
//!
//! - `load.rs`: the files, which is which, the synthesiser's checks with the file blamed.
//! - `limits.rs`: `limits.toml`, every number under a ceiling in the code.
//! - `mix.rs`: `mix.toml`, every number in a range in the code.
//! - `map.rs`: `map.toml`, the event map: which happening plays which sound.
//! - `render_tests.rs`: the game's sounds rendered, held by their hashes and the same at every
//!   rate.
//! - `finish_tests.rs`: the game's sounds finished in steps, as the maker will, the same bits as
//!   `render`, each step timed.

#[cfg(test)]
mod finish_tests;
mod limits;
mod load;
mod map;
#[cfg(test)]
mod map_tests;
mod mix;
#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod tests;

use ascmearc_sfx::GameSound;
use ascmearc_synth::Sound;
use std::collections::BTreeMap;

pub use limits::SoundLimits;
pub(in crate::content) use load::load;
pub use map::{Entry, Happening, Key, Rule, Selector, SoundMap, Trigger, UiAct};
pub use mix::{
    Duck, Heard, HeardVolume, Levels, Limiter, Place, Reduced, Setup, SoundMix, Turn, Voices,
};

/// The content's sounds, in the table's order, with the limits and the mix's numbers. Content
/// with no sound in it has the numbers the shipped files hold.
#[derive(Clone, Debug, Default)]
pub struct Sounds {
    sounds: Vec<GameSound>,
    /// The file each sound came from, for errors that name one later (the rules that play them).
    files: Vec<String>,
    ids: BTreeMap<String, usize>,
    /// The patches (category `music`), in the table's order, with their files: the
    /// synthesiser's sounds alone, the music playing them on its own bus.
    patches: Vec<Sound>,
    patch_files: Vec<String>,
    limits: SoundLimits,
    mix: SoundMix,
    map: SoundMap,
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

    /// The file the sound `id` came from.
    pub fn file_of(&self, id: &str) -> Option<&str> {
        self.ids.get(id).map(|&index| self.files[index].as_str())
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

    /// Checks what the map names of the rest of the content, once it is loaded (terrain,
    /// creature tags, damage types, effects, traps, statuses, message ids), the error naming
    /// `map.toml`.
    pub(in crate::content) fn check_world(
        &mut self,
        content: &super::Content,
    ) -> Result<(), super::ContentError> {
        (self.map.resolve(content)).map_err(|e| super::ContentError::new(load::MAP, e))
    }
}
