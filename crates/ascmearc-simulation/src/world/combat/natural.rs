//! Several natural attacks: a creature type with a list of them (`[[creature.attack]]`, a dragon's
//! two claws and a bite) strikes each in turn in one melee attack, while it wields no weapon; the
//! player in such a form too. One marked `armed` (a vampire's bite) it strikes beside a wielded
//! weapon as well, after the blows of its hands: with nothing in hand that counts, by its unarmed
//! fighting. The first is its melee blow as ever
//! ([`crate::world::Actor::melee`]); the rest follow it here, each rolled on its own against the
//! target's Defence, as every blow is ([`World::strike_melee`]), until the target or the
//! attacker is gone. Each is said by its own words ("The fire drake claws you."). They take no
//! time of their own: the attack's price is the one melee attack's.

use super::free_blow;
use super::melee::MeleeBlow;
use crate::action::Event;
use crate::content::Role;
use crate::world::{ActorId, AttackSkills, World};

impl World {
    /// The natural attacks after the first of `attacker`'s melee attack on `target`, which the
    /// player, striking, `seen` or not (module docs): whether any of them was parried.
    pub(super) fn more_natural_blows(
        &mut self,
        (attacker, target): (ActorId, ActorId),
        seen: bool,
        events: &mut Vec<Event>,
    ) -> bool {
        let content = self.content.clone();
        let Some(me) = self.state.actors.get(&attacker) else {
            return false;
        };
        let mut parried = false;
        for (index, profile) in me.more_natural_blows(&content) {
            if !self.stands(attacker) || !self.stands(target) {
                break;
            }
            let Some(me) = self.state.actors.get(&attacker) else {
                break;
            };
            let mut blow = MeleeBlow::of(me, None, profile, &content);
            let unarmed = content.weapon_skills().of_role(Role::Unarmed);
            if blow.made.hand.take().is_some() {
                blow.made.skills = AttackSkills::only(unarmed);
            }
            blow.made.natural = Some(index);
            let blow = self.strike_melee((attacker, target), seen, blow, true, events);
            parried |= free_blow::parried(blow);
        }
        parried
    }
}

#[cfg(test)]
#[path = "natural_tests.rs"]
mod tests;
