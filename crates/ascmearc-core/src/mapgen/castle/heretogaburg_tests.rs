//! Heretogaburg, the last duke's seat (#2695; `campaigns/ascmearc/data/dungeons/heretogaburg.toml`)
//! on the castle generator: eight castle floors of 120×48, danger 26 at the gate to 40 in the
//! hall; the gate floor entered at the gatehouse, each floor's way on under the next floor's way
//! in; the duke's hall in the site's plot on the eighth floor, with the duke in it and no way on.

use super::site;
use crate::content::{Generator, LevelTemplate, StairsDir};
use crate::geom::Pos;
use crate::mapgen::generate;
use crate::test_support::CONTENT;

const BRANCH: &str = "heretogaburg";
const FLOORS: u32 = 8;

fn floor(seed: u64, depth: u32) -> LevelTemplate {
    let id = format!("{BRANCH}:{depth}");
    generate(&CONTENT, ("ascmearc", seed), &id, None).expect("generates")
}

fn stairs(level: &LevelTemplate, dir: StairsDir) -> Option<Pos> {
    (level.stairs.iter()).find(|s| s.dir == dir).map(|s| s.pos)
}

#[test]
fn eight_castle_floors_of_120_by_48_from_danger_26_to_40() {
    let def = CONTENT.dungeon(BRANCH).expect("the last duke's seat");
    assert_eq!(def.depth, FLOORS);
    for depth in 1..=FLOORS {
        let plan = def.plan(depth).expect("a plan");
        assert!(
            matches!(plan.generator, Generator::Castle(_)),
            "floor {depth} is a castle floor"
        );
        assert_eq!((plan.width, plan.height), (120, 48), "floor {depth}");
        let danger = CONTENT.floor_danger(&format!("{BRANCH}:{depth}"), 1);
        assert_eq!(danger, 24 + 2 * depth, "floor {depth}");
        let hall: &[String] = if depth == FLOORS {
            &["dukes_hall".to_string()]
        } else {
            &[]
        };
        assert_eq!(def.vaults(depth), hall, "floor {depth}");
    }
}

#[test]
fn the_dukes_hall_stands_in_the_eighth_floor_s_plot_and_the_stairs_climb_the_towers() {
    let def = CONTENT.dungeon(BRANCH).expect("the last duke's seat");
    let duke = CONTENT.creature_id("last_duke").expect("the duke");
    for seed in 1..=4 {
        let site = site::castle_site(&CONTENT, seed, def).expect("a site");
        let plot = site.plot.expect("a plot for the duke's hall");
        let floors: Vec<LevelTemplate> = (1..=FLOORS).map(|d| floor(seed, d)).collect();
        // The gate floor is entered at the gatehouse.
        assert_eq!(
            stairs(&floors[0], StairsDir::Up),
            Some(site.towers[0].stair),
            "seed {seed}"
        );
        // Each way on stands under the next floor's way in, in a tower.
        for d in 1..FLOORS as usize {
            let on = stairs(&floors[d - 1], StairsDir::Down).expect("a way on");
            assert_eq!(
                Some(on),
                stairs(&floors[d], StairsDir::Up),
                "seed {seed}: floor {d}'s way on"
            );
            assert!(site.tower_of_stair(on).is_some(), "seed {seed}: floor {d}");
        }
        let hall = &floors[FLOORS as usize - 1];
        assert_eq!(
            stairs(hall, StairsDir::Down),
            None,
            "seed {seed}: no way on from the hall"
        );
        let at = (hall.creatures.iter())
            .find(|c| c.creature == duke)
            .map(|c| c.pos)
            .expect("the duke in his hall");
        let inside =
            (plot.min.x..=plot.max.x).contains(&at.x) && (plot.min.y..=plot.max.y).contains(&at.y);
        assert!(inside, "seed {seed}: the duke at {at}, the plot {plot:?}");
    }
}
