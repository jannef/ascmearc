//! The four lairs of the wanted (#426; docs/design/adventurers-guild.md §8): Wyrtholm, Wulfeshol,
//! Bānfeld, and Brocenburg, each four floors at danger 6 to 9 with its criminal's pinned vault at
//! the bottom (a snapshot of each bottom floor), their hidden ways in on reserved sites of the
//! Ascmearc, and the descent from each once the dev reveal marks it.

use super::tests::describe;
use super::*;
use crate::World;
use crate::content::ContentFiles;
use crate::test_support::{run, stand_at};
use std::sync::{Arc, LazyLock};

/// Built-in content with nobody hungering.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    // Nobody met on the way: the trips test the ways in (`ascmearc_encounter_tests`).
    files.remove_encounter_tables();
    Arc::new(Content::load(&files).expect("builtin content"))
});

/// Each lair: its branch, name, criminal, and vault.
struct Lair {
    id: &'static str,
    name: &'static str,
    criminal: &'static str,
    vault: &'static str,
}

const LAIRS: [Lair; 4] = [
    Lair {
        id: "wyrtholm",
        name: "Wyrtholm",
        criminal: "sallow",
        vault: "still_room",
    },
    Lair {
        id: "wulfeshol",
        name: "Wulfeshol",
        criminal: "wystan",
        vault: "robbers_hoard",
    },
    Lair {
        id: "banfeld",
        name: "Bānfeld",
        criminal: "osrick",
        vault: "unhallowed_chapel",
    },
    Lair {
        id: "brocenburg",
        name: "Brocenburg",
        criminal: "herrick",
        vault: "captains_hall",
    },
];

fn level(lair: &str, seed: u64, depth: u32) -> LevelTemplate {
    let id = format!("{lair}:{depth}");
    generate(&CONTENT, ("ascmearc", seed), &id, Some("ascmearc")).expect("generates")
}

fn count_of(level: &LevelTemplate, creature: &str) -> usize {
    (level.creatures.iter())
        .filter(|c| CONTENT.creature(c.creature).id == creature)
        .count()
}

#[test]
fn wyrtholm_bottom_snapshot() {
    insta::assert_snapshot!(
        "wyrtholm_seed_1_depth_4",
        describe(&level("wyrtholm", 1, 4))
    );
}

#[test]
fn wulfeshol_bottom_snapshot() {
    insta::assert_snapshot!(
        "wulfeshol_seed_1_depth_4",
        describe(&level("wulfeshol", 1, 4))
    );
}

#[test]
fn banfeld_bottom_snapshot() {
    insta::assert_snapshot!("banfeld_seed_1_depth_4", describe(&level("banfeld", 1, 4)));
}

#[test]
fn brocenburg_bottom_snapshot() {
    insta::assert_snapshot!(
        "brocenburg_seed_1_depth_4",
        describe(&level("brocenburg", 1, 4))
    );
}

#[test]
fn the_criminals_live_in_no_population_and_nothing_grows_with_the_player() {
    for lair in &LAIRS {
        let def = CONTENT.dungeon(lair.id).expect(lair.id);
        for depth in 1..=def.depth {
            let (rule, at, spawning) = CONTENT.spawning(&def.level_id(depth)).expect("a danger");
            for player_level in [10, 30] {
                assert_eq!(rule.at(at, player_level), rule.at(at, 1), "{}", lair.id);
            }
            // The criminal lives in no population: the vault alone places them.
            let criminal = CONTENT.creature_id(lair.criminal).expect("the criminal");
            assert!(!spawning.population.contains(&criminal), "{}", lair.id);
            assert!(!spawning.generic.contains(&criminal), "{}", lair.id);
        }
    }
}

#[test]
fn each_criminal_waits_in_their_vault_at_the_bottom_and_nowhere_else() {
    for lair in &LAIRS {
        let vault = (CONTENT.vaults().iter())
            .find(|v| v.id() == lair.vault)
            .expect(lair.vault);
        assert!(vault.pinned, "{} is stamped only where named", lair.vault);
        for seed in 1..=4 {
            for depth in 1..=3 {
                let floor = level(lair.id, seed, depth);
                assert_eq!(count_of(&floor, lair.criminal), 0, "{} {depth}", lair.id);
            }
            let bottom = level(lair.id, seed, 4);
            assert_eq!(
                count_of(&bottom, lair.criminal),
                1,
                "{} seed {seed}",
                lair.id
            );
            assert!(
                !bottom.stairs.iter().any(|s| s.dir == StairsDir::Down),
                "the bottom"
            );
        }
    }
}

/// The overworld cell of `lair`'s hidden way in.
fn way_in(lair: &Lair) -> Pos {
    (CONTENT.hidden_location("ascmearc", lair.id))
        .expect(lair.id)
        .0
}

/// A run of the Ascmearc with the player put on `at`, after `actions`.
fn standing_at(at: Pos, actions: &str) -> World {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("a run");
    stand_at(&mut w, at);
    run(&mut w, actions);
    w
}

#[test]
fn a_hidden_way_in_leads_nowhere_until_revealed() {
    for lair in &LAIRS {
        let at = way_in(lair);
        let w = standing_at(at, "");
        assert_eq!(w.perception().leads_to(at), None, "{}: hidden", lair.id);
    }
}

#[test]
fn each_hidden_way_in_leads_down_once_revealed() {
    for lair in &LAIRS {
        let w = standing_at(way_in(lair), &format!("reveal:{} descend", lair.id));
        assert_eq!(w.perception().level_id(), format!("{}:1", lair.id));
        let name = crate::test_support::level_name(&w);
        assert_eq!(name, format!("{} 1", lair.name));
    }
}
