//! What an entry's ranks are made as, by a creature of the test's own.

use crate::lang::Phrase;
use crate::test_support::{builtin, english_of, refused_files, scene};

const FILE: &str = "data/creatures/zz_slab.toml";

/// A slab of level 10 whose greater rank stands at 30.
const SLAB: &str = r##"
[[creature]]
id = "zz_slab"
name = "slab"
glyph = "E"
fg = "#808080"
level = 10
xp = 60
weight = 1000
speed = 800
footsteps = 40
traits = ["elemental", "incorporeal"]
stats = { strength = 15, intelligence = 2 }
base_hp = 25
natural = { protection = 2, name = "stone" }
attack = { damage = "2d8", damage_type = "bludgeoning", name = "fist", verb = "pounds" }
burst = { damage = "3d6", damage_type = "fire", radius = 1, when = "dies", effect = "fireball" }

[[creature.rank]]
id = "greater"
level = 30
fg = "#ffffff"
weight = 5000
to_hit = 4
speed = 900
sheds = ["incorporeal"]
"##;

#[test]
fn a_rank_is_its_entry_grown_to_the_ranks_level() {
    let content = scene("").file(FILE, SLAB).content();
    let id = |id: &str| content.creature_id(id).expect(id);
    let [slab, greater] = ["zz_slab", "greater_zz_slab"].map(id);
    let def = content.creature(greater);
    let given = (
        def.name.as_str(),
        def.plural.as_str(),
        def.level,
        def.weight,
        def.speed,
    );
    assert_eq!(given, ("greater slab", "greater slabs", 30, 5000, 900));
    assert_eq!(def.xp, content.experience().guideline().xp(30));
    // Its own where the rank says nothing.
    assert_eq!((def.glyph, def.footsteps), ('E', 40));
    assert!(!content.kind_is(greater, "incorporeal") && content.kind_is(slab, "incorporeal"));
    // Twenty levels more: 0.4 Strength a level, three times the level's hit points, and dice one
    // step over the curve's, as the entry's are.
    use crate::stats::Stat::{Intelligence, Strength};
    let score = |stat| def.stats.score(stat);
    assert_eq!((score(Strength), def.base_hp), (23, 75));
    let attack = &def.attack.as_ref().expect("a fist").attack;
    assert_eq!(
        (attack.damage.to_string().as_str(), attack.to_hit),
        ("4d8", 4)
    );
    // The rank's: a mind by its level.
    let rank = &content.ranks()[def.ranked.as_ref().expect("a rank").rank];
    assert_eq!(
        i32::from(score(Intelligence)),
        rank.stats[&Intelligence].at(30)
    );
    assert_eq!((def.rarity, def.loot), (rank.rarity.id(), rank.loot));
    // One family, its words its entry's.
    assert_eq!(content.family_key(greater), "zz_slab");
    assert_eq!(content.family(greater), slab);
    assert_eq!(def.words(), "zz_slab");
}

#[test]
fn a_rank_that_cannot_be_made_is_refused() {
    let with = |from: &str, to: &str| SLAB.replace(from, to);
    refused_files(&[
        (FILE, with("\"greater\"", "\"zz\""), "zz"),
        (
            FILE,
            with("\"2d8\"", "\"7d7\""),
            "no step of the damage ladder is 7d7",
        ),
    ]);
}

#[test]
fn a_rank_is_named_and_said_by_its_entrys_words_in_every_language() {
    let content = builtin();
    let finnish = content.shown_language("fi").expect("fi");
    let said = |id: &str| finnish.phrase(&Phrase::id(id), "gen", content.lexicon());
    assert_eq!(
        said("creature:elder_fire_elemental"),
        "muinaisen tulenhengen"
    );
    let elder = content.creature_id("elder_fire_elemental").expect("elder");
    let elder = content.creature(elder);
    let verb = crate::lang::data_line(content.attack_verb(elder, 0, false));
    assert_eq!(english_of(&content, &verb), "burns");
}
