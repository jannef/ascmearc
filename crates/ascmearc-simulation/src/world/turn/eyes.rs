//! Effective eyes (the design's B4): whose eyes an actor has ([`Actor::own_vision`]) and how what it
//! wears, suffers, and has learnt betters them ([`Actor::eyes`]). The player's take their talents'
//! changes too ([`WorldState::eyes`]: Night eyes' threshold, Dark adaptation's darkvision, Rune
//! sight's UV), or are the dev `vision:` override; perception reads them.

use crate::content::{Content, VisionProfile};
use crate::talent::TalentMods;
use crate::world::{Actor, World, WorldState};

impl Actor {
    /// The vision profile a `vision` talent of it (a template's, Deep-eyed's) gives in place of the
    /// eyes it was born with, an index into `Content::vision_profiles`.
    pub(crate) fn given_vision(&self, content: &Content) -> Option<usize> {
        (!self.rare().talents.is_empty())
            .then(|| self.talent_mods(content).senses.vision)
            .flatten()
    }

    /// The vision profile of its own eyes, an index into `Content::vision_profiles`: one a talent
    /// gave it, else its body's type's, else its people's.
    pub(crate) fn own_vision(&self, content: &Content) -> usize {
        (self.given_vision(content))
            .or(content.creature(self.creature).vision)
            .or_else(|| content.vision_index(&self.body_people(content).vision))
            .unwrap_or(0)
    }
}

impl WorldState {
    /// The player's eyes: their own as [`Actor::eyes`] betters them, with what their talents
    /// change; the dev override as it is, but for the talents.
    pub(crate) fn eyes(&self, content: &Content) -> VisionProfile {
        let player = self.player();
        let base = match self.dev_vision {
            Some(_) => {
                std::borrow::Cow::Borrowed(&content.vision_profiles()[self.base_vision(content)])
            }
            None => player.eyes(content),
        };
        eyes_with(&base, player.talent_mods(content))
    }

    /// The player's own vision profile, an index into `Content::vision_profiles`: the dev
    /// override, else [`Actor::own_vision`].
    pub(crate) fn base_vision(&self, content: &Content) -> usize {
        (self.dev_vision.as_deref())
            .and_then(|id| content.vision_index(id))
            .unwrap_or_else(|| self.player().own_vision(content))
    }
}

impl World {
    /// The player's eyes now: their vision profile as their talents change
    /// it ([`WorldState::eyes`]).
    pub fn eyes(&self) -> VisionProfile {
        self.state.eyes(&self.content)
    }
}

/// `base` as talents `mods` change it: the threshold by its percent (never below 0), the
/// darkvision radius farther; or blind. Its id and name stay the base's.
pub(crate) fn eyes_with(base: &VisionProfile, mods: &TalentMods) -> VisionProfile {
    let mut eye = base.clone();
    if mods.senses.threshold_percent != 0 {
        let percent = u32::try_from((100 + mods.senses.threshold_percent).max(0)).unwrap_or(0);
        let threshold = u32::from(eye.threshold) * percent / 100;
        eye.threshold = u16::try_from(threshold).unwrap_or(u16::MAX);
    }
    eye.darkvision = (eye.darkvision + mods.senses.darkvision).max(0);
    // The blind feel what is beside them, however dark (`perception/seeing.rs` lets them no
    // farther).
    if mods.senses.blind.is_some() {
        (eye.threshold, eye.darkvision, eye.sees_uv) = (u16::MAX, 1, false);
    }
    eye
}
