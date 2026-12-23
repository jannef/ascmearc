//! Stealing in play: a stack lifted unnoticed (never what is worn or
//! wielded), empty pockets, a caught thief turned on, a robbed shopkeeper, the refusals, the
//! draws it makes, training, the abilities menu, saves, and replays.

use crate::ability::Ability;
use crate::geom::Dir;
use crate::skills::Effect;
use crate::stats::Stat;
use crate::test_support::{
    Scene, actor_at, builtin, carried, draws, gives, gold, last_text as last, refuses,
    replays_and_saves, rig_check, rig_contest, scene, shop, skill_marks, times_said_part,
};
use crate::world::*;

/// A lit den: the player between a gardener (west), who carries nothing, and a peaceful kobold
/// (east) with a short sword in hand and coins and apples in its pack.
fn den_level() -> Scene {
    scene("#########\n#.......#\n#.G@k...#\n#.......#\n#########")
        .legend('G', "creature = \"gardener\"")
        .legend(
            'k',
            "creature = \"kobold\", faction = \"peaceful\", carry = [\"short_sword\", \
\"copper_coin*7\", \"apple*2\"], wield = \"short_sword\"",
        )
}

const THIEF: &str = "human,thief";

/// `scene`'s player, a thief born under no sign, so a sign's gifts (talents granted on the run's
/// start) leave the theft's odds and takings as the tests rig them.
fn thief_in(scene: Scene) -> World {
    let mut w = scene.character(THIEF).world();
    crate::test_support::born_under(&mut w, None);
    w
}

fn den() -> World {
    thief_in(den_level())
}

fn said(w: &World, text: &str) -> bool {
    times_said_part(w, text) > 0
}

/// Rigs the contest of the player's next theft from `victim` (their Dexterity and Steal against
/// its Willpower) to go unnoticed at its edge, or to be noticed by one.
fn rig(w: &mut World, victim: ActorId, unnoticed: bool) {
    let (me, them) = (w.state.player(), &w.state.actors[&victim]);
    let hand = me.effective_stats().modifier(Stat::Dexterity)
        + me.skill_effect(w.content(), Effect::Steal);
    let will = them.effective_stats().modifier(Stat::Willpower);
    let label = format!("steal/{}", w.state.actors.key(victim));
    rig_contest(w, &label, hand, will, unnoticed);
}

fn names(w: &World, id: ActorId) -> Vec<String> {
    let content = w.content();
    (w.state.actors[&id].inventory.iter())
        .map(|s| content.object(s.object).id.clone())
        .collect()
}

#[test]
fn an_unnoticed_theft_takes_one_loose_stack_never_what_is_wielded() {
    let mut w = den();
    let kobold = actor_at(&w, 4, 2);
    rig(&mut w, kobold, true);
    let out = w.apply(&Action::Steal(Dir::E));
    assert!(out.took_turn && !out.elapsed.is_zero());
    // The sword stays in its hand; the coins or the apples are the player's now.
    let left = names(&w, kobold);
    assert_eq!((left.len(), left[0].as_str()), (2, "short_sword"));
    let k = &w.state.actors[&kobold];
    assert!(k.equipment().holds(0) && k.equipment().is_valid_for(&k.inventory, w.content()));
    let (apples, coins) = (carried(&w, "apple"), carried(&w, "copper_coin"));
    assert!([(2, 0), (0, 7)].contains(&(apples, coins)), "a whole stack");
    assert!(said(&w, "You steal ") && said(&w, " from the kobold."));
    // It noticed nothing: as peaceful as before.
    assert_eq!(w.stance(w.player_id(), kobold), Stance::Neutral);
    let faction = w.state.actors[&kobold].rare().faction_override;
    assert_eq!(faction, Some(peaceful(&w)));
}

fn peaceful(w: &World) -> crate::content::FactionId {
    w.content().factions().id("peaceful").expect("peaceful")
}

