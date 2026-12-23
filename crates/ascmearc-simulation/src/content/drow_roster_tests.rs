//! The drow: their stance toward the others, and how they fight: venomed bolts and
//! blades, priestesses calling demons, gear worn and none wielded.

use super::gear_roll_tests::{holds_what_takes_a_slot, rolls_no_weapon};
use crate::test_support::{builtin, noticing, rig_trial, run, said, scene};
use crate::world::World;

/// A lit corridor of `map` with the player, hard to kill, at `@` and the drow of type `drow` at
/// `d`, each aware of the other, rigged so that what the first turn does is `wanted`: the world
/// after it.
fn first_turn(map: &str, drow: &str, wanted: impl Fn(&World) -> bool) -> World {
    let drow = format!("creature = \"{drow}\"");
    let mut w = noticing(scene(map).legend('d', &drow).world());
    rig_trial(&mut w, |w| run(w, "wait"), |w, _| wanted(w));
    run(&mut w, "wait");
    w
}

const FAR: &str = "##########\n#@.....d.#\n##########\n";

/// Whether the player has status `status`.
fn has(w: &World, status: &str) -> bool {
    let id = w.content().status_id(status).expect(status);
    w.state().player().effects.has(id)
}

fn is_told(w: &World, line: &str) {
    assert!(said(w).iter().any(|m| m.contains(line)), "{:?}", said(w));
}

/// A poisoned bolt from afar that sends the player to sleep.
#[test]
fn a_drow_crossbowmans_bolt_and_its_drug_are_told() {
    let w = first_turn(FAR, "drow_crossbowman", |w| has(w, "drowsy"));
    is_told(&w, "The drow crossbowman shoots a poisoned bolt.");
    is_told(&w, "You feel terribly drowsy.");
}

/// Up close, a blow of the warrior's envenomed sword that poisons.
#[test]
fn a_drow_warriors_venom_is_told() {
    let near = "######\n#@d..#\n######\n";
    let w = first_turn(near, "drow_warrior", |w| has(w, "poisoned"));
    is_told(&w, "You feel sick.");
}

/// A priestess calls forth demons, who stand with the drow, and is told so.
#[test]
fn a_drow_priestess_calls_forth_demons_of_her_own() {
    let called = |w: &World| {
        let actors = w.state().actors.values();
        let called = actors.filter(|a| a.rare().summoner.is_some());
        (called.map(|a| (a.creature, a.faction(w.content())))).collect::<Vec<_>>()
    };
    let w = first_turn(FAR, "drow_priestess", |w| !called(w).is_empty());
    is_told(&w, "calls forth");
    let drow = w.content().factions().id("drow");
    for (creature, faction) in called(&w) {
        assert!(w.content().kind_is(creature, "demon"));
        assert_eq!(faction, drow);
    }
}

#[test]
fn the_drow_wear_their_gear_and_wield_none() {
    let content = builtin();
    assert!(content.kinds_tagged("drow").count() > 1);
    for drow in content.kinds_tagged("drow") {
        let id = &content.creature(drow).id;
        assert!(rolls_no_weapon(&content, drow), "{id}");
        assert!(holds_what_takes_a_slot(&content, drow), "{id}");
    }
}
