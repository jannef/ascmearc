//! A generated level committed to the run (docs/design/continuous-world.md §3.2): its terrain,
//! made apart from the run ([`crate::mapgen::terrain`], by anyone, at any time), gets its
//! contents drawn from the run as it stands at that moment ([`crate::mapgen::contents`]), its
//! actors numbered from `next_actor_id`, and is put in the state. Two levels committed one after
//! the other: the second sees the first's unique as met. Until a queue commits them one an
//! action, a level is committed when it is first visited (`travel.rs`).

use super::pit::pit_of;
use super::travel::instantiate_level;
use crate::content::LevelTemplate;
use crate::magic::loot::Finder;
use crate::mapgen::{Terrain, Visit};
use crate::world::World;
use std::borrow::Cow;

/// A level not yet in the run: hand-made, or a generated level's terrain, its contents still
/// to draw.
pub(in crate::world) enum Unmade<'c> {
    Made(&'c LevelTemplate),
    Terrain(Box<Terrain>),
}

impl Unmade<'_> {
    /// The level as it is before its contents: its terrain, stairs, start, and hidden ways.
    pub(in crate::world) fn template(&self) -> &LevelTemplate {
        match self {
            Unmade::Made(template) => template,
            Unmade::Terrain(terrain) => terrain.template(),
        }
    }
}

impl World {
    /// Commits level `unmade`: a generated one's contents drawn for the run as it is now, then
    /// the level put in the state and its shops stocked.
    pub(in crate::world) fn commit(&mut self, unmade: Unmade<'_>) {
        let content = self.content.clone();
        let template = match unmade {
            Unmade::Made(template) => Cow::Borrowed(template),
            Unmade::Terrain(terrain) => {
                self.action.fallbacks.extend(terrain.fallback());
                let id = terrain.id().to_string();
                let level = self.player_level();
                if let Some((s, _)) = pit_of(&content, &id)
                    && let Some(pit) = self.state.pits.get_mut(&s)
                {
                    pit.player_level.get_or_insert(level);
                }
                let made = self.as_now(&id, |visit| {
                    crate::mapgen::contents(&content, *terrain, visit)
                });
                Cow::Owned(made)
            }
        };
        instantiate_level(&mut self.state, &content, &mut self.lights, &template);
        self.restock_shops();
    }

    /// `make` given the run as level `id` is made for it now ([`Visit`]): the player's finder and
    /// level, the uniques met and found, and the slain (on a Pit's floor, its own warden's death
    /// only, `pit.rs`).
    pub(in crate::world) fn as_now<R>(&self, id: &str, make: impl FnOnce(&Visit) -> R) -> R {
        let pit_slain = self.state.pit_slain(&self.content, id);
        let talents = self.state.player().talent_mods(&self.content);
        let visit = Visit {
            finder: Finder::of(talents),
            player_level: self.player_level(),
            uniques: Some(&self.state.progress.uniques),
            slain: Some(pit_slain.as_ref().unwrap_or(self.state.quests.slain_set())),
            dropped: Some(&self.state.uniques_dropped),
            campaign: &self.state.campaign,
        };
        make(&visit)
    }
}
