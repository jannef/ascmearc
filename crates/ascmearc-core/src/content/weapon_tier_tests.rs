//! Weapon tiers (#2834, `docs/design/attack-speed.md` §4): every weapon and missile weapon has a
//! tier and a cost in its band, a material moves the cost within its bound, and the loader
//! refuses a cost outside the band.

use super::{Content, ContentFiles, ItemKind, ObjectDef};
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::test_support::CONTENT;

/// The built-in weapons and missile weapons.
fn weapons() -> impl Iterator<Item = &'static ObjectDef> {
    (CONTENT.object_defs().iter())
        .filter(|d| matches!(d.kind, Some(ItemKind::Weapon | ItemKind::Launcher)))
}

#[test]
fn every_weapon_costs_within_its_tiers_band() {
    let tiers = (CONTENT.action_costs().weapon_tiers()).expect("[weapon_tiers] in actions.toml");
    for def in weapons() {
        let tier = (def.tier).unwrap_or_else(|| panic!("`{}` has no tier", def.id));
        let cost = (def.attack_cost).unwrap_or_else(|| panic!("`{}` has no cost", def.id));
        assert!(
            tiers.band(tier).contains(&cost),
            "`{}`: {cost} is outside the {} band",
            def.id,
            tier.id()
        );
    }
}

#[test]
fn every_weapon_of_every_material_costs_within_the_bound_of_its_base() {
    let tiers = (CONTENT.action_costs().weapon_tiers()).expect("[weapon_tiers] in actions.toml");
    let bound = tiers.material_bound;
    for def in weapons() {
        let object = CONTENT.object_id(&def.id).expect("an object");
        let base = def.attack_cost.expect("a cost");
        let (low, high) = (base * (100 - bound) / 100, base * (100 + bound) / 100);
        for &material in def.made_of(0) {
            let made = ItemPart::material(&CONTENT, None, material);
            let cost = (Stack::one(object).with_parts(vec![made]))
                .attack_cost(&CONTENT)
                .expect("a cost");
            assert!(
                (low.max(100)..=high).contains(&cost),
                "`{}` of `{}`: {cost} is outside {low} to {high}",
                def.id,
                CONTENT.material(material).id
            );
        }
    }
}

#[test]
fn a_base_weapon_outside_its_tiers_band_is_refused() {
    let mut files = ContentFiles::builtin();
    files.replace_in_table("objects", "attack_cost = 700", "attack_cost = 1000");
    let err = Content::load(&files).expect_err("refused").to_string();
    assert!(
        err.contains("object `dagger`: `attack_cost = 1000` is outside the `quick` tier's band"),
        "{err}"
    );
}
