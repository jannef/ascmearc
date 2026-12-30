//! Survival's Mark (`world/skills/mark.rs`, `data/rules/mark.toml`): offered from the
//! rules' `from`; a marked foe's bonus to hit and damage, the player's and, from the `allies`
//! rung of Handle animal, their allies'; the oldest mark ending past the count; the cost by
//! Survival; Fēolaga's arrow marking for nothing.

use crate::ability::Ability;
use crate::action::AttackKind;
use crate::combat::{Blow, Profile, Strike};
use crate::content::{BASE_TURN, MarkingRules, price};
use crate::geom::Pos;
use crate::test_support::{
    Noticed, refuses, rig_training, run, scene, skill_marks, spawn_at, trained, wear,
};
use crate::world::*;

/// Where the foe stands, in the player's sight.
const THERE: Pos = Pos::new(4, 1);
/// Another cell in sight.
const BELOW: Pos = Pos::new(4, 2);
/// A cell the player does not see.
const SHUT_OFF: Pos = Pos::new(8, 1);

/// A kitted human ranger in a hall, their companion beside them, Survival at `survival`; holding
/// Fēolaga when `bow`.
fn ranger(survival: u8, bow: bool) -> World {
    let mut w = scene("##########\n#@.....#.#\n#......#.#\n##########")
        .character("human,ranger")
        .kit()
        .world();
    trained(&mut w, "survival", Some(survival));
    if bow {
        let (player, content) = (w.state.player, w.content().clone());
        crate::test_support::outfit(&mut w, player, []);
        let feolaga = content.unique("feolaga").expect("Fēolaga").stack.clone();
        wear(&mut w, player, feolaga);
    }
    w
}

fn rules(w: &World) -> MarkingRules {
    w.content().mark().clone()
}

/// A kobold at `p`, with hit points to spare, noticed.
fn kobold_at(w: &mut World, p: Pos) -> ActorId {
    spawn_at(w, "kobold", p, 100_000, Noticed::ByPlayer)
}

fn marked(w: &World, id: ActorId) -> bool {
    w.state.actors[&id].effects.has(rules(w).status)
}

/// The player marks the creature at `at`.
fn mark(w: &mut World, at: Pos) -> Spent {
    w.mark(at, &mut Vec::new())
}

fn base() -> Profile {
    Profile::melee(
        &crate::combat::Attack::unarmed(None),
        &crate::stats::Stats::default(),
    )
}

/// What the mark adds to `attacker`'s attack at `target`: (to hit, damage).
fn bonus(w: &World, attacker: ActorId, target: ActorId) -> (i32, i32) {
    let p = w.marked_blow(attacker, target, base());
    (p.to_hit - base().to_hit, p.bonus - base().bonus)
}

#[test]
fn marking_at_the_least_survival_gives_the_bonus_to_hit_and_damage() {
    let mut w = ranger(30, false);
    let foe = kobold_at(&mut w, THERE);
    let player = w.state.player;
    assert_eq!(bonus(&w, player, foe), (0, 0), "unmarked");
    assert!(matches!(mark(&mut w, THERE), Spent::Turn(_)));
    let b = rules(&w).bonus_at(30);
    assert!(b > 0);
    assert_eq!(bonus(&w, player, foe), (b, b));
}

#[test]
fn below_the_least_survival_it_is_not_offered() {
    let mut w = ranger(0, false);
    let from = u8::try_from(rules(&w).from).expect("a skill's value");
    for (survival, had) in [(from - 1, false), (from, true)] {
        trained(&mut w, "survival", Some(survival));
        let player = w.state.player();
        assert_eq!(Ability::Mark.had_by(player, w.content()), had, "{survival}");
    }
}

#[test]
fn an_allys_attack_gets_the_bonus_only_from_the_handle_animal_rung() {
    let mut w = ranger(30, false);
    let (_, from) = rules(&w).allies;
    let pet = w.companion().expect("a companion");
    let foe = kobold_at(&mut w, THERE);
    mark(&mut w, THERE);
    let from = u8::try_from(from).expect("a skill's value");
    trained(&mut w, "handle_animal", Some(from - 1));
    assert_eq!(bonus(&w, pet, foe), (0, 0));
    trained(&mut w, "handle_animal", Some(from));
    let b = rules(&w).bonus_at(30);
    assert_eq!(bonus(&w, pet, foe), (b, b));
}

#[test]
fn a_mark_past_the_count_ends_the_oldest() {
    let mut w = ranger(30, false);
    assert_eq!(w.marks_held(), 1);
    let first = kobold_at(&mut w, THERE);
    let second = kobold_at(&mut w, BELOW);
    mark(&mut w, THERE);
    mark(&mut w, BELOW);
    assert!(!marked(&w, first), "the oldest ended");
    assert!(marked(&w, second));
    assert_eq!(w.state.marks, [second]);
}

