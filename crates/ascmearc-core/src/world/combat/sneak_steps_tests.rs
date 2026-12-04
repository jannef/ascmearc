//! The sneak multiplier's steps besides talents (thief design §3, §8.4; `ambush.rs`): the
//! attack's weapon skill's `sneak` at its rank (daggers at 3 and 8, short blades at 6), never a
//! thrown dagger's, and a creature's own `sneak`.

use super::vitals_tests::{lull, one, world};
use crate::action::AttackKind;
use crate::combat::Profile;
use crate::dice::Dice;
use crate::world::*;

/// The player's value in weapon skill `name` set to `value`.
fn rank(w: &mut World, name: &str, value: u16) -> crate::content::WeaponSkillId {
    let id = (w.content().weapon_skills().id(name)).expect(name);
    w.player_mut().weapon_skills.raise(id, value);
    id
}

/// The player wields a new `name` (in its hand).
fn wield(w: &mut World, name: &str) {
    let content = w.content().clone();
    let object = content.object_id(name).expect(name);
    let me = w.player_mut();
    me.inventory.push(crate::object::Stack::new(object, 1));
    let item = me.inventory.len() - 1;
    let slot = crate::equipment::free_slot(&content, &me.equipment, object).expect("a slot");
    let slots = crate::equipment::slots_taken(&content, object, slot);
    me.equipment.put(&slots, item);
}

/// `actor`'s sneak multiplier for an attack of `kind` made `with` (as the fight asks it).
fn multiplier(w: &World, actor: ActorId, kind: AttackKind, with: Option<ObjectId>) -> u32 {
    w.sneak_multiplier(actor, w.skills_of(actor, kind, with).skill)
}

/// `attacker`'s melee blow as sure to hit as it can be, of no dice and `bonus` a roll, never a
/// critical.
fn fixed(w: &World, attacker: ActorId, bonus: i32) -> Profile {
    let mut profile = w.state.actors[&attacker].melee(w.content());
    profile.to_hit += 40;
    profile.damage = "+0".parse::<Dice>().expect("no dice").into();
    profile.bonus = bonus;
    profile.extra = None;
    profile.riders.clear();
    profile.threat = 25;
    profile
}

/// The hit points `target` lost to `attacker`'s blow with `profile`; then whole again.
fn harm(w: &mut World, (attacker, target): (ActorId, ActorId), profile: Profile) -> i32 {
    let before = w.state.actors[&target].hp;
    w.attack_with(
        attacker,
        target,
        AttackKind::Melee,
        Some(profile),
        &mut Vec::new(),
    );
    let after = w.state.actors.get(&target).map_or(0, |a| a.hp);
    w.state.actors.get_mut(&target).expect("still there").hp = before;
    before - after
}

#[test]
fn daggers_step_at_three_and_eight_short_blades_at_six() {
    let mut w = world(true);
    let player = w.state.player;
    let daggers = rank(&mut w, "daggers", 20);
    assert_eq!(w.sneak_multiplier(player, Some(daggers)), 2, "daggers 2");
    rank(&mut w, "daggers", 30);
    assert_eq!(w.sneak_multiplier(player, Some(daggers)), 3, "daggers 3");
    rank(&mut w, "daggers", 70);
    assert_eq!(w.sneak_multiplier(player, Some(daggers)), 3, "daggers 7");
    rank(&mut w, "daggers", 80);
    assert_eq!(w.sneak_multiplier(player, Some(daggers)), 4, "daggers 8");
    let short = rank(&mut w, "short_blades", 50);
    assert_eq!(w.sneak_multiplier(player, Some(short)), 2, "short blades 5");
    rank(&mut w, "short_blades", 60);
    assert_eq!(w.sneak_multiplier(player, Some(short)), 3, "short blades 6");
    // Another skill's attack takes none of the daggers' steps.
    let long = rank(&mut w, "long_blades", 100);
    assert_eq!(w.sneak_multiplier(player, Some(long)), 2, "long blades 10");
    assert_eq!(w.sneak_multiplier(player, None), 2, "no skill");
    // Ambusher stacks on the daggers' two: ×5.
    w.player_mut().talents.take("ambusher", None);
    assert_eq!(
        w.sneak_multiplier(player, Some(daggers)),
        5,
        "Ambusher and daggers 8"
    );
}

