//! Running to a cell and to the stairs (`run_to.rs`): by the shortest walk the player knows,
//! told by nothing they do not know; to the nearest stairs by that walk, not the crow's flight;
//! stopped as a run is; refused, taking no time, with nowhere to walk to.

use crate::test_support::{last_text as last, replays_and_saves, scene};
use crate::world::*;

/// The built-in content with `map`, lit: the player at `@`, a kobold at `k`, fences
/// (transparent, not walkable) at `F`, a secret door at `S`, a chest at `C`, an alarm trap
/// the player knows of at `^` and a hidden one at `_`, stairs at `<` and `>` (to a level of
/// their own).
fn world(map: &str) -> World {
    scene(map)
        .level("ambient = [200, 200, 200, 0]")
        .legend('k', "creature = \"kobold\"")
        .legend('F', "terrain = \"fence\"")
        .legend('S', "terrain = \"door_closed\", secret = true")
        .legend('C', "terrain = \"chest\"")
        .legend('^', "trap = \"alarm\", known = true")
        .legend('_', "trap = \"alarm\"")
        .legend('>', "terrain = \"stairs_down\", to = \"test_below\"")
        .legend('<', "terrain = \"stairs_up\", to = \"test_below\"")
        .also(
            "test_below",
            scene("#####\n#<.>#\n#####")
                .level("name = \"Below\"\nambient = [200, 200, 200, 0]")
                .legend('<', "terrain = \"stairs_up\", to = \"scene\"")
                .legend('>', "terrain = \"stairs_down\", to = \"scene\""),
        )
        .start("hp = 400")
        .seed(1)
        .world()
}

fn down(w: &mut World) -> Outcome {
    w.apply(&Action::RunToStairs(StairsDir::Down))
}

/// Stairs down five cells off as the crow flies, but penned by fences round which the walk is
/// thirteen steps; another six off and six steps away.
const PENNED: &str = "\
##############
#......F>....#
#..@...F.....#
#......FFFFF.#
#............#
#............#
#............#
#............#
#..>.........#
##############
";

#[test]
fn the_nearest_stairs_are_the_nearest_walk_and_the_run_stops_on_them() {
    let mut w = world(PENNED);
    let said = w.messages().len();
    let outcome = down(&mut w);
    assert!(outcome.took_turn);
    assert_eq!(
        w.player_pos(),
        Pos::new(3, 8),
        "on the stairs nearer by the walk"
    );
    assert_eq!(w.state.current_level, "scene", "not taken");
    assert_eq!(w.messages().len(), said + 1, "only what is here");
    assert_eq!(last(&w), "There is a staircase down here.");
    // On them, the run says so and takes no time; the stairs key takes them.
    let turn = w.state.turn;
    down(&mut w);
    assert_eq!(w.state.turn, turn);
    assert_eq!(last(&w), "You are on the staircase down already.");
    w.apply(&Action::Descend);
    assert_eq!(w.state.current_level, "test_below");
}

#[test]
fn stairs_the_player_has_not_found_are_never_walked_to() {
    // Stairs down behind a closed door, out of sight; the stairs up are seen.
    let map = "\
##########
#@......<#
####+#####
#>.......#
##########
";
    let mut w = world(map);
    assert_eq!(
        w.state.current().terrain[Pos::new(1, 3)],
        w.content.terrain_id("stairs_down").expect("stairs")
    );
    let turn = w.state.turn;
    down(&mut w);
    assert_eq!(w.state.turn, turn, "no time passes");
    assert_eq!(w.player_pos(), Pos::new(1, 1));
    assert_eq!(last(&w), "You know of no way down here.");
    // The stairs up, seen, are run to.
    w.apply(&Action::RunToStairs(StairsDir::Up));
    assert_eq!(w.player_pos(), Pos::new(8, 1));
}

#[test]
fn stairs_seen_but_with_no_known_way_there_are_refused() {
    let map = "\
##########
#@...F>..#
#....S...#
##########
";
    let mut w = world(map);
    let turn = w.state.turn;
    down(&mut w);
    assert_eq!(w.state.turn, turn, "no time passes");
    assert_eq!(w.player_pos(), Pos::new(1, 1));
    assert_eq!(last(&w), "You know of no path to a way down.");
}

