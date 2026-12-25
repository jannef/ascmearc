//! Sneak attacks (`ambush.rs`): everyone's on the unaware and the Stunned, the talents' steps, the
//! reach of missiles and Long reach, every blow of a multi-attack, the spell path, and the marks.

use super::vitals_tests::{one, world};
use crate::action::AttackKind;
use crate::combat::{Blow, Profile};
use crate::dice::Dice;
use crate::object::Stack;
use crate::skills::Use;
use crate::stats::Stat;
use crate::test_support::{
    Rolled, afflict, draws, kobold_at, learn, level_to_spent, lull, object, outfit, plain_marks,
    rig_blow, rig_training, scene, showcase_caster,
};
use crate::world::magic::cast_tests::cast_at;
use crate::world::*;

/// `attacker`'s blow as sure to hit as it can be, of no dice and `bonus` a roll, threatening
/// never (a critical only when `sure`), of a ×`crit` critical.
fn fixed(w: &World, attacker: ActorId, bonus: i32, (crit, sure): (u8, bool)) -> Profile {
    let mut profile = w.state.actors[&attacker].melee(w.content());
    profile.to_hit += 40;
    profile.damage = "+0".parse::<Dice>().expect("no dice").into();
    profile.bonus = bonus;
    profile.extra = None;
    profile.riders.clear();
    profile.threat = 25;
    profile.crit = crit;
    profile.sure_critical = sure;
    profile
}

/// The hit points `target` lost to `attacker`'s blow with `profile`; then whole again.
fn harm(w: &mut World, (attacker, target): (ActorId, ActorId), profile: Profile) -> i32 {
    let before = w.state.actors[&target].hp;
    w.attack_with(
        attacker,
        target,
        AttackKind::Melee,
        profile,
        &mut Vec::new(),
    );
    let after = w.state.actors.get(&target).map_or(0, |a| a.hp);
    w.state.actors.get_mut(&target).expect("still there").hp = before;
    before - after
}

/// A goblin beside the player in the vitals hall, awake in the light (aware of them), and the
/// world with it.
fn beside() -> (World, ActorId) {
    let mut w = world();
    let goblin = one(&w, "goblin");
    w.state.actors.get_mut(&goblin).expect("goblin").pos = Pos::new(2, 1);
    (w, goblin)
}

/// What the rigged blow of `attacker` at `target`, of a flat 20, takes off it, and whether it
/// was a sneak attack.
fn struck(w: &mut World, attacker: ActorId, target: ActorId) -> (i32, bool) {
    rig_blow(w, (attacker, target), Rolled::Hit);
    let profile = fixed(w, attacker, 20, (2, false));
    let lost = harm(w, (attacker, target), profile);
    let (_, _, sneak) = *w.sneak_log.last().expect("a blow");
    (lost, sneak)
}

/// Anyone's blow at one who does not see it coming rolls its damage the multiplier's times, and
/// their Protection comes off once (what the rolls come to: `combat.rs`).
#[test]
fn a_sneak_attack_does_the_multipliers_times_the_damage() {
    let (w, goblin) = beside();
    let player = w.state.player;
    let stun = |w: &mut World, id| afflict(w, id, "stunned", 1);
    type Unready<'a> = &'a dyn Fn(&mut World, ActorId);
    for (attacker, target, unready) in [(player, goblin, &lull as Unready), (goblin, player, &stun)]
    {
        let mut aware = w.clone();
        let (plain, sneak) = struck(&mut aware, attacker, target);
        assert!(plain > 0 && !sneak, "{plain}");
        let mut unaware = w.clone();
        unready(&mut unaware, target);
        let more = 20 * (w.sneak_multiplier(attacker, None) as i32 - 1);
        assert!(more > 0);
        assert_eq!(struck(&mut unaware, attacker, target), (plain + more, true));
    }
}

