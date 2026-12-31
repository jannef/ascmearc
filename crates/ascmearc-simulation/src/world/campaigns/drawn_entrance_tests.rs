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
        let seen = (level.place_area(me).cells())
            .filter(|p| is_within(&w, &id, *p) && w.perception.is_visible(*p))
            .count();
        assert!(seen > 20, "{id}: {seen} cells of it seen");
    }
}

/// Nobody has told of it: `>` comes down as on any square, and being there finds it.
#[test]
fn an_entrance_not_found_yet_is_a_plain_square_and_is_found_by_coming_there() {
    let map = CONTENT.overworld_of("ascmearc").expect("a map");
    for (id, at) in drawn() {
        let Some(hidden) = map.hidden.get(&at) else {
            continue;
        };
        let lies = CONTENT.world_of("ascmearc").and_then(|w| w.place(&id));
        let start = CONTENT.drawn(&id).and_then(|map| map.player_start);
        let start = lies.zip(start).map(|(l, p)| l.cell(p));
        let mut w = quiet("ascmearc");
        stand_at(&mut w, at);
        act(&mut w, "descend");
        assert!(w.state.revealed.contains(&hidden.id), "{id}");
        assert_ne!(Some(w.player_pos()), start, "{id}");
        alone(&mut w);
        act(&mut w, "ascend");
        w.let_walk_go();
        act(&mut w, "descend");
        assert_eq!(Some(w.player_pos()), start, "{id}");
    }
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
        let loot: Vec<Pos> = (level.objects.keys().copied())
            .filter(|p| square.contains(*p))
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

/// Walked to over the land, the dungeon is come to on its paving, not at the square's rim.
#[test]
fn the_first_step_onto_the_paving_is_the_arrival() {
    for (id, at) in drawn() {
        let mut w = quiet("ascmearc");
        stand_at(&mut w, at.step(Dir::S));
        act(&mut w, "descend");
        let land = |p: Pos| w.state.current().is_walkable(&w.content, p);
        let c = crate::chunk::Chunk::new(at.x, at.y);
        let (outside, inside) = (c.cells().cells())
            .filter(|p| CONTENT.is_paved(&id, *p))
            .find_map(|p| {
                let out = |q: &Pos| land(*q) && !is_within(&w, &id, *q);
                Some((Dir::ALL.iter().map(|d| p.step(*d)).find(out)?, p))
            })
            .expect("an edge of the paving");
        let line = CONTENT.arrival(&id).expect("a line");
        let me = w.state.player;
        for (to, times) in [(outside, 0), (inside, 1), (outside, 1), (inside, 1)] {
            w.move_actor(me, to);
            assert_eq!(times_said_part(&w, line), times, "{id}: at {to}");
        }
    }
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
