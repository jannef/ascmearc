//! Lytelscræf's entrance, its level 0 on the land: a cave in the rock, walked into from the place
//! `>` comes down on, with the dungeon's danger and folk, and the stair to the first level in it.

use crate::content::{SURFACE, StairsDir};
use crate::test_support::{
    CONTENT, alone, quiet, run as act, stand_and_look, stand_at, times_said_part,
};
use crate::world::*;

const FLOOR: &str = "lytelscraef:0";
const FIRST: &str = "lytelscraef:1";

/// The map's cell that leads into the dungeon.
fn cell() -> Pos {
    let map = CONTENT.overworld_of("ascmearc").expect("a map");
    let leads = |s: &&crate::content::StairsLink| {
        (s.to.as_deref()).is_some_and(|to| to.starts_with("lytelscraef:"))
    };
    map.stairs.iter().find(leads).expect("a way in").pos
}

/// The run `w` come down onto the entrance's square.
fn come_down(w: &mut World) {
    stand_at(w, cell());
    act(w, "descend levelup:auto");
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.state.here().id, FLOOR);
}

fn under_rock(w: &World, p: Pos) -> bool {
    w.state.current().roofed_at(&w.content, p)
}

/// The stair in the cave.
fn stair(w: &World) -> Pos {
    let down = |s: &&crate::content::StairsLink| s.dir == StairsDir::Down;
    let link = w.state.here().stairs.iter().find(down).expect("a `>`");
    assert_eq!(link.to.as_deref(), Some(FIRST));
    link.pos
}

#[test]
fn down_on_the_entrance_lands_before_the_mouth_whatever_the_side_and_the_cell_left() {
    let mut w = quiet("ascmearc");
    let mut landed = Vec::new();
    for came in [Dir::N, Dir::E, Dir::S, Dir::W] {
        w.let_walk_go();
        w.state.last_step = Some(came);
        come_down(&mut w);
        landed.push(w.player_pos());
        // Somewhere else in the square, up, and straight back down.
        let level = w.state.current();
        let square = level.place_area(w.player_pos());
        let open = |p: &Pos| level.is_walkable(&w.content, *p) && !under_rock(&w, *p);
        let edge = square.cells().find(open).expect("open land");
        alone(&mut w);
        stand_at(&mut w, edge);
        act(&mut w, "ascend descend");
        landed.push(w.player_pos());
        alone(&mut w);
        act(&mut w, "ascend");
    }
    let mouth = landed[0];
    assert!(landed.iter().all(|p| *p == mouth), "{landed:?}");
    come_down(&mut w);
    assert!(!under_rock(&w, mouth), "before it, not in it");
    let level = w.state.current();
    let inside = |d: &Dir| {
        let p = mouth.step(*d);
        under_rock(&w, p) && level.is_walkable(&w.content, p)
    };
    assert!(Dir::ALL.iter().any(inside), "a step leads in");
}

#[test]
fn the_stair_in_the_cave_leads_to_the_first_level_and_back() {
    let mut w = quiet("ascmearc");
    come_down(&mut w);
    alone(&mut w);
    let on = stair(&w);
    assert!(under_rock(&w, on));
    stand_and_look(&mut w, on);
    act(&mut w, "descend");
    assert_eq!(w.state.here().id, FIRST);
    alone(&mut w);
    act(&mut w, "ascend");
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.player_pos(), on);
}

#[test]
fn the_entrance_is_as_dangerous_as_the_first_level_and_its_folk_are_in_the_cave() {
    let mut w = quiet("ascmearc");
    come_down(&mut w);
    assert_eq!(w.danger(FLOOR), w.danger(FIRST));
    let folk = &(CONTENT.spawning(FIRST)).expect("a danger").2.population;
    let level = w.state.current();
    let square = level.place_area(w.player_pos());
    let of_it: Vec<Pos> = (w.state.actors.values())
        .filter(|a| a.level == SURFACE && square.contains(a.pos))
        .filter(|a| folk.contains(&a.creature))
        .map(|a| a.pos)
        .collect();
    assert!(!of_it.is_empty(), "nobody there");
    for p in of_it {
        assert!(under_rock(&w, p), "at {p}");
    }
}

/// Whoever comes down may turn back at once: the cave's folk, all in their places, are too far in,
/// and only an enemy in sight refuses it, in few runs.
#[test]
fn a_run_may_be_left_from_the_landing_again() {
    let mut refused = Vec::new();
    for seed in 0..40 {
        let mut w = World::new(CONTENT.clone(), "ascmearc", Some(seed)).expect("a run");
        come_down(&mut w);
        act(&mut w, "ascend");
        if w.state.current_level != "ascmearc" {
            let me = w.state.player;
            let seen = (w.state.actors.values())
                .filter(|a| w.stance(me, a.id) == crate::content::Stance::Hostile)
                .any(|a| w.perception.sees_actors_at(a.pos));
            assert!(seen, "seed {seed}: by one unseen");
            refused.push(seed);
        }
    }
    assert!(refused.len() <= 4, "{refused:?}");
}

