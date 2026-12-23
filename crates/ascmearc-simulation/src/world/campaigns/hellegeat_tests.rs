//! A Pit's floors in a run (`endless.rs`): forgotten when left as an
//! endless branch's are, made the same again from their id, paid once per Pit, and leaving the
//! endless branches' own count of floors made alone.

use crate::action::{Action, parse_actions};
use crate::test_support::CONTENT;
use crate::world::*;

fn start(seed: u64) -> World {
    World::new(CONTENT.clone(), "grundleas", Some(seed)).expect("world")
}

/// The player arrives on level `id` as if by a staircase, and what they left is forgotten.
fn jump(world: &mut World, id: &str) {
    let from = world.state.current_level.clone();
    world.travel(id, None).expect("travel");
    world.forget_floors(&[Event::LevelChanged {
        from,
        to: id.to_string(),
    }]);
}

/// The player, set on the staircase `dir` whole and hale, takes it.
fn take(world: &mut World, dir: StairsDir) {
    let at = (world.state.current().stairs())
        .find(|s| s.dir == dir)
        .expect("stairs")
        .pos;
    let player = world.state.player;
    let here = world.state.current_level.clone();
    (world.state.actors).retain(|id, a| *id == player || a.level != here || a.pos != at);
    for action in parse_actions("levelup:auto").expect("actions") {
        world.apply(&action);
    }
    let content = world.content.clone();
    let me = world.state.actors.get_mut(&player).expect("player");
    me.pos = at;
    me.energy = me.energy.max(0);
    me.hp = me.max_hp();
    me.edit(&content).effects = Default::default();
    let action = match dir {
        StairsDir::Down => Action::Descend,
        StairsDir::Up => Action::Ascend,
    };
    let events = world.apply(&action).events;
    assert!((events.iter()).any(|e| matches!(e, Event::LevelChanged { .. })));
}

/// The Pits' floors that exist now.
fn pit_floors(world: &World) -> Vec<&String> {
    (world.state.levels.keys())
        .filter(|id| world.content.is_portal_floor(id))
        .collect()
}

#[test]
fn a_pits_floor_is_forgotten_when_left_and_made_the_same_again() {
    let mut w = start(3);
    let deeper = w.state.level_seed(&w.content, "grundleas:2");
    jump(&mut w, "hellegeat@7:1");
    assert_eq!(w.state.current_level, "hellegeat@7:1");
    assert!(
        !w.state.levels.contains_key("grundleas:1"),
        "the way in is gone"
    );
    let first = (*w.state.current().terrain).clone();
    take(&mut w, StairsDir::Down);
    assert_eq!(w.state.current_level, "hellegeat@7:2");
    assert_eq!(
        pit_floors(&w),
        ["hellegeat@7:2"],
        "the first floor is forgotten"
    );
    take(&mut w, StairsDir::Up);
    assert_eq!(w.state.current_level, "hellegeat@7:1");
    assert_eq!(pit_floors(&w), ["hellegeat@7:1"]);
    assert_eq!(
        *w.state.current().terrain,
        first,
        "the same map, from its id"
    );
    // A Pit's floors draw on no endless stream: Grundlēas's next floor is what it would have been.
    assert_eq!(w.state.level_seed(&w.content, "grundleas:2"), deeper);
}

#[test]
fn each_pit_pays_its_floors_once() {
    let mut w = start(4);
    jump(&mut w, "hellegeat@7:1");
    take(&mut w, StairsDir::Down);
    let been = |id| w.state.quests.been_to(&w.content, id);
    assert!(been("hellegeat@7:1"), "paid on the way down");
    assert!(been("hellegeat@7:2"));
    assert!(!been("hellegeat@7:3"), "deeper than reached");
    assert!(!been("hellegeat@8:1"), "another Pit");
}

#[test]
fn a_pits_loot_is_of_the_danger_it_was_made_at() {
    let mut w = start(3);
    w.state.experience = 1_000_000;
    let danger = |w: &World| w.content.floor_danger("hellegeat@7:5", w.player_level());
    let made_at = danger(&w);
    assert!(made_at > w.content.floor_danger("hellegeat@7:5", 1));
    jump(&mut w, "hellegeat@7:5");
    // Fewer levels since change nothing: it is of the danger then.
    w.state.experience = 0;
    assert_eq!(u32::from(w.state.here().item_level), made_at);
}

/// Two vaults stop between the two dangers (`smithy`, `delving`): a map drawn at the second has
/// other vaults in it.
#[test]
fn a_pit_visited_again_at_a_higher_level_has_the_same_map_and_new_loot() {
    let mut w = start(3);
    let at_danger = |w: &mut World, id: &str, danger: u32| {
        let level = (1..=60).find(|&l| w.content.floor_danger(id, l) == danger);
        let level = level.expect("a level of the danger");
        let factor = w.experience_factor();
        w.state.experience = w.content.experience().threshold_for(level, factor);
        jump(w, id);
        let here = w.state.current();
        assert_eq!(
            u32::from(here.record_at(Pos::new(0, 0)).item_level),
            danger,
            "{id}: its loot"
        );
        // A chest is loot: the floor under it is the map's.
        let floor = w.content.terrain_id("floor").expect("floor");
        let shut = |t| w.content.terrain(t).is_shut_chest();
        let map = (here.terrain.iter()).map(|(_, &t)| if shut(t) { floor } else { t });
        (
            map.collect::<Vec<_>>(),
            here.record_at(Pos::new(0, 0)).stairs.clone(),
        )
    };
    for s in 1..=25 {
        (w.state.pits).insert(s, levels::pit::Pit::new("grundleas:1".into()));
        let id = format!("hellegeat@{s}:4");
        let first = at_danger(&mut w, &id, 39);
        jump(&mut w, &format!("hellegeat@{s}:3"));
        assert!(at_danger(&mut w, &id, 41) == first, "{id}: another map");
    }
}
