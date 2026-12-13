//! Each land's `walk_percent` against the walk (docs/design/continuous-world.md §9.7, the design's
//! O18): a map step onto a land takes walking its square, so its number is never less than the
//! walk's own: the cheapest crossing of a square of it, edge to edge, each step priced by the
//! `move_cost` of the cell it steps onto, in percent of a crossing of open ground.

use super::*;
use crate::chunk::CHUNK;
use crate::content::local_area_id;
use crate::test_support::CONTENT;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The squares of each land checked: this many of its cells on the map, spread over it.
const SAMPLES: usize = 2;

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

#[test]
fn no_land_is_walked_quicker_than_its_walk_percent_says() {
    let campaign = "ascmearc";
    let map = CONTENT.overworld_of(campaign).expect("the campaign's map");
    let mut by_terrain: BTreeMap<TerrainId, Vec<Pos>> = BTreeMap::new();
    for y in 0..map.terrain.height() {
        for x in 0..map.terrain.width() {
            let p = Pos::new(x, y);
            if CONTENT.local_area(campaign, &local_area_id(p)).is_some() {
                by_terrain.entry(map.terrain[p]).or_default().push(p);
            }
        }
    }
    // A square of open ground is crossed in `CHUNK - 1` steps of `move_cost` 100.
    let open = u64::try_from(CHUNK - 1).expect("a size");
    let mut checked = 0;
    for (terrain, cells) in &by_terrain {
        let def = CONTENT.terrain(*terrain);
        let percent = u64::from(def.walk_percent.expect("a land has a walk_percent"));
        let every = cells.len().div_ceil(SAMPLES);
        for cell in cells.iter().step_by(every) {
            let id = local_area_id(*cell);
            let (made, _) = generate_sized(&CONTENT, (campaign, 1), &id, SIZE, Default::default());
            let level = made.expect("the square is made");
            let cheapest = [true, false]
                .into_iter()
                .filter_map(|a| crossing(&level, a))
                .min();
            let Some(cheapest) = cheapest else {
                continue;
            };
            assert!(
                cheapest <= percent * open,
                "{} at {cell}: its cheapest crossing is {}% of open ground's, its walk_percent {percent}",
                def.id,
                (cheapest).div_ceil(open),
            );
            checked += 1;
        }
    }
    assert!(
        checked >= by_terrain.len(),
        "a square of every land crossed"
    );
}
