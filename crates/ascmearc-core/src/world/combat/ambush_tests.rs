//! Sneak attacks (`ambush.rs`): everyone's ×2 on the unaware and the Stunned, Protection once,
//! criticals stacking, no cap, the talents' steps, the reach of missiles and Long reach, every
//! blow of a multi-attack, creatures, the spell path, and the marks.

use super::vitals_tests::{lull, one, world};
use crate::action::{AttackKind, Event};
use crate::combat::{Blow, Profile, Strike};
use crate::content::ContentFiles;
use crate::dice::Dice;
use crate::skills::Use;
use crate::world::magic::cast_tests::cast_at;
use crate::world::magic::caster_tests::{kobold, reach, world_with};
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
        Some(profile),
        &mut Vec::new(),
    );
    let after = w.state.actors.get(&target).map_or(0, |a| a.hp);
    w.state.actors.get_mut(&target).expect("still there").hp = before;
    before - after
}

/// A goblin beside the player in the vitals hall, awake in the light (aware of them), and the
/// world with it.
fn beside() -> (World, ActorId) {
    let mut w = world(true);
    let goblin = one(&w, "goblin");
    w.state.actors.get_mut(&goblin).expect("goblin").pos = Pos::new(2, 1);
    (w, goblin)
}

/// What the player's blow with `profile` takes off the goblin beside them, awake (aware) and
/// asleep (unaware), drawn alike: (plain, sneak), over several seeds.
fn plain_and_sneak(
    prepare: impl Fn(&mut World),
    profile: impl Fn(&World) -> Profile,
) -> Vec<(i32, i32)> {
    let (mut base, goblin) = beside();
    prepare(&mut base);
    let player = base.state.player;
    (0..12u64)
        .map(|seed| {
            let mut plain = base.clone();
            plain.state.seed = seed;
            let mut sneak = plain.clone();
            lull(&mut sneak, goblin);
            let p = profile(&plain);
            (
                harm(&mut plain, (player, goblin), p.clone()),
                harm(&mut sneak, (player, goblin), p),
            )
        })
        .collect()
}

#[test]
fn anyone_sneak_attacks_twice_with_protection_off_once() {
    // A player of no class with no talent: the sleeping goblin takes the 20 twice, Protection
    // once: 40 − soak against 20 − the same soak (the draws are the same).
    let player = |w: &World| w.state.player;
    let pairs = plain_and_sneak(|_| {}, |w| fixed(w, player(w), 20, (2, false)));
    for (plain, sneak) in pairs {
        assert!(plain > 0, "a hit: {plain}");
        assert_eq!(sneak - plain, 20, "{plain} {sneak}");
    }
}

#[test]
fn a_sneak_critical_rolls_crit_times_sneak_and_nothing_caps_it() {
    let player = |w: &World| w.state.player;
    // A ×2 critical on a ×2 sneak attack: 4 rolls against 2.
    for (plain, sneak) in plain_and_sneak(|_| {}, |w| fixed(w, player(w), 10, (2, true))) {
        assert_eq!(sneak - plain, 20, "{plain} {sneak}");
    }
    // Ambusher's step and a ×3 critical: 9 rolls against 3.
    let ambusher = |w: &mut World| w.player_mut().rare_mut().talents.take("ambusher", None);
    for (plain, sneak) in plain_and_sneak(ambusher, |w| fixed(w, player(w), 10, (3, true))) {
        assert_eq!(sneak - plain, 60, "{plain} {sneak}");
    }
    // Improved sneak attack's on top: ×4 on a ×3 critical, 12 rolls; no clamp anywhere.
    let both = |w: &mut World| {
        w.player_mut().rare_mut().talents.take("ambusher", None);
        w.player_mut()
            .rare_mut()
            .talents
            .take("improved_sneak_attack", None);
    };
    let (mut w, _) = beside();
    both(&mut w);
    assert_eq!(w.sneak_multiplier(w.state.player, None), 4);
    for (plain, sneak) in plain_and_sneak(both, |w| fixed(w, player(w), 10, (3, true))) {
        assert_eq!(sneak - plain, 90, "{plain} {sneak}");
    }
}

#[test]
fn the_multiplier_is_the_rules_and_the_talents_steps() {
    let (mut w, goblin) = beside();
    let player = w.state.player;
    assert_eq!(w.sneak_multiplier(player, None), 2, "everyone's");
    assert_eq!(w.sneak_multiplier(goblin, None), 2, "a creature's too");
    w.player_mut().rare_mut().talents.take("ambusher", None);
    assert_eq!(w.sneak_multiplier(player, None), 3);
    // An attack that is no sneak attack keeps ×1.
    let profile = fixed(&w, player, 1, (2, false));
    assert_eq!(
        w.sneak_profile(player, (None, false), profile.clone())
            .sneak,
        1
    );
    assert_eq!(w.sneak_profile(player, (None, true), profile).sneak, 3);
    // Without the surprise rules nothing is a sneak attack.
    let mut bare = world(false);
    let player = bare.state.player;
    let goblin = one(&bare, "goblin");
    lull(&mut bare, goblin);
    assert_eq!(bare.sneak_multiplier(player, None), 1);
    assert!(!bare.sneaking(player, goblin, false));
}

