//! What an actor wears and wields does to it ([`Mods::worn`]), summed once and kept (#3369: it
//! was summed afresh on each of some two million reads in a walk).
//!
//! The sum reads exactly three things: which inventory stacks the equipment holds, those stacks
//! (their object, magic, and scars), and the content. The kept sum lives with the inventory
//! ([`crate::object::Inventory`]), which drops it on every write, to the list or to a stack in
//! it; and it is kept with the equipment and the content (by address) it was summed for, so a
//! read with other equipment or another content sums afresh (and keeps nothing: it is kept again
//! after the next write to the inventory). A read takes no lock and counts no reference: the kept
//! sum is set once and only a write, through `&mut`, drops it.
//!
//! Nothing else goes into the sum: not talents, statuses, forms (a form that sheds or keeps the
//! gear changes the equipment and the inventory), nor what the player knows of an item (an
//! unidentified item's effects count all the same). It is derived: never saved, hashed, compared,
//! or copied, and outcomes never depend on it. Debug builds check after every action that every
//! kept sum is what a fresh one would be (`World::apply`).

use super::Mods;
use crate::content::Content;
use crate::equipment::Equipment;
use crate::object::Stack;
use std::borrow::Cow;
use std::sync::{LazyLock, OnceLock};

/// Nothing worn does anything.
static NOTHING: LazyLock<Mods> = LazyLock::new(Mods::default);

/// The kept sum and what it was summed for (module docs): empty until the first read after a
/// write.
#[derive(Default)]
pub(crate) struct WornCache(OnceLock<Box<Kept>>);

struct Kept {
    /// The content summed with, by address.
    content: usize,
    /// The equipment summed for.
    equipment: Equipment,
    mods: Mods,
}

/// A copy keeps nothing: it sums on its first read.
impl Clone for WornCache {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl WornCache {
    /// What the stacks of `items` that `equipment` holds do to whoever wears them: the kept sum
    /// while it was summed for `equipment` and `content`, else a fresh one (kept, if nothing is).
    pub(crate) fn get<'a>(
        &'a self,
        items: &[Stack],
        equipment: &Equipment,
        content: &Content,
    ) -> Cow<'a, Mods> {
        if equipment.is_empty() {
            return Cow::Borrowed(&NOTHING);
        }
        let address = std::ptr::from_ref(content) as usize;
        let kept = self.0.get_or_init(|| {
            Box::new(Kept {
                content: address,
                equipment: equipment.clone(),
                mods: Mods::worn(items, equipment, content),
            })
        });
        if kept.content == address && kept.equipment == *equipment {
            Cow::Borrowed(&kept.mods)
        } else {
            Cow::Owned(Mods::worn(items, equipment, content))
        }
    }

    /// Whether the kept sum, if it would be read, is what a fresh one is (the debug check).
    pub(crate) fn is_fresh(
        &self,
        items: &[Stack],
        equipment: &Equipment,
        content: &Content,
    ) -> bool {
        let address = std::ptr::from_ref(content) as usize;
        self.0.get().is_none_or(|k| {
            (k.content, &k.equipment) != (address, equipment)
                || k.mods == Mods::worn(items, equipment, content)
        })
    }
}
