//! Effective eyes (the design's B4): whose eyes an actor has ([`Actor::own_vision`]) and how what it
//! wears, suffers, and has learnt betters them ([`Actor::eyes`]: Night eyes' threshold, a celestial
//! beast's darkvision). The player's may be the dev `vision:` override ([`WorldState::eyes`]);
//! perception reads them.

use crate::content::{Content, VisionProfile};
use crate::talent::TalentMods;
use crate::world::{Actor, World, WorldState};
use std::borrow::Cow;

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
    /// The player's eyes ([`Actor::eyes`]); the dev override as it is, but for the talents.
    pub(crate) fn eyes(&self, content: &Content) -> VisionProfile {
        let player = self.player();
        let eyes = match self.dev_vision {
            Some(_) => changed_by(
                Cow::Borrowed(&content.vision_profiles()[self.base_vision(content)]),
                player.talent_mods(content),
            ),
            None => player.eyes(content),
        };
        eyes.into_owned()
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

/// `eyes` as talents `mods` change them: the threshold by its percent (never below 0), the
/// darkvision radius farther; or blind. Their id and name stay.
pub(super) fn changed_by<'c>(
    mut eyes: Cow<'c, VisionProfile>,
    mods: &TalentMods,
) -> Cow<'c, VisionProfile> {
    let senses = &mods.senses;
    if senses.threshold_percent != 0 {
        let percent = u32::try_from((100 + senses.threshold_percent).max(0)).unwrap_or(0);
        let threshold = u32::from(eyes.threshold) * percent / 100;
        eyes.to_mut().threshold = u16::try_from(threshold).unwrap_or(u16::MAX);
    }
    if senses.darkvision != 0 {
        let radius = (eyes.darkvision + senses.darkvision).max(0);
        eyes.to_mut().darkvision = radius;
    }
    // The blind feel what is beside them, however dark (`perception/seeing.rs` lets them no
    // farther).
    if senses.blind.is_some() {
        let eye = eyes.to_mut();
        (eye.threshold, eye.darkvision, eye.sees_uv) = (u16::MAX, 1, false);
    }
    eyes
}
