//! Curses (spec/11-magic.md "Curses", docs/dev/items.md "Curses"): an item with a
//! cursed affix ([`crate::content::AffixDef::cursed`]), once worn or wielded, will not come
//! off.
//!
//! - **Bound**: a worn or wielded cursed item ([`World::bound`]) is not taken off, swapped out,
//!   moved to another slot, dropped, sold, given away, or knocked from the hand. Each refusal
//!   says "Your long sword will not come off." and takes no time.
//! - **Wed**: the weapon in the main hand of one wed to the blade ([`World::wed_to`]) is bound the
//!   same way, cursed or not. No price, prayer, or thief takes it, nothing harms it, and nothing is
//!   worked on it.
//! - **Shown**: putting one on (or trying to throw one) shows its curse at once
//!   ([`crate::object::Stack::show_curse`]): the player knows it is cursed, though not which
//!   affix is the curse, nor its other affixes, until it is identified.
//! - **Thrown**: a cursed weapon is never thrown: it leaps into the main hand and binds there,
//!   whatever held that hand going back to the pack (equipped things are in the pack already, so
//!   nothing falls), for the throw's time. With a bound thing in the main hand already (itself or
//!   another), the throw fails, taking no time.
//! - **Released**: a temple's `decurse` service ([`World::decurse`], `world/people/service.rs`)
//!   takes every bound thing off and lays it at the player's feet, paid per such thing. The items
//!   stay cursed: put on again, they bind again.

use super::carry::split;
use super::equip::take_off_line;
use crate::action::Positions;
use crate::content::SlotId;
use crate::equipment;
use crate::lang::Msg;
use crate::msg;
use crate::world::{Spent, World};

impl World {
    /// Whether the player's inventory stack `item` is worn or wielded and cursed, or they are wed
    /// to it: it will not come off.
    pub(in crate::world) fn bound(&self, item: usize) -> bool {
        let me = self.state.player();
        self.wed_to(item)
            || me.equipment().holds(item)
                && (me.inventory.get(item)).is_some_and(|s| s.is_cursed(&self.content))
    }

    /// Whether the player is wed to their inventory stack `item` (Wed to the blade): the weapon in
    /// their main hand.
    pub(in crate::world) fn wed_to(&self, item: usize) -> bool {
        let me = self.state.player();
        me.talent_mods(&self.content).offence.wed_kills.is_some()
            && me.main_weapon(&self.content) == Some(item)
    }

    /// Says of each bound one of the player's stacks `items` that it will not come off; whether
    /// any was.
    pub(in crate::world) fn refuse_bound(
        &mut self,
        items: impl IntoIterator<Item = usize>,
    ) -> bool {
        let mut bound: Vec<usize> = items.into_iter().filter(|&i| self.bound(i)).collect();
        bound.dedup();
        for &item in &bound {
            let what = (self
                .lore()
                .title_phrase(&self.state.player().inventory[item]))
            .owned_by(self.you());
            self.say(Msg::new(msg::items::WILL_NOT_COME_OFF).role("what", what));
        }
        !bound.is_empty()
    }

    /// `chosen` less the stacks that are bound, each said to stay (a drop or a sale).
    pub(in crate::world) fn leave_bound_on(&mut self, chosen: &Positions) -> Positions {
        let bound: Vec<usize> = chosen.iter().filter(|&i| self.bound(i)).collect();
        self.refuse_bound(bound.iter().copied());
        Positions::of(chosen.iter().filter(|i| !bound.contains(i)))
    }

    /// The player has just put on their stack `item`: if it is cursed, the curse shows itself
    /// and binds it, said unless `quiet`.
    pub(in crate::world) fn bind_if_cursed(&mut self, item: usize, quiet: bool) {
        let content = self.content.clone();
        if item >= self.state.player().inventory.len() {
            return;
        }
        let shown = (self.player_mut().edit(&content).inventory)
            .change(item, &content, |s| s.show_curse(&content));
        if shown && !quiet {
            self.say(msg::items::IT_IS_CURSED);
        }
    }

    /// The player tries to throw their stack `item`, a cursed thing that fits the main hand (the
    /// module docs): it leaps into the main hand for `price`, or the throw fails for nothing
    /// while a bound thing holds that hand.
    pub(in crate::world) fn throw_cursed(&mut self, item: usize, price: i64) -> Spent {
        let content = self.content.clone();
        let Some(main) = content.hand_slots().next() else {
            return Spent::Nothing;
        };
        let me = self.state.player();
        let object = me.inventory[item].object;
        let title = self.lore().title_phrase(&me.inventory[item]);
        let taken: Vec<SlotId> = equipment::slots_taken(&content, object, main);
        let mut held: Vec<usize> = (taken.iter())
            .filter_map(|&s| me.equipment().get(s))
            .collect();
        held.dedup();
        self.bind_if_cursed(item, true);
        if held.contains(&item) && self.bound(item) {
            self.say(Msg::new(msg::items::WILL_NOT_LEAVE_HAND).role("what", title));
            return Spent::NoTime;
        }
        if let Some(&other) = held.iter().find(|&&i| self.bound(i)) {
            let other = (self
                .lore()
                .title_phrase(&self.state.player().inventory[other]))
            .owned_by(self.you());
            self.say(
                Msg::new(msg::items::HOLDS_YOUR_HAND)
                    .role("what", title)
                    .role("other", other),
            );
            return Spent::NoTime;
        }
        // What held the hand goes back to the pack (it is there already); then the thing itself,
        // out of any other slot it is in, into the hand.
        for &i in &held {
            let action = content
                .slot(self.state.player().equipment().slots_of(i)[0])
                .action;
            let what = self.lore().phrase(&self.state.player().inventory[i]);
            self.say(take_off_line(action, what));
        }
        let mut player = self.player_mut().edit(&content);
        for i in held {
            player.inventory.take_off(i, &content);
        }
        player.inventory.take_off(item, &content);
        player.inventory.put_on(&taken, item, &content);
        drop(player);
        self.say(Msg::new(msg::items::TWISTS_IN_GRIP).role("what", title));
        Spent::Turn(price)
    }

    /// How many bound things the player wears and wields (a two-handed one once): what a `decurse`
    /// service is paid for.
    pub fn cursed_worn(&self) -> u32 {
        let me = self.state.player();
        let held = (me.equipment().items()).filter(|&(_, i)| self.bound(i) && !self.wed_to(i));
        u32::try_from(held.count()).unwrap_or(u32::MAX)
    }

    /// A temple's `decurse` (the module docs): every bound thing comes off and falls at the
    /// player's feet, still cursed, each said.
    pub(in crate::world) fn decurse(&mut self) {
        let content = self.content.clone();
        let me = self.state.player();
        let bound = Positions::of(
            (me.equipment().items())
                .map(|(_, i)| i)
                .filter(|&i| self.bound(i) && !self.wed_to(i)),
        );
        if bound.is_empty() {
            return;
        }
        let inventory = me.inventory.clone();
        for i in bound.iter() {
            let what = self.lore().title_phrase(&inventory[i]).owned_by(self.you());
            self.say(Msg::new(msg::items::CURSE_LETS_GO).role("what", what));
        }
        self.say(msg::items::FALLS_AT_FEET);
        let (released, kept) = split(&inventory, &bound);
        self.edit_player().inventory.keep(kept, &bound, &content);
        self.fall(self.player_pos(), &released);
        // Hit points and mana within what is left without them.
        let id = self.state.player;
        self.keep_hp_within_max(id);
        let me = self.player_mut();
        let max_mana = me.max_mana();
        me.mana = me.mana.min(max_mana);
    }
}
