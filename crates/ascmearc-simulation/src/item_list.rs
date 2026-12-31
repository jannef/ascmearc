//! Which stacks each item list offers: the eligibility of the lists an action or ability chooses
//! a stack from, on the perception side, so the screens and the rules share one answer.
//! An ability that asks for a stack names its list ([`crate::ability::Aim::Item`]); the app's
//! item-list screens read their rows from here.
//!
//! The rules still refuse what they refuse (a worn stack, a protected one); a list
//! leaves out only what its rules always refuse.

use crate::magic::rework::Rework;
use crate::object::Stack;
use crate::perception::PerceptionView;
use crate::world;

/// A list of stacks to choose one from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemList {
    /// The throwing weapons and flasks carried (the throw list).
    Throw,
    /// Food and potions: lying here first, then carried.
    Eat,
    /// The scrolls and grimoires carried.
    Read,
    /// The stacks carried whose kind is not known (the scroll of identify, the Identify spell,
    /// Merchant's eye).
    Identify,
    /// The loose gems carried that may be cut (Jewelcraft's Cut).
    Cut,
    /// The scrolls carried of a type not yet identified (Decipher).
    Decipher,
    /// What a scroll of this work would change (`world/magic/rework.rs`).
    Rework(Rework),
    /// What fits a kept beast's neck, or, beside an escort, anything it could put on (Give).
    Give,
}

impl PerceptionView<'_> {
    /// The stacks on the player's cell that are not a shop's goods for sale: what may be picked up.
    pub fn own_pile(&self) -> Vec<usize> {
        let here = self.viewer();
        let own = |(_, s): &(usize, &Stack)| self.price_tag(here, s).is_none();
        let pile = self.objects(here).iter().enumerate();
        pile.filter(own).map(|(i, _)| i).collect()
    }

    /// The positions of the stacks the player carries that `list` offers, in inventory order.
    pub fn item_choices(&self, list: ItemList) -> Vec<usize> {
        let pack = self.inventory();
        (0..pack.len())
            .filter(|&i| self.offers(list, i, &pack[i]))
            .collect()
    }

    /// The positions of the stacks lying on the player's cell that `list` offers: food, potions,
    /// and crystals for the eat list (it asks about the floor first), but a shop's goods; none for
    /// any other.
    pub fn floor_choices(&self, list: ItemList) -> Vec<usize> {
        let pile = self.objects(self.viewer());
        match list {
            ItemList::Eat => {
                let edible = |&i: &usize| self.edible(&pile[i]);
                self.own_pile().into_iter().filter(edible).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Whether `list` offers `stack`, carried at inventory position `i`.
    fn offers(&self, list: ItemList, i: usize, stack: &Stack) -> bool {
        let content = self.content();
        let def = content.object(stack.object);
        match list {
            ItemList::Throw => self.is_throwing_weapon(i),
            ItemList::Eat => self.edible(stack),
            ItemList::Read => def.read.is_some() || def.grimoire.is_some(),
            ItemList::Identify => !self.lore().knows(stack),
            ItemList::Cut => world::cuttable(content, stack),
            ItemList::Decipher => world::undeciphered(content, &self.lore(), stack),
            ItemList::Rework(work) => self.takes_work(stack, work),
            ItemList::Give => {
                world::fits_neck(content, stack)
                    || (self.escort_beside() && world::fits_escort(content, stack))
            }
        }
    }

    /// What may be consumed: food and potions (drunk from the eat list).
    fn edible(&self, stack: &Stack) -> bool {
        let def = self.content().object(stack.object);
        def.food.is_some() || def.drink.is_some()
    }
}
