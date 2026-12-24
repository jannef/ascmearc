//! The walk's encounters (`encounter_walk.rs`): who sets out for the player, from where, and that
//! they come.

use crate::test_support::walk::settle;
use crate::test_support::{replays_and_saves, rig_seed, run, said, scene, stand_at};
use crate::world::*;

/// Three peaceful hermits, and kobolds, who carry torches; the first alone is drawn.
const TABLE: &str = r#"
[[table]]
id = "wilds"
[[table.entry]]
id = "hermits"
name = "some hermits"
weight = 1
stance = "peaceful"
group = [{ creature = "hermit", count = "3" }]
[[table.entry]]
id = "kobolds"
name = "a band of kobolds"
weight = 0
group = [{ creature = "kobold", count = "3" }]
"#;

/// A run on the walk whose first roll, where one is made, brings the hermits.
fn sure() -> World {
    let content = scene("")
        .without_weather()
        .without_hunger()
        .file("campaigns/showcase/data/encounters/test.toml", TABLE)
        .content();
    let seed = rig_seed("encounters", |r| r.below(u32::MAX) < 50_000);
    World::new(content, "walk", Some(seed)).expect("the walk")
}

/// [`sure`], settled around its start on the road.
fn walk() -> World {
    let mut w = sure();
    settle(&mut w);
    w
}

/// Who has set out for the player.
fn party(w: &World) -> Vec<&Actor> {
    let members = w.state.parties.iter().flat_map(|p| &p.members);
    members.map(|id| &w.state.actors[id]).collect()
}

#[test]
fn a_roll_on_the_walk_sends_a_party_from_out_of_sight_to_where_the_player_is() {
    let mut w = walk();
    let (at, lines) = (w.player_pos(), w.messages().len());
    run(&mut w, "wait");
    assert_eq!(party(&w).len(), 3);
    for a in party(&w) {
        assert!((30..=50).contains(&a.pos.chebyshev(at)), "{}", a.pos);
        assert!(!w.perception.shows(a.id));
    }
    assert_eq!(w.messages().len(), lines, "nothing is said of them");
    let lead = party(&w)[0].id;
    // Out of their way: they come to the cell all the same.
    stand_at(&mut w, at.step(Dir::N).step(Dir::N));
    let came = (0..100).any(|_| {
        run(&mut w, "wait");
        w.state.actors[&lead].pos == at
    });
    assert!(came, "at {}", w.state.actors[&lead].pos);
}

#[test]
fn nobody_sets_out_in_sight_by_day_or_with_torches_by_night() {
    for (when, who) in [("wait", "hermits"), ("skip:16h", "kobolds")] {
        let mut w = walk();
        run(&mut w, &format!("{when} meet:{who}"));
        assert_eq!(party(&w).len(), 3, "{who}");
        assert!(party(&w).iter().all(|a| !w.perception.shows(a.id)), "{who}");
    }
}

#[test]
fn nobody_new_sets_out_while_the_party_is_about_or_with_no_way_to_the_player() {
    let mut w = walk();
    run(&mut w, "meet:hermits meet:hermits");
    assert_eq!(party(&w).len(), 3, "the same party");
    let mut w = walk();
    let (at, wall) = (w.player_pos(), w.content.terrain_id("wall").expect("walls"));
    let ring = Dir::ALL.map(|d| (at.step(d), wall));
    let content = w.content.clone();
    (w.state.current_mut()).set_terrain((&content, &mut w.lights), ring);
    run(&mut w, "meet:hermits");
    assert!(party(&w).is_empty(), "walled in");
}

#[test]
fn nobody_is_met_in_a_locations_square() {
    let mut w = walk();
    let map = w.content.overworld_of(&w.state.campaign).expect("a map");
    let town = map
        .stairs
        .iter()
        .find(|s| s.dir == StairsDir::Down)
        .expect("a way in");
    let town = crate::chunk::Chunk::new(town.pos.x, town.pos.y);
    crate::test_support::walk::go(&mut w, town);
    run(&mut w, "wait meet:hermits");
    assert!(w.state.encounters.is_some() && party(&w).is_empty());
}

#[test]
fn a_party_met_on_the_map_is_remembered_only_if_the_player_has_met_it() {
    let remembered = |met: bool| {
        let mut w = walk();
        run(&mut w, "meet:hermits");
        if met {
            let beside = party(&w)[0].pos;
            stand_at(&mut w, beside.step(Dir::N));
            run(&mut w, "wait");
        }
        run(&mut w, "ascend meet:hermits encounter:hail");
        assert_eq!(party(&w).len(), 3, "the same party");
        said(&w).iter().any(|l| l.contains("You remember them"))
    };
    assert!(remembered(true));
    assert!(!remembered(false));
}

#[test]
fn meetings_on_the_walk_replay_and_save() {
    let (w, _) = replays_and_saves(sure(), "move:E*3 rest move:W*3 wait*5");
    assert!(!party(&w).is_empty());
}
