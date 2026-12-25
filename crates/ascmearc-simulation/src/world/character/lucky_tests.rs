//! The lucky days' gifts: the Phoenix rises once from the ashes,
//! the Firebird rises whole; the Iron Scourge cleaves and the Gate Warden strikes those who
//! leave, soaks more, and is less bowed by afflictions; the Deep One's melee hits hold a
//! creature fast until they miss it, strike another, or move. A character born on another day
//! has none of it.

use super::stars::RISEN;
use crate::action::AttackKind;
use crate::character::CharacterSpec;
use crate::combat::{Blow, Strike};
use crate::content::StatusId;
use crate::geom::{Dir, Pos};
use crate::stats::Stat;
use crate::test_support::{CONTENT as BUILTIN, last};
use crate::world::combat::fight::Harm;
use crate::world::test_actors::{Noticed, born_on, held, spawn_at};
use crate::world::turn::plan::Plan;
use crate::world::*;

/// A human warrior in the showcase (seed 7) born under the `element` `animal` on day `day`, every
/// score 14 and at full hit points.
fn born(element: &str, animal: &str, day: u32) -> World {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    born_on(&mut w, (element, animal), day);
    w
}

fn status(w: &World, id: &str) -> StatusId {
    w.content().status_id(id).expect("a status")
}

fn suffers(w: &World, who: ActorId, id: &str) -> bool {
    w.state.actors[&who].effects.has(status(w, id))
}

/// A free floor cell beside the player in direction `dir` or the next ones clockwise.
fn free_beside(w: &World, dir: Dir) -> Pos {
    let level = w.state.current();
    let me = w.player_pos();
    (0..8)
        .map(|i| Dir::ALL[(Dir::ALL.iter().position(|d| *d == dir).unwrap() + i) % 8])
        .map(|d| me.step(d))
        .find(|&p| {
            level
                .terrain
                .get(p)
                .is_some_and(|t| w.content().terrain(*t).walkable)
                && w.state.actor_at(level.id(), p).is_none()
        })
        .expect("a free cell beside the player")
}

/// A kobold (hostile to the player) placed at `at` on the player's level; its id.
fn foe_at(w: &mut World, at: Pos) -> ActorId {
    spawn_at(w, "kobold", at, 10, Noticed::ByPlayer)
}

/// A kobold placed on a free cell beside the player, `dir` or the next way clockwise.
fn foe_beside(w: &mut World, dir: Dir) -> ActorId {
    let at = free_beside(w, dir);
    foe_at(w, at)
}

fn hit() -> Blow {
    Blow {
        strike: Strike::Hit { critical: false },
        damage: 1,
        kind: None,
    }
}

#[test]
fn the_scourge_cleaves_and_the_gate_warden_strikes_soaks_and_is_less_bowed() {
    let scourge = born("metal", "manticore", 3);
    let mods = scourge.state.player().talent_mods(scourge.content());
    assert!(mods.offence.free_blows.cleave);
    let plain = born("metal", "manticore", 4);
    assert!(
        !plain
            .state
            .player()
            .talent_mods(plain.content())
            .offence
            .free_blows
            .cleave
    );

    let warden = born("earth", "barghest", 30);
    let mods = warden.state.player().talent_mods(warden.content());
    let other = born("earth", "barghest", 29);
    let before = other.state.player().talent_mods(other.content());
    assert!(mods.offence.free_blows.opportunist && !before.offence.free_blows.opportunist);
    let poisoned = status(&warden, "poisoned");
    assert_eq!(before.vigour.penalty(poisoned, Stat::Strength, -2), -2);
    assert_eq!(
        mods.vigour.penalty(poisoned, Stat::Strength, -2),
        -1,
        "halved"
    );
    assert_eq!(
        mods.vigour.penalty(poisoned, Stat::Strength, -1),
        0,
        "toward 0"
    );
    let soak = |w: &World| w.state.player().protection(&BUILTIN).against(None);
    assert_eq!(soak(&warden), soak(&other) + 1);
}

#[test]
fn the_firebird_rises_whole() {
    let mut w = born("fire", "phoenix", 10);
    let player = w.state.player;
    let kobold = foe_beside(&mut w, Dir::E);
    let mut events = Vec::new();
    w.afflict(player, status(&w, "poisoned"), 3, None, &mut events);
    w.afflict(player, status(&w, "bleeding"), 2, None, &mut events);
    let disease = w.content().disease_id("the_shakes").expect("a disease");
    w.infect(player, disease, None);
    assert!(!w.state.player().rare().diseases.is_empty());
    w.grant_resource_dev("rage", &mut events);
    let big = w.state.player().hp + 5;
    assert!(
        !w.hurt(player, big, Harm::Actor(kobold), &mut events),
        "rose"
    );
    let me = w.state.player();
    assert_eq!(me.hp, me.max_hp(), "whole");
    assert!(me.effects.is_empty(), "nothing left: {:?}", me.effects);
    assert!(me.rare().diseases.is_empty());
    assert_eq!(held(&w, "rage"), None, "the rage went with its status");
    assert!(!suffers(&w, player, "ashen"));
    assert!(w.state.progress.happened(RISEN), "and still once in a life");
}

