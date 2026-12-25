//! Wedging a door shut: a turn's work for those trained in Woodcraft;
//! a creature that opens doors must kick the door in instead; the player opens it as usual; the
//! wedge is saved, hashed, and replays.

use crate::ability::Ability;
use crate::skills::Effect;
use crate::stats::{PerStat, Stats};
use crate::test_support::{refuses, replays_and_saves, run, scene, times_said, trained};
use crate::world::*;

const DOOR: Pos = Pos::new(4, 3);

/// A hall split by a statue and a door, the player a human `class`; the hobgoblin sees the player
/// over the statue, and its way round is the door beside the player.
fn hall(class: &str) -> World {
    scene("#########\n#...#...#\n#k..=@..#\n#...+...#\n#########")
        .level("ambient = [120, 120, 120, 0]")
        .legend('k', "creature = \"hobgoblin\"")
        .legend('=', "terrain = \"statue\"")
        .legend('+', "terrain = \"door_closed\"")
        .character(&format!("human,{class}"))
        .seed(7)
        .world()
}

/// The hall, the player a tough human with Woodcraft `woodcraft` (none: untrained).
fn world(woodcraft: Option<u8>) -> World {
    let mut w = hall("commoner");
    trained(&mut w, "woodcraft", woodcraft);
    let mut me = w.edit_player();
    me.hp_base = 1000;
    me.stats = Stats::new(PerStat::splat(10), PerStat::splat(10));
    drop(me);
    let me = w.player_mut();
    (me.hp, me.mana) = (me.max_hp(), 0);
    w
}

fn terrain(w: &World) -> String {
    let (level, _) = w.ground_truth();
    w.content().terrain(level.terrain[DOOR]).id.clone()
}

fn wedged(w: &World) -> Option<u8> {
    w.state().current().wedged.get(&DOOR).copied()
}

#[test]
fn wedging_is_woodcrafts_and_refused_without_it() {
    let mut w = hall("commoner");
    trained(&mut w, "woodcraft", None);
    assert!(!Ability::Wedge.had_by(w.state().player(), w.content()));
    refuses(&mut w, "wedge:SW", "You do not know how to wedge a door.");
    trained(&mut w, "woodcraft", Some(50));
    let listed = w.perception().abilities();
    assert!(listed.iter().any(|a| a.ability == Ability::Wedge));
    refuses(&mut w, "wedge:E", "There is no closed door there to wedge.");
    assert!(run(&mut w, "wedge:SW")[0].took_turn);
    assert_eq!(times_said(&w, "You drive a wedge under the door."), 1);
    assert!(wedged(&w).is_some());
    refuses(&mut w, "wedge:SW", "That door is wedged already.");
}

#[test]
fn a_wedge_holds_by_the_wedgers_woodcraft() {
    let mut w = world(Some(100));
    let points = (w.state.player()).skill_effect(w.content(), Effect::Wedge);
    assert!(points > 0);
    run(&mut w, "wedge:SW");
    assert_eq!(wedged(&w).map(i32::from), Some(points));
}

/// The hobgoblin put beside the door, on its own side (no walk across the hall).
fn hobgoblin_at_the_door(w: &mut World) -> ActorId {
    let hob = (w.state.actors.values())
        .find(|a| w.content.creature(a.creature).id == "hobgoblin")
        .map(|a| a.id)
        .expect("the hobgoblin");
    w.state.actors.get_mut(&hob).expect("there").pos = Pos::new(3, 3);
    hob
}

/// The events of `turns` waits.
fn waits(w: &mut World, turns: usize) -> Vec<Event> {
    (0..turns)
        .flat_map(|_| w.apply(&Action::Wait).events)
        .collect()
}

#[test]
fn a_door_opening_creature_opens_a_plain_door() {
    let mut w = world(Some(50));
    hobgoblin_at_the_door(&mut w);
    let events = waits(&mut w, 3);
    assert!(
        (events.iter()).any(|e| matches!(e, Event::DoorOpened { .. })),
        "{events:?}"
    );
}

#[test]
fn a_door_opening_creature_kicks_a_wedged_door_and_never_opens_it() {
    let mut w = world(Some(50));
    w.apply(&Action::Wedge(Dir::SW));
    hobgoblin_at_the_door(&mut w);
    let events = waits(&mut w, 3);
    assert!(
        !(events.iter()).any(|e| matches!(e, Event::DoorOpened { .. })),
        "{events:?}"
    );
    assert!(
        (events.iter()).any(|e| matches!(e, Event::DoorKicked { .. } | Event::DoorBroken { .. })),
        "{events:?}"
    );
}

