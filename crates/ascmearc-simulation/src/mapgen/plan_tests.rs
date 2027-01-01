use super::*;
use crate::chunk::chunks_of;
use crate::content::{MARGIN, SurfaceChunk, TerrainId};
use crate::geom::Dir;
use crate::mapgen::passage;
use crate::test_support::{CONTENT, any_way, scene};
use ascmearc_floors::search::reach;
use std::collections::BTreeMap;

/// Whatever the seed, every stair of the Ascmearc stands in both places it joins, an entrance's
/// clear of its square's edge, and every passage crosses from the one place's chunk into the other's.
#[test]
fn a_runs_stairs_and_passages_join_their_places() {
    let world = CONTENT.world_of("ascmearc").expect("a world");
    for seed in 0..8 {
        let plan = Plan::of_run(&CONTENT, "ascmearc", seed).expect("a world");
        assert!(plan.stairs.len() > world.places().stairs.len());
        for stair in &plan.stairs {
            let c = Chunk::of(stair.cell);
            for z in [stair.z.0, stair.z.1] {
                let place = world.places().at(c, z).and_then(|id| world.place(id));
                match place {
                    Some(place) => assert!(place.cells.contains(stair.cell), "{stair:?}"),
                    None => {
                        assert_eq!(z, 0, "seed {seed}: {stair:?}");
                        assert!(c.cells().grown(-MARGIN).contains(stair.cell), "{stair:?}");
                    }
                }
            }
            for z in (stair.z.0 + 2..stair.z.1).step_by(2) {
                assert_eq!(world.places().at(c, z), None, "{stair:?}");
                assert_eq!(plan.stairs_at(c, z).collect::<Vec<_>>(), [stair]);
            }
        }
        for passage in &plan.passages {
            let (a, b) = &passage.places;
            let (from, to) = passage.cells;
            assert_eq!(from.chebyshev(to), 1, "{a} to {b}");
            for (id, cell) in [(a, from), (b, to)] {
                let place = world.place(id).expect("placed");
                assert_eq!(place.z, passage.z);
                assert!(chunks_of(place.cells).any(|c| c == Chunk::of(cell)), "{id}");
            }
        }
        assert_eq!(plan.passages.len(), 2);
    }
}

/// Dēopgang's last way down stands over Gimmwīc's `<`.
#[test]
fn a_floor_over_a_hand_made_level_has_its_stair_there() {
    let world = CONTENT.world_of("ascmearc").expect("a world");
    let town = world.place("gimmwic").expect("placed");
    let up = CONTENT.level("gimmwic").expect("a town").stairs[0].pos;
    let up = Pos::new(town.cells.x + up.x, town.cells.y + up.y);
    let floor = world.place("deopgang:11").expect("placed");
    for seed in 0..8 {
        let given = stairs::of_floor(&CONTENT, seed, "deopgang:11").expect("its stairs");
        let down = given.down[0];
        assert_eq!(Pos::new(floor.cells.x + down.x, floor.cells.y + down.y), up);
    }
}

/// Whatever the seed, the way into every dungeon under the Ascmearc's map stands over its first
/// floor's `<`, hidden or not, on dry ground and joined to its square's rim.
#[test]
fn an_entrance_stands_over_the_stair_below_it() {
    let content = scene("").with_a_hidden_stair().content();
    let world = content.world_of("ascmearc").expect("a world");
    let mut entrances = 0;
    for seed in 0..6 {
        let (at, lay) = (("ascmearc", seed), Lay::of_run(&content, "ascmearc", seed));
        let lay = lay.expect("a lay");
        for stair in lay.plan.stairs.iter().filter(|s| s.z.0 == 0) {
            let c = Chunk::of(stair.cell);
            let square = content.world_square(at.0, (c, 0)).expect("a square");
            if world
                .surface(c)
                .is_some_and(|s| matches!(s, SurfaceChunk::Level(_)))
                || world.places().at(c, 0).is_some()
            {
                continue;
            }
            let made = lay.terrain(&content, at, &square).expect("made");
            let (o, land) = (c.origin(), made.template());
            let p = Pos::new(stair.cell.x - o.x, stair.cell.y - o.y);
            let hidden = land.hidden.get(&p).and_then(|h| h.to.as_deref());
            let open = land
                .stairs
                .iter()
                .find(|s| s.pos == p)
                .and_then(|s| s.to.as_deref());
            let to = hidden
                .or(open)
                .unwrap_or_else(|| panic!("{square} seed {seed}: no way in"));
            assert_eq!(
                world.places().at(c, stair.z.1),
                Some(to),
                "{square} seed {seed}"
            );
            let walked = reach(CHUNK, CHUNK, [p], |q| any_way(land, q));
            let rim = |q: Pos| q.x % (CHUNK - 1) == 0 || q.y % (CHUNK - 1) == 0;
            let out = walked.iter().any(|(q, w)| *w && rim(q));
            assert!(out, "{square} seed {seed}: cut off");
            let wet = |d: &Dir| (content.terrain(land.terrain[p.step(*d)]).id).contains("water");
            assert!(
                !Dir::ALL.iter().any(wet),
                "{square} seed {seed}: in the water"
            );
            entrances += 1;
        }
    }
    assert!(entrances > 6);
}