#[test]
fn the_multiplier_is_the_rules_and_the_talents_steps() {
    let (mut w, goblin) = beside();
    let player = w.state.player;
    let everyone = w.content.surprise().multiplier;
    assert_eq!(w.sneak_multiplier(player, None), everyone);
    assert_eq!(w.sneak_multiplier(goblin, None), everyone);
    let mut steps = 0;
    for talent in ["ambusher", "improved_sneak_attack"] {
        w.player_takes(talent, None);
        let sum = w.state.player().talent_mods(&w.content).stealth.sneak_step;
        assert!(sum > steps, "{talent}");
        steps = sum;
        assert_eq!(w.sneak_multiplier(player, None), everyone + steps);
    }
    let profile = fixed(&w, player, 1, (2, false));
    let sneak = |unseen| (w.sneak_profile(player, (None, unseen), profile.clone())).sneak;
    assert_eq!((sneak(false), sneak(true)), (1, everyone + steps));
}

#[test]
fn the_sneak_attack_is_rolled_without_dexterity_and_dodge() {
    let (mut w, goblin) = beside();
    let player = w.state.player;
    let struck = crate::combat::Target::bare(crate::combat::Defence::from_bonuses([
        (crate::combat::Category::Dexterity, 3),
        (crate::combat::Category::Dodge, 4),
        (crate::combat::Category::Armour, 2),
    ]));
    let total = |t: crate::combat::Target| t.defence.total();
    assert_eq!(total(w.flat_footed(goblin, false, struck.clone())), 19);
    lull(&mut w, goblin);
    let unaware = w.unaware(goblin, player);
    assert!(unaware && w.sneaking(player, goblin, false));
    assert_eq!(total(w.flat_footed(goblin, unaware, struck)), 12);
}

#[test]
fn stunned_counts_and_staggered_does_not() {
    let (mut w, goblin) = beside();
    let player = w.state.player;
    assert!(!w.sneaking(player, goblin, false), "awake and aware");
    afflict(&mut w, goblin, "staggered", 1);
    assert!(!w.sneaking(player, goblin, false), "Staggered is no door");
    afflict(&mut w, goblin, "stunned", 1);
    assert!(w.sneaking(player, goblin, false));
}

#[test]
fn every_blow_of_a_multi_attack_keeps_what_its_first_found() {
    // A sequence holds the first blow's unaware for the later ones: a blow at the awake goblin
    // inside a sequence whose first blow found it unaware is a sneak attack, outside it not.
    let (base, goblin) = beside();
    let player = base.state.player;
    let mut outside = base.clone();
    let mut inside = base.clone();
    inside.open_sequence(player, goblin);
    assert_eq!(
        inside.sequence_unaware(player, goblin),
        None,
        "the first asks"
    );
    inside.hold_sequence(player, goblin, true);
    assert_eq!(inside.sequence_unaware(player, goblin), Some(true));
    assert_eq!(
        inside.sequence_unaware(goblin, player),
        None,
        "its own pair only"
    );
    let profile = fixed(&base, player, 20, (2, false));
    let plain = harm(&mut outside, (player, goblin), profile.clone());
    let held = harm(&mut inside, (player, goblin), profile);
    assert_eq!(held - plain, 20);
    inside.close_sequence();
    assert_eq!(inside.sequence_unaware(player, goblin), None);
    // A blow's own sequence (an attack's first) asks and holds it.
    let mut w = base.clone();
    lull(&mut w, goblin);
    w.open_sequence(player, goblin);
    harm(
        &mut w,
        (player, goblin),
        fixed(&base, player, 1, (2, false)),
    );
    assert_eq!(w.sequence_unaware(player, goblin), Some(true));
}

#[test]
fn both_hands_strike_a_sleeper_as_sneak_attacks() {
    let (mut w, goblin) = beside();
    let player = w.state.player;
    let blades = ["long_sword", "dagger"].map(|id| Stack::one(object(&w, id)));
    outfit(&mut w, player, blades);
    lull(&mut w, goblin);
    // The first blow wakes it (it is noticed), and the second keeps what the first found.
    w.sneak_log.clear();
    w.attack(w.state.player, goblin, &mut Vec::new());
    assert_eq!(w.sneak_log, [(player, goblin, true); 2]);
}

