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

/// Whatever its field and hash give a cell, a square is entered less deep by a softer land than it
/// enters that one, and a mountain's never.
#[test]
fn the_harder_land_holds_its_ground() {
    use Landscape::*;
    let lands = CONTENT.lands();
    let ground = CONTENT.terrain_id("grass").expect("grass");
    let kinds = [
        Plains,
        Grassland,
        Forest,
        DenseForest,
        Hills,
        Swamp,
        Farmland,
    ];
    let mut made: Vec<Made> = kinds.map(|l| Made::Land(l, ground)).into();
    made.push(Made::Rock);
    // How many half cells `other` reaches into `own` over its side `side`.
    let deep = |own: Made, other: Made, side: i32| {
        let taken = |u: &i32| {
            let place = (side, *u, N / 2 - 2);
            let draws = (0..=1000)
                .step_by(50)
                .flat_map(|f| [(f, 0), (f, 500), (f, 1000)]);
            let mut past = draws.map(|d| beyond(lands, (Some(own), Some(other)), place, d));
            past.any(|p| p.is_some())
        };
        (1..N).step_by(2).filter(taken).max().unwrap_or(0)
    };
    let mut pairs = 0;
    for &hard in &made {
        for &soft in &made {
            let rock = hard == Made::Rock && soft != Made::Rock;
            if !rock && (soft == Made::Rock || give(lands, hard) >= give(lands, soft)) {
                continue;
            }
            for side in [-1, 1] {
                let (held, given) = (deep(hard, soft, side), deep(soft, hard, -side));
                assert!(held < given, "{hard:?} {held}, {soft:?} {given}");
                assert!(!rock || held == 0, "{soft:?} {held} into the rock");
            }
            pairs += 1;
        }
    }
    assert!(pairs > made.len(), "{pairs}");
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
