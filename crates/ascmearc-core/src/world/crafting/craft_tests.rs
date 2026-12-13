//! A profession's recipe rows and `craft:` (docs/dev/crafting.md; #1334): who sees which row,
//! what each takes in words, why one cannot be made now, the abilities menu's profession rows,
//! and `craft:` refused with no time.

use crate::ability::Ability;
use crate::content::ContentFiles;
use crate::object::Stack;
use crate::skills::{SkillId, Trained};
use crate::test_support::builtin;
use crate::world::*;
use std::sync::LazyLock;

/// The built-in content with two generic recipes: a long sword of stock, from Metalcraft 20, and
/// tipped arrows from arrows, from Metalcraft 0.
static FIXTURE: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/recipes/metalcraft/long_sword.toml",
        "[[recipe]]\nid = \"long_sword\"\nresult = { object = \"long_sword\" }\ndifficulty = 13\n\
         seconds = 3600\nstation = \"anvil\"\nfrom = 20\n[recipe.parts]\nblade = \"stock\"\n",
    );
    files.insert(
        "data/recipes/metalcraft/tipped.toml",
        "[[recipe]]\nid = \"tipped\"\nname = \"Tipped arrows\"\n\
         result = { object = \"arrow\", count = 5 }\ndifficulty = 10\nseconds = 600\n\
         inputs = [{ object = \"arrow\", count = 5 }]\n",
    );
    Arc::new(Content::load(&files).expect("fixture content is valid"))
});

/// A run of `scenario` as a human commoner carrying nothing, trained in no skill.
fn world(content: Arc<Content>, scenario: &str) -> World {
    let mut w = World::new(content.clone(), scenario, None).expect("world");
    let me = w.player_mut();
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.edit(&content).skills = Default::default();
    w
}

fn skill(w: &World, id: &str) -> SkillId {
    w.content.skill_id(id).expect(id)
}

fn train(w: &mut World, id: &str, value: u16) {
    let id = skill(w, id);
    let mut all: Vec<(SkillId, Trained)> = w.player_mut().skills.iter().collect();
    all.push((
        id,
        Trained {
            value: u8::try_from(value).unwrap_or(u8::MAX),
            marks: 0,
        },
    ));
    w.edit_player().skills = all.into_iter().collect();
}

