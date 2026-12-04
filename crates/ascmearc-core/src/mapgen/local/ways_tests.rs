//! Which sides keep a way out, and the corner rule (docs/design/level-generators.md §7.5, #2700).

use super::*;
use crate::content::local_area_id;
use crate::grid::Grid;
use crate::test_support::CONTENT;
use std::collections::VecDeque;

const STRAIGHT: [Dir; 4] = [Dir::N, Dir::E, Dir::S, Dir::W];
const CORNERS: [Dir; 4] = [Dir::NE, Dir::SE, Dir::SW, Dir::NW];

fn area(campaign: &str, seed: u64, cell: Pos) -> LevelTemplate {
    generate(
        &CONTENT,
        (campaign, seed),
        &local_area_id(cell),
        (&Default::default(), &mut Default::default()),
        &[],
    )
    .unwrap_or_else(|e| panic!("{campaign} {cell} seed {seed}: {e}"))
}

/// Whether overworld cell `p` of `campaign` can be walked onto.
fn walkable_cell(campaign: &str, p: Pos) -> bool {
    let map = CONTENT.overworld_of(campaign).expect("an overworld");
    (map.terrain.get(p)).is_some_and(|t| CONTENT.terrain(*t).walkable)
}

/// Cells the player can walk to from `from` (8-way moves).
fn player_reach(level: &LevelTemplate, from: Pos) -> Grid<bool> {
    let terrain = &level.terrain;
    let walkable = |p: Pos| terrain.get(p).is_some_and(|t| CONTENT.terrain(*t).walkable);
    let mut seen = Grid::new(terrain.width(), terrain.height(), false);
    seen[from] = true;
    let mut queue = VecDeque::from([from]);
    while let Some(p) = queue.pop_front() {
        for dir in Dir::ALL {
            let q = p.step(dir);
            if walkable(q) && !seen[q] {
                seen[q] = true;
                queue.push_back(q);
            }
        }
    }
    seen
}

/// Whether way `port` lies within the quarter of its side at corner `corner`'s end.
fn at_corner_end(port: &Port, corner: Dir) -> bool {
    let (dx, dy) = corner.delta();
    let toward = if matches!(port.side, Dir::N | Dir::S) {
        dx
    } else {
        dy
    };
    let len = ports::length(SIZE, port.side);
    if toward < 0 {
        port.at < len / 4
    } else {
        port.at + port.kind.width() > len - len / 4
    }
}

/// The four land cells of the Ascmearc's map reached only diagonally (§7.5 names them): each
/// keeps a way at the end of a side towards every walkable corner, and the player arriving from
/// that corner lands on a rim cell joined to the rest.
#[test]
fn cells_reached_only_diagonally_keep_a_way_towards_their_corners() {
    let campaign = "ascmearc";
    for (x, y) in [(26, 5), (82, 12), (108, 15), (10, 51)] {
        let cell = Pos::new(x, y);
        let walkable = |d: Dir| walkable_cell(campaign, cell.step(d));
        assert!(
            !STRAIGHT.into_iter().any(walkable),
            "{cell}: a straight way in"
        );
        let corners: Vec<Dir> = CORNERS.into_iter().filter(|d| walkable(*d)).collect();
        assert!(!corners.is_empty(), "{cell}: no way in at all");
        for seed in 0..4 {
            let routed = ports(&CONTENT, (campaign, seed), &local_area_id(cell));
            for &corner in &corners {
                let (dx, dy) = corner.delta();
                let beside = [Dir::from_delta(dx, 0), Dir::from_delta(0, dy)];
                assert!(
                    routed.iter().any(|p| p.kind == PortKind::Way
                        && beside.contains(&Some(p.side))
                        && at_corner_end(p, corner)),
                    "{cell} seed {seed}: no way towards {corner}: {routed:?}"
                );
            }
            let level = area(campaign, seed, cell);
            let reach = player_reach(&level, level.player_start.expect("a start"));
            for port in &routed {
                for p in port.cells(SIZE) {
                    assert!(reach[p], "{cell} seed {seed}: {port:?} cut off at {p}");
                }
            }
            for &corner in &corners {
                let p = arrival(&level.terrain, &CONTENT, corner).expect("an arrival");
                assert!(reach[p], "{cell} seed {seed}: arrival from {corner} at {p}");
            }
        }
    }
}

