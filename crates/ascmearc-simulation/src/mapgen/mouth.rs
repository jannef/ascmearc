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
    Content, DungeonDef, Fill, Landscape, LevelPlan, LevelTemplate, ShopPlan, StairsLink,
};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::ident::Ident;
use ascmearc_floors::Rect;
use ascmearc_floors::search::flood;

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

/// The way the two cells of the mouth lie beside each other.
fn along(side: Dir) -> Dir {
    match side {
        Dir::N | Dir::S => Dir::E,
        _ => Dir::S,
    }
}

/// Where a mouth is cut: its first cell at the map's edge, and the rock from there straight in to
/// the floor, two cells wide.
pub(super) struct Way {
    at: Pos,
    rock: Vec<Pos>,
}

/// Where the mouth on `side` is cut: as near its stair's own line as leads through plain rock to
/// plain floor, no lock or secret door between it and the stair, and by no floor behind one; not by
/// a vault (`stamped`), a special room, or a shop, nor to a door, nor where what a vault keeps
/// is about ([`watched`]).
pub(super) fn way(
    level: &LevelTemplate,
    content: &Content,
    (side, stamped): (Dir, &Grid<bool>),
) -> Option<Way> {
    let stair = level.player_start?;
    let terrain = &level.terrain;
    let across = |p: Pos, k: i32| {
        let (dx, dy) = along(side).delta();
        Pos::new(p.x + dx * k, p.y + dy * k)
    };
    let mut edge = stair;
    while terrain.in_bounds(edge.step(side)) {
        edge = edge.step(side);
    }
    // The floor walked to from the stair with no key and no search.
    let ways = level.ways(content);
    let known = flood(terrain.width(), terrain.height(), [stair], |p| {
        ways.unlocked(p)
    });
    let shop = |p: Pos| {
        let within =
            |s: &ShopPlan| (s.min.x..=s.max.x).contains(&p.x) && (s.min.y..=s.max.y).contains(&p.y);
        level.shops.iter().any(within)
    };
    let taken = |p: Pos| {
        stamped.get(p) == Some(&true) || shop(p) || level.rooms.iter().any(|r| r.contains(p))
    };
    let def = |p: Pos| content.terrain(terrain[p]);
    let shut = |p: Pos| terrain.in_bounds(p) && def(p).walkable && !known[p];
    let plain = |p: Pos| {
        let bad = |p: Pos| taken(p) || shut(p);
        !bad(p) && !Dir::ALL.iter().any(|d| bad(p.step(*d)))
    };
    let leads = |at: Pos| {
        let mut bay = (-BAY..=BAY + 1).map(|k| across(at, k));
        let behind = |p: Pos| Dir::ALL.iter().any(|d| shut(p.step(*d)));
        if !bay.all(|p| terrain.in_bounds(p) && !behind(p)) || watched(level, content, at) {
            return None;
        }
        let (mut p, mut rock) = (at, Vec::new());
        while terrain.in_bounds(p) {
            let pair = [p, across(p, 1)];
            if !pair.into_iter().all(plain) {
                return None;
            }
            if pair.into_iter().any(|p| def(p).walkable) {
                return Some(Way { at, rock });
            }
            if pair.into_iter().any(|p| def(p).is_closed_door()) {
                return None;
            }
            rock.extend(pair);
            p = p.step(side.opposite());
        }
        None
    };
    let most = terrain.width().max(terrain.height());
    (0..most)
        .flat_map(|k| [k, -k])
        .find_map(|k| leads(across(edge, k)))
}

/// Whether what a vault keeps stands so near the landing `at` that it would refuse the way back to
/// the map (`world/levels/quick_leave.rs`).
fn watched(level: &LevelTemplate, content: &Content, at: Pos) -> bool {
    let pools = level.monsters.iter().flat_map(|m| &m.cells);
    let mut kept = pools.chain(level.creatures.iter().map(|c| &c.pos));
    kept.any(|p| p.chebyshev(at) <= content.tuning().quick_leave.reach)
}

/// Opens the mouth by `way`, in place of the stair the floor was made with, with the end of a road
/// before it, where the player arrives.
pub(super) fn open(
    level: &mut LevelTemplate,
    (content, pal): (&Content, Palette),
    (side, way): (Dir, Way),
) -> Result<(), String> {
    let road = (content.terrain_id("dirt_road")).ok_or("a mouth needs terrain `dirt_road`")?;
    let air = content.air().ok_or("a mouth needs terrain `air`")?;
    let stair = level.player_start.ok_or("a mouth needs a way in")?;
    level.stairs.retain(|s| s.pos != stair);
    level.terrain.set(stair, pal.floor);
    for p in way.rock {
        level.terrain.set(p, pal.floor);
        level.ground.remove(&p);
    }
    // Before it the rock stands back.
    let (dx, dy) = along(side).delta();
    for k in -BAY..=BAY + 1 {
        let t = if (0..=1).contains(&k) { road } else { air };
        level
            .terrain
            .set(Pos::new(way.at.x + dx * k, way.at.y + dy * k), t);
    }
    level.player_start = Some(way.at);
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
