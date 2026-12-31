//! A stack's rare fields: the ones most stacks leave empty (its magic, its own parts, a
//! food's age, a wand's charges and rung, a light's mode, its improvements or damage, a unique's scars),
//! kept together in one block behind a pointer, [`Stack`]'s `rare`, which is `None` while every
//! one of them is empty. A plain stack is then its object, its count, and one null pointer: 16
//! bytes, where it was 80.
//!
//! Reads go through [`Stack::rare`] (the empty block while there is none: no allocation);
//! writes through [`Stack::rare_mut`], which makes the block on the first write and drops it once
//! a write leaves every field empty, so no stack holds an empty block and equality sees only the
//! fields (`world/turn/actor_rare.rs` is the same for an actor). A stack saves its block as it
//! holds it: `None`, or the block.

use super::{Charges, LightMode, Stack, Stolen};
use crate::item_parts::ItemPart;
use crate::magic::scars::Scars;
use crate::magic::{Magic, Worked};
use crate::time::GameTime;
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;
use std::ops::{Deref, DerefMut};

/// The rare fields of a [`Stack`] (module docs), each its empty value while it holds no block.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(super) struct Rare {
    pub(super) magic: Option<Box<Magic>>,
    pub(super) parts: Option<Box<[ItemPart]>>,
    pub(super) died: Option<GameTime>,
    pub(super) charges: Option<Charges>,
    pub(super) wand_rung: Option<u8>,
    pub(super) light: LightMode,
    pub(super) worked: Option<Box<Worked>>,
    pub(super) scars: Option<Box<Scars>>,
    /// The goods of the shop it lies in ([`Stack::is_for_sale`]).
    pub(super) for_sale: bool,
    pub(super) stolen: Option<Box<Stolen>>,
}

/// The block every stack without one reads.
static EMPTY: Rare = Rare {
    magic: None,
    parts: None,
    died: None,
    charges: None,
    wand_rung: None,
    light: LightMode::Unlit,
    worked: None,
    scars: None,
    for_sale: false,
    stolen: None,
};

impl Rare {
    fn is_empty(&self) -> bool {
        *self == EMPTY
    }

    /// The block to keep for these fields: none while every one is empty.
    pub(super) fn boxed(self) -> Option<Box<Rare>> {
        (!self.is_empty()).then(|| Box::new(self))
    }
}

/// Reads a stack's saved block, dropping one that holds nothing, so no stack holds an empty one.
pub(super) fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Box<Rare>>, D::Error> {
    Ok(Option::<Rare>::deserialize(d)?.and_then(Rare::boxed))
}

/// Write access to a stack's rare fields ([`Stack::rare_mut`]): it drops the block when it goes
/// out of scope, if the writes left every field empty.
pub(super) struct RareMut<'a>(&'a mut Option<Box<Rare>>);

impl Deref for RareMut<'_> {
    type Target = Rare;

    #[inline]
    fn deref(&self) -> &Rare {
        self.0.as_deref().unwrap_or(&EMPTY)
    }
}

impl DerefMut for RareMut<'_> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Rare {
        self.0.get_or_insert_with(Box::default)
    }
}

impl Drop for RareMut<'_> {
    #[inline]
    fn drop(&mut self) {
        if self.0.as_deref().is_some_and(Rare::is_empty) {
            *self.0 = None;
        }
    }
}

impl Stack {
    /// Its rare fields (module docs): the empty block while it holds none.
    #[inline]
    pub(super) fn rare(&self) -> &Rare {
        self.rare.as_deref().unwrap_or(&EMPTY)
    }

    /// Its rare fields to change: the block is made on the first write through it, and dropped
    /// when the writes leave every field empty (module docs).
    #[inline]
    pub(super) fn rare_mut(&mut self) -> RareMut<'_> {
        RareMut(&mut self.rare)
    }
}

/// As every field, the derived `Debug` of a stack with all of them inline.
impl fmt::Debug for Stack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let r = self.rare();
        f.debug_struct("Stack")
            .field("object", &self.object)
            .field("count", &self.count)
            .field("magic", &r.magic)
            .field("parts", &r.parts)
            .field("died", &r.died)
            .field("charges", &r.charges)
            .field("wand_rung", &r.wand_rung)
            .field("light", &r.light)
            .field("worked", &r.worked)
            .field("scars", &r.scars)
            .field("for_sale", &r.for_sale)
            .field("stolen", &r.stolen)
            .finish()
    }
}
