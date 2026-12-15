//! The walk live (`docs/design/continuous-world.md` §9.1, §9.2, §9.5, §9.6, §13 O17b): a run of
//! the campaign comes down from its map onto `world:0`, where a step off a square is a step into
//! the next with no edge to leave by; the squares crossed are marked on the map; a scenario may
//! start on the walk at a place; the endings at the map's Beorggeat are met at the pass's west
//! end; a map encounter opens on the walk; and a hand-made level's square is the level itself,
//! come down onto from the map and climbed back up to from below.

use crate::chunk::{CHUNK, Chunk};
use crate::content::{Content, ContentFiles, SURFACE};
use crate::geom::{Dir, Pos};
use crate::test_support::{run, stand_at, world};
use crate::world::World;
use std::sync::Arc;

/// The map's named place the Ascmearc's run starts on and its endings are at.
const BEORGGEAT: &str = "Beorggeat";

/// The campaign's map's id and the cell of its place named `name`.
fn map_place(w: &World, name: &str) -> (String, Pos) {
    let map = (w.content.overworld_of(&w.state.campaign)).expect("a map");
    let at = (map.places.iter())
        .find(|(_, p)| p.name == name)
        .map(|(at, _)| *at)
        .expect("the place");
    (map.id.clone(), at)
}

/// Applies `actions`, each whether it took a turn.
fn act(w: &mut World, actions: &str) -> Vec<bool> {
    let actions = crate::action::parse_actions(actions).expect("actions");
    actions.iter().map(|a| w.apply(a).took_turn).collect()
}

/// Whether `p` of the run's level is walkable.
fn walkable(w: &World, p: Pos) -> bool {
    (w.state.current().terrain.get(p)).is_some_and(|t| w.content.terrain(*t).walkable)
}

/// The Ascmearc's run come down from the map onto the walk in the square of the map's road one
/// step east of Beorggeat.
fn on_the_road() -> World {
    let mut w = world("ascmearc");
    assert_eq!(act(&mut w, "move:E descend"), [true, true]);
    w
}

#[test]
fn a_step_east_off_a_square_lands_in_the_next_with_no_level_change() {
    let mut w = on_the_road();
    assert_eq!(w.state.current_level, SURFACE);
    let here = Chunk::of(w.player_pos());
    // A walkable cell on the square's east rim with a walkable cell across the line.
    let x = here.origin().x + CHUNK - 1;
    let from = (here.origin().y..here.origin().y + CHUNK)
        .map(|y| Pos::new(x, y))
        .find(|&p| walkable(&w, p) && walkable(&w, p.step(Dir::E)))
        .expect("a way east");
    stand_at(&mut w, from);
    let out = w.apply(&"move:E".parse().expect("action"));
    assert!(out.took_turn);
    assert!(
        !(out.events.iter()).any(|e| matches!(e, crate::action::Event::LevelChanged { .. })),
        "no level change"
    );
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.player_pos(), from.step(Dir::E));
    assert_eq!(Chunk::of(w.player_pos()), Chunk::new(here.x + 1, here.y));
}

#[test]
fn depart_at_the_pass_west_end_offers_beorggeats_endings() {
    let mut w = world("ascmearc");
    let (map, p) = map_place(&w, BEORGGEAT);
    assert_eq!(w.state.current_level, map);
    let on_the_map: Vec<String> = (w.ending_here().iter()).map(|e| e.id.clone()).collect();
    assert!(!on_the_map.is_empty(), "the map's Beorggeat ends the run");
    assert_eq!(act(&mut w, "descend"), [true]);
    assert_eq!(w.state.current_level, SURFACE);
    let pass = Chunk::new(p.x, p.y);
    // The pass's west end: its way's cells beside the square's west rim, where it goes on out
    // of the land as the way out (the rim's cells across, never walked).
    let o = pass.origin();
    let out = w.content.terrain_id("way_out").expect("the way out");
    let mouth: Vec<Pos> = (o.y..o.y + CHUNK)
        .map(|y| Pos::new(o.x + 1, y))
        .filter(|&q| w.state.current().terrain.get(q.step(Dir::W)) == Some(&out))
        .collect();
    assert!(!mouth.is_empty(), "the pass goes out on its west rim");
    assert!(mouth.iter().all(|&q| walkable(&w, q)));
    for q in mouth {
        stand_at(&mut w, q);
        let met: Vec<String> = (w.ending_here().iter()).map(|e| e.id.clone()).collect();
        assert_eq!(met, on_the_map, "at {q:?}");
        w.perceive(&mut Vec::new());
        let offered = w.perception().departure().map(|e| e.id.clone());
        assert_eq!(offered.as_ref(), on_the_map.first());
    }
    // Inside the pass, off its west end, nothing is met.
    stand_at(&mut w, Pos::new(o.x + CHUNK / 2, o.y + CHUNK / 2));
    assert!(w.ending_here().is_empty());
}

/// The built-in content with a scenario of the Ascmearc that starts on the walk at its place
/// named `place`.
fn starting_at(place: &str) -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    let scenario = format!(
        "name = \"On the walk\"\nstart_level = \"world:0\"\nstart_place = \"{place}\"\nseed = 1\n"
    );
    files.insert("campaigns/ascmearc/scenarios/on_the_walk.toml", &scenario);
    Arc::new(Content::load(&files).expect("the content loads"))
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
    let mut files = ContentFiles::builtin();
    let scenario =
        "name = \"Nowhere\"\nstart_level = \"world:0\"\nstart_place = \"Nowhere\"\nseed = 1\n";
    files.insert("campaigns/ascmearc/scenarios/nowhere.toml", scenario);
    let err = Content::load(&files).expect_err("refused");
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
    assert_eq!(act(&mut w, "ascend descend"), [true, true]);
    let map = (w
        .content
        .overworld_of(&w.state.campaign)
        .map(|m| m.id.clone()))
    .expect("a map");
    let far = Chunk::new(48 + 11, 23);
    stand_at(
        &mut w,
        Pos::new(far.origin().x + CHUNK / 2, far.origin().y + CHUNK / 2),
    );
    run(&mut w, "wait");
    assert_eq!(w.state.current().anchor, Some(far));
    // The square east of it, one cell across the line: within the margin, so the anchor stays.
    let next = Chunk::new(far.x + 1, far.y);
    let square = Pos::new(next.x, next.y);
    let remembered = |w: &World| w.state.levels[&map].terrain.remembered(square);
    assert_eq!(remembered(&w), None);
    stand_at(
        &mut w,
        Pos::new(next.origin().x, next.origin().y + CHUNK / 2),
    );
    run(&mut w, "wait");
    assert_eq!(w.state.current().anchor, Some(far), "the anchor stays");
    assert!(remembered(&w).is_some(), "marked on the map");
}

#[test]
fn an_ambush_met_on_the_map_opens_on_the_walk_in_its_square() {
    let mut w = world("ascmearc");
    assert_eq!(act(&mut w, "move:E move:E"), [true, true]);
    let cell = w.player_pos();
    let entry = (w.content.encounter_tables(&w.state.campaign))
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
    assert_eq!(act(&mut w, "descend"), [true]);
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
    let up = (crypt.record.stairs.iter())
        .find(|s| s.to.as_deref() == Some("lictun"))
        .map(|s| s.pos)
        .expect("the crypt's way up");
    stand_at(&mut w, up);
    assert_eq!(act(&mut w, "ascend"), [true]);
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(Chunk::of(w.player_pos()), Chunk::new(yard.x, yard.y));
    assert!(!w.state.levels.contains_key("lictun"), "no yard apart");
    assert_eq!(w.state.campaign, campaign);
}
