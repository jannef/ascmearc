//! Holy wrath, Banishing smite, and Avatar's wrath (`world/classes/smite.rs`;
//! the paladin design P4, #913).

use super::class_active_tests::{at_normal_speed, beside, reach, world};
use super::smite::SmiteMode;
use crate::ability::Ability;
use crate::action::{Action, parse_actions};
use crate::combat::{Blow, Strike};
use crate::content::{ClassActive, ResourceId};
use crate::replay::Replay;
use crate::test_support::{Rolled, draws, peek, rig_blow};
use crate::test_support::{builtin, last, run};
use crate::world::*;

const HIT: Blow = Blow {
    strike: Strike::Hit { critical: false },
    damage: 10,
    kind: None,
};

fn zeal(w: &World) -> ResourceId {
    w.content().resource_id("stamina").expect("stamina")
}

fn held(w: &World) -> Option<u16> {
    w.state.player().resources.get(zeal(w)).map(|p| p.value)
}

fn set(w: &mut World, value: u16) {
    let id = zeal(w);
    w.player_mut().resources.set(id, value);
}

/// A foe beside the player, in their sight, with `hp` hit points, that fights back for nothing.
fn foe(w: &mut World, creature: &str, hp: i32) -> ActorId {
    let id = beside(w, creature, hp);
    w.player_mut().hp = 100_000;
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
    id
}

/// What Holy wrath adds to a blow that hit `target`, `n` times over.
fn wrath_on(w: &mut World, target: ActorId, n: usize) -> Vec<i32> {
    let player = w.state.player;
    (0..n)
        .map(|_| w.holy_wrathed(player, target, HIT).damage - HIT.damage)
        .collect()
}

#[test]
fn the_paladin_gains_holy_wrath_at_40_and_banishing_at_50() {
    let mut w = world("paladin");
    let holds = |w: &World| {
        let mods = w.state.player().talent_mods(w.content());
        let banish = mods.has_active(ClassActive::BanishingSmite);
        (mods.faith.holy_wrath.is_some(), banish)
    };
    reach(&mut w, 39);
    assert_eq!(holds(&w), (false, false));
    reach(&mut w, 40);
    assert_eq!(holds(&w), (true, false));
    reach(&mut w, 49);
    assert_eq!(holds(&w), (true, false));
    reach(&mut w, 50);
    assert_eq!(holds(&w), (true, true));
    let rows: Vec<_> = (w.perception().abilities().into_iter())
        .map(|a| a.ability)
        .collect();
    assert!(
        rows.contains(&Ability::Class(ClassActive::BanishingSmite)),
        "a menu row"
    );
    let action = &parse_actions("use:banishing_smite:E").expect("parses")[0];
    assert!(matches!(action, Action::Use(a, Some(_)) if *a == ClassActive::BanishingSmite));
    assert_eq!(action.to_string(), "use:banishing_smite:E");
}

