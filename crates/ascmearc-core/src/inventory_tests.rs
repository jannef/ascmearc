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

/// A magic `id` with one affix: `nimble` (Dodge) at `value`.
fn nimble(c: &Content, id: &str, value: i32) -> Stack {
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 1,
        affixes: vec![Affix {
            id: "nimble".into(),
            tier: 1,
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
    let i = Inventory::new(vec![nimble(&c, "leather_gloves", 1)], Equipment::default(), &c);
    assert!(i.worn.is_none());
    assert_eq!(*i.worn(), Mods::NONE);
}

#[test]
fn putting_on_sums_again() {
    let c = content();
    let mut i = dressed(&c);
    let ring = i.push(nimble(&c, "leather_gloves", 3));
    i.take_off(0, &c);
    i.put_on(&[slot(&c, "hands")], ring, &c);
    assert_eq!(dodge(&i), 5);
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
    assert_eq!(i.equipment().get(slot(&c, "feet")), Some(1), "the boots moved up");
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
    i.change(2, &c, |s| s.set_magic(nimble(&c, "leather_boots", 4).magic().cloned()));
    assert_eq!(dodge(&i), 5);
    assert!(fresh(&i, &c));
    i.change(0, &c, |s| *s = plain(&c, "leather_gloves", 1));
    assert_eq!(dodge(&i), 4, "plain gloves now");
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

/// A save holds no sum: the loaded world sums what each actor wears.
#[test]
fn a_loaded_world_sums_what_is_worn() {
    let c = crate::test_support::builtin();
    let mut w = crate::test_support::world("arena");
    let player = w.state.player;
    let me = w.state.actors.get_mut(&player).expect("the player");
    let (mut stacks, mut equipment) = me.inventory.replace(Vec::new(), Equipment::default(), &c);
    stacks.push(nimble(&c, "leather_boots", 2));
    let feet = slot(&c, "feet");
    if let Some(old) = equipment.get(feet) {
        equipment.take_off(old);
    }
    equipment.put(&[feet], stacks.len() - 1);
    me.inventory.replace(stacks, equipment, &c);
    let before = w.state.player().mods().clone();
    assert!(before.get(Effect::Dodge) >= 2);
    let back = crate::save::decode(&crate::save::encode(&w), c.clone()).expect("loads");
    assert_eq!(*back.state.player().mods(), before);
}