#[test]
fn empty_pockets_give_nothing_and_nobody_notices() {
    let mut w = den();
    let gardener = actor_at(&w, 2, 2);
    rig(&mut w, gardener, true);
    let out = w.apply(&Action::Steal(Dir::W));
    assert!(out.took_turn);
    assert_eq!(last(&w), "You find nothing to take from the gardener.");
    assert!(w.state.player().inventory.is_empty());
    assert_eq!(w.stance(w.player_id(), gardener), Stance::Neutral);
}

#[test]
fn a_caught_thief_is_turned_on_and_cannot_steal_from_them_again() {
    let mut w = den();
    let kobold = actor_at(&w, 4, 2);
    rig(&mut w, kobold, false);
    let out = w.apply(&Action::Steal(Dir::E));
    assert!(out.took_turn);
    assert!(said(
        &w,
        "The kobold catches you stealing and turns on you!"
    ));
    let caught = w.content().steal().caught.id();
    assert_eq!(
        w.state.actors[&kobold].rare().faction_override,
        Some(caught)
    );
    assert_eq!(w.stance(w.player_id(), kobold), Stance::Hostile);
    assert!(w.state.player().inventory.is_empty(), "nothing taken");
    // Caught: a deed that costs Presence marks.
    assert_eq!(w.state.player().rare().stat_marks[Stat::Presence], -20);
    assert_eq!(names(&w, kobold).len(), 3);
    // Now hostile, it lets no one near its pack: refused, no time.
    let hostile = "The kobold is hostile: it would never let you near enough.";
    refuses(&mut w, "steal:E", hostile);
}

/// The player's alignment score.
fn alignment(w: &World) -> i32 {
    w.state.player().rare().alignment.expect("a score").value()
}

#[test]
fn only_a_theft_that_took_something_is_a_deed_for_alignment() {
    let theft = builtin().alignment().shift.theft;
    assert!(theft < 0, "stealing is evil");
    // Unnoticed, with something to take: the theft deed's worth, once.
    let mut w = den();
    let kobold = actor_at(&w, 4, 2);
    rig(&mut w, kobold, true);
    let before = alignment(&w);
    w.apply(&Action::Steal(Dir::E));
    assert!(said(&w, "You steal "));
    assert!(alignment(&w) < before, "{before} -> {}", alignment(&w));
    // Empty pockets, though unnoticed, took nothing: no deed.
    let mut w = den();
    let gardener = actor_at(&w, 2, 2);
    rig(&mut w, gardener, true);
    let before = alignment(&w);
    w.apply(&Action::Steal(Dir::W));
    assert_eq!(last(&w), "You find nothing to take from the gardener.");
    assert_eq!(alignment(&w), before);
    // Caught: the goods stayed, and so does the score.
    let mut w = den();
    let kobold = actor_at(&w, 4, 2);
    rig(&mut w, kobold, false);
    let before = alignment(&w);
    w.apply(&Action::Steal(Dir::E));
    assert!(said(&w, "catches you stealing"));
    assert_eq!(alignment(&w), before);
}

#[test]
fn stealing_from_no_one_or_untrained_is_refused() {
    refuses(&mut den(), "steal:N", "You see no one there to steal from.");
    let mut w = den_level().character("human,warrior").world();
    refuses(&mut w, "steal:E", "You do not know how to steal.");
    let view = w.perception();
    assert!(!view.abilities().iter().any(|a| a.ability == Ability::Steal));
}

#[test]
fn a_theft_draws_the_contest_then_the_pick() {
    // The contest, one draw; with nothing loose to take, nothing more.
    let mut w = den();
    let gardener = actor_at(&w, 2, 2);
    rig(&mut w, gardener, true);
    let expected = draws(&w) + 1;
    w.apply(&Action::Steal(Dir::W));
    assert_eq!(draws(&w), expected);
    // Two stacks to pick from: one more draw.
    let mut w = den();
    let kobold = actor_at(&w, 4, 2);
    rig(&mut w, kobold, true);
    let expected = draws(&w) + 2;
    w.apply(&Action::Steal(Dir::E));
    assert_eq!(draws(&w), expected);
}

