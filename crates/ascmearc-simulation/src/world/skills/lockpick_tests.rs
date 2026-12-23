//! Picking locks: only those trained in Open lock may try; a try is a
//! Dexterity check plus Open lock against the lock's difficulty, deeper locks harder; a picked
//! lock's door opens (and its trap goes off at the picker); every try takes its time and may be
//! tried again; refusals take none; a status may block it; replays verify.

use crate::ability::{Ability, Unavailable};
use crate::door::{LOCK_DIFFICULTY, Lock};
use crate::skills::Effect;
use crate::stats::Stat;
use crate::test_support::{
    Scene, builtin, draws, last_text as last_message, refuses, replays_and_saves, scene,
    skill_marks, stand_and_look, trained,
};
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

fn pick_lock_in_menu(w: &World) -> Option<Option<Unavailable>> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::PickLock)
        .map(|a| a.unavailable)
}

#[test]
fn only_those_trained_in_open_lock_may_pick_locks() {
    let mut w = world("");
    assert_eq!(pick_lock_in_menu(&w), None, "untrained: not in the menu");
    refuses(&mut w, "pick:E", "You do not know how to pick locks.");
    trained(&mut w, "open_lock", Some(0));
    assert_eq!(pick_lock_in_menu(&w), Some(None), "trained at 0: usable");
    let open_lock = w.content().skill_id("open_lock").expect("Open lock");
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
    trained(&mut w, "open_lock", Some(20));
    for (row, way, why) in [
        (1, "S", "There is no lock there."),
        (1, "N", "There is no lock there."),
        (5, "E", "That door is not locked."),
        (6, "E", "There is no lock there."),
    ] {
        stand_and_look(&mut w, Pos::new(1, row));
        refuses(&mut w, format!("pick:{way}"), why);
    }
}

/// The player with `stats`, trained in Open lock at `value`, put beside the door of row `row`
/// (no walk down the aisle).
fn picker(stats: &str, value: u8, row: i32) -> World {
    let mut w = world(stats);
    trained(&mut w, "open_lock", Some(value));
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
    let mut w = hall().world();
    trained(&mut w, "open_lock", Some(30));
    w.apply(&Action::PickLock(Dir::E));
    let marks = skill_marks(&w, "open_lock");
    assert!(marks > Some(0), "a try earns a mark");
    w.apply(&Action::PickLock(Dir::S));
    assert_eq!(
        skill_marks(&w, "open_lock"),
        marks,
        "a refused one does not"
    );
}

#[test]
fn a_locks_difficulty_is_its_own_and_a_share_of_the_floors_danger() {
    let content = builtin();
    let depths = content.dungeon("depths").expect("the Depths");
    let percent = i32::from(depths.plan(2).expect("a floor").locks_danger_percent);
    assert!(percent > 0, "the Depths' locks harden");
    assert_eq!(depths.locks_at(2, 20), 20 * percent / 100);
    let mut w = scene("")
        .file(
            "scenarios/deep.toml",
            "name = \"deep\"\nstart_level = \"depths:2\"\n",
        )
        .world_of("deep");
    let here = w.player_pos();
    let danger = content.floor_danger("depths:2", w.player_level());
    let plus = depths.locks_at(2, danger);
    assert!(plus > 0, "danger {danger}");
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
}

#[test]
fn off_a_branch_a_locks_difficulty_is_its_own_alone() {
    let w = world("");
    assert_eq!(w.lock_difficulty(USUAL), i32::from(LOCK_DIFFICULTY));
    assert_eq!(w.lock_difficulty(Pos::new(2, 2)), 50);
}

#[test]
fn a_status_that_blocks_picking_greys_it_out_and_refuses_it() {
    let mut w = world("");
    trained(&mut w, "open_lock", Some(50));
    let out = w.apply(&Action::Afflict("shaking".into()));
    assert!(!out.took_turn);
    let shaking = w.content().status_id("shaking").expect("the test status");
    assert_eq!(
        pick_lock_in_menu(&w),
        Some(Some(Unavailable::While(shaking)))
    );
    let rng = draws(&w);
    refuses(&mut w, "pick:E", "You cannot pick locks while shaking.");
    assert_eq!(draws(&w), rng, "no check rolled");
}

#[test]
fn picking_replays_and_saves_the_locks_left() {
    let (w, loaded) = replays_and_saves(world(THIEF), "pick:E move:S*2 pick:E");
    assert!(!locked(&w, Pos::new(2, 3)), "the easy one is picked");
    for row in 1..=4 {
        let door = Pos::new(2, row);
        assert_eq!(loaded.lock_difficulty(door), w.lock_difficulty(door));
    }
}

#[test]
fn a_lock_difficulty_without_a_lock_is_reported() {
    let err = (scene("#####\n#@X.#\n#####"))
        .legend('X', "terrain = \"door_closed\", lock_difficulty = 20")
        .refusal();
    assert!(err.contains("has a `lock_difficulty` but no lock"), "{err}");
}
