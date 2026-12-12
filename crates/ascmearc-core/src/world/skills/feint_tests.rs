//! The feint rider (Bluff; the thief design §4.2, #2648; `world/skills/feint.rs`): no ability
//! and no verb; who feints (the trained, at the hostile with a mind); once per weapon attack
//! action, never with a shot; the roll, exactly, with no sure ends; Staggered and its line, or
//! nothing; Practised feint; Bluff's two curves and its mark; replays.

use super::intimidate_tests::foe_at;
use crate::action::{AttackKind, parse_actions};
use crate::skills::{Effect, Trained};
use crate::stats::Stat;
use crate::test_support::{builtin, draws, plain_marks};
use crate::world::classes::class_active_tests::world;
use crate::world::*;

/// Actor `id`'s skill `skill` set to `value` (trained), its other skills as they are.
fn train_of(w: &mut World, id: ActorId, skill: &str, value: Option<u16>) {
    let skill = w.content().skill_id(skill).expect("a skill");
    let skills = &mut w.state.actors.get_mut(&id).expect("there").skills;
    let mut all: Vec<_> = skills.iter().filter(|(s, _)| *s != skill).collect();
    if let Some(value) = value {
        all.push((
            skill,
            Trained {
                value: u8::try_from(value).unwrap_or(u8::MAX),
                marks: 0,
            },
        ));
    }
    *skills = all.into_iter().collect();
}

/// A `class` alone on the level with Bluff `bluff`, plenty of hit points to take blows with.
fn liar(class: &str, bluff: Option<u16>) -> World {
    let mut w = world(class);
    let player = w.state.player;
    w.state.actors.retain(|&id, _| id == player);
    w.player_mut().hp_base = 500;
    w.player_mut().hp = 500;
    train_of(&mut w, player, "bluff", bluff);
    w
}

/// A `creature` of every score `score` east of the player that never acts and is hard to kill.
fn foe_beside(w: &mut World, creature: &str, score: u8) -> ActorId {
    let at = w.player_pos().step(Dir::E);
    let id = foe_at(w, creature, at, score);
    let them = w.state.actors.get_mut(&id).expect("there");
    them.energy = -100_000;
    (them.hp_base, them.hp) = (10_000, 10_000);
    w.perceive(&mut Vec::new());
    id
}

/// Whether `id` suffers the feint's status.
fn staggered(w: &World, id: ActorId) -> bool {
    let status = w.content().feint().expect("feinting").status;
    w.state.actors[&id].effects.has(status)
}

/// The gameplay draws `attacker`'s feint at `target` made.
fn rider_draws(w: &mut World, attacker: ActorId, target: ActorId) -> u64 {
    let before = draws(w);
    w.feint_rider(attacker, target, &mut Vec::new());
    draws(w) - before
}

/// The natural roll the next feint of `attacker` at `target` would make, read off its stream.
fn next_natural(w: &World, attacker: ActorId, target: ActorId) -> i32 {
    let label = format!(
        "feint/{}/{}",
        w.state.actors[&attacker].key, w.state.actors[&target].key
    );
    let mut rng = (w.state.draws).peek(w.state.seed, w.state.time.seconds(), &label);
    crate::combat::roll_natural(&mut rng)
}

#[test]
fn the_feint_has_no_ability_and_no_verb() {
    // Bluff's one row is its use, Throw your voice (#3132); the feint has none.
    let w = liar("thief", Some(100));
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
    let mut w = liar("thief", None);
    let player = w.state.player;
    let kobold = foe_beside(&mut w, "kobold", 3);
    assert_eq!(rider_draws(&mut w, player, kobold), 0, "untrained");
    train_of(&mut w, player, "bluff", Some(200));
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
    assert!(!w.has_mind(bones));
    w.state.messages = Default::default();
    assert_eq!(rider_draws(&mut w, player, bones), 0, "mindless");
    assert!(!staggered(&w, bones));
    assert!(w.messages().is_empty(), "nothing said");
}

/// The player's melee attack at `target`, with Bluff `bluff`: the gameplay draws it made.
fn attack_draws(w: &World, target: ActorId, bluff: Option<u16>) -> u64 {
    let mut w = w.clone();
    let player = w.state.player;
    train_of(&mut w, player, "bluff", bluff);
    let before = draws(&w);
    w.player_attacks(target, true, &mut Vec::new());
    draws(&w) - before
}

