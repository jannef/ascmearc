//! Retribution (`world/classes/smite.rs::retribution`; the
//! paladin design P3, #912): a hostile's blow that lands is answered by the paladin's smite for
//! four zeal, never as well as a riposte, only for the good (its `side`), and deterministically.

use crate::action::AttackKind;
use crate::content::ResourceId;
use crate::rng::Rng;
use crate::test_support::{Rolled, blow_label, rig_each, spoken};
use crate::world::classes::class_active_tests::{beside, reach, world};
use crate::world::combat::free_blow::{Cue, Free};
use crate::world::*;

fn zeal(w: &World) -> ResourceId {
    w.content().resource_id("zeal").expect("zeal")
}

fn held(w: &World) -> u16 {
    (w.state.player().resources.get(zeal(w))).map_or(0, |p| p.value)
}

fn set(w: &mut World, value: u16) {
    let id = zeal(w);
    w.player_mut().resources.set(id, value);
}

/// A level-25 paladin with a kobold beside them (east) that does not die of a smite.
fn paladin_and_kobold() -> (World, ActorId) {
    let mut w = world("paladin");
    reach(&mut w, 25);
    assert!(w.state.player().talents.has("retribution"), "at 25");
    let kobold = beside(&mut w, "kobold", 5000);
    // The player has noticed it: its attacks never catch them unawares.
    let (turn, key) = (w.state.turn, w.state.actors[&kobold].key.clone());
    w.player_mut().noticed.insert(key, turn);
    (w, kobold)
}

/// The kobold's melee attack on the player: whether a blow of it hit, and whether the player
/// struck back.
fn attacked(w: &mut World, kobold: ActorId) -> (bool, bool) {
    let player = w.state.player;
    let hp = w.state.player().hp;
    let mut events = Vec::new();
    w.attack(kobold, player, AttackKind::Melee, &mut events);
    w.player_mut().hp = hp;
    let hit = events.iter().any(|e| {
        matches!(e, Event::Attacked { attacker, strike: Some(s), .. }
            if *attacker == kobold && s.is_hit())
    });
    let back = (events.iter())
        .any(|e| matches!(e, Event::Attacked { attacker, .. } if *attacker == player));
    (hit, back)
}

const ANSWER: &str = "You answer the blow with holy wrath!";

/// The kobold's blow at the paladin holding `zeal`, rigged to come to `kobold_rolls`, and the
/// paladin's answer, if any, to `smite_rolls`: whether a blow of the kobold's hit, and whether
/// the paladin struck back.
fn struck(
    w: &mut World,
    kobold: ActorId,
    zeal: u16,
    kobold_rolls: Rolled,
    smite_rolls: Rolled,
) -> (bool, bool) {
    set(w, zeal);
    w.news.clear();
    let player = w.state.player;
    let (blow, smite) = (blow_label(w, kobold, player), blow_label(w, player, kobold));
    rig_each(
        w,
        &[
            (&blow, &|rng: &mut Rng| kobold_rolls.rolls(rng)),
            (&smite, &|rng: &mut Rng| smite_rolls.rolls(rng)),
        ],
    );
    attacked(w, kobold)
}

#[test]
fn a_hit_that_builds_the_fourth_point_is_answered() {
    let (mut w, kobold) = paladin_and_kobold();
    let (hit, back) = struck(&mut w, kobold, 3, Rolled::Hit, Rolled::Miss);
    assert!(hit, "rigged to hit");
    assert!(back);
}

#[test]
fn the_answer_is_said() {
    let (mut w, kobold) = paladin_and_kobold();
    struck(&mut w, kobold, 3, Rolled::Hit, Rolled::Miss);
    assert!(
        spoken(&w, &w.news).iter().any(|n| n == ANSWER),
        "{:?}",
        w.news
    );
}

#[test]
fn the_answer_spends_four_zeal() {
    let (mut w, kobold) = paladin_and_kobold();
    // A smite that misses builds nothing back.
    struck(&mut w, kobold, 3, Rolled::Hit, Rolled::Miss);
    assert_eq!(held(&w), 0);
}

#[test]
fn a_hit_that_leaves_three_zeal_is_not_answered() {
    let (mut w, kobold) = paladin_and_kobold();
    let (hit, back) = struck(&mut w, kobold, 2, Rolled::Hit, Rolled::Miss);
    assert!(hit, "rigged to hit");
    assert!(!back);
}

