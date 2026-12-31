//! The walk live (`docs/design/continuous-world.md` §9.1, §9.2, §9.5, §9.6, §13 O17b): a run of
//! the campaign comes down from its map onto `world:0`, where a step off a square is a step into
//! the next with no edge to leave by; the squares crossed are marked on the map; a scenario may
//! start on the walk at a place; the endings at the map's Beorggeat are met at the pass's north
//! end; a map encounter opens on the walk; and a hand-made level's square is the level itself,
//! come down onto from the map and climbed back up to from below.

use crate::chunk::{CHUNK, Chunk};
use crate::content::{Content, SURFACE};
use crate::geom::{Dir, Pos};
use crate::test_support::walk::{anchor, cell, middle, turns};
use crate::test_support::{alone, run, scene, stand_at, world};
use crate::world::World;
use std::collections::BTreeSet;
use std::sync::Arc;

/// The map's named place the Ascmearc's run starts on and its endings are at.
const BEORGGEAT: &str = "Beorggeat";

/// The campaign's map's id and the cell of its place named `name`.
pub(super) fn map_place(w: &World, name: &str) -> (String, Pos) {
    let map = (w.content.overworld_of(&w.state.campaign)).expect("a map");
    let at = (map.places.iter())
        .find(|(_, p)| p.name == name)
        .map(|(at, _)| *at)
        .expect("the place");
    (map.id.clone(), at)
}

/// Whether `p` of the run's level is walkable.
fn walkable(w: &World, p: Pos) -> bool {
    (w.state.current().terrain.get(p)).is_some_and(|t| w.content.terrain(*t).walkable)
}

/// The Ascmearc's run come down from the map onto the walk in the square of the map's road one
/// step south of Beorggeat.
fn on_the_road() -> World {
    let mut w = world("ascmearc");
    assert_eq!(turns(&mut w, "move:S descend"), [true, true]);
    w
}

#[test]
fn a_step_south_off_a_square_lands_in_the_next_with_no_level_change() {
    let mut w = on_the_road();
    assert_eq!(w.state.current_level, SURFACE);
    let here = Chunk::of(w.player_pos());
    // A walkable cell on the square's south rim with a walkable cell across the line.
    let y = here.origin().y + CHUNK - 1;
    let from = (here.origin().x..here.origin().x + CHUNK)
        .map(|x| Pos::new(x, y))
        .find(|&p| walkable(&w, p) && walkable(&w, p.step(Dir::S)))
        .expect("a way south");
    stand_at(&mut w, from);
    let out = w.apply(&"move:S".parse().expect("action"));
    assert!(out.took_turn);
    assert!(
        !(out.events.iter()).any(|e| matches!(e, crate::action::Event::LevelChanged { .. })),
        "no level change"
    );
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.player_pos(), from.step(Dir::S));
    assert_eq!(Chunk::of(w.player_pos()), Chunk::new(here.x, here.y + 1));
}

#[test]
fn depart_at_the_pass_s_far_end_offers_beorggeats_endings() {
    let mut w = world("ascmearc");
    let (map, p) = map_place(&w, BEORGGEAT);
    assert_eq!(w.state.current_level, map);
    let on_the_map: Vec<String> = (w.ending_here().iter()).map(|e| e.id.clone()).collect();
    assert!(!on_the_map.is_empty(), "the map's Beorggeat ends the run");
    assert_eq!(turns(&mut w, "descend"), [true]);
    assert_eq!(w.state.current_level, SURFACE);
    let pass = Chunk::new(p.x, p.y);
    // The pass's north end: its way's cells beside the square's north rim, where it goes on out
    // of the land as the way out (the rim's cells across, never walked).
    let o = pass.origin();
    let out = w.content.terrain_id("way_out").expect("the way out");
    let mouth: Vec<Pos> = (o.x..o.x + CHUNK)
        .map(|x| Pos::new(x, o.y + 1))
        .filter(|&q| w.state.current().terrain.get(q.step(Dir::N)) == Some(&out))
        .collect();
    assert!(!mouth.is_empty(), "the pass goes out on its north rim");
    assert!(mouth.iter().all(|&q| walkable(&w, q)));
    for q in mouth {
        stand_at(&mut w, q);
        let met: Vec<String> = (w.ending_here().iter()).map(|e| e.id.clone()).collect();
        assert_eq!(met, on_the_map, "at {q:?}");
        w.perceive(&mut Vec::new());
        let offered = w.perception().departure().map(|e| e.id.clone());
        assert_eq!(offered.as_ref(), on_the_map.first());
    }
    // Inside the pass, off its north end, nothing is met.
    stand_at(&mut w, Pos::new(o.x + CHUNK / 2, o.y + CHUNK / 2));
    assert!(w.ending_here().is_empty());
}

