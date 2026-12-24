//! Heretogaburg, the last duke's seat (`campaigns/ascmearc/data/dungeons/heretogaburg.toml`)
//! on the castle generator: eight castle floors of 104×48, danger 26 at the gate to 40 on the
//! roof. The castle climbs (`climbs`): the gate floor stands on the land, its gate in the
//! gatehouse's wall, each floor's way on is a `<` up, under the next floor's `>` back down in a
//! tower; the eighth floor is the roof, under the open sky, with the duke's hall in the site's plot
//! and no way on.

use super::site;
use crate::chunk::CHUNK;
use crate::content::{LevelKind, LevelTemplate, StairsDir, TerrainId};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::mapgen::floors_tests::{Made, make, swept};
use crate::mapgen::{Lay, MAX_ATTEMPTS, Terrain, contents};
use crate::test_support::CONTENT;

const BRANCH: &str = "heretogaburg";

fn site_of(f: &Made) -> site::CastleSite {
    site::castle_site(&CONTENT, f.seed, f.def).expect("a site")
}

/// Each floor's stairs, in order: no stair out of the gate floor, and every floor's `<` up to the
/// next in a tower, on the cell of the next floor's `>` back, where one arrives; the roof's `>`
/// alone.
#[test]
fn the_castle_climbs_from_its_gate_up_the_towers() {
    for seed in 0..4 {
        let floors: Vec<&Made> = swept(BRANCH).filter(|f| f.seed == seed).collect();
        let site = site_of(floors[0]);
        let mut way_in = (StairsDir::Up, site.towers[0].stair, None);
        for f in floors {
            let gate = f.depth == 1;
            let at = format!("{} seed {seed}", f.level.id);
            let stairs: Vec<_> = (f.level.stairs.iter())
                .map(|s| (s.dir, s.pos, s.to.map(String::from)))
                .collect();
            assert_eq!(stairs.first() == Some(&way_in), !gate, "{at}");
            assert_eq!(f.level.player_start, Some(way_in.1), "{at}");
            if f.def.is_roof(f.depth) {
                assert_eq!(stairs.len(), 1, "{at}: no way on from the roof");
                continue;
            }
            let next = Some(f.def.level_id(f.depth + 1));
            let [(StairsDir::Up, up, to)] = &stairs[usize::from(!gate)..] else {
                panic!("{at}: {stairs:?}");
            };
            assert_eq!(*to, next, "{at}");
            assert!(site.tower_of_stair(*up).is_some(), "{at}");
            way_in = (StairsDir::Down, *up, Some(f.level.id.clone()));
        }
    }
}

/// The castle stands in the open from its gate to its roof: outside its walls every floor is open
/// air and nothing of rock; a way on it lies within them; and the roof's bailey is open.
#[test]
fn every_floor_stands_in_the_open_air() {
    for f in swept(BRANCH) {
        let at = format!("{} seed {}", f.level.id, f.seed);
        assert_eq!(f.level.kind, LevelKind::Outdoor, "{at}");
        let site = site_of(f);
        let air = CONTENT.air();
        for (p, t) in f.level.terrain.iter().filter(|(p, _)| site.is_outside(*p)) {
            let road = f.depth == 1 && CONTENT.terrain(*t).is_way();
            assert!(Some(*t) == air || road, "{at}: {p}");
        }
        let (b0, b1) = site.bailey;
        let bailey = (b0.y..=b1.y).flat_map(|y| (b0.x..=b1.x).map(move |x| Pos::new(x, y)));
        assert!(
            bailey.clone().all(|p| Some(f.level.terrain[p]) != air),
            "{at}"
        );
        if f.def.is_roof(f.depth) {
            let open = |p: &Pos| {
                let t = CONTENT.terrain(f.level.terrain[*p]);
                t.walkable && !t.roofed
            };
            assert!(
                bailey.clone().filter(open).count() * 2 > bailey.count(),
                "{at}"
            );
        }
    }
}

/// Between its towers the roof's outer wall is a parapet, to look over at the land.
#[test]
fn a_parapet_runs_round_the_roof() {
    let parapet = CONTENT.terrain_id("parapet").expect("a parapet");
    for f in swept(BRANCH).filter(|f| f.def.is_roof(f.depth)) {
        let site = site_of(f);
        let outer = |p: &Pos| site.ring[*p] == site::OUTER && site.tower_at[*p] == site::NONE;
        let line = f.level.terrain.iter().filter(|(p, _)| outer(p));
        let (laid, other): (Vec<_>, Vec<_>) = line.partition(|(_, t)| **t == parapet);
        assert!(laid.len() > 100, "seed {}: {}", f.seed, laid.len());
        assert_eq!(other, [], "seed {}", f.seed);
    }
}

#[test]
fn the_duke_waits_on_the_roof_in_his_plot_and_the_rain_falls_on_him() {
    let duke = CONTENT.creature_id("last_duke").expect("the duke");
    for f in swept(BRANCH).filter(|f| f.def.is_roof(f.depth)) {
        let plot = site_of(f).plot.expect("a plot for the duke's hall");
        let at = (f.level.creatures.iter())
            .find(|c| c.creature == duke)
            .map(|c| c.pos)
            .expect("the duke on the roof");
        let inside =
            (plot.min.x..=plot.max.x).contains(&at.x) && (plot.min.y..=plot.max.y).contains(&at.y);
        assert!(
            inside,
            "seed {}: the duke at {at}, the plot {plot:?}",
            f.seed
        );
        assert!(
            !CONTENT.terrain(f.level.terrain[at]).roofed,
            "seed {}",
            f.seed
        );
    }
}

