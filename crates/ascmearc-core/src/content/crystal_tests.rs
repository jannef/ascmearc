//! The crystals' table (`data/crystals.toml`): the built-in one
//! loads with its never-rows kept, every creature and affix has the colour the rows say, and the
//! loader refuses what would leave an affix that could never be enchanted.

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
        assert!(def.stackable, "{}", c.id);
        assert_eq!(def.name, format!("{} crystal", c.name));
    }
}

#[test]
fn every_affix_has_a_colour_and_a_word_and_a_creature_its_first_tags() {
    let content = builtin();
    let crystals = content.crystals();
    for def in content.affixes().all() {
        assert!(
            crystals.colour_of_affix(&content, &def.id).is_some(),
            "{} ({})",
            def.id,
            def.category
        );
        assert!(
            crystals.family_word(&def.category).is_some(),
            "{}",
            def.category
        );
    }
    // A creature is the first colour whose tags it carries.
    for def in content.creature_defs() {
        let Some(id) = content.creature_id(&def.id) else {
            continue;
        };
        let got = crystals.colour_of(&content, id).map(|c| c.id.clone());
        let want = (crystals.colours.iter())
            .find(|c| c.tags.iter().any(|t| content.kind_is(id, t)))
            .map(|c| c.id.clone());
        assert_eq!(got, want, "{}", def.id);
    }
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
            assert!(content.trait_id(tag).is_some(), "{}: {tag}", c.id);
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
    let rows = [
        (lost, "acid_damage"),
        (lost, "no colour"),
        (tags, "no:tag"),
        ((object, "object = \"long_sword\""), "must stack"),
        ((object, "object = \"no_such_thing\""), "no_such_thing"),
        (willpower, "willpower"),
        (willpower, "word"),
        (
            ("id = \"gold\"", "id = \"black\""),
            "duplicate crystal colour id `black`",
        ),
        (("salvage_chance = 3", "salvage_chance = 101"), "0 to 100"),
        ((heart, "heart = \"soul_fetter\""), "two of the `materials`"),
        (
            (fetter, "fetter = \"crystal_red\""),
            "two of the `materials`",
        ),
        ((marks, "marks = 0"), "`marks` must be at least 1"),
        ((marks, "marks = 0"), "data/crystals.toml:"),
    ];
    crate::test_support::refused(&rows.map(|((from, to), said)| ("crystals", from, to, said)));
}
