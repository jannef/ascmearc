//! The fill and the rock chunk at z = 0 (`docs/design/continuous-world.md` §9.2, §10.1, §13
//! O14): on the `walk` dev scenario's surface, a lake or river square is deep water and a
//! mountain square is rock under an underground record, both made, stored, and loaded back as
//! land squares are.

use crate::action::Breach;
use crate::chunk::{CHUNK, Chunk};
use crate::content::LevelKind;
use crate::geom::Pos;
use crate::temperature::{Temperature, UNDERGROUND};
use crate::test_support::{run, stand_at, world};
use crate::world::World;
use crate::world::turn::record::Residency;

/// A mountain square of the showcase's Wildlands, and the hills square south of it.
const MOUNTAIN: Chunk = Chunk::new(52, 4);
const HILLS: Chunk = Chunk::new(52, 5);
/// A lake square (a pond), and the grassland square west of it.
const LAKE: Chunk = Chunk::new(56, 25);
const GRASS: Chunk = Chunk::new(55, 25);

/// A cell of chunk `c`, `dx` and `dy` into it.
fn cell(c: Chunk, dx: i32, dy: i32) -> Pos {
    let o = c.origin();
    Pos::new(o.x + dx, o.y + dy)
}

fn anchor(w: &World) -> Chunk {
    w.state.current().anchor.expect("an anchor")
}

/// The player stood in the middle of chunk `c` of the walk and the anchor's rule applied: the
/// anchor moves there and its focus is made (no time passes).
fn go(w: &mut World, c: Chunk) {
    stand_at(w, cell(c, CHUNK / 2, CHUNK / 2));
    w.refocus();
    assert_eq!(anchor(w), c);
}

/// The walk anchored at chunk `c`, its focus made.
fn at(c: Chunk) -> World {
    let mut w = world("walk");
    go(&mut w, c);
    w
}

/// The terrain at `p` of the run's level, under any ice the weather laid on it.
fn under(w: &World, p: Pos) -> Option<crate::content::TerrainId> {
    let level = w.state.current();
    let ice = level.ice.get(&p).map(|ice| ice.water);
    ice.or(level.terrain.get(p).copied())
}

/// The terrain land square `c` of the run's surface is generated with.
fn generated(w: &World, c: Chunk) -> crate::grid::Grid<crate::content::TerrainId> {
    let id = crate::content::local_area_id(Pos::new(c.x, c.y));
    let at = (w.state.campaign.as_str(), w.state.seed);
    let made = crate::mapgen::square_terrain(&w.content, at, &id, (CHUNK, CHUNK));
    made.expect("a land square").template().terrain.clone()
}

/// The terrain's id at `p` of the run's level, under any ice.
fn id_at(w: &World, p: Pos) -> &str {
    &w.content.terrain(under(w, p).expect("loaded")).id
}

#[test]
fn a_mountain_squares_rim_is_all_rock_and_its_neighbours_facing_rim_is_as_the_rim_rule_lays_it() {
    let w = at(HILLS);
    assert_eq!(w.state.current().residency(MOUNTAIN), Residency::Loaded);
    let rim = (0..CHUNK).flat_map(|i| {
        [(i, 0), (i, CHUNK - 1), (0, i), (CHUNK - 1, i)].map(|(x, y)| cell(MOUNTAIN, x, y))
    });
    for p in rim {
        let def = w.content.terrain(under(&w, p).expect("loaded"));
        assert!(def.stone && !def.walkable, "{p:?} is {}", def.id);
    }
    // The hills' north row, facing the mountain, is the row their generator lays.
    let hills = generated(&w, HILLS);
    for x in 0..CHUNK {
        let p = cell(HILLS, x, 0);
        assert_eq!(under(&w, p), Some(hills[Pos::new(x, 0)]), "{p:?}");
    }
}

