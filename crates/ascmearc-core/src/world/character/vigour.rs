//! Vigour, the Vigour tree's active talent: from the abilities menu
//! ([`crate::ability::Ability::Vigour`]), [`Action::UseTalent`] (`use:vigour`) gives
//! the player hit points back at once (one per character level, at least the talent's floor)
//! for the time of a `wait`, then its cooldown status (Winded), while which it cannot be used
//! again. Nothing is drawn.
//!
//! [`Action::UseTalent`]: crate::action::Action::UseTalent

use crate::action::Event;
use crate::content::ActionKind;
use crate::lang::Msg;
use crate::msg;
use crate::world::{Spent, World};

impl World {
    /// The player catches their breath (module docs). Refused, taking no time, without the
    /// talent and while its cooldown lasts.
    pub(in crate::world) fn vigour(&mut self, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let me = self.state.player();
        let Some(wind) = me.talent_mods(&content).vigour.vigour else {
            self.say(msg::character::NO_VIGOUR);
            return Spent::Nothing;
        };
        if me.effects.has(wind.cooldown) {
            let name = content.status_phrase(wind.cooldown);
            self.say(Msg::new(msg::character::STILL_STATUS).role("status", name));
            return Spent::Nothing;
        }
        let back = wind.hp_at(self.player_level());
        self.heal_player(back);
        self.say(msg::character::CATCH_VIGOUR);
        self.afflict(player, wind.cooldown, 1, None, events);
        Spent::Turn(self.price_of(player, ActionKind::HoldBack))
    }
}
