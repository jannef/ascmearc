//! What an actor carries and what of it it wears ([`Inventory`]), with what everything worn does
//! to it, summed once as it changes (#3369).
//!
//! The stacks, the equipment, and the sum are private: reading goes through `&` (the inventory
//! reads as its stacks, `[Stack]`), and every change goes through the methods below, which fix
//! the equipment's positions and sum what is worn again when the change can alter it. The sum
//! ([`Mods::worn`]) is derived: never saved, hashed, or compared; a loaded inventory is summed
//! once by `World::from_state` ([`Inventory::sum`]), and in debug builds `World::apply` checks
//! after every action that each actor's sum is what a fresh one would be.

use crate::action::Positions;
use crate::content::{Content, SlotId};
use crate::equipment::Equipment;
use crate::magic::Mods;
use crate::object::{self, Stack};
use std::fmt;
use std::ops::Deref;

/// An actor's stacks, lettered `a` on, and what of them it wears and wields.
#[derive(Clone, Default)]
pub struct Inventory {
    stacks: Vec<Stack>,
    equipment: Equipment,
    /// What everything worn does ([`Mods::worn`]); `None` while that is nothing, so a creature
    /// that wears nothing magic keeps no sum.
    worn: Option<Box<Mods>>,
}

/// The sum of nothing worn.
static NOTHING: Mods = Mods::NONE;

impl Inventory {
    /// `stacks`, wearing what `equipment` says, summed.
    pub fn new(stacks: Vec<Stack>, equipment: Equipment, content: &Content) -> Self {
        let mut inventory = Self::unsummed(stacks, equipment);
        inventory.sum(content);
        inventory
    }

    /// `stacks` worn as `equipment`, not yet summed: a save as it reads, before
    /// `World::from_state` sums it with the content ([`Inventory::sum`]).
    pub(crate) fn unsummed(stacks: Vec<Stack>, equipment: Equipment) -> Self {
        Self {
            stacks,
            equipment,
            worn: None,
        }
    }

    /// Its stacks.
    pub fn stacks(&self) -> &[Stack] {
        &self.stacks
    }

    /// What of its stacks is worn and wielded, by slot.
    pub fn equipment(&self) -> &Equipment {
        &self.equipment
    }

    /// What everything worn does: the kept sum.
    pub fn worn(&self) -> &Mods {
        self.worn.as_deref().unwrap_or(&NOTHING)
    }

    /// Whether the kept sum is what a fresh [`Mods::worn`] gives (the debug check after every
    /// action).
    pub(crate) fn summed(&self, content: &Content) -> bool {
        if self.equipment.is_empty() {
            return self.worn.is_none();
        }
        *self.worn() == Mods::worn(&self.stacks, &self.equipment, content)
    }

    /// Sums what is worn afresh.
    pub(crate) fn sum(&mut self, content: &Content) {
        self.worn = if self.equipment.is_empty() {
            None
        } else {
            let mods = Mods::worn(&self.stacks, &self.equipment, content);
            (mods != Mods::NONE).then(|| Box::new(mods))
        };
    }

    /// Puts stack `item` on in `slots` (what [`crate::equipment::slots_taken`] gives).
    pub fn put_on(&mut self, slots: &[SlotId], item: usize, content: &Content) {
        self.equipment.put(slots, item);
        self.sum(content);
    }

    /// Takes stack `item` out of every slot it is in.
    pub fn take_off(&mut self, item: usize, content: &Content) {
        if self.equipment.holds(item) {
            self.equipment.take_off(item);
            self.sum(content);
        }
    }

    /// Adds `stack`: it joins a stack of the same object if it stacks
    /// ([`object::add_to_inventory`]), else goes last. Where it is now.
    pub fn add(&mut self, stack: Stack, content: &Content) -> usize {
        let at = object::add_to_inventory_at(&mut self.stacks, stack, content);
        if self.equipment.holds(at) {
            self.sum(content);
        }
        at
    }

    /// Adds `stack` last, in a place of its own (worn by nothing yet). Where it is.
    pub fn push(&mut self, stack: Stack) -> usize {
        self.stacks.push(stack);
        self.stacks.len() - 1
    }

    /// Removes the stacks `positions` names, in their order: what of them was worn comes off,
    /// and the stacks after them move up a place.
    pub fn remove(&mut self, positions: &Positions, content: &Content) -> Vec<Stack> {
        let worn = positions.iter().any(|i| self.equipment.holds(i));
        let at: Vec<usize> = positions
            .iter()
            .filter(|&i| i < self.stacks.len())
            .collect();
        let mut removed: Vec<Stack> = (at.into_iter().rev())
            .map(|i| self.stacks.remove(i))
            .collect();
        removed.reverse();
        self.equipment.after_removal(positions);
        if worn {
            self.sum(content);
        }
        removed
    }

