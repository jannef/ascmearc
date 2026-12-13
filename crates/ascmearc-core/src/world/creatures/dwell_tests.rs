//! Statuses a special room gives everyone inside (`World::dwell`): the
//! draining room's Ebbing, on the player and on creatures, in a rest, over a whole level, eased
//! after leaving, and Old delver.

use crate::action::Rest;
use crate::content::{ContentFiles, StatusId};
use crate::test_support::said_text as said;
use crate::time::Duration;
use crate::world::*;

/// A hall, 25 wide: the west part plain, the east part (x 14 on, walls included) a draining
/// room unless the level's header says otherwise. A peaceful kobold stands at `k` inside it,
/// another at `j` just outside.
const HALL: &str = "\
#########################
#.......................#
#.......................#
#...@........j....k.....#
#.......................#
#.......................#
#########################
";

/// The built-in content with [`HALL`], its east part a draining room (`room`), the level's
/// header `header`; everyone's pool of mana 20 and full.
fn world(room: bool, header: &str) -> World {
    let mut files = ContentFiles::builtin();
    let room = if room {
        "[[room]]\neffect = \"draining\"\narea = [14, 0, 24, 6]\n"
    } else {
        ""
    };
    files.insert(
        "levels/test_room.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\n{header}map = '''\n{HALL}'''\n{room}\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"k\" = {{ terrain = \"floor\", creature = \"kobold\", faction = \"peaceful\" }}\n\
             \"j\" = {{ terrain = \"floor\", creature = \"kobold\", faction = \"peaceful\" }}\n"
        ),
    );
    files.insert(
        "scenarios/test_room.toml",
        "name = \"T\"\nstart_level = \"test_room\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content.clone(), "test_room", None).expect("world");
    let ids: Vec<ActorId> = w.state.actors.keys().copied().collect();
    for id in ids {
        let actor = w.state.actors.get_mut(&id).expect("actor");
        actor.edit(&content).mana_base = 20;
        let max = actor.max_mana();
        w.state.actors.get_mut(&id).expect("actor").mana = max;
    }
    w
}

fn ebbing(w: &World) -> StatusId {
    w.content.status_id("ebbing").expect("ebbing")
}

/// The kobold standing in column `x`.
fn at(w: &World, x: i32) -> &Actor {
    (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature && a.pos.x == x)
        .expect("a kobold")
}

fn wait(w: &mut World, turns: u32) {
    for _ in 0..turns {
        w.apply(&Action::Wait);
    }
}

#[test]
fn ebbing_is_a_status_of_mana_alone() {
    let w = world(true, "");
    assert!(w.content.status(ebbing(&w)).touches_only_mana());
    let poisoned = w.content.status_id("poisoned").expect("poisoned");
    assert!(!w.content.status(poisoned).touches_only_mana());
    let draining = w.content.room_effects().id("draining").expect("draining");
    let def = w.content.room_effect(draining);
    assert_eq!(def.status, Some(ebbing(&w)));
    assert_eq!(def.level_chance, 5);
}

/// The player put in the draining room, one wait taken there.
fn inside() -> World {
    let mut w = world(true, "");
    w.player_mut().pos = Pos::new(16, 3);
    wait(&mut w, 1);
    w
}

/// [`inside`], then put out of the room again; when they left.
fn left() -> (World, crate::time::GameTime) {
    let mut w = inside();
    w.player_mut().pos = Pos::new(4, 3);
    let at = w.state.time;
    (w, at)
}

#[test]
fn outside_a_draining_room_nothing_ebbs() {
    let mut w = world(true, "");
    wait(&mut w, 1);
    assert!(!w.state.player().effects.has(ebbing(&w)));
}

#[test]
fn inside_a_draining_room_the_player_ebbs() {
    let w = inside();
    assert!(w.state.player().effects.has(ebbing(&w)));
}

#[test]
fn ebbing_is_said_as_it_begins() {
    let w = inside();
    assert!(said(&w, "Your power ebbs away."));
}

