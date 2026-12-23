//! The square generator at the continuous world's size, 120 × 120 (docs/design/continuous-world.md
//! §3.1, §8.6 "O8's terms"): every square of every map with a local area is made, for
//! three seeds, with no `Exhausted`; its ports meet its neighbours' on both rims; and none takes
//! more than twice the median's attempts (the time `sweep --time --area-size` reports follows the
//! attempts: each costs about the same).

use super::*;
use crate::content::local_area_id;
use crate::mapgen::shallows::laid;
use crate::test_support::{CONTENT, scene};

/// The continuous world's square.
const SQUARE: (i32, i32) = (120, 120);

/// One square as made: how many attempts it took, its ports, and its rim (the four sides, N, E,
/// S, W, each from its west or north end), or why it could not be made.
struct Made {
    attempts: u32,
    ports: Vec<Port>,
    rim: Result<[Vec<TerrainId>; 4], String>,
    floor: Option<TerrainId>,
}

/// The rim cells of side `side` of `level`, from the west or north end.
fn side(level: &LevelTemplate, side: Dir) -> Vec<TerrainId> {
    let len = ports::length(SQUARE, side);
    (0..len)
        .map(|o| level.terrain[ports::rim_cell(SQUARE, side, o)])
        .collect()
}

/// The square of overworld cell `cell` of `campaign`, made at [`SQUARE`] for `seed`.
fn make_square(campaign: &str, seed: u64, cell: Pos) -> Made {
    let id = local_area_id(cell);
    let area = CONTENT.local_area(campaign, &id).expect("an area");
    let setting = Setting::read(&CONTENT, &area, seed, SQUARE);
    let streams = fall::Fall::of(&CONTENT, area.overworld, seed).at(area.pos);
    let ports = ports::route(&CONTENT, &area, &setting, &streams);
    let (made, effort) =
        generate_sized(&CONTENT, (campaign, seed), &id, SQUARE, Default::default());
    let floor = made.as_ref().ok().and_then(|l| l.floor);
    let rim = made
        .map(|l| [Dir::N, Dir::E, Dir::S, Dir::W].map(|d| side(&l, d)))
        .map_err(|e| format!("{campaign} {id} seed {seed}: {e}"));
    Made {
        attempts: effort.attempts,
        ports,
        rim,
        floor,
    }
}

/// Whether rim cell `t` is what `port` says: a road or its bridge, the square's open ground, or
/// shallow water (a band's water where a stream runs into one).
fn port_cell_ok(t: TerrainId, kind: PortKind, floor: Option<TerrainId>) -> bool {
    let id = |name: &str| CONTENT.terrain_id(name).expect("terrain");
    match kind {
        PortKind::Road => t == id("dirt_road") || t == id("bridge"),
        PortKind::Lane => t == id("dirt_road"),
        PortKind::Way => Some(t) == floor,
        PortKind::Stream => [
            id("shallow_water"),
            id("water"),
            id("running_water"),
            id("deep_water"),
        ]
        .contains(&laid(t)),
    }
}

/// Where `side`'s rim lies in [`Made::rim`].
fn index(side: Dir) -> usize {
    [Dir::N, Dir::E, Dir::S, Dir::W]
        .iter()
        .position(|d| *d == side)
        .expect("a straight side")
}

/// What is wrong at the edge between `a` (at `cell`) and its neighbour `b` on `side`: ports that
/// differ, or a port's rim cell on either side that is not what the port says.
fn edge_faults(cell: Pos, side: Dir, a: &Made, b: &Made) -> Vec<String> {
    let facing = |m: &Made, s: Dir| -> Vec<Port> {
        (m.ports.iter().copied()).filter(|p| p.side == s).collect()
    };
    let (mine, theirs) = (facing(a, side), facing(b, side.opposite()));
    let key = |ps: &[Port]| {
        ps.iter()
            .map(|p| (p.kind, p.at, p.width))
            .collect::<Vec<_>>()
    };
    if key(&mine) != key(&theirs) {
        return vec![format!("{cell} {side}: ports {mine:?} against {theirs:?}")];
    }
    let (Ok(ra), Ok(rb)) = (&a.rim, &b.rim) else {
        return Vec::new();
    };
    let mut faults = Vec::new();
    for port in &mine {
        for o in port.at..port.at + port.width {
            let ta = ra[index(side)][o as usize];
            let tb = rb[index(side.opposite())][o as usize];
            if !port_cell_ok(ta, port.kind, a.floor) || !port_cell_ok(tb, port.kind, b.floor) {
                faults.push(format!("{cell} {side}: {port:?} at {o}"));
            }
        }
    }
    faults
}