#[test]
fn a_blow_counts_at_any_reach_a_missile_within_the_rules_and_long_reachs() {
    let mut w = world();
    let player = w.state.player;
    let goblin = one(&w, "goblin");
    lull(&mut w, goblin);
    let at = |w: &mut World, cells: i32, missile: bool| {
        w.state.actors.get_mut(&goblin).expect("goblin").pos = Pos::new(1 + cells, 2);
        w.sneaking(player, goblin, missile)
    };
    let mut reach = w.content.surprise().missile_reach;
    for long_reach in [false, true] {
        if long_reach {
            w.player_takes("long_reach", None);
            let more = (w.state.player().talent_mods(&w.content).stealth).sneak_reach;
            assert!(more > 0);
            reach += more;
        }
        assert!(at(&mut w, reach, true));
        assert!(!at(&mut w, reach + 1, true), "a shot from too far");
        assert!(at(&mut w, reach + 1, false), "a blow, however far");
    }
}

#[test]
fn a_sneak_attack_that_hits_marks_dexterity_and_draws_nothing() {
    let mut w = world();
    plain_marks(&mut w);
    let pair = (w.state.player, w.state.player);
    let hit = Blow::plain(2, None);
    let certain = |w: &mut World| rig_training(w, |w| w.train(Use::SneakAttack), |d| d == 0);
    certain(&mut w);
    let dexterity = |w: &World| w.state.player().rare().stat_marks[Stat::Dexterity];
    let (before, gameplay) = (dexterity(&w), draws(&w));
    // A seen blow, or a miss, marks nothing.
    w.ambushed(pair, false, hit);
    w.ambushed(pair, true, Blow::missed(None));
    assert_eq!(dexterity(&w), before);
    w.ambushed(pair, true, hit);
    assert_eq!(dexterity(&w), before + 1);
    assert_eq!(draws(&w), gameplay, "no gameplay draw");
}

#[test]
fn a_spell_that_rolls_to_hit_sneak_attacks_as_a_shot_does() {
    let content = scene("")
        .file(
            "data/spells/arcane_bolt.toml",
            "[[spell]]\ncomponents = [\"verbal\", \"somatic\"]\nid = \"arcane_bolt\"\n\
             name = \"Arcane bolt\"\ndescription = \"x\"\ndifficulty = 14\n\
             school = \"evocation\"\nkind = \"damage\"\ndamage_type = \"force\"\n\
             shape = \"ray\"\nresolution = \"attack\"\nrange = 10\ndamage = \"3d6\"\n",
        )
        .content();
    let mut base = showcase_caster(content, "wizard");
    level_to_spent(&mut base, 18);
    learn(&mut base, "arcane_bolt");
    let target = kobold_at(&mut base, (3, 0), 10_000);
    // The bolt at the sleeping kobold `dx` cells off, rigged to hit with a 21 (no threat): its
    // 3d6 are rolled twice six cells off, once seven off (beyond the reach), and twice again
    // seven off with Long reach. The same draws: the second roll comes on top of the first.
    let harm = |w: &World, dx: i32| -> i32 {
        let mut w = w.clone();
        lull(&mut w, target);
        let label = format!(
            "cast/strike/{}/{}",
            w.state.actors.key(w.state.player),
            w.state.actors.key(target)
        );
        crate::test_support::rig(&mut w, &label, |r| crate::combat::roll_natural(r) == 21);
        cast_at(&mut w, (dx, 0), (target, (dx, 0))).1
    };
    let (near, far) = (harm(&base, 6), harm(&base, 7));
    assert!(near >= far + 3, "the multiplier near: {near} against {far}");
    base.player_takes("long_reach", None);
    assert_eq!(harm(&base, 7), near, "Long reach");
}
