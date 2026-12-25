//! The feint rider (Bluff; the thief design §4.2; `world/skills/feint.rs`): no ability
//! and no verb; who feints (the trained, at the hostile with a mind); once per weapon attack
//! action, never with a shot; the roll, exactly, with no sure ends; Staggered and its line, or
//! nothing; Practised feint; Bluff's two curves and its mark; replays.

use crate::action::parse_actions;
use crate::content::Trait;
use crate::object::Stack;
use crate::skills::Effect;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{
    Noticed, beside, draws, object, outfit, plain_marks, replays_and_saves, rig_check,
    rig_training, rig_trial, said, scene, skill_marks, take, times_said, train, trained,
};
use crate::world::*;

const HALL: &str = "\
######
#.@..#
######
";

/// A thief alone in a hall with Bluff `bluff`.
fn liar(bluff: Option<u8>) -> World {
    let mut w = scene(HALL).character("human,thief").world();
    trained(&mut w, "bluff", bluff);
    w
}

/// A `creature` of every score `score` east of the player that never acts and is hard to kill.
fn foe_beside(w: &mut World, creature: &str, score: u8) -> ActorId {
    let id = beside(w, creature, Dir::E, 10_000, Noticed::Each);
    w.edit_actor(id).expect("there").stats =
        Stats::new(PerStat::splat(score), PerStat::splat(score));
    w.state.actors.get_mut(&id).expect("there").energy = -100_000;
    id
}

/// Whether `id` suffers the feint's status.
fn staggered(w: &World, id: ActorId) -> bool {
    let status = w.content().feint().status.id();
    w.state.actors[&id].effects.has(status)
}

/// The gameplay draws `attacker`'s feint at `target` made.
fn rider_draws(w: &mut World, attacker: ActorId, target: ActorId) -> u64 {
    let before = draws(w);
    w.feint_rider(attacker, target, &mut Vec::new());
    draws(w) - before
}

#[test]
fn the_feint_has_no_ability_and_no_verb() {
    // Bluff's one row is its use, Throw your voice; the feint has none.
    let w = liar(Some(100));
    let content = w.content().clone();
    let bluff = content.skill_id("bluff").expect("bluff");
    let rows = w.perception().abilities();
    assert!(
        !rows
            .iter()
            .any(|a| a.ability == crate::ability::Ability::Skill(bluff)),
        "no row of its own"
    );
    assert!(parse_actions("feint:E").is_err(), "no verb");
}

#[test]
fn the_untrained_the_mindless_and_the_friendly_draw_nothing() {
    let mut w = liar(None);
    let player = w.state.player;
    let kobold = foe_beside(&mut w, "kobold", 3);
    assert_eq!(rider_draws(&mut w, player, kobold), 0, "untrained");
    trained(&mut w, "bluff", Some(200));
    assert_eq!(rider_draws(&mut w, player, kobold), 1, "trained: one check");
    // A friend is no foe to fool.
    let peaceful = w.content().factions().id("peaceful").expect("peaceful");
    w.state
        .actors
        .get_mut(&kobold)
        .expect("there")
        .rare_mut()
        .faction_override = Some(peaceful);
    assert_eq!(rider_draws(&mut w, player, kobold), 0, "not hostile");
    w.state.actors.remove(&kobold);
    // The bones have no mind to fool: no roll, no word.
    let bones = foe_beside(&mut w, "skeleton_warrior", 3);
    assert!(w.has_trait(bones, Trait::Mindless));
    w.state.messages = Default::default();
    assert_eq!(rider_draws(&mut w, player, bones), 0, "mindless");
    assert!(!staggered(&w, bones));
    assert!(w.messages().is_empty(), "nothing said");
}

/// The player's melee attack at `target`, with Bluff `bluff`: the gameplay draws it made.
fn attack_draws(w: &World, target: ActorId, bluff: Option<u8>) -> u64 {
    let mut w = w.clone();
    trained(&mut w, "bluff", bluff);
    let before = draws(&w);
    w.attack(w.state.player, target, &mut Vec::new());
    draws(&w) - before
}

#[test]
fn two_weapons_feint_once_an_action() {
    let mut w = liar(None);
    let (player, dagger) = (w.state.player, object(&w, "dagger"));
    outfit(&mut w, player, [Stack::one(dagger), Stack::one(dagger)]);
    let two = w.state.player().off_hand_blow(w.content()).is_some();
    assert!(two, "two blows");
    let kobold = foe_beside(&mut w, "kobold", 3);
    let plain = attack_draws(&w, kobold, None);
    assert_eq!(attack_draws(&w, kobold, Some(150)), plain + 1);
}

#[test]
fn a_creatures_attack_feints() {
    let mut w = liar(None);
    let player = w.state.player;
    let kobold = foe_beside(&mut w, "kobold", 14);
    let drawn = |bluff: Option<u8>| {
        let mut w = w.clone();
        train(&mut w, kobold, "bluff", bluff);
        let before = draws(&w);
        w.attack(kobold, player, &mut Vec::new());
        draws(&w) - before
    };
    assert_eq!(drawn(Some(200)) - drawn(None), 1);
}

