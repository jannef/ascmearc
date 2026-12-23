//! Hide gear by hand (docs/dev/items.md "Routes"): the shields, armour, helmets,
//! cloaks, gloves, boots, and clothing Woodcraft makes with a knife, the greyings, and the ingot a
//! stock input takes.

use super::craft::RecipeLack;
use super::rigged::{bare, rig_recipe};
use crate::test_support::{
    gives, gives_pieces, last_text as said, pack_names, recipe, refuses, run as apply, scene,
    skill_marks, trained,
};
use crate::world::*;

/// The built-in content with a bare room. The player (a craftsperson) carries nothing and has
/// Woodcraft at 50.
fn world() -> World {
    let mut w = scene("#######\n#.....#\n#..@..#\n#.....#\n#######")
        .level("ambient = [120, 120, 120, 0]")
        .start("character = { race = \"human\", class = \"craftsperson\" }")
        .world();
    bare(&mut w);
    trained(&mut w, "woodcraft", Some(50));
    w
}

fn row_lack(w: &World, id: &str) -> Option<RecipeLack> {
    let def = w.content.recipe(recipe(w, id));
    let rows = w.perception().recipes(def.skill);
    let row = rows.iter().find(|r| r.id == recipe(w, id)).expect("listed");
    row.unavailable
}

#[test]
fn a_leather_jerkin_is_made_of_three_hides_with_a_knife_in_an_hour() {
    let mut w = world();
    gives(&mut w, "knife", 1);
    gives_pieces(&mut w, "leather", 4);
    let picks = [Some(1)];
    let plan = (w.perception())
        .craft_plan_en(recipe(&w, "leather_jerkin"), &picks)
        .expect("a plan");
    assert_eq!(plan.verb, "Make");
    assert_eq!(plan.uses, "3 leather hides");
    rig_recipe(&mut w, "leather_jerkin", &picks, 0);
    let start = w.state.time;
    apply(&mut w, "craft:leather_jerkin:b");
    assert_eq!(w.state.time.since(start).as_seconds(), 3600);
    let made = ["a knife", "a leather hide", "a leather jerkin"];
    assert_eq!(pack_names(&w), made, "{}", said(&w));
    assert!(w.state.player().inventory[2].is_identified());
    assert!(skill_marks(&w, "woodcraft") > Some(0));
}

#[test]
fn a_fur_cloak_is_of_pelts_and_a_travelling_cloak_of_a_hide() {
    let mut w = world();
    gives(&mut w, "knife", 1);
    gives_pieces(&mut w, "fur", 2);
    gives_pieces(&mut w, "leather", 1);
    let fur = (w.perception())
        .craft_plan_en(recipe(&w, "fur_cloak"), &[Some(1)])
        .expect("a plan");
    assert_eq!(fur.uses, "2 fur pelts");
    assert_eq!(fur.name, "a fur cloak");
    let leather = (w.perception())
        .craft_plan_en(recipe(&w, "travelling_cloak"), &[Some(2)])
        .expect("a plan");
    assert_eq!(leather.uses, "a leather hide");
    assert_eq!(leather.name, "a travelling cloak");
}

#[test]
fn hide_gear_greys_without_a_knife() {
    let mut w = world();
    gives_pieces(&mut w, "leather", 4);
    assert_eq!(row_lack(&w, "leather_jerkin"), Some(RecipeLack::Knife));
    refuses(&mut w, "craft:leather_jerkin:a", "You have no knife.");
    gives(&mut w, "knife", 1);
    assert_eq!(row_lack(&w, "leather_jerkin"), None);
}

#[test]
fn studded_leather_and_hobnailed_boots_are_made_with_an_iron_ingot() {
    // Studded leather's studs and hobnailed boots' nails are a stock input, an ingot of any
    // metal: the wizard's input step takes the iron ingot (`input_fits`) and spends it.
    for (id, hides) in [("studded_leather", 5), ("hobnailed_boots", 1)] {
        let mut w = world();
        trained(&mut w, "woodcraft", Some(200));
        gives(&mut w, "knife", 1);
        gives_pieces(&mut w, "leather", hides);
        gives_pieces(&mut w, "iron", 1);
        let def = w.content.recipe(recipe(&w, id));
        let iron = &w.state.player().inventory[2];
        assert!(
            super::craft::input_fits(w.lore(), &def.inputs[0], iron),
            "{id}"
        );
        assert_eq!(row_lack(&w, id), None, "{id}");
        apply(&mut w, &format!("craft:{id}:b,c"));
        let made = w.content.object_id(id).expect(id);
        let pack = &w.state.player().inventory;
        let objects: Vec<_> = pack.iter().map(|s| s.object).collect();
        let knife = w.content.object_id("knife").expect("knife");
        // The hides and the ingot are spent: the knife and what was made are left.
        assert_eq!(objects, [knife, made], "{id}: {}", said(&w));
    }
}
