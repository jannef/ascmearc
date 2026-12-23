//! The special-room draw (`special.rs`): the features' slices of a draw by their weights, a
//! dungeon's favoured and banned features, a feature added to the data turning up where no
//! dungeon names it, a floor's budget, and every generated floor's count. Each draw is rigged
//! ([`rigged_stream`]) at the edges of the slice it should land in.

use super::special::{self, draw};
use super::*;
use crate::content::{ContentFiles, RoomEffectDef, RoomEffectId, SpecialRoom};
use crate::test_support::{CONTENT, rigged_stream};
use proptest::prelude::{ProptestConfig, TestCaseError, prop_assert, prop_assert_eq, proptest};

/// The built-in content with one more feature, `extra` (an `[[effect]]` body after its id, name,
/// mark, and enter line), at the end of `room_effects.toml`.
fn with_feature(extra: &str) -> Content {
    let mut files = ContentFiles::builtin();
    files.flatten_table("room_effects");
    files.edit_table("room_effects", |text| {
        format!(
            "{text}\n[[effect]]\nid = \"glittering\"\nname = \"glittering hall\"\nmark = \"z\"\n\
             enter = \"It glitters.\"\n{extra}"
        )
    });
    Content::load(&files).expect("fixture content")
}

/// Each of `pool` with the slice of `0..total` a draw of its weights gives it: its first and
/// its last value, in the pool's order (`Rng::weighted`).
fn slices(pool: &[(RoomEffectId, u32)]) -> Vec<(RoomEffectId, u32, u32)> {
    let mut sum = 0;
    let mut out = Vec::new();
    for &(id, w) in pool {
        if w > 0 {
            out.push((id, sum, sum + w - 1));
        }
        sum += w;
    }
    out
}

/// The features a draw by weight walks when nothing is favoured: every one not banned nor a
/// hidden cave (made by its own step), in effect order, with its weight.
fn by_weight(content: &Content, odds: &RoomOdds) -> Vec<(RoomEffectId, u32)> {
    let effects = content.room_effects();
    (0..effects.defs().len())
        .map(|i| RoomEffectId(i as u8))
        .filter(|&id| effects.get(id).cave.is_none() && !odds.bans(id))
        .filter(|&id| odds.share(id).is_none())
        .map(|id| (id, u32::from(effects.get(id).weight)))
        .collect()
}

/// A stream whose first draw below `n` is `at`.
fn first_below(n: u32, at: u32) -> Rng {
    rigged_stream("special_tests", |r| r.below(n) == at)
}

/// A stream whose draw below 100 is `share` and whose next below `n` is `at`.
fn past_shares(share: u32, (n, at): (u32, u32)) -> Rng {
    rigged_stream("special_tests", |r| {
        r.below(100) == share && r.below(n) == at
    })
}

fn id(name: &str) -> RoomEffectId {
    CONTENT.room_effects().id(name).expect(name)
}

/// Odds favouring teeming with 15 and altar with 35, and banning sanctuary.
fn odds() -> RoomOdds {
    RoomOdds {
        chance: 25,
        per_level: 2,
        favoured: vec![(id("teeming"), 15), (id("altar"), 35)],
        banned: vec![id("sanctuary")],
    }
}

#[test]
fn each_feature_is_drawn_by_the_slice_its_weight_takes() {
    let effects = CONTENT.room_effects();
    let odds = RoomOdds::shared(effects);
    let pool = by_weight(&CONTENT, &odds);
    let total: u32 = pool.iter().map(|(_, w)| w).sum();
    for (want, lo, hi) in slices(&pool) {
        for at in [lo, hi] {
            let got = draw(effects, &odds, &mut first_below(total, at), |_| true);
            assert_eq!(got, Some(want), "{} at {at}", effects.get(want).id);
        }
    }
}

#[test]
fn a_feature_of_weight_nothing_is_never_drawn() {
    // A hearth: only a hand-made level places it.
    let effects = CONTENT.room_effects();
    let hearth = effects.id("hearth").expect("hearth");
    assert_eq!(effects.get(hearth).weight, 0);
    let odds = RoomOdds::shared(effects);
    let only = |e: &RoomEffectDef| e.id == "hearth";
    let mut rng = Rng::stream(0, "special_tests");
    assert_eq!(draw(effects, &odds, &mut rng, only), None);
}

#[test]
fn a_favoured_feature_takes_its_share_of_the_first_draw_in_effect_order() {
    let effects = CONTENT.room_effects();
    let odds = odds();
    // In effect order: teeming (080) before altar (190).
    assert!(id("teeming").0 < id("altar").0);
    for (at, want) in [
        (0, "teeming"),
        (14, "teeming"),
        (15, "altar"),
        (49, "altar"),
    ] {
        let got = draw(effects, &odds, &mut first_below(100, at), |_| true);
        assert_eq!(got, Some(id(want)), "at {at}");
    }
}

