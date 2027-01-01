//! The entrances drawn by hand (`[dungeon.entrance] map`): each a place on the land that is walked
//! into, with its dungeon's danger, folk, and loot on its paving and the stair to the first level.

use crate::content::{Placed, SURFACE, StairsDir};
use crate::test_support::{
    CONTENT, alone, quiet, run as act, stand_and_look, stand_at, times_said_part,
};
use crate::world::*;

/// Every drawn entrance: its level's id and its cell of the map.
fn drawn() -> Vec<(String, Pos)> {
    let map = CONTENT.overworld_of("ascmearc").expect("a map");
    let found: Vec<_> = CONTENT
        .dungeons()
        .map(|def| def.first_id())
        .filter(|id| CONTENT.drawn(id).is_some())
        .map(|id: String| {
            let at = CONTENT.location_of(map, &id).expect("a cell of the map");
            (id, at)
        })
        .collect();
    assert!(!found.is_empty());
    found
}

/// A run come down from the map onto the found entrance on cell `at`.
fn come_down(at: Pos) -> World {
    let mut w = quiet("ascmearc");
    let map = CONTENT.overworld_of("ascmearc").expect("a map");
    if let Some(hidden) = map.hidden.get(&at) {
        w.reveal_location(&hidden.id);
    }
    stand_at(&mut w, at);
    act(&mut w, "descend levelup:auto");
    assert_eq!(w.state.current_level, SURFACE);
    w
}

fn is_within(w: &World, id: &str, p: Pos) -> bool {
    CONTENT.is_paved(id, p) || w.state.current().roofed_at(&w.content, p)
}

fn stair(w: &World) -> Pos {
    let down = |s: &&crate::content::StairsLink| s.dir == StairsDir::Down;
    (w.state.here().stairs.iter().find(down).expect("a `>`")).pos
}

#[test]
fn down_on_a_drawn_entrance_lands_on_its_start_in_sight_of_it() {
    for (id, at) in drawn() {
        let w = come_down(at);
        let me = w.player_pos();
        assert_eq!(w.state.here().id, id.as_str());
        let lies = CONTENT.world_of("ascmearc").and_then(|w| w.place(&id));
        let start = CONTENT.drawn(&id).and_then(|map| map.player_start);
        assert_eq!(lies.zip(start).map(|(l, p)| l.cell(p)), Some(me), "{id}");
        assert!(!is_within(&w, &id, me), "{id}: before it, not in it");
        let level = w.state.current();
        // Its floor, or the earth, rock, and stones it is under.
        let rock = [
            "packed_earth",
            "granite",
            "crag",
            "standing_stone",
            "boulder",
        ];
        let rock = rock.map(|id| CONTENT.terrain_id(id).expect("a terrain"));
        let of_it = |p: Pos| is_within(&w, &id, p) || rock.contains(&level.terrain[p]);
        // The land round the map may have rocks of its own.
        let seen = (lies.expect("its place").cells.cells())
            .filter(|p| of_it(*p) && w.perception.is_visible(*p))
            .count();
        assert!(seen > 20, "{id}: {seen} cells of it seen");
    }
}

