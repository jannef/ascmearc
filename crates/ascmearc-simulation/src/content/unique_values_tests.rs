//! What a unique item may carry and no other item does: its own dice, a penalty, and an effect no
//! weapon rolls.

use super::*;
use crate::magic::may_roll;
use crate::test_support::{builtin, scene};

/// The content with the unique `ct`: a great sword of its own dice, a penalty, and a Protection
/// that no weapon rolls.
fn fixture() -> std::sync::Arc<Content> {
    let text = "[[unique]]\nid = \"ct\"\nname = \"the Ct\"\nobject = \"great_sword\"\nlevel = 40\n\
                quality = \"masterwork\"\naffixes = [\"heavy=7d6\", \"nimble=-2\", \"hardened=2\"]\n";
    scene("").file("data/uniques/ct.toml", text).content()
}

/// What only a unique carries never rolls (the owner: "do not let new unique specific
/// affixes bleed into a rollable pool"). Every random affix, loot's, a vault's, a shop's,
/// enchanting's and its recast's, is drawn by `loot::pick` among those that [`may_roll`], at a
/// value within a tier.
#[test]
fn what_only_a_unique_sets_never_rolls() {
    let content = builtin();
    for def in content.object_defs() {
        let Some(kind @ (ItemKind::Weapon | ItemKind::Launcher)) = def.kind else {
            continue;
        };
        for a in content.affixes().all() {
            if [Effect::Protection, Effect::Dodge].contains(&a.effect) {
                assert!(!may_roll(&content, a, kind, def), "{} on {}", a.id, def.id);
            }
        }
    }
    // The same affixes on an item that is no unique are refused.
    let content = fixture();
    let unique = content.unique("ct").expect("it");
    let mut other = unique.magic().clone();
    other.unique = None;
    other.rarity = crate::magic::Rarity::Rare;
    for id in ["nimble", "hardened"] {
        other.affixes = unique.magic().affixes.clone();
        other.affixes.retain(|a| a.id == id);
        let refused = other.check(content.object(unique.object), &content);
        let why = format!("`{id}` does not roll on great swords");
        assert_eq!(refused, Err(why));
    }
}

#[test]
fn a_uniques_own_dice_and_penalty_are_read_and_said() {
    let content = fixture();
    let unique = content.unique("ct").expect("it");
    let rolled = unique.magic().rolled(&content);
    let heavy = rolled.iter().find(|r| r.def.id == "heavy").expect("Heavy");
    assert_eq!((heavy.dice, heavy.value), (7, 6));
    let kind = content.object(unique.object).kind.expect("a weapon");
    let said = |id: &str| {
        let r = rolled.iter().find(|r| r.def.id == id).expect(id);
        let msg = crate::magic::describe::phrase(r, kind, &content);
        crate::messages::english_msg(&content, &msg)
    };
    assert_eq!(said("heavy"), "adds 7d6 damage");
    assert_eq!(said("nimble"), "−2 to Dodge");
}

/// Its Protection counts in its wielder's, though it is no piece of armour, and its Dodge, here
/// a penalty, in their Defence.
#[test]
fn a_wielded_unique_gives_its_protection_and_dodge() {
    let content = fixture();
    let unique = content.unique("ct").expect("it");
    assert_eq!(unique.stack.protection(&content), 2);
    let mut hands = crate::equipment::Equipment::default();
    hands.put(&[content.slot_id("main_hand").expect("a hand")], 0);
    let mods = crate::magic::Mods::worn(std::slice::from_ref(&unique.stack), &hands, &content);
    assert_eq!(mods.get(Effect::Dodge), -2);
}
