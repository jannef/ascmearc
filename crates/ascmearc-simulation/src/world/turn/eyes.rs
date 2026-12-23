//! Effective eyes (the design's B4): the player's vision profile as their
//! talents change it. `WorldState::vision` stays the base profile (the race's, or the dev
//! `vision:` override), which a `vision` talent replaces ([`WorldState::base_vision`]: Deep-eyed's
//! darkvision eyes); [`WorldState::eyes`] betters it by a unique item's Vision power they
//! wear (`Actor::eyes`; not the dev override), then applies the talents (Night eyes' threshold,
//! Dark adaptation's darkvision, Rune sight's UV) and is what perception reads.
//! Creatures see with their types' profiles, bettered the same way by a unique item they wear.

use crate::content::{Content, VisionProfile};
use crate::talent::TalentMods;
use crate::world::{World, WorldState};

impl WorldState {
    /// The player's eyes: the base profile, bettered by a unique item's Vision power they wear
    /// (never the dev override, which shows a profile as it is), with
    /// what their talents change.
    pub(crate) fn eyes(&self, content: &Content) -> VisionProfile {
        let base = &content.vision_profiles()[self.base_vision(content)];
        let player = self.player();
        let base = if self.vision_dev {
            std::borrow::Cow::Borrowed(base)
        } else {
            player.eyes(content, base)
        };
        eyes_with(&base, player.talent_mods(content))
    }
}

impl WorldState {
    /// The player's own vision profile, an index into `Content::vision_profiles`: a `vision`
    /// talent's (Deep-eyed) in place of a form's eyes (`world/health/form.rs`), in place of
    /// [`WorldState::vision`], the race's; the dev override wins over all.
    pub(crate) fn base_vision(&self, content: &Content) -> usize {
        let player = self.player();
        let talent = (!self.vision_dev && !player.rare().talents.is_empty())
            .then(|| player.talent_mods(content).senses.vision)
            .flatten();
        // A form's eyes in place of their own (`world/health/form.rs`).
        let body = (player.rare().underneath.is_some())
            .then(|| content.species(crate::content::Species::Type(player.creature)))
            .flatten()
            .and_then(|t| content.vision_index(&t.vision));
        (talent.or(body)).unwrap_or_else(|| content.vision_index(&self.vision).unwrap_or(0))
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
    // farther), and no light.
    if mods.senses.blind.is_some() {
        (eye.threshold, eye.darkvision, eye.sees_uv) = (u16::MAX, 1, false);
    }
    eye
}
