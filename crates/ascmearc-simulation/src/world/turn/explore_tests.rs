//! Exploring (`explore.rs`): to what is unseen, by what the player knows alone, round every known
//! hazard; each thing that stops it; and what is said with nothing left.

use crate::test_support::{Scene, last_text as last, replays_and_saves, run, scene, texts, world};
use crate::world::test_actors::set_nutrition;
use crate::world::*;

/// Lit rooms with `map`: a kobold that stays put at `k`, a hare at `r`, a dagger at `d`, a
/// closed door at `+`, a locked one at `L`, a secret one at `S`, a fence at `F`, a known trap at
/// `^`, stairs down at `>`.
fn rooms(map: &str) -> Scene {
    scene(map)
        .level("ambient = [200, 200, 200, 0]")
        .without_hunger()
        .legend('k', "creature = \"kobold\"")
        .legend('r', "creature = \"hare\"")
        .legend('d', "objects = [\"dagger\"]")
        .legend('+', "terrain = \"door_closed\"")
        .legend('L', "terrain = \"door_closed\", locked = true")
        .legend('S', "terrain = \"door_closed\", secret = true")
        .legend('F', "terrain = \"fence\"")
        .legend('^', "trap = \"alarm\", known = true")
        .legend('>', "terrain = \"stairs_down\", to = \"scene\"")
        .start("hp = 400")
        .seed(1)
}

fn explore(w: &mut World) -> String {
    let outcome = w.apply(&Action::Explore);
    assert!(outcome.took_turn, "{:?}", texts(w).last());
    last(w)
}

/// Explores where there is no step to take: no time passes. What is said of it.
fn refused(w: &mut World) -> String {
    let before = (w.player_pos(), w.state.time, w.state.turn);
    w.apply(&Action::Explore);
    assert_eq!((w.player_pos(), w.state.time, w.state.turn), before);
    last(w)
}

/// A room with a closet behind a door, a passage to a second room, and the stairs in the first.
const HOUSE: &str = "\
####################
#@....#######......#
#.....#.....+......#
#.......###.#......#
#.>...#...#.########
####+##...#........#
#.....#####.######.#
#######   #........#
          ##########";

const DONE: &str = "There is nothing left here that you can explore.";

#[test]
fn it_walks_till_all_is_seen_then_to_the_stairs_and_says_so() {
    let mut w = rooms(HOUSE).world();
    assert_eq!(explore(&mut w), DONE);
    assert_eq!(w.player_pos(), Pos::new(2, 4), "on the stairs, not taken");
    let view = w.perception();
    let area = view.level.whole();
    let walked = |p: &Pos| view.level.terrain[*p] == w.content.terrain_id("floor").unwrap();
    let unseen: Vec<Pos> = (area.cells().filter(walked))
        .filter(|&p| view.beside_the_unknown(p, area))
        .collect();
    assert_eq!(unseen, [], "every floor was seen, and all beside it");
    assert_eq!(refused(&mut w), DONE);
}

#[test]
fn taken_step_by_step_it_is_the_same_and_it_replays() {
    let mut whole = rooms(HOUSE).world();
    whole.apply(&Action::Explore);
    let mut stepped = rooms(HOUSE).world();
    stepped.start(&Action::Explore);
    while stepped.run_pending() {
        stepped.go_on();
    }
    assert_eq!(stepped.state_hash(), whole.state_hash());
    replays_and_saves(rooms(HOUSE).world(), "explore move:N explore");
}

#[test]
fn a_hidden_door_changes_nothing() {
    let hidden = "\
##############
#@....#......#
#.....S..d...#
#.....#......#
####+#########
#............#
##############";
    let (mut secret, mut wall) = (
        rooms(hidden).world(),
        rooms(&hidden.replace('S', "#")).world(),
    );
    for w in [&mut secret, &mut wall] {
        w.start(&Action::Explore);
    }
    while wall.run_pending() {
        assert!(secret.run_pending());
        assert_eq!(secret.player_pos(), wall.player_pos());
        secret.go_on();
        wall.go_on();
    }
    assert!(!secret.run_pending());
    assert_eq!(secret.player_pos(), wall.player_pos());
    assert_eq!(texts(&secret), texts(&wall));
    assert_eq!(last(&wall), DONE);
}

/// However far off, and each time; a hare never does.
#[test]
fn a_foe_coming_into_view_stops_it_and_a_harmless_creature_does_not() {
    let map = "\
#########################
#@.#...................k#
#..+....................#
#########################";
    let mut w = rooms(map).world();
    let line = "A kobold comes into view; you stop exploring.";
    assert_eq!(explore(&mut w), line);
    assert!(w.player_pos().x < 5, "seen from the door");
    let mut w = rooms(&map.replace('k', "r")).world();
    assert_eq!(explore(&mut w), DONE);
}