    /// Removes stack `item` ([`Inventory::remove`] of one).
    pub fn remove_one(&mut self, item: usize, content: &Content) -> Stack {
        let mut gone = self.remove(&Positions::of([item]), content);
        gone.pop().expect("a stack there")
    }

    /// Keeps `kept`: its stacks without those `gone` names, the others in their order, each
    /// changed in place or not (fewer of a stack left behind). What was worn of the gone comes
    /// off, and the rest move up.
    pub fn keep(&mut self, kept: Vec<Stack>, gone: &Positions, content: &Content) {
        debug_assert_eq!(
            kept.len() + gone.len(),
            self.stacks.len(),
            "what is kept and gone"
        );
        self.stacks = kept;
        self.equipment.after_removal(gone);
        self.sum(content);
    }

    /// Takes `count` off stack `item` (all of it, at most), removing the stack when none is
    /// left. Whether it was removed.
    pub fn spend(&mut self, item: usize, count: u32, content: &Content) -> bool {
        let stack = &mut self.stacks[item];
        stack.count = stack.count.saturating_sub(count);
        if stack.count == 0 {
            self.remove(&Positions::of([item]), content);
            true
        } else {
            false
        }
    }

    /// Changes stack `item` in place by `change` (its magic, charges, scars, object, count, ...),
    /// summing again if it is worn.
    pub fn change<R>(
        &mut self,
        item: usize,
        content: &Content,
        change: impl FnOnce(&mut Stack) -> R,
    ) -> R {
        let out = change(&mut self.stacks[item]);
        if self.equipment.holds(item) {
            self.sum(content);
        }
        out
    }

    /// Changes every stack in place by `change`, given its position; sums again after.
    pub fn change_each(&mut self, content: &Content, mut change: impl FnMut(usize, &mut Stack)) {
        for (i, stack) in self.stacks.iter_mut().enumerate() {
            change(i, stack);
        }
        self.sum(content);
    }

    /// Moves its stacks' moments on by `by` ([`Stack::shift`], as a frozen chunk thaws): only
    /// when each died, which nothing worn reads, so the sum stands.
    pub(crate) fn shift(&mut self, by: crate::time::Duration) {
        self.stacks.iter_mut().for_each(|s| s.shift(by));
    }

    /// Puts `stacks` worn as `equipment` in place of everything it has, summed; what it had.
    pub fn replace(
        &mut self,
        stacks: Vec<Stack>,
        equipment: Equipment,
        content: &Content,
    ) -> (Vec<Stack>, Equipment) {
        let old = std::mem::replace(self, Self::new(stacks, equipment, content));
        (old.stacks, old.equipment)
    }
}

/// It reads as its stacks.
impl Deref for Inventory {
    type Target = [Stack];

    fn deref(&self) -> &[Stack] {
        &self.stacks
    }
}

impl<'a> IntoIterator for &'a Inventory {
    type Item = &'a Stack;
    type IntoIter = std::slice::Iter<'a, Stack>;

    fn into_iter(self) -> Self::IntoIter {
        self.stacks.iter()
    }
}

/// Equal when their stacks and equipment are: the sum follows from those.
impl PartialEq for Inventory {
    fn eq(&self, other: &Self) -> bool {
        self.stacks == other.stacks && self.equipment == other.equipment
    }
}

impl Eq for Inventory {}

/// Its stacks and equipment; the sum follows from those.
impl fmt::Debug for Inventory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Inventory")
            .field("stacks", &self.stacks)
            .field("equipment", &self.equipment)
            .finish()
    }
}

/// Test set-up: a test's pack or what it wears put in place outright, summed.
#[cfg(test)]
impl Inventory {
    /// `stacks` in place of its own, the equipment as it was.
    pub(crate) fn set_stacks(&mut self, stacks: Vec<Stack>, content: &Content) {
        self.stacks = stacks;
        self.sum(content);
    }

    /// `equipment` in place of its own.
    pub(crate) fn set_equipment(&mut self, equipment: Equipment, content: &Content) {
        self.equipment = equipment;
        self.sum(content);
    }

    /// The room its list of stacks holds (a load's exact capacity, #3292).
    pub(crate) fn capacity(&self) -> usize {
        self.stacks.capacity()
    }

    /// Its stacks changed by `edit` as a list, the equipment as it was; summed after.
    pub(crate) fn edit_stacks<R>(
        &mut self,
        content: &Content,
        edit: impl FnOnce(&mut Vec<Stack>) -> R,
    ) -> R {
        let out = edit(&mut self.stacks);
        self.sum(content);
        out
    }
}

#[cfg(test)]
#[path = "inventory_tests.rs"]
mod tests;
