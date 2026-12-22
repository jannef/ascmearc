//! Picking locks: only those trained in Open lock may try; a try is a
//! Dexterity check plus Open lock against the lock's difficulty, deeper locks harder; a picked
//! lock's door opens (and its trap goes off at the picker); every try takes its time and may be
//! tried again; refusals take none; a status may block it; replays verify.

use crate::ability::{Ability, Unavailable};
use crate::action::parse_actions;
use crate::door::{LOCK_DIFFICULTY, Lock};
use crate::replay::Replay;
use crate::skills::{Effect, SkillId, Trained};
use crate::stats::Stat;
use crate::test_support::{Scene, builtin, draws, last_text as last_message, scene};
use crate::world::*;

/// A status for the tests that keeps the player from picking locks.
const SHAKING: &str = r#"
[[status]]
id = "shaking"
name = "Shaking"
max = 1
eases = 60
blocks = ["pick_lock"]
"#;

/// A lit hall: the player west of a locked door (`L`, the usual difficulty), a hard one (`H`), an
/// easy one (`E`), a trapped locked door (`T`), an unlocked closed door (`+`), and an open one.
fn hall() -> Scene {
    scene(
        "
#########
#@L.#...#
#.H.#...#
#.E.#...#
#.T.#...#
#.+.#...#
#.'.#...#
#########",
    )
    .legend('+', "terrain = \"door_closed\"")
    .legend('\'', "terrain = \"door_open\"")
    .legend('L', "terrain = \"door_closed\", locked = true")
    .legend(
        'H',
        "terrain = \"door_closed\", locked = true, lock_difficulty = 50",
    )
    .legend(
        'E',
        "terrain = \"door_closed\", lock = \"pantry\", lock_difficulty = 1",
    )
    .legend(
        'T',
        "terrain = \"door_closed\", locked = true, trap = \"spear\"",
    )
    .file("data/status/zz_shaking.toml", SHAKING)
}

/// The player of [`hall`] with `stats` (a scenario's lines).
fn world(stats: &str) -> World {
    hall().start(stats).world()
}

const DEFT: &str = "stats = { dexterity = 18 }";
/// A human thief: trained in Open lock.
const THIEF: &str = "character = { race = \"human\", class = \"thief\" }";

fn open_lock(w: &World) -> SkillId {
    w.content().skill_id("open_lock").expect("Open lock")
}

/// The player trained in Open lock at `value`.
fn train(w: &mut World, value: u16) {
    let id = open_lock(w);
    let player = w.state.player;
    let mut edit = w.edit_actor(player).expect("player");
    let skills = &mut edit.skills;
    let mut all: Vec<(SkillId, Trained)> = skills.iter().filter(|(s, _)| *s != id).collect();
    all.push((
        id,
        Trained {
            value: u8::try_from(value).unwrap_or(u8::MAX),
            marks: 0,
        },
    ));
    *skills = all.into_iter().collect();
    drop(edit);
}

/// What the player adds to picking a lock: the Dexterity modifier and what Open lock gives.
fn modifier(w: &World) -> i32 {
    let me = w.state.player();
    me.effective_stats().modifier(Stat::Dexterity) + me.skill_effect(w.content(), Effect::Pick)
}

fn terrain(w: &World, p: Pos) -> String {
    let (level, _) = w.ground_truth();
    w.content().terrain(level.terrain[p]).id.clone()
}

fn locked(w: &World, p: Pos) -> bool {
    w.ground_truth().0.locks.contains_key(&p)
}

/// The player walks down the west aisle to row `row`, beside the door there.
fn go_to_row(w: &mut World, row: i32) {
    while w.player_pos().y < row {
        w.apply(&Action::Move(Dir::S));
    }
    assert_eq!(w.player_pos(), Pos::new(1, row));
}

fn pick_lock_in_menu(w: &World) -> Option<Option<Unavailable>> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::PickLock)
        .map(|a| a.unavailable)
}

#[test]
fn only_those_trained_in_open_lock_may_pick_locks() {
    let mut w = world("");
    assert_eq!(pick_lock_in_menu(&w), None, "untrained: not in the menu");
    let out = w.apply(&Action::PickLock(Dir::E));
    assert!(!out.took_turn && out.elapsed.is_zero());
    assert_eq!(last_message(&w), "You do not know how to pick locks.");
    assert!(locked(&w, Pos::new(2, 1)));
    train(&mut w, 0);
    assert_eq!(pick_lock_in_menu(&w), Some(None), "trained at 0: usable");
    let open_lock = open_lock(&w);
    assert!(
        !(w.perception().abilities().iter())
            .any(|a| matches!(a.ability, Ability::Skill(id) if id == open_lock)),
        "Open lock is listed as its use, not as a skill"
    );
    // A thief is trained in it from the start.
    assert_eq!(pick_lock_in_menu(&world(THIEF)), Some(None));
}

