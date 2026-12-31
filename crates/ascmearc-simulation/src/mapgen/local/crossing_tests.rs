//! Rivers, crossings, and the pass on the world (docs/design/continuous-world.md §9.2, §13 O15):
//! a river's square is land with the river through it as a band, a bridge or a ford
//! square that with the road across it, the pass rock with a cut through it, each made by
//! `mapgen::square_terrain` at 120 × 120 from the seed and the place alone, its rims meeting its
//! neighbours'.

use super::*;
use crate::content::local_area_id;
use crate::grid::Grid;
use crate::test_support::{CONTENT, Memo};
use ascmearc_floors::search;
use std::sync::Arc;

/// The continuous world's square.
const SQUARE: (i32, i32) = (120, 120);
const SEEDS: [u64; 3] = [1, 2, 3];

/// The Wildlands' bridge: two squares side by side, the river running north to south through
/// both, the road west to east over it.
const BRIDGE: (&str, [Pos; 2]) = ("showcase", [Pos::new(62, 21), Pos::new(63, 21)]);
/// The Ascmearc's ford over Rīn: two squares side by side, the road west to east.
const FORD: (&str, [Pos; 2]) = ("ascmearc", [Pos::new(36, 47), Pos::new(37, 47)]);

/// The drainage of `campaign`'s surface for `seed`.
fn fall_of(campaign: &str, seed: u64) -> Arc<fall::Fall> {
    static FALLS: Memo<(String, u64), fall::Fall> = Memo::new();
    FALLS.get((campaign.to_owned(), seed), || {
        fall::Fall::of_world(&CONTENT, campaign, seed).expect("an overworld")
    })
}

/// The terrain square `cell` of `campaign`'s surface is made with for `seed`.
fn made(campaign: &str, seed: u64, cell: Pos) -> Arc<Grid<TerrainId>> {
    static MADE: Memo<(String, u64, Pos), Grid<TerrainId>> = Memo::new();
    MADE.get((campaign.to_owned(), seed, cell), || {
        let id = local_area_id(cell);
        let fall = fall_of(campaign, seed);
        let made = crate::mapgen::square_terrain(
            &CONTENT,
            (campaign, seed),
            &id,
            SQUARE,
            (&fall, None, None),
        );
        let made = made.unwrap_or_else(|e| panic!("{campaign} {id} seed {seed}: {e}"));
        made.template().terrain.clone()
    })
}

/// The ports square `cell` of `campaign`'s surface lays for `seed`, as the world routes them
/// (`ports::route_in`), from the map and the seed alone; none for a square the local generator
/// does not make.
fn routed(campaign: &str, seed: u64, cell: Pos) -> Vec<Port> {
    let Some(area) = world_area(&CONTENT, campaign, cell) else {
        return Vec::new();
    };
    let setting = Setting::read(&CONTENT, &area, seed, SQUARE);
    let streams = fall_of(campaign, seed).at(area.pos);
    ports::route_in(&CONTENT, &area, &setting, &streams, Some(campaign))
}

/// The ports `cell`'s neighbour on `side` lays on the edge between them, as `cell` sees them
/// (on its own `side`).
fn facing(campaign: &str, seed: u64, cell: Pos, side: Dir) -> Vec<Port> {
    (routed(campaign, seed, cell.step(side)).into_iter())
        .filter(|p| p.side == side.opposite())
        .map(|p| Port { side, ..p })
        .collect()
}

fn id(t: TerrainId) -> &'static str {
    &CONTENT.terrain(t).id
}

/// The rim cells of side `side`, from its west or north end.
fn rim(side: Dir) -> Vec<Pos> {
    (0..ports::length(SQUARE, side))
        .map(|o| ports::rim_cell(SQUARE, side, o))
        .collect()
}

/// What the map holds next to `cell` on `side`: water, rock, or a square with land.
fn beside(campaign: &str, cell: Pos, side: Dir) -> Option<crate::content::Fill> {
    let map = CONTENT.overworld_of(campaign).expect("a map");
    CONTENT.fill_at(map, cell.step(side))
}

