//! Every floor that is laid down full can be: its own folk hold a type its danger draws (#3390).

use super::danger;
use crate::test_support::CONTENT;
use std::collections::BTreeSet;

/// The ids of the levels a danger is given to whose own folk weigh nothing at it, for a player
/// of `player_level`: a floor's initial population draws only its own folk (strays aside) and
/// stops at the first draw that finds nothing (`mapgen/population.rs`), so such a floor starts
/// empty.
fn unpopulated(player_level: u8) -> Vec<String> {
    let branch_floors = (CONTENT.dungeons().filter(|d| d.portal.is_none()))
        .flat_map(|def| (1..=def.depth).map(|depth| def.level_id(depth)));
    let levels = CONTENT.levels().map(|l| l.id.clone());
    (branch_floors.chain(levels))
        .filter(|id| {
            let Some((rule, depth, spawning)) = CONTENT.spawning(id) else {
                return false;
            };
            let danger = rule.at(depth, player_level);
            let own = CONTENT.candidates(&spawning.population, &BTreeSet::new());
            danger > 0 && !own.iter().any(|&c| danger::weighs(c, danger))
        })
        .collect()
}

#[test]
fn every_floor_with_a_danger_has_own_folk_its_danger_draws() {
    // A newcomer of level 1: no player-scaled area has risen yet.
    assert_eq!(unpopulated(1), Vec::<String>::new());
}