#[test]
fn two_weapons_feint_once_an_action() {
    let mut w = liar("thief", None);
    let content = w.content().clone();
    let dagger = content.object_id("dagger").expect("dagger");
    let slot = |s: &str| content.slot_id(s).expect(s);
    let me = w.player_mut();
    me.inventory.set_stacks(vec![
        crate::object::Stack::one(dagger),
        crate::object::Stack::one(dagger),
    ], &crate::test_support::CONTENT);
    me.inventory.set_equipment(Default::default(), &crate::test_support::CONTENT);
    me.inventory.put_on(&[slot("main_hand")], 0, &crate::test_support::CONTENT);
    me.inventory.put_on(&[slot("off_hand")], 1, &crate::test_support::CONTENT);
    assert!(
        w.state.player().off_hand_blow(&content).is_some(),
        "two blows"
    );
    let kobold = foe_beside(&mut w, "kobold", 3);
    for seed in 0..20 {
        w.state.seed = seed;
        let plain = attack_draws(&w, kobold, None);
        assert_eq!(
            attack_draws(&w, kobold, Some(150)),
            plain + 1,
            "seed {seed}"
        );
    }
}

#[test]
fn a_creatures_blow_feints_and_its_shot_does_not() {
    let mut w = liar("thief", None);
    let player = w.state.player;
    let kobold = foe_beside(&mut w, "kobold", 14);
    let feints = |w: &World, kind: AttackKind, bluff: Option<u16>| {
        let mut w = w.clone();
        train_of(&mut w, kobold, "bluff", bluff);
        let before = draws(&w);
        w.attack(kobold, player, kind, &mut Vec::new());
        draws(&w) - before
    };
    for kind in [AttackKind::Melee, AttackKind::Ranged, AttackKind::Spell] {
        let extra = feints(&w, kind, Some(200)) - feints(&w, kind, None);
        assert_eq!(extra, u64::from(kind == AttackKind::Melee), "{kind:?}");
    }
}

#[test]
fn the_roll_is_bluff_and_talents_against_the_base_and_willpower_with_no_sure_ends() {
    let content = builtin();
    let base = content.feint().expect("feinting").difficulty;
    assert_eq!(base, 23);
    // (Bluff, Practised feint, the foe's scores, the bonus): every roll as the rule says.
    for (bluff, practised, score, bonus) in
        [(100, false, 10, 3), (200, true, 14, 9), (1, true, 24, 4)]
    {
        let mut w = liar("thief", Some(bluff));
        let player = w.state.player;
        if practised {
            w.player_mut()
                .rare_mut()
                .talents
                .take("practised_feint", None);
        }
        let kobold = foe_beside(&mut w, "kobold", score);
        let me = w.state.player();
        let with =
            me.skill_effect(&content, Effect::Feint) + me.talent_mods(&content).stealth.feint;
        assert_eq!(with, bonus, "Bluff {bluff}");
        let will = w.state.actors[&kobold].check_modifier(&content, Stat::Willpower);
        let mut made = 0;
        for seed in 0..120 {
            w.state.seed = seed;
            w.state.actors.get_mut(&kobold).expect("there").effects = Default::default();
            let natural = next_natural(&w, player, kobold);
            w.feint_rider(player, kobold, &mut Vec::new());
            assert_eq!(
                staggered(&w, kobold),
                natural + bonus >= base + will,
                "Bluff {bluff}, seed {seed}: {natural} + {bonus} against {base} + {will}"
            );
            made += usize::from(staggered(&w, kobold));
        }
        assert!(made < 120, "never sure");
    }
    // Out of reach, a natural 24 does not make it (#2578).
    let mut w = liar("thief", Some(1));
    let player = w.state.player;
    let will_of_iron = foe_beside(&mut w, "kobold", 40);
    let will = w.state.actors[&will_of_iron].check_modifier(&content, Stat::Willpower);
    assert!(24 < base + will, "out of reach");
    for seed in 0..300 {
        w.state.seed = seed;
        w.feint_rider(player, will_of_iron, &mut Vec::new());
    }
    assert!(!staggered(&w, will_of_iron), "no natural 24 staggers it");
}

/// A Bluff-200 thief with Practised feint beside a kobold of every score 10, the next feint at it
/// rigged to be `made` at its edge or failed by one (its bonus against the base and the kobold's
/// Willpower): the world, the player, and the kobold.
fn feint_rigged(made: bool) -> (World, ActorId, ActorId) {
    let mut w = liar("thief", Some(200));
    let player = w.state.player;
    w.player_mut()
        .rare_mut()
        .talents
        .take("practised_feint", None);
    let kobold = foe_beside(&mut w, "kobold", 10);
    let content = w.content().clone();
    let me = w.state.player();
    let bonus = me.skill_effect(&content, Effect::Feint) + me.talent_mods(&content).stealth.feint;
    let base = content.feint().expect("feinting").difficulty;
    let will = w.state.actors[&kobold].check_modifier(&content, Stat::Willpower);
    let label = format!(
        "feint/{}/{}",
        w.state.actors[&player].key, w.state.actors[&kobold].key
    );
    crate::test_support::rig_check(&mut w, &label, bonus, base + will, made);
    w.state.messages = Default::default();
    (w, player, kobold)
}

