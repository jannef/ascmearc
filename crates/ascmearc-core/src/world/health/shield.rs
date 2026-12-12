//! The shield (the faith design §5, #3121): temporary hit points, as a D&D or WoW shield. One
//! per actor ([`Actor::shield`]), granted by a source that names its own time
//! ([`World::grant_shield`]; Lay on hands' overheal); damage takes it first ([`World::hurt`]).
//! Its end is read lazily: nothing ticks, nothing is said.

use crate::time::GameTime;
use crate::world::{Actor, ActorId, World};
use serde::{Deserialize, Serialize};

/// A shield: `hp` temporary hit points, gone at `until`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shield {
    pub hp: i32,
    pub until: GameTime,
}

impl Actor {
    /// Its shield at moment `now`: none once its time has come, or once it is spent.
    pub fn shield_at(&self, now: GameTime) -> Option<Shield> {
        self.rare().shield.filter(|s| now < s.until && s.hp > 0)
    }
}

impl World {
    /// Gives actor `id` a shield of `hp` until `until`: it replaces the one held only if it is
    /// larger (an ended one counts as none), and is never added to it.
    pub(in crate::world) fn grant_shield(&mut self, id: ActorId, hp: i32, until: GameTime) {
        let now = self.state.time;
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        let held = actor.shield_at(now).map_or(0, |s| s.hp);
        if hp > held && now < until {
            actor.rare_mut().shield = Some(Shield { hp, until });
        }
    }

    /// What of `damage` to actor `id` its shield does not take: the shield takes what it can
    /// first and keeps the rest of itself (none once spent or ended).
    pub(in crate::world) fn shield_takes(&mut self, id: ActorId, damage: i32) -> i32 {
        let now = self.state.time;
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return damage;
        };
        let Some(shield) = actor.shield_at(now) else {
            if actor.rare().shield.is_some() {
                actor.rare_mut().shield = None;
            }
            return damage;
        };
        let taken = shield.hp.min(damage.max(0));
        actor.rare_mut().shield = Some(Shield {
            hp: shield.hp - taken,
            ..shield
        })
        .filter(|s| s.hp > 0);
        damage - taken
    }
}
