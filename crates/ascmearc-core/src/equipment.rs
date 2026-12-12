//! Equipment: what an actor wears and wields.
//!
//! Equipped things stay in the actor's inventory (they keep their positions and still
//! count toward its weight); [`Equipment`] records which inventory stack is in which slot
//! (`data/slots.toml`, [`crate::content::SlotDef`]). A two-handed object is in every hand slot at
//! once. Combat reads it (`Actor::weapon`, `launcher`, `defence`).

use crate::action::Positions;
use crate::content::{Content, ObjectId, SlotId};
use crate::lang::{Arg, Msg};
use crate::object::Stack;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;

/// Which inventory stack is in each slot that holds something, by slot: a list kept in slot
/// order, behind one pointer (#3354, #3369: 8 bytes, so the inventory can keep the sum of what it
/// does beside it, `magic/worn.rs`), so an actor that wears nothing holds no allocation. It saves
/// as the map by slot it stands for, the bytes a `BTreeMap<SlotId, usize>` writes.
#[derive(Clone, Default, PartialEq, Eq)]
#[expect(
    clippy::box_collection,
    reason = "one thin pointer, 8 bytes on every actor, where a list is 24 and a boxed slice 16"
)]
pub struct Equipment(Option<Box<Vec<(SlotId, u16)>>>);

impl Equipment {
    /// Equipment of `slots` (in slot order).
    fn of(slots: Vec<(SlotId, u16)>) -> Self {
        Self((!slots.is_empty()).then(|| Box::new(slots)))
    }

    fn slots(&self) -> &[(SlotId, u16)] {
        self.0.as_deref().map_or(&[], Vec::as_slice)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// The inventory position of what is in `slot`.
    pub fn get(&self, slot: SlotId) -> Option<usize> {
        let slots = self.slots();
        let at = slots.binary_search_by_key(&slot, |&(s, _)| s).ok()?;
        Some(usize::from(slots[at].1))
    }

    /// Every slot that holds something, in display order, with the inventory position there.
    pub fn iter(&self) -> impl Iterator<Item = (SlotId, usize)> + '_ {
        self.slots().iter().map(|&(s, i)| (s, usize::from(i)))
    }

    /// Each equipped inventory stack once, with the first slot it is in, in display order.
    /// Built on the fly: an entry is skipped when an earlier slot holds the same stack.
    pub fn items(&self) -> impl Iterator<Item = (SlotId, usize)> + '_ {
        (self.iter().enumerate())
            .filter(|&(n, (_, item))| !self.iter().take(n).any(|(_, i)| i == item))
            .map(|(_, entry)| entry)
    }

    /// The slots inventory stack `item` is in (two for a two-handed object), in display order.
    pub fn slots_of(&self, item: usize) -> Vec<SlotId> {
        self.iter()
            .filter(|&(_, i)| i == item)
            .map(|(s, _)| s)
            .collect()
    }

    /// Whether inventory stack `item` is worn or wielded.
    pub fn holds(&self, item: usize) -> bool {
        self.iter().any(|(_, i)| i == item)
    }

    /// Puts inventory stack `item` in `slots` (what [`slots_taken`] gives).
    pub(crate) fn put(&mut self, slots: &[SlotId], item: usize) {
        let item = position(item);
        let mut list = self.slots().to_vec();
        for &slot in slots {
            match list.binary_search_by_key(&slot, |&(s, _)| s) {
                Ok(at) => list[at].1 = item,
                Err(at) => list.insert(at, (slot, item)),
            }
        }
        *self = Self::of(list);
    }

    /// Takes inventory stack `item` out of every slot it is in.
    pub(crate) fn take_off(&mut self, item: usize) {
        if self.holds(item) {
            *self = Self::of(self.iter().filter(|&(_, i)| i != item).map(entry).collect());
        }
    }

    /// Follows the inventory losing the stacks `removed` names: those come off, and the stacks
    /// after them move up a place.
    pub(crate) fn after_removal(&mut self, removed: &Positions) {
        if self.is_empty() {
            return;
        }
        *self = Self::of(
            (self.iter())
                .filter(|&(_, i)| !removed.contains(i))
                .map(|(s, i)| entry((s, i - removed.iter().filter(|&r| r < i).count())))
                .collect(),
        );
    }

    /// Whether everything equipped is in `inventory` and in the slots it takes (a guard for
    /// saves and spawn data).
    pub(crate) fn is_valid_for(&self, inventory: &[Stack], content: &Content) -> bool {
        self.items().all(|(_, item)| {
            let Some(stack) = inventory.get(item) else {
                return false;
            };
            let slots = self.slots_of(item);
            slots
                .iter()
                .all(|s| usize::from(s.0) < content.slots().len())
                && slots
                    .iter()
                    .find(|&&s| content.fits(stack.object, s))
                    .is_some_and(|&s| slots == slots_taken(content, stack.object, s))
        })
    }
}