#[test]
fn a_feint_made_staggers_the_foe() {
    let (mut w, player, kobold) = feint_rigged(true);
    w.feint_rider(player, kobold, &mut Vec::new());
    assert!(staggered(&w, kobold));
}

#[test]
fn a_feint_made_is_told() {
    let (mut w, player, kobold) = feint_rigged(true);
    w.feint_rider(player, kobold, &mut Vec::new());
    let lines: Vec<String> = w.messages().iter().map(|m| m.display()).collect();
    assert_eq!(lines, ["The kobold falls for it."]);
}

#[test]
fn a_feint_failed_by_one_staggers_nothing() {
    let (mut w, player, kobold) = feint_rigged(false);
    w.feint_rider(player, kobold, &mut Vec::new());
    assert!(!staggered(&w, kobold));
}

#[test]
fn a_failed_feint_is_silent() {
    let (mut w, player, kobold) = feint_rigged(false);
    w.feint_rider(player, kobold, &mut Vec::new());
    assert!(w.messages().is_empty(), "{:?}", w.messages());
}

#[test]
fn a_bump_attack_feints_after_its_blows() {
    let mut w = liar("thief", Some(200));
    w.player_mut()
        .rare_mut()
        .talents
        .take("practised_feint", None);
    let kobold = foe_beside(&mut w, "kobold", 3);
    // Rigged so the kobold falls for it.
    crate::test_support::rig_trial(
        &mut w,
        |w| w.player_attacks(kobold, true, &mut Vec::new()),
        |w, _| staggered(w, kobold),
    );
    w.state.messages = Default::default();
    w.player_attacks(kobold, true, &mut Vec::new());
    let lines: Vec<String> = w.messages().iter().map(|m| m.display()).collect();
    assert!(lines.len() >= 2, "the blow, then the feint: {lines:?}");
    assert_eq!(
        lines.last().map(String::as_str),
        Some("The kobold falls for it."),
        "after the blows: {lines:?}"
    );
}

#[test]
fn practised_feint_raises_the_feint() {
    let content = builtin();
    let mut w = liar("thief", Some(1));
    assert_eq!(w.state.player().talent_mods(&content).stealth.feint, 0);
    w.player_mut()
        .rare_mut()
        .talents
        .take("practised_feint", None);
    assert_eq!(w.state.player().talent_mods(&content).stealth.feint, 4);
}

#[test]
fn bluffs_curves_are_split_feint_and_talk_past() {
    let content = builtin();
    let bluff = (content.skills().iter())
        .find(|s| s.id == "bluff")
        .expect("bluff");
    let curve = |effect| {
        let benefit = (bluff.benefits.iter())
            .find(|b| b.effect == effect)
            .expect("the benefit");
        [0, 33, 34, 67, 100, 150, 200].map(|v| benefit.at(v))
    };
    assert_eq!(curve(Effect::Feint), [0, 0, 1, 2, 3, 4, 5], "the design's");
    assert_eq!(
        curve(Effect::TalkPast),
        [0, 2, 2, 5, 8, 10, 12],
        "as before"
    );
    let rules = content.feint().expect("feinting");
    assert_eq!(rules.talk_past_difficulty, 10, "talking past as before");
}

/// A thief of Bluff 1 beside a kobold too wilful to fool, the training stream rigged so that
/// every chance a feint's check draws there is `each`'s: the Bluff marks after one feint.
fn bluff_marks(each: fn(u32) -> bool) -> u8 {
    let mut w = liar("thief", Some(1));
    plain_marks(&mut w);
    let player = w.state.player;
    let kobold = foe_beside(&mut w, "kobold", 30);
    crate::test_support::rig_training(
        &mut w,
        |w| w.feint_rider(player, kobold, &mut Vec::new()),
        each,
    );
    assert_eq!(rider_draws(&mut w, player, kobold), 1, "the check alone");
    let skill = w.content().skill_id("bluff").expect("bluff");
    (w.state.player().skills.get(skill)).map_or(0, |t| t.marks)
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
fn bump_attacks_with_a_feint_replay() {
    let mut w = liar("thief", Some(200));
    w.player_mut()
        .rare_mut()
        .talents
        .take("practised_feint", None);
    foe_beside(&mut w, "kobold", 3);
    let mut twin = w.clone();
    for _ in 0..4 {
        w.apply(&Action::Move(Dir::E));
        twin.apply(&Action::Move(Dir::E));
    }
    assert_eq!(w.state_hash(), twin.state_hash());
}
