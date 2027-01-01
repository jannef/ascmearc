//! The dungeons' entrances, each a level 0 on the land: a cave in the rock, walked into from the
//! place `>` comes down on, with the dungeon's danger and folk, and the stair to the first level in
//! it.

use crate::content::{DungeonDef, SURFACE, SpecialRoom, StairsDir};
use crate::test_support::{
    CONTENT, alone, quiet, run as act, stand_and_look, stand_at, times_said_part,
};
use crate::world::*;

/// The dungeons with an entrance, each with the map's cell that leads into it.
fn entrances() -> Vec<(&'static DungeonDef, Pos)> {
    let map = CONTENT.overworld_of("ascmearc").expect("a map");
    let way_in = |def: &DungeonDef| CONTENT.location_of(map, &def.first_id()).expect("a way in");
    let all: Vec<_> = (CONTENT.dungeons())
        .filter(|def| def.entrance)
        .map(|def| (def, way_in(def)))
        .collect();
    assert!(!all.is_empty());
    all
}

/// Those that are a cave in the rock (the ones drawn by hand: `drawn_entrance_tests.rs`).
fn caves() -> Vec<(&'static DungeonDef, Pos)> {
    let mut all = entrances();
    all.retain(|(def, _)| CONTENT.is_mouth(&def.first_id()));
    all
}

/// The hidden location that leads into `def`, if it is one.
fn hidden(def: &DungeonDef) -> Option<&'static str> {
    (CONTENT.hidden_locations("ascmearc"))
        .find(|(_, _, h)| h.to.as_deref() == Some(def.first_id().as_str()))
        .map(|(_, _, h)| h.id.as_str())
}

/// The run `w` come down onto the entrance of `def`, a hidden one told of.
fn come_down(w: &mut World, (def, cell): (&DungeonDef, Pos)) {
    if let Some(id) = hidden(def).filter(|id| !w.state.revealed.contains(*id)) {
        act(w, &format!("reveal:{id}"));
    }
    stand_at(w, cell);
    act(w, "descend levelup:auto");
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.state.here().id, def.first_id());
}

fn under_rock(w: &World, p: Pos) -> bool {
    w.state.current().roofed_at(&w.content, p)
}

/// The stair in the cave of `def`, to its first level.
fn stair(w: &World, def: &DungeonDef) -> Pos {
    let down = |s: &&crate::content::StairsLink| s.dir == StairsDir::Down;
    let link = w.state.here().stairs.iter().find(down).expect("a `>`");
    assert_eq!(link.to.as_deref(), Some(def.level_id(1).as_str()));
    link.pos
}

/// The cell under the rock beside the landing `mouth`.
fn inside(w: &World, mouth: Pos) -> Pos {
    let level = w.state.current();
    let leads = |p: &Pos| under_rock(w, *p) && level.is_walkable(&w.content, *p);
    (Dir::ALL.iter().map(|d| mouth.step(*d)))
        .find(leads)
        .expect("a step leads in")
}

