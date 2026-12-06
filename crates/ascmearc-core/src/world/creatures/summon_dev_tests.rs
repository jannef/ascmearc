//! The dev `summon:` (`summon_dev.rs`): creatures placed beside the player or at a cell,
//! hostile as the level would make them, no time, refusals, and replays.

use crate::action::parse_actions;
use crate::content::Stance;
use crate::geom::Pos;
use crate::replay::Replay;
use crate::test_support::{last, run, world};
use crate::world::{ActorId, World, stance_between};

/// The kobolds on the player's level, by id.
fn kobolds(w: &World) -> Vec<ActorId> {
    let kobold = w.content().creature_id("kobold").expect("kobold");
    let here = &w.state().current_level;
    (w.state().actors.values())
        .filter(|a| a.creature == kobold && &a.level == here)
        .map(|a| a.id)
        .collect()
}

#[test]
fn a_summoned_creature_stands_beside_the_player_hostile_and_awake() {
    let mut w = world("arena");
    let (before, time) = (kobolds(&w).len(), w.state().time);
    let outcome = run(&mut w, "summon:kobold");
    assert!(!outcome[0].took_turn);
    assert_eq!(w.state().time, time);
    let now = kobolds(&w);
    assert_eq!(now.len(), before + 1, "{}", last(&w));
    let id = *now.iter().max().expect("the new one");
    let (s, c) = (w.state(), w.content());
    let kobold = &s.actors[&id];
    assert_eq!(kobold.pos.chebyshev(s.player().pos), 1);
    assert_eq!(stance_between(s, c, s.player(), kobold), Stance::Hostile);
    assert!(last(&w).contains("(dev)"), "{}", last(&w));
}

#[test]
fn summoned_creatures_stand_on_the_cell_named_and_round_it() {
    let mut w = world("arena");
    let player = w.state().player().pos;
    // A free floor cell a few steps from the player.
    let level = w.state().current();
    let at = (2..6)
        .flat_map(|d| {
            [
                Pos::new(player.x + d, player.y),
                Pos::new(player.x, player.y + d),
            ]
        })
        .find(|&p| {
            level.is_walkable(w.content(), p) && w.state().actor_at(&level.record.id, p).is_none()
        })
        .expect("a free cell near the player");
    let before = kobolds(&w);
    run(&mut w, &format!("summon:kobold@{},{}:3", at.x, at.y));
    let new: Vec<Pos> = (kobolds(&w).into_iter())
        .filter(|id| !before.contains(id))
        .map(|id| w.state().actors[&id].pos)
        .collect();
    assert_eq!(new.len(), 3, "{}", last(&w));
    assert!(new.contains(&at));
    assert!(new.iter().all(|p| p.chebyshev(at) <= 1), "{new:?}");
}

#[test]
fn summons_of_no_creature_or_off_the_level_are_refused() {
    let mut w = world("arena");
    let actors = w.state().actors.len();
    for summon in ["summon:no_such_creature", "summon:kobold@9999,5"] {
        let outcome = run(&mut w, summon);
        assert!(!outcome[0].took_turn, "{summon}");
        assert_eq!(w.state().actors.len(), actors, "{summon}");
    }
}

#[test]
fn a_run_with_summons_replays_without_divergence() {
    let mut w = world("arena");
    let mut replay = Replay::new(&w);
    let actions = "summon:kobold:2 wait*5 summon:kobold wait*5";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let replay = Replay::from_json(&replay.to_json()).expect("parses");
    let (again, divergence) = replay.play(w.content().clone()).expect("plays");
    assert!(divergence.is_none(), "{divergence:?}");
    assert_eq!(again.state_hash(), w.state_hash());
}
