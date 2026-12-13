//! Wedging a door shut (#1027): a turn's work for those trained in Woodcraft;
//! a creature that opens doors must kick the door in instead; the player opens it as usual; the
//! wedge is saved, hashed, and replays.

use crate::ability::Ability;
use crate::action::parse_actions;
use crate::content::ContentFiles;
use crate::replay::Replay;
use crate::skills::{SkillId, Trained};
use crate::stats::{PerStat, Stats};
use crate::test_support::last_text as last_message;
use crate::world::*;
use std::sync::LazyLock;

/// A hall split by iron bars and a door; the hobgoblin sees the player through the bars, and its way round is the door beside the player.
const HALL: &str = "\
#########
#...#...#
#k..=@..#
#...+...#
#########
";

const DOOR: Pos = Pos::new(4, 3);

static FIXTURE: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_wedge.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n{HALL}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"k\" = {{ terrain = \"floor\", creature = \"hobgoblin\" }}\n             \"=\" = {{ terrain = \"statue\" }}\n"
        ),
    );
    files.insert(
        "scenarios/test_wedge.toml",
        "name = \"T\"\nstart_level = \"test_wedge\"\n\
         character = { race = \"human\", gender = \"female\", class = \"ranger\" }\n",
    );
    files.insert(
        "scenarios/test_wedge_plain.toml",
        "name = \"T\"\nstart_level = \"test_wedge\"\n\
         character = { race = \"human\", gender = \"female\", class = \"commoner\" }\n",
    );
    Arc::new(Content::load(&files).expect("fixture content is valid"))
});

/// The hall, the player a tough human with Woodcraft `woodcraft` (none: untrained).
fn world(woodcraft: Option<u16>) -> World {
    let mut w = World::new(FIXTURE.clone(), "test_wedge_plain", Some(7)).expect("world");
    let content = w.content.clone();
    let id: SkillId = w.content.skill_id("woodcraft").expect("Woodcraft");
    let me = w.player_mut();
    me.edit(&content).hp_base = 1000;
    me.hp = 1000;
    me.edit(&content).stats = Stats::new(PerStat::splat(10), PerStat::splat(10));
    let rest: Vec<_> = me
        .edit(&content)
        .skills
        .iter()
        .filter(|(s, _)| *s != id)
        .collect();
    me.edit(&content).skills = rest
        .into_iter()
        .chain(woodcraft.map(|value| {
            (
                id,
                Trained {
                    value: u8::try_from(value).unwrap_or(u8::MAX),
                    marks: 0,
                },
            )
        }))
        .collect();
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
    let mut w = world(None);
    assert!(!Ability::Wedge.had_by(w.state().player(), w.content()));
    let out = w.apply(&Action::Wedge(Dir::SW));
    assert!(!out.took_turn);
    assert_eq!(wedged(&w), None);
    let mut w = world(Some(50));
    assert!(Ability::Wedge.had_by(w.state().player(), w.content()));
    assert!(
        w.perception()
            .abilities()
            .iter()
            .any(|a| a.ability == Ability::Wedge)
    );
    // No door that way, and a door only once.
    assert!(!w.apply(&Action::Wedge(Dir::E)).took_turn);
    assert!(w.apply(&Action::Wedge(Dir::SW)).took_turn);
    assert_eq!(last_message(&w), "You drive a wedge under the door.");
    assert!(wedged(&w).is_some());
    assert!(!w.apply(&Action::Wedge(Dir::SW)).took_turn);
    assert_eq!(last_message(&w), "That door is wedged already.");
}

#[test]
fn woodcraft_adds_to_the_wedge() {
    for (value, points) in [(0, 0), (100, 8), (200, 12)] {
        let mut w = world(Some(value));
        w.apply(&Action::Wedge(Dir::SW));
        assert_eq!(wedged(&w), Some(points), "Woodcraft {value}");
    }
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
    let force = u32::from(w.kick_force());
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

#[test]
fn a_wedge_is_saved_and_counts_in_the_state_hash() {
    let mut w = world(Some(100));
    let before = w.state_hash();
    w.apply(&Action::Wedge(Dir::SW));
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    assert_eq!(loaded.state().current().wedged.get(&DOOR), Some(&8));
    assert_eq!(loaded.state_hash(), w.state_hash());
    // The same turn without the wedge hashes differently.
    let mut plain = world(Some(100));
    plain.apply(&Action::Wait);
    assert_ne!(plain.state_hash(), w.state_hash());
    assert_ne!(before, w.state_hash());
}

#[test]
fn wedging_and_kicking_replay_exactly() {
    let content = FIXTURE.clone();
    let mut w = World::new(content.clone(), "test_wedge", Some(7)).expect("world");
    assert!(Ability::Wedge.had_by(w.state().player(), w.content()));
    let mut replay = Replay::new(&w);
    for action in parse_actions("wedge:E wait*30 kick:E").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let (verified, divergence) = replay.play(content).expect("replays");
    assert_eq!(divergence, None);
    assert_eq!(verified.state_hash(), w.state_hash());
}