/// Every place under the Ascmearc's map lies in the rock of its chunk as it is made alone, closed in
/// by its own walls, its stairs on the plan's cells, and its tunnels cut on through that rock; a
/// tower's storey in the open air.
#[test]
fn a_place_lies_whole_in_the_rock_or_the_air_of_its_chunk() {
    let (at, world) = (("ascmearc", 1), CONTENT.world_of("ascmearc"));
    let world = world.expect("a world");
    let lay = Lay::of_run(&CONTENT, at.0, at.1).expect("a lay");
    let void = CONTENT.terrain_id("void").expect("rock");
    let air = CONTENT.air().expect("air");
    let open = |t: &TerrainId| {
        let t = CONTENT.terrain(*t);
        t.walkable || t.transparent
    };
    let floors = (CONTENT.dungeons()).flat_map(|d| d.depths().map(|n| d.level_id(n)));
    let levels = CONTENT.levels().map(|l| l.id.clone());
    let (mut turned, mut tunnels, mut storeys) = (0, 0, 0);
    for id in floors.chain(levels) {
        let Some(place) = world.place(&id).filter(|p| p.z != 0) else {
            continue;
        };
        let c = place.chunk();
        assert_eq!(CONTENT.world_square(at.0, (c, place.z)), Some(id.clone()));
        let mut alone = match CONTENT.level(&id) {
            Some(level) => Terrain::local(at.1, turned_template(level, place.turn), Vec::new()),
            None => {
                let made = crate::mapgen::terrain(&CONTENT, at, &id, None, Shape::default());
                made.expect("made")
            }
        };
        let cut = passage::open(&CONTENT, &mut alone, (&lay.plan, place)).expect("a way");
        tunnels += usize::from(!cut.is_empty());
        let alone = &alone.template().terrain;
        let corner = Pos::new(place.cells.x, place.cells.y);
        let map: BTreeMap<_, _> = (alone.iter())
            .map(|(p, t)| (Pos::new(corner.x + p.x, corner.y + p.y), *t))
            .collect();
        assert_eq!(map.len(), alone.cells().len());
        let made = lay.terrain(&CONTENT, at, &id).expect("made");
        let made: BTreeMap<_, _> = c
            .cells()
            .cells()
            .zip(made.chunks().flat_map(|(_, cells)| cells.to_vec()))
            .collect();
        for (p, t) in &made {
            match map.get(p) {
                Some(own) => assert_eq!(own, t, "{id} at {p}"),
                None if place.z < 0 => assert_eq!(*t, air, "{id} at {p}"),
                None => assert_eq!(open(t), cut.contains(p), "{id} at {p}"),
            }
            // Nothing open shows the rock behind the walls, and only a tunnel leaves the map.
            let mut round = Dir::ALL.iter().filter_map(|d| made.get(&p.step(*d)));
            assert!(*t != void || !round.any(open), "{id}: bare rock at {p}");
            let edge = map.contains_key(p) && !place.cells.grown(-1).contains(*p);
            let shut = !edge || !open(t) || cut.contains(p) || *t == air;
            assert!(shut, "{id} is open at {p}");
        }
        assert!(map.keys().all(|p| made.contains_key(p)), "{id}");
        for stair in lay.plan.stairs_at(c, place.z) {
            let t = CONTENT.terrain(made[&stair.cell]);
            let shut = CONTENT.level(&id).is_some_and(|l| l.burial.is_some());
            assert!(shut || t.stairs.is_some(), "{id}: {} at {stair:?}", t.id);
        }
        turned += usize::from(place.turn != crate::content::Turn::NONE);
        storeys += usize::from(place.z < 0);
    }
    assert!(turned > 0 && storeys > 0);
    assert_eq!(tunnels, 2 * lay.plan.passages.len());
}

/// A dungeon goes on down in another column from a floor of several chunks: one stair joins it to
/// the floor above in the entrance's column, one to the floor below in the new one.
#[test]
fn a_floor_of_several_chunks_leads_on_down_in_another_column() {
    let path = "campaigns/ascmearc/data/dungeons/lytelscraef.toml";
    // Caves cover two chunks at the most.
    const ROOMS: &str = "generator = { kind = \"voronoi\" }\n";
    for (size, chunk) in [
        ("[200, 60]", [1, 0]),
        ("[300, 60]", [2, 0]),
        ("[200, 160]", [1, 1]),
    ] {
        let content = scene("")
            .edit(path, "from = 2", &format!("from = 2\n{ROOMS}size = {size}"))
            .edit(path, "from = 3", &format!("from = 3\nchunk = {chunk:?}"))
            .content();
        let world = content.world_of("ascmearc").expect("a world");
        let [first, wide, on] =
            [1, 2, 3].map(|d| *world.place(&format!("lytelscraef:{d}")).expect("placed"));
        let column = first.chunk();
        let next = Chunk::new(column.x + chunk[0], column.y + chunk[1]);
        assert_eq!((wide.chunk(), on.chunk()), (column, next), "{size}");
        for seed in 0..8 {
            let plan = Plan::of_run(&content, "ascmearc", seed).expect("a world");
            for (above, below, c) in [(first, wide, column), (wide, on, next)] {
                let joins = |s: &&Stair| {
                    s.z == (above.z, below.z)
                        && chunks_of(wide.cells).any(|c| c == Chunk::of(s.cell))
                };
                let stairs: Vec<&Stair> = plan.stairs.iter().filter(joins).collect();
                assert_eq!(stairs.len(), 1, "{size} seed {seed}");
                assert_eq!(Chunk::of(stairs[0].cell), c, "{size} seed {seed}");
            }
        }
    }
}
