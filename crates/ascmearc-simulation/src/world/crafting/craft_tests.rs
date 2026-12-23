//! A profession's recipe rows and `craft:` (docs/dev/items.md): who sees which row,
//! what each takes in words, why one cannot be made now, the abilities menu's profession rows,
//! and `craft:` refused with no time.

use super::rigged::bare;
use crate::ability::Ability;
use crate::skills::SkillId;
use crate::test_support::{builtin, gives, refuses, scene, trained};
use crate::world::*;
use std::sync::LazyLock;

/// The built-in content with two generic recipes: a long sword of stock, from Metalcraft 20, and
/// tipped arrows from arrows, from Metalcraft 0.
static FIXTURE: LazyLock<Arc<Content>> = LazyLock::new(|| {
    scene("")
        .file(
            "data/recipes/metalcraft/long_sword.toml",
            "[[recipe]]\nid = \"long_sword\"\nresult = { object = \"long_sword\" }\n\
             difficulty = 13\nseconds = 3600\nstation = \"anvil\"\nfrom = 20\n\
             [recipe.parts]\nblade = \"stock\"\n",
        )
        .file(
            "data/recipes/metalcraft/tipped.toml",
            "[[recipe]]\nid = \"tipped\"\nname = \"Tipped arrows\"\n\
             result = { object = \"arrow\", count = 5 }\ndifficulty = 10\n\
             seconds = 600\ninputs = [{ object = \"arrow\", count = 5 }]\n",
        )
        .content()
});

/// A run of `scenario` as a human commoner carrying nothing, trained in no skill.
fn world(content: Arc<Content>, scenario: &str) -> World {
    let mut w = World::new(content, scenario, None).expect("world");
    bare(&mut w);
    w.edit_player().skills = Default::default();
    w
}

fn skill(w: &World, id: &str) -> SkillId {
    w.content.skill_id(id).expect(id)
}

/// The row of profession `id` named `name`, as [`rows`] says it.
fn row(w: &World, id: &str, name: &str) -> String {
    (rows(w, id).into_iter())
        .find(|r| r.starts_with(&format!("{name}: ")))
        .expect(name)
}

/// The rows of profession `id`, `Name: takes (why)`.
fn rows(w: &World, id: &str) -> Vec<String> {
    let content = w.content.clone();
    (w.perception().recipes(skill(w, id)).into_iter())
        .map(|r| match r.unavailable {
            Some(why) => format!(
                "{}: {} ({})",
                r.name,
                crate::test_support::english_of(&w.content, &r.takes),
                crate::test_support::english_of(&content, &why.reason(&content))
            ),
            None => format!(
                "{}: {}",
                r.name,
                crate::test_support::english_of(&w.content, &r.takes)
            ),
        })
        .collect()
}

#[test]
fn a_built_in_row_says_what_the_work_takes() {
    let mut w = world(builtin(), "showcase");
    trained(&mut w, "metalcraft", Some(1));
    trained(&mut w, "woodcraft", Some(1));
    trained(&mut w, "jewelcraft", Some(10));
    for (profession, name, says) in [
        (
            "metalcraft",
            "Temper",
            "Temper: a metal weapon or armour, an anvil, about 10 minutes (no anvil beside you)",
        ),
        (
            "woodcraft",
            "Arrows",
            "Arrows: an arrowhead for each made or a shard or a block of flint or obsidian, a \
             billet, a knife, a bow ready, about 10 minutes (no knife)",
        ),
        (
            "woodcraft",
            "Sling stones",
            "Sling stones: a block of stone, about 10 minutes (no stone to hand)",
        ),
        (
            "woodcraft",
            "Whittle",
            "Whittle: a wooden weapon, a knife, about 10 minutes (no knife)",
        ),
        (
            "jewelcraft",
            "Set",
            "Set: an item and a cut gem, about 20 minutes (nothing to set a gem in)",
        ),
    ] {
        assert_eq!(row(&w, profession, name), says);
    }
}

#[test]
fn a_knife_carried_whittles_and_the_fletchings_still_want_their_launchers() {
    let mut w = world(builtin(), "showcase");
    trained(&mut w, "woodcraft", Some(1));
    gives(&mut w, "knife", 1);
    assert!(row(&w, "woodcraft", "Arrows").ends_with("(no bow ready)"));
    assert!(row(&w, "woodcraft", "Crossbow bolts").ends_with("(no crossbow ready)"));
    assert!(!row(&w, "woodcraft", "Whittle").contains('('));
}

#[test]
fn beside_the_anvil_temper_can_be_done() {
    let mut w = world(builtin(), "forge");
    trained(&mut w, "metalcraft", Some(1));
    w.apply(&Action::Move(Dir::E));
    assert!(!row(&w, "metalcraft", "Temper").contains('('));
}

