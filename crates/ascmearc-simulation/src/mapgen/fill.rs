//! The surface's squares with no land of their own (docs/design/continuous-world.md §9.2,
//! §10.1, §13 O14, O15; [`crate::content::Fill`]), made as a land square is, terrain alone, from the seed and
//! the place:
//!
//! - **the fill**: a lake's square (`local:x,y`, under the square's own record) is deep water in
//!   every cell, outdoors. The land beside it lays the shore: its band along that side
//!   (`local/water.rs`) covers its rim, so the shore meets the water at the border;
//! - **the rock chunk**: a mountain's or the volcano's square (`rock:x,y,z`, its record `rock`)
//!   is solid rock (`void`) behind a rim of its face (`wall`), so the side the land sees is a
//!   cliff to dig into, with ore veins in the rock (`vein.rs`'s growth) at the danger of its
//!   square, drawn from its own stream (`veins/rock:x,y,z`, never from visit order). Its record
//!   is underground: a dungeon's kind, no sky, the fixed temperature below;
//! - **the rock of the depths** (`rock:x,y,z`, z from 2; [`deep_rock`]): the same, but with no rim,
//!   as only more rock or a floor lies beside it. A long stair passes it in a shaft nothing breaks,
//!   and nothing breaks a closed column's rock at all;
//! - **the open air** above the map (`air`; [`open_air`]): `air` in every cell, under the sky;
//! - **the pass** (`local:x,y`, O15): the rock chunk's rock with a way cut through it ([`pass`]),
//!   under the open sky; the map's named place on its square (Beorggeat) lies on the cells of
//!   its mouth (O17b, §9.6).
//!
//! None has creatures, loot, or a start; none ever fails. A river's square and a crossing (a
//! bridge, a ford) are made by the local generator, as land with the river through it
//! (`local/course.rs`, `local/crossing.rs`).

use super::local::Fall;
use super::plan::Plan;
use super::{GenError, Palette, Terrain};
use crate::chunk::{CHUNK, Chunk, chunks_of};
use crate::content::{
    AIR, Content, Fill, LevelKind, LevelTemplate, Placement, TerrainId, parse_rock, rock_id,
};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::Rng;
use std::collections::BTreeMap;

/// The rock of a closed column.
const CLOSED: &str = "adamant";

/// The masonry a stair passes a depth in.
const SHAFT: &str = "stairwell";

/// The terrain of the pass's way out at its mouth ([`pass`]).
const WAY_OUT: &str = "way_out";

/// The terrain of square `id` made `size` cells if it is a fill, a rock chunk, or the pass
/// (module docs; the run's `fall` gives the pass the land's streams beside it): `None` for a
/// land square, a river's, or a crossing, which the local generator makes.
pub(super) fn make(
    content: &Content,
    (campaign, seed): (&str, u64),
    id: &str,
    (size, fall): ((i32, i32), &Fall),
) -> Option<Result<Terrain, GenError>> {
    if let Some((c, 0)) = parse_rock(id) {
        return Some(rock(content, seed, (id, c), size));
    }
    let pos = crate::content::parse_local_area(id)?;
    let map = content.overworld_of(campaign)?;
    if content.local_area_at(map, pos).is_some() {
        return None;
    }
    match content.fill_at(map, pos)? {
        Fill::Water => Some(water(content, (seed, id), size)),
        Fill::Pass(ground) => Some(pass(
            content,
            (campaign, seed),
            (id, pos),
            ground,
            (size, fall),
        )),
        Fill::Rock | Fill::River | Fill::Crossing(_) => None,
    }
}

/// A lake's square: deep water everywhere, under the open sky.
fn water(
    content: &Content,
    (seed, id): (u64, &str),
    size: (i32, i32),
) -> Result<Terrain, GenError> {
    let pal = Palette::resolve(content)?;
    let terrain = Grid::new(size.0, size.1, pal.deep_water);
    Ok(Terrain::local(
        seed,
        LevelTemplate::bare(content, id, LevelKind::Outdoor, terrain),
        Vec::new(),
    ))
}

