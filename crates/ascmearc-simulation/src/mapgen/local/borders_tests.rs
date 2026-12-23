//! Land borders: over every edge of the Ascmearc between squares made as two lands (or a
//! land and the mountains), the border leaves the square line, and the harder land holds its
//! ground.

use super::*;
use crate::geom::Dir;
use crate::test_support::CONTENT;

/// A square's side in cells.
const N: i32 = super::super::SIZE.0;

/// How deep into each square the tests look: half of it, as far as a border can reach.
const DEPTH: i32 = N / 2;

/// The most cells in a row along an edge where the border lies on the square line: a tenth of
/// the side.
const RUN: usize = 12;

/// What one side of an edge is: its land, and its cells `[t][i]`, `t` cells in from the line,
/// `i` along it.
type Side = (Made, Vec<Vec<Option<Made>>>);

/// The cells of square `at` (its squares `around`) up to [`DEPTH`] in from its side `dir`.
fn inward(around: &Around, seed: u64, at: Pos, dir: Dir) -> Vec<Vec<Option<Made>>> {
    let (dx, dy) = dir.delta();
    let (x0, y0, w, h) = match (dx, dy) {
        (1, _) => (N - DEPTH, 0, DEPTH, N),
        (-1, _) => (0, 0, DEPTH, N),
        (_, 1) => (0, N - DEPTH, N, DEPTH),
        _ => (0, 0, N, DEPTH),
    };
    let world = World {
        seed,
        origin: Pos::new(at.x * N + x0, at.y * N + y0),
    };
    let made = lands(&CONTENT, around, world, (N, N), (w, h));
    let cell = |t: i32, i: i32| match (dx, dy) {
        (1, _) => Pos::new(DEPTH - 1 - t, i),
        (-1, _) => Pos::new(t, i),
        (_, 1) => Pos::new(i, DEPTH - 1 - t),
        _ => Pos::new(i, t),
    };
    (0..DEPTH)
        .map(|t| (0..N).map(|i| made[cell(t, i)]).collect())
        .collect()
}

/// Every edge of the Ascmearc's map between two squares made as different lands, or a land and
/// rock, for `seed`: the square at the edge's west or north, the edge's direction from it, and
/// its two sides (a rock square's every cell rock).
fn edges(seed: u64) -> Vec<(Pos, Dir, Side, Side)> {
    let map = CONTENT.overworld_of("ascmearc").expect("the map");
    let mut edges = Vec::new();
    for (at, _) in map.terrain.iter() {
        let around = Around::of(&CONTENT, map, at);
        let Some(own) = around.at(0, 0) else {
            continue;
        };
        for dir in [Dir::E, Dir::S] {
            let (dx, dy) = dir.delta();
            let Some(other) = around.at(dx, dy).filter(|o| *o != own) else {
                continue;
            };
            if own == Made::Rock && other == Made::Rock {
                continue;
            }
            let beyond = at.step(dir);
            let side = |made: Made, at: Pos, dir: Dir| match made {
                Made::Rock => vec![vec![Some(Made::Rock); N as usize]; DEPTH as usize],
                _ => inward(&Around::of(&CONTENT, map, at), seed, at, dir),
            };
            let near = (own, side(own, at, dir));
            let far = (other, side(other, beyond, dir.opposite()));
            edges.push((at, dir, near, far));
        }
    }
    edges
}

