//! The map is never quicker than walking (docs/design/continuous-world.md §9.7, the design's O18):
//! for every square of every land on the map, its cheapest crossing, edge to edge, each step
//! priced by the `move_cost` of the cell it steps onto, takes no longer than the land's map step,
//! `walk_percent` × the map's percent, in percent of a crossing of open ground. A land's
//! `walk_percent` is its usual square, not its worst; the map's percent is the margin that keeps
//! the hardest squares of a land within its step.

use super::*;
use crate::chunk::CHUNK;
use crate::content::local_area_id;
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
    let mut best = BTreeMap::new();
    let mut queue = BinaryHeap::new();
    for p in (0..CHUNK).map(start).filter(|p| cost(*p).is_some()) {
        best.insert(p, 0);
        queue.push((Reverse(0), p));
    }
    while let Some((Reverse(d), p)) = queue.pop() {
        if best.get(&p).is_some_and(|b| *b < d) {
            continue;
        }
        if done(p) {
            return Some(d);
        }
        for n in Dir::ALL.map(|dir| p.step(dir)) {
            let Some(c) = t.in_bounds(n).then(|| cost(n)).flatten() else {
                continue;
            };
            if best.get(&n).is_none_or(|b| *b > d + c) {
                best.insert(n, d + c);
                queue.push((Reverse(d + c), n));
            }
        }
    }
    None
}

/// The cheapest crossing of the square at `cell` of the map, either way; `None` if it has none.
fn cheapest_crossing(campaign: &str, cell: Pos) -> Option<u64> {
    let id = local_area_id(cell);
    let (made, _) = generate_sized(&CONTENT, (campaign, 1), &id, SIZE, Default::default());
    let level = made.expect("the square is made");
    [true, false]
        .into_iter()
        .filter_map(|a| crossing(&level, a))
        .min()
}

#[test]
fn no_square_is_walked_slower_than_its_map_step() {
    let campaign = "ascmearc";
    let map = CONTENT.overworld_of(campaign).expect("the campaign's map");
    let mut squares = Vec::new();
    for y in 0..map.terrain.height() {
        for x in 0..map.terrain.width() {
            let p = Pos::new(x, y);
            if CONTENT.local_area(campaign, &local_area_id(p)).is_some() {
                squares.push(p);
            }
        }
    }
    // Every square is generated (about 5 000): spread over the cores, then checked in map order.
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let share = squares.len().div_ceil(threads);
    let crossings: Vec<Option<u64>> = std::thread::scope(|s| {
        let parts: Vec<_> = squares
            .chunks(share)
            .map(|part| {
                s.spawn(move || {
                    part.iter()
                        .map(|cell| cheapest_crossing(campaign, *cell))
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
    }
    for (terrain, count) in &crossed {
        assert!(
            *count > 0,
            "no square of {} is crossed",
            CONTENT.terrain(*terrain).id
        );
    }
}