#[test]
fn ambusher_needs_stealth_fifty() {
    let w = world(true);
    let content = w.content();
    let book = content.talents();
    let ambusher = book.get(book.id("ambusher").expect("ambusher"));
    let stealth = content.skill_id("stealth").expect("stealth");
    let needs = ambusher.needs.skills.iter().find(|(s, _)| *s == stealth);
    assert_eq!(needs.map(|(_, v)| *v), Some(50));
}

#[test]
fn a_thing_without_vitals_takes_each_multiplier_one_less() {
    // The skeleton asleep: a ×2 sneak attack and a ×2 critical are both ×1 there (a plain
    // hit's harm); a ×3 critical on it is ×2 (a plain hit of twice the damage). Each blow on a
    // fresh copy, so each draws alike.
    let mut base = world(true);
    let skeleton = one(&base, "skeleton");
    base.state.actors.get_mut(&skeleton).expect("skeleton").pos = Pos::new(2, 1);
    let player = base.state.player;
    for seed in 0..8u64 {
        let blow = |asleep: bool, bonus: i32, critical: (u8, bool)| {
            let mut w = base.clone();
            w.state.seed = seed;
            if asleep {
                lull(&mut w, skeleton);
            }
            let profile = fixed(&w, player, bonus, critical);
            harm(&mut w, (player, skeleton), profile)
        };
        let plain = blow(false, 20, (2, false));
        assert!(plain > 0, "a hit: {plain}");
        assert_eq!(blow(true, 20, (2, true)), plain, "×2 and ×2 come to ×1");
        assert_eq!(
            blow(true, 20, (3, true)),
            blow(false, 40, (2, false)),
            "×3 is ×2"
        );
    }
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
    let staggered = w.content.status_id("staggered").expect("staggered");
    w.afflict(goblin, staggered, 1, Some(player), &mut Vec::new());
    assert!(!w.sneaking(player, goblin, false), "Staggered is no door");
    let stunned = w.content.status_id("stunned").expect("stunned");
    w.afflict(goblin, stunned, 1, Some(player), &mut Vec::new());
    assert!(w.sneaking(player, goblin, false));
}

#[test]
fn a_creature_sneak_attacks_the_stunned_player_at_twice() {
    // A barrow spider beside the player; they are Stunned in one world, not in the other.
    let (mut base, goblin) = beside();
    let spider = (base.content.creature_id("barrow_spider")).expect("barrow spider");
    base.state.actors.get_mut(&goblin).expect("goblin").creature = spider;
    let player = base.state.player;
    base.player_mut().hp = 1000;
    for seed in 0..8u64 {
        let mut plain = base.clone();
        plain.state.seed = seed;
        let mut stunned = plain.clone();
        let status = stunned.content.status_id("stunned").expect("stunned");
        stunned.afflict(player, status, 1, Some(goblin), &mut Vec::new());
        assert!(stunned.sneaking(goblin, player, false));
        let profile = fixed(&plain, goblin, 20, (2, false));
        let a = harm(&mut plain, (goblin, player), profile.clone());
        let b = harm(&mut stunned, (goblin, player), profile);
        assert!(a > 0, "a hit: {a}");
        assert_eq!(b - a, 20, "{a} {b}");
    }
}

#[test]
fn every_blow_of_a_multi_attack_keeps_what_its_first_found() {
    // A sequence holds the first blow's unaware for the later ones: a blow at the awake goblin
    // inside a sequence whose first blow found it unaware is a sneak attack, outside it not.
    let (base, goblin) = beside();
    let player = base.state.player;
    let mut outside = base.clone();
    let mut inside = base.clone();
    inside.open_sequence(player, goblin, true);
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
    w.open_sequence(player, goblin, true);
    harm(
        &mut w,
        (player, goblin),
        fixed(&base, player, 1, (2, false)),
    );
    assert_eq!(w.sequence_unaware(player, goblin), Some(true));
}

