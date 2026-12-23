//! Brewing (docs/dev/items.md "Brewing"): Alchemy's herb recipes as the design's table
//! gives them, a brew choosing nothing (its herbs taken from the pack, the dialog's plan naming
//! the potion truly), twenty minutes' work, the potion made known for what it is, no grade at any
//! margin, a failure spending the herbs for a murky draught and a failure by `fumble_by` for a brewer's
//! blunder, the refusals with no time, the mark, and a replay.

use super::craft_make::make_out_for_test;
use super::rigged::rig_recipe;
use crate::object::Stack;
use crate::skills::{SkillId, Trained};
use crate::test_support::{
    Scene, builtin, gives, pack_names, recipe, refuses, replays_and_saves, run as apply, scene,
    trained,
};
use crate::world::*;

/// The witch of [`still`], carrying nothing, with Alchemy at `value`.
fn world(value: u8) -> World {
    world_asking(value, "apple")
}

/// A cave with glowing fungus on five sides of a witch (a gather picks a cell over), the
/// showcase gardener's quest asking for `asked` (a fixed quest: its object is kept from the
/// start, `untakeable.rs`).
fn still(asked: &str) -> Scene {
    scene("#######\n#.FFF.#\n#.F@F.#\n#.....#\n#.....#\n#######")
        .level("ambient = [120, 120, 120, 0]")
        .legend('F', "terrain = \"fungus\"")
        .in_campaign("showcase")
        .character("human,witch")
        .edit(
            "quests",
            "target = \"apple\"",
            &format!("target = \"{asked}\""),
        )
}

/// [`world`], a quest asking for `asked` in place of apples.
fn world_asking(value: u8, asked: &str) -> World {
    let mut w = still(asked).world();
    let content = w.content.clone();
    let me = w.player_mut();
    me.edit(&content).hp_base = 1000;
    me.hp = 1000;
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    trained(&mut w, "alchemy", Some(value));
    w
}

fn alchemy(w: &World) -> SkillId {
    w.content.skill_id("alchemy").expect("alchemy")
}

fn nth_last(w: &World, back: usize) -> String {
    let all = w.messages();
    (all.iter().rev().nth(back)).map_or_else(String::new, |m| m.text.clone())
}