/// Walked to over the land, the dungeon is come to at its mouth, not at the square's rim.
#[test]
fn the_first_step_into_the_cave_is_the_arrival_not_the_square() {
    let mut w = quiet("ascmearc");
    come_down(&mut w);
    let mouth = w.player_pos();
    let inside = (Dir::ALL.iter().map(|d| mouth.step(*d)))
        .find(|p| under_rock(&w, *p) && w.state.current().is_walkable(&w.content, *p))
        .expect("a way in");
    let rim = w.state.current().place_area(mouth);
    // As one who has not come down here, but on the square beside it.
    let mut w = quiet("ascmearc");
    stand_at(&mut w, cell().step(Dir::S));
    act(&mut w, "descend");
    let beside = Pos::new(mouth.x, rim.max.y + 1);
    let line = CONTENT.arrival(FLOOR).expect("a line");
    let me = w.state.player;
    for (to, times) in [
        (beside.step(Dir::N), 0),
        (mouth, 0),
        (inside, 1),
        (mouth, 1),
        (inside, 1),
    ] {
        w.move_actor(me, to);
        assert_eq!(times_said_part(&w, line), times, "at {to}");
    }
}

/// Outside the rock the square is land, to be foraged and to cut arrows on.
#[test]
fn the_land_before_the_mouth_is_land_and_the_cave_is_not() {
    use crate::world::skills::forage::landscape_at;
    let mut w = quiet("ascmearc");
    come_down(&mut w);
    let run = (w.state.campaign.as_str(), w.state.seed);
    let at = |p| landscape_at(&w.content, run, w.state.current(), p);
    assert!(at(w.player_pos()).is_some());
    assert_eq!(at(stair(&w)), None);
}

/// Under the rock is the dungeon's own air, whatever the weather: in a frost its water stays open
/// while the land's freezes, as the square is made and as the days go by.
#[test]
fn the_cave_keeps_its_own_air_and_its_water_open_in_a_frost() {
    let floor = CONTENT
        .branch_level(FLOOR)
        .and_then(|(def, depth)| def.plan(depth));
    let own = floor.and_then(|plan| plan.temperature).expect("its own");
    let mut open = 0;
    for seed in 0..6 {
        let mut w = World::new(CONTENT.clone(), "ascmearc", Some(seed)).expect("a run");
        come_down(&mut w);
        for days in [0, 3] {
            if days > 0 {
                act(&mut w, "skip:72h");
            }
            assert_eq!(w.temperature_at(stair(&w)), own, "seed {seed}");
            assert!(w.temperature() < crate::temperature::Temperature::ZERO);
            let level = w.state.current();
            let square = level.place_area(stair(&w));
            let iced = |p: &Pos| level.ice.contains_key(p);
            let (cave, land): (Vec<_>, Vec<_>) = (square.cells())
                .filter(|p| level.is_open_water(&w.content, *p) || iced(p))
                .partition(|p| under_rock(&w, *p));
            open += cave.len();
            assert_eq!(
                cave.iter().find(|p| iced(p)),
                None,
                "seed {seed}, day {days}"
            );
            assert!(
                land.iter().all(iced) || days == 0,
                "seed {seed}, day {days}"
            );
        }
    }
    assert!(open > 0, "no cave had water");
}

/// In every run the way leads from each side the land leaves open to the mouth, and on to the
/// stair.
#[test]
fn every_runs_mouth_is_walked_to_and_its_stair_reached() {
    let map = CONTENT.overworld_of("ascmearc").expect("a map");
    for seed in 0..60 {
        let lay = crate::mapgen::plan::Lay::of_run(&CONTENT, "ascmearc", seed).expect("a world");
        let key = crate::content::local_area_id(cell());
        let made = (lay.terrain(&CONTENT, ("ascmearc", seed), &key)).expect("a square");
        let start = made.start().expect("a landing");
        let square = crate::mapgen::contents(&CONTENT, made, &crate::mapgen::Visit::default());
        assert_eq!(square.player_start, Some(start), "seed {seed}");
        let steps = square.ways(&CONTENT).walked(start);
        let down = |s: &&crate::content::StairsLink| s.dir == StairsDir::Down;
        let on = square.stairs.iter().find(down).expect("a `>`").pos;
        assert!(steps[on], "seed {seed}: the stair");
        let last = square.terrain.width() - 1;
        for side in [Dir::N, Dir::W, Dir::E, Dir::S] {
            let on = |p: Pos| match side {
                Dir::N => p.y == 0,
                Dir::W => p.x == 0,
                Dir::E => p.x == last,
                _ => p.y == last,
            };
            let beside = CONTENT.fill_at(map, cell().step(side));
            let open = |p: Pos| CONTENT.terrain(square.terrain[p]).walkable;
            let rim: Vec<Pos> = (square.terrain.iter())
                .map(|(p, _)| p)
                .filter(|&p| on(p) && open(p))
                .collect();
            let shut = beside == Some(crate::content::Fill::Rock);
            assert!(shut || !rim.is_empty(), "seed {seed}: {side:?} is shut");
            let cut = rim.iter().find(|p| !steps[**p]);
            assert_eq!(cut, None, "seed {seed}: {side:?} is cut off");
        }
    }
}