#[test]
fn a_foe_out_of_reach_is_fooled_by_no_roll() {
    let mut w = liar(Some(1));
    let (player, kobold) = (w.state.player, foe_beside(&mut w, "kobold", 40));
    let label = feint_label(&w, player, kobold);
    crate::test_support::rig(&mut w, &label, |r| crate::combat::roll_natural(r) == 24);
    w.feint_rider(player, kobold, &mut Vec::new());
    assert!(!staggered(&w, kobold), "a natural 24 is no sure end");
}

/// The key of `attacker`'s feints at `target`.
fn feint_label(w: &World, attacker: ActorId, target: ActorId) -> String {
    let actors = &w.state.actors;
    format!("feint/{}/{}", actors[&attacker].key, actors[&target].key)
}

/// A Bluff-200 thief with Practised feint beside a kobold of every score 14, the next feint at it
/// rigged to be `made` at its edge or failed by one (its bonus against the base and the kobold's
/// Willpower): the world, the player, and the kobold.
fn feint_rigged(made: bool) -> (World, ActorId, ActorId) {
    let mut w = liar(Some(200));
    let player = w.state.player;
    take(&mut w, "practised_feint");
    let kobold = foe_beside(&mut w, "kobold", 14);
    let content = w.content().clone();
    let me = w.state.player();
    let bluff = me.skill_effect(&content, Effect::Feint);
    let practised = me.talent_mods(&content).stealth.feint;
    assert!(bluff > 0 && practised > 0, "{bluff}, {practised}");
    let bonus = bluff + practised;
    let base = content.feint().difficulty;
    let will = w.state.actors[&kobold].check_modifier(&content, Stat::Willpower);
    let label = feint_label(&w, player, kobold);
    rig_check(&mut w, &label, bonus, base + will, made);
    w.state.messages = Default::default();
    (w, player, kobold)
}

#[test]
fn a_feint_made_staggers_the_foe_and_is_told() {
    let (mut w, player, kobold) = feint_rigged(true);
    w.feint_rider(player, kobold, &mut Vec::new());
    assert!(staggered(&w, kobold));
    assert_eq!(said(&w), ["The kobold falls for it."]);
}

#[test]
fn a_feint_failed_by_one_does_nothing_in_silence() {
    let (mut w, player, kobold) = feint_rigged(false);
    w.feint_rider(player, kobold, &mut Vec::new());
    assert!(!staggered(&w, kobold));
    assert_eq!(said(&w), [""; 0]);
}

#[test]
fn a_bump_attack_feints_after_its_blows() {
    let mut w = liar(Some(200));
    take(&mut w, "practised_feint");
    let kobold = foe_beside(&mut w, "kobold", 3);
    // Rigged so the kobold falls for it.
    rig_trial(
        &mut w,
        |w| w.attack(w.state.player, kobold, &mut Vec::new()),
        |w, _| staggered(w, kobold),
    );
    w.state.messages = Default::default();
    w.attack(w.state.player, kobold, &mut Vec::new());
    let lines = said(&w);
    assert!(lines.len() >= 2, "the blow, then the feint: {lines:?}");
    assert_eq!(
        lines.last().map(String::as_str),
        Some("The kobold falls for it."),
        "after the blows: {lines:?}"
    );
}

/// A thief of Bluff 1 beside a kobold too wilful to fool, the training stream rigged so that
/// every chance a feint's check draws there is `each`'s: the Bluff marks after one feint.
fn bluff_marks(each: fn(u32) -> bool) -> u8 {
    let mut w = liar(Some(1));
    plain_marks(&mut w);
    let player = w.state.player;
    let kobold = foe_beside(&mut w, "kobold", 30);
    rig_training(
        &mut w,
        |w| w.feint_rider(player, kobold, &mut Vec::new()),
        each,
    );
    assert_eq!(rider_draws(&mut w, player, kobold), 1, "the check alone");
    skill_marks(&w, "bluff").expect("trained")
}

#[test]
fn a_feints_check_marks_bluff_on_a_training_draw_that_comes_up() {
    assert_eq!(bluff_marks(|d| d == 0), 1);
}

#[test]
fn a_feints_check_marks_no_bluff_on_a_training_draw_that_fails() {
    assert_eq!(bluff_marks(|d| d == 99), 0);
}

#[test]
fn bump_attacks_with_a_feint_replay_and_save() {
    let w = scene("####\n#@k#\n####")
        .character("human,thief")
        .legend('k', "creature = \"kobold\"")
        .edit("rules/feint", "\ndifficulty = 23", "\ndifficulty = -20")
        .world();
    let (w, _) = replays_and_saves(w, "move:E*2");
    assert!(times_said(&w, "The kobold falls for it.") > 0);
}
