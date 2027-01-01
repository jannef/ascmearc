//! The layer bosses' signature gifts (P4): each corpse's
//! own gift held after the meal, its stats moved, its resistance totals; the two wyrms' sums
//! (all of it counting, 100 immune); one Fire breath, the larger; the abilities' source.

use crate::ability::Ability;
use crate::content::{GiftTier, SignActive};
use crate::stats::Stat;
use crate::test_support::times_said;
use crate::object::Stack;
use crate::world::character::craving_tests::eat;
use crate::world::test_actors::{bare_warrior, object, wear};
use crate::world::*;

/// A human warrior in the pantry.
fn eater() -> World {
    let pantry = crate::world::character::craving_tests::pantry();
    pantry.character("human,warrior").kit().seed(7).world()
}

/// Records every drawn gift as had by the player, so a meal's draws find nothing and only its
/// signature takes.
fn empty_the_table(w: &mut World) {
    for tier in [GiftTier::Dire, GiftTier::Greater, GiftTier::Lesser] {
        let all: Vec<_> = (w.content.profane().iter())
            .filter(|g| g.tier == tier && g.drawn())
            .map(|g| g.talent)
            .collect();
        // Recorded as had, never taken: thirteen taken would doom the eater (`profane_taken.rs`).
        for t in all {
            let id = w.content.talents().get(t).id.clone();
            w.state.gifts_received.insert(id);
        }
    }
    for tier in GiftTier::ALL {
        assert_eq!(w.gift_pool(tier).0, 0, "{tier:?} emptied");
    }
}

fn holds(w: &World, id: &str) -> bool {
    let me = w.state.player();
    me.rare().talents.has(id) && me.rare().boons.iter().any(|b| b.id == id)
}

fn kind(w: &World, id: &str) -> crate::content::DamageTypeId {
    w.content.damage_type_id(id).expect(id)
}

/// The player's resistance total to `damage` and what it reads as.
fn resists(w: &World, damage: &str) -> (i32, i32) {
    let all = w.resistances_of(w.state.player);
    let k = Some(kind(w, damage));
    (all.total(k), all.get(k))
}

/// Every corpse that has a signature gives it, though nothing is left to draw.
#[test]
fn each_corpse_gives_its_signature() {
    let content = eater().content().clone();
    let mut signatures = 0;
    for creature in content.creature_defs() {
        let Some(gift) = (creature.on_eat.as_ref()).and_then(|e| e.gives.as_deref()) else {
            continue;
        };
        let boss = &creature.id;
        let mut w = eater();
        empty_the_table(&mut w);
        eat(&mut w, boss);
        assert!(holds(&w, gift), "{boss}: {gift}");
        assert!(
            times_said(&w, "Nothing more of it will take in you.") > 0,
            "{boss}"
        );
        assert_eq!(times_said(&w, "You vomit!"), 0, "{boss}: it always takes");
        signatures += 1;
    }
    assert!(signatures >= 10, "{signatures}");
}

/// A signature's stats and resistances land in the player.
#[test]
fn the_hrimwyrms_signature_hardens_against_cold_and_softens_against_fire() {
    let mut w = eater();
    empty_the_table(&mut w);
    let before = w.state.player().stats;
    let (cold, fire) = (resists(&w, "cold").0, resists(&w, "fire").0);
    eat(&mut w, "hrimwyrm");
    let after = w.state.player().stats;
    for stat in Stat::ALL {
        let more = matches!(stat, Stat::Strength | Stat::Toughness);
        assert_eq!(
            after.score(stat),
            before.score(stat) + u8::from(more),
            "{stat:?}"
        );
    }
    assert!(resists(&w, "cold").0 > cold && resists(&w, "fire").0 < fire);
}

#[test]
fn a_signature_once_had_is_not_given_again() {
    let mut w = eater();
    empty_the_table(&mut w);
    eat(&mut w, "gnaegan");
    assert!(holds(&w, "rat_kings_court"));
    let court = w.content.talents().id("rat_kings_court").expect("the gift");
    assert!(w.rescind(w.state.player, court));
    let said = |w: &World| {
        (w.messages().iter())
            .filter(|m| m.text == "You are Rat-king's court.")
            .count()
    };
    assert_eq!(said(&w), 1);
    // A second corpse: the signature is lost for good, and nothing is said of it.
    eat(&mut w, "gnaegan");
    assert!(!holds(&w, "rat_kings_court"));
    assert_eq!(said(&w), 1);
}

