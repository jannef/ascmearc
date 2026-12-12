//! The fey courts (#452): each fey joins the Seelie or the Unseelie court
//! when it is made, by its type's weights, from its own stream; the pick is saved; a level's
//! `faction` wins; a Seelie fey the player attacks turns wrathful.

use crate::content::{ContentFiles, Stance};
use crate::world::*;
use std::collections::BTreeMap;

/// A lit glade with the player (`@`) and a row of `p` pixies, `R` redcaps, `D` dryads, and `P`
/// a pixie its level places among the peaceful folk.
fn world(map: &str, seed: u64) -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/glade.toml",
        &format!(
            "name = \"Glade\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"p\" = {{ terrain = \"floor\", creature = \"pixie\" }}\n\
             \"R\" = {{ terrain = \"floor\", creature = \"redcap\" }}\n\
             \"D\" = {{ terrain = \"floor\", creature = \"dryad\" }}\n\
             \"P\" = {{ terrain = \"floor\", creature = \"pixie\", faction = \"peaceful\" }}\n"
        ),
    );
    files.insert(
        "scenarios/glade.toml",
        "name = \"Glade\"\nstart_level = \"glade\"\nhp = 1000\n",
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    World::new(content, "glade", Some(seed)).expect("world")
}

const CROWD: &str = "\
@.......................................
pppppppppppppppppppppppppppppppppppppppp
RRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRR
DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD
P.......................................
";

/// Every creature's faction id by actor, in actor order.
fn courts(w: &World) -> BTreeMap<ActorId, String> {
    (w.state.actors.values())
        .filter(|a| a.kind == ActorKind::Creature)
        .map(|a| {
            let f = a.faction(&w.content).expect("a faction");
            (a.id, w.content.factions().def(f).id.clone())
        })
        .collect()
}

fn count(w: &World, creature: &str, court: &str) -> usize {
    let creature = w.content.creature_id(creature).expect(creature);
    (w.state.actors.values())
        .filter(|a| a.kind == ActorKind::Creature && a.creature == creature)
        .filter(|a| a.rare().faction_override.is_some())
        .filter(|a| w.content.factions().def(a.faction(&w.content).unwrap()).id == court)
        .count()
}

/// The court each creature of `creature` in `w` joined, beside the one [`super::court::join`]
/// draws for its key.
fn joined_and_drawn(w: &World, creature: &str) -> Vec<(String, Option<String>)> {
    let creature = w.content.creature_id(creature).expect(creature);
    (w.state.actors.values())
        .filter(|a| a.creature == creature && a.pos.y != 4)
        .map(|a| {
            let joined = a.faction(&w.content).expect("a faction");
            let drawn = super::court::join(&w.content, w.state.seed, &a.key.to_string(), creature);
            let id = |f| w.content.factions().def(f).id.clone();
            (id(joined), drawn.map(id))
        })
        .collect()
}

#[test]
fn each_fey_made_joins_the_court_its_draw_picks() {
    let w = world(CROWD, 7);
    for fey in ["pixie", "redcap", "dryad"] {
        for (joined, drawn) in joined_and_drawn(&w, fey) {
            assert_eq!(Some(joined), drawn, "{fey}");
        }
    }
}

#[test]
fn a_levels_own_faction_wins_over_the_draw() {
    let w = world(CROWD, 7);
    assert_eq!(count(&w, "pixie", "peaceful"), 1);
}

/// The run seed under which the court draw of actor `key` comes `below` the first of
/// `creature`'s weights (its first faction) or not.
fn court_seed(creature: &crate::content::CreatureDef, key: &str, first: bool) -> u64 {
    let weights: Vec<u32> = creature.factions.iter().map(|&(_, w)| w).collect();
    let total: u32 = weights.iter().sum();
    crate::test_support::rig_seed(&format!("court/{key}"), |rng| {
        (rng.below(total) < weights[0]) == first
    })
}

#[test]
fn a_draw_below_the_first_weight_joins_the_first_court() {
    let w = world("@\n", 1);
    let redcap = w.content.creature_id("redcap").expect("redcap");
    let def = w.content.creature(redcap);
    let seed = court_seed(def, "5", true);
    let joined = super::court::join(&w.content, seed, "5", redcap);
    assert_eq!(joined, Some(def.factions[0].0));
}

#[test]
fn a_draw_past_the_first_weight_joins_the_second_court() {
    let w = world("@\n", 1);
    let redcap = w.content.creature_id("redcap").expect("redcap");
    let def = w.content.creature(redcap);
    let seed = court_seed(def, "5", false);
    let joined = super::court::join(&w.content, seed, "5", redcap);
    assert_eq!(joined, Some(def.factions[1].0));
}

#[test]
fn a_type_of_one_faction_draws_no_court() {
    let w = world("@\n", 1);
    let rat = w.content.creature_id("rat").expect("rat");
    assert_eq!(super::court::join(&w.content, 1, "5", rat), None);
}

#[test]
fn the_pick_is_the_seeds_and_is_saved() {
    let (a, b) = (world(CROWD, 7), world(CROWD, 7));
    assert_eq!(courts(&a), courts(&b), "the same seed, the same courts");
    assert_eq!(a.state_hash(), b.state_hash());
    let other = world(CROWD, 8);
    assert_ne!(courts(&a), courts(&other), "another seed, other courts");
    let loaded = crate::save::decode(&crate::save::encode(&a), a.content.clone()).expect("loads");
    assert_eq!(courts(&loaded), courts(&a));
    assert_eq!(loaded.state_hash(), a.state_hash());
}

#[test]
fn look_mode_tells_the_courts_apart_and_a_struck_seelie_turns() {
    let mut w = world(CROWD, 7);
    let player = w.state.player;
    let by_court = |w: &World, court: &str| {
        (w.state.actors.values())
            .find(|a| {
                a.kind == ActorKind::Creature
                    && w.content.factions().def(a.faction(&w.content).unwrap()).id == court
            })
            .map(|a| a.id)
            .expect(court)
    };
    let (seelie, unseelie) = (by_court(&w, "seelie"), by_court(&w, "unseelie"));
    assert_eq!(w.stance(player, seelie), Stance::Neutral);
    assert_eq!(w.stance(player, unseelie), Stance::Hostile);
    assert_eq!(w.stance(seelie, unseelie), Stance::Hostile);
    let view = w.perception();
    let seen = |id| (view.actors().iter()).find(|s| s.id == id).expect("seen");
    assert_eq!(view.stance(seen(seelie)), Stance::Neutral);
    assert_eq!(view.stance(seen(unseelie)), Stance::Hostile);
    // Struck, a Seelie fey turns wrathful: hostile to the player, still at peace with its court.
    w.provoke_court(seelie);
    let wrathful = w.content.factions().id("wrathful_fey");
    assert_eq!(w.state.actors[&seelie].rare().faction_override, wrathful);
    assert_eq!(w.stance(player, seelie), Stance::Hostile);
    let other_seelie = by_court(&w, "seelie");
    assert_eq!(w.stance(seelie, other_seelie), Stance::Neutral);
    // An Unseelie fey has nowhere to turn.
    w.provoke_court(unseelie);
    assert_eq!(
        w.state.actors[&unseelie].rare().faction_override,
        w.content.factions().id("unseelie")
    );
}
