//! A profession's recipe rows and `craft:` (docs/dev/items.md): who sees which row,
//! what each takes in words, why one cannot be made now, the abilities menu's profession rows,
//! and `craft:` refused with no time.

use crate::ability::Ability;
use crate::skills::SkillId;
use crate::test_support::{builtin, english_of, gives, refuses, trained};
use crate::world::turn::rigged::bare;
use crate::world::*;

/// The showcase as a human commoner carrying nothing, trained in no skill.
fn world() -> World {
    let mut w = World::new(builtin(), "showcase", None).expect("world");
    bare(&mut w);
    w.edit_player().skills = Default::default();
    w
}

fn skill(w: &World, id: &str) -> SkillId {
    w.content.skill_id(id).expect(id)
}

/// The row of profession `id` named `name`, `Name: takes (why)`.
fn row(w: &World, id: &str, name: &str) -> String {
    let rows = w.perception().recipes(skill(w, id));
    let row = rows.iter().find(|r| r.name == name).expect(name);
    let said = format!("{name}: {}", english_of(&w.content, &row.takes));
    match row.unavailable {
        Some(why) => format!(
            "{said} ({})",
            english_of(&w.content, &why.reason(&w.content))
        ),
        None => said,
    }
}

#[test]
fn a_row_says_what_the_work_takes_and_why_it_cannot_be_done() {
    let mut w = world();
    trained(&mut w, "alchemy", Some(1));
    trained(&mut w, "woodcraft", Some(1));
    trained(&mut w, "jewelcraft", Some(10));
    for (profession, name, says) in [
        ("alchemy", "Potion of full healing", "(beyond your skill)"),
        (
            "woodcraft",
            "Arrows",
            "Arrows: a wood billet, a knife, a bow ready, about 10 minutes (no knife)",
        ),
        (
            "woodcraft",
            "Flaming arrows",
            "Flaming arrows: an arrow for each made, a flask of oil, about 10 minutes (not \
             enough arrows)",
        ),
        (
            "woodcraft",
            "Sling stones",
            "Sling stones: about 10 minutes",
        ),
        (
            "jewelcraft",
            "Set",
            "Set: an item and a cut gem, about 20 minutes (nothing to set a gem in)",
        ),
    ] {
        let row = row(&w, profession, name);
        assert!(row.ends_with(says), "{row}");
    }
    // The knife, then the launcher ready, then the billet.
    gives(&mut w, "knife", 1);
    assert!(row(&w, "woodcraft", "Arrows").ends_with("(no bow ready)"));
    assert!(row(&w, "woodcraft", "Crossbow bolts").ends_with("(no crossbow ready)"));
}

#[test]
fn the_abilities_menu_lists_a_row_per_profession_trained() {
    let content = builtin();
    let mut w = world();
    let wood = Ability::Profession(skill(&w, "woodcraft"));
    let listed = |w: &World| {
        let all = w.perception().abilities();
        (all.iter()).any(|a| a.ability == wood && a.unavailable.is_none())
    };
    assert!(!listed(&w));
    trained(&mut w, "woodcraft", Some(1));
    assert!(listed(&w));
    assert_eq!(w.perception().ability_name(wood), "Woodcraft…");
    assert_eq!(
        english_of(&content, &wood.description(&content)),
        "Your arrows and bolts, and your other ammunition."
    );
}

#[test]
fn crafting_untrained_unknown_or_out_of_reach_is_refused_with_no_time() {
    let mut w = world();
    refuses(&mut w, "craft:arrows", "You are not trained in Woodcraft.");
    refuses(&mut w, "craft:cut:a", "You are not trained in Jewelcraft.");
    trained(&mut w, "alchemy", Some(1));
    refuses(
        &mut w,
        "craft:potion_of_full_healing",
        "That is beyond your skill.",
    );
    refuses(&mut w, "craft:moonblade", "You know no such recipe.");
}