#[test]
fn past_the_favoured_shares_the_others_are_drawn_by_their_weights() {
    let effects = CONTENT.room_effects();
    let odds = odds();
    let pool = by_weight(&CONTENT, &odds);
    let total: u32 = pool.iter().map(|(_, w)| w).sum();
    let (_, lo, hi) = (slices(&pool).into_iter())
        .find(|(e, _, _)| *e == id("hoard"))
        .expect("hoard is drawn by weight");
    for (share, at) in [(50, lo), (99, hi)] {
        let mut rng = past_shares(share, (total, at));
        assert_eq!(draw(effects, &odds, &mut rng, |_| true), Some(id("hoard")));
    }
}

#[test]
fn a_banned_feature_is_never_drawn() {
    let effects = CONTENT.room_effects();
    let only = |e: &RoomEffectDef| e.id == "sanctuary";
    let mut rng = Rng::stream(0, "special_tests");
    assert_eq!(draw(effects, &odds(), &mut rng, only), None);
    let shared = RoomOdds::shared(effects);
    assert_eq!(
        draw(effects, &shared, &mut rng, only),
        Some(id("sanctuary"))
    );
}

#[test]
fn when_every_eligible_feature_is_favoured_their_shares_alone_decide() {
    // Teeming 10 and altar 30: a first draw past 40 draws again by those shares, out of 40.
    let effects = CONTENT.room_effects();
    let all = RoomOdds {
        favoured: vec![(id("teeming"), 10), (id("altar"), 30)],
        ..odds()
    };
    let only = |e: &RoomEffectDef| ["teeming", "altar"].contains(&e.id.as_str());
    for ((share, at), want) in [
        ((40, 0), "teeming"),
        ((99, 9), "teeming"),
        ((40, 10), "altar"),
    ] {
        let mut rng = past_shares(share, (40, at));
        assert_eq!(
            draw(effects, &all, &mut rng, only),
            Some(id(want)),
            "{share} {at}"
        );
    }
}

#[test]
fn with_nothing_eligible_nothing_is_drawn() {
    let mut rng = Rng::stream(0, "special_tests");
    let before = rng.clone();
    assert_eq!(
        draw(CONTENT.room_effects(), &odds(), &mut rng, |_| false),
        None
    );
    assert_eq!(rng, before, "no draw");
}

#[test]
fn a_new_feature_is_drawn_in_a_dungeon_that_never_names_it() {
    let content = with_feature("weight = 30\n");
    let effects = content.room_effects();
    let odds = (content.dungeon("fyrdelf").expect("Fyrdelf"))
        .room_odds(1)
        .expect("odds");
    let glittering = effects.id("glittering").expect("the new feature");
    let favoured: u32 = odds.favoured.iter().map(|(_, s)| u32::from(*s)).sum();
    let pool = by_weight(&content, odds);
    let total: u32 = pool.iter().map(|(_, w)| w).sum();
    let (_, lo, _) = (slices(&pool).into_iter())
        .find(|(e, _, _)| *e == glittering)
        .expect("drawn by weight in the delf");
    let mut rng = past_shares(favoured, (total, lo));
    assert_eq!(draw(effects, odds, &mut rng, |_| true), Some(glittering));
}

#[test]
fn a_dungeons_favoured_shares_stay_whatever_features_are_added() {
    let content = with_feature("weight = 30\n");
    let shares = |content: &Content| {
        let delf = content.dungeon("fyrdelf").expect("Fyrdelf");
        let odds = delf.room_odds(1).expect("odds");
        let named = |id: RoomEffectId| content.room_effect(id).id.clone();
        (odds.favoured.iter())
            .map(|(id, s)| (named(*id), *s))
            .collect::<Vec<_>>()
    };
    assert_eq!(shares(&content), shares(&CONTENT));
    assert!(shares(&content).contains(&("armoury".to_string(), 20)));
}

/// How many special rooms a floor under the shared odds makes when its draws come out `at`.
fn budgeted(at: &[u32]) -> usize {
    let odds = RoomOdds::shared(CONTENT.room_effects());
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let canvas = Canvas::new(&CONTENT, pal, (&odds, None), Vec::new(), (40, 20));
    let mut rng = rigged_stream("special_tests", |r| at.iter().all(|&a| r.below(100) == a));
    special::budget(&canvas, &mut rng)
}

#[test]
fn a_floor_makes_a_special_room_when_its_draw_falls_under_the_chance() {
    let odds = RoomOdds::shared(CONTENT.room_effects());
    let chance = u32::from(odds.chance);
    let all = vec![0; usize::from(odds.per_level)];
    assert_eq!(budgeted(&[chance - 1, chance]), 1);
    assert_eq!(budgeted(&[chance]), 0);
    assert_eq!(
        budgeted(&all),
        usize::from(odds.per_level),
        "never past per_level"
    );
}

