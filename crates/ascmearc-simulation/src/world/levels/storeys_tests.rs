//! The storeys above the land (`docs/design/continuous-world.md` §10.5), on the Ascmearc's towers and
//! the duke's castle: climbing one and coming down never leaves the world, and from it the air shows
//! the land, which stands still meanwhile.

use super::depths_tests::take;
use crate::chunk::Chunk;
use crate::content::{SURFACE, StairsDir, StairsLink, Tower};
use crate::geom::{Dir, Pos};
use crate::perception::BelowView;
use crate::test_support::{CONTENT, all_of, placed_cell, quiet, run, stand_at};
use crate::world::World;
use crate::world::turn::record::Residency;

const BRANCH: &str = "wedertorr_tower";

fn tower() -> &'static Tower {
    let def = CONTENT.dungeon(BRANCH).expect("its floors");
    def.tower.as_ref().expect("a tower")
}

/// At the foot of the tower's stair, nothing hostile about.
fn at_the_foot() -> World {
    let mut w = quiet("wedertorr");
    let foot = placed_cell(&w, &tower().clearing, tower().stairs[0]);
    stand_at(&mut w, foot);
    w
}

/// Every cell of open air the player sees, with the land under it.
fn seen_below(w: &World) -> Vec<(Pos, crate::content::TerrainId)> {
    let view = w.perception();
    let level = w.state.current();
    (level.terrain.loaded().flat_map(|c| c.cells().cells()))
        .filter_map(|p| match view.below(p)? {
            BelowView::Visible(cell) => Some((p, cell.terrain)),
            BelowView::Remembered(_) => None,
        })
        .collect()
}

/// Up every stair with a hound and down again, each taken on one cell, saved and loaded at the top.
#[test]
fn a_climb_and_back_never_leaves_the_world() {
    let mut w = at_the_foot();
    let start = w.player_pos();
    run(&mut w, "ally:hound");
    let floors = i32::try_from(tower().floors).expect("a few");
    let hound = all_of(&w, "hound")[0];
    // Heeled at the stairs `dir`, and taken along.
    let climb = |w: &mut World, dir: StairsDir| {
        let (level, here) = (w.state.current(), &w.state.here().id);
        let on_way = |s: &&StairsLink| s.dir == dir && level.record_at(s.pos).id == *here;
        let at = level.stairs().find(on_way).expect("stairs").pos;
        let on = w.state.current_level.clone();
        let heel = w.free_cell_within(&on, at, 1, |p| p != at);
        w.state.actors.set_pos(hound, heel.expect("a free cell"));
        take(w, dir);
        let hound = &w.state.actors[&hound];
        assert_eq!(hound.level, w.state.current_level.as_str());
        assert_eq!(hound.pos.chebyshev(at), 1, "on {on}");
    };
    for storey in 1..floors {
        climb(&mut w, StairsDir::Up);
        assert_eq!(w.state.current_level, format!("world:{}", -2 * storey));
    }
    assert_eq!(w.state.here().id, tower().top.as_str());
    let saved = crate::save::encode(&w);
    let mut loaded = crate::save::decode(&saved, w.content.clone()).expect("loads");
    for w in [&mut w, &mut loaded] {
        for _ in 1..floors {
            climb(w, StairsDir::Down);
        }
        assert_eq!(
            (w.state.current_level.as_str(), w.player_pos()),
            (SURFACE, start)
        );
        let own = |id: &String| CONTENT.level(id).is_some() || CONTENT.branch_level(id).is_some();
        assert!(!w.state.levels.keys().any(own), "a level of its own");
    }
    assert_eq!(loaded.state_hash(), w.state_hash());
}

