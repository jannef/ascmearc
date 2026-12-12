//! Crossings and the pass on the world (docs/design/continuous-world.md §9.2, §13 O15): a bridge
//! or a ford square is the river with the road across it, the pass rock with a cut through it,
//! each made by `mapgen::square_terrain` at 120 × 120 from the seed and the place alone, its rims
//! meeting its neighbours'.

use super::*;
use crate::content::local_area_id;
use crate::grid::Grid;
use crate::test_support::CONTENT;

/// The continuous world's square.
const SQUARE: (i32, i32) = (120, 120);
const SEEDS: [u64; 3] = [1, 2, 3];

/// The Wildlands' bridge: two squares side by side, the river running north to south through
/// both, the road west to east over it.
const BRIDGE: (&str, [Pos; 2]) = ("showcase", [Pos::new(62, 21), Pos::new(63, 21)]);
/// The Ascmearc's ford over Blæcwæter: two squares side by side, the road west to east.
const FORD: (&str, [Pos; 2]) = ("ascmearc", [Pos::new(85, 28), Pos::new(86, 28)]);
/// The pass, Beorggeat: mountains on every side but the road's, east.
const PASS: (&str, Pos) = ("ascmearc", Pos::new(12, 28));

/// The terrain square `cell` of `campaign`'s surface is made with for `seed`.
fn made(campaign: &str, seed: u64, cell: Pos) -> Grid<TerrainId> {
    let id = local_area_id(cell);
    let made = crate::mapgen::square_terrain(&CONTENT, (campaign, seed), &id, SQUARE);
    let made = made.unwrap_or_else(|e| panic!("{campaign} {id} seed {seed}: {e}"));
    made.template().terrain.clone()
}

/// The ports square `cell` of `campaign`'s surface lays for `seed`, as the world routes them
/// (`ports::route_in`), from the map and the seed alone; none for a square the local generator
/// does not make.
fn routed(campaign: &str, seed: u64, cell: Pos) -> Vec<Port> {
    let Some(area) = world_area(&CONTENT, campaign, cell) else {
        return Vec::new();
    };
    let setting = Setting::read(&CONTENT, &area, seed, SQUARE);
    let streams = fall::Fall::of(&CONTENT, area.overworld, seed).at(area.pos);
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
    let mut seen = Grid::new(grid.width(), grid.height(), false);
    let mut queue: std::collections::VecDeque<Pos> =
        (from.iter().copied()).filter(|p| on(grid[*p])).collect();
    for p in &queue {
        seen[*p] = true;
    }
    while let Some(p) = queue.pop_front() {
        if to.contains(&p) {
            return true;
        }
        for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
            let q = p.step(d);
            if grid.get(q).is_some_and(|t| on(*t)) && !seen[q] {
                seen[q] = true;
                queue.push_back(q);
            }
        }
    }
    false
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

