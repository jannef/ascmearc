//! Every floor that is laid down full can be: its own folk hold a type its danger draws.

use super::danger::Odds;
use super::{Pick, Rolled, danger};
use crate::test_support::{CONTENT, refused};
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

/// The neutral of a draw weigh `odds.neutral` percent, a rare one still at least 1; the hostile
/// weigh what they did.
#[test]
fn neutral_animals_weigh_their_share_in_a_draw() {
    let kinds = ["rat", "korred"].map(|id| CONTENT.creature_id(id).expect(id));
    let (_, _, spawning) = CONTENT.spawning("cealdhlaw:1").expect("folk");
    let weights = |neutral: u8| {
        let odds = Odds {
            neutral,
            ..spawning.odds
        };
        let drawn = CONTENT.draw_candidates(&kinds, &BTreeSet::new(), &odds);
        drawn.iter().map(|c| c.2).collect::<Vec<_>>()
    };
    let whole = weights(100);
    for (percent, neutral) in [(50, whole[1] / 2), (1, 1), (0, 0)] {
        assert_eq!(weights(percent), [whole[0], neutral], "{percent} %");
    }
}

#[test]
fn a_type_no_draw_gives_is_refused() {
    let meynbew = "campaigns/ascmearc/data/dungeons/meynbew.toml";
    let pit = "data/dungeons/hellegeat.toml";
    let tower = "campaigns/ascmearc/levels/drytorr.toml";
    let never = "`population`: no draw gives `";
    refused(&[
        // Too weak for every floor, and too strong for them where no draw goes out of depth.
        (meynbew, "base = 22", "base = 90", never),
        (meynbew, "base = 22", "base = 1", never),
        // Neutral, where no neutral type is drawn.
        (
            meynbew,
            "stray = 0",
            "stray = 0\nneutral = 0",
            "no draw gives `korred`",
        ),
        // Too weak whatever the player's level.
        (pit, "base = 12", "base = 40", never),
        (tower, "danger = 5", "danger = 40", never),
    ]);
}

#[test]
fn the_gildes_quarry_is_met_at_some_danger_of_its_branches() {
    let quarry = CONTENT.quest(CONTENT.quest_id("guild_quarry").expect("the quarry"));
    let Some(Rolled::Pick(Pick::Creatures(branches))) = &quarry.roll else {
        panic!("a pick of creatures");
    };
    let mut met = BTreeSet::new();
    for def in branches.iter().filter_map(|b| CONTENT.dungeon(b)) {
        for depth in 1..=def.depth {
            let (rule, depth, spawning) = CONTENT.spawning(&def.level_id(depth)).expect("folk");
            let own = CONTENT.candidates(&spawning.population, &BTreeSet::new());
            let own = own
                .into_iter()
                .filter(|&c| danger::weighs(c, rule.at(depth, 1)));
            met.extend(own.map(|(c, ..)| CONTENT.family_key(c)));
        }
    }
    let never: Vec<String> = (quarry.candidates(&CONTENT, &|_| true).into_iter())
        .map(|c| c.target)
        .filter(|t| !met.contains(t.as_str()))
        .collect();
    assert_eq!(never, Vec::<String>::new());
}
