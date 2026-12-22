//! What outlives a forgotten floor (`endless.rs`): a floor of an endless branch, or of a
//! Pit, is forgotten whole once the player leaves it, so whatever a quest still needs is taken off
//! it first ([`World::save_from_floor`], from `World::forget_floor`), or the quest could never be
//! done (spec 01: while the character lives, the victory stays reachable).
//!
//! - **Stacks** ([`outlives_floor`], the one list of what must survive): every object a
//!   quest asks to be brought or delivered ([`World::quest_objects`]) that no loot holds (its
//!   `frequency` 0: a letter, a chalice, a sprig; a rolled quest's scroll can be found again, and
//!   sweeping every one of its kind off every floor would fill the temple). Wherever one lies on
//!   the floor, in a pile (a corpse's spilled pack too), a shut chest, a statue, or the pack of
//!   anyone left there (worn or carried: a thief's loot), it is taken off.
//! - **Where they go**: the campaign's `lost_and_found` (`campaign.toml`), a named place of a
//!   hand-made level: in the Ascmearc the step before the Mynster's altar in Cēaptūn, Sister
//!   Hild's temple (the owner, 2026-12-03: "make everything lost this way magically appear in
//!   sister Hild's temple in a pile"). They go on top of the pile there; while that level is not
//!   made yet, or its chunk is stored, they wait in [`crate::world::WorldState`]'s `lost` and are
//!   laid there as it is made or loaded ([`place_lost`], from `travel.rs::instantiate_level` and
//!   `evict.rs`). The player, far away, is told
//!   only a feeling ("You have a feeling the sealed letter will turn up again, somewhere holy.").
//!   A campaign without one (the showcase, test fixtures) drops them at the player's feet, told
//!   ("You find a sealed letter at your feet.").
//! - **Escorts**: the escort of an active escort quest left there (told to hold, or out of reach)
//!   catches up: it stands beside the player (in the retinue, on the overworld) and follows
//!   again, told ("Wynflæd catches up with you."). The player is where an escort quest goes on.
//! - **Wanted uniques** ([`wanted`]): a unique creature a kill quest names (a quest's `target`,
//!   or one of its variants') left on the floor is counted slain (`Quests::slay`), as its death
//!   at any hand would be, and stays met, so it is never made again: it was made by a fixed level
//!   (a lair's bottom), which is not made again either, so its quest would stand forever. Any
//!   other unique may come again, as before (`endless.rs`).
//!
//! Nothing here draws from any stream; the floor's stores are walked in a fixed order (actors by
//! id, then piles, chests, and statues by position).

use crate::content::{Content, CreatureId, KillTarget, LevelKind, ObjectId, Rolled, View};
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::object::{self, Stack};
use crate::world::fixtures::outcome::remove_stacks;
use crate::world::{ActorId, Mind, Order, World, WorldState};
use std::collections::BTreeSet;

/// Whether unique creature type `creature` is one a kill quest of the run names: a quest's own
/// target, or one of its variants'. A pick never draws a unique (`quest_roll.rs`).
pub(in crate::world) fn wanted(view: View, creature: CreatureId) -> bool {
    let id = &view.creature(creature).id;
    view.quests().any(|(_, def)| match &def.roll {
        Some(Rolled::Variants(variants)) => variants.iter().any(|v| v.target == *id),
        Some(Rolled::Pick(_)) => false,
        None => def.kill_target() == Some(&KillTarget::Creature(creature)),
    })
}

/// Whether `stack` must outlive the floor it is on (the module docs): what a quest still needs,
/// of the `quest` objects ([`World::quest_objects`], gathered once), and no loot holds. The one
/// list: what else must survive a forgotten floor joins it here.
fn outlives_floor(content: &Content, quest: &BTreeSet<ObjectId>, stack: &Stack) -> bool {
    quest.contains(&stack.object) && content.object(stack.object).frequency == 0
}

/// Level `id` is there: if it is the campaign's lost and found, what waits in `lost` is laid on
/// its place (the module docs).
pub(in crate::world) fn place_lost(state: &mut WorldState, content: &Content, id: &str) {
    if state.lost.is_empty() {
        return;
    }
    let Some(lost) = (content.campaign(&state.campaign)).and_then(|c| c.lost_and_found.as_ref())
    else {
        return;
    };
    if lost.level != id {
        return;
    }
    // Its level as made: itself, or the surface where it is stamped.
    let Some((on, by)) = super::surface::level_at(state, content, id) else {
        return;
    };
    let Some(level) = state.levels.get_mut(&on) else {
        return;
    };
    let named = |places: &std::collections::BTreeMap<Pos, crate::content::Place>| {
        (places.iter())
            .find(|(_, p)| p.name == lost.at)
            .map(|(&at, _)| at)
    };
    let Some(at) = named(&level.places).or_else(|| {
        let at = content.level(id).and_then(|l| named(&l.places))?;
        Some(Pos::new(by.x + at.x, by.y + at.y))
    }) else {
        return;
    };
    // Its chunk stored, they wait: what is stored there would replace them as it is loaded.
    if level.terrain.get(at).is_none() {
        return;
    }
    let found = std::mem::take(&mut state.lost);
    let mut pile = level.objects_at(at).to_vec();
    object::add_to_pile(&mut pile, &found, content);
    level.set_pile(at, pile);
}

