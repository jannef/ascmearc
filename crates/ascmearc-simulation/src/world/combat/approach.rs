//! The unseen approach (the Approach power, [`Power::Approach`]; the Stampers;
//! docs/dev/items.md "Unique items").
//!
//! - **The steps counted** ([`World::count_unseen_step`], from `enter.rs::enter_cell` after the
//!   step's noise): while an actor wears the power, each step it takes is unseen when no one
//!   hostile to it on the level sees it at its end ([`World::watches`]). An unseen step adds one
//!   to its `Rare::unseen_steps` (up to the power's count; saved); a seen one sets it to 0. Turns
//!   spent standing count nothing either way.
//! - **The blow** ([`World::spend_approach`], asked in `World::resolve`): its melee blow after that
//!   many unseen steps counts as unaware, a sneak attack whatever its target knows, hunting it or
//!   not (`ambush.rs::sneaks`). Any attack of its own, an attack spell too
//!   (`cast.rs::spell_attack`), spends the count: so does a blow that finds its target unaware
//!   anyway, one surprise and not two.
//! - **Silent steps**: the wearer's steps make no sound while Unburdened (`noise::noise`, as
//!   Silent tread's).
//!
//! Nothing here draws.

use crate::action::AttackKind;
use crate::content::{Content, Power, Stance};
use crate::world::{Actor, ActorId, World};

impl Actor {
    /// How many unseen steps make an approach, from a unique it wears with the Approach power.
    pub fn approach(&self, content: &Content) -> Option<u8> {
        self.worn_uniques(content).find_map(|u| match u.power {
            Some(Power::Approach(steps)) => Some(steps),
            _ => None,
        })
    }
}

impl World {
    /// Actor `id` has stepped: an unseen step counts toward its approach, a seen one ends it
    /// (module docs).
    pub(in crate::world) fn count_unseen_step(&mut self, id: ActorId) {
        // The step may have killed it (a trap, a fire).
        let me = self.state.actors.get(&id);
        let Some(steps) = me.and_then(|a| a.approach(&self.content)) else {
            return;
        };
        let near = self.state.in_focus(&self.state.current_level);
        let hostiles: Vec<ActorId> = (self.state.actors.of(&near))
            .filter(|a| a.id != id)
            .map(|a| a.id)
            .filter(|&other| self.stance(other, id) == Stance::Hostile)
            .collect();
        let seen = hostiles.into_iter().any(|other| self.watches(other, id));
        if let Some(me) = self.state.actors.get_mut(&id) {
            let count = match seen {
                true => 0,
                false => me.rare().unseen_steps.saturating_add(1).min(steps),
            };
            me.rare_mut().unseen_steps = count;
        }
    }

    /// Whether `watcher` sees actor `id` where it stands now and is aware of it (not asleep,
    /// disguised, or slipped past): a creature by its own eyes (`surprise.rs`'s `sees_now`), the
    /// player by what they last perceived.
    fn watches(&mut self, watcher: ActorId, id: ActorId) -> bool {
        let sees = match watcher == self.state.player {
            true => {
                let at = self.state.actors[&id].pos;
                self.perception.sees_actors_at(at) && !self.perception.conceals(id)
            }
            false => self.sees_now(watcher, id),
        };
        sees && !self.unaware(watcher, id)
    }

    /// Whether `attacker`'s attack of `kind` is the blow of an approach (module docs): its melee
    /// blow with its count of unseen steps full. Any attack of its own spends it.
    pub(in crate::world) fn spend_approach(&mut self, attacker: ActorId, kind: AttackKind) -> bool {
        let Some(me) = self.state.actors.get_mut(&attacker) else {
            return false;
        };
        let count = me.rare().unseen_steps;
        if count == 0 {
            return false;
        }
        me.rare_mut().unseen_steps = 0;
        let steps = me.approach(&self.content);
        kind == AttackKind::Melee && steps.is_some_and(|s| count >= s)
    }
}
