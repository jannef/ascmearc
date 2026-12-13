//! What an attack costs by what it is made with (#2834, `docs/design/attack-speed.md` §4, §5):
//! a weapon its tier's cost, moved by its material's weight; bare hands, a throwing weapon
//! thrown, and a heavy crossbow's reload their own. Priced untrained (no skill or style speed),
//! unburdened, in the plain stance: an energy price is the cost times 6.

use crate::character::CharacterSpec;
use crate::content::{ActionKind, Role};
use crate::equipment;
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::test_support::CONTENT;
use crate::world::*;

/// A human warrior carrying nothing.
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
        let mut w = world();
        let weapon = carry(&mut w, object, None);
        let def = CONTENT.object(CONTENT.object_id(object).expect(object));
        let cost = i64::from(def.attack_cost.expect("a cost"));
        assert_eq!(blow(&w, Some(weapon)), cost * 6, "{object}");
    }
}

#[test]
fn a_blow_with_another_metal_costs_its_base_moved_by_its_weight() {
    // `100 + ⌊(W − 100) × share / 100⌋` percent of the base item's cost, W its weight in percent
    // of the base item's, kept within `100 ± bound` (the attack-speed design §4): the numbers
    // from data, the light and the heavy metal, a blade with a grip and one all of metal.
    let tiers = (CONTENT.action_costs().weapon_tiers()).expect("[weapon_tiers] in actions.toml");
    let (share, bound) = (
        i64::from(tiers.material_share),
        i64::from(tiers.material_bound),
    );
    for object in ["long_sword", "great_sword"] {
        for metal in ["mithril", "adamantium"] {
            let mut w = world();
            let sword = carry(&mut w, object, Some(metal));
            let def = CONTENT.object(CONTENT.object_id(object).expect(object));
            let made = w.state.player().inventory[sword].weight(&CONTENT);
            let weight = i64::try_from(made * 100 / u64::from(def.weight)).expect("a percent");
            let percent =
                (100 + ((weight - 100) * share).div_euclid(100)).clamp(100 - bound, 100 + bound);
            let cost = i64::from(def.attack_cost.expect("a cost")) * percent / 100;
            assert_eq!(blow(&w, Some(sword)), cost * 6, "{object} of {metal}");
        }
    }
}

#[test]
fn a_blow_with_bare_hands_costs_the_unarmed_skills_attack_cost() {
    let w = world();
    assert_eq!(blow(&w, None), role_cost(Role::Unarmed) * 6);
}

#[test]
fn a_thrown_dagger_costs_the_thrown_skills_attack_cost() {
    let mut w = world();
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
    let mut w = world();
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