impl World {
    /// Floor `id` is about to be forgotten: what must outlive it is saved (the module docs).
    pub(super) fn save_from_floor(&mut self, id: &str) {
        self.escorts_catch_up(id);
        let quest = self.quest_objects().clone();
        let found = self.take_from_floor(id, &quest);
        if found.is_empty() {
            return;
        }
        let content = self.content.clone();
        let lost_and_found =
            (content.campaign(&self.state.campaign)).and_then(|c| c.lost_and_found.as_ref());
        let line = match lost_and_found {
            Some(_) => msg::levels::LOST_TURNS_UP_HOLY,
            None => msg::levels::FOUND_AT_YOUR_FEET,
        };
        for stack in &found {
            let what = self.lore().phrase(stack);
            self.say(Msg::new(line.clone()).role("what", what));
        }
        match lost_and_found {
            Some(lost) => {
                // Joined below what waits already: the oldest on top.
                self.state.lost.extend(found);
                let level = lost.level.clone();
                place_lost(&mut self.state, &content, &level);
            }
            None => {
                let here = self.state.current_level.clone();
                let at = self.state.player().pos;
                if let Some(level) = self.state.levels.get_mut(&here) {
                    let mut pile = level.objects_at(at).to_vec();
                    object::add_to_pile(&mut pile, &found, &content);
                    level.set_pile(at, pile);
                }
            }
        }
    }

    /// Takes every stack that must outlive floor `id` off it: out of the packs of those on it,
    /// its piles, its chests, and its statues, in that order.
    fn take_from_floor(&mut self, id: &str, quest: &BTreeSet<ObjectId>) -> Vec<Stack> {
        let content = self.content.clone();
        let keep = |s: &Stack| outlives_floor(&content, quest, s);
        let mut found = Vec::new();
        let on_it: Vec<ActorId> = (self.state.actors.on_level(id))
            .filter(|a| !a.in_retinue() && a.id != self.state.player)
            .map(|a| a.id)
            .collect();
        for actor in on_it {
            let Some(a) = self.state.actors.get_mut(&actor) else {
                continue;
            };
            let at: Vec<usize> = (a.inventory.iter().enumerate())
                .filter(|(_, s)| keep(s))
                .map(|(i, _)| i)
                .collect();
            found.extend(at.iter().map(|&i| a.inventory[i].clone()));
            remove_stacks(a, &at, &content);
        }
        let Some(level) = self.state.levels.get_mut(id) else {
            return found;
        };
        let piles: Vec<Pos> = level.objects.keys().copied().collect();
        for p in piles {
            let (taken, left): (Vec<Stack>, Vec<Stack>) =
                level.objects_at(p).iter().cloned().partition(|s| keep(s));
            if !taken.is_empty() {
                found.extend(taken);
                level.set_pile(p, left);
            }
        }
        for chest in level.chests.values_mut() {
            found.extend(chest.holds.extract_if(.., |s| keep(s)));
        }
        for statue in level.statues.values_mut() {
            found.extend(statue.holds.extract_if(.., |s| keep(s)));
        }
        found
    }

    /// The escorts of active escort quests left on floor `id` come to the player and follow
    /// again (the module docs).
    fn escorts_catch_up(&mut self, id: &str) {
        let escorts: Vec<ActorId> = (self.state.actors.on_level(id))
            .filter(|a| !a.in_retinue())
            .filter(|a| (self.dialogue_of(a)).is_some_and(|d| self.escort_quest(d).is_some()))
            .map(|a| a.id)
            .collect();
        if escorts.is_empty() {
            return;
        }
        let here = self.state.current_level.clone();
        let arrival = self.state.player().pos;
        let overworld = self.state.current().record.kind == LevelKind::Overworld;
        for &escort in &escorts {
            // Only an ally walks in the retinue; an escort not yet joined stands beside them.
            let retinue = overworld && self.state.actors[&escort].rare().ally.is_some();
            let pos = match retinue {
                true => arrival,
                false => self.free_cell_near(&here, arrival),
            };
            self.cross_to(escort, &here, pos);
            if let Some(a) = self.state.actors.get_mut(&escort) {
                a.mind = Mind::default();
                if let Some(ally) = a.edit(&self.content).ally() {
                    ally.retinue = retinue;
                    ally.order = Order::Follow;
                }
            }
        }
        let pack = self.pack_args(&escorts);
        self.say(Msg::new(msg::levels::CATCH_UP).role("pack", pack));
    }
}
