//! The kept sum of what an actor wears (`worn.rs`, #3369): read twice, it is summed once; and
//! after each change of each thing it is summed from, it is what a fresh sum is.
//!
//! The things it is summed from ([`Mods::worn`]): which stacks the equipment holds (put on, taken
//! off, a stack removed before or at a worn one, the equipment replaced), the worn stacks
//! themselves (their magic, their object, their scars, a stack replaced, the inventory replaced),
//! and the content. Each test changes one of them after a read has kept a sum, and checks the next
//! read against a fresh [`Mods::worn`]; where the change changes the sum, it says so too, so the
//! test cannot pass on a sum that never changes.

use super::{Affix, Magic, Mods, Rarity};
use crate::content::{Content, ObjectId, SlotId};
use crate::equipment::Equipment;
use crate::magic::scars::Scar;
use crate::object::{Inventory, Stack};
use crate::world::Actor;
use std::sync::Arc;

fn content() -> Arc<Content> {
    crate::test_support::UNEXPLODED.clone()
}

fn object(c: &Content, id: &str) -> ObjectId {
    c.object_id(id).unwrap_or_else(|| panic!("object {id}"))
}

fn slot(c: &Content, id: &str) -> SlotId {
    c.slot_id(id).unwrap_or_else(|| panic!("slot {id}"))
}

fn magic(affixes: &[(&str, u8, i32)]) -> Magic {
    Magic {
        rarity: Rarity::Magic,
        level: 1,
        affixes: (affixes.iter())
            .map(|(id, tier, value)| Affix {
                id: (*id).into(),
                tier: *tier,
                value: *value,
            })
            .collect(),
        name: None,
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    }
}

/// A magic item of `object` with `affixes` (id, tier, value).
fn item(c: &Content, id: &str, affixes: &[(&str, u8, i32)]) -> Stack {
    let magic = magic(affixes);
    (magic.check(c.object(object(c, id)), c)).expect("a valid item");
    Stack::with_magic(object(c, id), 1, magic)
}

/// An actor carrying a ring of Deflection (a), plain boots (b), and gloves of Dodge (c), the ring
/// on its left hand and the gloves on its hands; the boots are carried, not worn.
fn wearer(c: &Content) -> Actor {
    let mut actor = crate::test_support::world("arena").state().player().clone();
    actor.inventory = Inventory::from(vec![
        item(c, "iron_ring", &[("shimmering", 2, 2)]),
        Stack::one(object(c, "leather_boots")),
        item(c, "leather_gloves", &[("nimble", 1, 1)]),
    ]);
    actor.equipment = Equipment::default();
    actor.equipment.put(&[slot(c, "left_ring")], 0);
    actor.equipment.put(&[slot(c, "hands")], 2);
    actor
}

fn fresh(actor: &Actor, c: &Content) -> Mods {
    Mods::worn(&actor.inventory, &actor.equipment, c)
}

/// Reads the sum (so one is kept), lets `change` change the actor, and checks the next read
/// against a fresh sum; `changes` says whether the change changes the sum.
fn after(change: impl FnOnce(&mut Actor, &Content), changes: bool) {
    let c = content();
    let mut actor = wearer(&c);
    let before = actor.mods(&c).into_owned();
    assert_eq!(before, fresh(&actor, &c), "the first read");
    change(&mut actor, &c);
    let now = fresh(&actor, &c);
    assert_eq!(*actor.mods(&c), now, "the read after the change");
    assert_eq!(now != before, changes, "whether the change changes the sum");
    assert!(actor.mods_are_fresh(&c));
}

#[test]
fn two_reads_share_one_sum() {
    let c = content();
    let actor = wearer(&c);
    let (first, second) = (actor.mods(&c), actor.mods(&c));
    assert!(std::ptr::eq(&*first, &*second), "summed once");
}

#[test]
fn nothing_worn_sums_to_nothing_and_keeps_nothing() {
    let c = content();
    let mut actor = wearer(&c);
    actor.equipment = Equipment::default();
    assert!(actor.mods(&c).is_empty());
    assert!(std::mem::size_of::<Equipment>() <= 8);
}

#[test]
fn putting_on_a_magic_item() {
    after(
        |a, c| {
            *a.inventory.get_mut(1).expect("boots") = item(c, "leather_boots", &[("nimble", 1, 1)]);
            let _ = a.mods(c);
            a.equipment.put(&[slot(c, "feet")], 1);
        },
        true,
    );
}

#[test]
fn taking_off_a_magic_item() {
    after(|a, _| a.equipment.take_off(2), true);
}

#[test]
fn removing_a_stack_before_a_worn_one() {
    after(
        |a, _| {
            a.inventory.remove(1);
            a.equipment
                .after_removal(&crate::action::Positions::of([1]));
        },
        false,
    );
}

#[test]
fn removing_a_worn_stack() {
    after(
        |a, _| {
            a.inventory.remove(0);
            a.equipment
                .after_removal(&crate::action::Positions::of([0]));
        },
        true,
    );
}

#[test]
fn replacing_the_equipment() {
    after(
        |a, c| {
            let mut other = Equipment::default();
            other.put(&[slot(c, "left_ring")], 0);
            a.equipment = other;
        },
        true,
    );
}

#[test]
fn a_worn_items_magic_changing() {
    after(
        |a, _| a.inventory[0].set_magic(Some(magic(&[("shimmering", 1, 1)]))),
        true,
    );
}

#[test]
fn a_worn_items_object_changing() {
    after(|a, c| a.inventory[2].object = object(c, "rock"), true);
}

#[test]
fn a_worn_item_taking_a_scar() {
    after(|a, _| a.inventory[0].add_scar(Scar::MaxHp), true);
}

#[test]
fn a_worn_stack_replaced() {
    after(
        |a, c| a.inventory[2] = Stack::one(object(c, "leather_gloves")),
        true,
    );
}

#[test]
fn the_inventory_replaced() {
    after(
        |a, c| {
            let mut other = wearer(c).inventory.into_vec();
            other[0] = Stack::one(object(c, "leather_boots"));
            a.inventory = Inventory::from(other);
        },
        true,
    );
}

#[test]
fn a_copy_changing_leaves_the_original_right() {
    let c = content();
    let actor = wearer(&c);
    let kept = actor.mods(&c);
    let mut copy = actor.clone();
    copy.equipment.take_off(0);
    copy.inventory[2].set_magic(None);
    assert!(copy.mods(&c).is_empty());
    assert_eq!(*actor.mods(&c), *kept);
    assert_eq!(*actor.mods(&c), fresh(&actor, &c));
}

#[test]
fn another_content_sums_afresh() {
    let c = content();
    let other = crate::test_support::builtin();
    assert!(!Arc::ptr_eq(&c, &other));
    let actor = wearer(&c);
    let kept = actor.mods(&c);
    let read = actor.mods(&other);
    assert!(
        !std::ptr::eq(&*kept, &*read),
        "not the sum kept for the other"
    );
    assert_eq!(*read, fresh(&actor, &other));
}
