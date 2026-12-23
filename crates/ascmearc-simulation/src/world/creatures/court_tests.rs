//! The fey courts: each fey joins the Seelie or the Unseelie court
//! when it is made, by its type's weights, from its own stream; the pick is saved; a level's
//! `faction` wins; a Seelie fey the player attacks turns wrathful.

use crate::content::Stance;
use crate::test_support::{replays_and_saves, rig_seed, scene};
use crate::world::*;

/// A lit glade with the player (`@`) and a row of `p` pixies, `R` redcaps, `D` dryads, and `P`
/// a pixie its level places among the peaceful folk.
fn world(map: &str, seed: u64) -> World {
    scene(map)
        .legend('p', "creature = \"pixie\"")
        .legend('R', "creature = \"redcap\"")
        .legend('D', "creature = \"dryad\"")
        .legend('P', "creature = \"pixie\", faction = \"peaceful\"")
        .seed(seed)
        .world()
}

const CROWD: &str = "\
@.......................................
pppppppppppppppppppppppppppppppppppppppp
RRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRR
DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD
P.......................................
";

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

#[test]
fn a_draw_joins_the_first_court_below_its_weight_and_the_second_past_it() {
    let content = crate::test_support::builtin();
    let redcap = content.creature_id("redcap").expect("redcap");
    let courts = &content.creature(redcap).factions;
    let total: u32 = courts.iter().map(|&(_, w)| w).sum();
    let first = courts[0].1;
    for (drawn, court) in [(first - 1, 0), (first, 1)] {
        let seed = rig_seed("court/5", |rng| rng.below(total) == drawn);
        let joined = super::court::join(&content, seed, "5", redcap);
        assert_eq!(joined, Some(courts[court].0), "{drawn} of {total}");
    }
}

#[test]
fn a_type_of_one_faction_draws_no_court() {
    let content = crate::test_support::builtin();
    let rat = content.creature_id("rat").expect("rat");
    assert_eq!(super::court::join(&content, 1, "5", rat), None);
}

#[test]
fn the_pick_replays_and_is_saved() {
    replays_and_saves(world("@....pRD\n", 7), "wait");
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