/// Holy wrath's die (the player's talent's) rolled on the stream its next draw at `target`
/// would take (`smite/wrath/<target>`).
fn wrath_die(w: &World, target: ActorId) -> i32 {
    let mods = w.state.player().talent_mods(w.content());
    let dice = mods.faith.holy_wrath.expect("Holy wrath");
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
fn with_avatar_holy_wrath_falls_on_every_foe() {
    let (mut w, goblin) = at_a_goblin(60);
    let die = wrath_die(&w, goblin);
    assert_eq!(wrath_on(&mut w, goblin, 1), [die]);
}

#[test]
fn avatar_alone_is_no_wrath() {
    let (mut w, goblin) = at_a_goblin(60);
    w.player_mut().talents.forget("holy_wrath");
    assert_eq!(wrath_on(&mut w, goblin, 1), [0]);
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
    without.player_mut().talents.forget("holy_wrath");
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

/// A level-50 paladin with six zeal beside an imp of 100 000 hit points they summoned, which
/// does not fade from sight (`unseen.rs`); a Banishing smite at it whose blow is rigged to come
/// to `rolled`. The world after, the imp, what was said, and the experience before.
fn banishing_the_summoned(rolled: Rolled) -> (World, ActorId, Vec<String>, u32) {
    let mut w = world("paladin");
    reach(&mut w, 50);
    at_normal_speed(&mut w);
    let player = w.state.player;
    let imp = foe(&mut w, "imp", 100_000);
    let content = w.content.clone();
    let spent = content.status_id("invisibility").expect("the cooldown");
    let them = w.state.actors.get_mut(&imp).expect("the imp");
    them.summoner = Some(player);
    them.effects.add(spent, content.status(spent), 100, None);
    set(&mut w, 6);
    rig_blow(&mut w, (player, imp), rolled);
    let (xp, from) = (w.player_xp(), w.messages().len());
    run(&mut w, "use:banishing_smite:E");
    let said: Vec<_> = (w.messages().iter().skip(from))
        .map(|m| m.display())
        .collect();
    assert_eq!(said.first().map(String::as_str), Some("You smite!"));
    (w, imp, said, xp)
}

#[test]
fn a_banishing_smite_on_the_summoned_rolls_a_plain_smites_dice() {
    let mut w = world("paladin");
    reach(&mut w, 50);
    let imp = foe(&mut w, "imp", 100_000);
    let player = w.state.player;
    w.state.actors.get_mut(&imp).expect("the imp").summoner = Some(player);
    let plain = w.smite_profile(imp).expect("a smite");
    let banish = w.mode_profile(SmiteMode::Banishing, imp).expect("a smite");
    assert_eq!(plain.extra, banish.extra);
}

#[test]
fn a_banishing_smite_that_lands_unmakes_the_summoned_whatever_its_hit_points() {
    let (w, imp, _, _) = banishing_the_summoned(Rolled::Hit);
    assert!(!w.state.actors.contains_key(&imp));
}

#[test]
fn the_summoned_unmade_is_told() {
    let (_, _, said, _) = banishing_the_summoned(Rolled::Hit);
    assert!(said.iter().any(|l| l == "The imp is unmade!"), "{said:?}");
}

#[test]
fn the_summoned_unmade_pays_as_a_kill() {
    let (w, _, _, xp) = banishing_the_summoned(Rolled::Hit);
    assert!(w.player_xp() > xp);
}

#[test]
fn a_banishing_smite_that_misses_unmakes_nothing() {
    let (w, imp, said, _) = banishing_the_summoned(Rolled::Miss);
    assert!(w.state.actors.contains_key(&imp));
    assert!(!said.iter().any(|l| l.contains("unmade")), "{said:?}");
}

/// A level-50 paladin beside a draugr (an unholy thing) of 100 000 hit points.
fn at_a_draugr() -> (World, ActorId) {
    let mut w = world("paladin");
    reach(&mut w, 50);
    at_normal_speed(&mut w);
    let draugr = foe(&mut w, "draugr", 100_000);
    assert!(w.content().unholy(w.state.actors[&draugr].creature));
    (w, draugr)
}

#[test]
fn a_banishing_smite_rolls_twice_a_smites_dice_on_the_unholy() {
    let (w, draugr) = at_a_draugr();
    let plain = (w.smite_profile(draugr).expect("a smite").extra).expect("its dice");
    let twice = (w
        .mode_profile(SmiteMode::Banishing, draugr)
        .expect("a smite")
        .extra)
        .expect("its dice");
    assert_eq!(twice.count(), 2 * plain.count());
    assert_eq!(twice.sides(), plain.sides());
}

#[test]
fn a_banishing_smite_adds_its_bonus_once_and_the_weapons_damage_unchanged() {
    let (w, draugr) = at_a_draugr();
    let plain = w.smite_profile(draugr).expect("a smite");
    let twice = (w.mode_profile(SmiteMode::Banishing, draugr)).expect("a smite");
    assert_eq!(twice.bonus, plain.bonus);
    assert_eq!(twice.damage, plain.damage);
}

/// [`at_a_draugr`] with six zeal, a Banishing smite at it whose blow is rigged to land: the
/// world after, the draugr, and what was said.
fn banishing_the_unholy() -> (World, ActorId, Vec<String>) {
    let (mut w, draugr) = at_a_draugr();
    set(&mut w, 6);
    let player = w.state.player;
    rig_blow(&mut w, (player, draugr), Rolled::Hit);
    let from = w.messages().len();
    run(&mut w, "use:banishing_smite:E");
    let said = (w.messages().iter().skip(from))
        .map(|m| m.display())
        .collect();
    (w, draugr, said)
}

#[test]
fn a_banishing_smite_that_lands_on_the_unholy_is_told() {
    let (_, _, said) = banishing_the_unholy();
    assert!(
        said.iter()
            .any(|l| l == "The draugr reels under holy wrath!"),
        "{said:?}"
    );
}

#[test]
fn the_unholy_that_is_not_summoned_lives_through_a_banishing_smite() {
    let (w, draugr, _) = banishing_the_unholy();
    assert!(w.state.actors.contains_key(&draugr));
}

/// A level-50 paladin beside a goblin of 100 000 hit points (neither unholy nor summoned).
fn at_a_goblin_of_50() -> (World, ActorId) {
    let mut w = world("paladin");
    reach(&mut w, 50);
    at_normal_speed(&mut w);
    let goblin = foe(&mut w, "goblin", 100_000);
    (w, goblin)
}

#[test]
fn a_banishing_smite_on_any_other_foe_rolls_a_plain_smites_dice() {
    let (w, goblin) = at_a_goblin_of_50();
    let plain = w.smite_profile(goblin).expect("a smite");
    let banish = (w.mode_profile(SmiteMode::Banishing, goblin)).expect("a smite");
    assert_eq!(banish.extra, plain.extra);
}

#[test]
fn a_banishing_smite_on_any_other_foe_spends_its_zeal_all_the_same() {
    let (mut w, goblin) = at_a_goblin_of_50();
    set(&mut w, 6);
    let player = w.state.player;
    rig_blow(&mut w, (player, goblin), Rolled::Hit);
    run(&mut w, "use:banishing_smite:E");
    // Six spent; a hit and a minute's trickle may each build one back.
    assert!(held(&w) <= Some(3), "{:?}", held(&w));
}

#[test]
fn a_banishing_smite_on_any_other_foe_says_nothing_of_wrath() {
    let (mut w, goblin) = at_a_goblin_of_50();
    set(&mut w, 6);
    let player = w.state.player;
    rig_blow(&mut w, (player, goblin), Rolled::Hit);
    let from = w.messages().len();
    run(&mut w, "use:banishing_smite:E");
    let said: Vec<_> = (w.messages().iter().skip(from))
        .map(|m| m.display())
        .collect();
    assert!(
        !(said.iter()).any(|l| l.contains("unmade") || l.contains("reels")),
        "{said:?}"
    );
}

#[test]
fn a_banishing_smite_spends_nothing_when_refused() {
    let mut w = world("paladin");
    reach(&mut w, 50);
    at_normal_speed(&mut w);
    set(&mut w, 6);
    let turn = w.state.turn;
    run(&mut w, "use:banishing_smite:E");
    assert_eq!(last(&w), "There is nobody there to strike.");
    assert_eq!((w.state.turn, held(&w)), (turn, Some(6)));
    foe(&mut w, "kobold", 100_000);
    set(&mut w, 5);
    run(&mut w, "use:banishing_smite:E");
    assert_eq!(last(&w), "You are short of breath.");
    assert_eq!((w.state.turn, held(&w)), (turn, Some(5)));
    w.player_mut().alignment = Some(crate::alignment::Score::new(0));
    set(&mut w, 6);
    run(&mut w, "use:banishing_smite:E");
    assert_eq!(last(&w), "You have no such ability.");
    assert_eq!((w.state.turn, held(&w)), (turn, Some(6)));
}

#[test]
fn a_replay_of_the_wrath_verifies() {
    let content = builtin();
    let spec: crate::character::CharacterSpec = "human,male,paladin".parse().expect("spec");
    let mut w = World::start_run(content.clone(), "arena", Some(7), Some(&spec), None, true)
        .expect("world");
    let mut replay = Replay::new(&w);
    let actions = "profess:mynster xp:90000000 levelup:auto use:banishing_smite:E move:E use:banishing_smite:E wait*3";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert!(w.state.player().talents.has("banishing_smite"));
    Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content)
        .expect("the replay verifies");
}

#[test]
fn holy_wrath_and_retribution_fall_only_for_the_good() {
    let mut w = world("paladin");
    reach(&mut w, 40);
    w.player_mut().faith = None;
    let player = w.state.player;
    let draugr = foe(&mut w, "draugr", 5000);
    let (turn, key) = (w.state.turn, w.state.actors[&draugr].key.clone());
    w.player_mut().noticed.insert(key, turn);
    for (score, good) in [(1, true), (0, false), (-1, false)] {
        w.player_mut().alignment = Some(crate::alignment::Score::new(score));
        let wrath = wrath_on(&mut w, draugr, 10);
        assert_eq!(wrath.iter().all(|d| *d > 0), good, "{score}: {wrath:?}");
        assert_eq!(wrath.iter().all(|d| *d == 0), !good, "{score}: {wrath:?}");
        set(&mut w, 10);
        let mut events = Vec::new();
        let answered = w.retribution(draugr, player, true, &mut events);
        assert_eq!(answered.is_some(), good, "{score}: Retribution");
    }
}
