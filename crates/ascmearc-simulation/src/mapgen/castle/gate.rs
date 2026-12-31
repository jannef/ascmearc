//! A castle that climbs in the open: no rock round the walls of any floor. Its first stands on the
//! land (`mapgen/local/placed.rs`) and has for the stair out a gate in them, with the end of a road
//! outside it. The same for the last attempt's open hall, whose gate is cut through the rock to the
//! map's edge.

use super::site::CastleSite;
use crate::content::{Content, LevelTemplate, TerrainId};
use crate::geom::{Dir, Pos};
use crate::mapgen::Palette;

/// The palette of a floor that is not the roof: its own floor lies under one.
pub(in crate::mapgen) fn palette(content: &Content, pal: Palette) -> Result<Palette, String> {
    let floor = (content.terrain_id("flagged_floor"))
        .ok_or("a castle on the land needs terrain `flagged_floor`")?;
    Ok(Palette { floor, ..pal })
}

/// Clears what lies outside the walls of `site`: open air, where the land goes round the gate's
/// floor (`placed.rs`).
pub(in crate::mapgen) fn clear_outside(
    level: &mut LevelTemplate,
    (content, pal): (&Content, Palette),
    site: &CastleSite,
) {
    let Some(air) = content.air() else {
        return;
    };
    let cells: Vec<Pos> = level.terrain.iter().map(|(p, _)| p).collect();
    for p in cells.into_iter().filter(|p| site.is_outside(*p)) {
        level.terrain.set(p, air);
    }
    face(level, (content, pal));
}

/// The rock beside a way or the open air shows its face.
pub(in crate::mapgen) fn face(level: &mut LevelTemplate, (content, pal): (&Content, Palette)) {
    let open = |t: Option<&TerrainId>| {
        t.is_none_or(|t| Some(*t) == content.air() || content.terrain(*t).is_way())
    };
    let faces: Vec<Pos> = (level.terrain.iter())
        .filter(|(p, t)| {
            **t == pal.void && Dir::ALL.iter().any(|d| open(level.terrain.get(p.step(*d))))
        })
        .map(|(p, _)| p)
        .collect();
    for p in faces {
        level.terrain.set(p, pal.wall);
    }
}

/// Opens the gate in place of the stair the floor was made with: straight from its cell to the
/// map's edge on `side` (else the nearer), the gate a cell inside the edge, on which a road ends
/// two cells wide. No fallen stone lies open to the sky: the storeys above still stand.
pub(in crate::mapgen) fn open(
    level: &mut LevelTemplate,
    (content, pal): (&Content, Palette),
    side: Option<Dir>,
) -> Result<(), String> {
    let road =
        (content.terrain_id("dirt_road")).ok_or("a castle's gate needs terrain `dirt_road`")?;
    let from = level.player_start.ok_or("a castle's gate needs a way in")?;
    level.stairs.retain(|s| s.pos != from);
    level.terrain.set(from, pal.floor);
    let last = level.terrain.width() - 1;
    let west = side.map_or(from.x * 2 < last, |side| side == Dir::W);
    let (edge, step) = if west { (0, Dir::W) } else { (last, Dir::E) };
    let mut p = from.step(step);
    while p.x != edge {
        if p.step(step).x == edge {
            level.terrain.set(p, pal.door_closed);
        } else if !content.terrain(level.terrain[p]).walkable {
            level.terrain.set(p, pal.floor);
        }
        level.ground.remove(&p);
        p = p.step(step);
    }
    let bare = |(_, t): &(Pos, &TerrainId)| {
        let def = content.terrain(**t);
        def.walkable && def.is_ground() && !def.roofed
    };
    let bare: Vec<Pos> = level.terrain.iter().filter(bare).map(|(p, _)| p).collect();
    for p in bare {
        level.terrain.set(p, pal.floor);
    }
    for p in [p, p.step(Dir::S)] {
        level.terrain.set(p, road);
    }
    face(level, (content, pal));
    Ok(())
}
