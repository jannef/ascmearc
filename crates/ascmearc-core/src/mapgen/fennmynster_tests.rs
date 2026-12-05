//! Fennmynster, the Ascmearc's first hidden dungeon (#338; docs/design/campaign.md §7): the
//! branch's floors and danger, its population (its floors' snapshots are the minster's, `minster_tests.rs`), its raised odds of
//! flooded rooms and its lack of shops, the hidden way in in Micelfenn, and the sunken crypt its
//! bottom names, stamped there for certain and nowhere else.

use super::*;
use crate::World;
use crate::action::parse_actions;
use crate::content::ContentFiles;
use crate::replay::Replay;
use crate::test_support::stand_at;
use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

/// Built-in content with nobody hungering.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    // Nobody met on the way: the trips test the ways in (`ascmearc_encounter_tests`).
    files.remove_encounter_tables();
    Arc::new(Content::load(&files).expect("builtin content"))
});

/// Fennmynster's hidden way in on the Ascmearc.
const MINSTER: Pos = Pos::new(70, 48);

fn level(seed: u64, depth: u32) -> LevelTemplate {
    let id = format!("fennmynster:{depth}");
    generate(&CONTENT, ("ascmearc", seed), &id, Some("ascmearc")).expect("generates")
}

/// Where `level`'s sunken crypt has its altar, if it holds one: an altar two steps from shallow
/// water with the crypt's wall behind it (the shared shrine's altar stands on dry floor, a
/// flooded room has no altar, and the central room's altar has floor or candles each side).
fn crypt_altar(level: &LevelTemplate) -> Option<Pos> {
    let altar = CONTENT.terrain_id("altar").expect("an altar");
    let water = CONTENT.terrain_id("shallow_water").expect("shallow water");
    let candles = CONTENT.terrain_id("candles").expect("candles");
    let wet = |p: Pos| level.terrain.get(p) == Some(&water);
    let wall = |p: Pos| {
        (level.terrain.get(p)).is_some_and(|t| *t != candles && !CONTENT.terrain(*t).walkable)
    };
    (level.terrain.iter())
        .find(|(p, t)| **t == altar && wet(Pos::new(p.x - 2, p.y)) && wall(p.step(Dir::E)))
        .map(|(p, _)| p)
}

#[test]
fn eight_cellar_floors_of_danger_three_to_ten() {
    let def = CONTENT.dungeon("fennmynster").expect("Fennmynster");
    assert_eq!((def.name.as_str(), def.depth), ("Fennmynster", 8));
    assert_eq!(def.campaign.as_deref(), Some("ascmearc"));
    for depth in 1..=8 {
        let plan = def.plan(depth).expect("a floor");
        // The drowned church's plan (`minster_tests.rs`).
        assert_eq!(
            plan.generator.kind(),
            GeneratorKind::Minster,
            "depth {depth}"
        );
        assert_eq!((plan.width, plan.height), (100, 40), "depth {depth}");
        assert_eq!(plan.temperature.map(|t| t.celsius()), Some(6));
        let (rule, at, _) = CONTENT.spawning(&def.level_id(depth)).expect("a danger");
        // Nothing here grows with the player (the design's decision 13).
        for player_level in [1, 10, 30] {
            assert_eq!(rule.at(at, player_level), depth as u8 + 2, "depth {depth}");
        }
    }
    assert_eq!(
        def.plan(1).expect("a floor").key,
        CONTENT.object_id("iron_key")
    );
}

#[test]
fn the_floors_start_full_of_the_fen_wave() {
    let (_, _, spawning) = CONTENT.spawning("fennmynster:1").expect("a danger");
    let lives: BTreeSet<&str> = (spawning.population.iter())
        .map(|c| CONTENT.creature(*c).id.as_str())
        .collect();
    assert_eq!(
        lives,
        BTreeSet::from([
            "corpse_candle",
            "giant_leech",
            "giant_frog",
            "drowned",
            "crocodile",
            "cultist",
            "cult_chymist",
            "lesser_water_elemental",
            "poltergeist",
            "will_o_wisp",
            "ghast",
            "ghost",
            "shadow",
            "mud_golem",
            "cult_priest",
            "marsh_troll",
            "bog_body",
            "wraith",
            "fen_ghoul",
            "bog_hag",
            // The fey of damp and dark places (#452).
            "pixie",
            "boggle",
            "darkling",
            // The rosters placed (#531).
            "sprite",
            "quickling",
            "satyr",
            "water_mote",
            "frost_mote",
            "lesser_ice_elemental",
            "stone_haunt",
            "pale_drinker",
            "mummy",
            // The drowned church's household things (#483).
            "animated_candlestick",
            "animated_book",
            "animated_lantern",
            "animated_rug",
        ])
    );
    for depth in [1, 5] {
        let floor = level(1, depth);
        let drawn = (floor.creatures.iter())
            .filter(|c| {
                let drawn = [&spawning.population, &spawning.generic];
                drawn.iter().any(|kinds| kinds.contains(&c.creature))
            })
            .count();
        assert!(drawn >= 25, "depth {depth}: {drawn}");
    }
}

