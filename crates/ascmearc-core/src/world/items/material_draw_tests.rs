//! How often items are made of each material (#1191): the base material
//! dominates, a material that suits the item poorly is rare and an odd one very rare, and a
//! creature's faction favours its own materials within the item's construction list. How often
//! found loot is of its own material is a balance probe (`loot_own_material_*`, `cargo xtask
//! balance`), as is how often a skeleton warrior's arms are bronze.

use crate::content::{Content, Fit, MaterialId, ObjectDef};
use crate::rng::Rng;
use crate::variant::{self, PER_MILLION, Source};

fn builtin() -> Content {
    Content::builtin().expect("built-in content")
}

/// The share of `weights` in parts per million that `which` picks.
fn share(weights: &[(MaterialId, u32)], which: impl Fn(MaterialId) -> bool) -> u32 {
    (weights.iter())
        .filter(|(m, _)| which(*m))
        .map(|(_, w)| w)
        .sum()
}

#[test]
fn the_base_material_dominates_and_odd_ones_are_very_rare() {
    // Exact, from the weights of every object that may be made of another material.
    let content = builtin();
    let mut checked = 0;
    for def in content.object_defs() {
        for source in [Source::Loot, Source::gear(1), Source::gear(20)] {
            for level in [1, 3, 5, 10, 20, 40] {
                let weights = variant::weights(&content, def, source, level);
                if weights.is_empty() {
                    continue;
                }
                checked += 1;
                let total = share(&weights, |_| true);
                assert!(
                    (PER_MILLION - 100..PER_MILLION + 100).contains(&total),
                    "{}: {total}",
                    def.id
                );
                let own = share(&weights, |m| m == def.material());
                assert!(own >= 800_000, "{} at {level}: {own} own", def.id);
                if level <= 5 && matches!(source, Source::Loot) {
                    assert!(own >= 880_000, "{} at {level}: {own} own", def.id);
                }
                let fit_of = |m: MaterialId| variant::fit(def, content.material(m));
                let odd = share(&weights, |m| m != def.material() && fit_of(m) == Fit::Odd);
                assert!(odd < 10_000, "{} at {level}: {odd} odd", def.id);
            }
        }
    }
    assert!(checked > 300, "{checked}");
}

#[test]
fn tin_long_swords_and_wool_rings_are_odd() {
    let content = builtin();
    let object = |id: &str| content.object(content.object_id(id).expect(id));
    let material = |id: &str| content.material(content.material_id(id).expect(id));
    let fit = |o: &str, m: &str| variant::fit(object(o), material(m));
    assert_eq!(fit("long_sword", "tin"), Fit::Odd);
    assert_eq!(fit("long_sword", "bronze"), Fit::Good);
    assert_eq!(fit("long_sword", "copper"), Fit::Poor);
    assert_eq!(fit("gold_ring", "wool"), Fit::Odd);
    assert_eq!(fit("gold_ring", "silver"), Fit::Good);
    assert_eq!(fit("gold_ring", "bone"), Fit::Good);
    assert_eq!(fit("chain_mail", "tin"), Fit::Poor);
    // Odd stays possible: nothing found is ruled out by its fit.
    let ring = object("gold_ring");
    let wool = content.material_id("wool").expect("wool");
    let weights = variant::weights(&content, ring, Source::Loot, 1);
    let ppm = weights.iter().find(|(m, _)| *m == wool).expect("wool").1;
    assert!((1..100).contains(&ppm), "{ppm}");
}

#[test]
fn a_faction_favours_its_materials_within_the_list() {
    let content = builtin();
    let faction = |id: &str| content.factions().id(id).expect(id);
    let material = |id: &str| content.material_id(id).expect(id);
    let object = |id: &str| content.object(content.object_id(id).expect(id));
    let gear = |f: &str| Source::Gear {
        level: 3,
        faction: Some(faction(f)),
    };
    let ppm = |def: &ObjectDef, source, m: &str| {
        let weights = variant::weights(&content, def, source, 3);
        assert_eq!(
            weights.iter().map(|(m, _)| *m).collect::<Vec<_>>(),
            def.made_of(0),
            "{}: the list is the item's own",
            def.id
        );
        (weights.iter())
            .find(|(w, _)| *w == material(m))
            .map_or(0, |(_, w)| *w)
    };
    // An orc's spear is mostly bone; a goblin's short sword often bronze.
    let spear = object("spear");
    let orc_bone = ppm(spear, gear("orcs"), "bone");
    assert!(orc_bone > 500_000, "{orc_bone}");
    assert!(ppm(spear, Source::gear(3), "bone") < 100_000);
    assert!(ppm(object("short_sword"), gear("goblins"), "bronze") > 300_000);
    // The dead of the barrows carry bronze.
    assert!(ppm(object("long_sword"), gear("undead"), "bronze") > 400_000);
    // Never a material the item cannot be made of: no bone or flint long sword for a kobold,
    // whose copper still counts.
    let sword = object("long_sword");
    for m in ["bone", "flint"] {
        assert!(!sword.made_of(0).contains(&material(m)), "{m}");
        assert_eq!(ppm(sword, gear("kobolds"), m), 0);
    }
    assert!(ppm(sword, gear("kobolds"), "copper") >= 100_000);
    // A faction with no favourites draws as gear does.
    let plain = Source::Gear {
        level: 3,
        faction: Some(faction("cult")),
    };
    assert_eq!(
        variant::weights(&content, sword, plain, 3),
        variant::weights(&content, sword, Source::gear(3), 3)
    );
}

