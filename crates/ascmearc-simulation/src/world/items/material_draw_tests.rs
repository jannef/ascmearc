//! How often items are made of each material: the base material
//! dominates, a material that suits the item poorly is rare and an odd one very rare, and a
//! creature's faction favours its own materials within the item's construction list (that its
//! gear is made so: `gear_tests.rs`). How often found loot is of its own material is a balance
//! probe (`loot_own_material_*`, `cargo xtask balance`), as is how often a skeleton warrior's
//! arms are bronze.

use crate::content::{Fit, MaterialId};
use crate::test_support::{builtin, scene};
use crate::variant::{self, PER_MILLION, Source};

/// The share of `weights` in parts per million that `which` picks.
fn share(weights: &[(MaterialId, u32)], which: impl Fn(MaterialId) -> bool) -> u32 {
    (weights.iter())
        .filter(|(m, _)| which(*m))
        .map(|(_, w)| w)
        .sum()
}

#[test]
fn an_items_own_material_takes_all_but_the_variants_percent() {
    let content = builtin();
    let mut checked = 0;
    for def in content.object_defs() {
        for (source, level) in [
            (Source::Loot, 1),
            (Source::Loot, 40),
            (Source::gear(20), 20),
        ] {
            let weights = variant::weights(&content, def, source, level);
            if weights.is_empty() {
                continue;
            }
            checked += 1;
            // A material that weighs anything is at least 1: a little over at most.
            let total = share(&weights, |_| true);
            assert!(total.abs_diff(PER_MILLION) < 100, "{}: {total}", def.id);
            let own = share(&weights, |m| m == def.material());
            let least = (100 - variant::variant_percent(level)) * (PER_MILLION / 100);
            assert!(own >= least, "{} at {level}: {own} own", def.id);
        }
    }
    assert!(checked > 0);
}

/// Jewellery first, then a weapon or armour, by what the item is for.
#[test]
fn a_material_suits_an_item_by_what_the_item_is_for() {
    let content = builtin();
    let mut made = content
        .material(content.material_id("tin").expect("tin"))
        .clone();
    made.fit.weapon = Fit::Poor;
    made.fit.armour = Fit::Odd;
    made.fit.jewellery = Fit::Good;
    for (id, fit) in [
        ("long_sword", Fit::Poor),
        ("chain_mail", Fit::Odd),
        ("gold_ring", Fit::Good),
    ] {
        let def = content.object(content.object_id(id).expect(id));
        assert_eq!(variant::fit(def, &made), fit, "{id}");
    }
}

#[test]
fn a_material_that_suits_worse_is_rarer_but_never_ruled_out() {
    let [good, poor, odd] = [Fit::Good, Fit::Poor, Fit::Odd].map(|f| f.scale(1000));
    assert!(good > poor && poor > odd && odd > 0, "{good} {poor} {odd}");
}

/// A faction's materials take their percent first, the rest is shared as anyone's gear is; one
/// the item cannot be made of takes none.
#[test]
fn a_faction_favours_its_materials_within_the_items_list() {
    let kobolds = "gear = { bone = 15, copper = 10, flint = 15 }";
    let content = scene("")
        .edit("factions", kobolds, "gear = { copper = 40, flint = 20 }")
        .content();
    let sword = content.object(content.object_id("long_sword").expect("a sword"));
    let [copper, flint] = ["copper", "flint"].map(|m| content.material_id(m).expect(m));
    assert!(sword.made_of(0).contains(&copper) && !sword.made_of(0).contains(&flint));
    let weights = |faction: Option<&str>| {
        let faction = faction.map(|f| content.factions().id(f).expect(f));
        let weights = variant::weights(&content, sword, Source::Gear { level: 3, faction }, 3);
        let listed: Vec<MaterialId> = weights.iter().map(|(m, _)| *m).collect();
        assert_eq!(listed, sword.made_of(0));
        weights
    };
    let plain = weights(None);
    for ((m, plain), (_, theirs)) in plain.iter().zip(weights(Some("kobolds"))) {
        let first = if *m == copper { 400_000 } else { 0 };
        let want = first + plain * 60 / 100;
        assert!(theirs.abs_diff(want) <= 2, "{m:?}: {theirs}, not {want}");
    }
    assert_eq!(weights(Some("cult")), plain, "it favours none");
}

#[test]
fn a_late_material_counts_from_its_own_item_level() {
    // A material's loot weight counts from its own level: none below it, some at it.
    let content = builtin();
    let sword = content.object(content.object_id("long_sword").expect("long sword"));
    let ppm = |level, m: MaterialId| {
        let weights = variant::weights(&content, sword, Source::Loot, level);
        share(&weights, |w| w == m)
    };
    let mut late = 0;
    for (i, def) in content.materials().iter().enumerate() {
        let Some(found) = def.rarity.filter(|f| f.level > 1) else {
            continue;
        };
        let m = MaterialId(u16::try_from(i).expect("an id"));
        if ppm(u8::MAX, m) == 0 {
            continue; // never a long sword's
        }
        late += 1;
        assert_eq!(ppm(found.level - 1, m), 0, "{}", def.id);
        assert!(ppm(found.level, m) > 0, "{}", def.id);
    }
    assert!(late > 0, "some material comes late");
}
