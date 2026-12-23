//! The Follower (`pursuer.rs`): who walks on is never caught and who waits is, what stands in
//! its way, what cannot be done to it, and the way it comes after the player by stairs, over the
//! open land, and over the map.

use crate::content::{ActionKind, LevelKind, SURFACE};
use crate::geom::{Dir, Pos};
use crate::test_support::walk::{cell, middle, walk};
use crate::test_support::{
    Scene, act, afflict, all_of, creature_at, last_text, replays_and_saves, run, scene, world,
};
use crate::world::{ActorId, World};

/// The player on the stairs down, the Follower four cells behind them.
const HALL: &str = "\
##############################
#...F...@....................#
##############################
";

/// Below: the stairs back up at the west end.
const BELOW: &str = "\
##############################
#...<........................#
##############################
";

fn hall() -> Scene {
    let below = scene(BELOW).legend('<', "terrain = \"stairs_up\", to = \"scene\"");
    (scene(HALL).legend('F', "creature = \"follower\""))
        .legend('@', "terrain = \"stairs_down\", to = \"test_below\"")
        .also("test_below", below)
}

/// The Follower, if it is in the world.
fn followers(w: &World) -> Vec<ActorId> {
    all_of(w, "follower")
}

/// How far the Follower stands from the player.
fn gap(w: &World) -> i32 {
    let f = followers(w)[0];
    w.state.actors[&f].pos.chebyshev(w.player_pos())
}

/// Waits a turn at a time until `until`; how many it took.
fn waits(w: &mut World, until: impl Fn(&World) -> bool) -> usize {
    for n in 0..1000 {
        if until(w) {
            return n;
        }
        act(w, "wait");
    }
    panic!("it never comes to pass");
}

fn hurt(w: &World) -> bool {
    w.state.player().hp < w.state.player().max_hp()
}

#[test]
fn who_walks_on_leaves_it_behind_and_who_waits_is_killed() {
    let mut w = hall().world();
    let near = gap(&w);
    run(&mut w, "move:E*18");
    assert!(gap(&w) > near, "{} cells behind", gap(&w));
    assert!(!hurt(&w));
    waits(&mut w, hurt);
    let blows = waits(&mut w, |w| w.state.death.is_some());
    assert!(blows < 6, "{blows} turns from its first blow");
}

#[test]
fn it_kills_who_stands_in_its_way_and_the_player_earns_it_with_nothing_held_against_them() {
    let mut w = (scene("############\n#@...k...F.#\n############"))
        .legend('F', "creature = \"follower\"")
        .legend('k', "creature = \"shopkeeper\"")
        .world();
    let alignment = |w: &World| w.state.player().rare().alignment;
    let (earned, stood) = (w.state.experience, alignment(&w));
    waits(&mut w, |w| all_of(w, "shopkeeper").is_empty());
    let def = w.content.creature_id("shopkeeper").expect("a type");
    assert_eq!(w.state.experience > earned, w.content.creature(def).xp > 0);
    assert_eq!(alignment(&w), stood);
    assert!(!hurt(&w));
}

#[test]
fn a_monster_it_kills_pays_as_the_players_own_kill_does() {
    let start = (scene("############\n#@...k...F.#\n############"))
        .legend('F', "creature = \"follower\"")
        .legend('k', "creature = \"zombie\"")
        .world();
    let zombie = all_of(&start, "zombie")[0];
    let paid = |by: ActorId| {
        let mut w = start.clone();
        let now = w.state.time;
        w.dies(zombie, Some(by), None, now, &mut Vec::new());
        w.state.experience
    };
    assert!(paid(start.state.player) > start.state.experience);
    assert_eq!(paid(followers(&start)[0]), paid(start.state.player));
}

#[test]
fn an_ally_of_the_players_it_kills_pays_nothing() {
    let mut w = (scene("######\n#@..F#\n######").legend('F', "creature = \"follower\"")).world();
    run(&mut w, "ally:zombie");
    let (ally, by) = (all_of(&w, "zombie")[0], followers(&w)[0]);
    let (earned, now) = (w.state.experience, w.state.time);
    w.dies(ally, Some(by), None, now, &mut Vec::new());
    assert!(all_of(&w, "zombie").is_empty());
    assert_eq!(w.state.experience, earned);
}

#[test]
fn nothing_harms_it_and_blows_at_it_teach_nothing() {
    let mut w = (scene("####\n#@F#\n####").legend('F', "creature = \"follower\"")).world();
    let f = followers(&w)[0];
    let hp = w.state.actors[&f].hp;
    let skills = |w: &World| w.state.player().weapon_skills.clone();
    let knew = skills(&w);
    for _ in 0..20 {
        w.attack(w.state.player, f, &mut Vec::new());
    }
    let now = w.state.time;
    w.dies(f, Some(w.state.player), None, now, &mut Vec::new());
    assert_eq!(w.state.actors[&f].hp, hp);
    assert_eq!(skills(&w), knew);
}

#[test]
fn no_status_stops_or_slows_it_and_nothing_drives_it() {
    let mut w = hall().world();
    let f = followers(&w)[0];
    let ids: Vec<String> = w
        .content
        .status_defs()
        .iter()
        .map(|s| s.id.clone())
        .collect();
    for id in ids {
        afflict(&mut w, f, &id, 1);
        let me = &w.state.actors[&f];
        for on in me.effects.iter() {
            let def = w.content.status(on.status);
            let stops = def.sleeps || def.flees || def.flat_footed || def.cost > 100;
            assert!(!stops, "{id}");
        }
        assert!(
            me.effects.blocking(&w.content, ActionKind::Step).is_none(),
            "{id}"
        );
    }
    assert_eq!(w.drive_back(f, Dir::W, &mut Vec::new()), None);
}

