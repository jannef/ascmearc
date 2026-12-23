//! Merchant's eye: Appraise's use, had from `rules/tuning.toml`'s
//! `[merchants_eye] from` (`Ability::had_by`), `use:merchants_eye:c`
//! ([`crate::action::Action::MerchantsEye`]), from the abilities menu's Skill group
//! through the identify list. It tells one stack the player carries for what it is, as the
//! scroll of identify and the Identify spell do ([`World::identify`]: its magic, a labelled
//! scroll's or wand's type, a wand's charges), for the time of a reading (`read`; a status that
//! blocks reading blocks it too). It costs nothing else: no mana, no cooldown, no check, and no
//! limit on how often. Refused, with no time, without the ability, for a stack the player does
//! not carry, and for one they already know ("You already know what ... is."). A thing told
//! may train the Intelligence the scroll trains (`StatUse::Identified`). It draws nothing at
//! random but that training.

use crate::ability::Ability;
use crate::content::{ActionKind, StatUse};
use crate::lang::Msg;
use crate::msg;
use crate::world::items::loot::Identified;
use crate::world::{Spent, World};

impl World {
    /// Merchant's eye on inventory stack `item` (see the module docs).
    pub(in crate::world) fn merchants_eye(&mut self, item: Option<usize>) -> Spent {
        if let Err(why) = self.may_use(Ability::MerchantsEye) {
            return self.refuse(why);
        }
        let Some(item) = item else {
            return self.refuse(msg::classes::USE_IT_ON_WHAT);
        };
        let Some(stack) = self.state.player().inventory.get(item) else {
            self.say(msg::classes::CARRY_NO_SUCH_THING);
            return Spent::Nothing;
        };
        if self.lore().knows(stack) {
            let what = self.lore().phrase(&stack.single());
            self.say(Msg::new(msg::classes::ALREADY_KNOW_WHAT).role("what", what));
            return Spent::Nothing;
        }
        let what = self.lore().phrase(&stack.single());
        self.say(Msg::new(msg::classes::LOOK_OVER_MERCHANTS_EYE).role("what", what));
        if matches!(self.identify(item), Identified::Now(_)) {
            self.train_stat(StatUse::Identified);
        }
        Spent::Turn(self.price_of(self.state.player, ActionKind::Read))
    }
}
