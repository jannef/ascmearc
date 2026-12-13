//! An attack with a weapon in each hand (#2834, `docs/design/attack-speed.md` §9): it costs both
//! hands' prices together, each less its own weapon skill's speed, times Twin Blades' `pair`
//! percent by its value. Priced unburdened, in the plain stance: an energy price is the cost
//! times 6.

use crate::action::AttackKind;
use crate::character::CharacterSpec;
use crate::content::ActionKind;
use crate::equipment;
use crate::object::Stack;
use crate::stats::Stat;
use crate::test_support::CONTENT;
use crate::weapon_skills::Trained;
use crate::world::*;

/// A human warrior carrying nothing, untrained, strong enough that nothing burdens them.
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

/// The player carries one `object`; its inventory position.
fn carry(w: &mut World, object: &str) -> usize {
    let content = w.content.clone();
    let object = CONTENT.object_id(object).expect(object);
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(Stack::one(object), &content);
    me.inventory.len() - 1
}

/// The player takes up the item at `item` in a free hand.
fn wield(w: &mut World, item: usize) {
    let content = w.content.clone();
    let me = w.player_mut();
    let object = me.edit(&content).inventory[item].object;
    let slot = equipment::free_slot(&CONTENT, me.equipment(), object).expect("a free hand");
    let slots = equipment::slots_taken(&CONTENT, object, slot);
    me.edit(&content).inventory.put_on(&slots, item, &content);
}

/// The player carries and takes up one `object`; its inventory position.
fn take_up(w: &mut World, object: &str) -> usize {
    let item = carry(w, object);
    wield(w, item);
    item
}

/// The player lets go of whatever is in their hands.
fn let_go(w: &mut World) {
    let content = w.content.clone();
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
}

/// The player's value in weapon skill or style `name` is `value`.
fn train(w: &mut World, name: &str, value: u16) {
    let id = CONTENT.weapon_skills().id(name).expect(name);
    let trained = Trained {
        value: u8::try_from(value).unwrap_or(u8::MAX),
        marks: 0,
    };
    w.player_mut().weapon_skills.set(id, trained);
}

/// What the player's blow made `with` the item at that position costs, in the skills it is
/// fought with.
fn price(w: &World, with: usize) -> i64 {
    let me = w.state.player();
    let skills = me.attack_skills(&CONTENT, AttackKind::Melee, None);
    w.attack_price(w.player_id(), ActionKind::Melee, Some(with), skills)
}

/// Twin Blades' `pair` percent at `value`.
fn pair_at(value: u16) -> i64 {
    let table = CONTENT.weapon_skills();
    let twin = table.skill(table.id("twin_blades").expect("Twin Blades"));
    i64::from(twin.style.as_ref().expect("a style").pair_percent(value))
}

/// The design's red test: two daggers (daggers untrained) cost both blows times Twin Blades'
/// percent, at 0, 50, and 100 (1680, 1190, 700 at #2834's numbers; today 700 at each).
#[test]
fn two_daggers_cost_both_blows_times_twin_blades_pair() {
    for value in [0, 50, 100] {
        let mut w = world();
        let main = take_up(&mut w, "dagger");
        let one = price(&w, main) / 6;
        take_up(&mut w, "dagger");
        train(&mut w, "twin_blades", value);
        assert_eq!(
            price(&w, main),
            (one + one) * pair_at(value) / 100 * 6,
            "Twin Blades {value}"
        );
    }
}

/// Each hand's price is quickened by its own weapon's skill: a long sword in the main hand and a
/// dagger in the off hand, daggers trained, long blades not.
#[test]
fn each_hand_is_quickened_by_its_own_weapon_skill() {
    let mut w = world();
    train(&mut w, "daggers", 100);
    let (sword, dagger) = (carry(&mut w, "long_sword"), carry(&mut w, "dagger"));
    wield(&mut w, sword);
    let long = price(&w, sword) / 6;
    let_go(&mut w);
    wield(&mut w, dagger);
    let short = price(&w, dagger) / 6;
    let_go(&mut w);
    wield(&mut w, sword);
    wield(&mut w, dagger);
    assert_eq!(price(&w, sword), (long + short) * pair_at(0) / 100 * 6);
}