/// The material [`variant::draw`] gives a skeleton warrior's first gear line's weapon on
/// `rng`, after the line's own draws (its chance, its pick, its magic chance: the order
/// `gear::roll` draws them in), drawn as `source` has it; `None` when the line gives no plain
/// weapon on it.
fn first_arm_material(
    content: &Content,
    rng: &mut Rng,
    source: impl Fn(&crate::content::CreatureDef) -> Source,
) -> Option<MaterialId> {
    let def = content.creature(content.creature_id("skeleton_warrior").expect("skeleton"));
    let line = &def.gear.lines[0];
    if !rng.chance(u32::from(line.chance)) {
        return None;
    }
    let picked = match line.one_of.len() {
        0 | 1 => 0,
        n => rng.index(n),
    };
    if line.magic > 0 && rng.chance(u32::from(line.magic)) {
        return None;
    }
    let object = line.one_of[picked].0.first()?.object;
    if content.object(object).attack.is_none() || object != content.grimoire_or(rng, object) {
        return None;
    }
    let made = variant::draw(content, rng, content.object(object), source(def), 3);
    Some(made.map_or(content.object(object).material(), |p| {
        content.material_id(&p.of).expect("a material")
    }))
}

#[test]
fn rolled_creature_gear_draws_its_material_by_its_tribe() {
    // A gear stream under which the skeleton's first arm is bronze by the undead's favoured
    // materials and would not be by the plain gear draw: the roll makes it bronze.
    let content = builtin();
    let skeleton = content.creature_id("skeleton_warrior").expect("skeleton");
    let bronze = content.material_id("bronze").expect("bronze");
    let tribe = |d: &crate::content::CreatureDef| Source::Gear {
        level: d.level,
        faction: d.faction,
    };
    let plain = |d: &crate::content::CreatureDef| Source::Gear {
        level: d.level,
        faction: None,
    };
    let mut rng = crate::test_support::rigged_stream("gear/test/tribe", |rng| {
        let mut twin = rng.clone();
        first_arm_material(&content, rng, tribe) == Some(bronze)
            && first_arm_material(&content, &mut twin, plain) != Some(bronze)
    });
    let pack = crate::gear::roll(&content, &mut rng, skeleton, 3);
    let arm = (pack.items.iter())
        .find(|s| content.object(s.object).attack.is_some())
        .expect("an arm");
    assert_eq!(arm.parts(&content)[0].material, bronze);
}

#[test]
fn the_late_materials_arrive_rare_at_their_own_item_level() {
    // #2046: a material's weight counts from its own level, so mithril (20), adamantium (30),
    // and dragonbone (16) are very rare where they first appear and grow from there.
    let content = builtin();
    let sword = content.object(content.object_id("long_sword").expect("long sword"));
    let id = |m: &str| content.material_id(m).expect(m);
    let ppm = |level, m: &str| {
        let weights = variant::weights(&content, sword, Source::Loot, level);
        share(&weights, |w| w == id(m))
    };
    // Nothing below its own level; under 1 % of long swords where it first appears.
    for (m, from) in [("dragonbone", 16), ("mithril", 20), ("adamantium", 30)] {
        assert_eq!(ppm(from - 1, m), 0, "{m}");
        assert!((1..10_000).contains(&ppm(from, m)), "{m}: {}", ppm(from, m));
    }
    // Then more often with each item level: at 40 about one long sword in 23 is mithril and one
    // in 57 adamantium (the wiki's materials page says so), more again at 60.
    let at_40 = (ppm(40, "mithril"), ppm(40, "adamantium"));
    assert!((40_000..46_000).contains(&at_40.0), "{at_40:?}");
    assert!((16_000..20_000).contains(&at_40.1), "{at_40:?}");
    assert!(ppm(60, "mithril") > at_40.0 && ppm(60, "adamantium") > at_40.1);
}