/// A square beside the map's rim has no port and no way out on that side; it still has one.
#[test]
fn the_maps_rim_has_no_way_out() {
    let campaign = "ascmearc";
    let map = CONTENT.overworld_of(campaign).expect("an overworld");
    let (w, h) = (map.terrain.width(), map.terrain.height());
    let on_rim: Vec<Pos> = (0..h)
        .flat_map(|y| (0..w).map(move |x| Pos::new(x, y)))
        .filter(|p| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1)
        .filter(|p| CONTENT.local_area(campaign, &local_area_id(*p)).is_some())
        .take(6)
        .collect();
    assert!(!on_rim.is_empty(), "no area on the map's rim");
    for cell in on_rim {
        let off: Vec<Dir> = (STRAIGHT.into_iter())
            .filter(|d| map.terrain.get(cell.step(*d)).is_none())
            .collect();
        for seed in 0..3 {
            let routed = ports(&CONTENT, (campaign, seed), &local_area_id(cell));
            assert!(
                routed.iter().all(|p| !off.contains(&p.side)),
                "{cell}: a port off the map: {routed:?}"
            );
            assert!(routed.iter().any(|p| p.kind == PortKind::Way), "{cell}");
            area(campaign, seed, cell);
        }
    }
}

/// The corner rule for roads: where a diagonal road crosses a corner, the corner's three rim
/// cells are open in every square meeting there, and a road reaches the rim nowhere else but its
/// ports.
#[test]
fn diagonal_roads_cross_at_the_corner_alike_in_every_square() {
    let campaign = "showcase";
    let content = &**CONTENT;
    let map = content.overworld_of(campaign).expect("an overworld");
    let (w, h) = SIZE;
    let road = [id("dirt_road"), id("bridge")];
    let corner_cells = |corner: Dir| {
        let (dx, dy) = corner.delta();
        let (x, y) = (
            if dx < 0 { 0 } else { w - 1 },
            if dy < 0 { 0 } else { h - 1 },
        );
        [Pos::new(x, y), Pos::new(x - dx, y), Pos::new(x, y - dy)]
    };
    let mut crossed = 0;
    for y in 0..map.terrain.height() {
        for x in 0..map.terrain.width() {
            let cell = Pos::new(x, y);
            let Some(local) = content.local_area(campaign, &local_area_id(cell)) else {
                continue;
            };
            let setting = Setting::read(content, &local, 1);
            if setting.crossings.is_empty() {
                continue;
            }
            crossed += 1;
            let level = area(campaign, 1, cell);
            let walkable = |p: Pos| content.terrain(level.terrain[p]).walkable;
            for &corner in &setting.crossings {
                for p in corner_cells(corner) {
                    assert!(walkable(p), "{cell}: corner {corner} shut at {p}");
                }
            }
            let routed = ports(content, (campaign, 1), &local_area_id(cell));
            let at_ports: Vec<Pos> = (routed.iter())
                .filter(|p| p.kind == PortKind::Road)
                .flat_map(|p| p.cells(SIZE))
                .collect();
            let at_corners: Vec<Pos> = (setting.crossings.iter())
                .flat_map(|c| corner_cells(*c))
                .collect();
            let rim = |p: &Pos| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
            for (p, t) in level.terrain.iter() {
                if rim(&p) && road.contains(t) {
                    assert!(
                        at_ports.contains(&p) || at_corners.contains(&p),
                        "{cell}: road on the rim at {p}"
                    );
                }
            }
        }
    }
    assert!(crossed > 0, "no diagonal road on the showcase's map");
}

/// The terrain id of `name`.
fn id(name: &str) -> crate::content::TerrainId {
    CONTENT.terrain_id(name).expect("terrain")
}