#[test]
fn picking_nothing_or_an_unlocked_door_takes_no_time() {
    let mut w = world("");
    train(&mut w, 20);
    for dir in [Dir::S, Dir::N] {
        let out = w.apply(&Action::PickLock(dir));
        assert!(!out.took_turn, "{dir}");
        assert_eq!(last_message(&w), "There is no lock there.");
    }
    go_to_row(&mut w, 5);
    let out = w.apply(&Action::PickLock(Dir::E));
    assert!(!out.took_turn);
    assert_eq!(last_message(&w), "That door is not locked.");
    w.apply(&Action::Move(Dir::S));
    w.apply(&Action::PickLock(Dir::E));
    assert_eq!(last_message(&w), "There is no lock there.", "an open door");
}

/// The player with `stats`, trained in Open lock at `value`, put beside the door of row `row`
/// (no walk down the aisle).
fn picker(stats: &str, value: u16, row: i32) -> World {
    let mut w = world(stats);
    train(&mut w, value);
    crate::test_support::stand_at(&mut w, Pos::new(1, row));
    w
}

/// Rigs the player's next try at the lock east (`lockpick/player`: their Dexterity and Open lock
/// against the lock's difficulty) to be `made` at its edge or failed by one.
fn rig_pick(w: &mut World, made: bool) {
    let door = w.player_pos().step(Dir::E);
    let (plus, difficulty) = (modifier(w), w.lock_difficulty(door));
    crate::test_support::rig_check(w, "lockpick/player", plus, difficulty, made);
}

/// An average picker barely trained (Open lock 1) beside the usual lock, their try rigged `made`
/// or failed by one, then made: the world and what the try did.
fn tried(made: bool) -> (World, Outcome) {
    let mut w = picker("", 1, 1);
    rig_pick(&mut w, made);
    let out = w.apply(&Action::PickLock(Dir::E));
    (w, out)
}

const USUAL: Pos = Pos::new(2, 1);

#[test]
fn a_try_made_at_its_edge_picks_the_lock_and_opens_the_door() {
    let (w, _) = tried(true);
    assert!(!locked(&w, USUAL));
    assert_eq!(terrain(&w, USUAL), "door_open");
}

#[test]
fn a_try_failed_by_one_leaves_the_door_locked() {
    let (w, _) = tried(false);
    assert!(locked(&w, USUAL));
    assert_eq!(terrain(&w, USUAL), "door_closed");
}

#[test]
fn a_picked_lock_is_told() {
    let (w, out) = tried(true);
    assert_eq!(last_message(&w), "You pick the lock and open the door.");
    assert!(out.events.contains(&Event::DoorOpened { pos: USUAL }));
}

#[test]
fn a_failed_try_is_told() {
    let (w, _) = tried(false);
    assert_eq!(last_message(&w), "You fail to pick the lock.");
}

#[test]
fn every_try_takes_its_time() {
    let (_, out) = tried(false);
    assert!(out.took_turn && !out.elapsed.is_zero());
}

#[test]
fn a_picked_lock_takes_the_try_and_the_opening() {
    let ((_, made), (_, failed)) = (tried(true), tried(false));
    assert!(made.elapsed > failed.elapsed, "{made:?} {failed:?}");
}

#[test]
fn dexterity_and_open_lock_count_in_the_try() {
    // Dexterity 18 and Open lock 100: the roll that makes it at their edge, far under the lock's
    // difficulty alone.
    let mut w = picker(DEFT, 100, 1);
    assert!(modifier(&w) > 0);
    rig_pick(&mut w, true);
    w.apply(&Action::PickLock(Dir::E));
    assert!(!locked(&w, USUAL));
}

#[test]
fn a_lock_out_of_reach_is_never_picked_even_on_a_natural_24() {
    // The hard lock (50) against Dexterity 18 and Open lock 100: no sure ends.
    let mut w = picker(DEFT, 100, 2);
    let door = Pos::new(2, 2);
    assert!(modifier(&w) + 24 < w.lock_difficulty(door), "out of reach");
    crate::test_support::rig(&mut w, "lockpick/player", |r| {
        crate::combat::roll_natural(r) == 24
    });
    w.apply(&Action::PickLock(Dir::E));
    assert!(locked(&w, door));
}

#[test]
fn a_lock_failed_may_be_tried_again_and_give() {
    let (mut w, _) = tried(false);
    rig_pick(&mut w, true);
    w.apply(&Action::PickLock(Dir::E));
    assert!(!locked(&w, USUAL));
}

#[test]
fn a_picked_lock_shut_again_opens_like_any_door() {
    let (mut w, _) = tried(true);
    w.apply(&Action::Close(Dir::E));
    w.apply(&Action::Open(Dir::E));
    assert_eq!(last_message(&w), "You open the door.");
}

/// The trapped door's springs at its own cell among `out`'s events: who they went off at.
fn springs_at(out: &Outcome, door: Pos) -> Vec<ActorId> {
    (out.events.iter())
        .filter_map(|e| match *e {
            Event::TrapSprung { at, victim, .. } if at == door => Some(victim),
            _ => None,
        })
        .collect()
}

#[test]
fn a_picked_trapped_lock_springs_its_trap_at_the_picker() {
    let mut w = picker("", 1, 4);
    rig_pick(&mut w, true);
    let out = w.apply(&Action::PickLock(Dir::E));
    assert_eq!(springs_at(&out, Pos::new(2, 4)), [w.state.player]);
}

