//! What the classes' pools pay for: the ascetic's tricks on stamina (the ki tricks design, #846;
//! Ki removed, #3010): Flurry's second blows spend from level 1, Quivering palm a price instead of
//! a cooldown, Perfect self brings stamina back faster; and the bard's Inspiration (the
//! progression design §4.18, R4, #252): Inspire grants Inspiration and spends three of it (the
//! songs themselves are `song_tests.rs`'s), and Virtuoso's song costs nothing.

use super::class_active_tests::{
    active_cost, at_normal_speed, beside, held_stamina, reach, set_stamina, stamina, suffers, world,
};
use crate::ability::{Ability, Unavailable};
use crate::action::parse_actions;
use crate::character::CharacterSpec;
use crate::content::{Build, ClassActive, ResourceCost, ResourceId};
use crate::equipment::{free_slot, slots_taken};
use crate::object::Stack;
use crate::replay::Replay;
use crate::test_support::{builtin, last, run};
use crate::world::*;

fn resource(w: &World, id: &str) -> ResourceId {
    w.content().resource_id(id).expect(id)
}

fn held(w: &World, id: &str) -> Option<u16> {
    (w.state.player().rare().resources.get(resource(w, id))).map(|p| p.value)
}

fn set(w: &mut World, id: &str, value: u16) {
    let r = resource(w, id);
    w.player_mut().rare_mut().resources.set(r, value);
}

/// Why the player cannot use `ability` now, as the abilities menu has it; `None` without it.
fn own(w: &World, ability: Ability) -> Option<Option<Unavailable>> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == ability)
        .map(|a| a.unavailable)
}

/// A human of `class` as a run starts them in the showcase (seed 7), with their kit and the
/// creation picks of chance.
fn fresh(class: &str) -> World {
    let content = builtin();
    let spec: CharacterSpec = format!("human,male,{class}").parse().expect("a character");
    World::start_run(content, "showcase", Some(7), Some(&spec), None, true).expect("world")
}

/// An ascetic with nothing in hand at `level`.
fn ascetic(level: u8) -> World {
    let mut w = world("ascetic");
    let content = w.content.clone();
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
    if level > 1 {
        reach(&mut w, level);
    }
    at_normal_speed(&mut w);
    w
}

#[test]
fn perfect_self_brings_stamina_back_faster() {
    let mut w = ascetic(60);
    w.player_forgets("inner_calm");
    let player = w.state.player;
    let stamina = stamina(&w);
    let with = w.resource_rate(player, stamina);
    w.player_forgets("perfect_self");
    assert!(with > w.resource_rate(player, stamina), "{with}");
}

/// What each second blow of a flurry costs, by Flurry's data, and in which pool.
fn flurry_cost(w: &World) -> ResourceCost {
    let mods = w.state.player().talent_mods(w.content());
    mods.martial.flurry_cost.expect("Flurry's cost")
}

#[test]
fn a_flurrys_second_blow_spends_its_stamina() {
    let mut w = ascetic(1);
    let cost = flurry_cost(&w);
    assert_eq!(cost.resource, stamina(&w), "paid in stamina");
    set_stamina(&mut w, 5);
    let kobold = beside(&mut w, "kobold", 500);
    let player = w.state.player;
    assert!(w.flurry(player, kobold, &mut Vec::new()).is_some());
    assert_eq!(held_stamina(&w), Some(5 - cost.amount));
}

#[test]
fn short_of_stamina_there_is_no_flurry() {
    let mut w = ascetic(1);
    let short = flurry_cost(&w).amount - 1;
    set_stamina(&mut w, short);
    let kobold = beside(&mut w, "kobold", 500);
    let player = w.state.player;
    assert!(w.flurry(player, kobold, &mut Vec::new()).is_none());
    assert_eq!(held_stamina(&w), Some(short));
}

#[test]
fn an_attack_with_stamina_flurries_for_its_price() {
    let mut w = ascetic(1);
    set_stamina(&mut w, 5);
    beside(&mut w, "kobold", 500);
    run(&mut w, "move:E");
    let cost = flurry_cost(&w).amount;
    assert_eq!(held_stamina(&w), Some(5 - cost));
}

/// A level-50 ascetic with a kobold east, holding `stamina`.
fn palm(stamina: u16) -> World {
    let mut w = ascetic(50);
    beside(&mut w, "kobold", 500);
    set_stamina(&mut w, stamina);
    w.perceive(&mut Vec::new());
    w
}

