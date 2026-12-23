//! The one reading of what the magic of an actor's things does to it and to what it does with them:
//! no rule asks a stack an actor holds for its affixes, its unique, or its power by itself.
//! [`Actor::mods`] is the sum of what it wears; a stack's own is asked here. (What a thing is, its
//! name, its worth, and its description are the stack's.)

use crate::content::{Content, Power, UniqueDef};
use crate::magic::Mods;
use crate::object::Stack;
use crate::world::Actor;

impl Actor {
    /// What inventory stack `item` does as the unique it is, if it is one.
    pub fn unique_at<'c>(&self, item: usize, content: &'c Content) -> Option<&'c UniqueDef> {
        self.inventory.get(item)?.unique(content)
    }

    /// The power of the unique that inventory stack `item` is, if it is one with a power.
    pub fn power_at<'c>(&self, item: usize, content: &'c Content) -> Option<&'c Power> {
        self.unique_at(item, content)?.power.as_ref()
    }

    /// The unique items it wears or wields, in equipment order.
    #[inline]
    pub fn worn_uniques<'c>(
        &'c self,
        content: &'c Content,
    ) -> impl Iterator<Item = &'c UniqueDef> + 'c {
        (self.equipment().items()).filter_map(move |(_, item)| self.unique_at(item, content))
    }

    /// The powers of the unique items it wears or wields (a power works while its item is worn or
    /// wielded), in equipment order.
    pub fn worn_powers<'c>(&'c self, content: &'c Content) -> impl Iterator<Item = &'c Power> + 'c {
        self.worn_uniques(content).filter_map(|u| u.power.as_ref())
    }

    /// What its `stack` does to itself and to the attacks made with it ([`Mods::local`]).
    pub(crate) fn local(&self, stack: &Stack, content: &Content) -> Mods {
        Mods::local(stack, content)
    }

    /// The Protection its `stack` gives while worn ([`Stack::protection`]).
    pub(in crate::world) fn piece_protection(&self, stack: &Stack, content: &Content) -> i32 {
        stack.protection(content)
    }
}