/// An inventory position as kept: no actor carries 65 536 stacks.
fn position(item: usize) -> u16 {
    u16::try_from(item).expect("an inventory position fits 16 bits")
}

fn entry((slot, item): (SlotId, usize)) -> (SlotId, u16) {
    (slot, position(item))
}

/// As the map by slot it stands for (the derived `Debug` of a `BTreeMap<SlotId, usize>` inside).
impl fmt::Debug for Equipment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        struct Map<'a>(&'a Equipment);
        impl fmt::Debug for Map<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_map().entries(self.0.iter()).finish()
            }
        }
        f.debug_tuple("Equipment").field(&Map(self)).finish()
    }
}

/// Saved as the map by slot it stands for: the bytes a `BTreeMap<SlotId, usize>` writes.
impl Serialize for Equipment {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(self.iter())
    }
}

impl<'de> Deserialize<'de> for Equipment {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let map = BTreeMap::<SlotId, usize>::deserialize(d)?;
        (map.into_iter())
            .map(|(s, i)| Ok((s, u16::try_from(i).map_err(serde::de::Error::custom)?)))
            .collect::<Result<_, D::Error>>()
            .map(Equipment::of)
    }
}

/// The slots `object` takes when it is put in `slot`: every hand slot for a two-handed object,
/// else just `slot`.
pub fn slots_taken(content: &Content, object: ObjectId, slot: SlotId) -> Vec<SlotId> {
    if content.object(object).two_handed && content.slot(slot).hand {
        content.hand_slots().collect()
    } else {
        vec![slot]
    }
}

/// The first slot `object` fits that is free (every hand free, for a two-handed object), in
/// display order: where it goes when nobody says which slot (creatures' spawn data, a starting
/// kit). Never a class's own slot (the aristocrat's extra rings) nor a grown one (a third hand):
/// nobody is put there unasked.
pub fn free_slot(content: &Content, equipment: &Equipment, object: ObjectId) -> Option<SlotId> {
    // Only where it belongs: not the missile weapon slot that takes any weapon too; its own
    // `slot` first, so a shield goes to the off hand before the main hand it fits too.
    let own = |s: SlotId| content.object(object).slot.as_ref() == Some(&content.slot(s).fits);
    let free = |&s: &SlotId| {
        let taken = slots_taken(content, object, s);
        taken.iter().all(|&t| equipment.get(t).is_none())
    };
    let fitting = || {
        (content.slot_ids())
            .map(|(id, _)| id)
            .filter(|&s| content.slot(s).belongs_to(None) && content.fits_properly(object, s))
    };
    (fitting().filter(|&s| own(s)).find(free)).or_else(|| fitting().find(free))
}