/// Two squares side by side (`cells`, west then east) as one grid, 240 × 120.
fn pair(campaign: &str, seed: u64, cells: [Pos; 2]) -> Grid<TerrainId> {
    let (west, east) = (
        made(campaign, seed, cells[0]),
        made(campaign, seed, cells[1]),
    );
    let mut both = Grid::new(2 * SQUARE.0, SQUARE.1, west[Pos::new(0, 0)]);
    for (p, t) in west.iter() {
        both[p] = *t;
    }
    for (p, t) in east.iter() {
        both[Pos::new(p.x + SQUARE.0, p.y)] = *t;
    }
    both
}

/// Whether a 4-connected way over cells `on` takes from any of `from` to any of `to`.
fn way(grid: &Grid<TerrainId>, on: impl Fn(TerrainId) -> bool, from: &[Pos], to: &[Pos]) -> bool {
    let (w, h) = (grid.width(), grid.height());
    let reached = search::flood(w, h, from.iter().copied(), |p| on(grid[p]));
    to.iter().any(|p| reached[*p])
}

/// The road's port cells on the outer land sides of a crossing `pair` (its west square's west
/// side, its east square's east side), in the joined grid.
fn road_ends(campaign: &str, seed: u64, cells: [Pos; 2]) -> (Vec<Pos>, Vec<Pos>) {
    let road = |cell: Pos, side: Dir| -> Vec<Pos> {
        let ports = facing(campaign, seed, cell, side);
        let port = (ports.iter()).find(|p| p.kind == PortKind::Road);
        port.unwrap_or_else(|| panic!("{cell} {side:?}: no road port in {ports:?}"))
            .cells(SQUARE)
    };
    let east = (road(cells[1], Dir::E).into_iter())
        .map(|p| Pos::new(p.x + SQUARE.0, p.y))
        .collect();
    (road(cells[0], Dir::W), east)
}

/// Every rim cell of `grid` (one square) on a side facing a lake is deep water.
fn wet_sides_deep(campaign: &str, cell: Pos, grid: &Grid<TerrainId>) -> Vec<String> {
    let mut faults = Vec::new();
    for side in [Dir::N, Dir::E, Dir::S, Dir::W] {
        if beside(campaign, cell, side) != Some(Fill::Water) {
            continue;
        }
        for p in rim(side) {
            if id(grid[p]) != "deep_water" {
                faults.push(format!("{cell} {side:?} rim {p} is {}", id(grid[p])));
            }
        }
    }
    faults
}

/// §13's red test: on the Wildlands' bridge, a 4-connected way along the road and over its
/// bridge from the road's port on the west to the one on the east, the river deep on every side
/// that faces it.
#[test]
fn the_road_crosses_a_bridge_square_from_port_to_port_on_foot() {
    let (campaign, cells) = BRIDGE;
    let both = pair(campaign, 1, cells);
    let (from, to) = road_ends(campaign, 1, cells);
    let road = |t: TerrainId| ["dirt_road", "bridge"].contains(&id(t));
    assert!(way(&both, road, &from, &to), "no way along the road");
    let bridge = both.iter().filter(|(_, t)| id(**t) == "bridge").count();
    assert!(bridge > 0, "no bridge");
    for (i, cell) in cells.into_iter().enumerate() {
        let faults = wet_sides_deep(campaign, cell, &made(campaign, 1, cell));
        assert!(faults.is_empty(), "square {i}: {faults:?}");
    }
}

/// A ford: the same, the road across on water a walker wades, never deep.
#[test]
fn the_road_crosses_a_ford_square_wading_never_deep() {
    let (campaign, cells) = FORD;
    let both = pair(campaign, 1, cells);
    let (from, to) = road_ends(campaign, 1, cells);
    let wading = ["shallow_water", "knee_deep_water", "thigh_deep_water"];
    let road = |t: TerrainId| id(t) == "dirt_road" || wading.contains(&id(t));
    assert!(way(&both, road, &from, &to), "no way along the road");
    let waded = both
        .iter()
        .filter(|(_, t)| wading.contains(&id(**t)))
        .count();
    assert!(waded > 0, "no ford");
    assert!(
        both.iter().all(|(_, t)| id(*t) != "bridge"),
        "a ford has no bridge"
    );
    for (i, cell) in cells.into_iter().enumerate() {
        let faults = wet_sides_deep(campaign, cell, &made(campaign, 1, cell));
        assert!(faults.is_empty(), "square {i}: {faults:?}");
    }
}