/// The wedged door, the hobgoblin beside it, the run seed rigged so that its kick in the next
/// wait breaks it.
fn kicked_in_by_the_hobgoblin() -> World {
    let mut w = world(Some(50));
    w.apply(&Action::Wedge(Dir::SW));
    hobgoblin_at_the_door(&mut w);
    crate::test_support::rig_trial(
        &mut w,
        |w| waits(w, 1),
        |_, events| (events.iter()).any(|e| matches!(e, Event::DoorBroken { .. })),
    );
    waits(&mut w, 1);
    w
}

#[test]
fn a_creatures_kick_breaks_a_wedged_door_to_floor() {
    let w = kicked_in_by_the_hobgoblin();
    assert_eq!(terrain(&w), "floor");
}

#[test]
fn a_wedge_is_gone_with_the_door_a_creature_breaks() {
    let w = kicked_in_by_the_hobgoblin();
    assert_eq!(wedged(&w), None);
}

#[test]
fn the_player_opens_a_wedged_door_as_usual() {
    let mut w = world(Some(50));
    w.apply(&Action::Wedge(Dir::SW));
    let out = w.apply(&Action::Open(Dir::SW));
    assert!(out.took_turn);
    assert_eq!(terrain(&w), "door_open");
    assert_eq!(wedged(&w), None);
    assert!(
        w.messages()
            .iter()
            .any(|m| m.text == "You pull the wedge free and open the door.")
    );
}

/// The door wedged by Woodcraft 200, the player's next kick at it (`door/kick/4,3`, a
/// `below` of the door's sturdiness and the wedge's points) rigged to draw `drawn`.
fn wedged_and_kicked(drawn: impl Fn(u32) -> u32) -> World {
    let mut w = world(Some(200));
    w.apply(&Action::Wedge(Dir::SW));
    let door = w.content().terrain_id("door_closed").expect("door");
    let sturdiness = (w.content().terrain(door).kicked_in).expect("a door that breaks");
    let wedge = wedged(&w).expect("wedged");
    assert!(wedge > 0);
    let force = u32::from(w.kick_force(w.state.player));
    let n = u32::from(sturdiness) + u32::from(wedge);
    crate::test_support::rig(&mut w, "door/kick/4,3", |r| r.below(n) == drawn(force));
    w.apply(&Action::Kick(Dir::SW));
    w
}

#[test]
fn a_kick_at_a_wedged_door_breaks_it_on_a_draw_in_its_sturdiness_and_wedge_under_the_strength() {
    let w = wedged_and_kicked(|force| force - 1);
    assert_eq!(terrain(&w), "floor");
}

#[test]
fn a_kick_at_a_wedged_door_holds_on_a_draw_of_the_strength() {
    let w = wedged_and_kicked(|force| force);
    assert_eq!(terrain(&w), "door_closed");
}

#[test]
fn a_wedge_is_gone_with_the_door_the_player_breaks() {
    let w = wedged_and_kicked(|force| force - 1);
    assert_eq!(wedged(&w), None);
}

/// A creature's kick at a door counts what makes the player's mightier: here Mighty kick, on a
/// draw its bare Strength does not break.
#[test]
fn a_creatures_kick_counts_its_talents() {
    let mut w = world(Some(200));
    w.apply(&Action::Wedge(Dir::SW));
    let hob = hobgoblin_at_the_door(&mut w);
    let content = w.content.clone();
    let door = content.terrain_id("door_closed").expect("door");
    let sturdiness = (content.terrain(door).kicked_in).expect("a door that breaks");
    let n = u32::from(sturdiness) + u32::from(wedged(&w).expect("wedged"));
    let actor = w.state.actors.get_mut(&hob).expect("there");
    actor.take_talent(&content, "mighty_kick", None);
    let strength = u32::from(actor.effective_stats().score(crate::stats::Stat::Strength));
    crate::test_support::rig(&mut w, "door/kick/4,3", |r| r.below(n) == strength);
    waits(&mut w, 1);
    assert_eq!(terrain(&w), "floor");
}

#[test]
fn a_wedge_and_a_kick_at_it_replay_and_save() {
    let (w, loaded) = replays_and_saves(hall("ranger"), "wedge:SW wait");
    assert!(wedged(&w).is_some());
    assert_eq!(wedged(&loaded), wedged(&w));
    let (w, _) = replays_and_saves(hall("ranger"), "wedge:SW kick:SW");
    let mut before = hall("ranger");
    run(&mut before, "wedge:SW");
    assert!(w.state.time > before.state.time, "kicked, not refused");
    assert_eq!(times_said(&w, "You drive a wedge under the door."), 1);
}