#[test]
fn the_cost_falls_with_survival() {
    let price_at = |survival| {
        let mut w = ranger(survival, false);
        kobold_at(&mut w, THERE);
        let spent = mark(&mut w, THERE);
        let player = w.state.player;
        let cost = rules(&w).cost_at(survival.into());
        assert_eq!(
            spent,
            Spent::Turn(w.burdened(player, price(cost, BASE_TURN)))
        );
        spent
    };
    let (low, high) = (price_at(30), price_at(90));
    let (Spent::Turn(low), Spent::Turn(high)) = (low, high) else {
        panic!("both take time");
    };
    assert!(high < low, "{high} < {low}");
}

#[test]
fn feolagas_hit_marks_for_nothing() {
    // Below Mark's least Survival, Fēolaga's arrow marks all the same, taking no time.
    let mut w = ranger(0, true);
    let foe = kobold_at(&mut w, THERE);
    let (time, energy) = (w.state.time, w.state.player().energy);
    let hit = Blow {
        strike: Strike::Hit { critical: false },
        damage: 1,
        kind: None,
        ..Blow::missed(None)
    };
    let player = w.state.player;
    w.mark_struck(
        (player, foe),
        AttackKind::Ranged,
        Some(hit),
        &mut Vec::new(),
    );
    assert!(marked(&w, foe));
    assert_eq!((w.state.time, w.state.player().energy), (time, energy));
}

#[test]
fn feolaga_adds_its_extra_marks_to_the_count() {
    let with = ranger(30, true);
    let without = ranger(30, false);
    assert!(with.marks_held() > without.marks_held());
}

#[test]
fn a_mark_shows_on_a_creature_the_player_sees() {
    let mut w = ranger(30, false);
    let foe = kobold_at(&mut w, THERE);
    mark(&mut w, THERE);
    w.perceive(&mut Vec::new());
    let status = rules(&w).status;
    assert!(w.perception().effects_of(foe).any(|s| s == status));
}

#[test]
fn leaving_the_level_ends_every_mark() {
    let mut w = ranger(30, false);
    let foe = kobold_at(&mut w, THERE);
    mark(&mut w, THERE);
    w.travel("depths:1", None).expect("down");
    assert!(!marked(&w, foe));
    assert!(w.state.marks.is_empty());
}

#[test]
fn feolagas_mark_on_an_unseen_creature_is_silent() {
    let mut w = ranger(0, true);
    let foe = kobold_at(&mut w, SHUT_OFF);
    assert!(!w.perception.sees_actors_at(SHUT_OFF));
    let hit = Blow {
        strike: Strike::Hit { critical: false },
        damage: 1,
        kind: None,
        ..Blow::missed(None)
    };
    let player = w.state.player;
    w.mark_struck(
        (player, foe),
        AttackKind::Ranged,
        Some(hit),
        &mut Vec::new(),
    );
    assert!(marked(&w, foe), "marked all the same");
    assert!(w.action.news.is_empty(), "{:?}", w.action.news);
}

#[test]
fn mark_is_refused_untrained_and_at_no_foe_or_one_marked_already() {
    let mut w = ranger(0, false);
    let foe = kobold_at(&mut w, THERE);
    let there = format!("mark:{},{}", THERE.x, THERE.y);
    refuses(
        &mut w,
        &there,
        "You do not know how to mark a foe for the hunt.",
    );
    trained(&mut w, "survival", Some(30));
    refuses(&mut w, "mark:4,2", "You see no one there to mark.");
    kobold_at(&mut w, SHUT_OFF);
    refuses(&mut w, "mark:8,1", "You see no one there to mark.");
    let peaceful = w.content().factions().id("peaceful");
    let mut friend = w.clone();
    let them = friend.state.actors.get_mut(&foe).expect("there");
    them.rare_mut().faction_override = peaceful;
    refuses(&mut friend, &there, "The kobold is no foe of yours.");
    mark(&mut w, THERE);
    refuses(&mut w, &there, "The kobold is marked already.");
}

#[test]
fn the_mark_action_takes_time_and_trains_survival() {
    let mut w = ranger(30, false);
    let foe = kobold_at(&mut w, THERE);
    let act = |w: &mut World| run(w, "mark:4,1");
    rig_training(&mut w, |w| drop(act(w)), |d| d == 0);
    assert!(act(&mut w)[0].took_turn);
    assert!(marked(&w, foe));
    assert!(skill_marks(&w, "survival") > Some(0));
}
