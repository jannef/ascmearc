//! The surface's squares with no local area (docs/design/continuous-world.md §9.2, §10.1, §13
//! O14; [`crate::content::Fill`]), made as a land square is, terrain alone, from the seed and
//! the place:
//!
//! - **the fill**: a lake's or a river's square (`local:x,y`, under the square's own record) is
//!   deep water in every cell, outdoors. The land beside it lays the shore: its band along that
//!   side (`local/water.rs`) covers its rim, so the shore meets the water at the border;
//! - **the rock chunk**: a mountain's or the volcano's square (`rock:x,y,z`, its record `rock`)
//!   is solid rock (`void`) behind a rim of its face (`wall`), so the side the land sees is a
//!   cliff to dig into, with ore veins in the rock (`vein.rs`'s growth) at the danger of its
//!   square, drawn from its own stream (`veins/rock:x,y,z`, never from visit order). Its record
//!   is underground: a dungeon's kind, no sky, the fixed temperature below. The same chunk
//!   fills the depths (U1).
//!
//! Neither has creatures, loot, or a start; neither ever fails.

use super::{GenError, Palette, Terrain};
use crate::chunk::Chunk;
use crate::content::{Content, Fill, LevelKind, LevelTemplate, TerrainId, parse_rock};
use crate::geom::Pos;
use crate::grid::Grid;
use crate::rng::Rng;

/// The terrain of square `id` made `size` cells if it is a fill or a rock chunk (module docs):
/// `None` for a land square, which the local generator makes.
pub(super) fn make(
    content: &Content,
    (campaign, seed): (&str, u64),
    id: &str,
    size: (i32, i32),
) -> Option<Result<Terrain, GenError>> {
    if let Some((c, _)) = parse_rock(id) {
        return Some(rock(content, seed, (id, c), size));
    }
    let pos = crate::content::parse_local_area(id)?;
    let map = content.overworld_of(campaign)?;
    (content.local_area_at(map, pos).is_none() && content.fill_at(map, pos) == Some(Fill::Water))
        .then(|| water(content, (seed, id), size))
}

/// A lake's or a river's square: deep water everywhere, under the open sky.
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
    (w, h): (i32, i32),
) -> Result<Terrain, GenError> {
    let pal = Palette::resolve(content).map_err(GenError::Content)?;
    let rim = |p: Pos| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
    let mut terrain = Grid::new(w, h, pal.void);
    for y in 0..h {
        for x in 0..w {
            let p = Pos::new(x, y);
            if rim(p) {
                terrain.set(p, pal.wall);
            }
        }
    }
    if let Some(rules) = content.mining()
        && let Some(veins) = rules.veins
    {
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
                    .filter_map(|(p, _)| solid(&terrain, p).then_some(p))
                    .collect();
                if !super::vein::grow(&mut terrain, &mut rng, (rules, &table), &starts, &solid) {
                    break;
                }
            }
        }
    }
    let template = plain(content, crate::content::ROCK, LevelKind::Dungeon, terrain);
    Ok(Terrain::local(seed, template, Vec::new()))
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
        exit: None,
        item_level: content.item_level(id),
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
        seals: Default::default(),
        no_teleport: false,
    }
}