/// Nobody has told of it: `>` comes down as on any square, and the sight of its floor finds it, by
/// day or, where a fire of its own shows it, by night, not the square itself.
#[test]
fn a_hidden_drawn_entrance_is_found_by_the_sight_of_its_floor() {
    let map = CONTENT.overworld_of("ascmearc").expect("a map");
    let (mut by_night, mut missed) = (0, 0);
    for (id, at) in drawn() {
        let Some(hidden) = map.hidden.get(&at) else {
            continue;
        };
        let lies = CONTENT.world_of("ascmearc").and_then(|w| w.place(&id));
        let start = CONTENT.drawn(&id).and_then(|map| map.player_start);
        let start = (lies.zip(start).map(|(l, p)| l.cell(p))).expect("a start");
        let in_sight = |w: &World| {
            let square = w.state.current().place_area(start);
            (square.cells()).any(|p| w.perception.is_visible(p) && is_within(w, &id, p))
        };
        let found = |w: &World| w.state.revealed.contains(&hidden.id);
        let sides = [Dir::N, Dir::E, Dir::S, Dir::W].into_iter();
        for (night, came) in sides.flat_map(|side| [(false, side), (true, side)]) {
            let mut w = quiet("ascmearc");
            stand_at(&mut w, at);
            act(&mut w, if night { "skip:14h" } else { "skip:4h" });
            assert_eq!(w.perception().sun().is_some_and(|s| s.is_night()), night);
            w.state.last_step = Some(came);
            act(&mut w, "descend");
            assert_ne!(w.player_pos(), start, "{id}: as on any square");
            alone(&mut w);
            let mut seen = in_sight(&w);
            assert_eq!(found(&w), seen, "{id}: night {night}, on the {came:?} way");
            missed += i32::from(!seen);
            stand_and_look(&mut w, start);
            seen |= in_sight(&w);
            assert_eq!(found(&w), seen, "{id}: night {night}, before it");
            assert!(night || seen, "{id}: seen by day");
            by_night += i32::from(night && seen);
            if seen {
                act(&mut w, "ascend");
                w.let_walk_go();
                act(&mut w, "descend");
                assert_eq!(w.player_pos(), start, "{id}: and `>` comes down before it");
            }
        }
    }
    assert!(by_night > 0, "none seen by its own light");
    assert!(missed > 0, "all seen from anywhere in the square");
}

/// From the fen north of the nave by night, the fire in Fennmynster's tower shows four cells of the
/// floor under its roof, and no paving: that is enough to have found it.
#[test]
fn fennmynster_is_found_by_its_towers_fire() {
    let id = "fennmynster:0";
    let map = CONTENT.overworld_of("ascmearc").expect("a map");
    let at = CONTENT.location_of(map, id).expect("a cell of the map");
    let lies = CONTENT.world_of("ascmearc").and_then(|w| w.place(id));
    let cell = |x, y| lies.expect("a place").cell(Pos::new(x, y));
    let mut w = quiet("ascmearc");
    stand_at(&mut w, at);
    act(&mut w, "skip:14h");
    w.state.last_step = Some(Dir::N);
    act(&mut w, "descend");
    alone(&mut w);
    let found = |w: &World| w.state.revealed.contains("fennmynster");
    assert!(!found(&w), "out of sight of it");
    stand_and_look(&mut w, cell(36, 8));
    let level = w.state.current();
    for p in [(21, 21), (20, 22), (19, 23), (18, 24)].map(|(x, y)| cell(x, y)) {
        assert!(w.perception.is_visible(p) && level.roofed_at(&w.content, p));
    }
    let mut square = level.place_area(cell(0, 0)).cells();
    assert!(!square.any(|p| CONTENT.is_paved(id, p) && w.perception.is_visible(p)));
    assert!(found(&w));
}

#[test]
fn the_stair_in_a_drawn_entrance_leads_to_the_first_level_and_back() {
    for (id, at) in drawn() {
        let mut w = come_down(at);
        alone(&mut w);
        let on = stair(&w);
        stand_and_look(&mut w, on);
        act(&mut w, "descend");
        assert_eq!(w.state.here().id, id.replace(":0", ":1").as_str());
        assert_eq!(w.player_pos(), on, "{id}: one stair");
        alone(&mut w);
        act(&mut w, "ascend");
        assert_eq!(
            (w.state.current_level.as_str(), w.player_pos()),
            (SURFACE, on),
            "{id}"
        );
    }
}