#[test]
fn the_storm_wrights_corpse_teaches_decipher_script_beside_its_gift() {
    let mut w = eater();
    let id = w.content().skill_id("decipher_script").expect("the skill");
    assert_eq!(w.state.player().skills.value(id), None);
    eat(&mut w, "ligetdry");
    assert_eq!(w.state.player().skills.value(id), Some(10));
    assert!(holds(&w, "storm_wrights_marrow"));
}

#[test]
fn the_two_wyrms_sum_and_a_hundred_is_immunity() {
    let mut w = eater();
    let gift = |w: &World, id: &str| w.content.talents().id(id).expect(id);
    let rime = gift(&w, "rime_blooded");
    w.bestow_gift(rime);
    assert_eq!(resists(&w, "cold"), (100, 100));
    assert_eq!(resists(&w, "fire"), (-25, -25));
    // Hate-wyrm's heart's cold −25 takes the immunity away.
    let heart = gift(&w, "hate_wyrms_heart");
    w.bestow_gift(heart);
    assert_eq!(resists(&w, "cold"), (75, 75));
    assert_eq!(resists(&w, "fire"), (75, 75));
}

#[test]
fn a_wyverns_breath_and_the_hate_wyrms_heart_are_one_breath_the_larger() {
    let mut w = eater();
    w.player_takes("fire_breath", None);
    let small = w
        .state
        .player()
        .talent_mods(&w.content)
        .sign
        .breaths
        .get(&SignActive::FireBreath)
        .cloned();
    let small = small.expect("the Wyvern's breath");
    let heart = w
        .content
        .talents()
        .id("hate_wyrms_heart")
        .expect("the gift");
    w.bestow_gift(heart);
    let mods = w.state.player().talent_mods(&w.content);
    let breath = mods
        .sign
        .breaths
        .get(&SignActive::FireBreath)
        .expect("a breath");
    assert!(breath.bolt.damage.mean_x2() > small.bolt.damage.mean_x2());
    assert_eq!(breath.bolt.length, 10);
    // One row, though two give it.
    let view = w.perception();
    let rows: Vec<_> = (view.abilities().into_iter())
        .filter(|o| o.ability == Ability::Sign(SignActive::FireBreath))
        .collect();
    assert_eq!(rows.len(), 1);
    // Taken the other way round, the larger all the same.
    let mut w = eater();
    w.bestow_gift(heart);
    w.player_takes("fire_breath", None);
    let mods = w.state.player().talent_mods(&w.content);
    assert_eq!(
        mods.sign
            .breaths
            .get(&SignActive::FireBreath)
            .map(|b| b.bolt.length),
        Some(10)
    );
}

/// Siegmund's corpse puts the sword in the eater's hands once, and his gift lengthens every
/// sword's blow and no other weapon's.
#[test]
fn siegmunds_meal_teaches_the_sword_and_his_gift_rides_every_sword() {
    let mut w = eater();
    empty_the_table(&mut w);
    let table = w.content.weapon_skills();
    let ids = ["great_blades", "great_weapon"].map(|s| table.id(s).expect(s));
    let values = |w: &World| ids.map(|id| w.state.player().weapon_skills.value(id));
    let before = values(&w);
    eat(&mut w, "siegmund");
    assert!(holds(&w, "wolf_childs_arm"));
    assert_eq!(values(&w), before.map(|v| v + 20));
    for (weapon, more) in [("long_sword", 1), ("mace", 0)] {
        let mut w = bare_warrior();
        let (player, stack) = (w.state.player, Stack::new(object(&w, weapon), 1));
        wear(&mut w, player, stack);
        let riders = |w: &World| w.state.player().melee(&w.content).riders.len();
        let before = riders(&w);
        let gift = w.content.talents().id("wolf_childs_arm").expect("the gift");
        w.bestow_gift(gift);
        assert_eq!(riders(&w), before + more, "{weapon}");
    }
}