/// Every square of `campaign`'s overworld with a local area, made for `seed`, by cell; made on
/// every thread the machine has (each square alone, so the result is the same however split).
fn every_square(campaign: &str, seed: u64) -> BTreeMap<Pos, Made> {
    let map = CONTENT.overworld_of(campaign).expect("an overworld");
    let cells: Vec<Pos> = (0..map.terrain.height())
        .flat_map(|y| (0..map.terrain.width()).map(move |x| Pos::new(x, y)))
        .filter(|p| CONTENT.local_area(campaign, &local_area_id(*p)).is_some())
        .collect();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = cells.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let parts: Vec<_> = (cells.chunks(chunk))
            .map(|part| {
                scope.spawn(move || {
                    (part.iter())
                        .map(|p| (*p, make_square(campaign, seed, *p)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        (parts.into_iter())
            .flat_map(|h| h.join().expect("a thread"))
            .collect()
    })
}

/// O8's red test: at 120 × 120, every square of every map with a local area, for three seeds,
/// is made (never `Exhausted`), its ports meet its east and south neighbours' with the right
/// cells on both rims, and the most attempts any took are within twice the median.
#[test]
#[ignore = "the full sweep, minutes long: run weekly and by hand (#1514)"]
fn every_square_at_120_is_made_and_meets_its_neighbours() {
    let mut failed = Vec::new();
    let mut attempts = Vec::new();
    for campaign in CONTENT.campaigns() {
        if CONTENT.overworld_of(&campaign.id).is_none() {
            continue;
        }
        for seed in 1..=3 {
            let squares = every_square(&campaign.id, seed);
            for (cell, made) in &squares {
                attempts.push(made.attempts);
                if let Err(e) = &made.rim {
                    failed.push(e.clone());
                }
                for side in [Dir::E, Dir::S] {
                    if let Some(other) = squares.get(&cell.step(side)) {
                        failed.extend(edge_faults(*cell, side, made, other));
                    }
                }
            }
        }
    }
    assert!(attempts.len() > 3000, "{}", attempts.len());
    failed.truncate(40);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    attempts.sort_unstable();
    let (median, worst) = (attempts[attempts.len() / 2], attempts[attempts.len() - 1]);
    assert!(
        worst <= 2 * median,
        "worst {worst} attempts, median {median}"
    );
}

/// A 20 × 10 land of grass with a road cell at (14, 5) ringed by laid deep water: a pocket the
/// ordinary join cannot reach (it never clears what is laid) nor grow over (a road is laid).
fn walled_off() -> (Land<'static>, Pos) {
    let kit = Kit::resolve(&CONTENT).expect("kit");
    let world = noise::World {
        seed: 1,
        origin: Pos::new(0, 0),
    };
    let mut land = Land::new(CONTENT.view("showcase"), kit, world, kit.grass, (20, 10));
    let road = Pos::new(14, 5);
    for dir in Dir::ALL {
        land.set(road.step(dir), kit.deep_water);
        land.set_claim(road.step(dir), land::Claim::Fixed);
    }
    land.set(road, kit.road);
    land.set_claim(road, land::Claim::Fixed);
    land.seal_rim();
    (land, road)
}

/// A stream that would run through a location's entrance bends round it, unbroken, and goes on.
#[test]
fn a_stream_bends_round_an_entrance() {
    let (land, _) = walled_off();
    let (run, at) = (
        water::line4(Pos::new(1, 5), Pos::new(11, 5)),
        Pos::new(6, 5),
    );
    let way = water::past(&land, &run, (at, (1, 1)));
    assert_eq!((way.first(), way.last()), (run.first(), run.last()));
    let step = |p: &[Pos]| (p[0].x - p[1].x).abs() + (p[0].y - p[1].y).abs();
    assert!(way.windows(2).all(|p| step(p) == 1), "{way:?}");
    assert!(way.iter().all(|p| p.chebyshev(at) > 1), "{way:?}");
}

/// The last attempt's join reaches a pocket walled off by what is laid, which the ordinary join
/// gives up on.
#[test]
fn the_last_attempts_join_crosses_what_is_laid() {
    let (mut land, road) = walled_off();
    let start = land.center;
    assert!(reach::join(&mut land.clone(), start, false).is_none());
    assert!(reach::join(&mut land, start, true).is_some());
    let (w, h) = (land.width(), land.height());
    let reached = ascmearc_floors::search::flood(w, h, [start], |p| land.is_walkable(p));
    assert!(reached[road]);
    assert!(land.cells().all(|p| !land.is_walkable(p) || reached[p]));
}

/// The last attempt's join fords laid deep water with shallow water, never dry ground, so no dry
/// cell is left beside the deep.
#[test]
fn the_last_attempts_join_fords_deep_water_with_shallow() {
    let (mut land, road) = walled_off();
    let start = land.center;
    assert!(reach::join(&mut land, start, true).is_some());
    let kit = land.kit;
    let ford: Vec<Pos> = (Dir::ALL.iter())
        .map(|d| road.step(*d))
        .filter(|p| land.get(*p) != Some(kit.deep_water))
        .collect();
    assert!(!ford.is_empty(), "the join crosses the deep water");
    for p in ford {
        let name = &CONTENT.terrain(land.get(p).expect("on the land")).id;
        assert_eq!(
            land.get(p),
            Some(kit.shallow_water),
            "{name} at {p} in the deep"
        );
    }
}

/// Holtwīc moved beside Līctūn, their road ends at other columns: both squares put the road
/// between them in the same place.
#[test]
fn two_placed_levels_side_by_side_share_their_road_port() {
    let (from, to) = (Pos::new(18, 17), Pos::new(19, 31));
    let map = "campaigns/ascmearc/levels/ascmearc.toml";
    let text = include_str!("../../../../../assets/campaigns/ascmearc/levels/ascmearc.toml");
    let head = text.find("map = '''\n").expect("a map") + "map = '''\n".len();
    let mut rows: Vec<Vec<char>> = text[head..].lines().map(|l| l.chars().collect()).collect();
    let town = rows[from.y as usize][from.x as usize];
    rows[from.y as usize][from.x as usize] = ':';
    rows[to.y as usize][to.x as usize] = town;
    let rows: Vec<String> = rows.into_iter().map(String::from_iter).collect();
    let content = scene("")
        .edit(
            "campaigns/ascmearc/data/world.toml",
            "chunk = [18, 17]",
            "chunk = [19, 31]",
        )
        .file(map, &format!("{}{}\n", &text[..head], rows.join("\n")))
        .content();
    let port = |at: Pos, side: Dir| placed::aligned(&content, ("ascmearc", at), side, SQUARE);
    let south = to.step(Dir::S);
    assert!(port(to, Dir::S).is_some());
    assert_eq!(port(to, Dir::S), port(south, Dir::N));
}
