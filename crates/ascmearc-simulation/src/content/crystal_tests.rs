//! The crystals' table (`data/crystals.toml`): the built-in one
//! keeps its never-rows, a creature and an affix has the first colour of its rows, and the loader
//! refuses what would leave an affix that could never be enchanted.

use crate::content::Crystals;
use crate::content::table::tests::refused_rules;
use crate::test_support::builtin;

#[test]
fn the_colours_keep_the_owners_two_rules() {
    let content = builtin();
    let crystals = content.crystals();
    let has = |colour: &str, family: &str| {
        let c = crystals.colour(colour).expect(colour);
        c.families.iter().any(|f| f == family)
    };
    // Blue is never life; red is never mana.
    assert!(!has("blue", "life") && !has("blue", "life_regeneration"));
    for f in ["mana", "mana_regeneration", "mana_cost"] {
        assert!(!has("red", f), "{f}");
    }
    for c in &crystals.colours {
        let def = content.object(c.object);
        assert_eq!(def.name, format!("{} crystal", c.name));
    }
}

/// A creature's colour is the first in file order one of whose tags it carries, whichever of its
/// tags that is; a creature of none has none.
#[test]
fn a_creature_has_the_first_colour_of_its_tags() {
    let content = builtin();
    let mut crystals = content.crystals().clone();
    let colour_of = |crystals: &Crystals, creature: &str| {
        let creature = content.creature_id(creature).expect(creature);
        crystals.colour_of(&content, creature).map(|c| c.id.clone())
    };
    let tagged = [&["spider"][..], &["orc", "sapient"], &["sapient"]];
    let ids: Vec<String> = crystals.colours.iter().map(|c| c.id.clone()).collect();
    for (i, colour) in crystals.colours.iter_mut().enumerate() {
        let tags = tagged.get(i).copied().unwrap_or_default();
        colour.tags = tags.iter().map(ToString::to_string).collect();
    }
    assert_eq!(colour_of(&crystals, "kobold").as_ref(), Some(&ids[1]));
    assert_eq!(colour_of(&crystals, "large_spider").as_ref(), Some(&ids[0]));
    assert_eq!(colour_of(&crystals, "rat"), None);
}

/// Every family a colour names, and every `[[family]]`, is some affix's category.
#[test]
fn every_family_is_an_affix_category() {
    let content = builtin();
    let crystals = content.crystals();
    let is = |f: &str| content.affixes().all().iter().any(|a| a.category == f);
    for c in &crystals.colours {
        for f in &c.families {
            assert!(is(f), "{}: {f}", c.id);
        }
    }
    for (f, _) in &crystals.families {
        assert!(is(f), "[[family]] {f}");
    }
}

/// Every tag a colour names is carried by some creature of the built-in content (not a loader
/// check: a content set without a campaign, as some tests load, may lack a tag's creatures).
#[test]
fn every_colours_tag_is_carried() {
    let content = builtin();
    for c in &content.crystals().colours {
        for tag in &c.tags {
            let id = content.trait_id(tag).expect("a loaded tag");
            assert!(content.kinds_with(id).next().is_some(), "{}: {tag}", c.id);
        }
    }
}

#[test]
fn the_loader_refuses_a_category_in_no_colour_an_unknown_tag_and_a_loose_object() {
    let (heart, fetter) = ("heart = \"heart_crystal\"", "fetter = \"soul_fetter\"");
    let (object, marks) = ("object = \"crystal_gold\"", "marks = 12");
    // `acid_damage` is green's alone.
    let lost = (
        "\"poison_resistance\", \"acid_damage\", ",
        "\"poison_resistance\", ",
    );
    let willpower = (
        "[[family]]\ncategory = \"willpower\"\nword = \"willpower\"\n",
        "",
    );
    let tags = (
        "tags = [\"fey\", \"summoner\"]",
        "tags = [\"fey\", \"no:tag\"]",
    );
    refused_rules::<Crystals>(&[
        (lost.0, lost.1, "`acid_damage` is in no colour"),
        (tags.0, tags.1, "unknown trait `no:tag`"),
        (object, "object = \"long_sword\"", "must stack"),
        (
            object,
            "object = \"no_such_thing\"",
            "unknown object `no_such_thing`",
        ),
        (
            willpower.0,
            willpower.1,
            "`willpower` has no [[family]] word",
        ),
        (
            "id = \"gold\"",
            "id = \"black\"",
            "duplicate crystal colour id `black`",
        ),
        ("salvage_chance = 3", "salvage_chance = 101", "0 to 100"),
        (heart, "heart = \"soul_fetter\"", "two of the `materials`"),
        (fetter, "fetter = \"crystal_red\"", "two of the `materials`"),
        (marks, "marks = 0", "`marks` must be at least 1"),
    ]);
}