/// A crossing is built straight: the road's ports on both outer banks of a crossing `pair` lie
/// in one row, and the road runs in that row across both squares, on `way` cells in every
/// column, with no road cell (`road`) off it.
fn straight_faults(
    campaign: &str,
    cells: [Pos; 2],
    road: impl Fn(TerrainId) -> bool,
    way: impl Fn(TerrainId) -> bool,
) -> Vec<String> {
    let mut faults = Vec::new();
    for seed in SEEDS {
        let (from, to) = road_ends(campaign, seed, cells);
        let rows: Vec<i32> = from.iter().map(|p| p.y).collect();
        if to.iter().map(|p| p.y).collect::<Vec<_>>() != rows {
            faults.push(format!("seed {seed}: ports at {from:?} and {to:?}"));
            continue;
        }
        let both = pair(campaign, seed, cells);
        for (p, t) in both.iter() {
            if rows.contains(&p.y) && !way(*t) {
                faults.push(format!("seed {seed}: {p} in the road's row is {}", id(*t)));
            } else if !rows.contains(&p.y) && road(*t) {
                faults.push(format!("seed {seed}: {p} off the road's row is {}", id(*t)));
            }
        }
    }
    faults
}

/// The bridge runs straight from the port on one bank to the port on the other, never
/// wandering over the water.
#[test]
fn a_bridge_runs_straight_from_bank_to_bank() {
    let (campaign, cells) = BRIDGE;
    let road = |t: TerrainId| ["dirt_road", "bridge"].contains(&id(t));
    let faults = straight_faults(campaign, cells, road, road);
    assert!(
        faults.is_empty(),
        "{} faults: {:?}",
        faults.len(),
        &faults[..faults.len().min(8)]
    );
}

/// The ford crosses by the shortest line likewise.
#[test]
fn a_ford_runs_straight_from_bank_to_bank() {
    let (campaign, cells) = FORD;
    let wading = ["shallow_water", "knee_deep_water", "thigh_deep_water"];
    let road = |t: TerrainId| id(t) == "dirt_road";
    let way = |t: TerrainId| road(t) || wading.contains(&id(t));
    let faults = straight_faults(campaign, cells, road, way);
    assert!(
        faults.is_empty(),
        "{} faults: {:?}",
        faults.len(),
        &faults[..faults.len().min(8)]
    );
}

/// Whether `t` is rock: stone nobody walks.
fn rock(t: TerrainId) -> bool {
    let def = CONTENT.terrain(t);
    def.stone && !def.walkable
}