#[test]
fn the_fens_odds_favour_its_own_four_and_keep_no_shops() {
    let def = CONTENT.dungeon("fennmynster").expect("Fennmynster");
    let effects = |ids: &[&str]| -> Vec<_> {
        (ids.iter())
            .map(|id| CONTENT.room_effects().id(id).expect(id))
            .collect()
    };
    let flooded = CONTENT.room_effects().id("flooded").expect("flooded");
    let own = effects(&["cursed", "flooded", "hushed", "shadowed"]);
    for depth in 1..=8 {
        let odds = def.room_odds(depth).expect("room odds");
        assert_eq!((odds.chance, odds.per_level), (25, 2), "depth {depth}");
        let favoured: Vec<_> = odds.favoured.iter().map(|&(e, _)| e).collect();
        let mut sorted = own.clone();
        sorted.sort();
        assert_eq!(favoured, sorted, "depth {depth}");
        assert_eq!(odds.share(flooded), Some(35));
        assert_eq!(def.shop_odds(depth).map(|o| o.chance), Some(0));
    }
}

/// A floor of each third of the fen (its odds above draw its rooms: `special_tests.rs`).
fn fen_floors() -> Vec<LevelTemplate> {
    [1, 4, 7].map(|depth| level(1, depth)).to_vec()
}

#[test]
fn no_fen_floor_keeps_a_shop() {
    for floor in fen_floors() {
        assert!(floor.shops.is_empty(), "{}", floor.id);
    }
}

#[test]
fn a_fen_floor_has_at_most_two_special_rooms() {
    for floor in fen_floors() {
        assert!(floor.rooms.len() <= 2, "{}", floor.id);
    }
}

#[test]
fn the_sunken_crypt_lies_at_the_bottom_and_nowhere_else() {
    let v = (CONTENT.vaults().iter())
        .find(|v| v.id() == "sunken_crypt")
        .expect("the sunken crypt");
    assert_eq!(v.campaign.as_deref(), Some("ascmearc"));
    assert!(v.pinned, "stamped only where named");
    let drowned = CONTENT.creature_id("drowned").expect("the drowned");
    let water = CONTENT.terrain_id("shallow_water").expect("shallow water");
    for seed in 1..=4 {
        let bottom = level(seed, 8);
        let on_altar = crypt_altar(&bottom).expect("the crypt");
        // Its keepers stand in its water, and its altar holds the minster's reliquary
        // (Sister Hild's quest).
        let keepers = (bottom.creatures.iter())
            .filter(|c| c.creature == drowned && bottom.terrain.get(c.pos) == Some(&water))
            .count();
        assert!(keepers >= 2, "seed {seed}: {keepers}");
        let reliquary = CONTENT
            .object_id("minster_reliquary")
            .expect("the reliquary");
        let held: Vec<_> = (bottom.objects.get(&on_altar).into_iter().flatten())
            .map(|s| s.object)
            .collect();
        assert_eq!(held, [reliquary], "seed {seed}: the reliquary on the altar");
        for depth in [1, 7] {
            let floor = level(seed, depth);
            assert_eq!(crypt_altar(&floor), None, "seed {seed} depth {depth}");
        }
    }
}

/// A run of the Ascmearc after `actions`, each recorded in its replay; the player put at the
/// minster first when `at_minster`.
fn run(actions: &str, at_minster: bool) -> (World, Replay) {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("a run");
    if at_minster {
        stand_at(&mut w, MINSTER);
    }
    let mut replay = Replay::new(&w);
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    (w, replay)
}

/// The quest that reveals it is the town's (H); the dev reveal stands in for it.
#[test]
fn the_hidden_way_in_in_micelfenn_leads_down_once_revealed() {
    let (w, _) = run("reveal:fennmynster descend", true);
    assert_eq!(w.perception().level_id(), "fennmynster:1");
    assert_eq!(crate::test_support::level_name(&w), "Fennmynster 1");
}

#[test]
fn the_way_up_from_fennmynster_comes_out_at_the_minster() {
    let (w, _) = run("travel:fennmynster:1 ascend", false);
    assert_eq!(w.perception().level_id(), "ascmearc");
    assert_eq!(w.player_pos(), MINSTER);
}

#[test]
fn a_trip_down_through_the_minster_and_back_replays() {
    let (w, replay) = run(
        "travel:fennmynster:1 ascend reveal:fennmynster descend ascend",
        false,
    );
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(CONTENT.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

#[test]
fn the_dev_scenario_starts_on_the_first_floor() {
    let w = World::new(CONTENT.clone(), "fennmynster", None).expect("a run");
    assert_eq!(w.campaign(), "ascmearc");
    assert_eq!(w.perception().level_id(), "fennmynster:1");
}
