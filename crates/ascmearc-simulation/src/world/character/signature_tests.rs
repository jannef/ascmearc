//! The layer bosses' signature gifts (P4): each corpse's
//! own gift held after the meal, its stats moved, its resistance totals; the two wyrms' sums
//! (uncapped totals, 75 effective); one Fire breath, the larger; the abilities' source.

use crate::ability::{Ability, Source};
use crate::content::{GiftTier, SignActive};
use crate::dump::{self, Layer};
use crate::stats::Stat;
use crate::test_support::times_said;
use crate::world::character::craving_tests::eat;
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

/// The player's resistance total to `damage` (uncapped) and what of it counts.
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
fn the_two_wyrms_sum_and_a_hundred_counts_as_seventy_five() {
    let mut w = eater();
    let gift = |w: &World, id: &str| w.content.talents().id(id).expect(id);
    let rime = gift(&w, "rime_blooded");
    w.bestow_gift(rime);
    // A hundred to cold: 75 of it counts, and no immunity; fire is 25 worse.
    assert_eq!(resists(&w, "cold"), (100, 75));
    assert_eq!(resists(&w, "fire"), (-25, -25));
    // Hate-wyrm's heart's cold −25 is the curse the surplus covers: still 75 to cold.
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
    // One row, and the sign's: a sign talent gives it too.
    let view = w.perception();
    let rows: Vec<_> = (view.abilities().into_iter())
        .filter(|o| o.ability == Ability::Sign(SignActive::FireBreath))
        .collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].source, Source::Sign);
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

#[test]
fn a_breath_only_a_gift_gives_is_listed_as_profane() {
    let mut w = eater();
    let heart = w
        .content
        .talents()
        .id("hate_wyrms_heart")
        .expect("the gift");
    w.bestow_gift(heart);
    let rows = dump::layer_rows(&w, Layer::Abilities);
    assert!(
        rows.iter().any(|r| r == "Fire breath (profane): a cell"),
        "{rows:?}"
    );
    // Its own group, after the birth sign's and before the class's.
    let sources: Vec<Source> = w
        .perception()
        .abilities()
        .iter()
        .map(|o| o.source)
        .collect();
    assert!(sources.is_sorted(), "{sources:?}");
}