/// What the inventory says of stack `item`, without parentheses: the mark of the slot it is in
/// ("being worn", "wielded", the data's text), or for a two-handed object a `words.in_both_hands`
/// message ("wielded in both hands"); `None` if it is not equipped.
pub fn mark(content: &Content, equipment: &Equipment, item: usize) -> Option<Arg> {
    let slots = equipment.slots_of(item);
    let first = content.slot(*slots.first()?);
    let mark = Arg::said(crate::content::data_line::slot_mark(&first.id));
    Some(if slots.len() > 1 {
        Msg::new(crate::msg::words::IN_BOTH_HANDS)
            .role("mark", mark)
            .into()
    } else {
        mark
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> Content {
        Content::builtin().expect("built-in content")
    }

    /// What an actor wears is one boxed list of slots and positions, empty for most creatures
    /// (#3354): 8 bytes inline (#3369) and no allocation while nothing is worn.
    #[test]
    fn equipment_is_one_boxed_list() {
        assert!(std::mem::size_of::<Equipment>() <= 8);
    }

    /// What is worn saves and prints as the map by slot it stands for, and reads back.
    #[test]
    fn equipment_saves_as_a_map_by_slot() {
        let mut e = Equipment::default();
        e.put(&[SlotId(5), SlotId(1)], 3);
        e.put(&[SlotId(2)], 0);
        let map = BTreeMap::from([(SlotId(1), 3usize), (SlotId(2), 0), (SlotId(5), 3)]);
        assert_eq!(e.iter().collect::<BTreeMap<_, _>>(), map);
        let bytes = postcard::to_allocvec(&e).expect("writes");
        assert_eq!(bytes, postcard::to_allocvec(&map).expect("writes"));
        assert_eq!(postcard::from_bytes::<Equipment>(&bytes).expect("reads"), e);
        let json = serde_json::to_string(&e).expect("writes");
        assert_eq!(json, serde_json::to_string(&map).expect("writes"));
        assert_eq!(format!("{e:?}"), format!("Equipment({map:?})"));
        e.take_off(3);
        assert_eq!(e.iter().collect::<Vec<_>>(), [(SlotId(2), 0)]);
    }

    fn slot(c: &Content, id: &str) -> SlotId {
        c.slot_id(id).unwrap_or_else(|| panic!("slot {id}"))
    }

    fn object(c: &Content, id: &str) -> ObjectId {
        c.object_id(id).unwrap_or_else(|| panic!("object {id}"))
    }

    #[test]
    fn objects_fit_their_slots_and_rings_fit_either_hand() {
        let c = content();
        assert!(c.fits(object(&c, "leather_jerkin"), slot(&c, "body")));
        assert!(!c.fits(object(&c, "leather_jerkin"), slot(&c, "head")));
        let ring = object(&c, "silver_ring");
        assert!(c.fits(ring, slot(&c, "left_ring")) && c.fits(ring, slot(&c, "right_ring")));
        assert!(!c.fits(object(&c, "apple"), slot(&c, "main_hand")));
        // The slots come in ADOM's order, lettered a to m (an aristocrat's extra rings aside).
        let names: Vec<&str> = (c.slots_for(None)).map(|(_, s)| s.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Head",
                "Neck",
                "Body",
                "Cloak",
                "Main hand",
                "Off hand",
                "Hands",
                "Left ring",
                "Right ring",
                "Feet",
                "Missile weapon",
                "Missiles",
                "Tool"
            ]
        );
        // A second ring goes on the other hand.
        let mut worn = Equipment::default();
        worn.put(&[slot(&c, "left_ring")], 0);
        assert_eq!(free_slot(&c, &worn, ring), Some(slot(&c, "right_ring")));
        worn.put(&[slot(&c, "right_ring")], 1);
        assert_eq!(free_slot(&c, &worn, ring), None);
    }

    #[test]
    fn two_handed_objects_take_both_hands() {
        let c = content();
        let staff = object(&c, "quarterstaff");
        let (main, off) = (slot(&c, "main_hand"), slot(&c, "off_hand"));
        assert_eq!(slots_taken(&c, staff, main), [main, off]);
        assert_eq!(slots_taken(&c, object(&c, "spear"), main), [main]);
        let mut held = Equipment::default();
        held.put(&[off], 0);
        assert_eq!(free_slot(&c, &held, staff), None, "the off hand is taken");
        let mut held = Equipment::default();
        held.put(&slots_taken(&c, staff, main), 2);
        assert_eq!(held.slots_of(2), [main, off]);
        assert_eq!(held.items().collect::<Vec<_>>(), [(main, 2)]);
        let english = |m: Arg| c.english_word(m, "bare");
        assert_eq!(
            mark(&c, &held, 2).map(english).as_deref(),
            Some("wielded in both hands")
        );
        assert_eq!(mark(&c, &held, 0), None);
        held.take_off(2);
        assert!(held.is_empty());
    }

    #[test]
    fn launchers_shoot_their_kind_of_ammunition() {
        let c = content();
        let bow = object(&c, "short_bow");
        assert!(c.fires(bow, object(&c, "arrow")));
        assert!(!c.fires(bow, object(&c, "rock")));
        assert!(!c.fires(object(&c, "arrow"), object(&c, "arrow")));
        assert!(c.fits(bow, slot(&c, "missile_weapon")));
        assert!(c.fits(object(&c, "arrow"), slot(&c, "missiles")));
    }

    #[test]
    fn removing_stacks_moves_the_positions_up() {
        let c = content();
        let (head, body, feet) = (slot(&c, "head"), slot(&c, "body"), slot(&c, "feet"));
        let mut worn = Equipment::default();
        worn.put(&[head], 1);
        worn.put(&[body], 3);
        worn.put(&[feet], 4);
        worn.after_removal(&Positions::of([0, 3]));
        assert_eq!(worn.iter().collect::<Vec<_>>(), [(head, 0), (feet, 2)]);
        // Past the 26th stack too.
        worn.put(&[body], 300);
        worn.after_removal(&Positions::of([1, 26, 299]));
        assert_eq!(worn.get(body), Some(297));
    }

    #[test]
    fn equipment_serializes_by_slot_and_validates() {
        let c = content();
        let jerkin = Stack::one(object(&c, "leather_jerkin"));
        let mut worn = Equipment::default();
        worn.put(&[slot(&c, "body")], 0);
        let text = serde_json::to_string(&worn).expect("serializes");
        let back: Equipment = serde_json::from_str(&text).expect("deserializes");
        assert_eq!(back, worn);
        assert!(worn.is_valid_for(std::slice::from_ref(&jerkin), &c));
        assert!(!worn.is_valid_for(&[], &c), "nothing to wear");
        let mut wrong = Equipment::default();
        wrong.put(&[slot(&c, "head")], 0);
        assert!(!wrong.is_valid_for(&[jerkin], &c), "a jerkin on the head");
        let staff = Stack::one(object(&c, "quarterstaff"));
        let mut one_hand = Equipment::default();
        one_hand.put(&[slot(&c, "main_hand")], 0);
        assert!(!one_hand.is_valid_for(&[staff], &c), "a staff needs both");
    }
}