#[test]
fn the_step_is_the_attacks_skill_a_thrown_dagger_none() {
    let mut w = world(true);
    let player = w.state.player;
    rank(&mut w, "daggers", 80);
    wield(&mut w, "dagger");
    let dagger = w.content().object_id("dagger").expect("dagger");
    assert_eq!(
        multiplier(&w, player, AttackKind::Melee, None),
        4,
        "a dagger's blow"
    );
    // Thrown, the dagger is a Thrown attack: the Thrown skill's step (none), not the daggers'.
    let thrown = w.skills_of(player, AttackKind::Thrown, Some(dagger)).skill;
    let thrown_skill = w.content().weapon_skills().skill(thrown.expect("a skill"));
    assert_eq!(thrown_skill.id, "thrown");
    assert_eq!(
        multiplier(&w, player, AttackKind::Thrown, Some(dagger)),
        2,
        "a dagger thrown"
    );
}

#[test]
fn a_dagger_blow_on_a_sleeper_rolls_three_times_from_rank_three() {
    // Daggers 3, a dagger in hand: the sleeping goblin takes the 20 three times, the awake one
    // once (Protection once each, the same draws): 40 more.
    let mut base = world(true);
    let goblin = one(&base, "goblin");
    base.state.actors.get_mut(&goblin).expect("goblin").pos = Pos::new(2, 1);
    rank(&mut base, "daggers", 30);
    wield(&mut base, "dagger");
    let player = base.state.player;
    for seed in 0..8u64 {
        let mut awake = base.clone();
        awake.state.seed = seed;
        let mut asleep = awake.clone();
        lull(&mut asleep, goblin);
        let profile = fixed(&awake, player, 20);
        let plain = harm(&mut awake, (player, goblin), profile.clone());
        let sneak = harm(&mut asleep, (player, goblin), profile);
        assert!(plain > 0, "a hit: {plain}");
        assert_eq!(sneak - plain, 40, "{plain} {sneak}");
    }
}

#[test]
fn the_three_creatures_steps_and_the_drow_assassin_at_four() {
    let w = world(true);
    let content = w.content();
    let step = |id: &str| content.creature(content.creature_id(id).expect(id)).sneak;
    assert_eq!(
        [step("drow_stalker"), step("sluagh"), step("drow_assassin")],
        [1, 1, 2]
    );
    assert_eq!(step("goblin"), 0, "everyone else none");
    // A drow assassin beside the Stunned player: ×4, the 20 four times against once.
    let mut base = world(true);
    let goblin = one(&base, "goblin");
    let assassin = (base.content.creature_id("drow_assassin")).expect("drow assassin");
    {
        let a = base.state.actors.get_mut(&goblin).expect("goblin");
        a.creature = assassin;
        a.pos = Pos::new(2, 1);
    }
    let player = base.state.player;
    base.player_mut().hp = 1000;
    assert_eq!(multiplier(&base, goblin, AttackKind::Melee, None), 4);
    for seed in 0..8u64 {
        let mut plain = base.clone();
        plain.state.seed = seed;
        let mut stunned = plain.clone();
        let status = stunned.content.status_id("stunned").expect("stunned");
        stunned.afflict(player, status, 1, Some(goblin), &mut Vec::new());
        let profile = fixed(&plain, goblin, 20);
        let a = harm(&mut plain, (goblin, player), profile.clone());
        let b = harm(&mut stunned, (goblin, player), profile);
        assert!(a > 0, "a hit: {a}");
        assert_eq!(b - a, 60, "{a} {b}");
    }
}