/// A guard who keeps their post bars the near way, and only the crossing sees them there: turned
/// back, the player forgets them and would turn again for ever.
#[test]
fn it_goes_to_and_fro_before_no_one() {
    let mut w = rooms(
        "\
########################
#..@...................#
###.##################.#
###.##################.#
###g##################.#
###.##################.#
###.........##########.#
########################",
    )
    .legend('g', "creature = \"shopkeeper\"")
    .world();
    w.start(&Action::Explore);
    for _ in 0..50 {
        w.go_on();
    }
    assert!(!w.run_pending());
    assert_eq!(last(&w), "Something is in the way.");
}

/// Whoever will not make way on the only way on is named, seen as the player sets out or on the
/// way, and the stairs are not made for.
#[test]
fn someone_holding_the_only_way_is_named() {
    let mut w = rooms("###########\n#>@...k...#\n#########.#\n#.........#\n###########").world();
    assert_eq!(refused(&mut w), "The kobold stands in your way.");

    let mut w = rooms("########\n#>.@...#\n######.#\n######g#\n######.#\n#......#\n########")
        .legend('g', "creature = \"shopkeeper\"")
        .world();
    assert_eq!(explore(&mut w), "The shopkeeper stands in your way.");
    assert!(w.player_pos().x > 3, "{:?}", w.player_pos());
}

#[test]
fn a_thing_seen_for_the_first_time_stops_it_short_of_it() {
    let mut w = rooms(
        "\
################
#@.#.......d...#
#..+...........#
#..########+####
#..#      #....#
####      ######",
    )
    .world();
    assert_eq!(explore(&mut w), "You see a dagger and stop exploring.");
    assert!(w.player_pos().x < 5);
    assert_eq!(explore(&mut w), DONE, "known now, it stops nothing");
    assert_eq!(w.state.player().inventory.len(), 0, "and it is left there");
}

#[test]
fn a_locked_door_is_tried_once_and_bars_only_what_lies_behind_it() {
    let mut w = rooms(
        "\
###########
#....L....#
#@...######
#.........#
#########.#
#.........#
###########",
    )
    .world();
    let mut lines = vec![explore(&mut w)];
    assert_eq!(lines[0], "The door is locked.");
    lines.push(explore(&mut w));
    assert_eq!(lines[1], "A locked door bars the way.");
    assert!(w.player_pos().chebyshev(Pos::new(5, 1)) == 1, "beside it");
    assert!(
        !w.perception()
            .beside_the_unknown(Pos::new(1, 5), w.state.current().whole())
    );
    assert_eq!(refused(&mut w), "A locked door bars the way.");
}

#[test]
fn it_goes_round_a_known_trap_and_stops_beside_one_on_the_only_way() {
    let sprang = |o: &Outcome| (o.events.iter()).any(|e| matches!(e, Event::TrapSprung { .. }));
    let round = "\
###########
#@..^.....#
#.FFFFFFF.#
#.........#
#########.#
#.........#
###########";
    let mut w = rooms(round).world();
    let outcome = w.apply(&Action::Explore);
    assert!(!sprang(&outcome));
    assert_eq!(last(&w), DONE);

    let mut w = rooms("#########\n#@..^...#\n#######.#\n#.......#\n#########").world();
    assert_eq!(explore(&mut w), "A trap lies in the way.");
    assert_eq!(w.player_pos(), Pos::new(3, 1));
    assert_eq!(refused(&mut w), "A trap lies in the way.");
}

/// Never into deep water, lava, or fire: not to see behind them.
#[test]
fn it_never_steps_into_what_harms() {
    for (harm, says) in [
        ("deep_water", DONE),
        ("lava", DONE),
        ("web", "Danger lies in the way."),
        ("burning_grass", "Danger lies in the way."),
    ] {
        let mut w = rooms("#########\n#@..H...#\n#######.#\n#.......#\n#########")
            .legend('H', &format!("terrain = \"{harm}\""))
            .world();
        w.apply(&Action::Explore);
        assert!(w.player_pos().x < 4, "{harm}");
        assert_eq!(last(&w), says, "{harm}");
    }
}

/// Hunger growing worse and hit points under the share end it between two steps.
#[test]
fn hunger_and_wounds_stop_it() {
    let after = |hp: i32| {
        let mut w = rooms(HOUSE).world();
        w.start(&Action::Explore);
        w.player_mut().hp = hp;
        assert!(w.run_pending());
        w.go_on();
        (w.run_pending(), last(&w))
    };
    let hurt = "You are badly hurt; you stop exploring.";
    let share = |w: &World| w.content.tuning().long_action.hurt * w.state.player().max_hp() / 100;
    let share = share(&rooms(HOUSE).world());
    assert_eq!(after(share - 1), (false, hurt.into()));
    assert!(after(share + 1).0, "not yet");

    let mut w = scene(HOUSE)
        .legend('+', "terrain = \"door_closed\"")
        .legend('>', "terrain = \"stairs_down\", to = \"scene\"")
        .level("ambient = [200, 200, 200, 0]")
        .world();
    let edge = w.content.hunger().states.not_hungry;
    set_nutrition(&mut w, edge);
    let line = explore(&mut w);
    assert!(line.contains("hungry"), "{line}");
}

