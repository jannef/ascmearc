//! The sound set, packed once (docs/design/audio.md §2.2, §2.4): every sound of the content
//! as the bytes the host's set-up thread renders from, and a buffer's number.
//!
//! **The order** is the set's and its rendering's: the interface's sounds first (so the menu
//! has its beeps before a key can be pressed), then the rest in the content's order. A buffer is
//! a sound's variation slot; buffer numbers count each sound's slots in turn
//! (`ascmearc_synth::set`). The muffle classes of heard sounds join the order with the rules
//! that name them (§5.4, PR 8).

use crate::frontend::SoundSet;
use ascmearc_core::content::Content;
use ascmearc_synth::set;
use ascmearc_synth::{Category, Sound};
use std::sync::Arc;

/// The content's sounds in the set's order, and their bytes.
#[derive(Clone, Debug)]
pub struct Packed {
    /// The sounds in the set's order.
    sounds: Vec<Sound>,
    /// What the frame carries, once.
    pub set: SoundSet,
}

impl Packed {
    /// Packs `content`'s sounds with its mix's loudness.
    pub fn of(content: &Content) -> Packed {
        let sounds = content.sounds();
        let (interface, rest): (Vec<&Sound>, Vec<&Sound>) =
            (sounds.all().iter()).partition(|sound| sound.category == Category::Interface);
        let ordered: Vec<Sound> = interface.into_iter().chain(rest).cloned().collect();
        let bytes = set::pack(&ordered, &sounds.mix().loudness);
        Packed {
            sounds: ordered,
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

    /// The number of the buffer that is slot `slot` of the sound `id`, if the set has one.
    pub fn number(&self, id: &str, slot: u32) -> Option<u32> {
        let index = self.sounds.iter().position(|sound| sound.id == id)?;
        set::number(&self.sounds, index, slot)
    }

    /// How many buffers the set has.
    #[cfg(test)]
    pub fn buffers(&self) -> u32 {
        (self.sounds.iter())
            .map(|sound| sound.variations.max(1))
            .sum()
    }
}
