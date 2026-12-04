//! A softer fall (Dodging, #2829): the [`Effect::Fall`] an actor's skills give is taken off the
//! damage of its fall into a pit (`world/fixtures/trap.rs`) or through a collapsing floor
//! (`world/fixtures/collapse.rs`), never below 1: a fall that hurts at all still hurts. Nothing is
//! drawn; the roll is the fall's own.

use crate::skills::Effect;
use crate::world::{ActorId, World};

impl World {
    /// What a fall of `damage` does to actor `victim`, its skills' [`Effect::Fall`] off.
    pub(in crate::world) fn broken_fall(&self, victim: ActorId, damage: i32) -> i32 {
        let Some(actor) = self.state.actors.get(&victim) else {
            return damage;
        };
        let cut = actor.skill_effect(&self.content, Effect::Fall);
        if damage <= 0 || cut <= 0 {
            return damage;
        }
        (damage - cut).max(1)
    }
}