#[test]
fn a_hit_too_short_to_answer_keeps_the_point_it_built() {
    let (mut w, kobold) = paladin_and_kobold();
    struck(&mut w, kobold, 2, Rolled::Hit, Rolled::Miss);
    assert_eq!(held(&w), 3);
}

#[test]
fn a_miss_is_never_answered() {
    let (mut w, kobold) = paladin_and_kobold();
    let (hit, back) = struck(&mut w, kobold, 3, Rolled::Miss, Rolled::Miss);
    assert!(!hit, "rigged to miss");
    assert!(!back);
}

#[test]
fn a_miss_builds_no_zeal() {
    let (mut w, kobold) = paladin_and_kobold();
    struck(&mut w, kobold, 3, Rolled::Miss, Rolled::Miss);
    assert_eq!(held(&w), 3);
}

#[test]
fn one_free_blow_an_attack_retribution_before_the_riposte() {
    let (mut w, kobold) = paladin_and_kobold();
    let player = w.state.player;
    w.player_mut().free_blows.riposte = true;
    set(&mut w, 10);
    let mut events = Vec::new();
    // A parried blow and one that hit: Retribution's smite alone.
    let both = Cue::Attacked {
        parried: true,
        hit: true,
    };
    let blow = w.second_blow(kobold, player, both, &mut events);
    assert_eq!(blow.map(|b| b.kind), Some(Free::Retribution));
    assert_eq!(held(&w), 6, "four spent");
    // Parried and nothing hit: the riposte, nothing spent.
    let parried = Cue::Attacked {
        parried: true,
        hit: false,
    };
    let blow = w.second_blow(kobold, player, parried, &mut events);
    assert_eq!(blow.map(|b| b.kind), Some(Free::Riposte));
    assert_eq!(held(&w), 6);
    // Short of zeal, a parried hit is riposted instead.
    set(&mut w, 3);
    let blow = w.second_blow(kobold, player, both, &mut events);
    assert_eq!(blow.map(|b| b.kind), Some(Free::Riposte));
    assert_eq!(held(&w), 3);
}

#[test]
fn not_for_a_neutral_paladin_and_not_said() {
    let (mut w, kobold) = paladin_and_kobold();
    let player = w.state.player;
    w.player_mut().alignment = Some(crate::alignment::Score::new(0));
    set(&mut w, 10);
    w.news.clear();
    let hit = Cue::Attacked {
        parried: false,
        hit: true,
    };
    let mut events = Vec::new();
    assert!(w.second_blow(kobold, player, hit, &mut events).is_none());
    assert_eq!(held(&w), 10, "nothing spent");
    assert!(w.news.is_empty() && events.is_empty(), "no line");
    // Good again, it answers.
    w.player_mut().alignment = Some(crate::alignment::Score::new(200));
    let blow = w.second_blow(kobold, player, hit, &mut events);
    assert_eq!(blow.map(|b| b.kind), Some(Free::Retribution));
}

#[test]
fn creatures_and_those_without_it_never_retribute() {
    let (mut w, kobold) = paladin_and_kobold();
    let player = w.state.player;
    set(&mut w, 10);
    let hit = Cue::Attacked {
        parried: false,
        hit: true,
    };
    let mut events = Vec::new();
    // The kobold struck by the player: creatures hold no zeal and no Retribution.
    assert!(w.second_blow(player, kobold, hit, &mut events).is_none());
    // Stunned, the paladin strikes nothing out of their turn, as a riposte.
    let stunned = w.content().status_id("stunned").expect("stunned");
    w.afflict(player, stunned, 1, None, &mut events);
    assert!(w.second_blow(kobold, player, hit, &mut events).is_none());
    assert_eq!(held(&w), 10);
    // A paladin below 25 has it not.
    let mut young = world("paladin");
    let kobold = beside(&mut young, "kobold", 5000);
    set(&mut young, 10);
    let player = young.state.player;
    assert!(
        young
            .second_blow(kobold, player, hit, &mut events)
            .is_none()
    );
    assert_eq!(held(&young), 10);
}

#[test]
fn the_answering_blows_draw_the_same_every_time() {
    let (mut w, kobold) = paladin_and_kobold();
    let (mut again, other) = paladin_and_kobold();
    assert_eq!(kobold, other);
    for _ in 0..40 {
        set(&mut w, 8);
        set(&mut again, 8);
        assert_eq!(attacked(&mut w, kobold), attacked(&mut again, kobold));
    }
    assert_eq!(w.state_hash(), again.state_hash());
}