#[test]
fn down_on_an_entrance_lands_before_the_mouth_whatever_the_side_and_the_cell_left() {
    for at in caves() {
        let mut w = quiet("ascmearc");
        let mut landed = Vec::new();
        for came in [Dir::N, Dir::E, Dir::S, Dir::W] {
            w.let_walk_go();
            w.state.last_step = Some(came);
            come_down(&mut w, at);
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
        come_down(&mut w, at);
        assert!(!under_rock(&w, mouth), "before it, not in it");
        inside(&w, mouth);
    }
}

#[test]
fn the_stair_in_the_cave_leads_to_the_first_level_and_back() {
    for at in caves() {
        let mut w = quiet("ascmearc");
        come_down(&mut w, at);
        alone(&mut w);
        let on = stair(&w, at.0);
        assert!(under_rock(&w, on));
        stand_and_look(&mut w, on);
        act(&mut w, "descend");
        assert_eq!(w.state.here().id, at.0.level_id(1));
        alone(&mut w);
        act(&mut w, "levelup:auto ascend");
        assert_eq!(w.state.current_level, SURFACE);
        assert_eq!(w.player_pos(), on);
    }
}

#[test]
fn an_entrance_is_as_dangerous_as_the_first_level_and_its_folk_are_in_the_cave() {
    for at in caves() {
        let mut w = quiet("ascmearc");
        come_down(&mut w, at);
        let (floor, first) = (at.0.first_id(), at.0.level_id(1));
        assert_eq!(w.danger(&floor), w.danger(&first));
        let spawning = CONTENT.spawning(&floor).expect("a danger").2;
        let folk = &spawning.population;
        let level = w.state.current();
        let square = level.place_area(w.player_pos());
        let of_it: Vec<Pos> = (w.state.actors.values())
            .filter(|a| a.level == SURFACE && square.contains(a.pos))
            .filter(|a| folk.contains(&a.creature))
            .map(|a| a.pos)
            .collect();
        // Where all that comes is a stray, whoever is under the rock will do.
        assert!(
            spawning.odds.stray == 100 || !of_it.is_empty(),
            "{floor}: no folk"
        );
        let within = |a: &&Actor| a.level == SURFACE && a.id != w.state.player;
        let mut within = (w.state.actors.values()).filter(within).map(|a| a.pos);
        assert!(within.any(|p| under_rock(&w, p)), "nobody at {floor}");
        for p in of_it {
            assert!(under_rock(&w, p), "{floor}: at {p}");
        }
    }
}

/// Whoever comes down may turn back at once: the cave's folk, all in their places, are too far in,
/// and only an enemy in sight refuses it.
#[test]
fn a_run_may_be_left_from_the_landing_again() {
    for at in entrances() {
        for seed in 0..40 {
            let mut w = World::new(CONTENT.clone(), "ascmearc", Some(seed)).expect("a run");
            come_down(&mut w, at);
            act(&mut w, "ascend");
            if w.state.current_level != "ascmearc" {
                let me = w.state.player;
                let seen = (w.state.actors.values())
                    .filter(|a| w.stance(me, a.id) == crate::content::Stance::Hostile)
                    .any(|a| w.perception.sees_actors_at(a.pos));
                let me = w.player_pos();
                let near = |a: &&Actor| a.level == SURFACE && a.pos.chebyshev(me) <= 10;
                let near = w.state.actors.values().filter(near);
                let who: Vec<_> = near.map(|a| &w.content.creature(a.creature).id).collect();
                assert!(seen, "{} seed {seed}: by one unseen of {who:?}", at.0.id);
            }
        }
    }
}

/// By `>` or walked to over the land, a dungeon is come to at the first step in under its rock:
/// what it says of itself is said then, once, and the experience for it is paid.
#[test]
fn the_first_step_into_the_cave_is_the_arrival_not_the_square() {
    for (def, cell) in caves() {
        let mut w = quiet("ascmearc");
        come_down(&mut w, (def, cell));
        let mouth = w.player_pos();
        let (within, deep) = (inside(&w, mouth), stair(&w, def));
        let own = CONTENT.arrival(&def.first_id()).expect("a line");
        let been = |w: &World| {
            let times = times_said_part(w, own);
            assert_eq!(w.quests().been_to(&CONTENT, &def.first_id()), times > 0);
            times
        };
        assert_eq!(been(&w), 0, "{}: before its mouth", def.id);
        let me = w.state.player;
        w.move_actor(me, within);
        assert_eq!(been(&w), 1, "{}: a step in", def.id);
        w.move_actor(me, mouth);
        act(&mut w, "levelup:auto ascend descend");
        assert_eq!((w.player_pos(), been(&w)), (mouth, 1), "{}: again", def.id);
        let rim = w.state.current().place_area(mouth);
        // As one who has not come down here, but on a square of land beside it.
        let map = CONTENT.overworld_of("ascmearc").expect("a map");
        let side = [Dir::S, Dir::E, Dir::N, Dir::W]
            .into_iter()
            .find(|d| CONTENT.local_area_at(map, cell.step(*d)).is_some())
            .expect("land beside it");
        let mut w = quiet("ascmearc");
        stand_at(&mut w, cell.step(side));
        act(&mut w, "descend");
        let (dx, dy) = side.delta();
        let over = |at: i32, step: i32, min: i32, max: i32| match step {
            0 => at,
            1 => max + 1,
            _ => min - 1,
        };
        let beside = Pos::new(
            over(mouth.x, dx, rim.min.x, rim.max.x),
            over(mouth.y, dy, rim.min.y, rim.max.y),
        );
        // A room in it is told of from afar.
        let effect = CONTENT.room_effects().id("treasury").expect("the effect");
        let told = CONTENT.room_effect(effect).arrive.as_deref();
        (w.state.current_mut()).add_room(SpecialRoom::rect(effect, deep, deep));
        let me = w.state.player;
        for (to, times) in [
            (beside.step(side.opposite()), 0),
            (mouth, 0),
            (within, 1),
            (mouth, 1),
            (within, 1),
        ] {
            w.move_actor(me, to);
            for line in [own, told.expect("a line")] {
                assert_eq!(
                    times_said_part(&w, line),
                    times,
                    "{}: {line} at {to}",
                    def.id
                );
            }
        }
    }
}

/// Outside the rock the square is land, to be foraged and to cut arrows on.
#[test]
fn the_land_before_the_mouth_is_land_and_the_cave_is_not() {
    use crate::world::skills::forage::landscape_at;
    for at in entrances() {
        let mut w = quiet("ascmearc");
        come_down(&mut w, at);
        let run = (w.state.campaign.as_str(), w.state.seed);
        let land = |p| landscape_at(&w.content, run, w.state.current(), p);
        assert!(land(w.player_pos()).is_some());
        assert_eq!(land(stair(&w, at.0)), None);
    }
}

/// Under the rock is the dungeon's own air, whatever the weather: in a frost its water stays open
/// while the land's freezes, as the square is made and as the days go by.
#[test]
fn the_cave_keeps_its_own_air_and_its_water_open_in_a_frost() {
    let mut open = 0;
    for (def, cell) in caves() {
        let own = (def.plan(0).and_then(|plan| plan.temperature)).expect("its own");
        for seed in 0..6 {
            let at = format!("{} seed {seed}", def.id);
            let mut w = World::new(CONTENT.clone(), "ascmearc", Some(seed)).expect("a run");
            come_down(&mut w, (def, cell));
            for days in [0, 3] {
                if days > 0 {
                    act(&mut w, "skip:72h");
                }
                let deep = stair(&w, def);
                assert_eq!(w.temperature_at(deep), own, "{at}");
                assert!(w.temperature() < crate::temperature::Temperature::ZERO);
                let level = w.state.current();
                let iced = |p: &Pos| level.ice.contains_key(p);
                let (cave, land): (Vec<_>, Vec<_>) = (level.place_area(deep).cells())
                    .filter(|p| level.is_open_water(&w.content, *p) || iced(p))
                    .partition(|p| under_rock(&w, *p));
                open += cave.len();
                assert_eq!(cave.iter().find(|p| iced(p)), None, "{at}, day {days}");
                assert!(land.iter().all(iced) || days == 0, "{at}, day {days}");
            }
        }
    }
    assert!(open > 0, "no cave had water");
}

/// In every run the way leads from each side the land leaves open to the mouth, and on to the
/// stair.
#[test]
fn every_runs_mouth_is_walked_to_and_its_stair_reached() {
    let map = CONTENT.overworld_of("ascmearc").expect("a map");
    for (def, cell) in caves() {
        for seed in 0..60 {
            let at = format!("{} seed {seed}", def.id);
            let lay =
                crate::mapgen::plan::Lay::of_run(&CONTENT, "ascmearc", seed).expect("a world");
            let key = crate::content::local_area_id(cell);
            let made = (lay.terrain(&CONTENT, ("ascmearc", seed), &key)).expect("a square");
            let start = made.start().expect("a landing");
            let square = crate::mapgen::contents(&CONTENT, made, &crate::mapgen::Visit::default());
            assert_eq!(square.player_start, Some(start), "{at}");
            let steps = square.ways(&CONTENT).walked(start);
            let down = |s: &&crate::content::StairsLink| s.dir == StairsDir::Down;
            let on = square.stairs.iter().find(down).expect("a `>`").pos;
            assert!(steps[on], "{at}: the stair");
            // The first steps in are free of traps, as those off a stair are.
            let sprung = square.traps.keys().find(|t| t.chebyshev(start) <= 1);
            assert_eq!(sprung, None, "{at}: a trap by the landing");
            // The mouth is cut into no special room.
            let near = |p: &Pos| square.rooms.iter().any(|r| r.contains(*p));
            let beside = Dir::ALL.iter().map(|d| start.step(*d));
            assert!(!beside.into_iter().any(|p| near(&p)), "{at}");
            let last = square.terrain.width() - 1;
            for side in [Dir::N, Dir::W, Dir::E, Dir::S] {
                let on = |p: Pos| match side {
                    Dir::N => p.y == 0,
                    Dir::W => p.x == 0,
                    Dir::E => p.x == last,
                    _ => p.y == last,
                };
                let beside = CONTENT.fill_at(map, cell.step(side));
                let open = |p: Pos| CONTENT.terrain(square.terrain[p]).walkable;
                let rim: Vec<Pos> = (square.terrain.iter())
                    .map(|(p, _)| p)
                    .filter(|&p| on(p) && open(p))
                    .collect();
                let shut = beside == Some(crate::content::Fill::Rock);
                assert!(shut || !rim.is_empty(), "{at}: {side:?} is shut");
                let cut = rim.iter().find(|p| !steps[**p]);
                assert_eq!(cut, None, "{at}: {side:?} is cut off");
            }
        }
    }
}

/// A hidden entrance stands on the land before anybody tells of it: `>` comes down there as on any
/// square, with nothing said of it and none of it paid, and the sight of its mouth finds it.
#[test]
fn a_hidden_entrance_is_found_by_the_sight_of_its_mouth() {
    let map = CONTENT.overworld_of("ascmearc").expect("a map");
    let all = caves().into_iter();
    let all: Vec<_> = (all.filter_map(|(def, at)| Some((def, at, hidden(def)?)))).collect();
    assert!(!all.is_empty());
    for (def, cell, id) in all {
        let mut w = quiet("ascmearc");
        stand_at(&mut w, cell);
        act(&mut w, "descend");
        let first = def.first_id();
        assert_eq!(w.state.here().id, first);
        let land = CONTENT.said_level_name("ascmearc", &crate::content::local_area_id(cell));
        let named = |w: &World| crate::lang::Arg::from(w.state.here().name);
        let marks = format!("You mark {} on your map.", def.name);
        let arrival = def.arrival.as_deref().expect("a line");
        let level = w.state.current();
        let mouth = (level.caves.iter().map(|c| c.landing))
            .find(|p| level.record_at(*p).id == first)
            .expect("its mouth");
        assert_ne!(w.player_pos(), mouth, "{id}: as on any square");
        assert!(!under_rock(&w, w.player_pos()));
        // Out of its sight, on the far rim.
        alone(&mut w);
        let square = w.state.current().place_area(mouth);
        let level = w.state.current();
        let open = |p: &Pos| level.is_walkable(&w.content, *p) && !under_rock(&w, *p);
        let far = (square.cells().filter(open)).max_by_key(|p| (p.chebyshev(mouth), p.x, p.y));
        stand_and_look(&mut w, far.expect("open land"));
        assert!(!w.state.revealed.contains(id), "{id}: out of sight");
        assert_eq!(Some(named(&w)), land, "{id}: the land's name until found");
        assert_eq!(times_said_part(&w, arrival), 0);
        assert_eq!(times_said_part(&w, &marks), 0);
        assert!(!w.state.quests.been_to(&w.content, &first));
        let bare = CONTENT.terrain(map.terrain[cell]).walkable;
        assert!(bare, "{id}: walked over on the map");
        stand_and_look(&mut w, mouth);
        assert!(w.state.revealed.contains(id), "{id}: seen");
        assert_eq!(times_said_part(&w, &marks), 1);
        assert_ne!(Some(named(&w)), land);
        assert_eq!(times_said_part(&w, arrival), 0, "{id}: not in it yet");
        act(&mut w, "ascend descend");
        assert_eq!(w.player_pos(), mouth, "{id}: and `>` comes down before it");
    }
}
