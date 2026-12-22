//! Which place the player is in, on a chunked level (`docs/design/continuous-world.md` §3.2,
//!): the record of the chunk at a cell decides its ambient, temperature, and sky, and a
//! step into another place's chunk is an arrival there. On the world-sized fixture made at the
//! run's moment ([`crate::test_support::chunked_world_made`]), two places side by side and every
//! chunk around them not loaded.

use crate::chunk::{CHUNK, Chunk};
use crate::content::{CreatureSpawn, LevelKind};
use crate::geom::{Dir, Pos};
use crate::light::Light;
use crate::temperature::Temperature;
use crate::test_support::{chunked_world_made, run, stand_at, times_said, world};
use crate::world::levels::travel::make_creature;
use crate::world::{ChunkRecord, World};

/// The square of the overworld map the first place is in, and the one east of it.
const WEST: Chunk = Chunk::new(14, 27);
const EAST: Chunk = Chunk::new(15, 27);

/// The last cell of the western place's row 7, and the first of the eastern one's.
fn west_edge() -> Pos {
    let o = WEST.origin();
    Pos::new(o.x + CHUNK - 1, o.y + 7)
}

fn east_edge() -> Pos {
    west_edge().step(crate::geom::Dir::E)
}

/// The showcase's run on a world level of two places, `west` and `east`, the player at the
/// western place's east edge.
fn two_places(west: &str, east: &str) -> World {
    let mut w = world("ascmearc");
    let here = w.state.current_level.clone();
    let level = chunked_world_made(&[(WEST, west), (EAST, east)], w.state.time);
    (w.state.levels).insert(here.clone(), level);
    // Its actors keyed by chunk, as `WorldState::insert_level` keys a world-sized level's.
    w.state.actors.chunk_level(&here);
    stand_at(&mut w, west_edge());
    w
}

fn record(w: &mut World, c: Chunk) -> &mut ChunkRecord {
    w.state
        .current_mut()
        .chunks
        .get_mut(&c)
        .expect("a made chunk")
}

/// Stands the player on `p` and perceives from there.
fn perceive_at(w: &mut World, p: Pos) {
    stand_at(w, p);
    *w.perception = w.computed_perception();
}

#[test]
fn a_turn_on_the_chunked_fixture_ends() {
    let mut w = two_places("local:14,27", "lictun");
    let before = w.state.time;
    run(&mut w, "wait");
    assert!(w.state.time > before);
}

#[test]
fn a_cell_of_a_chunk_not_loaded_is_never_seen() {
    let mut w = two_places("local:14,27", "local:15,27");
    let o = WEST.origin();
    perceive_at(&mut w, Pos::new(o.x + 5, o.y));
    assert!(!w.perception().is_visible(Pos::new(o.x + 5, o.y - 1)));
}

#[test]
fn the_players_chunk_decides_the_ambient() {
    let mut w = two_places("local:14,27", "local:15,27");
    record(&mut w, EAST).ambient = Light::new(400, 400, 400, 0);
    // The base light of the player's cell but the sky's.
    let ambient = |w: &World| {
        let view = w.perception();
        let base = view.base_light(view.viewer()).expect("own cell");
        base.saturating_sub(view.sky().map_or(Light::DARK, |s| s.glow()))
    };
    perceive_at(&mut w, west_edge());
    assert_eq!(ambient(&w), Light::DARK, "the dark place");
    perceive_at(&mut w, east_edge());
    assert_ne!(ambient(&w), Light::DARK, "the lit place");
}

#[test]
fn each_cell_reads_the_temperature_of_its_own_chunk() {
    let mut w = two_places("local:14,27", "local:15,27");
    record(&mut w, WEST).temperature = Some(Temperature::degrees(-10));
    record(&mut w, EAST).temperature = Some(Temperature::degrees(20));
    assert_eq!(w.temperature_at(west_edge()), Temperature::degrees(-10));
    assert_eq!(w.temperature_at(east_edge()), Temperature::degrees(20));
}

#[test]
fn open_water_freezes_in_the_cold_place_alone() {
    let mut w = two_places("local:14,27", "local:15,27");
    record(&mut w, WEST).temperature = Some(Temperature::degrees(-20));
    record(&mut w, EAST).temperature = Some(Temperature::degrees(20));
    let water = w.content.terrain_id("water").expect("water");
    let (cold, warm) = (west_edge().step(Dir::W), east_edge().step(Dir::E));
    for p in [cold, warm] {
        w.set_terrain(p, water);
    }
    run(&mut w, "skip:1h");
    let level = w.state.current();
    assert_eq!(
        (level.ice_at(cold).is_some(), level.ice_at(warm).is_some()),
        (true, false)
    );
}