#[test]
fn a_drawn_entrances_folk_and_loot_are_the_dungeons_and_keep_to_it() {
    for (id, at) in drawn() {
        let w = come_down(at);
        let first = id.replace(":0", ":1");
        assert_eq!(w.danger(&id), w.danger(&first));
        let folk = &(CONTENT.spawning(&first)).expect("a danger").2.population;
        let level = w.state.current();
        let square = level.place_area(w.player_pos());
        let of_it: Vec<Pos> = (w.state.actors.values())
            .filter(|a| a.level == SURFACE && square.contains(a.pos))
            .filter(|a| folk.contains(&a.creature))
            .map(|a| a.pos)
            .collect();
        assert!(!of_it.is_empty(), "{id}: nobody there");
        // The land round the map may have things of its own.
        let map = (CONTENT.world_of("ascmearc").and_then(|w| w.place(&id))).expect("its place");
        let loot: Vec<Pos> = (level.objects.keys().copied())
            .filter(|p| map.cells.contains(*p))
            .collect();
        assert!(!loot.is_empty(), "{id}: nothing there");
        for p in loot {
            assert!(is_within(&w, &id, p), "{id}: loot at {p}");
        }
        // Coming down took a turn, in which any of them may have stepped off it.
        for p in of_it {
            let near = |d: &Dir| is_within(&w, &id, p.step(*d));
            assert!(
                is_within(&w, &id, p) || Dir::ALL.iter().any(near),
                "{id}: one at {p}"
            );
        }
    }
}

/// By `>` or over the land, the dungeon is come to at the first step into it, whichever cell of it
/// that is, and once.
#[test]
fn the_first_step_into_a_drawn_entrance_is_the_arrival() {
    for (id, at) in drawn() {
        let mut w = come_down(at);
        let line = CONTENT.arrival(&id).expect("a line");
        assert_eq!(times_said_part(&w, line), 0, "{id}: before it");
        let before = w.state.quests.clone();
        let level = w.state.current();
        let open = |p: &Pos| level.is_walkable(&w.content, *p);
        let land = |p: &Pos| open(p) && !is_within(&w, &id, *p);
        let mut steps: Vec<(Pos, Pos)> = (level.place_area(w.player_pos()).cells())
            .filter(|p| open(p) && is_within(&w, &id, *p))
            .filter_map(|p| Some((Dir::ALL.iter().map(|d| p.step(*d)).find(land)?, p)))
            .collect();
        // As by a teleport: from the same cell of the square beside it.
        let paved = steps
            .iter()
            .map(|s| s.1)
            .find(|p| CONTENT.is_paved(&id, *p));
        let paved = paved.expect("an edge of the paving");
        steps.push((Pos::new(paved.x - crate::chunk::CHUNK, paved.y), paved));
        let me = w.state.player;
        for (outside, inside) in steps {
            w.move_actor(me, outside);
            w.state.quests = before.clone();
            w.move_actor(me, inside);
            assert!(w.quests().been_to(&CONTENT, &id), "{id}: at {inside}");
        }
        let said = times_said_part(&w, line);
        w.move_actor(me, w.state.current().start.unwrap_or(paved));
        w.move_actor(me, paved);
        assert_eq!(times_said_part(&w, line), said, "{id}: again");
    }
}

/// Every door of the maps is walked through straight, from one side to another: none is reached
/// only by a diagonal between two walls.
#[test]
fn no_door_of_a_drawn_entrance_opens_onto_walls() {
    for (id, _) in drawn() {
        let map = CONTENT.drawn(&id).expect("its map");
        let is_way = |p: Pos| {
            let def = map.terrain.get(p).map(|t| CONTENT.terrain(*t));
            def.is_some_and(|def| def.walkable || def.is_door())
        };
        for (p, t) in map.terrain.iter() {
            let through = |a, b| is_way(p.step(a)) && is_way(p.step(b));
            assert!(
                !CONTENT.terrain(*t).is_door()
                    || through(Dir::N, Dir::S)
                    || through(Dir::W, Dir::E),
                "{id}: the door at {p}"
            );
        }
    }
}