#[test]
fn a_hostile_coming_close_stops_the_run_to_the_stairs() {
    let mut w = world(
        "\
####################
#@................>#
#FFFFFFFFFFFFFFFFFF#
#.............k....#
####################
",
    );
    down(&mut w);
    let kobold = (w.state.actors.values())
        .find(|a| a.id != w.state.player)
        .expect("the kobold");
    assert!(kobold.pos.chebyshev(w.player_pos()) <= w.stop_within());
    assert!(w.player_pos().x < 18, "stopped short of the stairs");
    assert_eq!(last(&w), "The kobold comes close; you stop running.");
}

#[test]
fn a_run_to_the_stairs_records_and_replays() {
    let (w, _) = replays_and_saves(world(PENNED), "run:> run:N run:<");
    assert_eq!(w.player_pos().x, 3);
}

fn up(w: &mut World) -> Outcome {
    w.apply(&Action::RunToStairs(StairsDir::Up))
}

/// Whether a trap went off in what `outcome` perceived.
fn sprang(outcome: &Outcome) -> bool {
    (outcome.events.iter()).any(|e| matches!(e, Event::TrapSprung { .. }))
}

#[test]
fn the_run_opens_a_closed_door_in_the_way_and_goes_on() {
    // The stairs up seen through the fence; the only way there is the door.
    let mut w = world(
        "\
##########
#@...F..<#
#....+...#
#....F...#
##########
",
    );
    let door = Pos::new(5, 2);
    assert!(w.state.current().is_closed_door(&w.content, door));
    up(&mut w);
    assert_eq!(w.player_pos(), Pos::new(8, 1), "on the stairs");
    assert!(
        !w.state.current().is_closed_door(&w.content, door),
        "opened"
    );
    assert_eq!(last(&w), "There is a staircase up here, leading to Below.");
}

#[test]
fn a_longer_walk_round_a_known_trap_is_taken_over_one_across_it() {
    let mut w = world(
        "\
############
#@...^....<#
#.FFFFFFFF.#
#..........#
############
",
    );
    let outcome = up(&mut w);
    assert_eq!(w.player_pos(), Pos::new(10, 1), "on the stairs");
    assert!(!sprang(&outcome), "the trap left alone");
}

#[test]
fn a_known_trap_on_the_only_walk_stops_the_run_beside_it() {
    let mut w = world(
        "\
##########
#@..^...<#
##########
",
    );
    let outcome = up(&mut w);
    assert!(outcome.took_turn);
    assert_eq!(w.player_pos(), Pos::new(3, 1), "beside the trap");
    assert_eq!(last(&w), "A trap lies in the way.");
    assert!(!sprang(&outcome));
    // Pressed again beside it: said again, and no time passes.
    let turn = w.state.turn;
    up(&mut w);
    assert_eq!((w.player_pos(), w.state.turn), (Pos::new(3, 1), turn));
    assert_eq!(last(&w), "A trap lies in the way.");
    // The player steps onto it themselves; from there the run goes on.
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), Pos::new(4, 1));
    up(&mut w);
    assert_eq!(w.player_pos(), Pos::new(8, 1), "on the stairs");
}

#[test]
fn a_trap_the_player_does_not_know_of_is_no_reason_to_walk_round() {
    let mut w = world(
        "\
############
#@..._....<#
#.FFFFFFFF.#
#..........#
############
",
    );
    assert!(
        sprang(&up(&mut w)),
        "the straight walk, over the hidden trap"
    );
}

/// The world-sized fixture with five chunks loaded in a row, two either side of the player's
/// (`docs/design/continuous-world.md` §6.1): every loaded cell remembered grass, and stairs down
/// remembered at `stairs` from the top-left of the chunk `east` of the player's. The player
/// stands in the middle of their chunk, so the two outer chunks are loaded but out of focus.
fn row_of_chunks(east: i32, stairs: (i32, i32)) -> World {
    use crate::chunk::{CHUNK, Chunk};
    use crate::test_support::{builtin, chunked_world, on_chunked_world};
    let anchor = Chunk::new(14, 27);
    let chunks: Vec<Chunk> = (-2..=2)
        .map(|d| Chunk::new(anchor.x + d, anchor.y))
        .collect();
    let mut level = chunked_world(&chunks);
    let content = builtin();
    let grass = content.terrain_id("grass");
    for c in &chunks {
        let o = c.origin();
        for (x, y) in (0..CHUNK).flat_map(|y| (0..CHUNK).map(move |x| (x, y))) {
            if let Some(grass) = grass {
                level.terrain.remember(Pos::new(o.x + x, o.y + y), grass);
            }
        }
    }
    let o = Chunk::new(anchor.x + east, anchor.y).origin();
    let p = Pos::new(o.x + stairs.0, o.y + stairs.1);
    let down = content.terrain_id("stairs_down");
    let down = down.expect("stairs down");
    level.set_terrain(
        (&content, &mut crate::light::LightCache::default()),
        [(p, down)],
    );
    level.terrain.remember(p, down);
    let middle = anchor.origin();
    on_chunked_world(level, Pos::new(middle.x + CHUNK / 2, middle.y + CHUNK / 2))
}

