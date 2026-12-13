//! The kept sum of what is worn follows every change (#3369): each test makes one change
//! through one method and checks the kept sum against a fresh [`Mods::worn`], and whether the
//! change changed it at all, so no test passes on a sum that never moves.

use super::*;
use crate::content::{Effect, ObjectId};
use crate::magic::{Affix, Magic, Rarity};

fn content() -> std::sync::Arc<Content> {
    crate::test_support::UNEXPLODED.clone()
}

fn object(c: &Content, id: &str) -> ObjectId {
    c.object_id(id).unwrap_or_else(|| panic!("object {id}"))
}

fn slot(c: &Content, id: &str) -> SlotId {
    c.slot_id(id).unwrap_or_else(|| panic!("slot {id}"))
}

/// A magic `id` with one affix: `nimble` (Dodge) at `value`, 1 (its first tier) or 2 (its
/// last).
fn nimble(c: &Content, id: &str, value: i32) -> Stack {
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 1,
        affixes: vec![Affix {
            id: "nimble".into(),
            tier: if value == 1 { 1 } else { 3 },
            value,
        }],
        name: None,
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    magic.check(c.object(object(c, id)), c).expect("valid");
    Stack::with_magic(object(c, id), 1, magic)
}

fn plain(c: &Content, id: &str, count: u32) -> Stack {
    Stack::new(object(c, id), count)
}

/// Gloves worth 1 Dodge at 0, an apple at 1, boots worth 2 Dodge at 2; the gloves and boots
/// worn.
fn dressed(c: &Content) -> Inventory {
    let mut worn = Equipment::default();
    worn.put(&[slot(c, "hands")], 0);
    worn.put(&[slot(c, "feet")], 2);
    let stacks = vec![
        nimble(c, "leather_gloves", 1),
        plain(c, "apple", 2),
        nimble(c, "leather_boots", 2),
    ];
    Inventory::new(stacks, worn, c)
}

fn dodge(i: &Inventory) -> i32 {
    i.worn().get(Effect::Dodge)
}

/// The kept sum is a fresh one's.
fn fresh(i: &Inventory, c: &Content) -> bool {
    *i.worn() == Mods::worn(i.stacks(), i.equipment(), c)
}

#[test]
fn a_new_inventory_is_summed() {
    let c = content();
    let i = dressed(&c);
    assert_eq!(dodge(&i), 3);
    assert!(fresh(&i, &c));
}

#[test]
fn nothing_worn_keeps_no_sum() {
    let c = content();
    let i = Inventory::new(
        vec![nimble(&c, "leather_gloves", 1)],
        Equipment::default(),
        &c,
    );
    assert!(i.worn.is_none());
    assert_eq!(*i.worn(), Mods::NONE);
}

#[test]
fn putting_on_sums_again() {
    let c = content();
    let mut i = dressed(&c);
    let better = i.push(nimble(&c, "leather_gloves", 2), &c);
    i.take_off(0, &c);
    i.put_on(&[slot(&c, "hands")], better, &c);
    assert_eq!(dodge(&i), 4);
    assert!(fresh(&i, &c));
}

#[test]
fn taking_off_sums_again() {
    let c = content();
    let mut i = dressed(&c);
    i.take_off(2, &c);
    assert_eq!(dodge(&i), 1);
    assert!(fresh(&i, &c));
}

#[test]
fn taking_off_the_last_thing_drops_the_sum() {
    let c = content();
    let mut i = dressed(&c);
    i.take_off(0, &c);
    i.take_off(2, &c);
    assert!(i.equipment().is_empty() && i.worn.is_none());
}

#[test]
fn adding_to_a_worn_stack_sums_again() {
    let c = content();
    let mut i = dressed(&c);
    let at = i.add(nimble(&c, "leather_boots", 2), &c);
    assert_eq!(at, 3, "boots are not stackable: a place of their own");
    let apples = i.add(plain(&c, "apple", 1), &c);
    assert_eq!((apples, i[1].count), (1, 3), "apples join");
    assert_eq!(dodge(&i), 3, "nothing new is worn");
    assert!(fresh(&i, &c));
}