/// Rīn leaves the land by the gorge, and a swimmer can follow it to the map's northern edge. The
/// land ends there as it does anywhere but at Beorggeat: no step goes on, no ending is met, the
/// map above gives back the cell they left it from, and the water leads back to the valley.
#[test]
fn rin_carries_a_swimmer_to_the_map_s_edge_and_no_further() {
    let mut w = world("ascmearc");
    assert_eq!(turns(&mut w, "descend"), [true]);
    // The gorge from the valley's first meadows down, each square of the river's made as the
    // anchor comes: where one can stand or swim.
    let mut open = BTreeSet::new();
    for square in [(32, 9), (32, 7), (29, 5), (29, 3), (29, 1)] {
        stand_at(&mut w, middle(Chunk::new(square.0, square.1)));
        alone(&mut w);
        run(&mut w, "wait");
        for (p, t) in w.state.current().terrain.iter() {
            let t = w.content.terrain(*t);
            if t.walkable || t.swim {
                open.insert(p);
            }
        }
    }
    let meadow = (open.iter())
        .find(|p| Chunk::of(**p) == Chunk::new(31, 9))
        .copied()
        .expect("a meadow by the river");
    let (mut reached, mut next) = (BTreeSet::from([meadow]), vec![meadow]);
    while let Some(p) = next.pop() {
        let on = Dir::ALL.map(|d| p.step(d));
        next.extend(
            on.into_iter()
                .filter(|q| open.contains(q) && reached.insert(*q)),
        );
    }
    let edge: Vec<Pos> = reached.into_iter().filter(|p| p.y == 0).collect();
    assert!(!edge.is_empty(), "the water leads to the edge");
    for at in edge {
        stand_at(&mut w, at);
        for out in ["move:NW", "move:N", "move:NE"] {
            assert_eq!(turns(&mut w, out), [false], "{out} at {at:?}");
            assert_eq!(w.player_pos(), at);
        }
        assert!(w.ending_here().is_empty() && !w.run_over(), "at {at:?}");
    }
    let at = w.player_pos();
    assert_eq!(turns(&mut w, "ascend descend"), [true, true]);
    assert_eq!(
        (w.state.current_level.as_str(), w.player_pos()),
        (SURFACE, at)
    );
}

/// The built-in content with a scenario of the Ascmearc that starts on the walk at its place
/// named `place`.
fn starting_at(place: &str) -> Arc<Content> {
    let scenario = format!(
        "name = \"On the walk\"\nstart_level = \"world:0\"\nstart_place = \"{place}\"\nseed = 1\n"
    );
    scene("")
        .file("campaigns/ascmearc/scenarios/on_the_walk.toml", &scenario)
        .content()
}

#[test]
fn a_scenario_on_the_walk_with_a_start_place_starts_there() {
    let w = World::new(starting_at(BEORGGEAT), "on_the_walk", None).expect("a run");
    assert_eq!(w.state.current_level, SURFACE);
    let (_, p) = map_place(&w, BEORGGEAT);
    let at = w.player_pos();
    assert_eq!(Chunk::of(at), Chunk::new(p.x, p.y));
    let level = w.state.current();
    let named = level.place(&w.content, at).map(|p| p.name.as_str());
    assert_eq!(named, Some(BEORGGEAT));
}

