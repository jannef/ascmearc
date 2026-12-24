//! The map is never quicker than walking (docs/design/continuous-world.md §9.7, the design's O18):
//! for every square of every land on the map, its cheapest crossing, edge to edge, each step
//! priced by the `move_cost` of the cell it steps onto, takes no longer than the land's map step,
//! `walk_percent` × the map's percent, in percent of a crossing of open ground. A land's
//! `walk_percent` is its usual square, not its worst; the map's percent is the margin that keeps
//! the hardest squares of a land within its step.

use super::fall::Fall;
use super::*;
use crate::chunk::CHUNK;
use crate::content::local_area_id;
use crate::grid::Grid;
use crate::test_support::CONTENT;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The cheapest way across `level` from its west side to its east (`across`) or from its north
/// side to its south, in `move_cost` summed over the steps (8 directions); `None` if there is
/// none.
fn crossing(level: &LevelTemplate, across: bool) -> Option<u64> {
    let t = &level.terrain;
    let cost = |p: Pos| {
        let def = CONTENT.terrain(t[p]);
        def.walkable.then_some(u64::from(def.move_cost))
    };
    let start = |i| {
        if across {
            Pos::new(0, i)
        } else {
            Pos::new(i, 0)
        }
    };
    let done = |p: Pos| {
        if across {
            p.x == CHUNK - 1
        } else {
            p.y == CHUNK - 1
        }
    };
    let mut best = Grid::new(t.width(), t.height(), u64::MAX);
    let mut queue = BinaryHeap::new();
    for p in (0..CHUNK).map(start).filter(|p| cost(*p).is_some()) {
        best[p] = 0;
        queue.push((Reverse(0), p));
    }
    while let Some((Reverse(d), p)) = queue.pop() {
        if best[p] < d {
            continue;
        }
        if done(p) {
            return Some(d);
        }
        for n in Dir::ALL.map(|dir| p.step(dir)) {
            let Some(c) = t.in_bounds(n).then(|| cost(n)).flatten() else {
                continue;
            };
            if best[n] > d + c {
                best[n] = d + c;
                queue.push((Reverse(d + c), n));
            }
        }
    }
    None
}

/// The cheapest crossing of the world's square at `cell`, either way; `None` if it has none.
fn cheapest_crossing(at: (&str, u64), cell: Pos, fall: &Fall) -> Option<u64> {
    let id = local_area_id(cell);
    let made = crate::mapgen::square_terrain(&CONTENT, at, &id, SIZE, (fall, None, None));
    let made = made.expect("the square is made");
    [true, false]
        .into_iter()
        .filter_map(|a| crossing(made.template(), a))
        .min()
}

#[test]
fn no_square_is_walked_slower_than_its_map_step() {
    walk_the_squares(8);
}

#[test]
#[ignore = "the long sweep: run weekly and by hand (#1514)"]
fn no_square_of_the_whole_map_is_walked_slower_than_its_map_step() {
    walk_the_squares(1);
}

/// The rule for each land's first square of the map and every `nth` after it.
fn walk_the_squares(nth: usize) {
    let at = ("ascmearc", 1);
    let map = CONTENT.overworld_of(at.0).expect("the campaign's map");
    let fall = &Fall::of_world(&CONTENT, at.0, at.1).expect("an overworld");
    let mut seen: BTreeMap<TerrainId, usize> = BTreeMap::new();
    let squares: Vec<Pos> = (map.terrain.iter())
        .filter(|(p, _)| CONTENT.local_area(at.0, &local_area_id(*p)).is_some())
        .filter(|(_, land)| {
            let count = seen.entry(**land).or_default();
            *count += 1;
            (*count - 1).is_multiple_of(nth)
        })
        .map(|(p, _)| p)
        .collect();
    // Spread over the cores (the whole map is about 5 000), then checked in map order.
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let share = squares.len().div_ceil(threads);
    let crossings: Vec<Option<u64>> = std::thread::scope(|s| {
        let parts: Vec<_> = squares
            .chunks(share)
            .map(|part| {
                s.spawn(move || {
                    part.iter()
                        .map(|cell| cheapest_crossing(at, *cell, fall))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().expect("a share of the squares"))
            .collect()
    });
    // A square of open ground is crossed in `CHUNK - 1` steps of `move_cost` 100.
    let open = u64::try_from(CHUNK - 1).expect("a size");
    let map_percent = u64::from(CONTENT.tuning().map.percent);
    let mut crossed: BTreeMap<TerrainId, usize> = BTreeMap::new();
    let mut hard = 0;
    for (cell, cheapest) in squares.iter().zip(crossings) {
        let terrain = map.terrain[*cell];
        let count = crossed.entry(terrain).or_default();
        let Some(cheapest) = cheapest else {
            continue;
        };
        let def = CONTENT.terrain(terrain);
        let percent = u64::from(def.walk_percent.expect("a land has a walk_percent"));
        assert!(
            cheapest * 100 <= percent * map_percent * open,
            "{} at {cell}: its cheapest crossing is {}% of open ground's, its map step {}%",
            def.id,
            cheapest.div_ceil(open),
            percent * map_percent / 100,
        );
        *count += 1;
        hard += usize::from(cheapest > percent * open);
    }
    assert!(
        hard > 0,
        "no square needs the map's percent: a harder one is not among them"
    );
    for (terrain, count) in &crossed {
        assert!(
            *count > 0,
            "no square of {} is crossed",
            CONTENT.terrain(*terrain).id
        );
    }
}