/// The built-in content with the shared odds' `chance` at `chance` and `edit` applied to the
/// dungeons.
fn at_chance(chance: u8, edit: impl Fn(&str) -> String) -> Content {
    let mut files = ContentFiles::builtin();
    files.flatten_table("room_effects");
    files.edit_table("room_effects", |text| {
        let at = text.find("\nchance = ").expect("the shared chance") + 1;
        let end = at + text[at..].find('\n').expect("its line");
        format!("{}chance = {chance}{}", &text[..at], &text[end..])
    });
    files.edit_table("dungeons", edit);
    Content::load(&files).expect("fixture content")
}

/// Every generated floor of every branch holds at most its `per_level` special rooms (a hidden
/// cave is its own step's, not drawn), a castle's roles counted; a floor whose chance is sure
/// holds exactly that many.
fn every_floor_holds_its_share(content: &Content, seed: u64) -> Result<(), TestCaseError> {
    for dungeon in content.dungeons() {
        let campaign = dungeon.campaign.as_deref().unwrap_or("showcase");
        let depth = dungeon.endless.map_or(dungeon.depth, |_| 2);
        for floor in 1..=depth {
            let id = match dungeon.portal {
                Some(_) => dungeon.pit_level_id(1, floor),
                None => dungeon.level_id(floor),
            };
            // A castle's roof holds no rooms (`castle/roof.rs`).
            if dungeon.is_roof(floor) {
                continue;
            }
            let (Some(odds), Ok(level)) = (
                dungeon.room_odds(floor),
                generate(content, (campaign, seed), &id, None),
            ) else {
                continue;
            };
            let effects = content.room_effects();
            let drawn = (level.rooms.iter())
                .filter(|r| effects.get(r.effect).cave.is_none())
                .count();
            let most = usize::from(odds.per_level);
            prop_assert!(drawn <= most, "{id} seed {seed}: {drawn} rooms");
            if odds.chance >= 100 {
                prop_assert_eq!(drawn, most, "{} seed {}", id, seed);
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3))]

    #[test]
    fn every_floor_holds_its_share_of_special_rooms(seed: u64) {
        every_floor_holds_its_share(&CONTENT, seed)?;
        every_floor_holds_its_share(&at_chance(100, str::to_string), seed)?;
    }
}

/// Seeds the property above failed on: Fyrdelf 12's way up from Ūtgang stood in its sealed room
/// (#3817); Heretogaburg 4's treasure room had a breach too wide to hide (#4045).
#[test]
fn seeds_once_failed_hold_their_share() {
    let content = at_chance(100, str::to_string);
    for seed in [16_041_350_043_853_573_654, 15_770_364_926_505_556_140] {
        every_floor_holds_its_share(&content, seed).unwrap();
    }
}

/// What [`special::fill`] tries on a canvas of depths:1 under the shared odds with one room to
/// make and five spots, `makes` saying which tries make it: each try's kind and spot.
fn tries(makes: impl Fn(&[(RoomEffectId, usize)]) -> bool) -> Vec<(RoomEffectId, usize)> {
    let odds = RoomOdds::shared(CONTENT.room_effects());
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let mut canvas = Canvas::new(&CONTENT, pal, (&odds, None), Vec::new(), (40, 20));
    let mut rng = Rng::stream(0, "special_tests");
    let mut tried = Vec::new();
    special::fill(&mut canvas, &mut rng, (1, 5), |canvas, _, effect, spot| {
        tried.push((effect, spot));
        let made = makes(&tried);
        if made {
            let at = Pos::new(2, 2);
            canvas.rooms.push(SpecialRoom::rect(effect, at, at));
        }
        made
    });
    tried
}

#[test]
fn a_drawn_kind_is_tried_in_every_spot_until_one_makes_it() {
    let tried = tries(|t| t.len() == 5);
    let mut spots: Vec<usize> = tried.iter().map(|&(_, s)| s).collect();
    spots.sort_unstable();
    assert_eq!(spots, [0, 1, 2, 3, 4], "every spot once");
    assert!(tried.iter().all(|&(e, _)| e == tried[0].0), "one kind");
}

#[test]
fn a_kind_made_nowhere_is_set_aside_and_another_drawn() {
    let tried = tries(|t| t.last().map(|l| l.0) != Some(t[0].0));
    let (first, rest) = tried.split_at(5);
    assert!(first.iter().all(|&(e, _)| e == first[0].0));
    assert!(!rest.is_empty() && rest.iter().all(|&(e, _)| e != first[0].0));
}