#[test]
fn a_start_place_no_square_of_the_walk_lays_is_refused_at_load() {
    let scenario =
        "name = \"Nowhere\"\nstart_level = \"world:0\"\nstart_place = \"Nowhere\"\nseed = 1\n";
    let err = scene("")
        .file("campaigns/ascmearc/scenarios/nowhere.toml", scenario)
        .load()
        .expect_err("refused");
    assert!(err.to_string().contains("Nowhere"), "{err}");
}

#[test]
fn the_ascmearc_scenario_still_starts_on_the_maps_player_start() {
    let w = world("ascmearc");
    let map = (w.content.overworld_of(&w.state.campaign)).expect("a map");
    assert_eq!(w.state.current_level, map.id);
    assert_eq!(Some(w.player_pos()), map.player_start);
}

#[test]
fn a_square_crossed_within_the_margin_is_marked_on_the_map() {
    // The walk, its map made by a first `<` at its start (48, 23), and the player then stood
    // eleven squares east, beyond what they saw from there: the anchor comes there.
    let mut w = world("walk");
    assert_eq!(turns(&mut w, "ascend descend"), [true, true]);
    let map = (w
        .content
        .overworld_of(&w.state.campaign)
        .map(|m| m.id.clone()))
    .expect("a map");
    let far = Chunk::new(48 + 11, 23);
    let remembered =
        |w: &World, c: Chunk| w.state.levels[&map].terrain.remembered(Pos::new(c.x, c.y));
    assert_eq!(remembered(&w, far), None);
    stand_at(&mut w, middle(far));
    run(&mut w, "wait");
    assert_eq!(anchor(&w), far);
    assert!(remembered(&w, far).is_some(), "marked as the anchor comes");
    // The square east of it, one cell across the line: within the margin, so the anchor stays.
    let next = Chunk::new(far.x + 1, far.y);
    assert_eq!(remembered(&w, next), None);
    stand_at(&mut w, cell(next, 0, CHUNK / 2));
    run(&mut w, "wait");
    assert_eq!(anchor(&w), far, "the anchor stays");
    assert!(remembered(&w, next).is_some(), "marked on the map");
}

#[test]
fn an_ambush_met_on_the_map_opens_on_the_walk_in_its_square() {
    let mut w = world("ascmearc");
    assert_eq!(turns(&mut w, "move:S move:S"), [true, true]);
    let cell = w.player_pos();
    let entry = (w.view().encounter_tables())
        .flat_map(|t| &t.entries)
        .find(|e| e.stance == crate::content::EntryStance::Hostile)
        .map(|e| e.id.clone())
        .expect("a hostile encounter of the campaign");
    run(&mut w, &format!("meet:{entry}:ambushed"));
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(Chunk::of(w.player_pos()), Chunk::new(cell.x, cell.y));
    assert!(
        !w.state
            .levels
            .contains_key(&crate::content::local_area_id(cell))
    );
}

#[test]
fn down_on_a_placed_levels_map_cell_comes_down_onto_the_walk_in_its_square() {
    let mut w = world("ascmearc");
    let (_, town) = map_place(&w, "Cēaptūn");
    stand_at(&mut w, town);
    assert_eq!(turns(&mut w, "descend"), [true]);
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(Chunk::of(w.player_pos()), Chunk::new(town.x, town.y));
    assert!(!w.state.levels.contains_key("ceaptun"), "no town apart");
}

#[test]
fn up_from_below_a_placed_level_comes_out_on_its_square_of_the_walk() {
    let mut w = world("ascmearc");
    let (_, yard) = map_place(&w, "Līctūn");
    w.travel("lictun_crypt_01", None).expect("in the crypt");
    let (campaign, crypt) = (w.state.campaign.clone(), w.state.current().clone());
    let up = (crypt.stairs())
        .find(|s| s.to.as_deref() == Some("lictun"))
        .map(|s| s.pos)
        .expect("the crypt's way up");
    stand_at(&mut w, up);
    assert_eq!(turns(&mut w, "ascend"), [true]);
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(Chunk::of(w.player_pos()), Chunk::new(yard.x, yard.y));
    assert!(!w.state.levels.contains_key("lictun"), "no yard apart");
    assert_eq!(w.state.campaign, campaign);
}