#[test]
fn a_locked_door_only_costs_it_time() {
    let mut w = (scene("##########\n#@..+...F#\n##########"))
        .legend('F', "creature = \"follower\"")
        .legend('+', "terrain = \"door_closed\", lock = \"cell\"")
        .world();
    waits(&mut w, hurt);
}

#[test]
fn no_wall_keeps_it_out_for_long() {
    // Room for it beside the player, and none.
    for hall in ["#@..#...F#", "#@#.....F#"] {
        let mut w = (scene(&format!("##########\n{hall}\n##########")))
            .legend('F', "creature = \"follower\"")
            .world();
        waits(&mut w, hurt);
    }
}

#[test]
fn left_on_a_floor_it_comes_by_the_stairs_the_player_took() {
    let mut w = hall().world();
    run(&mut w, "descend");
    assert!(followers(&w).is_empty(), "it was not beside them");
    let stairs = w.player_pos();
    run(&mut w, "move:E*3");
    let took = 3 + waits(&mut w, |w| !followers(w).is_empty());
    assert!((3..8).contains(&took), "four cells behind: {took} turns");
    let f = followers(&w)[0];
    assert!(w.state.actors[&f].pos.chebyshev(stairs) <= 1);
    assert_eq!(w.state.actors[&f].level, "test_below");
}

#[test]
fn who_turns_back_before_it_comes_meets_it_at_the_same_stairs() {
    let mut w = hall().world();
    let stairs = w.player_pos();
    run(&mut w, "descend move:E move:W ascend");
    assert!(w.state.current_level == "scene" && followers(&w).is_empty());
    waits(&mut w, |w| !followers(w).is_empty());
    let f = followers(&w)[0];
    assert!(w.state.actors[&f].pos.chebyshev(stairs) <= 1);
}

#[test]
fn a_floor_crossed_before_it_comes_adds_its_walk() {
    let crossing = |walked: &str| {
        let mut w = hall().world();
        run(&mut w, &format!("descend {walked}"));
        let now = w.state.time;
        let there = w.player_pos();
        w.pursuers_cross(there, there);
        w.state.away[0].when.since(now).as_seconds()
    };
    let near = crossing("move:E");
    let far = crossing("move:E*3");
    // Two more steps walked by the player, two more for it: later by what it is slower.
    assert!(far > near, "{far} s against {near} s");
}

#[test]
fn out_of_the_loaded_land_it_comes_in_at_its_edge() {
    let mut w = walk();
    let here = crate::test_support::walk::anchor(&w);
    let start = middle(here);
    crate::test_support::stand_at(&mut w, start);
    creature_at(&mut w, "follower", cell(here, 0, 60), Vec::new());
    // Two squares east at once: its square is out of focus.
    let east = crate::chunk::Chunk::new(here.x + 2, here.y);
    crate::test_support::stand_at(&mut w, middle(east));
    act(&mut w, "wait");
    assert!(followers(&w).is_empty());
    let turns = waits(&mut w, |w| !followers(w).is_empty());
    let edge = w.state.current().focus().min.x;
    let f = &w.state.actors[&followers(&w)[0]];
    assert!((f.pos.x - edge).abs() <= 8, "{:?} from {edge}", f.pos);
    // Its 120 cells of walking to the edge, a little slower than the player's.
    assert!((120..170).contains(&turns), "{turns} turns");
}

#[test]
fn on_the_map_a_traveller_keeps_their_lead_and_one_who_stays_is_brought_down_to_it() {
    let mut w = world("ascmearc");
    let lead = |w: &World| w.state.away[0].when.since(w.state.time).as_seconds();
    let step = w.content.creature_id("follower").expect("a type");
    w.state.away.push(crate::world::creatures::pursuer::Away {
        creature: step,
        at: w.player_pos(),
        when: w.state.time + crate::time::Duration::hours(1),
    });
    let before = lead(&w);
    run(&mut w, "move:E");
    assert_eq!(w.state.current().kind(), LevelKind::Overworld);
    assert!(lead(&w) > before, "the journey left it farther behind");
    act(&mut w, "skip:3h");
    act(&mut w, "wait");
    assert_eq!(w.state.current_level, SURFACE, "{}", last_text(&w));
    waits(&mut w, |w| !followers(w).is_empty());
}

#[test]
fn the_dukes_ring_lies_where_it_slew_him_and_he_counts_as_slain() {
    let mut w = world("ascmearc");
    let castle = w.content.dungeon("heretogaburg").expect("the castle");
    let last = castle.level_id(castle.depth);
    w.travel(&last, None).expect("its last floor");
    let duke = all_of(&w, "last_duke")[0];
    let at = w.state.actors[&duke].pos;
    let by = creature_at(&mut w, "follower", Pos::new(at.x, at.y + 1), Vec::new());
    let now = w.state.time;
    w.dies(duke, Some(by), None, now, &mut Vec::new());
    let ring = (w.state.current().objects.values().flatten()).any(|s| {
        s.magic()
            .is_some_and(|m| m.unique.as_deref() == Some("ducal_ring"))
    });
    assert!(ring, "the ring lies there");
    assert!(w.state.quests.slain_set().contains("last_duke"));
}

#[test]
fn a_chase_replays_and_a_save_keeps_its_distance() {
    let (w, loaded) = replays_and_saves(hall().world(), "descend move:E*2");
    assert_eq!(loaded.state.away, w.state.away);
    assert_eq!(w.state.away.len(), 1);
    replays_and_saves(
        hall().world(),
        "move:E*3 descend move:E*3 move:W*3 ascend wait*9",
    );
}
