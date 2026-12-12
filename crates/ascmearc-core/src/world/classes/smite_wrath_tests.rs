//! Holy wrath (`world/classes/smite.rs`;
//! the paladin design P4, #913).

use super::class_active_tests::{at_normal_speed, beside, reach, world};
use crate::action::parse_actions;
use crate::combat::{Blow, Strike};
use crate::replay::Replay;
use crate::test_support::{Rolled, builtin, draws, peek, rig_blow};
use crate::world::*;

const HIT: Blow = Blow {
    strike: Strike::Hit { critical: false },
    damage: 10,
    kind: None,
};

/// A foe beside the player, in their sight, with `hp` hit points, that fights back for nothing;
/// the player's Holy wrath is on.
fn foe(w: &mut World, creature: &str, hp: i32) -> ActorId {
    let id = beside(w, creature, hp);
    w.player_mut().hp = 100_000;
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
    wrath(w, true);
    id
}

/// The player's Holy wrath turned `on` or off, directly.
fn wrath(w: &mut World, on: bool) {
    let player = w.state.player;
    let status = w.content().status_id("holy_wrath").expect("the status");
    if on {
        w.afflict(player, status, 1, Some(player), &mut Vec::new());
    } else {
        w.player_mut().effects.remove(status);
    }
}

/// What Holy wrath adds to a blow that hit `target`, `n` times over.
fn wrath_on(w: &mut World, target: ActorId, n: usize) -> Vec<i32> {
    let player = w.state.player;
    (0..n)
        .map(|_| w.holy_wrathed(player, target, HIT).damage - HIT.damage)
        .collect()
}

/// Holy wrath's die (the player's talent's) rolled on the stream its next draw at `target`
/// would take (`smite/wrath/<target>`).
fn wrath_die(w: &World, target: ActorId) -> i32 {
    let mods = w.state.player().talent_mods(w.content());
    let dice = mods.faith.holy_wrath.expect("Holy wrath").dice;
    let label = format!("smite/wrath/{}", w.state.actors.key(target));
    dice.roll(&mut peek(w, &label)).max(0)
}

#[test]
fn holy_wrath_adds_its_die_to_a_hit_on_the_unholy() {
    let mut w = world("paladin");
    reach(&mut w, 40);
    let draugr = foe(&mut w, "draugr", 500);
    assert!(w.content().unholy(w.state.actors[&draugr].creature));
    let die = wrath_die(&w, draugr);
    assert_eq!(wrath_on(&mut w, draugr, 1), [die]);
}

/// A paladin of `level` beside a goblin (no unholy thing).
fn at_a_goblin(level: u8) -> (World, ActorId) {
    let mut w = world("paladin");
    reach(&mut w, level);
    let goblin = foe(&mut w, "goblin", 500);
    assert!(!w.content().unholy(w.state.actors[&goblin].creature));
    (w, goblin)
}

#[test]
fn holy_wrath_adds_nothing_while_it_is_off() {
    let mut w = world("paladin");
    reach(&mut w, 40);
    let draugr = foe(&mut w, "draugr", 500);
    wrath(&mut w, false);
    assert_eq!(wrath_on(&mut w, draugr, 1), [0]);
}

#[test]
fn holy_wrath_adds_nothing_to_a_hit_on_another_foe() {
    let (mut w, goblin) = at_a_goblin(40);
    assert_eq!(wrath_on(&mut w, goblin, 1), [0]);
}

#[test]
fn holy_wrath_draws_nothing_where_it_does_not_fall() {
    let (mut w, goblin) = at_a_goblin(40);
    let rng = draws(&w);
    wrath_on(&mut w, goblin, 1);
    assert_eq!(draws(&w), rng);
}

#[test]
fn holy_wrath_asks_a_hit_and_is_resisted() {
    let mut w = world("paladin");
    reach(&mut w, 40);
    let player = w.state.player;
    let draugr = foe(&mut w, "draugr", 500);
    // A miss: nothing, and no draw.
    let rng = draws(&w);
    let missed = Blow::missed(None);
    assert_eq!(w.holy_wrathed(player, draugr, missed), missed);
    assert_eq!(draws(&w), rng);
    // A blow soaked to nothing still carries it: it is never soaked.
    let soaked = Blow { damage: 0, ..HIT };
    assert!(w.holy_wrathed(player, draugr, soaked).damage >= 1);
    // Of the blow's kind, resisted: a type immune to its kind takes none of it.
    let poison = w.content().damage_type_id("poison").expect("poison");
    let blow = Blow {
        kind: Some(poison),
        ..HIT
    };
    assert_eq!(w.holy_wrathed(player, draugr, blow).damage, HIT.damage);
    // Nobody else has it: the draugr's own blow on the player adds nothing.
    assert_eq!(w.holy_wrathed(draugr, player, HIT), HIT);
}

#[test]
fn a_blow_at_the_unholy_carries_it_through_resolve() {
    let mut w = world("paladin");
    reach(&mut w, 40);
    at_normal_speed(&mut w);
    let player = w.state.player;
    let draugr = foe(&mut w, "draugr", 100_000);
    rig_blow(&mut w, (player, draugr), Rolled::Hit);
    let profile = w.state.player().melee(w.content());
    let kind = (
        crate::action::AttackKind::Melee,
        None,
        AttackSkills::default(),
    );
    // The same draws with the talent and without: the difference is the die.
    let mut without = World::from_state(w.content().clone(), (*w.state).clone()).expect("restores");
    without.player_mut().rare_mut().talents.forget("holy_wrath");
    let die = wrath_die(&w, draugr);
    let mut events = Vec::new();
    let plain = (without.resolve(
        player,
        draugr,
        kind,
        Some(profile.clone()),
        false,
        &mut events,
    ))
    .expect("a blow");
    let blow =
        (w.resolve(player, draugr, kind, Some(profile), false, &mut events)).expect("a blow");
    assert!(blow.strike.is_hit());
    assert_eq!(blow.damage - plain.damage, die);
}

#[test]
fn a_replay_of_the_wrath_verifies() {
    let content = builtin();
    let spec: crate::character::CharacterSpec = "human,male,paladin".parse().expect("spec");
    let mut w = World::start_run(content.clone(), "arena", Some(7), Some(&spec), None, true)
        .expect("world");
    let mut replay = Replay::new(&w);
    let actions = "profess:mynster piety:2000 xp:90000000 levelup:auto use:holy_wrath use:smite:E move:E \
         use:smite:E wait*3 use:holy_wrath";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert!(w.state.player().rare().talents.has("holy_wrath"));
    Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content)
        .expect("the replay verifies");
}

#[test]
fn holy_wrath_falls_only_for_the_good() {
    let mut w = world("paladin");
    reach(&mut w, 40);
    w.player_mut().rare_mut().faith = None;
    let draugr = foe(&mut w, "draugr", 5000);
    let (turn, key) = (w.state.turn, w.state.actors[&draugr].key);
    w.player_mut().noticed.insert(key, turn);
    for (score, good) in [(1, true), (0, false), (-1, false)] {
        w.player_mut().rare_mut().alignment = Some(crate::alignment::Score::new(score));
        let wrath = wrath_on(&mut w, draugr, 10);
        assert_eq!(wrath.iter().all(|d| *d > 0), good, "{score}: {wrath:?}");
        assert_eq!(wrath.iter().all(|d| *d == 0), !good, "{score}: {wrath:?}");
    }
}
