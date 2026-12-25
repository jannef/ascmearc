//! The species tables: a race's as written, a creature type's
//! derived at load from its own fields and `data/rules/polymorph.toml` `[derive]`.

use super::{Content, ContentFiles};
use crate::dice::Dice;
use crate::stats::{PerStat, Stat};
use std::sync::LazyLock;

/// The derivation's numbers for these tests: half the distance from the average, a quarter of
/// the hit points and mana, beasts kin to beasts.
const RULES: &str = r#"
[derive]
stat_percent = 50
hp_percent = 25
mana_percent = 25
kin = { beast = "kin_beast" }
"#;

/// A shapeling (Strength 22, Toughness 4, the rest average, 42 hit points beyond Toughness) and
/// a dwarven sapper, of the dwarf race; and a dwarven seer with eyes of its own.
const CREATURES: &str = r##"
[[creature]]
id = "shapeling"
level = 1
xp = 1
name = "shapeling"
glyph = "s"
fg = "#808080"
faction = "vermin"
traits = ["beast"]
vision = "normal"
sight = 6
ears = 0
weight = 20000
base_hp = 42
stats = { strength = 22, toughness = 4 }

[[creature]]
id = "dwarven_sapper"
level = 1
xp = 1
name = "dwarven sapper"
glyph = "h"
fg = "#808080"
faction = "vermin"
race = "dwarf"
sight = 6
ears = 0
weight = 60000
stats = {}

[[creature]]
id = "dwarven_seer"
level = 1
xp = 1
name = "dwarven seer"
glyph = "h"
fg = "#808080"
faction = "vermin"
race = "dwarf"
vision = "low_light"
sight = 6
ears = 0
weight = 60000
stats = {}
"##;

static CONTENT: LazyLock<Content> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.insert("data/rules/polymorph.toml", RULES);
    files.insert("data/creatures/zz_species_test.toml", CREATURES);
    Content::load(&files).expect("test content is valid")
});

/// The species table of creature type `id`.
fn species_of(id: &str) -> &'static super::RaceDef {
    let content = &*CONTENT;
    let id = content.creature_id(id).expect("a test creature");
    content.people(content.people_of(id))
}

#[test]
fn species_of_a_type_derives_stats_from_average() {
    // Strength 22 is 12 over the average, Toughness 4 six under: half of each.
    let mut want = PerStat::splat(Dice::fixed(0));
    want[Stat::Strength] = Dice::fixed(6);
    want[Stat::Toughness] = Dice::fixed(-3);
    assert_eq!(species_of("shapeling").stats, want);
}

#[test]
fn species_of_a_type_with_race_is_that_race() {
    assert_eq!(Some(species_of("dwarven_sapper")), CONTENT.race("dwarf"));
}

#[test]
fn species_hp_is_base_hp_percent() {
    // A quarter of 42 is 10.5: a half rounds up.
    assert_eq!(species_of("shapeling").hp, 11);
}

#[test]
fn species_of_a_beast_holds_its_kin_talent() {
    assert_eq!(species_of("shapeling").talents, ["kin_beast"]);
}

#[test]
fn a_met_kobold_is_of_the_played_ones_people_under_any_template() {
    let content = crate::test_support::builtin();
    let kobold = content.creature_id("kobold").expect("kobolds");
    let bones = (content.with_template(kobold, "skeleton")).expect("a kobold's skeleton");
    let people = content.race_people("kobold");
    assert_eq!(Some(content.people_of(kobold)), people);
    assert_eq!(Some(content.people_of(bones)), people);
}

#[test]
fn every_orc_and_hobgoblin_is_of_its_people() {
    let content = crate::test_support::builtin();
    for (tag, race) in [("orc", "orc"), ("hobgoblin", "hobgoblin")] {
        let tag = content.trait_id(tag).expect(tag);
        let types: Vec<_> = (content.creature_defs().iter())
            .filter(|c| c.traits.has(tag))
            .collect();
        assert!(!types.is_empty());
        for def in types {
            let id = content.creature_id(&def.id).expect("a type");
            let people = &content.people(content.people_of(id)).id;
            assert_eq!(people, race, "{}", def.id);
        }
    }
}

#[test]
fn a_type_that_adds_to_its_peoples_resistance_is_told_with_one_total() {
    let content = crate::test_support::builtin();
    let matron = content.creature(content.creature_id("drow_matron").expect("the matron"));
    let poison = content.damage_type_id("poison").expect("poison");
    assert_eq!(content.born_resist(matron), [(poison, 50)]);
}

#[test]
fn a_type_has_its_peoples_eyes_unless_it_names_its_own() {
    let eyes = |id: &str| {
        let def = CONTENT.creature(CONTENT.creature_id(id).expect(id));
        CONTENT.vision_profiles()[CONTENT.vision_of(def)]
            .id
            .as_str()
    };
    assert_eq!(
        Some(eyes("dwarven_sapper")),
        CONTENT.race("dwarf").map(|r| &*r.vision)
    );
    assert_eq!(eyes("dwarven_seer"), "low_light");
}

#[test]
fn a_type_has_its_peoples_size_unless_it_names_its_own() {
    let content = crate::test_support::builtin();
    let size = |id: &str| {
        let id = content.creature_id(id).expect(id);
        content
            .size(content.size_of(content.creature(id)))
            .id
            .as_str()
    };
    assert_eq!((size("goblin"), size("goblin_chief")), ("small", "medium"));
}
