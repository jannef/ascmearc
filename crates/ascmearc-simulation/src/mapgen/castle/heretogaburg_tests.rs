//! Heretogaburg, the last duke's seat (`campaigns/ascmearc/data/dungeons/heretogaburg.toml`)
//! on the castle generator: eight castle floors of 120×48, danger 26 at the gate to 40 on the
//! roof. The castle climbs (`climbs`): the gate floor is entered at the gatehouse, each floor's
//! way on is a `<` up, under the next floor's `>` back down in a tower; the eighth floor is the
//! roof, under the open sky, with the duke's hall in the site's plot and no way on.

use super::site;
use crate::content::{LevelKind, StairsDir};
use crate::geom::Pos;
use crate::mapgen::floors_tests::{Made, swept};
use crate::test_support::CONTENT;

const BRANCH: &str = "heretogaburg";

fn site_of(f: &Made) -> site::CastleSite {
    site::castle_site(&CONTENT, f.seed, f.def).expect("a site")
}

/// Each floor's stairs, in order: the gate's `<` out and every floor's `<` up to the next in a
/// tower, on the cell of the next floor's `>` back, where one arrives; the roof's `>` alone.
#[test]
fn the_castle_climbs_from_its_gate_up_the_towers() {
    for seed in 0..4 {
        let floors: Vec<&Made> = swept(BRANCH).filter(|f| f.seed == seed).collect();
        let site = site_of(floors[0]);
        let mut way_in = (StairsDir::Up, site.towers[0].stair, None);
        for f in floors {
            let at = format!("{} seed {seed}", f.level.id);
            let stairs: Vec<_> = (f.level.stairs.iter())
                .map(|s| (s.dir, s.pos, s.to.map(String::from)))
                .collect();
            assert_eq!(stairs.first(), Some(&way_in), "{at}");
            assert_eq!(f.level.player_start, Some(way_in.1), "{at}");
            if f.def.is_roof(f.depth) {
                assert_eq!(stairs.len(), 1, "{at}: no way on from the roof");
                continue;
            }
            let next = Some(f.def.level_id(f.depth + 1));
            let [_, (StairsDir::Up, up, to)] = &stairs[..] else {
                panic!("{at}: {stairs:?}");
            };
            assert_eq!(*to, next, "{at}");
            assert!(site.tower_of_stair(*up).is_some(), "{at}");
            way_in = (StairsDir::Down, *up, Some(f.level.id.clone()));
        }
    }
}

#[test]
fn the_roof_alone_lies_under_the_open_sky() {
    for f in swept(BRANCH) {
        let roof = f.def.is_roof(f.depth);
        let kind = if roof {
            LevelKind::Outdoor
        } else {
            LevelKind::Dungeon
        };
        assert_eq!(f.level.kind, kind, "{} seed {}", f.level.id, f.seed);
        if roof {
            // Most of the bailey is open.
            let (b0, b1) = site_of(f).bailey;
            let open = (b0.y..=b1.y)
                .flat_map(|y| (b0.x..=b1.x).map(move |x| Pos::new(x, y)))
                .map(|p| CONTENT.terrain(f.level.terrain[p]))
                .filter(|t| t.walkable && !t.roofed)
                .count();
            let all = ((b1.x - b0.x + 1) * (b1.y - b0.y + 1)) as usize;
            assert!(open * 2 > all, "seed {}: {open} of {all} open", f.seed);
        }
    }
}

#[test]
fn the_duke_waits_on_the_roof_in_his_plot_and_the_rain_falls_on_him() {
    let duke = CONTENT.creature_id("last_duke").expect("the duke");
    for f in swept(BRANCH).filter(|f| f.def.is_roof(f.depth)) {
        let plot = site_of(f).plot.expect("a plot for the duke's hall");
        let at = (f.level.creatures.iter())
            .find(|c| c.creature == duke)
            .map(|c| c.pos)
            .expect("the duke on the roof");
        let inside =
            (plot.min.x..=plot.max.x).contains(&at.x) && (plot.min.y..=plot.max.y).contains(&at.y);
        assert!(
            inside,
            "seed {}: the duke at {at}, the plot {plot:?}",
            f.seed
        );
        assert!(
            !CONTENT.terrain(f.level.terrain[at]).roofed,
            "seed {}",
            f.seed
        );
    }
}