/// Every rim cell of `grid` (one square) on a side facing a river or a lake is deep water.
fn wet_sides_deep(campaign: &str, cell: Pos, grid: &Grid<TerrainId>) -> Vec<String> {
    let mut faults = Vec::new();
    for side in [Dir::N, Dir::E, Dir::S, Dir::W] {
        if beside(campaign, cell, side) != Some(crate::content::Fill::Water) {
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

/// The pass's faults for `seed`: no way from its west rim to its east neighbour's ports, a rim
/// cell facing a mountain that is not rock (but the cut's mouth, one run on its west rim), or a
/// port cell of the land beside that is not open.
fn pass_faults(seed: u64) -> Vec<String> {
    let (campaign, cell) = PASS;
    let grid = made(campaign, seed, cell);
    let walk = |t: TerrainId| CONTENT.terrain(t).walkable;
    let mut faults = Vec::new();
    let ports: Vec<Pos> = (facing(campaign, seed, cell, Dir::E).into_iter())
        .flat_map(|p| p.cells(SQUARE))
        .collect();
    if ports.is_empty() {
        faults.push("no port on the east".to_string());
    }
    for p in &ports {
        if !walk(grid[*p]) {
            faults.push(format!("east port cell {p} is {}", id(grid[*p])));
        }
    }
    let mouth: Vec<Pos> = rim(Dir::W).into_iter().filter(|p| walk(grid[*p])).collect();
    if !way(&grid, walk, &mouth, &ports) {
        faults.push(format!("no way from the west rim {mouth:?} to {ports:?}"));
    }
    // The mouth is one run of the west rim.
    if mouth.windows(2).any(|w| w[1].y != w[0].y + 1) {
        faults.push(format!("the west mouth is not one run: {mouth:?}"));
    }
    for side in [Dir::N, Dir::E, Dir::S, Dir::W] {
        if beside(campaign, cell, side) != Some(crate::content::Fill::Rock) {
            continue;
        }
        for p in rim(side) {
            if !rock(grid[p]) && !(side == Dir::W && mouth.contains(&p)) {
                faults.push(format!("{side:?} rim {p} is {}", id(grid[p])));
            }
        }
    }
    faults
}

/// The pass (the Ascmearc's (12, 28), at the generator): a walkable way from its west rim to the
/// port of the road's square on its east, every other rim cell facing a mountain rock.
#[test]
fn the_pass_is_a_way_cut_through_rock_from_the_west_rim_to_the_east_port() {
    let faults = pass_faults(1);
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The most facing rim cells in a row with water on one side of a chunk line and none on the
/// other: a shore that crosses the line where the two squares' rims (one row apart, their world
/// fields read a cell apart) see it a cell or two apart. A seam would be a long run.
const SHORE_STEP: usize = 2;

/// What is wrong on side `side` of crossing `cell` (`grid`) for `seed` against the square
/// beside it that the local generator makes (land, a location's, a crossing): ports that differ
/// from its, a port cell not walkable on either side, or more than [`SHORE_STEP`] facing cells in
/// a row with water on one side of the line and none on the other (a seam).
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
    let water = |t: TerrainId| {
        let def = CONTENT.terrain(t);
        def.swim || def.flows() || id(t).contains("water")
    };
    let walk = |t: TerrainId| CONTENT.terrain(t).walkable;
    let mut run: Vec<String> = Vec::new();
    for p in rim(side) {
        let q = match side {
            Dir::N => Pos::new(p.x, SQUARE.1 - 1),
            Dir::S => Pos::new(p.x, 0),
            Dir::W => Pos::new(SQUARE.0 - 1, p.y),
            _ => Pos::new(0, p.y),
        };
        if water(grid[p]) != water(other[q]) {
            run.push(format!("{}|{}", id(grid[p]), id(other[q])));
        } else {
            run.clear();
        }
        if run.len() > SHORE_STEP {
            faults.push(format!("{cell} {side:?} a seam to rim {p}: {run:?}"));
        }
        let ported = facing.iter().any(|port| port.cells(SQUARE).contains(&p));
        if ported && !(walk(grid[p]) && walk(other[q])) {
            faults.push(format!(
                "{cell} {side:?} port cell {p}: {} against {}",
                id(grid[p]),
                id(other[q])
            ));
        }
    }
    faults
}

/// Every rim of each crossing and of the pass matches its neighbour's, for three seeds: a
/// river-facing rim the fill's deep water, a land-facing one the land's ports and its shore
/// running on across the line, a crossing beside a crossing the same, the pass's rock where it
/// faces a mountain.
#[test]
fn every_rim_of_a_crossing_and_the_pass_matches_its_neighbours() {
    let mut faults = Vec::new();
    for seed in SEEDS {
        for (campaign, cells) in [BRIDGE, FORD] {
            for cell in cells {
                let grid = made(campaign, seed, cell);
                faults.extend(wet_sides_deep(campaign, cell, &grid));
                for side in [Dir::N, Dir::E, Dir::S, Dir::W] {
                    faults.extend(crossing_side_faults(campaign, seed, (cell, &grid), side));
                }
            }
        }
        faults.extend(
            pass_faults(seed)
                .into_iter()
                .map(|f| format!("seed {seed}: {f}")),
        );
    }
    faults.truncate(40);
    assert!(faults.is_empty(), "{faults:#?}");
}

/// No crossing or pass of any campaign's map fails (§8.6): each is made for three seeds.
#[test]
fn every_crossing_and_pass_is_made() {
    for campaign in CONTENT.campaigns() {
        let Some(map) = CONTENT.overworld_of(&campaign.id) else {
            continue;
        };
        for (p, t) in map.terrain.iter() {
            let def = CONTENT.terrain(*t);
            if def.crossing.is_none() && def.cut.is_none() {
                continue;
            }
            for seed in SEEDS {
                made(&campaign.id, seed, p);
            }
        }
    }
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
            let made = crate::mapgen::square_terrain(&CONTENT, (campaign, seed), &id, SQUARE);
            let made = made.unwrap_or_else(|e| panic!("{id} seed {seed}: {e}"));
            let ports = routed(campaign, seed, cell);
            let area = world_area(&CONTENT, campaign, cell).expect("a crossing");
            let setting = Setting::read(&CONTENT, &area, seed, SQUARE);
            let surface = setting.crossing.expect("a crossing").surface;
            let kit = Kit {
                bridge: surface,
                ..Kit::resolve(&CONTENT).expect("the kit")
            };
            let checked = reach::validate(made.template(), &CONTENT, kit, &ports);
            assert_eq!(checked, Ok(()), "{id} seed {seed}");
        }
    }
}