fn toward_down(w: &World) -> Option<Dir> {
    let view = w.perception();
    let stairs = super::run_to::stairs_toward(&view, StairsDir::Down)?;
    view.way_to(stairs)?.first().copied()
}

#[test]
fn on_a_chunked_level_the_walk_to_the_stairs_crosses_chunk_lines_in_focus() {
    let w = row_of_chunks(1, (20, 60));
    let at = w.player_pos();
    let step = toward_down(&w).expect("a walk to the stairs in the next chunk east");
    assert!(at.step(step).x > at.x, "{step:?}: toward the stairs");
}

#[test]
fn on_a_chunked_level_stairs_known_beyond_focus_are_not_walked_to() {
    let w = row_of_chunks(2, (20, 60));
    assert_eq!(toward_down(&w), None, "the walk holds focus only");
}

/// The cells of the way the player knows to `to`, their own left out; `None` for none.
fn way(w: &World, to: Pos) -> Option<Vec<Pos>> {
    let way = w.perception().way_to(to)?;
    Some(w.player_pos().walk(&way).skip(1).collect())
}

/// Runs to `to` and gives the line said last, checking that no time passed and nothing moved.
fn refused(w: &mut World, to: Pos) -> String {
    let before = (w.player_pos(), w.state.turn, w.state.time);
    w.apply(&Action::RunTo(to));
    assert_eq!((w.player_pos(), w.state.turn, w.state.time), before);
    last(w)
}

#[test]
fn a_run_to_a_cell_walks_the_way_it_shows_and_replays() {
    let mut w = world(PENNED);
    let to = Pos::new(8, 1);
    let shown = way(&w, to).expect("a way round the fences");
    let mut walked = Vec::new();
    w.start(&Action::RunTo(to));
    walked.push(w.player_pos());
    while w.run_pending() {
        w.go_on();
        walked.push(w.player_pos());
    }
    assert_eq!(walked, shown);
    assert_eq!(w.player_pos(), to);
    replays_and_saves(world(PENNED), "run:8,1 run:3,2");
}

#[test]
fn a_run_ends_beside_what_stands_on_its_cell() {
    let map = "\
##########
#@...F...#
#....F...#
#....+..C#
##########
";
    let door = Pos::new(5, 3);
    let mut w = world(map);
    w.apply(&Action::RunTo(door));
    assert_eq!(w.player_pos().chebyshev(door), 1);
    assert!(w.state.current().is_closed_door(&w.content, door), "shut");
    assert_eq!(refused(&mut w, door), "You need go no farther.");
    // A chest, through the door, which is opened on the way.
    let chest = Pos::new(8, 3);
    w.apply(&Action::RunTo(chest));
    assert_eq!(w.player_pos().chebyshev(chest), 1);
}

/// A hidden door, a hidden trap, and what lies out of sight leave the way, its absence, and
/// what is said of that as they are without them.
#[test]
fn the_way_tells_nothing_the_player_does_not_know() {
    // The fenced cells are seen; the room below is not, nor the short cut to them through it.
    let hidden = "\
############
#@..._....F.#
#.FFFFFFF.F.#
#...........#
###S########
#...........#
############
";
    let plain = hidden.replace('_', ".").replace('S', "#");
    let (mut secret, mut open) = (world(hidden), world(&plain));
    let mut found = 0;
    for p in (0..7).flat_map(|y| (0..13).map(move |x| Pos::new(x, y))) {
        let shown = way(&secret, p);
        assert_eq!(shown, way(&open, p), "{p:?}");
        found += usize::from(shown.is_some());
    }
    assert!(found > 0, "some cells have a way");
    // The hidden door, the wall beside it, a cell never seen, and one off the level.
    for p in [(3, 4), (5, 4), (3, 5), (99, -1)].map(|(x, y)| Pos::new(x, y)) {
        for w in [&mut secret, &mut open] {
            assert_eq!(refused(w, p), "You know of no way there.");
        }
    }
}

