//! The special-room draw (`special.rs`): the features' slices of a draw by their weights, a
//! dungeon's favoured and banned features, a feature added to the data turning up where no
//! dungeon names it, and the whole-level version. Each draw is rigged
//! ([`rigged_stream`]) at the edges of the slice it should land in.

use super::special::{self, draw, pick};
use super::*;
use crate::content::{ContentFiles, RoomEffectDef, SpecialRoom};
use crate::test_support::{CONTENT, rig_level, rigged_stream};
use proptest::prelude::{ProptestConfig, TestCaseError, prop_assert, prop_assert_eq, proptest};

/// The built-in content with one more feature, `extra` (an `[[effect]]` body after its id, name,
/// mark, and enter line), at the end of `room_effects.toml`, and the shared `chance` at `chance`.
fn with_feature(extra: &str, chance: u8) -> Content {
    let mut files = ContentFiles::builtin();
    files.flatten_table("room_effects");
    files.edit_table("room_effects", |text| {
        let text = text.replace("chance = 12\n", &format!("chance = {chance}\n"));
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

/// Odds favouring hushed with 15 and flooded with 35, and banning sanctuary.
fn odds() -> RoomOdds {
    RoomOdds {
        chance: 25,
        per_level: 2,
        favoured: vec![(id("hushed"), 15), (id("flooded"), 35)],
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
    // In effect order: hushed (030) before flooded (050).
    assert!(id("hushed").0 < id("flooded").0);
    for (at, want) in [
        (0, "hushed"),
        (14, "hushed"),
        (15, "flooded"),
        (49, "flooded"),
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
        .find(|(e, _, _)| *e == id("shadowed"))
        .expect("shadowed is drawn by weight");
    for (share, at) in [(50, lo), (99, hi)] {
        let mut rng = past_shares(share, (total, at));
        assert_eq!(
            draw(effects, &odds, &mut rng, |_| true),
            Some(id("shadowed"))
        );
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
    // Hushed 10 and flooded 30: a first draw past 40 draws again by those shares, out of 40.
    let effects = CONTENT.room_effects();
    let all = RoomOdds {
        favoured: vec![(id("hushed"), 10), (id("flooded"), 30)],
        ..odds()
    };
    let only = |e: &RoomEffectDef| ["hushed", "flooded"].contains(&e.id.as_str());
    for ((share, at), want) in [
        ((40, 0), "hushed"),
        ((99, 9), "hushed"),
        ((40, 10), "flooded"),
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
    let content = with_feature("weight = 30\n", 12);
    let effects = content.room_effects();
    let odds = (content.dungeon("fennmynster").expect("Fennmynster"))
        .room_odds(1)
        .expect("odds");
    let glittering = effects.id("glittering").expect("the new feature");
    let favoured: u32 = odds.favoured.iter().map(|(_, s)| u32::from(*s)).sum();
    let pool = by_weight(&content, odds);
    let total: u32 = pool.iter().map(|(_, w)| w).sum();
    let (_, lo, _) = (slices(&pool).into_iter())
        .find(|(e, _, _)| *e == glittering)
        .expect("drawn by weight in the fen");
    let mut rng = past_shares(favoured, (total, lo));
    assert_eq!(draw(effects, odds, &mut rng, |_| true), Some(glittering));
}

#[test]
fn a_dungeons_favoured_shares_stay_whatever_features_are_added() {
    let content = with_feature("weight = 30\n", 12);
    let shares = |content: &Content| {
        let fen = content.dungeon("fennmynster").expect("Fennmynster");
        let odds = fen.room_odds(1).expect("odds");
        let named = |id: RoomEffectId| content.room_effect(id).id.clone();
        (odds.favoured.iter())
            .map(|(id, s)| (named(*id), *s))
            .collect::<Vec<_>>()
    };
    assert_eq!(shares(&content), shares(&CONTENT));
    assert!(shares(&content).contains(&("flooded".to_string(), 35)));
}

/// A canvas of depths:1 whose odds favour `glittering` alone.
fn glittering_pick(content: &Content, at: u32) -> Option<(RoomEffectId, bool)> {
    let glittering = content.room_effects().id("glittering").expect("glittering");
    let odds = RoomOdds {
        chance: 100,
        per_level: 1,
        favoured: vec![(glittering, 100)],
        banned: Vec::new(),
    };
    let pal = Palette::resolve(content).expect("palette");
    let canvas = Canvas::new(content, pal, (&odds, None), Vec::new(), (40, 20));
    // The favoured draw (any value: its share is all of it), then the level chance's.
    let mut rng = rigged_stream("special_tests", |r| {
        r.below(100);
        r.below(100) == at
    });
    pick(&canvas, &mut rng, 40, |_| true)
}

#[test]
fn a_feature_covers_the_whole_level_when_its_level_chance_comes_up() {
    let content = with_feature(
        "weight = 100\nlevel_chance = 40\npervade = \"Glitters.\"\nlight = 80\n",
        100,
    );
    let glittering = content.room_effects().id("glittering").expect("glittering");
    assert_eq!(glittering_pick(&content, 39), Some((glittering, true)));
    assert_eq!(glittering_pick(&content, 40), Some((glittering, false)));
}

#[test]
fn a_feature_without_a_level_chance_never_covers_the_level() {
    let content = with_feature("weight = 100\n", 100);
    let glittering = content.room_effects().id("glittering").expect("glittering");
    assert_eq!(glittering_pick(&content, 0), Some((glittering, false)));
}

#[test]
fn a_level_the_feature_covers_keeps_its_rooms_plain_of_it() {
    let content = with_feature(
        "weight = 100\nlevel_chance = 100\npervade = \"Everything glitters.\"\nlight = 80\n",
        100,
    );
    let glittering = content.room_effects().id("glittering").expect("glittering");
    let (_, level) = rig_level(&content, ("showcase", "depths:1"), Some("hub"), |_, l| {
        l.pervading == Some(glittering)
    });
    assert!(level.rooms.iter().all(|r| r.effect != glittering));
}

/// Whether the next room of a level with `taken` special rooms already is tried special
/// (`special::roll`), the shared odds' chance and per level read from data, its draw `at`.
fn rolled(taken: usize, at: u32) -> bool {
    let odds = RoomOdds::shared(CONTENT.room_effects());
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let mut canvas = Canvas::new(&CONTENT, pal, (&odds, None), Vec::new(), (40, 20));
    for i in 0..taken {
        let at = Pos::new(2 + 4 * i as i32, 2);
        canvas.rooms.push(SpecialRoom::rect(id("hushed"), at, at));
    }
    let mut rng = rigged_stream("special_tests", |r| r.below(100) == at);
    special::roll(&canvas, &mut rng)
}

#[test]
fn a_room_is_tried_special_when_its_draw_falls_under_the_chance() {
    let chance = u32::from(RoomOdds::shared(CONTENT.room_effects()).chance);
    assert!(rolled(0, chance - 1));
    assert!(!rolled(0, chance));
}

#[test]
fn no_room_is_tried_special_once_the_level_has_its_per_level() {
    let per_level = usize::from(RoomOdds::shared(CONTENT.room_effects()).per_level);
    assert!(rolled(per_level - 1, 0));
    assert!(!rolled(per_level, 0));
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

#[test]
fn a_drawn_kind_is_tried_in_every_room_until_one_fits() {
    // Treasure rooms fit about one room in three: drawn first, every rooms floor gets one.
    let content = at_chance(100, |text| {
        text.replace(
            "danger = 1\n# Only its patrols",
            "danger = 1\nroom_effects = { favoured = { treasury = 100 } }\n# Only its patrols",
        )
    });
    let treasury = content.room_effects().id("treasury").expect("treasury");
    for seed in 1..=8 {
        let level = generate(&content, ("showcase", seed), "depths:1", None).expect("generates");
        let effects: Vec<_> = level.rooms.iter().map(|r| r.effect).collect();
        assert_eq!(effects, [treasury], "seed {seed}");
    }
}