fn give(w: &mut World, id: &str, count: u32) {
    let content = w.content.clone();
    let object = w.content.object_id(id).expect(id);
    w.edit_player()
        .inventory
        .push(Stack::new(object, count), &content);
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
fn the_built_in_rows_are_the_trained_with_what_they_take_and_why_not() {
    let content = builtin();
    let mut w = world(content.clone(), "showcase");
    // Untrained, no rows: every recipe is its skill's (#1387).
    assert!(rows(&w, "metalcraft").is_empty());
    assert!(rows(&w, "woodcraft").is_empty());
    train(&mut w, "metalcraft", 1);
    train(&mut w, "woodcraft", 1);
    assert_eq!(
        row(&w, "metalcraft", "Temper"),
        "Temper: a metal weapon or armour, an anvil, about 10 minutes (no anvil beside you)"
    );
    assert_eq!(
        [
            row(&w, "woodcraft", "Arrows"),
            row(&w, "woodcraft", "Crossbow bolts"),
            row(&w, "woodcraft", "Sling stones"),
            row(&w, "woodcraft", "Whittle"),
        ],
        [
            "Arrows: an arrowhead for each made or a shard or a block of flint or obsidian, a \
             billet, a knife, a bow ready, about 10 minutes (no knife)",
            "Crossbow bolts: an arrowhead for each made or a shard or a block of flint or \
             obsidian, a billet, a knife, a crossbow ready, about 10 minutes (no knife)",
            "Sling stones: a block of stone, about 10 minutes (no stone to hand)",
            "Whittle: a wooden weapon, a knife, about 10 minutes (no knife)",
        ]
    );
    // A knife: Whittle can be; the arrows still want a bow, the bolts a crossbow.
    give(&mut w, "knife", 1);
    assert!(row(&w, "woodcraft", "Arrows").ends_with("(no bow ready)"));
    assert!(row(&w, "woodcraft", "Crossbow bolts").ends_with("(no crossbow ready)"));
    assert_eq!(
        row(&w, "woodcraft", "Whittle"),
        "Whittle: a wooden weapon, a knife, about 10 minutes"
    );
    // Beside the forge's anvil, Temper can be.
    let mut w = world(content, "forge");
    train(&mut w, "metalcraft", 1);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(
        row(&w, "metalcraft", "Temper"),
        "Temper: a metal weapon or armour, an anvil, about 10 minutes"
    );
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
    train(&mut w, "metalcraft", 10);
    assert!(names(&w).contains(&"Temper".to_string()));
    assert!(names(&w).contains(&"Tipped arrows".to_string()));
    assert_eq!(
        row(&w, "metalcraft", "Long sword"),
        "Long sword: 3 ingots, an anvil, about 1 hour (beyond your skill)"
    );
    // At it: the anvil, then the stock, is what is missing.
    train(&mut w, "metalcraft", 20);
    assert!(row(&w, "metalcraft", "Long sword").ends_with("(no anvil beside you)"));
    // Five arrows to tip: none carried, then too few, then enough.
    assert_eq!(
        row(&w, "metalcraft", "Tipped arrows"),
        "Tipped arrows: 5 arrows, about 10 minutes (not enough arrows)"
    );
    give(&mut w, "arrow", 4);
    assert!(row(&w, "metalcraft", "Tipped arrows").ends_with("(not enough arrows)"));
    give(&mut w, "arrow", 1);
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
    train(&mut w, "metalcraft", 20);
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
    // Untrained: neither row, beside the anvil too (#1387).
    let view = w.perception();
    for row in [metal, wood] {
        assert!(!view.abilities().iter().any(|a| a.ability == row));
    }
    // Trained: both rows, usable; beside the anvil, no Temper of the Here group.
    train(&mut w, "metalcraft", 1);
    train(&mut w, "woodcraft", 1);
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
    let start = w.state.time;
    let said = |w: &mut World, text: &str, said: &str| {
        for action in crate::action::parse_actions(text).expect("parses") {
            w.apply(&action);
        }
        assert_eq!(w.state.time, start, "{text}");
        let last = (w.messages().iter().last()).map(|m| m.text.clone());
        assert_eq!(last.as_deref(), Some(said), "{text}");
    };
    // Untrained (#1387).
    said(&mut w, "craft:temper", "You are not trained in Metalcraft.");
    said(
        &mut w,
        "craft:long_sword:a",
        "You are not trained in Metalcraft.",
    );
    said(&mut w, "craft:cut:a", "You are not trained in Jewelcraft.");
    train(&mut w, "metalcraft", 1);
    said(&mut w, "craft:temper", "Temper is done from its own list.");
    said(&mut w, "craft:long_sword:a", "That is beyond your skill.");
    said(&mut w, "craft:moonblade", "You know no such recipe.");
}

#[test]
fn jewelcrafts_rows_are_cut_set_and_the_jewellery() {
    let mut w = world(FIXTURE.clone(), "showcase");
    let content = w.content.clone();
    w.edit_player().inventory.set_stacks(Vec::new(), &content);
    // Jewelcraft's are the trained's alone.
    assert!(rows(&w, "jewelcraft").is_empty());
    let jewel = skill(&w, "jewelcraft");
    w.edit_player().skills = [(
        jewel,
        Trained {
            value: 10,
            marks: 0,
        },
    )]
    .into_iter()
    .collect();
    assert_eq!(
        rows(&w, "jewelcraft"),
        [
            "Amber amulet: a lump of amber, about 1 hour (no resin to hand)",
            "Cut: a loose gem, about 30 minutes",
            "Gold amulet: a gold ingot, a cut gem, about 1 hour and 30 minutes (beyond your skill)",
            "Gold ring: a gold ingot, about 1 hour (beyond your skill)",
            "Iron ring: an iron ingot, about 1 hour (no metal to hand)",
            "Jade amulet: a block of jade, about 1 hour (no stone to hand)",
            "Set: an item and a cut gem, about 20 minutes (nothing to set a gem in)",
            "Silver ring: a silver ingot, about 1 hour (beyond your skill)"
        ]
    );
    let start = w.state.time;
    for action in crate::action::parse_actions("craft:set").expect("parses") {
        w.apply(&action);
    }
    assert_eq!(w.state.time, start);
    let last = (w.messages().iter().last()).map(|m| m.text.clone());
    assert_eq!(last.as_deref(), Some("You must choose the item."));
}
