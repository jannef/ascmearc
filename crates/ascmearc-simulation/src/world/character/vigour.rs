//! Vigour, the Vigour tree's active talent ([`Ability::Vigour`]): it gives whoever uses it hit
//! points back at once (one per level, at least the talent's floor) for the time of a `hold_back`,
//! then its cooldown status (Winded), while which it cannot be used again. The player's by
//! [`Action::UseTalent`] (`use:vigour`), a creature's by its choice
//! (`world/creatures/technique.rs`). Nothing is drawn.
//!
//! [`Action::UseTalent`]: crate::action::Action::UseTalent

use crate::ability::Ability;
use crate::action::Event;
use crate::content::ActionKind;
use crate::lang::Msg;
use crate::msg;
use crate::world::combat::weapon_active::Aimed;
use crate::world::turn::plan::Plan;
use crate::world::{ActorId, Spent, World};

impl World {
    /// The player catches their breath ([`World::vigour`]). Refused, taking no time, without the
    /// talent and while its cooldown lasts.
    pub(in crate::world) fn catch_vigour(&mut self, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let me = self.state.player();
        let Some(wind) = me.talent_mods(&content).vigour.vigour else {
            return self.refuse(msg::character::NO_VIGOUR);
        };
        if me.effects.has(wind.cooldown) {
            let name = content.status_phrase(wind.cooldown);
            return self.refuse(Msg::new(msg::character::STILL_STATUS).role("status", name));
        }
        let (ability, aim) = (Ability::Vigour, Aimed::Nothing);
        Spent::Turn(self.carry_out(self.state.player, Plan::Use { ability, aim }, events))
    }

    /// Actor `by` catches its breath (module docs). Returns the price.
    pub(in crate::world) fn vigour(&mut self, by: ActorId, events: &mut Vec<Event>) -> i64 {
        let content = self.content.clone();
        if let Some(me) = self.state.actors.get_mut(&by)
            && let Some(wind) = me.talent_mods(&content).vigour.vigour
        {
            me.hp = (me.hp + wind.hp_at(me.own_level))
                .min(me.max_hp())
                .max(me.hp);
            self.say_as(by, msg::character::CATCH_VIGOUR);
            self.afflict(by, wind.cooldown, 1, None, events);
        }
        self.price_of(by, ActionKind::HoldBack)
    }
}