/// Donner's gift: every melee blow may stun, a weapon's as well as a fist's.
#[test]
fn donners_gift_stuns_with_any_blow() {
    let mut w = bare_warrior();
    let gift = w.content.talents().id("thunders_marrow").expect("the gift");
    w.bestow_gift(gift);
    let stuns = |w: &World| {
        let stunned = OnHit::status(w.content.status_id("stunned").expect("there"), 15, 1);
        w.state.player().melee(&w.content).on_hit.contains(&stunned)
    };
    assert!(stuns(&w), "with a fist");
    let (player, mace) = (w.state.player, Stack::new(object(&w, "mace"), 1));
    wear(&mut w, player, mace);
    assert!(stuns(&w), "with a mace");
}

/// Hagen's gift: what puts others out of a fight never lays hold of the eater, and one unnoticed
/// does not catch them off their guard.
#[test]
fn hagens_gift_keeps_the_eater_awake() {
    let mut w = eater();
    empty_the_table(&mut w);
    eat(&mut w, "hagen");
    assert!(holds(&w, "the_unsleeping"));
    let player = w.state.player;
    for status in ["stunned", "asleep", "frightened"] {
        let id = w.content.status_id(status).expect(status);
        w.afflict(player, id, 3, None, &mut Vec::new());
        assert!(!w.state.player().effects.has(id), "{status}");
    }
    let mods = w.state.player().talent_mods(&w.content);
    assert!(mods.defence.never_unaware);
}

/// Fricka's gift: what is good in a deed counts as ever, what is evil counts twice.
#[test]
fn frickas_gift_doubles_what_pulls_toward_evil() {
    let moved = |gift: bool, amount: i32| {
        let mut w = eater();
        if gift {
            let oath = w.content.talents().id("oath_bound").expect("the gift");
            w.bestow_gift(oath);
        }
        let player = w.state.player;
        let score = |w: &World| w.state.player().rare().alignment.expect("a score").get();
        let before = score(&w);
        w.shift_alignment(player, amount);
        score(&w) - before
    };
    assert_eq!(moved(true, 100), moved(false, 100));
    assert_eq!(moved(true, -100), moved(false, -200));
}

/// Wotan's corpse: three skills the eater lacked, ten rises, and nothing past the cap.
#[test]
fn wotans_meal_hands_out_skills_within_the_cap() {
    let mut w = eater();
    empty_the_table(&mut w);
    let content = w.content.clone();
    let values = |w: &World| -> Vec<u16> {
        let me = w.state.player();
        let skills = (content.skill_ids()).map(|(id, _)| me.skills.value(id).unwrap_or(0));
        let weapons = (content.weapon_skills().ids()).map(|(id, _)| me.weapon_skills.value(id));
        skills.chain(weapons).collect()
    };
    let before = values(&w);
    eat(&mut w, "wotan");
    let after = values(&w);
    let new = (before.iter().zip(&after)).filter(|(b, a)| **b == 0 && **a > 0);
    assert_eq!(new.count(), 3);
    let more = after.iter().sum::<u16>() - before.iter().sum::<u16>();
    assert!((30 + 20..=30 + 120).contains(&more), "{more}");
    // Skilled as can be, the eater learns nothing more, and the meal still goes down.
    for (id, _) in content.skill_ids() {
        w.player_mut().edit(&content).add_skill(id, 100);
    }
    let weapons: Vec<_> = content.weapon_skills().ids().map(|(id, _)| id).collect();
    for id in weapons {
        w.player_mut().weapon_skills.raise(id, 100);
    }
    eat(&mut w, "wotan");
    assert!(values(&w).iter().all(|v| *v == 100));
}

/// The given eye: in the dark below and by day on the land, less far.
#[test]
fn the_given_eye_shortens_the_sight() {
    let w = eater();
    let gift = w.content.talents().id("the_given_eye").expect("the gift");
    let mut given = w.clone();
    given.bestow_gift(gift);
    let percent = |w: &World| {
        let mods = w.state.player().talent_mods(&w.content);
        (mods.senses.sight_percent, mods.magic.mana_regen_percent)
    };
    assert_eq!(percent(&w), (0, 0));
    assert_eq!(percent(&given), (-40, 100));
}
