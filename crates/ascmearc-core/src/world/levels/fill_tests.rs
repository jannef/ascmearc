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
    // A plant in its phase of the year stands for the plant in leaf (`leaves.rs`).
    let own =
        |t: crate::content::TerrainId| w.content.terrain(t).leaves.as_ref().map_or(t, |y| y.own);
    ice.or(level.terrain.get(p).copied().map(own))
}

/// The terrain land square `c` of the run's surface is generated with.
fn generated(w: &World, c: Chunk) -> crate::grid::Grid<crate::content::TerrainId> {
    let id = crate::content::local_area_id(Pos::new(c.x, c.y));
    let at = (w.state.campaign.as_str(), w.state.seed);
    let made = crate::mapgen::square_terrain(&w.content, at, &id, (CHUNK, CHUNK), fall(w));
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

/// The still-water strips along the chunk lines inside the pond's water (#3352): on each line
/// between two of the land squares around it, the facing rim cells, how many pairs are still
/// water (`water`) on both sides while the cells one in from each rim are deep. Such a pair is
/// a two-cell stripe of shallows across deep water, straight along the line.
fn strips(w: &World) -> Vec<String> {
    let land = |c: Chunk| {
        let id = crate::content::local_area_id(Pos::new(c.x, c.y));
        (w.content.local_area(&w.state.campaign, &id)).map(|_| generated(w, c))
    };
    let squares: Vec<(Chunk, crate::grid::Grid<crate::content::TerrainId>)> = (23..=27)
        .flat_map(|y| (54..=58).map(move |x| Chunk::new(x, y)))
        .filter_map(|c| land(c).map(|t| (c, t)))
        .collect();
    let id = |t: &crate::content::TerrainId| w.content.terrain(*t).id.as_str();
    let mut found = Vec::new();
    for (a, ta) in &squares {
        for (b, tb) in &squares {
            // b east of a (a column line) or south of it (a row line).
            let across = match (b.x - a.x, b.y - a.y) {
                (1, 0) => |i: i32, k: i32| (Pos::new(CHUNK - 1 - k, i), Pos::new(k, i)),
                (0, 1) => |i: i32, k: i32| (Pos::new(i, CHUNK - 1 - k), Pos::new(i, k)),
                _ => continue,
            };
            for i in 0..CHUNK {
                let ((ra, rb), (ia, ib)) = (across(i, 0), across(i, 1));
                if [id(&ta[ra]), id(&tb[rb])] == ["water"; 2]
                    && [id(&ta[ia]), id(&tb[ib])] == ["deep_water"; 2]
                {
                    found.push(format!("{a:?}|{b:?} at {i}"));
                }
            }
        }
    }
    found
}

/// One lake's water across two land squares reads as one body (#3352): no stripe of shallows
/// runs along a chunk line between deep water on both sides, around the pond at (56, 25).
#[test]
fn no_still_strip_runs_along_a_chunk_line_inside_one_lake() {
    let w = world("walk");
    let found = strips(&w);
    assert!(found.is_empty(), "{} cells: {found:?}", found.len());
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

/// The run's fall, what its squares are made with.
fn fall(w: &World) -> &crate::mapgen::Fall {
    w.fall.as_deref().expect("the run's fall")
}