#[test]
fn every_attempt_trains_steal() {
    let mut w = den();
    let before = skill_marks(&w, "steal");
    assert!(before.is_some(), "the thief is trained in Steal");
    w.apply(&Action::Steal(Dir::W));
    assert_ne!(skill_marks(&w, "steal"), before, "a mark for trying");
}

#[test]
fn the_abilities_menu_offers_steal_in_a_direction() {
    let w = den();
    let view = w.perception();
    let abilities = view.abilities();
    let own = (abilities.iter())
        .find(|a| a.ability == Ability::Steal)
        .expect("the thief can steal");
    assert_eq!(own.unavailable, None);
    assert_eq!(
        Ability::Steal.action(w.content(), Some(Dir::E)),
        Some(Action::Steal(Dir::E))
    );
}

/// [`rig`] for a theft from Orvald, whose notice stands in for the contest.
fn rig_keeper(w: &mut World, keeper: ActorId, unnoticed: bool) {
    let check = w.theft_check(0, crate::content::Theft::Keeper);
    let (modifier, needed) = check.expect("Orvald sees the thief");
    let label = format!("shoplift/{}", w.state.actors.key(keeper));
    rig_check(w, &label, modifier, needed, !unnoticed);
}

/// A thief in Orvald's store, the keeper north of them, carrying 60 gold.
fn in_shop() -> (World, ActorId) {
    let mut w = thief_in(shop());
    gives(&mut w, "gold_coin", 60);
    let keeper = w.state.current().shops[0].keeper;
    (w, keeper)
}

#[test]
fn a_shopkeepers_purse_can_be_lifted_and_the_shop_stays_open() {
    let (mut w, keeper) = in_shop();
    rig_keeper(&mut w, keeper, true);
    let purse = gold(&w, keeper);
    assert!(purse > 0);
    let worn = w.state.actors[&keeper].equipment().items().count();
    w.apply(&Action::Steal(Dir::N));
    let stole = format!("You steal {purse} gold coins from Orvald.");
    assert!(said(&w, &stole), "{}", last(&w));
    assert_eq!(gold(&w, w.player_id()), 60 + purse);
    assert_eq!(gold(&w, keeper), 0);
    let shop = &w.state.current().shops[0];
    assert_eq!(shop.status, ShopStatus::Open);
    assert_eq!(w.stance(w.player_id(), keeper), Stance::Neutral);
    // What it wears and wields stays on it.
    let k = &w.state.actors[&keeper];
    assert!(k.equipment().is_valid_for(&k.inventory, w.content()));
    assert_eq!(k.equipment().items().count(), worn);
}

#[test]
fn a_shopkeeper_who_catches_a_thief_is_outraged() {
    let (mut w, keeper) = in_shop();
    rig_keeper(&mut w, keeper, false);
    w.apply(&Action::Steal(Dir::N));
    assert!(said(&w, "Orvald catches you stealing. \"Stop, thief!\""));
    assert!(
        w.state.player().rare().stat_marks[Stat::Presence] < 0,
        "a keeper catches you too"
    );
    let shop = &w.state.current().shops[0];
    assert_eq!(shop.status, ShopStatus::Outraged);
    assert_eq!(w.stance(w.player_id(), keeper), Stance::Hostile);
    assert_eq!(gold(&w, w.player_id()), 60);
}

#[test]
fn thefts_replay_and_save() {
    let (w, _) = replays_and_saves(
        den_level().character(THIEF).world(),
        "steal:E steal:W wait steal:E",
    );
    let marks = skill_marks(&w, "steal");
    assert!(marks > Some(0), "tried");
}