#[test]
fn a_cell_dug_into_a_mountain_is_underground_while_the_hills_cell_beside_it_is_not() {
    let mut w = at(HILLS);
    let face = cell(MOUNTAIN, CHUNK / 2, CHUNK - 1);
    w.break_wall(face, Breach::Dug, &mut Vec::new());
    assert!(w.content.terrain(under(&w, face).expect("loaded")).walkable);
    let content = w.content.clone();
    stand_at(&mut w, face);
    let here = w.state.here();
    assert_eq!((here.id.as_str(), here.kind), ("rock", LevelKind::Dungeon));
    assert!(w.state.sky(&content).is_none(), "no sky in the rock");
    let underground = Temperature::degrees(UNDERGROUND.into());
    assert_eq!(w.temperature_at(face), underground);
    let beside = cell(HILLS, CHUNK / 2, 0);
    stand_at(&mut w, beside);
    assert_eq!(w.state.here().kind, LevelKind::Outdoor);
    assert!(
        w.state.sky(&content).is_some(),
        "the hills are under the sky"
    );
    assert_eq!(
        w.state.here().temperature,
        None,
        "the weather's temperature"
    );
}

#[test]
fn a_lake_square_is_all_deep_water_and_its_neighbours_rim_meets_it_deep() {
    let w = at(GRASS);
    assert_eq!(w.state.current().residency(LAKE), Residency::Loaded);
    for y in 0..CHUNK {
        for x in 0..CHUNK {
            assert_eq!(id_at(&w, cell(LAKE, x, y)), "deep_water", "({x}, {y})");
        }
    }
    // The grassland's east column, facing the lake, is as generated, and deep wherever the
    // band's deep water reaches it: deep meets deep across the chunk line (#3343).
    let grass = generated(&w, GRASS);
    let mut reached = 0;
    for y in 0..CHUNK {
        let p = cell(GRASS, CHUNK - 1, y);
        assert_eq!(under(&w, p), Some(grass[Pos::new(CHUNK - 1, y)]), "{p:?}");
        if id_at(&w, cell(GRASS, CHUNK - 2, y)) == "deep_water" {
            assert_eq!(id_at(&w, p), "deep_water", "{p:?}");
            reached += 1;
        }
    }
    assert!(reached > 0, "the band's deep water reaches the rim");
}

/// A land square beside a lake is made from the world map alone, never from its neighbours'
/// cells: made alone, it is cell for cell what it is when made after every square around it.
#[test]
fn a_square_beside_a_lake_is_made_alike_alone_or_after_its_neighbours() {
    let w = world("walk");
    let alone = generated(&w, GRASS);
    let at = (w.state.campaign.as_str(), w.state.seed);
    for d in crate::geom::Dir::ALL {
        let (dx, dy) = d.delta();
        let id = crate::content::local_area_id(Pos::new(GRASS.x + dx, GRASS.y + dy));
        // Whatever kind of square it is; one that is not made is skipped.
        let _ = crate::mapgen::square_terrain(&w.content, at, &id, (CHUNK, CHUNK));
    }
    assert!(generated(&w, GRASS) == alone, "made alike");
}

#[test]
fn mountain_and_lake_squares_are_made_stored_and_loaded_back_alike_with_the_cache_or_without() {
    let mut with = world("walk");
    let mut without = world("walk");
    without.drop_chunk_cache();
    // Ten anchor moves: by the lake, away so it is stored, back; by the mountain, away, back;
    // and once more by the lake. Each move with where the lake and the mountain are then.
    use Residency::{Loaded, Stored, Unmade};
    let steps = [
        ((55, 25), Loaded, Unmade),
        ((59, 23), Stored, Unmade),
        ((55, 24), Loaded, Unmade),
        ((52, 8), Stored, Unmade),
        ((52, 5), Stored, Loaded),
        ((52, 9), Stored, Stored),
        ((52, 5), Stored, Loaded),
        ((55, 25), Loaded, Stored),
        ((59, 23), Stored, Stored),
        ((55, 25), Loaded, Stored),
    ];
    for (n, ((x, y), lake, mountain)) in steps.into_iter().enumerate() {
        for w in [&mut with, &mut without] {
            go(w, Chunk::new(x, y));
            run(w, "wait*5");
            let level = w.state.current();
            assert_eq!(level.residency(LAKE), lake, "the lake after move {n}");
            assert_eq!(
                level.residency(MOUNTAIN),
                mountain,
                "the mountain after move {n}"
            );
        }
        assert_eq!(with.state_hash(), without.state_hash(), "after move {n}");
    }
}
