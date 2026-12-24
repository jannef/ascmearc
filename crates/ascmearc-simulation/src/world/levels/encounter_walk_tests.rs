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
    let (w, _) = replays_and_saves(sure(), "move:E*3 rest*2 move:W*3 wait*5");
    assert!(!party(&w).is_empty());
}

/// How far the nearest of the party is from the player.
fn nearest(w: &World) -> i32 {
    let far = party(w)
        .into_iter()
        .map(|a| a.pos.chebyshev(w.player_pos()));
    far.min().expect("a party")
}

/// The hermits come to the player, and their visit over.
fn visited() -> World {
    let mut w = walk();
    run(&mut w, "meet:hermits wait*100");
    assert!(nearest(&w) <= 2, "they came: {}", nearest(&w));
    let now = w.time();
    let leaves = &mut w.state.parties[0].leaves;
    leaves.as_mut().expect("they mean no harm").1 = now;
    w
}

#[test]
fn visitors_who_mean_no_harm_are_out_of_sight_in_an_hour_and_stay_away() {
    let mut w = walk();
    run(&mut w, "skip:12h meet:hermits");
    let mut stepped = w.clone();
    run(&mut w, "rest");
    stepped.start(&Action::Rest);
    while stepped.run_pending() {
        stepped.go_on();
    }
    assert_eq!(stepped.state_hash(), w.state_hash(), "in steps, the same");
    for hour in 1..=9 {
        assert!(
            party(&w).iter().all(|a| !w.perception.shows(a.id)),
            "{hour}"
        );
        assert!(nearest(&w) >= 15, "{hour}: {}", nearest(&w));
        run(&mut w, "rest");
    }
    assert!(nearest(&w) >= 25, "{}", nearest(&w));
}

#[test]
fn one_spoken_with_on_its_way_stays_another_while() {
    let mut w = visited();
    let lead = party(&w)[0].id;
    run(&mut w, "wait*8");
    let at = w.state.actors[&lead].pos;
    assert_eq!(
        w.state.actors[&lead].mind.post,
        w.leaving(lead),
        "on its way"
    );
    let beside = |d: &Dir| w.state.actor_at("surface", at.step(*d)).is_none();
    let d = Dir::ALL.into_iter().find(beside).expect("room");
    stand_at(&mut w, at.step(d));
    let lines = said(&w).len();
    run(&mut w, &format!("chat:{} wait*50", d.opposite()));
    assert!(said(&w)[lines..].iter().any(|l| l.contains("says")));
    assert_eq!(w.state.actors[&lead].pos, at, "it stands and listens");
    run(&mut w, "wait*200");
    assert_ne!(w.state.actors[&lead].pos, at, "then it goes");
}

#[test]
fn only_a_visitor_who_means_no_harm_and_follows_nobody_leaves() {
    let mut w = visited();
    let id = party(&w)[0].id;
    let place = w.state.parties[0].leaves.map(|(to, _)| to);
    assert_eq!(w.leaving(id), place);
    let hostile = w.content.creature_id("kobold").expect("kobolds");
    let hostile = w.content.creature(hostile).faction;
    let own = |w: &mut World, faction| {
        let actor = w.state.actors.get_mut(&id).expect("it");
        std::mem::replace(&mut actor.rare_mut().faction_override, faction)
    };
    let was = own(&mut w, hostile);
    assert_eq!(w.leaving(id), None, "hostile");
    own(&mut w, was);
    let mut led = w.clone();
    run(&mut led, "ally:wolf");
    let ally = led
        .state
        .actors
        .values()
        .find_map(|a| a.rare().ally.clone());
    assert!(ally.is_some());
    led.state.actors.set_ally(&led.content, id, ally);
    assert_eq!(led.leaving(id), None, "led");
    let next = w.time() + Duration::seconds(1);
    w.state.parties[0].leaves.as_mut().expect("it").1 = next;
    assert_eq!(w.leaving(id), None, "not yet");
}

#[test]
fn nobody_walks_up_to_a_player_who_camps_where_they_came_from() {
    let mut w = visited();
    let (to, _) = w.state.parties[0].leaves.expect("a place");
    stand_at(&mut w, to);
    let far = nearest(&w);
    run(&mut w, "wait*100");
    assert!(nearest(&w) >= far, "{} from {far}", nearest(&w));
}