/// The faults of pass `cell` of `campaign` for `seed`: a port of the land beside it whose cells
/// are not open, no way from one port or the cut's mouth to the others, a mouth that is not one
/// run of one rim, or a rim cell facing a mountain that is not rock (but the mouth).
fn pass_faults(campaign: &str, cell: Pos, seed: u64) -> Vec<String> {
    let grid = made(campaign, seed, cell);
    let walk = |t: TerrainId| CONTENT.terrain(t).walkable;
    let mut faults = Vec::new();
    let mut ends: Vec<Vec<Pos>> = Vec::new();
    for side in [Dir::N, Dir::E, Dir::S, Dir::W] {
        for port in facing(campaign, seed, cell, side) {
            let cells = port.cells(SQUARE);
            for p in &cells {
                if !walk(grid[*p]) {
                    faults.push(format!("{cell} {side:?} port cell {p} is {}", id(grid[*p])));
                }
            }
            ends.push(cells);
        }
    }
    if ends.is_empty() {
        faults.push(format!("{cell}: no port"));
    }
    // The mouth: the open cells of the rims facing a mountain, one run of one rim.
    let rocky: Vec<Dir> = [Dir::N, Dir::E, Dir::S, Dir::W]
        .into_iter()
        .filter(|side| beside(campaign, cell, *side) == Some(Fill::Rock))
        .collect();
    let mouth: Vec<Pos> = (rocky.iter())
        .flat_map(|side| rim(*side))
        .filter(|p| walk(grid[*p]))
        .collect();
    let next = |a: Pos, b: Pos| (b.x - a.x).abs() + (b.y - a.y).abs() == 1;
    if mouth.windows(2).any(|w| !next(w[0], w[1])) {
        faults.push(format!(
            "{cell}: the mouth is not one run of one rim: {mouth:?}"
        ));
    }
    if !mouth.is_empty() {
        ends.push(mouth.clone());
    }
    for end in ends.iter().skip(1) {
        if !way(&grid, walk, &ends[0], end) {
            faults.push(format!("{cell}: no way from {:?} to {end:?}", ends[0]));
        }
    }
    for side in rocky {
        for p in rim(side) {
            if !rock(grid[p]) && !mouth.contains(&p) {
                faults.push(format!("{cell} {side:?} rim {p} is {}", id(grid[p])));
            }
        }
    }
    faults
}