/// From the top by day the air shows the land under it, past the clearing's edge too, with what
/// stands there; it is held, and nothing on it moves until the player comes down.
#[test]
fn from_the_top_the_air_shows_the_land_which_stands_still() {
    let mut w = at_the_foot();
    let lies = CONTENT
        .world_of("ascmearc")
        .and_then(|d| d.place(&tower().clearing));
    let cells = lies.expect("placed").cells;
    let deer = Pos::new(cells.x + 2, cells.y + cells.h / 2);
    let deer = w
        .free_cell_within(SURFACE, deer, 5, |_| true)
        .expect("room");
    run(&mut w, &format!("summon:deer@{},{}", deer.x, deer.y));
    for _ in 1..tower().floors {
        take(&mut w, StairsDir::Up);
    }
    // At the west window of the top's first row of rooms.
    let west = Pos::new(tower().min.x + 1, tower().min.y + 7);
    let at = placed_cell(&w, &tower().top, west);
    stand_at(&mut w, at);
    run(&mut w, "wait");
    let below = w.perception().below_level();
    assert_eq!(
        below,
        Some((SURFACE, u8::try_from(tower().floors - 1).expect("few")))
    );
    let seen = seen_below(&w);
    let land = &w.state.levels[SURFACE];
    assert!(seen.iter().all(|(p, t)| land.terrain.get(*p) == Some(t)));
    assert!(seen.iter().any(|(p, _)| cells.contains(*p)), "the clearing");
    assert!(
        seen.iter().any(|(p, _)| !cells.contains(*p)),
        "the land round it"
    );
    let Some(BelowView::Visible(cell)) = w.perception().below(deer) else {
        panic!("the deer's cell is not seen");
    };
    assert_eq!(
        cell.actor.map(|a| CONTENT.creature(a.creature).id.as_str()),
        Some("deer")
    );
    let herd = |w: &World| {
        let there = w.state.actors.values().filter(|a| a.level == SURFACE);
        there
            .map(|a| (a.id, a.pos, a.energy, a.frozen_at))
            .collect::<Vec<_>>()
    };
    let before = herd(&w);
    assert!(!before.is_empty() && before.iter().all(|a| a.3.is_some()));
    run(&mut w, "wait*30");
    assert_eq!(herd(&w), before);
    assert_eq!(
        w.state.levels[SURFACE].residency(Chunk::of(at)),
        Residency::Loaded
    );
}

/// What lies under a roof below does not show from above; its walls do.
#[test]
fn from_the_top_a_roof_hides_what_is_under_it() {
    let mut w = at_the_foot();
    let lies = (CONTENT.world_of("ascmearc")).and_then(|d| d.place(&tower().clearing));
    let cells = lies.expect("placed").cells;
    let floor = Pos::new(cells.x + 2, cells.y + cells.h / 2);
    let wall = Pos::new(floor.x, floor.y + 1);
    for (p, id) in [(floor, "plank_floor"), (wall, "timber_wall")] {
        w.set_terrain(p, CONTENT.terrain_id(id).expect(id));
    }
    w.travel(&tower().top, None).expect("the top");
    let west = Pos::new(tower().min.x + 1, tower().min.y + 7);
    let at = placed_cell(&w, &tower().top, west);
    stand_at(&mut w, at);
    run(&mut w, "wait");
    let seen: Vec<Pos> = seen_below(&w).into_iter().map(|(p, _)| p).collect();
    assert_eq!((seen.contains(&floor), seen.contains(&wall)), (false, true));
}

/// However the player came to be up there, the land is under them; gone from there, it is stored.
#[test]
fn the_land_is_held_under_a_storey_come_to_from_anywhere() {
    let mut w = quiet("holtwic");
    w.travel(&tower().top, None).expect("the top");
    run(&mut w, "wait");
    let c = Chunk::of(w.player_pos());
    let kept = |w: &World| w.state.levels[SURFACE].residency(c);
    assert_eq!(kept(&w), Residency::Loaded);
    assert!(!seen_below(&w).is_empty());
    w.travel("holtwic", None).expect("away");
    assert_eq!(kept(&w), Residency::Stored);
}

/// A scenario may start on the walk at the level a square holds.
#[test]
fn a_scenario_starts_in_the_square_of_the_level_it_names() {
    let w = quiet("wedertorr");
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.state.here().id, tower().clearing.as_str());
    let start = CONTENT
        .level(&tower().clearing)
        .and_then(|l| l.player_start);
    let start = placed_cell(&w, &tower().clearing, start.expect("a start"));
    assert_eq!(w.player_pos(), start);
}

