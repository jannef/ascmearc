//! The lucky days' gifts: the Phoenix rises once from the ashes,
//! the Firebird rises whole; the Iron Scourge cleaves and the Gate Warden strikes those who
//! leave, soaks more, and is less bowed by afflictions; the Deep One's melee hits hold a
//! creature fast until they miss it, strike another, or move. A character born on another day
//! has none of it.

use super::stars::RISEN;
use crate::action::AttackKind;
use crate::character::CharacterSpec;
use crate::combat::{Blow, Strike};
use crate::content::{Sign, StatusId};
use crate::geom::{Dir, Pos};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{CONTENT as BUILTIN, last};
use crate::world::combat::fight::Harm;
use crate::world::test_actors::held;
use crate::world::*;

/// A human warrior in the showcase (seed 7) born under the `element` `animal` on day `day`, every
/// score 14 and at full hit points.
fn born(element: &str, animal: &str, day: u32) -> World {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    w.state.character.as_mut().expect("a character").born.day = day;
    crate::test_support::born_under(
        &mut w,
        Some(Sign {
            animal: animal.into(),
            element: element.into(),
        }),
    );
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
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
                && w.state.actor_at(&level.record.id, p).is_none()
        })
        .expect("a free cell beside the player")
}

/// A kobold (hostile to the player) placed at `at` on the player's level; its id.
fn foe_at(w: &mut World, at: Pos) -> ActorId {
    let content = w.content().clone();
    let template = (w.state.actors.values())
        .find(|a| a.id != w.state.player)
        .cloned()
        .expect("a creature in the showcase");
    let id = ActorId(w.state.next_actor_id);
    w.state.next_actor_id += 1;
    let creature = content.creature_id("kobold").expect("kobolds");
    let def = content.creature(creature);
    let mut actor = Actor {
        id,
        key: format!("test/{}", id.0).into(),
        pos: at,
        patrol: None,
        hp: 10,
        level: w.state.current_level.as_str().into(),
        rare: crate::world::Rare {
            npc: None,
            inputs: crate::world::Locked::new(crate::world::RareInputs {
                ..(*template.rare().inputs).clone()
            }),
            ..template.rare().clone()
        }
        .boxed(),
        inputs: crate::world::Locked::new(crate::world::Inputs {
            creature,
            effects: Default::default(),
            stats: def.stats,
            hp_base: 10,
            ..(*template.inputs).clone()
        }),
        ..template
    };
    actor.rebuild(&w.content);
    w.state.actors.insert(id, actor);
    id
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
fn each_lucky_day_grants_its_gift_and_another_day_none() {
    let gift = |element: &str, animal: &str, day: u32| {
        let w = born(element, animal, day);
        w.state
            .player()
            .rare()
            .talents
            .iter()
            .map(|t| t.id.clone())
            .collect::<Vec<_>>()
    };
    let cases = [
        ("metal", "manticore", 3, "scourge"),
        ("fire", "phoenix", 10, "reborn_whole"),
        ("water", "kraken", 11, "drowning_grip"),
        ("earth", "barghest", 30, "warden_of_the_gate"),
    ];
    for (element, animal, day, id) in cases {
        let held = gift(element, animal, day);
        assert!(held.iter().any(|t| t == id), "{animal}: {held:?}");
        assert!(!gift(element, animal, day - 1).iter().any(|t| t == id));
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
    let soak = |w: &World| w.state.player().protection(&BUILTIN, None).against(None);
    assert_eq!(soak(&warden), soak(&other) + 1);
}

#[test]
fn the_phoenix_rises_once_ashen_and_then_dies() {
    let mut w = born("fire", "phoenix", 2);
    let player = w.state.player;
    let kobold = foe_beside(&mut w, Dir::E);
    let mut events = Vec::new();
    let big = w.state.player().hp + 5;
    assert!(
        !w.hurt(player, big, Harm::Actor(kobold), &mut events),
        "rose"
    );
    assert!(w.death().is_none());
    assert!(w.state.progress.happened(RISEN));
    assert!(suffers(&w, player, "ashen"));
    let max = w.state.player().max_hp();
    // The talent's `hp_percent = 33` of the maximum, rounded down (a third only by chance of
    // the numbers: a maximum of 15 rises with 4).
    assert_eq!(w.state.player().hp, (max * 33 / 100).max(1));
    assert!(
        w.messages()
            .iter()
            .any(|m| m.display().contains("rise from your ashes"))
    );
    // Once in a life: the next death is the last.
    let big = w.state.player().hp + 5;
    assert!(
        w.hurt(player, big, Harm::Actor(kobold), &mut events),
        "dead"
    );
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

#[test]
fn the_deep_ones_hit_holds_until_a_miss_another_target_or_a_step() {
    let mut w = born("water", "kraken", 11);
    let player = w.state.player;
    let east = free_beside(&w, Dir::E);
    let kobold = foe_at(&mut w, east);
    w.perceive(&mut Vec::new());
    let mut events = Vec::new();
    w.grip(player, kobold, AttackKind::Melee, &hit(), &mut events);
    assert!(suffers(&w, kobold, "held"));
    w.say_news();
    assert_eq!(last(&w), "The kobold is caught in your grip.");
    // Held fast, it cannot step, and beside its holder it attacks instead.
    let away = Dir::ALL
        .into_iter()
        .find(|&d| east.step(d).chebyshev(w.player_pos()) > 1)
        .expect("a step away");
    let at = w.state.actors[&kobold].pos;
    w.creature_steps(kobold, away, &mut events);
    assert_eq!(w.state.actors[&kobold].pos, at, "it did not step");
    assert_eq!(
        w.struggle_first(
            kobold,
            crate::world::creatures::ai::Plan::Step(away),
            &mut events
        ),
        crate::world::creatures::ai::Plan::Attack {
            target: player,
            kind: AttackKind::Melee
        }
    );
    // A shot is no grip; a miss lets go.
    w.grip(
        player,
        kobold,
        AttackKind::Ranged,
        &Blow::missed(None),
        &mut events,
    );
    assert!(suffers(&w, kobold, "held"));
    w.grip(
        player,
        kobold,
        AttackKind::Melee,
        &Blow::missed(None),
        &mut events,
    );
    assert!(!suffers(&w, kobold, "held"));
    assert_eq!(
        w.struggle_first(
            kobold,
            crate::world::creatures::ai::Plan::Step(away),
            &mut events
        ),
        crate::world::creatures::ai::Plan::Step(away)
    );
    // Striking another lets go of the first.
    w.grip(player, kobold, AttackKind::Melee, &hit(), &mut events);
    let other = foe_beside(&mut w, Dir::W);
    w.grip(player, other, AttackKind::Melee, &hit(), &mut events);
    assert!(!suffers(&w, kobold, "held") && suffers(&w, other, "held"));
    // Moving lets go of everything.
    w.let_go(player, Some(other));
    assert!(suffers(&w, other, "held"));
    let dir = Dir::ALL
        .into_iter()
        .find(|&d| {
            let p = w.player_pos().step(d);
            let level = w.state.current();
            level
                .terrain
                .get(p)
                .is_some_and(|t| w.content().terrain(*t).walkable)
                && w.state.actor_at(&level.record.id, p).is_none()
        })
        .expect("somewhere to step");
    w.player_moves(dir, &mut events);
    assert!(!suffers(&w, other, "held"));
}

#[test]
fn the_dead_player_grips_no_one() {
    let mut w = born("water", "kraken", 11);
    let kobold = foe_beside(&mut w, Dir::E);
    let player = w.state.player;
    // Killed by what their own blow landed on: its barbs.
    assert!(w.hurt(player, 10_000, Harm::Barbs, &mut Vec::new()));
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