#[test]
fn ebbing_takes_a_point_of_mana_a_tick_and_gives_none_back() {
    let mut w = inside();
    let status = w.content.status(ebbing(&w)).clone();
    let effect = *w.state.player().effects.get(ebbing(&w)).expect("ebbing");
    let (mana, start) = (w.state.player().mana, w.state.time);
    wait(&mut w, 20);
    // Each second adds its degree toward the next tick (`Effect::tick`).
    let seconds = w.state.time.since(start).as_seconds();
    let ticks = (u64::from(effect.tick) + seconds * u64::from(effect.severity))
        / u64::from(status.tick.expect("it ticks"));
    let lost = mana - w.state.player().mana;
    assert_eq!(i64::from(lost), i64::try_from(ticks).expect("small"));
}

#[test]
fn out_of_the_room_ebbing_stays_until_it_eases() {
    let (mut w, _) = left();
    wait(&mut w, 1);
    assert!(w.state.player().effects.has(ebbing(&w)));
}

#[test]
fn out_of_the_room_ebbing_eases_after_its_time() {
    let (mut w, from) = left();
    let eases = u64::from(w.content.status(ebbing(&w)).eases.expect("it eases"));
    while w.state.time.since(from).as_seconds() < eases {
        wait(&mut w, 1);
    }
    assert!(!w.state.player().effects.has(ebbing(&w)));
}

#[test]
fn the_end_of_ebbing_is_said() {
    let (mut w, from) = left();
    let eases = u64::from(w.content.status(ebbing(&w)).eases.expect("it eases"));
    while w.state.time.since(from).as_seconds() < eases {
        wait(&mut w, 1);
    }
    assert!(said(&w, "Your power stops ebbing."));
}

#[test]
fn everyone_inside_ebbs_creatures_too_but_not_those_without_mana() {
    let mut w = world(true, "");
    let content = w.content.clone();
    let (inside, outside) = (at(&w, 18).id, at(&w, 13).id);
    let full = w.state.actors[&inside].mana;
    wait(&mut w, 30);
    let (k, j) = (&w.state.actors[&inside], &w.state.actors[&outside]);
    assert!(k.effects.has(ebbing(&w)), "the kobold inside ebbs");
    assert!(k.mana < full, "and its mana drains: {} of {full}", k.mana);
    assert!(!j.effects.has(ebbing(&w)), "the one outside does not");
    assert_eq!(j.mana, full);
    // One with no mana never holds a status of mana alone.
    let mut w = world(true, "");
    let id = at(&w, 18).id;
    let kobold = w.state.actors.get_mut(&id).expect("kobold");
    kobold.edit(&content).mana_base = 0;
    kobold.mana = 0;
    assert_eq!(w.state.actors[&id].max_mana(), 0, "no pool");
    wait(&mut w, 5);
    assert!(!w.state.actors[&id].effects.has(ebbing(&w)));
}

#[test]
fn a_rest_inside_ebbs_all_along() {
    let mut w = world(true, "");
    w.player_mut().pos = Pos::new(16, 3);
    let full = w.state.player().mana;
    w.apply(&Action::Rest(Rest::For(Duration::minutes(5))));
    assert!(w.state.player().effects.has(ebbing(&w)));
    // Five minutes: fifteen points, or all there was.
    let lost = full - w.state.player().mana;
    assert!(lost >= full.min(14), "lost {lost} of {full}");
}

#[test]
fn a_drained_level_ebbs_everywhere() {
    let mut w = world(false, "effect = \"draining\"\n");
    assert!(
        said(&w, "Something here drinks at your power."),
        "the arrival"
    );
    wait(&mut w, 3);
    assert!(w.state.player().effects.has(ebbing(&w)));
    assert!(at(&w, 13).effects.has(ebbing(&w)), "a kobold anywhere");
}

#[test]
fn old_delver_is_never_taken_by_ebbing() {
    let mut w = world(true, "");
    w.player_takes("old_delver", None);
    w.player_mut().pos = Pos::new(16, 3);
    let full = w.state.player().mana;
    wait(&mut w, 30);
    assert!(!w.state.player().effects.has(ebbing(&w)));
    assert_eq!(w.state.player().mana, full, "nothing drains");
    // The kobold beside them ebbs as ever.
    assert!(at(&w, 18).effects.has(ebbing(&w)));
}

#[test]
fn ebbing_saves_and_hashes_alike() {
    let mut w = world(true, "");
    w.player_mut().pos = Pos::new(16, 3);
    wait(&mut w, 10);
    let bytes = crate::save::encode(&w);
    let back = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(back.state_hash(), w.state_hash());
    assert!(back.state.player().effects.has(ebbing(&w)));
}
