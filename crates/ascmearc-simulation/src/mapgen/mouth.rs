//! The entrance of a branch, its level 0 on the land ([`DungeonDef::entrance`]): a floor of its own
//! generator, theme, and folk, walked into by a mouth in the rock where another has its `<`. The
//! mouth is on the side of the map's square away from the mountains, the way out near it
//! (`stairs.rs`), and the land raises the rock on round the floor (`local/placed.rs`), out to a
//! mountain beside the square. `>` on the map comes down in front of it.
//!
//! Or its `map` is a hand-made level ([`drawn`]), laid in its square as any (`local/placed.rs`), and
//! only what a floor draws besides its terrain is drawn: its traps, folk, and loot, on the level's
//! `ground` alone. `>` comes down on its start.

use super::castle::gate::face;
use super::{Palette, Terrain, hide_traps};
use crate::content::{
    Content, DungeonDef, Fill, Landscape, LevelPlan, LevelTemplate, StairsLink, TerrainId,
};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::ident::Ident;
use ascmearc_floors::Rect;

/// How far to each side of the road at the mouth the land comes up to the rock.
pub(super) const BAY: i32 = 2;

/// The side of its square the mouth of `def` opens to: the one with a mountain opposite, else one a
/// road comes by; never one a mountain or water stands on, where there is another.
pub(super) fn side(content: &Content, def: &DungeonDef) -> Dir {
    let campaign = def.campaign.as_deref().unwrap_or_default();
    let first = def.first_id();
    let Some((map, at)) = (content.overworld_of(campaign))
        .and_then(|map| Some((map, content.location_of(map, &first)?)))
    else {
        return Dir::S;
    };
    let worth = |side: &Dir| {
        let (front, back) = (at.step(*side), at.step(side.opposite()));
        let shut = matches!(
            content.fill_at(map, front),
            Some(Fill::Rock | Fill::Water | Fill::River)
        );
        let backed = content.fill_at(map, back) == Some(Fill::Rock);
        let road = (map.terrain.get(front))
            .is_some_and(|t| content.terrain(*t).landscape == Some(Landscape::Road));
        (!shut, backed, road)
    };
    // The last of the best.
    let sides = [Dir::N, Dir::W, Dir::E, Dir::S];
    sides.into_iter().max_by_key(worth).unwrap_or(Dir::S)
}

/// The cells of its square the way out of `def`'s entrance may be cut from: near the middle of the
/// mouth's side, so the cave runs on into the rock.
pub(super) fn way_in(content: &Content, def: &DungeonDef) -> Option<Rect> {
    let Rect { x, y, w, h } = def.plan(0)?.lies();
    let (across, deep) = ((w / 4, h / 4), (w / 5, h / 3));
    Some(match side(content, def) {
        Dir::N => Rect::new(x + across.0, y, w - 2 * across.0, deep.1),
        Dir::S => Rect::new(x + across.0, y + h - deep.1, w - 2 * across.0, deep.1),
        Dir::W => Rect::new(x, y + across.1, deep.0, h - 2 * across.1),
        _ => Rect::new(x + w - deep.0, y + across.1, deep.0, h - 2 * across.1),
    })
}

/// Opens the mouth in place of the stair the floor was made with: straight from its cell to the
/// map's edge on `side`, two cells wide, with the end of a road before it, where the player
/// arrives.
pub(super) fn open(
    level: &mut LevelTemplate,
    (content, pal): (&Content, Palette),
    side: Dir,
) -> Result<(), String> {
    let road = (content.terrain_id("dirt_road")).ok_or("a mouth needs terrain `dirt_road`")?;
    let air = content.air().ok_or("a mouth needs terrain `air`")?;
    let from = level.player_start.ok_or("a mouth needs a way in")?;
    level.stairs.retain(|s| s.pos != from);
    level.terrain.set(from, pal.floor);
    let along = match side {
        Dir::N | Dir::S => Dir::E,
        _ => Dir::S,
    };
    let walkable = |t: TerrainId| content.terrain(t).walkable;
    let mut p = from;
    while level.terrain.in_bounds(p.step(side)) {
        for q in [p, p.step(along)] {
            if !walkable(level.terrain[q]) {
                level.terrain.set(q, pal.floor);
                level.ground.remove(&q);
            }
        }
        p = p.step(side);
    }
    // Before it the rock stands back.
    let (dx, dy) = along.delta();
    for k in -BAY..=BAY + 1 {
        let t = if (0..=1).contains(&k) { road } else { air };
        level.terrain.set(Pos::new(p.x + dx * k, p.y + dy * k), t);
    }
    level.player_start = Some(p);
    face(level, (content, pal));
    Ok(())
}

/// The entrance of `def`, of plan `plan`, that is the hand-made level `map`.
pub(super) fn drawn(
    content: &Content,
    seed: u64,
    (def, plan): (&DungeonDef, &LevelPlan),
    map: &LevelTemplate,
) -> Terrain {
    let id = def.first_id();
    let on = def.down_to(&id, 0);
    let stairs = map.stairs.iter().map(|s| StairsLink {
        to: on.as_deref().map(Ident::new),
        ..s.clone()
    });
    let mut level = LevelTemplate {
        name: def.level_name(0),
        stairs: stairs.collect(),
        id,
        ..map.clone()
    };
    // As a vault, it stays as it was drawn.
    let stamped = Grid::new(plan.width, plan.height, true);
    hide_traps(&mut level, content, seed, plan);
    super::shallows::grade(&mut level.terrain, content);
    Terrain::floor(seed, level, Vec::new(), (stamped, None, false))
}