#[test]
fn quivering_palm_is_refused_short_of_stamina() {
    let cost = active_cost(&ascetic(1), "quivering_palm");
    let mut w = palm(cost.amount - 1);
    assert_eq!(cost.resource, stamina(&w), "paid in stamina");
    let palm = Ability::Class(ClassActive::QuiveringPalm);
    assert_eq!(own(&w, palm), Some(Some(Unavailable::Short(stamina(&w)))));
    let turn = w.state.turn;
    run(&mut w, "use:quivering_palm:E");
    assert_eq!(last(&w), "You are short of breath.");
    assert_eq!(
        (w.state.turn, held_stamina(&w)),
        (turn, Some(cost.amount - 1))
    );
}

#[test]
fn quivering_palm_with_a_weapon_in_hand_is_refused_before_the_spend() {
    let cost = active_cost(&ascetic(1), "quivering_palm").amount;
    let mut w = palm(cost);
    let content = w.content().clone();
    let dagger = content.object_id("dagger").expect("a dagger");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(Stack::new(dagger, 1), &content);
    let item = me.inventory.len() - 1;
    let slot = free_slot(&content, me.equipment(), dagger).expect("a free slot");
    me.edit(&content)
        .inventory
        .put_on(&slots_taken(&content, dagger, slot), item, &content);
    let turn = w.state.turn;
    run(&mut w, "use:quivering_palm:E");
    assert_eq!(last(&w), "Your hands are not free.");
    assert_eq!((w.state.turn, held_stamina(&w)), (turn, Some(cost)));
}

#[test]
fn quivering_palm_spends_its_stamina() {
    let cost = active_cost(&ascetic(1), "quivering_palm").amount;
    let mut w = palm(cost);
    let palm = Ability::Class(ClassActive::QuiveringPalm);
    assert_eq!(own(&w, palm), Some(None));
    let turn = w.state.turn;
    run(&mut w, "use:quivering_palm:E");
    assert!(w.state.turn > turn);
    assert_eq!(held_stamina(&w), Some(0));
}

#[test]
fn inspire_spends_inspiration() {
    // Music from the class: Inspire, and its pool, empty, from level 1 (#2792).
    let mut w = fresh("bard");
    assert_eq!(
        held(&w, "inspiration"),
        Some(0),
        "Inspire: Inspiration, empty"
    );
    let inspire = Ability::Song(w.content().songs().id("inspire").expect("Inspire"));
    // A kill of the bard's own builds a point.
    let player = w.state.player;
    w.gain_resource(player, Build::Kill);
    assert_eq!(held(&w, "inspiration"), Some(1));
    // Holding three, those are spent and the mana is left alone, even with none.
    set(&mut w, "inspiration", 3);
    w.player_mut().mana = 0;
    assert_eq!(own(&w, inspire), Some(None));
    let turn = w.state.turn;
    run(&mut w, "sing:inspire");
    assert!(w.state.turn > turn, "a chat's time");
    assert_eq!(
        (held(&w, "inspiration"), w.state.player().mana),
        (Some(0), 0)
    );
    assert!(suffers(&w, w.state.player, "inspired"));
    // Two inspiration and plenty of mana: no song (one cost, no fallback).
    set(&mut w, "inspiration", 2);
    w.player_mut().mana = 20;
    let short = Unavailable::Short(resource(&w, "inspiration"));
    assert_eq!(own(&w, inspire), Some(Some(short)));
    // Virtuoso: a greater song for nothing, the inspiration kept.
    reach(&mut w, 60);
    set(&mut w, "inspiration", 5);
    w.player_mut().mana = 0;
    run(&mut w, "sing:inspire");
    assert!(suffers(&w, w.state.player, "inspired_greatly"));
    assert_eq!(held(&w, "inspiration"), Some(5));
}

/// A run of `class` that takes `text`, and whether its replay verifies to the same state.
fn replays(class: &str, text: &str) -> bool {
    let mut w = fresh(class);
    let mut replay = Replay::new(&w);
    for action in parse_actions(text).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content().clone())
        .expect("the replay verifies");
    verified.state_hash() == w.state_hash()
}

#[test]
fn quivering_palm_replays() {
    // A kobold east of the ascetic to strike, and the palm's stamina spent on it.
    let east = fresh("ascetic").player_pos().step(Dir::E);
    let text = format!(
        "xp:3000000 levelup:auto summon:kobold@{},{} use:quivering_palm:E wait",
        east.x, east.y
    );
    assert!(replays("ascetic", &text));
}

#[test]
fn inspiration_replays() {
    assert!(replays(
        "bard",
        "xp:3000000 levelup:auto sing:inspire wait sing:inspire"
    ));
}
