//! The `spell` effect of a power ([`PowerDoes::Spell`], Demonsoul's): its owner casts a damage spell
//! free, with the power's reach and damage and none of its own magic ([`Cast::by_power`]), through
//! the spell's own code ([`World::spell_goes_off`]). Its lines follow the blow's.
//!
//! [`PowerDoes::Spell`]: crate::content::PowerDoes::Spell

use super::powers::{Moments, Situation};
use crate::action::Event;
use crate::content::{Shape, SpellId, Trigger};
use crate::dice::Roll;
use crate::lang::Msg;
use crate::msg;
use crate::world::World;
use crate::world::magic::cast::Cast;

impl World {
    /// `fired`'s owner casts `spell` free toward the other end, `length` cells far, for `damage`:
    /// one fallen this action too, where it stood. An answer to an attack reaches only one beside,
    /// and so does a touch.
    pub(super) fn free_spell(
        &mut self,
        fired: Situation,
        (spell, length, damage): (SpellId, u8, Roll),
        events: &mut Vec<Event>,
    ) {
        let place = |id| self.actor_or_fallen(id).map(|a| a.pos);
        let (Some(here), Some(at)) = (place(fired.owner), place(fired.other)) else {
            return;
        };
        let answers = Trigger::ALL
            .into_iter()
            .any(|t| t.defending() && Moments::on(t) == fired.moment);
        let content = self.content.clone();
        let touch = content.spell(spell).shape == Shape::Touch;
        if (answers || touch) && here.chebyshev(at) > 1 {
            return;
        }
        let cast = Cast::by_power(fired.owner, &content, (spell, length, damage));
        // The shield's flames have words of their own.
        let shield = Moments::on(Trigger::Blocked).and(Moments::on(Trigger::Bash));
        let fire = content.damage_type_id("fire");
        let flames = shield.meets(fired.moment) && content.spell(spell).damage_type == fire;
        self.told_after(|w| {
            let name = w.content.spell_phrase(content.spell(spell));
            if fired.owner == w.state.player {
                w.say(if flames {
                    Msg::new(msg::uniques::FLAMES_FROM_YOUR_SHIELD)
                } else {
                    Msg::new(msg::combat::SPELL_FROM_YOU).role("spell", name)
                });
            } else if let Some(who) =
                (w.actor_or_fallen(fired.owner)).and_then(|a| w.seen_phrase_at(a, here))
            {
                w.say(if flames {
                    Msg::new(msg::uniques::FLAMES_FROM_SHIELD).role("who", who)
                } else {
                    (Msg::new(msg::combat::SPELL_FROM).role("who", who)).role("spell", name)
                });
            }
            w.spell_goes_off(&cast, (here, at), events);
        });
    }
}
