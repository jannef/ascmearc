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
callings = ["archer"]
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
    // Its entry's calling is not a rank's.
    assert!(content.creature_id("zz_slab+archer").is_some());
    assert_eq!(content.creature_id("greater_zz_slab+archer"), None);
    // One family, its words its entry's.
    assert_eq!(content.family_key(greater), "zz_slab");
    assert_eq!(content.family(greater), slab);
    assert_eq!(def.words(), "zz_slab");
}

/// A caster of level 20 with an aura and a rider, and what its elder rank, forty levels on, has of
/// its own.
const CASTER: &str = r##"
[[creature]]
id = "zz_caster"
name = "caster"
glyph = "M"
fg = "#808080"
level = 20
weight = 1000
first_sight = "A caster."
combat = "caster"
range = 6
spells = ["fear"]
mana = 60
skills = { spellcraft = 10 }
natural = { defence = 1, protection = 1, name = "skin" }
[creature.attack]
damage = "3d6"
damage_type = "cold"
name = "touch"
verb = "touches"
on_hit = [
    { drain = "toughness", points = 1, chance = 10, check = "toughness", difficulty = 14 },
    { status = "held", chance = 10, difficulty = 15 },
]
[creature.aura]
status = "sluggish"
radius = 2
check = "toughness"
difficulty = 13
touch = "Cold comes off {subject:the}."
[[creature.rank]]
id = "greater"
first_sight = "A greater caster."
level = 40
fg = "#ffffff"
weight = 1000
to_hit = 4
[[creature.rank]]
id = "elder"
name = "cold king"
first_sight = "A cold king."
level = 60
fg = "#ffffff"
weight = 1000
to_hit = 4
loot = 90
protection = 5
stats = { intelligence = 9 }
aura_severity = 3
spells = ["flame"]
on_hit = [{ drain = "toughness", points = 2, chance = 20, check = "toughness", difficulty = 30 }]
gaze = { range = 5, riders = [{ status = "transfixed", chance = 100, severity = 3 }] }
"##;

#[test]
fn a_ranks_craft_grows_and_what_it_says_is_its_own_instead() {
    let content = scene("")
        .file("data/creatures/zz_caster.toml", CASTER)
        .content();
    let made = |id: &str| content.creature(content.creature_id(id).expect(id));
    let [greater, elder] = ["greater_zz_caster", "elder_zz_caster"].map(made);
    // Twenty levels: 3 a level in a skill (up to the cap), 1.75 of mana, 0.1 of reach, 0.17 of a difficulty.
    let skill = |def: &crate::content::CreatureDef| def.skills.iter().map(|s| s.1.value).max();
    assert_eq!((skill(greater), skill(elder)), (Some(70), Some(100)));
    assert_eq!((greater.base_mana, greater.range), (95, 8));
    let aura = |def: &crate::content::CreatureDef| {
        let aura = def.aura.as_ref().expect("an aura");
        (aura.severity, aura.check.expect("a check").1)
    };
    assert_eq!((aura(greater), aura(elder)), ((1, 16), (3, 20)));
    let riders = |def: &crate::content::CreatureDef| {
        format!("{:?}", def.attack.as_ref().expect("a touch").on_hit)
    };
    assert_eq!(riders(greater).matches("chance: ").count(), 2);
    // Its own drain, not the entry's beside it; the hold it says nothing of is the entry's.
    assert_eq!(riders(elder).matches("Drain(").count(), 1);
    assert_eq!(riders(elder).matches("chance: ").count(), 2);
    let mind =
        |def: &crate::content::CreatureDef| def.stats.score(crate::stats::Stat::Intelligence);
    assert!(mind(elder) == 9 && mind(greater) > 9);
    assert_eq!((elder.loot, elder.name.as_str()), (90, "cold king"));
    assert_eq!(elder.plural, "cold kings");
    assert_eq!(elder.natural.as_ref().expect("a hide").protection, 5);
    assert!(elder.gaze.is_some() && greater.gaze.is_none());
    assert_eq!(
        elder.spells,
        content.spell_id("flame").into_iter().collect::<Vec<_>>()
    );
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
        // The entry's line would name it wrong.
        (
            FILE,
            with("base_hp = 25", "base_hp = 25\nfirst_sight = \"A slab.\""),
            "`first_sight` is needed",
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
    // A name of its own.
    assert_eq!(said("creature:elder_mummy_priest"), "muumiokuninkaan");
    let elder = content.creature_id("elder_fire_elemental").expect("elder");
    let elder = content.creature(elder);
    let verb = crate::lang::data_line(content.attack_verb(elder, 0, false));
    assert_eq!(english_of(&content, &verb), "burns");
}