fn rows(w: &World) -> Vec<String> {
    (w.perception().recipes(alchemy(w)).into_iter())
        .map(|r| match r.unavailable {
            Some(why) => format!(
                "{}: {} ({})",
                r.name,
                crate::test_support::english_of(&w.content, &r.takes),
                crate::test_support::english_of(&w.content, &why.reason(&w.content))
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
fn a_brew_chooses_nothing_and_its_plan_names_the_potion_truly() {
    let mut w = world(20);
    gives(&mut w, "moonwort", 1);
    gives(&mut w, "glowcap", 1);
    gives(&mut w, "moonwort", 3);
    let id = recipe(&w, "potion_of_healing");
    let view = w.perception();
    assert!(view.craft_steps(id).is_empty(), "nothing to choose");
    let plan = view.craft_plan_en(id, &[]).expect("a plan");
    assert_eq!(plan.verb, "Brew");
    // Unknown to the player yet, the potion is still named: the recipe says what it makes.
    assert_eq!(plan.name, "a potion of healing");
    assert_eq!(plan.uses, "2 sprigs of moonwort");
    assert_eq!(plan.station, None);
    assert_eq!(plan.time, "about 20 minutes");
    assert_eq!(
        view.craft_plan_en(id, &[Some(0)]).err().as_deref(),
        Some("That is more than the work takes.")
    );
    // The first stacks are taken: one sprig from the first, one from the third.
    let start = w.state.time;
    apply(&mut w, "craft:potion_of_healing");
    assert_eq!(w.state.time.since(start).as_seconds(), 1200);
    assert_eq!(
        pack_names(&w),
        ["a glowcap", "2 sprigs of moonwort", "a potion of healing"]
    );
}

#[test]
fn a_brewed_potion_is_known_for_what_it_is_and_alchemy_is_marked() {
    let mut w = world(20);
    gives(&mut w, "moonwort", 2);
    let healing = w.content.object_id("potion_of_healing").expect("healing");
    assert!(w.lore().label(healing).is_some(), "unknown at first");
    // A margin of 0 brews it.
    make_out_for_test(&mut w, "potion_of_healing", &[], 0);
    assert!(w.lore().label(healing).is_none(), "the type is known");
    assert_eq!(pack_names(&w), ["a potion of healing"]);
    assert!(w.state.player().inventory[0].is_identified());
    assert_eq!(nth_last(&w, 0), "You have made a potion of healing.");
    // End to end, with the mark.
    let mut w = world(20);
    gives(&mut w, "glowcap", 3);
    apply(&mut w, "craft:potion_of_sustenance");
    let id = alchemy(&w);
    let marks = (w.state.player().skills.get(id)).expect("trained").marks;
    assert!(marks > 0, "marked, whatever came of it");
    let log = w.messages();
    let words: Vec<&str> = log.iter().map(|m| m.text.as_str()).collect();
    assert!(
        words.contains(&"You set to work on the potion of sustenance."),
        "{words:?}"
    );
}

#[test]
fn a_potion_has_no_grade_at_any_margin() {
    let mut w = world(20);
    gives(&mut w, "moonwort", 2);
    make_out_for_test(&mut w, "potion_of_healing", &[], 20);
    assert_eq!(pack_names(&w), ["a potion of healing"]);
    assert_eq!(nth_last(&w, 0), "You have made a potion of healing.");
    let stack = &w.state.player().inventory[0];
    assert_eq!(*stack, {
        let mut plain = Stack::one(stack.object);
        plain.identify();
        plain
    });
}

#[test]
fn a_failed_brew_spends_the_herbs_for_a_murky_draught_and_a_bad_failure_for_a_blunder() {
    let mut w = world(20);
    gives(&mut w, "moonwort", 7);
    make_out_for_test(&mut w, "potion_of_healing", &[], -1);
    assert_eq!(pack_names(&w), ["5 sprigs of moonwort", "a murky draught"]);
    assert_eq!(
        nth_last(&w, 1),
        "The brew clouds over and settles murky. That was not what you meant to make."
    );
    assert_eq!(nth_last(&w, 0), "You are left with a murky draught.");
    let murky = w.content.object_id("murky_draught").expect("murky");
    assert!(w.lore().label(murky).is_none(), "the brewer knows it");
    // One short of `fumble_by` is still a murky draught; failed by it, a brewer's blunder.
    let fumble_by = w.content.recipes().settings().fumble_by;
    assert_eq!(fumble_by, 10);
    make_out_for_test(&mut w, "potion_of_healing", &[], 1 - fumble_by);
    assert_eq!(nth_last(&w, 0), "You are left with a murky draught.");
    make_out_for_test(&mut w, "potion_of_healing", &[], -fumble_by);
    assert_eq!(
        pack_names(&w),
        [
            "a sprig of moonwort",
            "2 murky draughts",
            "a brewer's blunder"
        ]
    );
    assert_eq!(
        nth_last(&w, 1),
        "The brew seethes and turns a colour no book speaks of."
    );
    assert_eq!(nth_last(&w, 0), "You are left with a brewer's blunder.");
    // Essences are spent as herbs are.
    let mut w = world(100);
    gives(&mut w, "essence_of_fire", 1);
    gives(&mut w, "essence_of_lightning", 1);
    make_out_for_test(&mut w, "blasting_flask", &[], -1);
    assert_eq!(pack_names(&w), ["a murky draught"]);
}

#[test]
fn a_brew_is_refused_with_no_time_without_the_herbs_or_beyond_skill() {
    let mut w = world(20);
    gives(&mut w, "moonwort", 1);
    let rows = rows(&w);
    let antidote = "Potion of antidote: a sprig of feverfew, a glowcap, about 20 minutes (not \
                    enough sprigs of feverfew)";
    assert!(rows.iter().any(|r| r == antidote), "{rows:?}");
    let healing = (rows.iter())
        .find(|r| r.starts_with("Potion of healing"))
        .expect("listed");
    assert_eq!(
        healing,
        "Potion of healing: 2 sprigs of moonwort, about 20 minutes (not enough sprigs of moonwort)"
    );
    let full = (rows.iter())
        .find(|r| r.starts_with("Potion of full healing"))
        .expect("listed");
    assert!(full.ends_with("(beyond your skill)"), "{full}");
    for (text, words) in [
        (
            "craft:potion_of_healing",
            "You have too few sprigs of moonwort.",
        ),
        ("craft:potion_of_full_healing", "That is beyond your skill."),
    ] {
        refuses(&mut w, text, words);
    }
    trained(&mut w, "alchemy", Some(100));
    refuses(
        &mut w,
        "craft:flask_of_smoke",
        "You have too few essences of air.",
    );
    assert_eq!(pack_names(&w), ["a sprig of moonwort"]);
    // The untrained see none of them.
    let id = alchemy(&w);
    let rest: Vec<(SkillId, Trained)> = (w.player_mut().skills.iter())
        .filter(|(s, _)| *s != id)
        .collect();
    w.edit_player().skills = rest.into_iter().collect();
    assert!(w.perception().recipes(id).is_empty());
}

/// A recipe never uses up a quest's object (`untakeable.rs`): the brew is refused with no
/// time, the herbs kept.
#[test]
fn a_quests_herbs_are_never_brewed() {
    let mut w = world_asking(20, "moonwort");
    gives(&mut w, "moonwort", 2);
    refuses(
        &mut w,
        "craft:potion_of_healing",
        "You keep 2 sprigs of moonwort for a quest.",
    );
    assert_eq!(pack_names(&w), ["2 sprigs of moonwort"]);
}

#[test]
fn a_brew_from_gathered_herbs_replays() {
    // The witch as the scenario makes her: Alchemy and Herbalism trained, nothing carried.
    let w = still("apple").seed(3).world();
    let gathered = "gather:NW gather:N gather:NE gather:W gather:E";
    let (w, _) = replays_and_saves(w, &format!("{gathered} craft:potion_of_mana wait"));
    let made = pack_names(&w);
    let is_brew = |p: &String| p.contains("potion of mana") || p.contains("murky");
    assert!(made.iter().any(is_brew), "{made:?}");
}

/// The type of object `id` known (a flask's), as if identified.
fn knows(w: &mut World, id: &str) {
    let object = w.content.object_id(id).expect(id);
    w.learn_scroll(object);
}

#[test]
fn every_brew_makes_its_potion_or_flask_and_spends_its_inputs() {
    let content = builtin();
    let skill = content.skill_id("alchemy").expect("alchemy");
    for (_, r) in content.recipes().of(skill) {
        let Some(result) = &r.result else { continue };
        let id = &r.id;
        let mut w = world(200);
        for input in &r.inputs {
            let object = content.object(input.object().expect("an object input"));
            gives(&mut w, &object.id, input.count);
            knows(&mut w, &object.id);
        }
        make_out_for_test(&mut w, id, &[], 0);
        let pack = &w.state.player().inventory;
        assert_eq!(pack.len(), 1, "{id}: the inputs spent, {pack:?}");
        assert_eq!((pack[0].object, pack[0].count), (result.object, 1), "{id}");
        assert!(pack[0].is_identified(), "{id}");
        assert!(
            w.lore().label(result.object).is_none(),
            "{id}: its type known"
        );
    }
}

#[test]
fn a_flask_of_fire_spends_an_essence_and_a_bought_flask_of_oil() {
    let mut w = world(100);
    gives(&mut w, "flask_of_oil", 2);
    gives(&mut w, "essence_of_fire", 1);
    knows(&mut w, "flask_of_oil");
    rig_recipe(&mut w, "flask_of_fire", &[], 0);
    let start = w.state.time;
    apply(&mut w, "craft:flask_of_fire");
    assert_eq!(w.state.time.since(start).as_seconds(), 1200);
    assert_eq!(pack_names(&w), ["a flask of oil", "a flask of fire"]);
}

#[test]
fn an_unknown_flask_of_oil_is_no_input_until_identified() {
    // The flask of fire's row must not tell an unknown clear potion is oil.
    let mut w = world(100);
    gives(&mut w, "flask_of_oil", 1);
    gives(&mut w, "essence_of_fire", 1);
    let oil = w.content.object_id("flask_of_oil").expect("oil");
    assert!(w.lore().label(oil).is_some(), "a labelled potion type");
    let row = |w: &World| {
        (rows(w).into_iter())
            .find(|r| r.starts_with("Flask of fire"))
            .expect("listed")
    };
    let unknown = row(&w);
    assert!(unknown.ends_with("(not enough flasks of oil)"), "{unknown}");
    let start = w.state.time;
    refuses(
        &mut w,
        "craft:flask_of_fire",
        "You have too few flasks of oil.",
    );
    assert_eq!(w.state.player().inventory.len(), 2, "nothing spent");
    // Identified, it counts.
    w.learn_scroll(oil);
    let known = row(&w);
    assert!(!known.contains('('), "usable: {known}");
    apply(&mut w, "craft:flask_of_fire");
    assert_eq!(w.state.time.since(start).as_seconds(), 1200);
}

#[test]
fn every_essence_a_brew_takes_drops_from_some_creature_and_oil_and_tar_are_sold() {
    let content = builtin();
    let skill = content.skill_id("alchemy").expect("alchemy");
    let shops = content.shops();
    let dropped = |object| {
        (content.creature_defs().iter())
            .any(|c| (c.drops.iter()).any(|d| d.goods == crate::content::DropGoods::Object(object)))
    };
    let sold = |object| {
        (0..shops.defs().len()).any(|i| {
            let kind = crate::content::ShopId(i as u8);
            shops.get(kind).generated && shops.stocks(&content, kind, object)
        })
    };
    let mut essences = false;
    for (_, r) in content.recipes().of(skill) {
        for input in &r.inputs {
            let object = input.object().expect("an object input");
            let def = content.object(object);
            if def.id.starts_with("essence_of_") {
                essences = true;
                assert!(dropped(object), "{}: {} drops from nothing", r.id, def.id);
            } else if content.item_class(def.class).id == "potions" {
                assert!(sold(object), "{}: {} is sold nowhere", r.id, def.id);
            }
        }
    }
    assert!(essences, "some brew takes an essence");
}
