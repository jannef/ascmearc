//! Lytelscræf, the Ascmearc's starter cave (#792): three short cave floors at danger 1 to 3, a
//! thin population of the campaign's weakest folk and nothing else, the kobolds' cache with its
//! chest on the bottom floor for certain, and the way in two cells from Beorggeat.

use super::*;
use crate::World;
use crate::action::parse_actions;
use crate::content::ContentFiles;
use crate::replay::Replay;
use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

/// Built-in content with nobody hungering.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    Arc::new(Content::load(&files).expect("builtin content"))
});

/// Lytelscræf's way in on the Ascmearc, and Beorggeat beside it.
const CAVE: Pos = Pos::new(14, 27);
const PASS: Pos = Pos::new(12, 28);

const FOLK: [&str; 5] = ["rat", "bat", "beetle", "grave_worm", "kobold"];

fn level(seed: u64, depth: u32) -> LevelTemplate {
    let id = format!("lytelscraef:{depth}");
    generate(&CONTENT, ("ascmearc", seed), &id, Some("ascmearc")).expect("generates")
}

fn cache() -> &'static Vault {
    (CONTENT.vaults().iter())
        .find(|v| v.id() == "kobolds_cache")
        .expect("the kobolds' cache")
}

/// The vault's chest cells on `level`, where its terrain is stamped.
fn cache_chests(level: &LevelTemplate) -> Vec<Pos> {
    let vault = cache();
    let v = &vault.template.terrain;
    let fits = |at: Pos| {
        (v.iter()).all(|(p, t)| level.terrain.get(Pos::new(at.x + p.x, at.y + p.y)) == Some(t))
    };
    (0..level.terrain.height())
        .flat_map(|y| (0..level.terrain.width()).map(move |x| Pos::new(x, y)))
        .filter(|at| fits(*at))
        .flat_map(|at| {
            (vault.template.chests.keys()).map(move |p| Pos::new(at.x + p.x, at.y + p.y))
        })
        .collect()
}

#[test]
fn three_short_cave_floors_of_danger_one_to_three() {
    let def = CONTENT.dungeon("lytelscraef").expect("Lytelscræf");
    assert_eq!((def.name.as_str(), def.depth), ("Lytelscræf", 3));
    assert_eq!(CONTENT.level_campaign("lytelscraef:1"), Some("ascmearc"));
    for depth in 1..=3 {
        let plan = def.plan(depth).expect("a floor");
        assert_eq!(plan.generator.kind(), GeneratorKind::Caves, "depth {depth}");
        assert_eq!((plan.width, plan.height), (60, 30), "depth {depth}");
        let (rule, at, _) = CONTENT.spawning(&def.level_id(depth)).expect("a danger");
        for player_level in [1, 10, 30] {
            assert_eq!(rule.at(at, player_level), depth as u8, "depth {depth}");
        }
    }
}

#[test]
fn only_the_weakest_folk_live_there_and_none_stray_in() {
    let (_, _, spawning) = CONTENT.spawning("lytelscraef:1").expect("a danger");
    let lives: BTreeSet<&str> = (spawning.population.iter())
        .map(|c| CONTENT.creature(*c).id.as_str())
        .collect();
    assert_eq!(lives, BTreeSet::from(FOLK));
    for c in &spawning.population {
        assert!(
            CONTENT.creature(*c).level <= 2,
            "{}",
            CONTENT.creature(*c).id
        );
    }
    for seed in 1..=6 {
        for depth in 1..=3 {
            let floor = level(seed, depth);
            // A shared vault's crowd (the Catacomb's dead ...) is drawn at the floor's danger
            // from its own pool, outside the cap: of the cave's weakest, but not its folk.
            // A chest's mimic stands in for the chest: neither folk nor crowd.
            let (crowd, folk): (Vec<_>, Vec<_>) = (floor.creatures.iter())
                .filter(|c| !CONTENT.is_mimic(c.creature))
                .partition(|c| floor.outside_cap.contains(&c.pos));
            let count = folk.len();
            // The population's 8 to 16, and the cache's two keepers on the bottom floor.
            let most = if depth == 3 { 18 } else { 16 };
            assert!(
                (8..=most).contains(&count),
                "seed {seed} depth {depth}: {count}"
            );
            // A mimic stands in for a chest: no folk (`mapgen/chest_tests.rs`).
            for c in folk.iter().filter(|c| !CONTENT.is_mimic(c.creature)) {
                let id = CONTENT.creature(c.creature).id.as_str();
                assert!(FOLK.contains(&id), "seed {seed} depth {depth}: {id}");
            }
            for c in &crowd {
                let def = CONTENT.creature(c.creature);
                assert!(def.level <= 3, "seed {seed} depth {depth}: {}", def.id);
            }
        }
    }
}

#[test]
fn the_kobolds_cache_with_its_chest_is_on_the_bottom_floor_for_certain() {
    let vault = cache();
    assert_eq!(vault.campaign.as_deref(), Some("ascmearc"));
    assert!(vault.pinned, "never drawn at random");
    let def = CONTENT.dungeon("lytelscraef").expect("Lytelscræf");
    let named: Vec<u32> = (1..=3).filter(|d| !def.vaults(*d).is_empty()).collect();
    assert_eq!(named, [3]);
    assert_eq!(vault.template.chests.len(), 1, "one chest");
    for seed in 1..=10 {
        let floor = level(seed, 3);
        let chests = cache_chests(&floor);
        assert_eq!(chests.len(), 1, "seed {seed}: the cache is stamped once");
        let chest = &floor.chests[&chests[0]];
        assert_eq!(
            chest.level,
            CONTENT.item_level("lytelscraef:3"),
            "seed {seed}"
        );
        assert!(!chest.holds.is_empty(), "seed {seed}: it holds something");
        // Neither locked nor trapped.
        assert!(!floor.locks.contains_key(&chests[0]), "seed {seed}");
        assert!(!floor.traps.contains_key(&chests[0]), "seed {seed}");
        for depth in [1, 2] {
            assert!(
                cache_chests(&level(seed, depth)).is_empty(),
                "seed {seed} {depth}"
            );
        }
    }
}

/// A run of the Ascmearc after `actions`, each recorded in its replay.
fn trip(actions: &str) -> (World, Replay) {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("a run");
    let mut replay = Replay::new(&w);
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    (w, replay)
}

#[test]
fn the_way_in_is_in_sight_from_the_start_on_the_pass() {
    let (w, _) = trip("");
    assert_eq!(w.player_pos(), PASS);
    assert!(w.perception().is_visible(CAVE));
}

/// A step east on the road, one north-east to the wall's foot, and down.
#[test]
fn the_way_in_beside_beorggeat_leads_down() {
    let (w, _) = trip("move:E move:NE descend");
    assert_eq!(w.perception().level_id(), "lytelscraef:1");
    assert_eq!(crate::test_support::level_name(&w), "Lytelscræf 1");
}

#[test]
fn the_way_up_from_lytelscraef_comes_out_at_the_cave() {
    let (w, _) = trip("move:E move:NE descend ascend");
    assert_eq!(w.perception().level_id(), "ascmearc");
    assert_eq!(w.player_pos(), CAVE);
}

#[test]
fn a_trip_down_beside_beorggeat_and_back_replays() {
    let (w, replay) = trip("move:E move:NE descend ascend");
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(CONTENT.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