#[test]
fn a_failed_try_at_a_trapped_lock_sets_nothing_off() {
    let mut w = picker("", 1, 4);
    rig_pick(&mut w, false);
    let out = w.apply(&Action::PickLock(Dir::E));
    assert!(springs_at(&out, Pos::new(2, 4)).is_empty());
}

#[test]
fn trying_trains_open_lock() {
    let mut w = hall()
        .edit(
            "skills",
            "mark = [{ on = \"pick\", chance = 20 }]",
            "mark = [{ on = \"pick\", chance = 100 }]",
        )
        .world();
    train(&mut w, 30);
    let id = open_lock(&w);
    w.apply(&Action::PickLock(Dir::E));
    let trained = w.state.player().skills.get(id).expect("trained");
    assert!(
        trained.marks > 0 || trained.value > 30,
        "a try earns a mark: {trained:?}"
    );
    // A refused one does not.
    let before = w.state.player().skills.get(id);
    w.apply(&Action::PickLock(Dir::S));
    assert_eq!(w.state.player().skills.get(id), before);
}

#[test]
fn locks_are_harder_to_pick_the_more_dangerous_the_floor() {
    let content = builtin();
    let depths = content.dungeon("depths").expect("the Depths");
    let percent = depths.plan(8).expect("a floor").locks_danger_percent;
    assert_eq!(percent, 90, "the Depths' locks harden");
    // Its percent of the danger, rounded down, whatever the depth.
    assert_eq!(depths.locks_at(1, 1), 0);
    assert_eq!(depths.locks_at(8, 8), 7);
    assert_eq!(depths.locks_at(1, 20), 18, "the danger, not the depth");
    // A lock on the Depths 2 (danger 2): its own difficulty and 90 % of 2; the usual one too.
    let mut w = scene("")
        .file(
            "scenarios/deep.toml",
            "name = \"deep\"\nstart_level = \"depths:2\"\n",
        )
        .world_of("deep");
    assert_eq!(w.state.current_level, "depths:2");
    let here = w.player_pos();
    let plus = 1;
    let hard = Lock {
        difficulty: Some(20),
        ..Lock::new(None)
    };
    let plain = here.step(Dir::E);
    (w.state.current_mut().locks).insert(plain, Lock::new(Some("cellar")));
    w.state.current_mut().locks.insert(here, hard);
    assert_eq!(w.lock_difficulty(here), 20 + plus);
    assert_eq!(w.lock_difficulty(plain), i32::from(LOCK_DIFFICULTY) + plus);
    assert_eq!(w.lock_difficulty(here.step(Dir::W)), 0, "no lock there");
    // Off a branch the lock's own difficulty alone.
    let w = world("");
    assert_eq!(w.lock_difficulty(Pos::new(2, 2)), 50);
    assert_eq!(w.lock_difficulty(Pos::new(2, 3)), 1);
}

#[test]
fn a_status_that_blocks_picking_greys_it_out_and_refuses_it() {
    let mut w = world("");
    train(&mut w, 50);
    let out = w.apply(&Action::Afflict("shaking".into()));
    assert!(!out.took_turn);
    let shaking = w.content().status_id("shaking").expect("the test status");
    assert_eq!(
        pick_lock_in_menu(&w),
        Some(Some(Unavailable::While(shaking)))
    );
    let rng = draws(&w);
    let out = w.apply(&Action::PickLock(Dir::E));
    assert!(!out.took_turn);
    assert_eq!(last_message(&w), "You cannot pick locks while shaking.");
    assert_eq!(draws(&w), rng, "no check rolled");
    assert!(locked(&w, Pos::new(2, 1)));
}

#[test]
fn picking_replays() {
    // A thief (trained in Open lock from the start) tries the usual lock until it gives, then the
    // easy one.
    let mut w = world(THIEF);
    let content = w.content().clone();
    let mut replay = Replay::new(&w);
    for action in parse_actions("pick:E*8 move:S*2 pick:E*8").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert!(
        !locked(&w, Pos::new(2, 1)),
        "eight tries open the usual lock"
    );
    assert!(!locked(&w, Pos::new(2, 3)), "and the easy one");
    let (verified, divergence) = replay.play(content.clone()).expect("replays");
    assert_eq!(divergence, None);
    assert_eq!(verified.state_hash(), w.state_hash());
    // A lock's own difficulty is saved with it; the usual one is left out.
    let locks: Vec<&Lock> = w.state.current().locks.values().collect();
    let saved = serde_json::to_string(&locks).expect("json");
    assert!(saved.contains("\"difficulty\":50"), "{saved}");
    assert!(!saved.contains("\"difficulty\":14"), "{saved}");
}

#[test]
fn a_lock_difficulty_without_a_lock_is_reported() {
    let err = (scene("#####\n#@X.#\n#####"))
        .legend('X', "terrain = \"door_closed\", lock_difficulty = 20")
        .refusal();
    assert!(err.contains("has a `lock_difficulty` but no lock"), "{err}");
}
