//! The frenzy stance: rage puts a berserker in it and holds them
//! there, every end of the rage leaves them aggressive, and nothing else ever gives it.

use crate::content::CombatStance::{self, *};
use crate::test_support::{held, last, replays_and_saves, run, scene, status, times_said};
use crate::world::classes::class_active_tests::world;
use crate::world::*;

fn stance(w: &World) -> CombatStance {
    w.perception().own_stance()
}

fn raging(w: &World) -> bool {
    let raging = w.content().status_id("raging").expect("raging");
    w.state.player().effects.has(raging)
}

#[test]
fn rage_forces_the_frenzy_stance_from_every_other() {
    for from in CombatStance::CHOSEN {
        let mut w = world("berserker");
        run(&mut w, &format!("stance:{from}"));
        assert_eq!(stance(&w), from);
        run(&mut w, "use:rage");
        assert!(raging(&w));
        assert_eq!(stance(&w), Frenzy, "from {from}");
        assert_eq!(w.state.player().stance, Frenzy);
    }
    // The dev grant starts Raging too, and with it the stance.
    let mut w = world("berserker");
    run(&mut w, "stance:coward resource:rage");
    assert_eq!(stance(&w), Frenzy);
}

#[test]
fn rage_holds_the_stance_and_nothing_else_gives_it() {
    let mut w = world("berserker");
    // Never chosen: refused, no time, with a line.
    let out = w.apply(&Action::SetStance(Frenzy.to_string()));
    assert!(!out.took_turn && out.elapsed.is_zero());
    assert_eq!(last(&w), "Only rage brings the frenzy.");
    assert_eq!(stance(&w), Neutral);
    run(&mut w, "use:rage");
    let told = w.messages().len();
    for to in CombatStance::ALL {
        let out = w.apply(&Action::SetStance(to.to_string()));
        assert!(!out.took_turn && out.elapsed.is_zero(), "{to}");
        assert!(last(&w).starts_with("Your rage holds you in the frenzy."));
        assert_eq!(stance(&w), Frenzy);
    }
    assert!(w.messages().len() > told);
    // The keys step nowhere from it.
    assert_eq!(Frenzy.more_aggressive(), Frenzy);
    assert_eq!(Frenzy.more_defensive(), Frenzy);
}

#[test]
fn only_ones_own_rage_brings_the_frenzy() {
    // A warrior granted rage (the dev grant: Raging with it) holds no Rage.
    let mut w = world("warrior");
    run(&mut w, "stance:defensive resource:rage");
    assert!(raging(&w));
    assert_eq!(stance(&w), Defensive);
    run(&mut w, "stance:aggressive");
    assert_eq!(stance(&w), Aggressive, "not held");
    run(&mut w, "stance:frenzy");
    assert_eq!(stance(&w), Aggressive);
    // A creature that suffers Raging stays neutral.
    let raging_id = w.content().status_id("raging").expect("raging");
    let other = (w.state.actors.keys())
        .copied()
        .find(|&id| id != w.state.player)
        .expect("a creature in the showcase");
    w.afflict(other, raging_id, 1, None, &mut Vec::new());
    assert_eq!(w.state.actors[&other].stance, Neutral);
}

#[test]
fn every_end_of_the_rage_leaves_the_berserker_aggressive() {
    type End = fn(&mut World);
    let ends: [(&str, End); 4] = [
        ("run out", |w| {
            run(w, "wait*30");
        }),
        // The rage decays while resting too.
        ("rested through", |w| {
            run(w, "rest");
        }),
        // Cured, say (`World::ended`).
        ("Raging ended", |w| {
            let (player, raging) = (w.state.player, status(w, "raging"));
            let effect = *w.state.player().effects.get(raging).expect("raging");
            w.edit_player().effects.remove(raging);
            w.ended(player, &[effect], &mut Vec::new());
        }),
        // Unstoppable's cost, any spending.
        ("spent to nothing", |w| {
            let rage = w.content().resource_id("rage").expect("rage");
            let (player, all) = (w.state.player, held(w, "rage").expect("held"));
            assert!(w.spend_resource(player, rage, all, &mut Vec::new()));
        }),
    ];
    for (how, end) in ends {
        let mut w = world("berserker");
        run(&mut w, "stance:coward use:rage");
        end(&mut w);
        assert!(!raging(&w), "{how}");
        assert_eq!(
            stance(&w),
            Aggressive,
            "{how}: not the coward's from before"
        );
        run(&mut w, "stance:defensive");
        assert_eq!(stance(&w), Defensive, "{how}: free to choose again");
    }
}

#[test]
fn the_frenzy_hits_harder_and_more_often_and_guards_worse_than_the_aggressive() {
    let mut w = world("berserker");
    let content = w.content().clone();
    let (aggressive, frenzy) = (content.stance_def(Aggressive), content.stance_def(Frenzy));
    assert!(frenzy.to_hit > aggressive.to_hit);
    assert!(frenzy.damage > aggressive.damage);
    assert!(frenzy.dodge < aggressive.dodge);
    let player = w.state.player;
    let measure = |w: &mut World, s: CombatStance| {
        w.player_mut().stance = s;
        let profile = w.state.player().melee(&content);
        (profile.to_hit, profile.bonus, w.defence_of(player).total())
    };
    let (hit_a, damage_a, dv_a) = measure(&mut w, Aggressive);
    let (hit_b, damage_b, dv_b) = measure(&mut w, Frenzy);
    assert_eq!(hit_b - hit_a, frenzy.to_hit - aggressive.to_hit);
    assert_eq!(damage_b - damage_a, frenzy.damage - aggressive.damage);
    assert_eq!(dv_b - dv_a, frenzy.dodge - aggressive.dodge);
    // Wild guard halves the frenzy's Dodge penalty.
    w.player_takes("wild_guard", None);
    let (_, _, dv_wild) = measure(&mut w, Frenzy);
    assert_eq!(dv_wild - dv_b, -frenzy.dodge - (-frenzy.dodge) / 2);
}

/// Saved and loaded mid-rage too: after every action.
#[test]
fn rage_is_all_a_replay_needs() {
    let start = scene("#####\n#.@.#\n#####")
        .character("human,berserker")
        .kit();
    let (_, w) = replays_and_saves(
        start.world(),
        "stance:coward use:rage stance:neutral wait*20",
    );
    let line = "You fall back into an aggressive stance.";
    assert_eq!(times_said(&w, line), 1, "it raged");
    assert_eq!(stance(&w), Aggressive);
}

#[test]
fn a_creature_is_neutral_again_once_its_fight_is_over() {
    use crate::test_support::{Noticed, spawn_at};
    let mut w = scene("###########\n#.........#\n#####.#####\n#@........#\n###########").world();
    let orc = spawn_at(
        &mut w,
        "orc+berserker",
        Pos::new(9, 1),
        50,
        Noticed::ByPlayer,
    );
    let pool = w.content().resource_id("rage").expect("rage");
    w.grant_resource_with_status(orc, pool, Some(orc), &mut Vec::new());
    run(&mut w, "wait");
    let stance = |w: &World| w.state.actors[&orc].stance;
    assert_eq!(stance(&w), Frenzy, "the rage holds it");
    let left = (w.state.actors[&orc].held(w.content(), pool)).expect("held");
    w.spend_resource(orc, pool, left, &mut Vec::new());
    assert_eq!(stance(&w), Aggressive);
    run(&mut w, "wait");
    assert_eq!(stance(&w), Neutral);
}
