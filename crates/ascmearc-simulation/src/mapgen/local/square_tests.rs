//! The square generator at the continuous world's size, 120 × 120 (docs/design/continuous-world.md
//! §3.1, §8.6 "O8's terms"): every square of every map with a local area is made, for
//! three seeds, with no `Exhausted`; its ports meet its neighbours' on both rims; and none takes
//! more than twice the median's attempts (the time `sweep --time --area-size` reports follows the
//! attempts: each costs about the same).

use super::tests::redrawn;
use super::*;
use crate::content::local_area_id;
use crate::mapgen::shallows::laid;
use crate::test_support::CONTENT;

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
    let (from, to) = (Pos::new(12, 24), Pos::new(23, 15));
    let content = redrawn(&[(from, ':'), (to, 'V')])
        .edit(
            "campaigns/ascmearc/data/world.toml",
            "chunk = [12, 24]",
            "chunk = [23, 15]",
        )
        .content();
    let port = |at: Pos, side: Dir| placed::aligned(&content, ("ascmearc", at), side, SQUARE);
    let yard = to.step(Dir::N);
    assert!(port(to, Dir::N).is_some());
    assert_eq!(port(to, Dir::N), port(yard, Dir::S));
}

/// On the world no way leads into a mountain's square, solid rock in every cell, and every square
/// beside one that can be left by another side still has a way out.
#[test]
fn no_way_leads_into_a_mountain() {
    let campaign = "ascmearc";
    let map = CONTENT.overworld_of(campaign).expect("a map");
    let rock = |pos: Pos| CONTENT.fill_at(map, pos) == Some(crate::content::Fill::Rock);
    let mut beside = 0;
    for seed in 0..2 {
        let fall = fall::Fall::of(&CONTENT, map, seed);
        for (pos, _) in map.terrain.iter() {
            let Some(area) = world_area(&CONTENT, campaign, pos) else {
                continue;
            };
            let sides = [Dir::N, Dir::E, Dir::S, Dir::W];
            if !sides.into_iter().any(|d| rock(pos.step(d))) {
                continue;
            }
            beside += 1;
            let setting = Setting::read(&CONTENT, &area, seed, SQUARE);
            let ports = ports::route_in(&CONTENT, &area, &setting, &fall.at(pos), Some(campaign));
            let ways = || ports.iter().filter(|p| p.kind == PortKind::Way);
            let into = ways().find(|p| rock(pos.step(p.side)));
            assert_eq!(into, None, "{pos} seed {seed}");
            let land = |d: Dir| world_area(&CONTENT, campaign, pos.step(d)).is_some();
            let shut = !sides.into_iter().any(land);
            assert!(shut || ways().next().is_some(), "{pos} seed {seed}: no way");
        }
    }
    assert!(beside > 100);
}

/// No way across the land is cut through the rock round a dungeon's entrance, and every port of
/// its square is kept: with a mountain beside it, the rock lies over the rim and off the ports.
#[test]
fn no_way_is_cut_through_the_rock_round_an_entrance() {
    let campaign = "ascmearc";
    let kit = Kit::resolve(&CONTENT).expect("kit");
    let entrances = CONTENT
        .dungeons()
        .filter(|def| CONTENT.is_entrance(&def.first_id()));
    let mut wrong = Vec::new();
    for def in entrances {
        let first = def.first_id();
        let map = CONTENT.overworld_of(campaign).expect("a map");
        let pos = CONTENT.location_of(map, &first).expect("its square");
        let area = world_area(&CONTENT, campaign, pos).expect("land");
        for seed in 0..40 {
            let of = (campaign, seed);
            let floor = crate::mapgen::terrain(&CONTENT, of, &first, None, Default::default());
            let floor = floor.expect("a floor");
            let setting = Setting::read(&CONTENT, &area, seed, SQUARE);
            let streams = fall::Fall::of(&CONTENT, map, seed).at(pos);
            let ports = ports::route_in(&CONTENT, &area, &setting, &streams, Some(campaign));
            let ground = (setting.world, setting.ground);
            let mut land = Land::new(CONTENT.view(campaign), kit, ground.0, ground.1, SQUARE);
            let size = (
                floor.template().terrain.width(),
                floor.template().terrain.height(),
            );
            let block = (floor.template(), crate::content::centred(SQUARE, size));
            let all = placed::stands(&land, block);
            placed::crag(&mut land, block, all, &ports);
            let lay = crate::mapgen::plan::Lay::of_run(&CONTENT, campaign, seed).expect("a world");
            let made = lay.terrain(&CONTENT, of, &local_area_id(pos));
            let visit = crate::mapgen::Visit::default();
            let made = crate::mapgen::contents(&CONTENT, made.expect("a square"), &visit);
            let terrain = &made.terrain;
            let walked = |p: &Pos| CONTENT.terrain(terrain[*p]).walkable;
            let cut = (land.cells()).filter(|p| land.is_laid(*p) && walked(p));
            let cut = cut.count();
            let shut = (ports.iter())
                .filter(|port| port.kind == PortKind::Way)
                .filter(|port| !port.cells(SQUARE).iter().all(walked))
                .count();
            if (cut, shut) != (0, 0) {
                wrong.push(format!(
                    "{first} seed {seed}: {cut} cells cut, {shut} ports shut"
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of them:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