/// A road that ends at a pass runs into its cut: for every pass of every campaign's map,
/// each road square beside it on a straight side lays a road port on that edge, its road reaches
/// the rim there, and the pass is open at the port's cells, so walking the road leads straight
/// into the pass.
#[test]
fn a_road_beside_a_pass_runs_into_its_cut() {
    let (mut faults, mut roads_met) = (Vec::new(), 0);
    let map_road = |campaign: &str, p: Pos| {
        let map = CONTENT.overworld_of(campaign).expect("a map");
        (map.terrain.get(p)).is_some_and(|t| {
            let def = CONTENT.terrain(*t);
            def.landscape == Some(crate::content::Landscape::Road) && def.local.is_some()
        })
    };
    let passes = crossings_and_passes().into_iter();
    for (campaign, cell, _) in passes.filter(|(_, _, f)| matches!(f, Fill::Pass(_))) {
        let pass = made(&campaign, 1, cell);
        for side in [Dir::N, Dir::E, Dir::S, Dir::W] {
            let across = cell.step(side);
            if !map_road(&campaign, across) {
                continue;
            }
            roads_met += 1;
            let roads: Vec<Port> = (facing(&campaign, 1, cell, side).into_iter())
                .filter(|p| p.kind == PortKind::Road)
                .collect();
            let [port] = roads[..] else {
                faults.push(format!("{cell} {side:?}: road ports {roads:?}"));
                continue;
            };
            let land = made(&campaign, 1, across);
            let (dx, dy) = side.delta();
            for p in port.cells(SQUARE) {
                let q = Pos::new(p.x + dx, p.y + dy);
                let q = Pos::new(q.x.rem_euclid(SQUARE.0), q.y.rem_euclid(SQUARE.1));
                if id(land[q]) != "dirt_road" || !CONTENT.terrain(pass[p]).walkable {
                    faults.push(format!(
                        "{cell} {side:?} port cell {p}: {} against the road's {}",
                        id(pass[p]),
                        id(land[q])
                    ));
                }
            }
        }
    }
    assert!(roads_met > 0, "no road beside a pass");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Every river's square, crossing (a bridge, a ford), and pass of every campaign's map, as the
/// campaign and the square, west to east and north to south.
fn crossings_and_passes() -> Vec<(String, Pos, Fill)> {
    let mut found = Vec::new();
    for campaign in CONTENT.campaigns() {
        let Some(map) = CONTENT.overworld_of(&campaign.id) else {
            continue;
        };
        for (p, _) in map.terrain.iter() {
            if let Some(fill @ (Fill::River | Fill::Crossing(_) | Fill::Pass(_))) =
                CONTENT.fill_at(map, p)
            {
                found.push((campaign.id.clone(), p, fill));
            }
        }
    }
    found
}

/// How deep in the world's water (`water::Bands::depth`, the bands and a crossing's river: one
/// world function) each of `cells` of square `cell` lies, as that square's own bands read it (a
/// cell may lie up to the bands' margin off the square); none without a band.
fn world_water(campaign: &str, seed: u64, cell: Pos, cells: &[Pos]) -> Vec<Option<i32>> {
    let area = world_area(&CONTENT, campaign, cell).expect("a square the generator makes");
    let setting = Setting::read(&CONTENT, &area, seed, SQUARE);
    let bands = water::Bands::of(&setting, SQUARE);
    cells
        .iter()
        .map(|p| bands.depth(*p).map(|(d, _)| d))
        .collect()
}

/// Whether a made cell is water: a band's (still, running, or deep) or a ford's.
fn wet(t: TerrainId) -> bool {
    let def = CONTENT.terrain(t);
    def.swim || def.flows() || id(t).contains("water")
}

/// What is wrong on side `side` of crossing `cell` (`grid`) for `seed` against the square
/// beside it that the local generator makes (land, a location's, a crossing): ports that differ
/// from its, a port cell not walkable on either side (a stream's: not water, for nobody needs to
/// walk it, and where it runs into the river it is as deep as the river), or a seam: a rim cell on
/// either side of the line, off the ways' ports (a road, a bridge), whose water is not the world's
/// water there (but a pocket the deep water closes off, made deep), or the two squares' bands reading
/// the world's water apart on either rim.
fn crossing_side_faults(
    campaign: &str,
    seed: u64,
    (cell, grid): (Pos, &Grid<TerrainId>),
    side: Dir,
) -> Vec<String> {
    let across = cell.step(side);
    let Some(theirs) = world_area(&CONTENT, campaign, across) else {
        return Vec::new();
    };
    let mut faults = Vec::new();
    let key = |ps: Vec<Port>| -> Vec<(PortKind, i32, i32)> {
        ps.into_iter().map(|p| (p.kind, p.at, p.width)).collect()
    };
    let mine: Vec<Port> = (routed(campaign, seed, cell).into_iter())
        .filter(|p| p.side == side)
        .collect();
    let facing = facing(campaign, seed, cell, side);
    if key(mine.clone()) != key(facing.clone()) {
        faults.push(format!(
            "{cell} {side:?}: ports {mine:?} against {facing:?}"
        ));
    }
    let other = made(campaign, seed, theirs.pos);
    let walk = |t: TerrainId| CONTENT.terrain(t).walkable;
    // The rim's cells, and the facing rim's as the square across has them.
    let rim = rim(side);
    let (dx, dy) = side.delta();
    let shift = |p: Pos| Pos::new(p.x - dx * SQUARE.0, p.y - dy * SQUARE.1);
    let opposite: Vec<Pos> = rim.iter().map(|p| p.step(side)).collect();
    // Each square's bands read both rows: its own rim and the one across, as one world function.
    let both: Vec<Pos> = rim.iter().chain(&opposite).copied().collect();
    let here = world_water(campaign, seed, cell, &both);
    let there = world_water(
        campaign,
        seed,
        theirs.pos,
        &both.iter().map(|p| shift(*p)).collect::<Vec<_>>(),
    );
    let covers = |depths: &[Option<i32>]| -> Vec<bool> {
        depths.iter().map(|d| d.is_some_and(|d| d > 0)).collect()
    };
    if covers(&here) != covers(&there) {
        faults.push(format!(
            "{cell} {side:?}: the two squares' bands read the world apart"
        ));
    }
    let n = rim.len();
    for (i, p) in rim.iter().enumerate() {
        let q = shift(opposite[i]);
        if let Some(port) = facing.iter().find(|port| port.cells(SQUARE).contains(p)) {
            let stream = port.kind == PortKind::Stream;
            let right = |t: TerrainId| if stream { wet(t) } else { walk(t) };
            if !(right(grid[*p]) && right(other[q])) {
                faults.push(format!(
                    "{cell} {side:?} {:?} port cell {p}: {} against {}",
                    port.kind,
                    id(grid[*p]),
                    id(other[q])
                ));
            }
            if !stream {
                continue;
            }
        }
        for (made, depth, at) in [(grid[*p], here[i], *p), (other[q], there[n + i], q)] {
            // Water where the world's band covers it, and no deep water off it but a pocket the
            // deep closes off within the shore's reach (`water::sides`). Shallow water off the
            // band (a fen's pools) is the land's, held to the edge test across a border between
            // two lands (`tests.rs`, `ports_meet_across_edges`).
            let covered = depth.is_some_and(|d| d > 0);
            let deep = id(made) == "deep_water";
            let pocket = deep && depth.is_some_and(|d| d > -3);
            if (covered && !wet(made)) || (!covered && deep && !pocket) {
                let whose = if at == *p { cell } else { theirs.pos };
                faults.push(format!(
                    "{cell} {side:?}: a seam at {whose}'s {at}: {} where the world's depth is {depth:?}",
                    id(made)
                ));
            }
        }
    }
    faults
}

/// What is wrong on the rims of the river's square or crossing `cell` for `seed`.
fn rim_faults(campaign: &str, seed: u64, cell: Pos) -> Vec<String> {
    let grid = made(campaign, seed, cell);
    let mut faults = wet_sides_deep(campaign, cell, &grid);
    for side in [Dir::N, Dir::E, Dir::S, Dir::W] {
        faults.extend(crossing_side_faults(campaign, seed, (cell, &grid), side));
    }
    faults
}

/// Every rim of every river's square, crossing, and pass of every campaign's map matches its
/// neighbour's: a lake-facing rim the fill's deep water, a rim facing a square the generator makes
/// the same ports and on both sides of the line the world's band (a seam is a rim cell it covers
/// that is dry, or deep water off it), the pass's rock where it faces a mountain.
fn rims_match(seed: u64) {
    let mut faults = Vec::new();
    for (campaign, cell, fill) in crossings_and_passes() {
        if let Fill::Pass(_) = fill {
            faults.extend(pass_faults(&campaign, cell, seed));
            continue;
        }
        let of_square = rim_faults(&campaign, seed, cell).into_iter();
        faults.extend(of_square.map(|f| format!("{campaign} {f}")));
    }
    faults.truncate(40);
    assert!(faults.is_empty(), "seed {seed}: {faults:#?}");
}

#[test]
fn every_rim_of_a_river_a_crossing_and_the_pass_matches_its_neighbours() {
    rims_match(1);
}

/// Squares the long sweep found: a stream's port under the river, and a river that covers of a
/// square only a corner between trees.
#[test]
fn the_rims_the_long_sweep_found_match_their_neighbours() {
    for (campaign, seed, (x, y)) in [("showcase", 7, (83, 31)), ("showcase", 17, (62, 1))] {
        let faults = rim_faults(campaign, seed, Pos::new(x, y));
        assert!(faults.is_empty(), "{campaign} seed {seed}: {faults:#?}");
    }
}

#[test]
#[ignore = "the long sweep: run weekly and by hand (#1514)"]
fn every_rim_of_a_river_matches_its_neighbours_for_many_seeds() {
    (2..20).for_each(rims_match);
}

/// A ford's road crosses its rims on the ford's own surface (its shallows), and the check every
/// attempt but the last makes (`reach::validate`, with the square's kit) takes that as the
/// road's port: a made ford passes it, so its first attempt is not thrown away for it.
#[test]
fn a_made_ford_passes_the_port_check_of_a_first_attempt() {
    let (campaign, cells) = FORD;
    for seed in SEEDS {
        for cell in cells {
            let id = local_area_id(cell);
            let fall = fall::Fall::of_world(&CONTENT, campaign, seed).expect("an overworld");
            let made = crate::mapgen::square_terrain(
                &CONTENT,
                (campaign, seed),
                &id,
                SQUARE,
                (&fall, None, None),
            );
            let made = made.unwrap_or_else(|e| panic!("{id} seed {seed}: {e}"));
            let ports = routed(campaign, seed, cell);
            let area = world_area(&CONTENT, campaign, cell).expect("a crossing");
            let setting = Setting::read(&CONTENT, &area, seed, SQUARE);
            let surface = setting.crossing.as_ref().expect("a crossing").surface;
            let kit = Kit {
                bridge: surface,
                ..Kit::resolve(&CONTENT).expect("the kit")
            };
            let banks = reach::banks_of(made.template(), CONTENT.view("showcase"), (&setting, kit));
            let checked = reach::validate(made.template(), &CONTENT, kit, (&ports, &banks));
            assert_eq!(checked, Ok(()), "{id} seed {seed}");
        }
    }
}

/// A river's square is land with the river through it, not a whole square of water: in every
/// river's square of every campaign's map at least half the cells are dry (the river is a band some
/// twenty columns wide, its course drawn through the squares, `course.rs`; beside a range, the
/// mountain's rock reaches in as well).
#[test]
fn a_river_square_is_land_with_the_river_through_it() {
    let rivers = crossings_and_passes().into_iter();
    let wet_squares: Vec<_> = (rivers.filter(|(_, _, fill)| *fill == Fill::River))
        .filter(|(campaign, cell, _)| {
            let grid = made(campaign, 1, *cell);
            let dry = (grid.iter()).filter(|(_, t)| !wet(**t)).count();
            2 * dry < grid.cells().len()
        })
        .collect();
    assert!(wet_squares.is_empty(), "{wet_squares:?}");
}

/// A crossing spans the river's band, not the square: on the road's row across a crossing
/// pair, both ends are road on dry ground, and the crossing's own surface (the bridge, the ford's
/// shallows) takes less than half of the row, all of it between the two banks.
fn spans_the_band(
    campaign: &str,
    cells: [Pos; 2],
    surface: impl Fn(TerrainId) -> bool,
) -> Vec<String> {
    let mut faults = Vec::new();
    for seed in SEEDS {
        let (from, _) = road_ends(campaign, seed, cells);
        let both = pair(campaign, seed, cells);
        let row = from[0].y;
        let line: Vec<TerrainId> = (0..both.width()).map(|x| both[Pos::new(x, row)]).collect();
        let road = |t: &TerrainId| id(*t) == "dirt_road";
        if !(line.first().is_some_and(road) && line.last().is_some_and(road)) {
            faults.push(format!("seed {seed}: the road's row does not end on road"));
        }
        let over: Vec<usize> = (line.iter().enumerate())
            .filter(|(_, t)| surface(**t))
            .map(|(x, _)| x)
            .collect();
        if over.is_empty() || 2 * over.len() >= line.len() {
            faults.push(format!("seed {seed}: {} cells of the crossing", over.len()));
        }
    }
    faults
}

#[test]
fn a_bridge_spans_the_river_s_band() {
    let (campaign, cells) = BRIDGE;
    let faults = spans_the_band(campaign, cells, |t| id(t) == "bridge");
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_ford_spans_the_river_s_band() {
    let (campaign, cells) = FORD;
    let wading = ["shallow_water", "knee_deep_water", "thigh_deep_water"];
    let faults = spans_the_band(campaign, cells, |t| wading.contains(&id(t)));
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A brook is a river one wades, and a crossing has no say in it: in every campaign's
/// course, no brook's piece starts in a crossing's square or one of a river no one wades (the
/// bridge over Beorhtburna made the river on from it a brook).
#[test]
fn a_brook_starts_in_no_crossing_or_unwadeable_river() {
    let mut faults = Vec::new();
    for campaign in CONTENT.campaigns() {
        let Some(map) = CONTENT.overworld_of(&campaign.id) else {
            continue;
        };
        let world = (
            map.terrain.width() * SQUARE.0,
            map.terrain.height() * SQUARE.1,
        );
        let course = course::Course::of(&CONTENT, map, SQUARE);
        for piece in course.near(Pos::new(0, 0), world, 0) {
            let square = Pos::new(piece.from.0 / SQUARE.0, piece.from.1 / SQUARE.1);
            let deep = !CONTENT.terrain(map.terrain[square]).walkable;
            let fill = CONTENT.fill_at(map, square);
            if piece.brook
                && (matches!(fill, Some(Fill::Crossing(_))) || fill == Some(Fill::River) && deep)
            {
                faults.push(format!("{}: {piece:?} starts in {square}", campaign.id));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A brook runs into a river without bending it: every campaign's river pieces (those not
/// held at a placed level's watercourse) are the same with its brooks' squares made land.
#[test]
fn a_brook_bends_no_river_it_runs_into() {
    let rivers = |map: &crate::content::LevelTemplate| {
        let world = (
            map.terrain.width() * SQUARE.0,
            map.terrain.height() * SQUARE.1,
        );
        let course = course::Course::of(&CONTENT, map, SQUARE);
        (course.near(Pos::new(0, 0), world, 0).into_iter())
            .filter(|s| !s.brook && s.held == (false, false))
            .map(|s| (s.from, s.to))
            .collect::<std::collections::BTreeSet<_>>()
    };
    for campaign in CONTENT.campaigns() {
        let Some(map) = CONTENT.overworld_of(&campaign.id) else {
            continue;
        };
        let mut dry = map.clone();
        for (p, t) in map.terrain.iter() {
            if CONTENT.fill_at(map, p) == Some(Fill::River) && CONTENT.terrain(*t).walkable {
                dry.terrain[p] = map.terrain[p.step(Dir::W)];
            }
        }
        let (with, without) = (rivers(map), rivers(&dry));
        let moved: Vec<_> = with.symmetric_difference(&without).collect();
        assert!(moved.is_empty(), "{}: {moved:?}", campaign.id);
    }
}

/// A placed level's watercourse is a river's course through its square: in every
/// campaign's course, a river runs into each watercourse's lead in and on from its lead out.
#[test]
fn a_watercourse_runs_from_a_river_on_into_a_river() {
    let (mut faults, mut held) = (Vec::new(), 0);
    for campaign in CONTENT.campaigns() {
        let Some(map) = CONTENT.overworld_of(&campaign.id) else {
            continue;
        };
        let world = (
            map.terrain.width() * SQUARE.0,
            map.terrain.height() * SQUARE.1,
        );
        let pieces = course::Course::of(&CONTENT, map, SQUARE).near(Pos::new(0, 0), world, 0);
        for s in pieces.iter().filter(|s| s.held == (true, true)) {
            held += 1;
            let fed = pieces.iter().any(|o| o.to == s.from);
            if !fed || !pieces.iter().any(|o| o.from == s.to) {
                faults.push(format!("{}: {s:?} runs from or into no river", campaign.id));
            }
        }
    }
    assert!(held > 0, "no watercourse in any campaign");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A river whose arrows run off the map runs on out of the world, as one that comes in from the
/// map's edge does: its course never stops short of the edge.
#[test]
fn a_river_that_leaves_the_map_runs_to_its_edge() {
    let (mut faults, mut leaving) = (Vec::new(), 0);
    for campaign in CONTENT.campaigns() {
        let Some(map) = CONTENT.overworld_of(&campaign.id) else {
            continue;
        };
        let pieces = |p: Pos| {
            let origin = Pos::new(p.x * SQUARE.0, p.y * SQUARE.1);
            course::Course::of(&CONTENT, map, SQUARE).near(origin, SQUARE, SQUARE.0)
        };
        let on_map = |(x, y): (i32, i32)| {
            let square = Pos::new(x.div_euclid(SQUARE.0), y.div_euclid(SQUARE.1));
            map.terrain.get(square).is_some()
        };
        for (p, flow) in &map.flow {
            if map.terrain.get(p.step(flow.dir)).is_some() {
                continue;
            }
            leaving += 1;
            if !pieces(*p).iter().any(|s| on_map(s.from) && !on_map(s.to)) {
                faults.push(format!("{}: {p}", campaign.id));
            }
        }
    }
    assert!(leaving > 0, "no river leaves a map");
    assert!(faults.is_empty(), "{faults:#?}");
}
