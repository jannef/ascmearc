//! The sound set, packed once (docs/design/audio.md §2.2, §2.4): every sound of the content
//! as the bytes the host's set-up thread renders from, and a buffer's number.
//!
//! **The order** is the set's and its rendering's: the interface's sounds first (so the menu
//! has its beeps before a key can be pressed), then the rest in the content's order. A buffer is
//! a sound's variation slot; buffer numbers count each sound's slots in turn
//! (`ascmearc_sfx::set`). After them come the **muffled renderings** (§5.4): each sound a
//! `heard` rule plays, in the set's order, at each of the mix's muffle classes (`[heard.*]`'s
//! low-passes, from `loud` to `faint`), every slot of it.

use crate::frontend::SoundSet;
use ascmearc_core::content::Content;
use ascmearc_sfx::Category;
use ascmearc_sfx::set::{self, Muffled};
use ascmearc_synth::Sound;
use std::sync::Arc;

/// The content's sounds in the set's order, and their bytes.
#[derive(Clone, Debug)]
pub struct Packed {
    /// The sounds in the set's order.
    sounds: Vec<Sound>,
    /// The muffled renderings, in the set's order.
    muffled: Vec<Muffled>,
    /// What the frame carries, once.
    pub set: SoundSet,
}

impl Packed {
    /// Packs `content`'s sounds with its mix's loudness, and the muffled renderings its heard
    /// rules play.
    pub fn of(content: &Content) -> Packed {
        let sounds = content.sounds();
        let (interface, rest): (Vec<_>, Vec<_>) =
            (sounds.all().iter()).partition(|sound| sound.mix.category == Category::Interface);
        // The set carries the synthesiser's sounds: the mixer's fields stay here.
        let ordered: Vec<Sound> = (interface.into_iter().chain(rest))
            .map(|sound| sound.sound.clone())
            .collect();
        let heard = sounds.map().heard_sounds();
        let corners = sounds.mix().heard.muffles();
        let mut muffled = Vec::new();
        for (index, sound) in ordered.iter().enumerate() {
            if heard.contains(&sound.id.as_str()) {
                for &corner in &corners {
                    let sound = u32::try_from(index).unwrap_or(u32::MAX);
                    muffled.push(Muffled { sound, corner });
                }
            }
        }
        let bytes = set::pack(&ordered, &sounds.mix().loudness, &muffled);
        Packed {
            sounds: ordered,
            muffled,
            set: SoundSet {
                kind: set::KIND,
                bytes: Arc::from(bytes),
            },
        }
    }

    /// The sound `id`'s place in the set's order: a play's group, which the mixer counts its
    /// instances by.
    pub fn index(&self, id: &str) -> Option<u32> {
        let index = self.sounds.iter().position(|sound| sound.id == id)?;
        u32::try_from(index).ok()
    }

    /// The number of the buffer that is slot `slot` of the sound `id`, muffled at `muffle` Hz
    /// when given, if the set has one.
    pub fn number(&self, id: &str, slot: u32, muffle: Option<f64>) -> Option<u32> {
        let index = self.index(id)?;
        match muffle {
            None => set::number(&self.sounds, index as usize, slot),
            Some(corner) => {
                let entry =
                    (self.muffled.iter()).position(|m| m.sound == index && m.corner == corner)?;
                set::muffled_number(&self.sounds, &self.muffled, entry, slot)
            }
        }
    }

    /// How many buffers the set has.
    #[cfg(test)]
    pub fn buffers(&self) -> u32 {
        let slots = |index: usize| self.sounds[index].variations.max(1);
        let own: u32 = (0..self.sounds.len()).map(slots).sum();
        let muffled: u32 = self.muffled.iter().map(|m| slots(m.sound as usize)).sum();
        own + muffled
    }
}
