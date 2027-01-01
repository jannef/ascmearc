//! Hidden locations: a location on the overworld (or a hand-made level: Gimmwīc's crystal portal;
//! or that and both ends of a portal between two generated levels, each on a cell its generator
//! picks: the Skeul Hir's to Lytelscræf 2, `mapgen/hidden.rs`) that is, until a quest reveals it,
//! the plain terrain its cell shows, in every way (as a secret door is the wall it looks like).
//! Revealing it turns the cell into its entrance, links the entrance to the level it leads to, and
//! marks it on the player's map (their memory of the overworld), wherever they are. Climbing out
//! through one reveals it too ([`World::reveal_way_out`], called by
//! `world/levels/travel.rs::take_stairs`), and so does coming to the place it leads to in the
//! world ([`World::reveal_way_into`], from `place.rs`). A dungeon's entrance (`mapgen/mouth.rs`) is
//! hidden on the map alone: on the land it stands as it is, its location kept where `>` comes down,
//! and the sight of it reveals it ([`World::find_mouths`]). `world/people/quest.rs` reveals at a
//! quest's stage ([`crate::content::RevealWhen`]); the dev action `reveal:ID`
//! ([`crate::action::Action::Reveal`]) at once. `world/mod.rs` has only the dispatch line.

use crate::content::{Content, SURFACE, StairsLink, place_word};
use crate::ident::Name;
use crate::lang::{Arg, Msg};
use crate::light::LightCache;
use crate::msg;
use crate::world::levels::surface::level_at;
use crate::world::{Spent, World, WorldState};

impl World {
    /// Reveals hidden location `id` of the run's campaign (on its overworld, a hand-made
    /// level, and the portal's two ends that generated levels keep): on each of its levels that has
    /// been made, its cell becomes the entrance, leading on, and is marked on the player's map;
    /// on one not made yet, it will be as it is made ([`apply_revealed`]). Returns whether
    /// anything changed: `false` for a location revealed before, or one the campaign does not
    /// have.
    pub(in crate::world) fn reveal_location(&mut self, id: &str) -> bool {
        let campaign = &self.state.campaign;
        let placed = (self.content.hidden_locations(campaign))
            .filter(|(_, _, h)| h.id == id)
            .map(|(level, _, _)| level.to_string());
        let generated = (self.content.generated_hidden_locations(campaign))
            .filter(|(_, h)| h.id == id)
            .flat_map(|(level, h)| [Some(level), h.to.as_deref().map(str::to_owned)])
            .flatten();
        let mut levels: Vec<String> = placed.chain(generated).collect();
        if levels.is_empty() || !self.state.revealed.insert(id.into()) {
            return false;
        }
        // On the surface too, where its square is made (`surface.rs`).
        levels.push(SURFACE.to_owned());
        for place in levels {
            if let Some((on, _)) = level_at(&self.state, &self.content, &place) {
                reveal_on(&mut self.state, &self.content, &mut self.lights, &on, id);
            }
        }
        true
    }

    /// Climbing out through a hidden way reveals it: before the stairs from
    /// level `from` take the player to `to`, a hidden location of the overworld `to` that leads
    /// to `from` and is still hidden is revealed, so they arrive on it. Returns its name.
    pub(super) fn reveal_way_out(&mut self, from: &str, to: &str) -> Option<Arg> {
        let overworld = self.content.overworld_of(&self.state.campaign)?;
        (overworld.id == to).then(|| self.reveal_way_into(from))?
    }

    /// Reveals the hidden location of the overworld that leads to place `place`, or to the first
    /// floor of its branch: the player is there. Returns its name; `None` if it has none hidden.
    pub(super) fn reveal_way_into(&mut self, place: &str) -> Option<Arg> {
        let overworld = self.content.overworld_of(&self.state.campaign)?;
        let first = (self.content.branch_level(place)).map(|(def, _)| def.first_id());
        let first = first.as_deref().unwrap_or(place);
        let location = (overworld.hidden.values())
            .find(|h| h.to.as_deref() == Some(first) && !self.state.revealed.contains(&h.id))?;
        let id = location.id.clone();
        let name = Arg::from(place_word::hidden(&overworld.id, &id));
        self.reveal_location(&id).then_some(name)
    }

    /// The dev action `reveal:ID` ([`crate::action::Action::Reveal`]): reveals hidden location
    /// `id` as a quest would, marking it on the map. Takes no time.
    pub(in crate::world) fn reveal_dev(&mut self, id: &str) -> Spent {
        let content = self.content.clone();
        let Some((level, _, _)) =
            (content.hidden_locations(&self.state.campaign)).find(|(_, _, h)| h.id == id)
        else {
            return self
                .refuse(Msg::new(msg::levels::NO_HIDDEN_LOCATION_DEV).role("id", Arg::id(id)));
        };
        let place = Arg::from(place_word::hidden(level, id));
        if !self.reveal_location(id) {
            return self.refuse(Msg::new(msg::levels::NO_SECRET_DEV).role("place", place));
        }
        self.say(Msg::new(msg::levels::MARKED_DEV).role("place", place));
        Spent::NoTime
    }
}

/// Level `level_id` as it is made: the locations revealed before it was are revealed on
/// it now (called by `instantiate_level`; a layer boss's lair keeps its hidden stairs under the
/// boss's id, never revealed this way: `world/levels/layer_boss.rs`).
pub(super) fn apply_revealed(
    state: &mut WorldState,
    content: &Content,
    lights: &mut LightCache,
    level_id: &str,
) {
    let revealed: Vec<String> = state.revealed.iter().cloned().collect();
    for id in revealed {
        reveal_on(state, content, lights, level_id, &id);
    }
}

/// Reveals hidden location `id` on level `level_id`, if it lies there unrevealed: the cell
/// becomes its entrance (stairs down, or up as its terrain is), linked to where it leads under
/// the location's name, and the player remembers what changed. The end of a portal that leads the other way
/// goes by the level it leads to ("Lytelscræf 2").
fn reveal_on(
    state: &mut WorldState,
    content: &Content,
    lights: &mut LightCache,
    level_id: &str,
    id: &str,
) -> Option<()> {
    let level = state.levels.get_mut(level_id)?;
    let at = (level.hidden.iter()).find_map(|(p, h)| (h.id == id).then_some(*p))?;
    let location = level.hidden.remove(&at)?;
    // Before an entrance's mouth it is ground already: nothing to mark there.
    if level.terrain.get(at) != Some(&location.terrain) {
        level.set_terrain((content, lights), [(at, location.terrain)]);
        level.terrain.remember(at, location.terrain);
    }
    // Wherever it lies, it goes by the name of the place whose map has it.
    let map = (content.hidden_locations(&state.campaign))
        .find_map(|(place, _, h)| (h.id == id && h.to == location.to).then_some(place));
    let name = map.map(|map| Arg::from(place_word::hidden(map, id)));
    // Found, a square of the surface goes by the place's name: one of the map's own, not one a
    // hand-made level stamped there keeps to itself.
    let overworld = content.overworld_of(&state.campaign).map(|m| m.id.as_str());
    if let Some(name) = name
        .clone()
        .filter(|_| level_id == SURFACE && map == overworld)
    {
        level.record_at_mut(at).name = Name::new(name);
    }
    // One walked through opens a passage: no stairs.
    let dir = content.terrain(location.terrain).stairs?;
    level.record_at_mut(at).stairs.push(StairsLink {
        pos: at,
        dir,
        to: location.to,
        name,
    });
    Some(())
}