const CASTLE: &str = "heretogaburg";

/// The castle's own cells of the level the player is on: all but the open air.
fn castles_cells(w: &World) -> Vec<Pos> {
    let level = w.state.current();
    let own = |p: &Pos| Some(level.terrain[*p]) != CONTENT.air();
    level
        .place_area(w.player_pos())
        .cells()
        .filter(own)
        .collect()
}

/// Up every stair of the castle to its roof and down again, each taken on one cell; saved and
/// loaded on every floor, the run goes on the same.
#[test]
fn a_climb_to_the_dukes_roof_and_back_never_leaves_the_world() {
    let mut w = quiet("ascmearc");
    w.travel("heretogaburg:1", None).expect("the gate");
    let floors = i32::try_from(CONTENT.dungeon(CASTLE).expect("a castle").depth).expect("few");
    let ways = (1..floors).map(|_| StairsDir::Up);
    let mut floor = 1;
    for dir in ways.clone().chain(ways.map(|_| StairsDir::Down)) {
        let saved = crate::save::encode(&w);
        let mut loaded = crate::save::decode(&saved, w.content.clone()).expect("loads");
        take(&mut w, dir);
        take(&mut loaded, dir);
        assert_eq!(loaded.state_hash(), w.state_hash());
        floor += if dir == StairsDir::Up { 1 } else { -1 };
        assert_eq!(w.state.here().id, format!("{CASTLE}:{floor}"));
        assert_eq!(w.state.current_level, format!("world:{}", -2 * (floor - 1)));
    }
    assert!(
        !w.state
            .levels
            .keys()
            .any(|id| CONTENT.branch_level(id).is_some())
    );
}

/// A storey of the castle is under the next one's floor, fallen stone and all, but the roof.
#[test]
fn every_storey_of_the_castle_but_the_roof_is_under_a_roof() {
    let mut w = quiet("ascmearc");
    let depth = CONTENT.dungeon(CASTLE).expect("a castle").depth;
    for floor in 2..=depth {
        w.travel(&format!("{CASTLE}:{floor}"), None)
            .expect("a floor");
        let (level, cells) = (w.state.current(), castles_cells(&w));
        let open = (cells.iter())
            .filter(|p| !level.roofed_at(&w.content, **p))
            .count();
        assert_eq!(open > 0, floor == depth, "{open} of floor {floor}");
    }
}

/// What comes to a storey may come to any cell of it that is walked, the roof's under the open
/// sky too, never to the air.
#[test]
fn what_comes_to_a_storey_comes_within_its_walls() {
    let mut w = quiet("ascmearc");
    for floor in ["heretogaburg:4", "heretogaburg:8"] {
        w.travel(floor, None).expect("a floor");
        let level = w.state.current();
        let walked = castles_cells(&w)
            .into_iter()
            .filter(|p| level.is_walkable(&w.content, *p));
        let spawner = w.state.here().spawner.as_ref().expect("a danger");
        assert_eq!(
            usize::try_from(spawner.walkable),
            Ok(walked.count()),
            "{floor}"
        );
    }
}

/// Over the parapet of the duke's roof the land lies far below, the castle's own gate floor hidden
/// under its roof.
#[test]
fn from_the_dukes_roof_the_land_lies_below() {
    let mut w = quiet("ascmearc");
    w.travel("heretogaburg:8", None).expect("the roof");
    let parapet = CONTENT.terrain_id("parapet").expect("a parapet");
    let level = w.state.current();
    let by_it = (castles_cells(&w).into_iter()).find(|p| {
        level.is_walkable(&w.content, *p) && level.terrain.get(p.step(Dir::S)) == Some(&parapet)
    });
    stand_at(&mut w, by_it.expect("the south battlement"));
    run(&mut w, "levelup:auto skip:4h wait");
    assert_eq!(w.perception().below_level(), Some((SURFACE, 7)));
    let seen = seen_below(&w);
    let land = &w.state.levels[SURFACE];
    assert!(seen.len() > 20, "{}", seen.len());
    assert!(seen.iter().all(|(p, t)| land.terrain.get(*p) == Some(t)));
}