/// The castle's square of the surface in the run of `seed`: its terrain, the gate floor on it, and
/// that floor's corner there.
fn square(seed: u64) -> (Terrain, Pos) {
    let lay = Lay::of_run(&CONTENT, "ascmearc", seed).expect("a world");
    let world = CONTENT.world_of("ascmearc").expect("a world");
    let lies = world.place("heretogaburg:1").expect("its gate").in_chunk();
    let c = world.place("heretogaburg:1").expect("its gate").chunk();
    let id = CONTENT.surface_square("ascmearc", c).expect("land");
    let made = lay.terrain(&CONTENT, ("ascmearc", seed), &id);
    (made.expect("made"), Pos::new(lies.cells.x, lies.cells.y))
}

/// What the castle's square promises, whatever the seed: the road that comes to its corner ends at
/// the gate, a door in the wall; all inside lies under a roof; the walls are whole and nothing of
/// the land is within them; and everywhere is reached from the road.
fn stands_on_the_land(seed: u64) {
    let (terrain, corner) = square(seed);
    let at = |p: Pos| Pos::new(corner.x + p.x, corner.y + p.y);
    let floor: LevelTemplate = terrain.template().clone();
    let land = contents(&CONTENT, terrain, &Default::default());
    let def = |p: Pos| CONTENT.terrain(land.terrain[p]);
    assert_eq!(
        (land.id.as_str(), land.kind),
        ("heretogaburg:1", LevelKind::Outdoor)
    );
    // From outside the gate back along the road.
    let start = floor.player_start.expect("its gatehouse");
    let gate = Pos::new(1, start.y);
    assert!(
        def(at(gate)).is_closed_door(),
        "seed {seed}: {}",
        def(at(gate)).id
    );
    let mut road = Grid::new(CHUNK, CHUNK, false);
    let mut from = vec![at(gate.step(Dir::W))];
    while let Some(p) = from.pop() {
        let on = |p: Pos| def(p).id == "dirt_road" || def(p).id == "bridge";
        if land.terrain.get(p).is_some() && on(p) && !road[p] {
            road.set(p, true);
            from.extend(Dir::ALL.map(|d| p.step(d)));
        }
    }
    assert!(
        road[Pos::new(0, 0)] || road[Pos::new(1, 1)],
        "seed {seed}: the road to the corner"
    );
    let air = CONTENT.air();
    for (p, &t) in floor.terrain.iter().filter(|(_, t)| Some(**t) != air) {
        let (q, own) = (at(p), CONTENT.terrain(t));
        // A chest or a hoard may lie there now.
        assert!(land.terrain[q] == t || own.walkable, "seed {seed}: {q}");
        // Its floor and what stands on it, before the trail of any creature.
        let ground = floor.ground.get(&p).copied().or(floor.floor);
        let roofed =
            own.roofed || (own.on_ground() && ground.is_some_and(|g| CONTENT.terrain(g).roofed));
        assert!(
            roofed || !own.is_way() || p.x == 0,
            "seed {seed}: {} at {q}",
            own.id
        );
    }
    assert!(
        land.terrain.iter().all(|(_, t)| Some(*t) != air),
        "seed {seed}: air"
    );
    // Nor is the rock of the walls' inside out on the land, where a pocket beside them is overgrown.
    let outside = |p: Pos| {
        let own = floor.terrain.get(Pos::new(p.x - corner.x, p.y - corner.y));
        own.is_none_or(|t| Some(*t) == air)
    };
    let rock = |(p, t): &(Pos, &TerrainId)| outside(*p) && CONTENT.terrain(**t).id == "void";
    assert_eq!(land.terrain.iter().find(rock), None, "seed {seed}: rock");
    let ways = land.ways(&CONTENT);
    let reached = ways.walked(at(gate));
    let sealed = |p: Pos| land.in_room(&CONTENT, p, |e| e.sealed.is_some());
    let cut_off = (land.terrain.iter().map(|(p, _)| p))
        .find(|&p| ways.passable(p) && !reached[p] && !sealed(p));
    assert_eq!(cut_off, None, "seed {seed}");
}

/// The last attempt's open hall has a gate at the same end too.
#[test]
fn the_open_hall_has_a_gate() {
    for seed in 0..12 {
        let made = make(
            &CONTENT,
            ("ascmearc", seed),
            ("heretogaburg:1", MAX_ATTEMPTS),
        );
        let level = made.level;
        let way = |p: Pos| CONTENT.terrain(level.terrain[p]).is_way();
        let start = level.player_start.expect("its middle");
        assert!(
            (0..=start.x).all(|x| way(Pos::new(x, start.y))),
            "seed {seed}"
        );
        let gate = level.terrain[Pos::new(1, start.y)];
        assert!(CONTENT.terrain(gate).is_closed_door(), "seed {seed}");
    }
}

#[test]
fn the_castle_stands_on_the_land_and_the_road_leads_to_its_gate() {
    (0..12).for_each(stands_on_the_land);
}

/// [`stands_on_the_land`] on many seeds.
#[test]
#[ignore = "the long sweep: run weekly and by hand (#1514)"]
fn the_castle_stands_on_the_land_for_many_seeds() {
    (0..400).for_each(stands_on_the_land);
}