/// The rock chunk at square `c` (its key `id`): solid rock behind a rim of its face,
/// with veins in it (module docs).
fn rock(
    content: &Content,
    seed: u64,
    (id, c): (&str, Chunk),
    size: (i32, i32),
) -> Result<Terrain, GenError> {
    let pal = Palette::resolve(content)?;
    let mut terrain = faced(&pal, size, |_| false);
    veins(content, seed, (id, c), &pal, &mut terrain);
    let template = LevelTemplate::bare(content, crate::content::ROCK, LevelKind::Dungeon, terrain);
    Ok(Terrain::local(seed, template, Vec::new()))
}

/// The rock of chunk `c` at depth `z` (its key `id`), with the shafts of the run's `plan` in it
/// (module docs).
pub(super) fn deep_rock(
    content: &Content,
    (campaign, seed): (&str, u64),
    (id, c, z): (&str, Chunk, i32),
    plan: &Plan,
) -> Result<Terrain, GenError> {
    let pal = Palette::resolve(content)?;
    let named = |t: &str| {
        (content.terrain_id(t))
            .ok_or_else(|| GenError::Content(format!("the rock needs terrain `{t}`")))
    };
    let closed = (content.world_of(campaign)).is_some_and(|w| w.places().closed.contains(&c));
    let mut terrain = Grid::new(CHUNK, CHUNK, if closed { named(CLOSED)? } else { pal.void });
    if !closed {
        veins(content, seed, (id, c), &pal, &mut terrain);
    }
    let (o, shaft) = (c.origin(), named(SHAFT)?);
    for stair in plan.stairs_at(c, z) {
        terrain.set(Pos::new(stair.cell.x - o.x, stair.cell.y - o.y), shaft);
    }
    let template = LevelTemplate::bare(content, crate::content::ROCK, LevelKind::Dungeon, terrain);
    Ok(Terrain::local(seed, template, Vec::new()))
}

/// A chunk of the open air (module docs).
pub(super) fn open_air(content: &Content, seed: u64) -> Result<Terrain, GenError> {
    let air = (content.air())
        .ok_or_else(|| GenError::Content(format!("the open air needs terrain `{AIR}`")))?;
    let terrain = Grid::new(CHUNK, CHUNK, air);
    let template = LevelTemplate::bare(content, AIR, LevelKind::Outdoor, terrain);
    Ok(Terrain::local(seed, template, Vec::new()))
}

/// The rock, or above the map the air, of every chunk `place` covers, in one piece, each chunk's
/// as it is alone ([`deep_rock`], [`open_air`]).
pub(super) fn round(
    content: &Content,
    at: (&str, u64),
    place: &Placement,
    plan: &Plan,
) -> Result<Terrain, GenError> {
    let (o, z) = (place.chunk().origin(), place.z);
    let last = Chunk::of(Pos::new(
        place.cells.x + place.cells.w - 1,
        place.cells.y + place.cells.h - 1,
    ))
    .origin();
    let (w, h) = (last.x + CHUNK - o.x, last.y + CHUNK - o.y);
    let mut terrain = Grid::new(w, h, Palette::resolve(content)?.void);
    for c in chunks_of(place.cells) {
        let alone = match z < 0 {
            true => open_air(content, at.1)?,
            false => deep_rock(content, at, (&rock_id(c, z), c, z), plan)?,
        };
        let by = c.origin();
        for (p, t) in alone.template().terrain.iter() {
            terrain.set(Pos::new(by.x - o.x + p.x, by.y - o.y + p.y), *t);
        }
    }
    let template = LevelTemplate::bare(content, crate::content::ROCK, LevelKind::Dungeon, terrain);
    Ok(Terrain::local(at.1, template, Vec::new()))
}

/// Cuts a place's tunnels, `cells` of the world's grid, through the `rock` of its chunks, the
/// top-left one `c`, before its map is laid there; the rock they bare is its face.
pub(super) fn cut(
    content: &Content,
    rock: &mut Terrain,
    (c, cells): (Chunk, &[Pos]),
) -> Result<(), GenError> {
    let pal = Palette::resolve(content)?;
    let (o, terrain) = (c.origin(), &mut rock.parts().0.terrain);
    for cell in cells {
        let p = Pos::new(cell.x - o.x, cell.y - o.y);
        terrain.set(p, pal.floor);
        for q in Dir::ALL.map(|d| p.step(d)) {
            if terrain.get(q) == Some(&pal.void) {
                terrain.set(q, pal.wall);
            }
        }
    }
    Ok(())
}