/// Along no edge between two lands does the border lie on the square line, each rim cell its own
/// square's land, for more than [`RUN`] cells in a row: the lands' borders are no square grid.
#[test]
fn no_land_border_runs_along_a_square_edge() {
    let mut faults = Vec::new();
    for seed in 1..=2 {
        for (at, dir, (a, near), (b, far)) in edges(seed) {
            let on_line = (0..N as usize).map(|i| near[0][i] == Some(a) && far[0][i] == Some(b));
            let (mut run, mut longest) = (0, 0);
            for on in on_line {
                run = if on { run + 1 } else { 0 };
                longest = longest.max(run);
            }
            if longest > RUN {
                faults.push(format!(
                    "seed {seed}, {at} {dir:?} {a:?}/{b:?}: {longest} on the line"
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{} edges: {faults:#?}", faults.len());
}

/// No square is entered deeper than its land's share of the band, the softer land's give split
/// between the two in proportion to their gives (never past the square's middle), so the harder land's side is the narrower, and
/// a mountain's square is never entered. Counted only where the land across the edge is no other
/// neighbour's of the square, so its cells there came across this edge.
#[test]
fn the_harder_land_holds_its_ground() {
    let lands = CONTENT.lands();
    let map = CONTENT.overworld_of("ascmearc").expect("the map");
    // Whether `land` is the land of a neighbour of square `at` other than the one towards `dir`.
    let elsewhere = |at: Pos, dir: Dir, land: Made| {
        let around = Around::of(&CONTENT, map, at);
        (Dir::ALL.iter()).any(|d| *d != dir && around.at(d.delta().0, d.delta().1) == Some(land))
    };
    let mut faults = Vec::new();
    for (at, dir, (a, near), (b, far)) in edges(1) {
        let (ga, gb) = (give(lands, a), give(lands, b));
        let width = match (a, b) {
            (Made::Rock, _) => ga,
            (_, Made::Rock) => gb,
            _ => ga.max(gb),
        };
        let into_a = match (a, b) {
            (Made::Rock, _) => 0,
            (_, Made::Rock) => width,
            _ => width * ga / (ga + gb).max(1),
        };
        let (into_a, into_b) = (into_a.min(N / 2 - 2), (width - into_a).min(N / 2 - 2));
        let deepest = |cells: &[Vec<Option<Made>>], other: Made| {
            (cells.iter())
                .rposition(|row| row.contains(&Some(other)))
                .map_or(0, |t| t as i32 + 1)
        };
        let beyond = at.step(dir);
        let sides = [
            (&near, b, into_a, elsewhere(at, dir, b)),
            (&far, a, into_b, elsewhere(beyond, dir.opposite(), a)),
        ];
        for (cells, other, share, skip) in sides {
            if skip {
                continue;
            }
            let deep = deepest(cells, other);
            // The deepest cell taken, `deep - 1` in, lies inside the share.
            if deep > 0 && 2 * deep - 1 > 2 * share {
                faults.push(format!(
                    "{at} {dir:?}: {other:?} {deep} deep, its share {share}"
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{} edges: {faults:#?}", faults.len());
}

/// Two squares side by side (a location's, a river's, and a crossing's too) read their facing
/// rims against the same levels, so no wood or pool changes density along the line between
/// them.
#[test]
fn facing_rims_read_the_same_levels() {
    use super::super::{SIZE, Setting, fields::levels_at, ports::rim_cell, world_area};
    let mut faults = Vec::new();
    for campaign in ["showcase", "ascmearc"] {
        let map = CONTENT.overworld_of(campaign).expect("the map");
        let square = |at: Pos| {
            let area = world_area(&CONTENT, campaign, at)?;
            Some((at, Setting::read(&CONTENT, &area, 1, SIZE)))
        };
        let squares: std::collections::BTreeMap<Pos, Setting> = map
            .terrain
            .iter()
            .filter_map(|(at, _)| square(at))
            .collect();
        for (at, near) in &squares {
            for dir in [Dir::E, Dir::S] {
                let Some(far) = squares.get(&at.step(dir)) else {
                    continue;
                };
                let read = |s: &Setting, side: Dir, o: i32| {
                    let own = CONTENT.lands().get(s.landscape).expect("a land").levels;
                    let l = levels_at(s, own, SIZE, rim_cell(SIZE, side, o));
                    [l.canopy, l.age, l.height, l.wetness]
                };
                let apart = (0..N)
                    .flat_map(|o| {
                        let (a, b) = (read(near, dir, o), read(far, dir.opposite(), o));
                        (0..4).map(move |i| (a[i] - b[i]).abs())
                    })
                    .max();
                if apart > Some(1) {
                    faults.push(format!(
                        "{campaign} {at} {dir:?}: {apart:?} ({:?}/{:?})",
                        near.landscape, far.landscape
                    ));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} edges: {faults:#?}", faults.len());
}
