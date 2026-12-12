//! An actor's inventory: its stacks, and what those it wears do to it, kept
//! (`magic/worn.rs`).
//!
//! [`Inventory`] reads and writes as the `Vec<Stack>` it holds ([`std::ops::Deref`] and
//! [`std::ops::DerefMut`]). Every write through it, of the list or of a stack in it, first drops
//! the kept sum, so the sum is never older than the stacks. The kept sum is derived: never
//! saved, hashed, compared, copied, or shown, and it decides nothing in the rules.

use super::Stack;
use crate::content::Content;
use crate::equipment::Equipment;
use crate::magic::Mods;
use crate::magic::worn::WornCache;
use std::borrow::Cow;

/// What an actor carries, lettered `a` on, and the kept sum of what it wears (module docs).
#[derive(Clone, Default)]
pub struct Inventory {
    items: Vec<Stack>,
    worn: WornCache,
}

impl Inventory {
    /// What the stacks in it that `equipment` holds do to whoever wears them
    /// ([`Mods::worn`]): summed on the first read after a write, and kept (`magic/worn.rs`).
    pub(crate) fn worn(&self, equipment: &Equipment, content: &Content) -> Cow<'_, Mods> {
        self.worn.get(&self.items, equipment, content)
    }

    /// Whether the sum it keeps, if it would be read, is what a fresh one is (checked after every
    /// action in debug builds).
    pub(crate) fn worn_is_fresh(&self, equipment: &Equipment, content: &Content) -> bool {
        self.worn.is_fresh(&self.items, equipment, content)
    }

    /// Its stacks, owned.
    pub fn into_vec(self) -> Vec<Stack> {
        self.items
    }
}

impl From<Vec<Stack>> for Inventory {
    fn from(items: Vec<Stack>) -> Self {
        Self {
            items,
            worn: WornCache::default(),
        }
    }
}

impl std::ops::Deref for Inventory {
    type Target = Vec<Stack>;

    fn deref(&self) -> &Vec<Stack> {
        &self.items
    }
}

/// Every write goes through here, so every write drops the kept sum.
impl std::ops::DerefMut for Inventory {
    fn deref_mut(&mut self) -> &mut Vec<Stack> {
        self.worn = WornCache::default();
        &mut self.items
    }
}

impl PartialEq for Inventory {
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items
    }
}

impl Eq for Inventory {}

/// As the list it holds.
impl std::fmt::Debug for Inventory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.items.fmt(f)
    }
}

impl<'a> IntoIterator for &'a Inventory {
    type Item = &'a Stack;
    type IntoIter = std::slice::Iter<'a, Stack>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl<'a> IntoIterator for &'a mut Inventory {
    type Item = &'a mut Stack;
    type IntoIter = std::slice::IterMut<'a, Stack>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl IntoIterator for Inventory {
    type Item = Stack;
    type IntoIter = std::vec::IntoIter<Stack>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

impl FromIterator<Stack> for Inventory {
    fn from_iter<I: IntoIterator<Item = Stack>>(iter: I) -> Self {
        Self::from(iter.into_iter().collect::<Vec<_>>())
    }
}

impl serde::Serialize for Inventory {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.items.serialize(s)
    }
}

impl<'de> serde::Deserialize<'de> for Inventory {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Vec::<Stack>::deserialize(d).map(Self::from)
    }
}
