//! Drȳtorr's tower folk (#1823; docs/dev/towers.md "A tower's household"): the trap floors draw only
//! the tower's roster (and a chest's mimic), as many as its count gives the floor's size; and none
//! of the new folk strays into another branch or level (`Content::fill_generic` leaves a tower's
//! population out, and they are `stray = false`).

use crate::mapgen::generate;
use crate::test_support::CONTENT;

/// Drȳtorr's first trap floor, made for seed 1, and its creatures but a chest's mimic (a chest may
/// be one, as on any floor: not one of the tower's folk).
fn first_floor() -> (
    crate::content::LevelTemplate,
    Vec<crate::content::CreatureId>,
) {
    let def = CONTENT.dungeon("drytorr_tower").expect("Drȳtorr");
    let level = generate(&CONTENT, ("ascmearc", 1), &def.level_id(1), None).expect("generates");
    let folk = (level.creatures.iter())
        .filter(|c| CONTENT.creature(c.creature).mimic.is_none())
        .map(|c| c.creature)
        .collect();
    (level, folk)
}

#[test]
fn a_trap_floor_draws_only_the_towers_roster() {
    let def = CONTENT.dungeon("drytorr_tower").expect("Drȳtorr");
    let roster = &def.spawning.as_ref().expect("a population").population;
    let (_, folk) = first_floor();
    assert!(!folk.is_empty(), "the premise: someone");
    for c in folk {
        assert!(roster.contains(&c), "{}", CONTENT.creature(c).id);
    }
}

#[test]
fn a_trap_floor_holds_its_count_for_its_size() {
    let def = CONTENT.dungeon("drytorr_tower").expect("Drȳtorr");
    let count = def.spawning.as_ref().expect("a population").count;
    let (level, folk) = first_floor();
    let walkable = (level.terrain.iter())
        .filter(|(_, t)| CONTENT.terrain(**t).walkable)
        .count();
    let walkable = u32::try_from(walkable).expect("a level's size");
    assert_eq!(folk.len(), count.for_cells(walkable) as usize);
}