#[test]
fn the_untrained_see_no_rows_and_the_trained_what_is_beyond_them() {
    let mut w = world(FIXTURE.clone(), "showcase");
    let names = |w: &World| -> Vec<String> {
        (w.perception().recipes(skill(w, "metalcraft")).into_iter())
            .map(|r| r.name)
            .collect()
    };
    assert!(names(&w).is_empty());
    // Trained below the long sword's `from`: listed, beyond them.
    trained(&mut w, "metalcraft", Some(19));
    assert!(names(&w).contains(&"Temper".to_string()));
    assert!(names(&w).contains(&"Tipped arrows".to_string()));
    assert_eq!(
        row(&w, "metalcraft", "Long sword"),
        "Long sword: 3 ingots, an anvil, about 1 hour (beyond your skill)"
    );
    // At it: the anvil, then the stock, is what is missing.
    trained(&mut w, "metalcraft", Some(20));
    assert!(row(&w, "metalcraft", "Long sword").ends_with("(no anvil beside you)"));
    // Five arrows to tip: none carried, then too few, then enough.
    assert_eq!(
        row(&w, "metalcraft", "Tipped arrows"),
        "Tipped arrows: 5 arrows, about 10 minutes (not enough arrows)"
    );
    gives(&mut w, "arrow", 4);
    assert!(row(&w, "metalcraft", "Tipped arrows").ends_with("(not enough arrows)"));
    gives(&mut w, "arrow", 1);
    assert_eq!(
        row(&w, "metalcraft", "Tipped arrows"),
        "Tipped arrows: 5 arrows, about 10 minutes"
    );
}

#[test]
fn a_stock_part_wants_a_piece_the_profession_works_that_the_part_may_be_made_of() {
    let mut w = world(FIXTURE.clone(), "forge");
    let content = w.content.clone();
    w.apply(&Action::Move(Dir::E));
    trained(&mut w, "metalcraft", Some(20));
    let sword = |w: &World| row(w, "metalcraft", "Long sword");
    assert!(sword(&w).ends_with("(no metal to hand)"), "{}", sword(&w));
    // Hardwood is no metal; iron is.
    let wood = w.content.material_id("hardwood").expect("hardwood");
    let billet = crate::piece::make(&w.content, wood, 2).expect("a billet");
    w.edit_player().inventory.push(billet, &content);
    assert!(sword(&w).ends_with("(no metal to hand)"));
    let iron = w.content.material_id("iron").expect("iron");
    let ingot = crate::piece::make(&w.content, iron, 1).expect("an ingot");
    w.edit_player().inventory.push(ingot, &content);
    assert_eq!(sword(&w), "Long sword: 3 ingots, an anvil, about 1 hour");
}

#[test]
fn the_abilities_menu_lists_a_row_per_profession_and_no_temper_whittle_or_fletch() {
    let content = builtin();
    let mut w = world(content.clone(), "forge");
    w.apply(&Action::Move(Dir::E));
    let metal = Ability::Profession(skill(&w, "metalcraft"));
    let wood = Ability::Profession(skill(&w, "woodcraft"));
    // Untrained: neither row, beside the anvil too.
    let view = w.perception();
    for row in [metal, wood] {
        assert!(!view.abilities().iter().any(|a| a.ability == row));
    }
    // Trained: both rows, usable; beside the anvil, no Temper of the Here group.
    trained(&mut w, "metalcraft", Some(1));
    trained(&mut w, "woodcraft", Some(1));
    let view = w.perception();
    for row in [metal, wood] {
        assert!(
            view.abilities()
                .iter()
                .any(|a| a.ability == row && a.unavailable.is_none())
        );
    }
    let names: Vec<String> = (view.abilities().iter())
        .map(|a| view.ability_name(a.ability).into_owned())
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    assert!(
        names.contains(&"Metalcraft…") && names.contains(&"Woodcraft…"),
        "{names:?}"
    );
    for gone in ["Temper", "Whittle", "Fletch", "Metalcraft", "Woodcraft"] {
        assert!(!names.contains(&gone), "{gone} in {names:?}");
    }
    assert_eq!(
        crate::messages::english_msg(&content, &metal.description(&content)),
        "Your recipes as a smith."
    );
}

#[test]
fn crafting_untrained_built_in_unknown_or_out_of_reach_is_refused_with_no_time() {
    let mut w = world(FIXTURE.clone(), "forge");
    // Untrained.
    refuses(&mut w, "craft:temper", "You are not trained in Metalcraft.");
    refuses(
        &mut w,
        "craft:long_sword:a",
        "You are not trained in Metalcraft.",
    );
    refuses(&mut w, "craft:cut:a", "You are not trained in Jewelcraft.");
    trained(&mut w, "metalcraft", Some(1));
    refuses(&mut w, "craft:temper", "Temper is done from its own list.");
    refuses(&mut w, "craft:long_sword:a", "That is beyond your skill.");
    refuses(&mut w, "craft:moonblade", "You know no such recipe.");
}
