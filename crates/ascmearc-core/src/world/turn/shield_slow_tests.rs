//! A shield beside the blow (#2834, `docs/design/attack-speed.md` §8): a shield on the arm makes
//! every blow and throw beside it dearer by its `bulk` plus `[shields] slow_per_kg` for each
//! kilogram it weighs as made, at most `[shields] most`, and Sword and Board's `ease_shield`
//! takes its percent of that off; a bash and two shields are not slowed so. Priced untrained,
//! unburdened, in the plain stance: an energy price is the cost times 6.

use crate::character::CharacterSpec;
use crate::content::{ActionKind, Grip};
use crate::equipment;
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::stats::Stat;
use crate::test_support::CONTENT;
use crate::world::*;

/// A human warrior carrying nothing, untrained, strong enough that no shield burdens them.
fn world() -> World {
    let content = crate::test_support::builtin();
    let spec: CharacterSpec = "human,male,warrior".parse().expect("a character");
    let mut w =
        World::with_character(CONTENT.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    let me = w.player_mut();
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.weapon_skills = Default::default();
    me.edit(&content).rare().talents = Default::default();
    me.edit(&content).stats = me
        .stats
        .raised(|s| if s == Stat::Strength { 40 } else { 0 });
    w
}

/// The player carries one of `object`, made of `material` if given; its inventory position.
fn carry(w: &mut World, object: &str, material: Option<&str>) -> usize {
    let content = w.content.clone();
    let object = CONTENT.object_id(object).expect(object);
    let mut stack = Stack::one(object);
    if let Some(m) = material {
        let m = CONTENT.material_id(m).expect(m);
        stack = stack.with_parts(vec![ItemPart::material(&CONTENT, None, m)]);
    }
    let me = w.player_mut();
    me.edit(&content).inventory.push(stack, &content);
    me.inventory.len() - 1
}

/// The player takes up `item` in a free hand.
fn wield(w: &mut World, item: usize) {
    let content = w.content.clone();
    let me = w.player_mut();
    let object = me.edit(&content).inventory[item].object;
    let slot = equipment::free_slot(&CONTENT, me.equipment(), object).expect("a free hand");
    let slots = equipment::slots_taken(&CONTENT, object, slot);
    me.edit(&content).inventory.put_on(&slots, item, &content);
}

/// The player carries and takes up one of `object` made of `material`; its inventory position.
fn take_up(w: &mut World, object: &str, material: Option<&str>) -> usize {
    let item = carry(w, object, material);
    wield(w, item);
    item
}

/// What the player's attack `kind` made with `item` costs, untrained.
fn price(w: &World, kind: ActionKind, item: usize) -> i64 {
    w.attack_price(w.player_id(), kind, Some(item), AttackSkills::default())
}

/// The percent the player's shield at `item` slows a blow by, from its own numbers: its bulk
/// plus `slow_per_kg` for each kilogram it weighs as made.
fn slow_of(w: &World, item: usize) -> i64 {
    let stack = &w.state.player().inventory[item];
    let bulk = i64::from(CONTENT.object(stack.object).bulk);
    let grams = i64::try_from(stack.weight(&CONTENT)).expect("grams");
    let per_kg = i64::from(CONTENT.action_costs().shields().slow_per_kg);
    bulk + grams * per_kg / 1000
}

/// The cap on a shield's slowness.
fn most() -> i64 {
    i64::from(CONTENT.action_costs().shields().most)
}

/// `price` made `slow` percent dearer, rounded down as the cost is.
fn slowed(price: i64, slow: i64) -> i64 {
    price / 6 * (100 + slow) / 100 * 6
}

/// Sword and Board's ease of a shield's slowness at `value`, in percent.
fn ease_at(value: u16) -> i64 {
    let table = CONTENT.weapon_skills();
    let style = table
        .style_for(Grip::WeaponAndShield, &[])
        .expect("the style");
    i64::from(table.benefit(style, value).ease_shield)
}

#[test]
fn a_blow_beside_a_steel_tower_shield_is_slowed_by_its_bulk_and_weight() {
    let mut w = world();
    let sword = take_up(&mut w, "long_sword", None);
    let base = price(&w, ActionKind::Melee, sword);
    let shield = take_up(&mut w, "tower_shield", Some("steel"));
    let slow = slow_of(&w, shield);
    assert!(slow > 0 && slow < most(), "a slow under the cap");
    assert_eq!(price(&w, ActionKind::Melee, sword), slowed(base, slow));
}

#[test]
fn a_blow_beside_a_mithril_tower_shield_is_slowed_by_its_lighter_weight() {
    let mut w = world();
    let sword = take_up(&mut w, "long_sword", None);
    let base = price(&w, ActionKind::Melee, sword);
    let shield = take_up(&mut w, "tower_shield", Some("mithril"));
    let slow = slow_of(&w, shield);
    assert!(slow > 0 && slow < most(), "a slow under the cap");
    assert_eq!(price(&w, ActionKind::Melee, sword), slowed(base, slow));
}

#[test]
fn sword_and_board_at_100_eases_its_percent_of_the_slow() {
    let mut w = world();
    let sword = take_up(&mut w, "long_sword", None);
    let base = price(&w, ActionKind::Melee, sword);
    let shield = take_up(&mut w, "tower_shield", Some("steel"));
    let style = CONTENT
        .weapon_skills()
        .id("sword_and_board")
        .expect("the style");
    w.player_mut().weapon_skills.raise(style, 100);
    let ease = ease_at(100);
    assert!(ease > 0, "the style eases at 100");
    let slow = slow_of(&w, shield) * (100 - ease) / 100;
    assert_eq!(price(&w, ActionKind::Melee, sword), slowed(base, slow));
}

#[test]
fn a_throw_beside_a_shield_is_slowed() {
    let mut w = world();
    let dagger = carry(&mut w, "dagger", None);
    let base = price(&w, ActionKind::Throw, dagger);
    let shield = take_up(&mut w, "tower_shield", Some("steel"));
    let slow = slow_of(&w, shield);
    assert_eq!(price(&w, ActionKind::Throw, dagger), slowed(base, slow));
}

#[test]
fn a_shield_bash_is_not_slowed_by_its_shield() {
    let mut w = world();
    let shield = carry(&mut w, "tower_shield", Some("steel"));
    let base = price(&w, ActionKind::Melee, shield);
    wield(&mut w, shield);
    assert_eq!(price(&w, ActionKind::Melee, shield), base);
}

#[test]
fn two_shields_are_slowed_by_their_own_slowness_alone() {
    let mut w = world();
    let first = carry(&mut w, "tower_shield", Some("steel"));
    let base = price(&w, ActionKind::Melee, first);
    wield(&mut w, first);
    take_up(&mut w, "tower_shield", Some("steel"));
    let banes = w
        .state
        .player()
        .shield_banes(&CONTENT)
        .expect("two shields");
    let own = i64::from(banes.slow);
    assert!(own > 0, "two shields slow");
    assert_eq!(
        price(&w, ActionKind::Melee, first),
        base * (100 + own) / 100
    );
}

#[test]
fn a_shields_slowness_is_capped() {
    let mut w = world();
    let sword = take_up(&mut w, "long_sword", None);
    let base = price(&w, ActionKind::Melee, sword);
    let shield = take_up(&mut w, "tower_shield", Some("gold"));
    assert!(slow_of(&w, shield) > most(), "a slow over the cap");
    assert_eq!(price(&w, ActionKind::Melee, sword), slowed(base, most()));
}
