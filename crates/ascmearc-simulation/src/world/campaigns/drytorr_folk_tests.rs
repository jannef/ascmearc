//! Drȳtorr's tower folk (docs/dev/world.md "A tower's household"): the trap floors draw only
//! the tower's roster (and a chest's mimic), and none
//! of the new folk strays into another branch or level (`Content::fill_generic` leaves a tower's
//! population out, and they are `stray = false`).

use crate::mapgen::generate;
use crate::test_support::CONTENT;

#[test]
fn a_trap_floor_draws_only_the_towers_roster() {
    let def = CONTENT.dungeon("drytorr_tower").expect("Drȳtorr");
    let roster = &def.spawning.as_ref().expect("a population").population;
    let level = generate(&CONTENT, ("ascmearc", 1), &def.level_id(1), None).expect("generates");
    // A chest may be a mimic, as on any floor: not one of the tower's folk.
    let folk: Vec<_> = (level.creatures.iter().map(|c| c.creature))
        .filter(|c| CONTENT.creature(*c).mimic.is_none())
        .collect();
    assert!(!folk.is_empty(), "the premise: someone");
    for c in folk {
        assert!(roster.contains(&c), "{}", CONTENT.creature(c).id);
    }
}