#[test]
fn both_hands_strike_a_sleeper_as_sneak_attacks() {
    // Two weapons at the goblin, both blows rigged to land: asleep, both are sneak attacks and
    // take more than the same blows at it awake (each blow on its own stream, so a blow draws
    // its first damage roll alike, and the sneak attack's second on top).
    let (mut base, goblin) = beside();
    let content = base.content().clone();
    let player = base.state.player;
    {
        let me = base.state.actors.get_mut(&player).expect("the player");
        for name in ["long_sword", "dagger"] {
            let object = content.object_id(name).expect(name);
            me.inventory.push(crate::object::Stack::new(object, 1));
            let item = me.inventory.len() - 1;
            let slot =
                crate::equipment::free_slot(&content, me.equipment(), object).expect("a slot");
            let slots = crate::equipment::slots_taken(&content, object, slot);
            me.inventory.put_on(&slots, item, &crate::test_support::CONTENT);
        }
        // Sure hands: only a fumble misses.
        for name in ["long_blades", "daggers", "twin_blades"] {
            let skill = content.weapon_skills().id(name).expect(name);
            me.weapon_skills.raise(skill, 100);
        }
    }
    assert!(
        base.state.player().off_hand_blow(&content).is_some(),
        "two weapons"
    );
    let label = format!(
        "fight/strike/{}/{}",
        base.state.actors.key(player),
        base.state.actors.key(goblin)
    );
    crate::test_support::rig_all(&mut base, [&label, &label], |[mut a, mut b]| {
        let lands =
            |r: &mut crate::rng::Rng| crate::combat::roll_natural(r) != crate::combat::FUMBLE;
        lands(&mut a) && lands(&mut b)
    });
    let strikes = |w: &mut World| {
        let before = w.state.actors[&goblin].hp;
        let mut events = Vec::new();
        w.player_attacks(goblin, true, &mut events);
        let hits = (events.iter())
            .filter(|e| {
                matches!(e, Event::Attacked { attacker, strike: Some(s), .. }
                    if *attacker == player && s.is_hit())
            })
            .count();
        let after = w.state.actors.get(&goblin).map_or(0, |a| a.hp);
        (before - after, hits)
    };
    let mut asleep = base.clone();
    lull(&mut asleep, goblin);
    let ((plain, a), (sneak, b)) = (strikes(&mut base), strikes(&mut asleep));
    assert_eq!((a, b), (2, 2), "both hands land");
    assert!(sneak > plain, "{plain} {sneak}");
}

#[test]
fn a_blow_counts_at_any_reach_a_missile_within_six_and_long_reach_three_more() {
    let mut w = world(true);
    let player = w.state.player;
    let goblin = one(&w, "goblin");
    lull(&mut w, goblin);
    let at = |w: &mut World, x: i32, missile: bool| {
        w.state.actors.get_mut(&goblin).expect("goblin").pos = Pos::new(1 + x, 2);
        w.sneaking(player, goblin, missile)
    };
    assert!(at(&mut w, 6, true));
    assert!(!at(&mut w, 7, true), "a shot from too far");
    assert!(at(&mut w, 7, false), "a blow, however far it reaches");
    w.player_mut().rare_mut().talents.take("long_reach", None);
    assert!(at(&mut w, 9, true));
    assert!(!at(&mut w, 10, true));
}

#[test]
fn a_stunned_foe_is_sneak_attacked_though_it_sees_you() {
    let mut w = world(true);
    let player = w.state.player;
    let goblin = one(&w, "goblin");
    // Awake, in the light, hunting the player: aware.
    w.state
        .actors
        .get_mut(&goblin)
        .expect("goblin")
        .mind
        .last_seen = Some(Pos::new(1, 1));
    assert!(!w.sneaking(player, goblin, false));
    let stunned = w.content.status_id("stunned").expect("stunned");
    let def = w.content.status(stunned).clone();
    let actor = w.state.actors.get_mut(&goblin).expect("goblin");
    actor.effects.add(stunned, &def, 1, None);
    assert!(w.sneaking(player, goblin, false));
}

#[test]
fn a_sneak_attack_that_hits_marks_dexterity_and_draws_nothing() {
    let mut w = world(true);
    let player = w.state.player;
    assert!(w.trains(Use::SneakAttack), "Dexterity trains on it");
    let hit = Some(Blow {
        strike: Strike::Hit { critical: false },
        damage: 2,
        kind: None,
    });
    let gameplay = crate::test_support::draws(&w);
    let training = w.state.training.clone();
    for _ in 0..40 {
        w.ambushed((player, player), true, hit);
    }
    assert_eq!(crate::test_support::draws(&w), gameplay, "no gameplay draw");
    assert_ne!(w.state.training, training, "the training stream");
    // A seen blow, or a miss, marks nothing.
    let training = w.state.training.clone();
    w.ambushed((player, player), false, hit);
    w.ambushed((player, player), true, Some(Blow::missed(None)));
    assert_eq!(w.state.training, training);
}

#[test]
fn a_spell_that_rolls_to_hit_sneak_attacks_as_a_shot_does() {
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/spells/arcane_bolt.toml",
        "[[spell]]\ncomponents = [\"verbal\", \"somatic\"]\nid = \"arcane_bolt\"\nname = \"Arcane bolt\"\ndescription = \"x\"\n\
         difficulty = 14\nschool = \"evocation\"\nkind = \"damage\"\ndamage_type = \"force\"\n\
         shape = \"ray\"\nresolution = \"attack\"\nrange = 10\ndamage = \"3d6\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("the spell loads"));
    let mut base = world_with(content, "wizard");
    reach(&mut base, 18);
    crate::world::magic::caster_tests::learn(&mut base, "arcane_bolt");
    let target = kobold(&mut base, 3, 10_000);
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
    base.player_mut()
        .rare_mut()
        .talents
        .take("long_reach", None);
    assert_eq!(harm(&base, 7), near, "Long reach");
}