/// Mountains raise the rock towards their side: a square beside them has more crags along that
/// side than along its others.
#[test]
fn mountains_close_most_of_their_side() {
    let campaign = "ascmearc";
    let map = CONTENT.overworld_of(campaign).expect("an overworld");
    let mountains = id("mountains");
    let crag = id("crag");
    let (w, h) = SIZE;
    let side_cells = |side: Dir| -> Vec<Pos> {
        (0..ports::length(SIZE, side))
            .map(|o| ports::rim_cell((w, h), side, o))
            .collect()
    };
    let (mut toward, mut away, mut cells) = (0, 0, 0);
    'cells: for y in 0..map.terrain.height() {
        for x in 0..map.terrain.width() {
            let cell = Pos::new(x, y);
            if CONTENT.local_area(campaign, &local_area_id(cell)).is_none() {
                continue;
            }
            let beside = |d: Dir| map.terrain.get(cell.step(d)) == Some(&mountains);
            let Some(side) = STRAIGHT.into_iter().find(|d| beside(*d)) else {
                continue;
            };
            if beside(side.opposite()) {
                continue;
            }
            let level = area(campaign, 1, cell);
            let crags = |s: Dir| {
                (side_cells(s).iter())
                    .filter(|p| level.terrain[**p] == crag)
                    .count()
            };
            toward += crags(side) * 1000 / side_cells(side).len();
            away += crags(side.opposite()) * 1000 / side_cells(side).len();
            cells += 1;
            if cells == 20 {
                break 'cells;
            }
        }
    }
    assert!(cells >= 10, "{cells}");
    // Most of the side towards the mountains is crags, on average; far more than the other.
    assert!(toward / cells > 450, "{} permille", toward / cells);
    assert!(toward > 3 * away, "{toward} {away}");
}

/// A stream that runs off a square towards a mountain (mountains carry water, so about one stream
/// in seventy does, #2771's review) leaves through a side the mountains' levels raise crags
/// along: most of that rim, and most of it within 8 cells of the stream's port, is crags, so the
/// stream mostly runs into rock rather than off into open ground. (Not all: in 4 of the 74 cases
/// below the fields leave the rim beside the port open; the PR names them.)
#[test]
fn a_stream_towards_the_mountains_runs_into_crags() {
    let mountains = id("mountains");
    let crag = id("crag");
    let (mut side_share, mut near_share, mut found) = (0, 0, 0);
    for campaign in ["ascmearc", "showcase"] {
        let map = CONTENT.overworld_of(campaign).expect("an overworld");
        for seed in 0..4 {
            let fall = super::fall::Fall::of(&CONTENT, map, seed);
            for y in 0..map.terrain.height() {
                for x in 0..map.terrain.width() {
                    let cell = Pos::new(x, y);
                    let Some((side, _)) = fall.at(cell).out else {
                        continue;
                    };
                    if map.terrain.get(cell.step(side)) != Some(&mountains)
                        || CONTENT.local_area(campaign, &local_area_id(cell)).is_none()
                    {
                        continue;
                    }
                    found += 1;
                    let level = area(campaign, seed, cell);
                    let routed = ports(&CONTENT, (campaign, seed), &local_area_id(cell));
                    let on_side = || routed.iter().filter(|p| p.side == side);
                    let ported: Vec<Pos> = on_side().flat_map(|p| p.cells(SIZE)).collect();
                    let stream = (on_side().find(|p| p.kind == PortKind::Stream))
                        .unwrap_or_else(|| panic!("{campaign} {seed} {cell}: no stream port"));
                    let rim: Vec<(i32, Pos)> = (0..ports::length(SIZE, side))
                        .map(|o| (o, ports::rim_cell(SIZE, side, o)))
                        .filter(|(_, p)| !ported.contains(p))
                        .collect();
                    let near = |o: i32| o >= stream.at - 8 && o < stream.at + stream.width + 8;
                    let crags = |cells: Vec<&(i32, Pos)>| {
                        let n = cells
                            .iter()
                            .filter(|(_, p)| level.terrain[*p] == crag)
                            .count();
                        n * 1000 / cells.len()
                    };
                    side_share += crags(rim.iter().collect());
                    near_share += crags(rim.iter().filter(|(o, _)| near(*o)).collect());
                }
            }
        }
    }
    assert!(found >= 20, "{found} streams towards the mountains");
    assert!(side_share / found > 450, "{} permille", side_share / found);
    assert!(near_share / found > 450, "{} permille", near_share / found);
}