/// Under the open sky a roofed ground would be a bare patch in the snow, and an arrival before the
/// place: one touches the open land only at a way in, between two walls.
#[test]
fn no_roof_of_a_drawn_entrance_lies_out_in_the_open() {
    let mut bare = Vec::new();
    for (id, at) in drawn() {
        let w = come_down(at);
        let level = w.state.current();
        let open = |p: Pos| level.is_walkable(&w.content, p);
        let roofed = |p: Pos| level.roofed_at(&w.content, p);
        // Not its doors, nor what fell in with a roof.
        let land = |p: Pos| {
            let def = w.content.terrain(level.terrain[p]);
            open(p) && !is_within(&w, &id, p) && !def.is_door() && def.id != "rubble"
        };
        // What ends the roofed cells one after another from `p` towards `d`.
        let end = |p: Pos, d: Dir| {
            let along = std::iter::successors(Some(p), |p| Some(p.step(d)));
            along.into_iter().find(|p| !(open(*p) && roofed(*p)))
        };
        let map = CONTENT.world_of("ascmearc").and_then(|w| w.place(&id));
        for p in map.expect("its place").cells.cells() {
            if !open(p) || !roofed(p) || !Dir::ALL.iter().any(|d| land(p.step(*d))) {
                continue;
            }
            let between = [
                (Dir::N, Dir::S),
                (Dir::W, Dir::E),
                (Dir::NW, Dir::SE),
                (Dir::NE, Dir::SW),
            ]
            .iter()
            .any(|&(a, b)| [a, b].iter().all(|&d| end(p, d).is_some_and(|p| !open(p))));
            if !between {
                bare.push((
                    id.clone(),
                    p,
                    w.content.terrain(level.terrain[p]).id.clone(),
                ));
            }
        }
    }
    assert_eq!(bare, [], "in the open");
}

/// From one side of a secret door to the other there is no short way but through it.
#[test]
fn no_secret_door_of_a_drawn_entrance_is_walked_round() {
    let mut doors = 0;
    for (id, at) in drawn() {
        let w = come_down(at);
        let level = w.state.current();
        let map = CONTENT.world_of("ascmearc").and_then(|w| w.place(&id));
        let cells = map.expect("its place").cells;
        for door in cells.cells().filter(|p| level.secrets.contains_key(p)) {
            doors += 1;
            let is_way = |p: Pos| {
                let def = w.content.terrain(level.terrain[p]);
                (def.walkable || def.is_door()) && !level.secrets.contains_key(&p)
            };
            let sides: Vec<Pos> = [Dir::N, Dir::E, Dir::S, Dir::W]
                .map(|d| door.step(d))
                .into_iter()
                .filter(|p| is_way(*p))
                .collect();
            let [from, to] = sides[..] else {
                panic!("{id}: {door} has not two sides")
            };
            let mut near = std::collections::BTreeSet::from([from]);
            for _ in 0..30 {
                let on: Vec<Pos> = (near.iter())
                    .flat_map(|p| Dir::ALL.map(|d| p.step(d)))
                    .filter(|p| is_way(*p))
                    .collect();
                near.extend(on);
            }
            assert!(!near.contains(&to), "{id}: the door at {door}");
        }
    }
    assert!(doors > 0);
}

/// In every run the way leads from the start to the stair and to the open land all round.
#[test]
fn every_runs_drawn_entrance_is_walked_to_and_its_stair_reached() {
    for (id, at) in drawn() {
        let c = crate::chunk::Chunk::new(at.x, at.y);
        assert!(matches!(CONTENT.placed_at("ascmearc", c), Some(Placed::Floor(on)) if on == id));
        for seed in 0..60 {
            let lay =
                crate::mapgen::plan::Lay::of_run(&CONTENT, "ascmearc", seed).expect("a world");
            let key = crate::content::local_area_id(at);
            let made = (lay.terrain(&CONTENT, ("ascmearc", seed), &key)).expect("a square");
            let square = crate::mapgen::contents(&CONTENT, made, &crate::mapgen::Visit::default());
            let start = square.player_start.expect("a start");
            let steps = square.ways(&CONTENT).walked(start);
            let down = |s: &&crate::content::StairsLink| s.dir == StairsDir::Down;
            let on = square.stairs.iter().find(down).expect("a `>`").pos;
            assert!(steps[on], "{id}, seed {seed}: the stair");
            let last = square.terrain.width() - 1;
            let rim = |p: &Pos| p.x == 0 || p.y == 0 || p.x == last || p.y == last;
            let open = |p: &Pos| CONTENT.terrain(square.terrain[*p]).walkable;
            let cut =
                (square.terrain.iter().map(|(p, _)| p)).find(|p| rim(p) && open(p) && !steps[*p]);
            assert_eq!(cut, None, "{id}, seed {seed}: cut off");
        }
    }
}
