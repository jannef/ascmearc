//! The half of a passage a place carves (`docs/design/continuous-world.md` §10.4): a tunnel
//! through the rock from the cell where the plan has it cross the line between two chunks to the
//! place's own map. It is dug once the map is made, from the plan and that map alone, so neither
//! half needs the other and no attempt at a floor fails for it.
//!
//! The staircase the map has to the other place is gone, as the tunnel is the way there. The tunnel
//! comes out in the nearest of the ways walked to from the arrival without a key or a search; on a
//! floor that is `one_way`, no nearer the arrival than that staircase stood, so it is no short cut;
//! and where the map hides its way to the other place (Gimmwīc's slab), behind that cell, which
//! stays shut. It goes the cheapest way, and breaks into what it passes, or a vault, only where there
//! is no way round: as the staircase was walked to, there is always a way.

use super::plan::Plan;
use super::{GenError, Palette, Terrain};
use crate::chunk::{CHUNK, chunks_of};
use crate::content::{Content, Placement};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use ascmearc_floors::search::{cheapest_path, distances, flood};

/// What a cell costs the tunnel over plain rock's 1: a bend, lava or water, and a cell beside a way
/// or in the line between the chunks. And what it cuts through last of all: a way it does not join, a
/// vault, a light, a feature.
const BEND: u32 = 4;
const WET: u32 = 12;
const BESIDE: u32 = 100;
const THROUGH: u32 = 1_000_000;

/// Opens the half of each of `plan`'s passages that the place `terrain` is, lying at `place`,
/// carves. Returns the tunnels' cells outside its map, on the world's grid, for the rock round it.
pub fn open(
    content: &Content,
    terrain: &mut Terrain,
    (plan, place): (&Plan, &Placement),
) -> Result<Vec<Pos>, GenError> {
    let pal = Palette::resolve(content)?;
    let id = terrain.id().to_owned();
    let mut outside = Vec::new();
    for passage in &plan.passages {
        let ends = [&passage.places.0, &passage.places.1];
        let (line, to) = match ends.map(|end| *end == id) {
            [true, _] => (passage.cells.0, ends[1]),
            [_, true] => (passage.cells.1, ends[0]),
            _ => continue,
        };
        let cells = tunnel((content, &pal), terrain, place, (line, to));
        let none = || GenError::Content(format!("`{id}` keeps no way to `{to}` for its tunnel"));
        outside.extend(cells.ok_or_else(none)?);
    }
    Ok(outside)
}

/// [`open`] for the passage to place `to` that crosses at `line`; `None` if the map has neither a
/// staircase nor a hidden way there.
fn tunnel(
    (content, pal): (&Content, &Palette),
    terrain: &mut Terrain,
    place: &Placement,
    (line, to): (Pos, &str),
) -> Option<Vec<Pos>> {
    let one_way = (content.branch_level(terrain.id()))
        .and_then(|(def, depth)| def.plan(depth))
        .is_some_and(|plan| plan.generator.is_one_way());
    let (level, stamped) = terrain.parts();
    // The chunks the place covers, and where its map lies in them.
    let corner = place.chunk().origin();
    let last = chunks_of(place.cells).last()?.origin();
    let (w, h) = (last.x + CHUNK - corner.x, last.y + CHUNK - corner.y);
    let (left, top) = (place.cells.x - corner.x, place.cells.y - corner.y);
    let on_map = |p: Pos| Pos::new(p.x - left, p.y - top);

    let stair = (level.stairs.iter()).position(|s| s.to.as_deref() == Some(to));
    let stair = stair.map(|i| level.stairs.remove(i).pos);
    if let Some(at) = stair {
        let ground = level.ground.remove(&at).or(level.floor);
        level.terrain.set(at, ground.unwrap_or(pal.floor));
    }
    let (mw, mh) = (level.terrain.width(), level.terrain.height());
    let map = &level.terrain;
    let plain = |p: Pos| (map.get(p)).is_some_and(|t| content.terrain(*t).is_plain_ground());
    let ways = level.ways(content);
    let joins: Grid<bool> = match stair {
        Some(at) => {
            let start = level.player_start.unwrap_or(at);
            let walk = distances(mw, mh, [start], |p| ways.unlocked(p));
            let least = if one_way { walk[at] } else { 0 };
            let joins = |(p, d): (Pos, &u32)| {
                (least..u32::MAX).contains(d) && plain(p) && !is_in(stamped, p)
            };
            Grid::from_vec(mw, mh, walk.iter().map(joins).collect())
        }
        None => {
            let mut hidden = level.hidden.iter();
            let slab = hidden.find_map(|(p, h)| (h.to.as_deref() == Some(to)).then_some(*p))?;
            flood(mw, mh, [slab], |p| p == slab)
        }
    };
    let joined = |p: Pos| is_in(Some(&joins), p);
    let cost = |at: Pos| {
        let p = on_map(at);
        let inside = map.get(p).map(|t| content.terrain(*t));
        if joined(p) {
            return Some(1);
        }
        let feature = inside.is_some_and(|t| t.stands_on_ground());
        if ways.passable(p) || is_in(stamped, p) || level.lights.contains_key(&p) || feature {
            return Some(THROUGH);
        }
        let wet = inside.is_some_and(|t| t.transparent);
        let on_line = at.x == 0 || at.y == 0 || at.x == w - 1 || at.y == h - 1;
        let beside = (Dir::ALL.iter().map(|d| p.step(*d))).any(|q| ways.passable(q));
        Some(1 + u32::from(wet) * WET + u32::from(on_line || beside) * BESIDE)
    };
    let start = Pos::new(line.x - corner.x, line.y - corner.y);
    let mut path = cheapest_path(w, h, &[(start, 0)], cost, |p| joined(on_map(p)), BEND)?;
    path.pop();
    path.retain(|at| !ways.passable(on_map(*at)));
    let mut outside = Vec::new();
    for at in path {
        let p = on_map(at);
        level.lights.remove(&p);
        if !level.terrain.set(p, pal.floor) {
            outside.push(Pos::new(corner.x + at.x, corner.y + at.y));
        }
        for q in Dir::ALL.map(|d| p.step(d)) {
            if level.terrain.get(q) == Some(&pal.void) {
                level.terrain.set(q, pal.wall);
            }
        }
    }
    Some(outside)
}

fn is_in(cells: Option<&Grid<bool>>, p: Pos) -> bool {
    cells.and_then(|c| c.get(p)).copied().unwrap_or(false)
}

#[cfg(test)]
#[path = "passage_tests.rs"]
mod tests;
