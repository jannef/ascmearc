//! Travel through generated dungeon branches (`depths:N`): linking, persistence, determinism,
//! replays, and saves.

use crate::test_support::{CONTENT, replays_and_saves};
use crate::world::*;

fn depths(seed: u64) -> World {
    World::new(CONTENT.clone(), "depths", Some(seed)).expect("world")
}

fn stairs(world: &World, dir: StairsDir) -> &crate::content::StairsLink {
    world
        .state
        .current()
        .stairs()
        .find(|s| s.dir == dir)
        .expect("stairs")
}

/// Goes to the staircase in `dir` (`goto:`, no walk) and takes it.
fn take(world: &mut World, dir: StairsDir, log: &mut Vec<Action>) {
    let target = stairs(world, dir).pos;
    let goto: Action = format!("goto:{},{}", target.x, target.y)
        .parse()
        .expect("goto");
    world.apply(&goto);
    assert_eq!(
        world.player_pos(),
        target,
        "{:?}",
        world.messages().iter().last()
    );
    log.push(goto);
    let action = match dir {
        StairsDir::Down => Action::Descend,
        StairsDir::Up => Action::Ascend,
    };
    assert!(
        world.apply(&action).took_turn,
        "{:?}",
        world.messages().iter().last()
    );
    log.push(action);
}

#[test]
fn replays_through_generated_levels_verify() {
    let mut scout = depths(5);
    let mut log = Vec::new();
    take(&mut scout, StairsDir::Down, &mut log);
    take(&mut scout, StairsDir::Down, &mut log);
    let log: Vec<String> = log.iter().map(ToString::to_string).collect();
    let (w, _) = replays_and_saves(depths(5), &log.join(" "));
    assert_eq!(w.perception().level_id(), "depths:3");
}

#[test]
fn saves_with_unknown_light_ids_are_rejected() {
    let world = depths(5);
    let mut state = world.state().clone();
    let level = state.levels.get_mut("depths:1").expect("level");
    level
        .lights
        .insert(Pos::new(1, 1), crate::content::LightId(999));
    assert!(matches!(
        World::from_state(CONTENT.clone(), state),
        Err(WorldError::InconsistentState(_))
    ));
}

#[test]
fn the_vast_levels_way_down_leads_into_the_depths() {
    let world = World::new(CONTENT.clone(), "vast", None).expect("world");
    let down = stairs(&world, StairsDir::Down);
    assert_eq!(down.to.as_deref(), Some("depths:1"));
}

/// The vast level's run, taken down its stairs into the Depths.
fn down_from_the_vast() -> World {
    let mut world = World::new(CONTENT.clone(), "vast", None).expect("world");
    take(&mut world, StairsDir::Down, &mut Vec::new());
    world
}

#[test]
fn down_from_the_vast_level_is_the_depths_1() {
    let world = down_from_the_vast();
    assert_eq!(world.perception().level_id(), "depths:1");
    assert_eq!(crate::test_support::level_name(&world), "The Depths 1");
}

#[test]
fn the_depths_1_leads_back_where_the_player_came_from_and_they_arrive_on_it() {
    let world = down_from_the_vast();
    let up = stairs(&world, StairsDir::Up).clone();
    assert_eq!(up.to.as_deref(), Some("vast"));
    assert_eq!(world.player_pos(), up.pos);
}

#[test]
fn up_from_the_depths_1_arrives_on_the_vast_levels_way_down() {
    let mut world = World::new(CONTENT.clone(), "vast", None).expect("world");
    let down = stairs(&world, StairsDir::Down).pos;
    take(&mut world, StairsDir::Down, &mut Vec::new());
    assert!(world.apply(&Action::Ascend).took_turn);
    assert_eq!(world.perception().level_id(), "vast");
    assert_eq!(world.player_pos(), down);
}

#[test]
fn a_run_that_starts_in_the_branch_has_nowhere_to_go_up() {
    let mut world = depths(8);
    assert_eq!(stairs(&world, StairsDir::Up).to, None);
    assert!(!world.apply(&Action::Ascend).took_turn);
}

#[test]
fn down_a_branch_level_leads_to_the_next_and_back_up() {
    let mut world = depths(8);
    take(&mut world, StairsDir::Down, &mut Vec::new());
    assert_eq!(world.perception().level_id(), "depths:2");
    assert_eq!(
        stairs(&world, StairsDir::Up).to.as_deref(),
        Some("depths:1")
    );
    assert_eq!(world.player_pos(), stairs(&world, StairsDir::Up).pos);
}

#[test]
fn up_a_branch_level_arrives_on_the_way_down() {
    let mut world = depths(8);
    take(&mut world, StairsDir::Down, &mut Vec::new());
    take(&mut world, StairsDir::Up, &mut Vec::new());
    assert_eq!(world.perception().level_id(), "depths:1");
    assert_eq!(world.player_pos(), stairs(&world, StairsDir::Down).pos);
}

#[test]
fn visited_branch_levels_persist() {
    let mut world = depths(8);
    let log = &mut Vec::new();
    take(&mut world, StairsDir::Down, log);
    let depth2 = world.state.current().terrain.clone();
    take(&mut world, StairsDir::Up, log);
    let depth1 = world.state.levels["depths:1"].terrain.clone();
    take(&mut world, StairsDir::Down, log);
    assert_eq!(world.state.current().terrain, depth2);
    assert_eq!(world.state.levels["depths:1"].terrain, depth1);
}

#[test]
fn what_the_player_remembers_of_a_level_left_persists() {
    let mut world = depths(8);
    take(&mut world, StairsDir::Down, &mut Vec::new());
    assert!(world.state.levels["depths:1"].terrain.remembered_cells() > 0);
}

#[test]
fn a_generated_level_is_the_generators_for_the_run_seed_and_its_id() {
    let mut a = depths(15);
    take(&mut a, StairsDir::Down, &mut Vec::new());
    let generated =
        crate::mapgen::generate(&CONTENT, ("showcase", 15), "depths:2", None).expect("generates");
    assert_eq!(*a.state.levels["depths:2"].terrain, generated.terrain);
}

#[test]
fn another_seed_makes_another_level() {
    assert_ne!(
        depths(12).state.current().terrain,
        depths(15).state.current().terrain
    );
}

#[test]
fn after_a_save_the_next_generated_level_is_the_same() {
    let mut a = depths(10);
    take(&mut a, StairsDir::Down, &mut Vec::new());
    let mut b = crate::save::decode(&crate::save::encode(&a), CONTENT.clone()).expect("decodes");
    let mut more = Vec::new();
    take(&mut a, StairsDir::Down, &mut more);
    for action in &more {
        b.apply(action);
    }
    assert_eq!(a.state_hash(), b.state_hash());
}

/// Forgetful draught: the floor left is forgotten, and the one arrived on is learnt as ever.
#[test]
fn a_forgetful_player_keeps_no_map_of_a_floor_left() {
    let mut world = depths(8);
    world.player_takes("forgetful_draught", None);
    take(&mut world, StairsDir::Down, &mut Vec::new());
    assert_eq!(world.state.levels["depths:1"].terrain.remembered_cells(), 0);
    assert!(world.state.current().terrain.remembered_cells() > 0);
}
