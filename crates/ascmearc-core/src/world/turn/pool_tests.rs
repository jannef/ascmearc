//! One pool of "faster" (#2834, `docs/design/attack-speed.md` §7): the weapon skill's and the
//! style's speed, the talents that add to them (Thrower), Celerity, and Iron grip add into one
//! percent off the attack's cost, capped (`[attack_speed] most` in `actions.toml`). Priced
//! unburdened, in the plain stance: an energy price is the cost times 6.

use crate::action::AttackKind;
use crate::character::CharacterSpec;
use crate::content::ActionKind;
use crate::magic::{Affix, Magic, Rarity};
use crate::object::Stack;
use crate::test_support::CONTENT;
use crate::world::*;

/// A human warrior carrying nothing, untrained.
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
    w
}

/// One `object`, of Celerity `celerity` if that is more than 0.
fn item(object: &str, celerity: i32) -> Stack {
    let object = CONTENT.object_id(object).expect(object);
    if celerity == 0 {
        return Stack::one(object);
    }
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 1,
        affixes: vec![Affix {
            id: "of_celerity".into(),
            tier: 1,
            value: celerity,
        }],
        name: None,
        identified: true,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    Stack::with_magic(object, 1, magic)
}

/// The player carries `stack`; its inventory position.
fn carry(w: &mut World, stack: Stack) -> usize {
    let content = w.content.clone();
    let me = w.player_mut();
    me.edit(&content).inventory.push(stack, &content);
    me.inventory.len() - 1
}

/// The player wears `stack` in `slot`.
fn wear(w: &mut World, slot: &str, stack: Stack) {
    let content = w.content.clone();
    let item = carry(w, stack);
    let slot = CONTENT.slot_id(slot).expect(slot);
    w.edit_player().inventory.put_on(&[slot], item, &content);
}

/// Raises the player's weapon skill or style `id` to `value`.
fn train(w: &mut World, id: &str, value: u16) {
    let skill = CONTENT.weapon_skills().id(id).expect(id);
    w.player_mut().weapon_skills.raise(skill, value);
}

/// The skills an attack of `kind` with `item` draws on.
fn skills(w: &World, kind: AttackKind, item: usize) -> AttackSkills {
    let me = w.state.player();
    me.attack_skills(&CONTENT, kind, Some(me.inventory[item].object))
}

/// What the player's attack `kind` with `item` costs.
fn price(w: &World, kind: ActionKind, item: usize, skills: AttackSkills) -> i64 {
    w.attack_price(w.player_id(), kind, Some(item), skills)
}

/// The pool's cap, in percent.
fn most() -> i64 {
    i64::from(CONTENT.action_costs().attack_speed_most())
}

/// `price` with `pool` percent taken off, rounded down as the cost is.
fn off(price: i64, pool: i64) -> i64 {
    price / 6 * (100 - pool) / 100 * 6
}

/// The speed the skills `skills` give the player, talents counted.
fn speed(w: &World, skills: AttackSkills) -> i64 {
    i64::from(w.state.player().benefit_of(&CONTENT, skills).speed)
}

#[test]
fn a_dagger_masters_skill_and_celerity_add() {
    let mut w = world();
    let plain = carry(&mut w, item("dagger", 0));
    let blow = skills(&w, AttackKind::Melee, plain);
    let base = price(&w, ActionKind::Melee, plain, blow);
    train(&mut w, "daggers", 100);
    let dagger = carry(&mut w, item("dagger", 10));
    let skill = speed(&w, blow);
    assert!(skill > 0 && skill + 10 < most(), "a pool under the cap");
    assert_eq!(
        price(&w, ActionKind::Melee, dagger, blow),
        off(base, skill + 10)
    );
}

#[test]
fn the_pool_is_capped() {
    let mut w = world();
    let plain = carry(&mut w, item("dagger", 0));
    let blow = skills(&w, AttackKind::Melee, plain);
    let base = price(&w, ActionKind::Melee, plain, blow);
    train(&mut w, "daggers", 100);
    let dagger = carry(&mut w, item("dagger", 40));
    assert!(speed(&w, blow) + 40 > most(), "a pool over the cap");
    assert_eq!(
        price(&w, ActionKind::Melee, dagger, blow),
        off(base, most())
    );
}

#[test]
fn iron_grip_joins_the_pool() {
    let mut w = world();
    let plain = carry(&mut w, item("great_sword", 0));
    let blow = skills(&w, AttackKind::Melee, plain);
    let base = price(&w, ActionKind::Melee, plain, blow);
    w.player_takes("iron_grip", None);
    let grip = -i64::from(
        w.state
            .player()
            .talent_mods(&CONTENT)
            .offence
            .two_handed_price,
    );
    let sword = carry(&mut w, item("great_sword", 10));
    assert!(grip > 0, "Iron grip quickens");
    assert_eq!(
        price(&w, ActionKind::Melee, sword, blow),
        off(base, grip + 10)
    );
}

#[test]
fn thrower_joins_the_pool() {
    let mut w = world();
    let dagger = carry(&mut w, item("dagger", 0));
    let throw = skills(&w, AttackKind::Thrown, dagger);
    let base = price(&w, ActionKind::Throw, dagger, throw);
    w.player_takes("thrower", None);
    wear(&mut w, "hands", item("leather_gloves", 10));
    let thrower = speed(&w, throw);
    assert!(thrower > 0, "Thrower quickens");
    assert_eq!(
        price(&w, ActionKind::Throw, dagger, throw),
        off(base, thrower + 10)
    );
}

/// Speed curves (#2834 §6): a skill's speed rises straight from 0 to its speed at 100, so
/// daggers at 50 take half their mastery's speed off (7 of 15, rounded down).
#[test]
fn daggers_at_50_take_half_their_speed_at_100_off() {
    let mut w = world();
    let dagger = carry(&mut w, item("dagger", 0));
    let blow = skills(&w, AttackKind::Melee, dagger);
    let base = price(&w, ActionKind::Melee, dagger, blow);
    train(&mut w, "daggers", 100);
    let mastery = speed(&w, blow);
    train(&mut w, "daggers", 50);
    assert_eq!(
        price(&w, ActionKind::Melee, dagger, blow),
        off(base, mastery * 50 / 100)
    );
}