#[test]
fn removing_a_worn_stack_sums_again() {
    let c = content();
    let mut i = dressed(&c);
    let gone = i.remove(&Positions::of([0]), &c);
    assert_eq!(gone, [nimble(&c, "leather_gloves", 1)]);
    assert_eq!(dodge(&i), 2);
    assert_eq!(
        i.equipment().get(slot(&c, "feet")),
        Some(1),
        "the boots moved up"
    );
    assert!(fresh(&i, &c));
}

#[test]
fn removing_a_stack_before_a_worn_one_keeps_the_sum() {
    let c = content();
    let mut i = dressed(&c);
    i.remove(&Positions::of([1]), &c);
    assert_eq!(dodge(&i), 3);
    assert!(fresh(&i, &c));
}

#[test]
fn spending_a_worn_stack_to_nothing_sums_again() {
    let c = content();
    let mut i = dressed(&c);
    assert!(!i.spend(1, 1, &c), "an apple is left");
    assert!(i.spend(2, 1, &c), "the boots are gone");
    assert_eq!(dodge(&i), 1);
    assert!(fresh(&i, &c));
}

#[test]
fn changing_a_worn_stack_sums_again() {
    let c = content();
    let mut i = dressed(&c);
    i.change(2, &c, |s| {
        s.set_magic(nimble(&c, "leather_boots", 1).magic().cloned())
    });
    assert_eq!(dodge(&i), 2);
    assert!(fresh(&i, &c));
    i.change(0, &c, |s| *s = plain(&c, "leather_gloves", 1));
    assert_eq!(dodge(&i), 1, "plain gloves now");
    assert!(fresh(&i, &c));
}

#[test]
fn changing_every_stack_sums_again() {
    let c = content();
    let mut i = dressed(&c);
    i.change_each(&c, |_, s| s.set_magic(None));
    assert_eq!(dodge(&i), 0);
    assert!(fresh(&i, &c));
}

#[test]
fn replacing_the_inventory_sums_the_new_one() {
    let c = content();
    let mut i = dressed(&c);
    let (stacks, equipment) = i.replace(Vec::new(), Equipment::default(), &c);
    assert_eq!((stacks.len(), equipment.iter().count()), (3, 2));
    assert_eq!(dodge(&i), 0);
    i.replace(stacks, equipment, &c);
    assert_eq!(dodge(&i), 3);
    assert!(fresh(&i, &c));
}

/// The sum costs an actor one pointer: its stacks (24 bytes) and equipment (16) as before, and 8
/// for the sum, `None` while nothing magic is worn; and 8 for the weight (#3400).
#[test]
fn the_sum_is_one_pointer() {
    assert!(std::mem::size_of::<Inventory>() <= 56);
}

/// The kept weight is a fresh one's (#3400).
fn weighed(i: &Inventory, c: &Content) -> bool {
    i.carried() == object::weight_of(i.stacks(), c)
}

#[test]
fn a_new_inventory_is_weighed() {
    let c = content();
    let i = dressed(&c);
    assert!(i.carried() > 0);
    assert!(weighed(&i, &c));
}

#[test]
fn adding_to_a_stack_weighs_again() {
    let c = content();
    let mut i = dressed(&c);
    let before = i.carried();
    i.add(plain(&c, "apple", 1), &c);
    assert_eq!(i.carried(), before + plain(&c, "apple", 1).weight(&c));
    assert!(weighed(&i, &c));
}

#[test]
fn pushing_weighs_again() {
    let c = content();
    let mut i = dressed(&c);
    let before = i.carried();
    i.push(plain(&c, "apple", 4), &c);
    assert!(i.carried() > before);
    assert!(weighed(&i, &c));
}

#[test]
fn removing_weighs_again() {
    let c = content();
    let mut i = dressed(&c);
    let before = i.carried();
    i.remove(&Positions::of([1]), &c);
    assert!(i.carried() < before);
    assert!(weighed(&i, &c));
}

#[test]
fn spending_part_of_a_stack_weighs_again() {
    let c = content();
    let mut i = dressed(&c);
    let before = i.carried();
    assert!(!i.spend(1, 1, &c), "one apple of two is left");
    assert!(i.carried() < before);
    assert!(weighed(&i, &c));
}

#[test]
fn changing_a_stack_in_place_weighs_again() {
    let c = content();
    let mut i = dressed(&c);
    let before = i.carried();
    i.change(1, &c, |s| s.count += 3);
    assert!(i.carried() > before);
    assert!(weighed(&i, &c));
}
