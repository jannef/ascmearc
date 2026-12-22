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
//!   is underground: a dungeon's kind, no sky, the fixed temperature below. The same chunk
//!   fills the depths (U1);
//! - **the pass** (`local:x,y`, O15): the rock chunk's rock with a way cut through it ([`pass`]),
//!   under the open sky; the map's named place on its square (Beorggeat) lies on the cells of
//!   its mouth (O17b, §9.6).
//!
//! None has creatures, loot, or a start; none ever fails. A river's square and a crossing (a
//! bridge, a ford) are made by the local generator, as land with the river through it
//! (`local/course.rs`, `local/crossing.rs`).

use super::local::Fall;
use super::{GenError, Palette, Terrain};
use crate::chunk::Chunk;
use crate::content::{Content, Fill, LevelKind, LevelTemplate, TerrainId, parse_rock};
use crate::geom::Pos;
use crate::grid::Grid;
use crate::rng::Rng;
use std::collections::BTreeMap;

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
    if let Some((c, _)) = parse_rock(id) {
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
    let pal = Palette::resolve(content).map_err(GenError::Content)?;
    let terrain = Grid::new(size.0, size.1, pal.deep_water);
    Ok(Terrain::local(
        seed,
        plain(content, id, LevelKind::Outdoor, terrain),
        Vec::new(),
    ))
}

/// The rock chunk under or at square `c` (its key `id`): solid rock behind a rim of its face,
/// with veins in it (module docs).
fn rock(
    content: &Content,
    seed: u64,
    (id, c): (&str, Chunk),
    size: (i32, i32),
) -> Result<Terrain, GenError> {
    let pal = Palette::resolve(content).map_err(GenError::Content)?;
    let mut terrain = faced(&pal, size, |_| false);
    veins(content, seed, (id, c), &pal, &mut terrain);
    let template = plain(content, crate::content::ROCK, LevelKind::Dungeon, terrain);
    Ok(Terrain::local(seed, template, Vec::new()))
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
    let pal = Palette::resolve(content).map_err(GenError::Content)?;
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
    let mut template = plain(content, id, LevelKind::Outdoor, terrain);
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

/// A level `id` of `kind` that is `terrain` and nothing else: no creatures, things, or start.
fn plain(content: &Content, id: &str, kind: LevelKind, terrain: Grid<TerrainId>) -> LevelTemplate {
    LevelTemplate {
        id: id.to_string(),
        name: String::new(),
        arrival: None,
        ambient: crate::light::Light::DARK,
        kind,
        terrain,
        ground: Default::default(),
        floor: None,
        player_start: None,
        creatures: Vec::new(),
        stairs: Vec::new(),
        lights: Default::default(),
        altars: Default::default(),
        flow: Default::default(),
        objects: Default::default(),
        traps: Default::default(),
        locks: Default::default(),
        chests: Default::default(),
        statues: Default::default(),
        secrets: Default::default(),
        hidden: Default::default(),
        places: Default::default(),
        regions: Vec::new(),
        rooms: Vec::new(),
        folk: Default::default(),
        pervading: None,
        shops: Vec::new(),
        item_level: content.item_level(id, 0),
        loot: Vec::new(),
        monsters: Vec::new(),
        outside_cap: Default::default(),
        // Under the open sky the weather's; underground the fixed default.
        temperature: None,
        ice: Default::default(),
        spawning: None,
        burial: None,
        below: None,
        storey: 0,
        ground_noise_pct: 100,
        seals: Default::default(),
        no_teleport: false,
    }
}