/// **The pass** (§9.2, the design's O15), square `id` at `pos`: the rock chunk's rock with a
/// way of `ground` cut through it (`local/pass.rs`: from the land's ports beside it to the rim
/// the pass leads on through), the rock the cut bares its face; under the open sky, as the
/// surface is, with veins in its rock from its own stream (`veins/<id>`).
fn pass(
    content: &Content,
    (campaign, seed): (&str, u64),
    (id, pos): (&str, Pos),
    ground: TerrainId,
    (size, fall): ((i32, i32), &Fall),
) -> Result<Terrain, GenError> {
    let pal = Palette::resolve(content)?;
    let (cut, mouth) = super::local::pass_way(content, (campaign, seed), (id, pos), size, fall);
    let mut terrain = faced(&pal, size, |p| cut[p]);
    for (p, open) in cut.iter() {
        if *open {
            terrain.set(p, ground);
        }
    }
    veins(
        content,
        seed,
        (id, Chunk::new(pos.x, pos.y)),
        &pal,
        &mut terrain,
    );
    // The map's place on its square (Beorggeat) lies just inside the mouth, where the pass leads
    // on (§9.6): its endings are met there, and a scenario may start there. The mouth's own cells
    // on the rim are the way out, the pass going on out of sight, which a step onto asks to leave.
    let place = content
        .overworld_of(campaign)
        .and_then(|m| m.places.get(&pos));
    let mut places = BTreeMap::new();
    if let Some(place) = place {
        let out = (content.terrain_id(WAY_OUT))
            .ok_or_else(|| GenError::Content(format!("the pass needs terrain `{WAY_OUT}`")))?;
        let (w, h) = size;
        for p in mouth {
            terrain.set(p, out);
            let inside = Pos::new(p.x.clamp(1, w - 2), p.y.clamp(1, h - 2));
            places.insert(inside, place.clone());
        }
    }
    let mut template = LevelTemplate::bare(content, id, LevelKind::Outdoor, terrain);
    template.places = places;
    Ok(Terrain::local(seed, template, Vec::new()))
}

/// A `size` square of rock (`void`) behind a rim of its face (`wall`), the face also where the
/// rock touches a cell `open` says is open (eight ways), which itself is left as rock.
fn faced(pal: &Palette, (w, h): (i32, i32), open: impl Fn(Pos) -> bool) -> Grid<TerrainId> {
    let mut terrain = Grid::new(w, h, pal.void);
    for y in 0..h {
        for x in 0..w {
            let p = Pos::new(x, y);
            let rim = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            let bared = || {
                crate::geom::Dir::ALL.iter().any(|d| {
                    let q = p.step(*d);
                    (0..w).contains(&q.x) && (0..h).contains(&q.y) && open(q)
                })
            };
            if rim || (!open(p) && bared()) {
                terrain.set(p, pal.wall);
            }
        }
    }
    terrain
}

/// Ore veins grown in the unbared rock (`void` off the rim) of `terrain`, the chunk keyed `id`
/// at square `c`, at its square's danger, from the stream `veins/<id>` (module docs).
fn veins(
    content: &Content,
    seed: u64,
    (id, c): (&str, Chunk),
    pal: &Palette,
    terrain: &mut Grid<TerrainId>,
) {
    let (w, h) = (terrain.width(), terrain.height());
    let rim = |p: Pos| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
    let rules = content.mining();
    if let Some(veins) = rules.veins {
        // The danger of its square (§10.1: at depth, of the square above).
        let square = crate::content::local_area_id(Pos::new(c.x, c.y));
        let danger = content.floor_danger(&square, 0);
        let table = rules.vein_table(danger, None);
        let mut rng = Rng::veins(seed, id);
        let solid = |t: &Grid<TerrainId>, p: Pos| !rim(p) && t.get(p) == Some(&pal.void);
        if !table.is_empty() && rng.chance(u32::from(veins.chance)) {
            let count = rng.range(i32::from(veins.count[0]), i32::from(veins.count[1]));
            for _ in 0..count {
                let starts: Vec<Pos> = (terrain.iter())
                    .filter_map(|(p, _)| solid(terrain, p).then_some(p))
                    .collect();
                if !super::vein::grow(terrain, &mut rng, (rules, &table), &starts, &solid) {
                    break;
                }
            }
        }
    }
}