/// The Deep One and a kobold beside them caught in their grip.
fn gripping() -> (World, ActorId) {
    let mut w = born("water", "kraken", 11);
    let kobold = foe_beside(&mut w, Dir::E);
    w.grip(
        w.state.player,
        kobold,
        AttackKind::Melee,
        &hit(),
        &mut Vec::new(),
    );
    assert!(suffers(&w, kobold, "held"));
    (w, kobold)
}

/// A direction that takes `id` out of the player's reach.
fn away(w: &World, id: ActorId) -> Dir {
    let at = w.state.actors[&id].pos;
    (Dir::ALL.into_iter())
        .find(|&d| at.step(d).chebyshev(w.player_pos()) > 1)
        .expect("a step away")
}

#[test]
fn the_deep_ones_hit_is_told_and_what_it_holds_attacks_rather_than_steps() {
    let (mut w, kobold) = gripping();
    w.say_news();
    assert_eq!(last(&w), "The kobold is caught in your grip.");
    let (at, away) = (w.state.actors[&kobold].pos, away(&w, kobold));
    let mut events = Vec::new();
    w.step(kobold, away, &mut events);
    assert_eq!(w.state.actors[&kobold].pos, at, "it did not step");
    let attack = Plan::Attack {
        target: w.state.player,
        kind: AttackKind::Melee,
    };
    assert_eq!(
        w.struggle_first(kobold, Plan::Step(away), &mut events),
        attack
    );
    // Free again, it does as it planned.
    w.let_go(w.state.player, None);
    let plan = w.struggle_first(kobold, Plan::Step(away), &mut events);
    assert_eq!(plan, Plan::Step(away));
}

#[test]
fn a_miss_up_close_lets_go_and_a_missed_shot_does_not() {
    for (kind, held) in [(AttackKind::Ranged, true), (AttackKind::Melee, false)] {
        let (mut w, kobold) = gripping();
        let miss = Blow::missed(None);
        w.grip(w.state.player, kobold, kind, &miss, &mut Vec::new());
        assert_eq!(suffers(&w, kobold, "held"), held, "{kind:?}");
    }
}

#[test]
fn striking_another_lets_go_of_the_first() {
    let (mut w, kobold) = gripping();
    let other = foe_beside(&mut w, Dir::W);
    w.grip(
        w.state.player,
        other,
        AttackKind::Melee,
        &hit(),
        &mut Vec::new(),
    );
    assert!(!suffers(&w, kobold, "held") && suffers(&w, other, "held"));
    // Letting go of all but one keeps that one.
    w.let_go(w.state.player, Some(other));
    assert!(suffers(&w, other, "held"));
}

#[test]
fn a_step_of_the_deep_ones_lets_go() {
    let (mut w, kobold) = gripping();
    let from = w.player_pos();
    let to = free_beside(&w, Dir::W);
    let dir = Dir::ALL.into_iter().find(|&d| from.step(d) == to);
    w.player_moves(dir.expect("beside"), &mut Vec::new());
    assert!(!suffers(&w, kobold, "held"));
}

#[test]
fn a_creatures_step_lets_go_as_the_players_does() {
    let mut w = born("water", "kraken", 12);
    let player = w.state.player;
    let kobold = foe_beside(&mut w, Dir::E);
    let from = w.state.actors[&kobold].pos;
    // A cell beside the player still: the end of its action would not loosen the hold.
    let dir = (Dir::ALL.into_iter())
        .find(|&d| {
            let (to, level) = (from.step(d), w.state.current());
            to.chebyshev(w.player_pos()) == 1
                && level.is_walkable(&BUILTIN, to)
                && w.state.actor_at(level.id(), to).is_none()
        })
        .expect("a step round the player");
    let me = w.state.actors.get_mut(&kobold).expect("the kobold");
    me.take_talent(&BUILTIN, "drowning_grip", None);
    w.grip(kobold, player, AttackKind::Melee, &hit(), &mut Vec::new());
    assert!(suffers(&w, player, "held"));
    w.carry_out(kobold, Plan::Step(dir), &mut Vec::new());
    assert_ne!(w.state.actors[&kobold].pos, from, "it stepped");
    assert!(!suffers(&w, player, "held"));
}

#[test]
fn the_dead_player_grips_no_one() {
    let mut w = born("water", "kraken", 11);
    let kobold = foe_beside(&mut w, Dir::E);
    let player = w.state.player;
    // Killed by what their own blow landed on: its barbs.
    assert!(w.hurt(player, 10_000, Harm::Barbs(w.state.player), &mut Vec::new()));
    let news = w.action.news.len();
    w.grip(player, kobold, AttackKind::Melee, &hit(), &mut Vec::new());
    assert!(!suffers(&w, kobold, "held"));
    assert_eq!(w.action.news.len(), news);
}

#[test]
fn without_the_grip_a_hit_holds_nothing() {
    let mut w = born("water", "kraken", 12);
    let player = w.state.player;
    let kobold = foe_beside(&mut w, Dir::E);
    w.grip(player, kobold, AttackKind::Melee, &hit(), &mut Vec::new());
    assert!(!suffers(&w, kobold, "held"));
}
