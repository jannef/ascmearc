//! The unstable room (design §9.6; `world/fixtures/warp.rs`): every step inside,
//! the player's or a creature's, has a tenth's chance to move the stepper elsewhere on the level
//! as a teleport trap does, said with the trap's own lines; steps outside never do.

use crate::content::ContentFiles;
use crate::test_support::{builtin, said_text as said};
use crate::world::*;

/// A hall, 30 wide, with an unstable room over x 10 to 19; `r` is a giant rat inside it.
const HALL: &str = "\
##############################
#@...........................#
#..........r.................#
#............................#
##############################
";

/// The rat's cell, inside the room.
const INSIDE: Pos = Pos::new(11, 2);
/// A cell of the hall outside the room.
const OUTSIDE: Pos = Pos::new(5, 2);

fn world(rat: bool) -> World {
    let map = if rat {
        HALL.to_string()
    } else {
        HALL.replace('r', ".")
    };
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_unstable.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n{map}'''\n\
             [[room]]\neffect = \"unstable\"\narea = [10, 0, 19, 4]\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"r\" = {{ terrain = \"floor\", creature = \"rat\" }}\n"
        ),
    );
    files.insert(
        "scenarios/test_unstable.toml",
        "name = \"T\"\nstart_level = \"test_unstable\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    World::new(content, "test_unstable", None).expect("world")
}

/// The unstable room's chance a step inside warps, read from the content.
fn chance(w: &World) -> u32 {
    let effects = w.content.room_effects();
    u32::from(effects.get(effects.id("unstable").expect("unstable")).warp)
}

/// Actor `who` is put on `at` and steps onto it, its draw (`warp/<key>`, its first `below(100)`)
/// rigged to `drawn`: where it ends up, and the events.
fn step(w: &mut World, who: ActorId, at: Pos, drawn: u32) -> (Pos, Vec<Event>) {
    w.state.actors.get_mut(&who).expect("actor").pos = at;
    let label = format!("warp/{}", w.state.actors.key(who));
    crate::test_support::rig(w, &label, |r| r.below(100) == drawn);
    let mut events = Vec::new();
    w.step_onto_trap(at, who, &mut events);
    (w.state.actors[&who].pos, events)
}

/// The giant rat inside the room, the player having looked once.
fn rat(w: &mut World) -> ActorId {
    w.apply(&Action::Wait);
    (w.state.actors.values())
        .find(|a| a.pos == INSIDE)
        .map(|a| a.id)
        .expect("the rat")
}

#[test]
fn the_unstable_room_takes_small_rooms_and_only_it_warps() {
    let content = builtin();
    let effects = content.room_effects();
    let unstable = effects.get(effects.id("unstable").expect("unstable"));
    // Only for small rooms.
    let most = usize::from(unstable.max_cells.expect("a size cap"));
    assert!(unstable.eligible(most, false) && !unstable.eligible(most + 1, false));
    // No other effect warps.
    for e in effects.defs().iter().filter(|e| e.id != "unstable") {
        assert_eq!(e.warp, 0, "{}", e.id);
    }
}

#[test]
fn a_step_inside_warps_the_player_on_a_draw_under_the_effects_chance() {
    let mut w = world(false);
    let (player, c) = (w.state.player, chance(&w));
    let (to, _) = step(&mut w, player, INSIDE, c - 1);
    assert_ne!(to, INSIDE);
}

#[test]
fn a_step_inside_holds_on_a_draw_of_the_effects_chance() {
    let mut w = world(false);
    let (player, c) = (w.state.player, chance(&w));
    let (to, _) = step(&mut w, player, INSIDE, c);
    assert_eq!(to, INSIDE);
}

#[test]
fn a_warp_is_a_move() {
    let mut w = world(false);
    let (player, c) = (w.state.player, chance(&w));
    let (to, events) = step(&mut w, player, INSIDE, c - 1);
    assert!(
        events.contains(&Event::ActorMoved {
            actor: player,
            from: INSIDE,
            to
        }),
        "{events:?}"
    );
}

#[test]
fn a_warp_of_the_player_is_told_with_the_traps_line() {
    let mut w = world(false);
    let (player, c) = (w.state.player, chance(&w));
    step(&mut w, player, INSIDE, c - 1);
    assert!(said(&w, "You are wrenched elsewhere."));
}

#[test]
fn a_step_outside_never_warps_whatever_the_draw() {
    let mut w = world(false);
    let player = w.state.player;
    let (to, _) = step(&mut w, player, OUTSIDE, 0);
    assert_eq!(to, OUTSIDE);
}

#[test]
fn steps_outside_draw_nothing() {
    // The same walk outside the room, with and without the room: the same game.
    let mut plain = world(false);
    let level = plain.state.current_mut();
    while !level.rooms().is_empty() {
        level.remove_room(0);
    }
    let mut unstable = world(false);
    for w in [&mut plain, &mut unstable] {
        for action in crate::action::parse_actions("move:SE move:E*3 move:W*3").expect("actions") {
            w.apply(&action);
        }
    }
    assert_eq!(plain.state.draws, unstable.state.draws);
}

#[test]
fn a_step_inside_that_warps_lands_the_player_somewhere_free() {
    let mut w = world(false);
    crate::test_support::stand_at(&mut w, Pos::new(14, 2));
    crate::test_support::rig_trial(
        &mut w,
        |w| w.apply(&Action::Move(Dir::E)),
        |w, _| w.player_pos() != Pos::new(15, 2),
    );
    w.apply(&Action::Move(Dir::E));
    let here = w.player_pos();
    assert_ne!(here, Pos::new(15, 2));
    assert!(w.state.current().is_walkable(&w.content, here));
}

#[test]
fn a_creature_inside_warps_on_a_draw_under_the_effects_chance() {
    let mut w = world(true);
    let (rat, c) = (rat(&mut w), chance(&w));
    let (to, _) = step(&mut w, rat, INSIDE, c - 1);
    assert_ne!(to, INSIDE);
}

#[test]
fn a_creature_inside_holds_on_a_draw_of_the_effects_chance() {
    let mut w = world(true);
    let (rat, c) = (rat(&mut w), chance(&w));
    let (to, _) = step(&mut w, rat, INSIDE, c);
    assert_eq!(to, INSIDE);
}

#[test]
fn the_player_sees_a_creature_warp_away() {
    let mut w = world(true);
    let (rat, c) = (rat(&mut w), chance(&w));
    step(&mut w, rat, INSIDE, c - 1);
    assert!(said(&w, "The giant rat vanishes!"));
}

#[test]
fn a_warp_is_the_same_game_after_a_save() {
    let mut w = world(false);
    for action in crate::action::parse_actions("move:SE move:E*9").expect("actions") {
        w.apply(&action);
    }
    let bytes = crate::save::encode(&w);
    let mut copy = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    for action in
        crate::action::parse_actions("move:E*4 move:W*4 move:E*4 move:W*4").expect("actions")
    {
        w.apply(&action);
        copy.apply(&action);
    }
    assert_eq!(w.state_hash(), copy.state_hash());
}