#[test]
fn the_way_goes_round_harm_and_stops_beside_it_where_there_is_no_other() {
    let round = "\
#########
#@..W...#
#.FFFFF.#
#.......#
#########
";
    let web = |map: &str| {
        scene(map)
            .legend('W', "terrain = \"web\"")
            .legend('F', "terrain = \"fence\"")
            .world()
    };
    let mut w = web(round);
    let to = Pos::new(7, 1);
    let shown = way(&w, to).expect("a way round");
    assert!(!shown.contains(&Pos::new(4, 1)), "{shown:?}");
    // Fire they remember there is harm as the web is.
    let burning = w
        .content
        .terrain_id("burning_grass")
        .expect("burning grass");
    let ground = super::run_to::Ground::of(&w.perception());
    assert!(ground.danger(Pos::new(3, 1)).is_none());
    drop(ground);
    w.state.current_mut().set_terrain(
        (&w.content.clone(), &mut crate::light::LightCache::default()),
        [(Pos::new(3, 1), burning)],
    );
    let view = w.perception();
    assert!(
        super::run_to::Ground::of(&view)
            .danger(Pos::new(3, 1))
            .is_some()
    );

    let mut w = web("#######\n#@.W..#\n#######");
    w.apply(&Action::RunTo(Pos::new(5, 1)));
    assert_eq!(w.player_pos(), Pos::new(2, 1));
    assert_eq!(last(&w), "Danger lies in the way.");

    // Ice that looks too thin to bear them is harm, thick ice is ground.
    for (mm, end) in [(20, 2), (200, 5)] {
        let mut w = scene("#######\n#@.i..#\n#######")
            .level("temperature = -5")
            .legend('i', &format!("terrain = \"water\", ice = {mm}"))
            .world();
        w.apply(&Action::RunTo(Pos::new(5, 1)));
        assert_eq!(w.player_pos(), Pos::new(end, 1), "{mm} mm");
    }
}

/// Two ways as long as each other round a block, both remembered, the walls along them learnt on
/// the way: the run takes one of them and keeps to it.
#[test]
fn a_run_never_swings_between_two_equal_ways() {
    let mut w = world(
        "\
#############
#...........#
#.####.####.#
#@F.......F.#
#.####.####.#
#...........#
#############
",
    );
    let floor = w.state.current().terrain[Pos::new(1, 1)];
    let ring = (1..12).flat_map(|x| [(x, 1), (x, 5)]);
    for (x, y) in ring.chain([(11, 2), (11, 4)]) {
        let level = w.state.current_mut();
        level.terrain.remember(Pos::new(x, y), floor);
    }
    let to = Pos::new(11, 3);
    let known = |w: &World| {
        let view = w.perception();
        (view.focus().cells())
            .filter(|&p| super::run::terrain_at(&view, p).is_some())
            .count()
    };
    let (mut left, before) = (way(&w, to).expect("a way").len(), known(&w));
    w.start(&Action::RunTo(to));
    loop {
        let now = way(&w, to).expect("a way still").len();
        assert_eq!(now, left - 1, "at {:?}", w.player_pos());
        left = now;
        if !w.run_pending() {
            break;
        }
        w.go_on();
    }
    assert_eq!(w.player_pos(), to);
    assert!(known(&w) > before, "the map became known on the way");
}

#[test]
fn on_the_surface_only_places_of_the_players_square_are_listed() {
    use crate::chunk::Chunk;
    for (east, listed) in [(0, true), (1, false)] {
        let w = row_of_chunks(east, (20, 60));
        let view = w.perception();
        let stairs = super::run_to::stairs_toward(&view, StairsDir::Down).expect("in focus");
        let places = view.places();
        assert_eq!(places.iter().any(|p| p.at == stairs), listed, "{east} east");
        let here = Chunk::of(w.player_pos());
        assert!(
            places.iter().all(|p| Chunk::of(p.at) == here),
            "{east} east"
        );
    }
}
