//! What an attack costs by what it is made with (#2834, `docs/design/attack-speed.md` §4, §5):
//! a weapon its tier's cost, moved by its material's weight; bare hands, a throwing weapon
//! thrown, and a heavy crossbow's reload their own. Priced untrained (no skill or style speed),
//! unburdened, in the plain stance: an energy price is the cost times 6.

use crate::character::CharacterSpec;
use crate::content::ActionKind;
use crate::equipment;
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::test_support::CONTENT;
use crate::world::*;

/// A human warrior carrying nothing.
fn world() -> World {
    let spec: CharacterSpec = "human,male,warrior".parse().expect("a character");
    let mut w =
        World::with_character(CONTENT.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    let me = w.player_mut();
    me.inventory.clear();
    me.equipment = Default::default();
    w
}

/// The player carries one of `object`, made of `material` if given; its inventory position.
fn carry(w: &mut World, object: &str, material: Option<&str>) -> usize {
    let object = CONTENT.object_id(object).expect(object);
    let mut stack = Stack::one(object);
    if let Some(m) = material {
        let m = CONTENT.material_id(m).expect(m);
        stack = stack.with_parts(vec![ItemPart::material(&CONTENT, None, m)]);
    }
    let me = w.player_mut();
    me.inventory.push(stack);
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

#[test]
fn a_dagger_blow_costs_700() {
    let mut w = world();
    let dagger = carry(&mut w, "dagger", None);
    assert_eq!(blow(&w, Some(dagger)), 700 * 6);
}

#[test]
fn a_great_axe_blow_costs_1400() {
    let mut w = world();
    let axe = carry(&mut w, "great_axe", None);
    assert_eq!(blow(&w, Some(axe)), 1400 * 6);
}

#[test]
fn a_mithril_great_sword_costs_1105() {
    // All steel, so it weighs two fifths: 100 + ⌊−60 × 30 / 100⌋ = 82 %, held at the bound: 85 %
    // of 1300.
    let mut w = world();
    let sword = carry(&mut w, "great_sword", Some("mithril"));
    assert_eq!(blow(&w, Some(sword)), 1105 * 6);
}

#[test]
fn a_mithril_long_sword_costs_850() {
    // Its blade of mithril (90 % of the weight, at two fifths) and its leather grip (10 %) weigh
    // 46 %: 100 + ⌊−54 × 30 / 100⌋ = 83 %, held at the bound: 85 % of 1000.
    let mut w = world();
    let sword = carry(&mut w, "long_sword", Some("mithril"));
    assert_eq!(blow(&w, Some(sword)), 850 * 6);
}

#[test]
fn an_adamantium_long_sword_costs_1130() {
    // The blade at 150 % and the grip as it was weigh 145 %: 100 + ⌊45 × 30 / 100⌋ = 113 %.
    let mut w = world();
    let sword = carry(&mut w, "long_sword", Some("adamantium"));
    assert_eq!(blow(&w, Some(sword)), 1130 * 6);
}

#[test]
fn a_blow_with_bare_hands_costs_700() {
    let w = world();
    assert_eq!(blow(&w, None), 700 * 6);
}

#[test]
fn a_thrown_dagger_costs_900() {
    let mut w = world();
    let dagger = carry(&mut w, "dagger", None);
    let price = w.attack_price(
        w.player_id(),
        ActionKind::Throw,
        Some(dagger),
        AttackSkills::default(),
    );
    assert_eq!(price, 900 * 6);
}

#[test]
fn a_heavy_crossbow_reloads_for_1500() {
    let mut w = world();
    let crossbow = carry(&mut w, "heavy_crossbow", None);
    let object = w.state.player().inventory[crossbow].object;
    let me = w.player_mut();
    let slot = equipment::free_slot(&CONTENT, &me.equipment, object).expect("a free slot");
    me.equipment.put(&[slot], crossbow);
    assert_eq!(
        w.reload_price(w.player_id(), AttackSkills::default()),
        1500 * 6
    );
}
