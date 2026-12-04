//! Heretogaburg, the last duke's seat (#2695; `campaigns/ascmearc/data/dungeons/heretogaburg.toml`)
//! on the castle generator: eight castle floors of 120×48, danger 26 at the gate to 40 on the
//! roof. The castle climbs (`climbs`): the gate floor is entered at the gatehouse, each floor's
//! way on is a `<` up, under the next floor's `>` back down in a tower; the eighth floor is the
//! roof, under the open sky, with the duke's hall in the site's plot and no way on.

use super::site;
use crate::content::{Generator, LevelKind, LevelTemplate, StairsDir};
use crate::geom::Pos;
use crate::mapgen::generate;
use crate::test_support::CONTENT;

const BRANCH: &str = "heretogaburg";
const FLOORS: u32 = 8;

fn floor(seed: u64, depth: u32) -> LevelTemplate {
    let id = format!("{BRANCH}:{depth}");
    generate(&CONTENT, ("ascmearc", seed), &id, None).expect("generates")
}

/// The staircase of `dir` leading to floor `to` (`None`: of `dir`, leading anywhere).
fn stairs_to(level: &LevelTemplate, dir: StairsDir, to: Option<u32>) -> Option<Pos> {
    let to = to.map(|d| format!("{BRANCH}:{d}"));
    (level.stairs.iter())
        .find(|s| s.dir == dir && (to.is_none() || s.to == to))
        .map(|s| s.pos)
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
    assert_eq!(CONTENT.floor_danger(&format!("{BRANCH}:{FLOORS}"), 1), 40);
}

#[test]
fn the_castle_climbs_from_its_gate_up_the_towers() {
    let def = CONTENT.dungeon(BRANCH).expect("the last duke's seat");
    for seed in 1..=4 {
        let site = site::castle_site(&CONTENT, seed, def).expect("a site");
        let floors: Vec<LevelTemplate> = (1..=FLOORS).map(|d| floor(seed, d)).collect();
        // The gate floor is entered at the gatehouse, by its `<` out.
        let gate = &floors[0];
        assert_eq!(gate.player_start, Some(site.towers[0].stair), "seed {seed}");
        let out = (gate.stairs.iter()).find(|s| s.pos == site.towers[0].stair);
        assert_eq!(out.map(|s| s.dir), Some(StairsDir::Up), "seed {seed}");
        // Each floor's way on is a `<` up, under the next floor's `>` back down, in a tower.
        for d in 1..FLOORS {
            let (here, above) = (&floors[d as usize - 1], &floors[d as usize]);
            let up = stairs_to(here, StairsDir::Up, Some(d + 1))
                .unwrap_or_else(|| panic!("seed {seed}: floor {d} has a `<` up to {}", d + 1));
            let back = stairs_to(above, StairsDir::Down, Some(d))
                .unwrap_or_else(|| panic!("seed {seed}: floor {} has a `>` down to {d}", d + 1));
            assert_eq!(up, back, "seed {seed}: floor {d}'s way up");
            assert!(site.tower_of_stair(up).is_some(), "seed {seed}: floor {d}");
            assert_eq!(
                above.player_start,
                Some(back),
                "seed {seed}: floor {}",
                d + 1
            );
            // Nothing leads down from a floor but its way back (the gate's way out is a `<`).
            let downs = (here.stairs.iter())
                .filter(|s| s.dir == StairsDir::Down)
                .count();
            assert_eq!(downs, usize::from(d > 1), "seed {seed}: floor {d}");
        }
        let roof = &floors[FLOORS as usize - 1];
        assert_eq!(
            stairs_to(roof, StairsDir::Up, None),
            None,
            "seed {seed}: no way on from the roof"
        );
    }
}

#[test]
fn the_duke_waits_on_the_roof_under_the_open_sky() {
    let def = CONTENT.dungeon(BRANCH).expect("the last duke's seat");
    let duke = CONTENT.creature_id("last_duke").expect("the duke");
    for seed in 1..=4 {
        let site = site::castle_site(&CONTENT, seed, def).expect("a site");
        let plot = site.plot.expect("a plot for the duke's hall");
        for d in 1..FLOORS {
            assert_eq!(
                floor(seed, d).kind,
                LevelKind::Dungeon,
                "seed {seed}: floor {d}"
            );
        }
        let roof = floor(seed, FLOORS);
        assert_eq!(roof.kind, LevelKind::Outdoor, "seed {seed}: the roof");
        let at = (roof.creatures.iter())
            .find(|c| c.creature == duke)
            .map(|c| c.pos)
            .expect("the duke on the roof");
        let inside =
            (plot.min.x..=plot.max.x).contains(&at.x) && (plot.min.y..=plot.max.y).contains(&at.y);
        assert!(inside, "seed {seed}: the duke at {at}, the plot {plot:?}");
        // Nothing roofs him: the rain falls on him.
        let roofed = |p: Pos| CONTENT.terrain(roof.terrain[p]).roofed;
        assert!(!roofed(at), "seed {seed}: the duke under the sky");
        // The open roof is most of the bailey.
        let (b0, b1) = site.bailey;
        let open = (b0.y..=b1.y)
            .flat_map(|y| (b0.x..=b1.x).map(move |x| Pos::new(x, y)))
            .filter(|&p| CONTENT.terrain(roof.terrain[p]).walkable && !roofed(p))
            .count();
        let all = ((b1.x - b0.x + 1) * (b1.y - b0.y + 1)) as usize;
        assert!(open * 2 > all, "seed {seed}: {open} of {all} open");
    }
}