/// Whoever makes way does not block it, in a corridor one cell wide: for a run to a cell, to the
/// stairs, in a direction, and exploring.
#[test]
fn a_companion_in_a_corridor_blocks_no_way() {
    for (action, x) in [("run:8,1", 8), ("run:>", 9), ("run:E", 9), ("explore", 9)] {
        let mut w = rooms("###########\n#@.......>#\n###########").world();
        run(&mut w, "ally:hound");
        assert!(w.perception().actor_at(Pos::new(2, 1)).is_some());
        assert!(run(&mut w, action)[0].took_turn, "{action}");
        assert_eq!(w.player_pos(), Pos::new(x, 1), "{action}: {:?}", texts(&w));
        assert!(texts(&w).iter().any(|m| m.contains("swap places")));
    }
}

/// On the surface only the square the player stands in is explored: ground unseen in the next
/// one is no goal.
#[test]
fn on_the_surface_it_keeps_to_the_players_square() {
    use crate::chunk::{CHUNK, Chunk};
    use crate::test_support::{builtin, chunked_world, on_chunked_world};
    let home = Chunk::new(14, 27);
    let chunks = [home, Chunk::new(15, 27)];
    let step = |unseen: Pos| {
        let mut level = chunked_world(&chunks);
        let grass = builtin().terrain_id("grass").expect("grass");
        for o in chunks.map(Chunk::origin) {
            for (x, y) in (0..CHUNK).flat_map(|y| (0..CHUNK).map(move |x| (x, y))) {
                let p = Pos::new(o.x + x, o.y + y);
                if p != unseen {
                    level.terrain.remember(p, grass);
                }
            }
        }
        let o = home.origin();
        let w = on_chunked_world(level, Pos::new(o.x + 60, o.y + 60));
        w.explore_step()
    };
    let o = home.origin();
    assert_eq!(step(Pos::new(o.x + 119, o.y + 60)), Ok(Dir::E));
    assert_eq!(
        step(Pos::new(o.x + 121, o.y + 60)),
        Err(crate::msg::turn::NOTHING_LEFT_TO_EXPLORE.into())
    );
}

/// On the map of the land every step is a journey: no key sets out over all of it.
#[test]
fn on_the_map_it_is_refused() {
    let mut w = scene("ggg\ng@g\nggg")
        .level("kind = \"overworld\"")
        .legend('g', "terrain = \"plains\"")
        .legend('@', "terrain = \"plains\"")
        .world();
    assert_eq!(
        refused(&mut w),
        "You can explore only a square you have gone down into."
    );
}

/// In the dark the edge of a lit room shows nothing more: tried once, and said; a second press
/// takes no time. With a light in hand it is tried again.
#[test]
fn dark_ground_is_tried_once_for_each_light() {
    let map = "####################\n#@.................#\n####################";
    let mut w = scene(map)
        .level("ambient = [0, 0, 0, 0]")
        .without_hunger()
        .start("wield = [\"lantern\"]")
        .world();
    let dark = "It is too dark to see what lies further on.";
    assert_eq!(refused(&mut w), dark);
    w.apply(&Action::UseTool);
    assert_eq!(explore(&mut w), DONE);
    assert!(w.player_pos().x > 10, "it walked: {:?}", w.player_pos());
}

/// Gimmwīc with all of its own square known, the player on its way out: with the Skeul Hir
/// opened, a way they know leads on from there into the unknown.
#[test]
fn with_a_way_leading_on_from_the_place_it_says_so() {
    let ends = |opened: bool| {
        let mut w = world("ascmearc");
        run(&mut w, "travel:gimmwic");
        if opened {
            run(&mut w, "reveal:skeul_hir");
        }
        let area = w.state.current().place_area(w.player_pos());
        for p in area.cells() {
            let level = w.state.current_mut();
            if let Some(&t) = level.terrain.get(p) {
                level.terrain.remember(p, t);
            }
        }
        w.perceive(&mut Vec::new());
        // The first press may walk to the stairs.
        while w.apply(&Action::Explore).took_turn {}
        last(&w)
    };
    assert_eq!(ends(false), DONE);
    assert_eq!(
        ends(true),
        "Nothing is left to explore here, but a way leads on into the unknown."
    );
}