/// The showcase's two places with ice `um` thick on water at the cold place's cell west of its
/// edge, the place's air at `degrees`; returns the cell.
fn iced_at(w: &mut World, um: u32, degrees: i32) -> Pos {
    record(w, WEST).temperature = Some(Temperature::degrees(degrees));
    let content = w.content.clone();
    let water = content.terrain_id("water").expect("water");
    let cold = west_edge().step(Dir::W);
    w.state
        .current_mut()
        .set_ice((&content, &mut w.lights), cold, water, um);
    cold
}

#[test]
fn a_chunks_ice_thickens_in_the_cold_and_shows_its_thickness() {
    let mut w = two_places("local:14,27", "local:15,27");
    let cold = iced_at(&mut w, 1, -20);
    run(&mut w, "skip:6h");
    let level = w.state.current();
    let um = level.ice_at(cold).expect("ice").um;
    let look = w
        .content
        .ice_look(um)
        .expect("ice thick enough to look like ice");
    assert_eq!((um > 1, level.terrain[cold]), (true, look));
}

#[test]
fn a_chunks_ice_melts_to_open_water_in_the_warmth() {
    let mut w = two_places("local:14,27", "local:15,27");
    let cold = iced_at(&mut w, crate::ice::FROST, 20);
    run(&mut w, "skip:24h");
    let level = w.state.current();
    let water = w.content.terrain_id("water").expect("water");
    assert_eq!((level.ice_at(cold), level.terrain[cold]), (None, water));
}

#[test]
fn the_players_chunk_decides_whether_there_is_sky() {
    let mut w = two_places("local:14,27", "local:15,27");
    record(&mut w, WEST).kind = LevelKind::Dungeon;
    stand_at(&mut w, west_edge());
    assert!(w.state.sky(&w.content).is_none(), "under a roof of rock");
    stand_at(&mut w, east_edge());
    assert!(w.state.sky(&w.content).is_some(), "under the open sky");
}

#[test]
fn a_step_into_another_places_chunk_says_its_arrival_line() {
    let mut w = two_places("local:14,27", "lictun");
    let line = (w.content.arrival("lictun"))
        .expect("an arrival line")
        .to_owned();
    run(&mut w, "move:E");
    assert!(times_said(&w, &line) > 0);
}

#[test]
fn a_step_within_one_place_says_no_arrival_line() {
    let mut w = two_places("lictun", "local:15,27");
    let line = (w.content.arrival("lictun"))
        .expect("an arrival line")
        .to_owned();
    stand_at(&mut w, west_edge().step(crate::geom::Dir::W));
    run(&mut w, "move:E");
    assert!(times_said(&w, &line) == 0);
}

#[test]
fn a_step_into_a_reach_quests_place_reaches_it() {
    let mut w = two_places("local:14,27", "fennmynster:3");
    run(&mut w, "quest_given:fen_minster move:E");
    let progress: Vec<_> = (w.quest_progress().into_iter()).map(|(_, p)| p).collect();
    assert_eq!(progress, [(1, 1)]);
}

#[test]
fn a_kill_counts_in_the_place_of_its_cell() {
    let mut w = two_places("local:14,27", "cealdhlaw:1");
    let spawn = CreatureSpawn {
        creature: w.content.creature_id("rat").expect("a rat"),
        faction: None,
        alignment: None,
        npc: None,
        pos: east_edge(),
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: true,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    let rat = make_creature(&mut w.state, &content, &level, &spawn);
    let (player, now) = (w.state.player, w.state.time);
    w.dies(rat, Some(player), None, now, &mut Vec::new());
    let places: Vec<&str> = w.quests().kills().map(|(place, _, _)| place).collect();
    assert_eq!(places, ["cealdhlaw:1"]);
}

#[test]
fn a_step_into_a_cursed_square_of_the_same_place_says_its_line_once() {
    let mut w = two_places("lictun", "lictun");
    let cursed = (w.content.room_effects().id("cursed")).expect("the curse");
    let line = (w.content.room_effect(cursed).pervade.clone()).expect("its line");
    record(&mut w, EAST).pervading = Some(cursed);
    run(&mut w, "move:E");
    assert_eq!(times_said(&w, &line), 1);
    run(&mut w, "move:W");
    assert_eq!(times_said(&w, &line), 1, "out of it, nothing");
}
