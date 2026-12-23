//! What an attack costs by what it is made with:
//! a weapon its tier's cost, moved by its material's weight; bare hands, a throwing weapon
//! thrown, and a heavy crossbow's reload their own. Priced untrained (no skill or style speed),
//! unburdened, in the plain stance: an energy price is the cost times 6.

use crate::content::{ActionKind, Role};
use crate::equipment;
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::test_support::{CONTENT, bare_warrior};
use crate::world::*;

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

/// What a blow with the player's `item` costs.
fn blow(w: &World, item: Option<usize>) -> i64 {
    w.attack_price(
        w.player_id(),
        ActionKind::Melee,
        item,
        AttackSkills::default(),
    )
}

/// What the skill of `role` sets an attack of it to cost.
fn role_cost(role: Role) -> i64 {
    let skills = CONTENT.weapon_skills();
    let skill = skills.of_role(role).expect("a skill of the role");
    i64::from(skills.skill(skill).attack_cost.expect("an attack cost"))
}

#[test]
fn a_weapons_blow_costs_its_own_attack_cost() {
    for object in ["dagger", "great_axe"] {
        let mut w = bare_warrior();
        let weapon = carry(&mut w, object, None);
        let def = CONTENT.object(CONTENT.object_id(object).expect(object));
        let cost = i64::from(def.attack_cost.expect("a cost"));
        assert_eq!(blow(&w, Some(weapon)), cost * 6, "{object}");
    }
}

#[test]
fn a_blow_with_a_lighter_metal_costs_less_and_with_a_heavier_one_more() {
    // By how much: `WeaponTiers::swing`'s test (`content/action.rs`).
    let price = |metal: Option<&str>| {
        let mut w = bare_warrior();
        let sword = carry(&mut w, "long_sword", metal);
        blow(&w, Some(sword))
    };
    assert!(price(Some("mithril")) < price(None));
    assert!(price(Some("adamantium")) > price(None));
}

#[test]
fn a_blow_with_bare_hands_costs_the_unarmed_skills_attack_cost() {
    let w = bare_warrior();
    assert_eq!(blow(&w, None), role_cost(Role::Unarmed) * 6);
}

#[test]
fn a_thrown_dagger_costs_the_thrown_skills_attack_cost() {
    let mut w = bare_warrior();
    let dagger = carry(&mut w, "dagger", None);
    let price = w.attack_price(
        w.player_id(),
        ActionKind::Throw,
        Some(dagger),
        AttackSkills::default(),
    );
    assert_eq!(price, role_cost(Role::Thrown) * 6);
}

#[test]
fn a_heavy_crossbow_reloads_for_its_own_reload_cost() {
    let mut w = bare_warrior();
    let content = w.content.clone();
    let crossbow = carry(&mut w, "heavy_crossbow", None);
    let object = w.state.player().inventory[crossbow].object;
    let me = w.player_mut();
    let slot = equipment::free_slot(&CONTENT, me.equipment(), object).expect("a free slot");
    me.edit(&content)
        .inventory
        .put_on(&[slot], crossbow, &content);
    let reload = CONTENT.object(object).reload_cost.expect("a reload cost");
    assert_eq!(
        w.reload_price(w.player_id(), AttackSkills::default()),
        i64::from(reload) * 6
    );
}
