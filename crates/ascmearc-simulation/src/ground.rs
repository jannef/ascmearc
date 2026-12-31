//! The ground under a feature (docs/dev/rendering.md "Features and their ground"): a cell
//! knows the plain ground its feature or door stands on, so the map draws the feature over it.
//!
//! A level keeps it sparsely: a ground terrain by cell where one was named or replaced
//! (`LevelState::ground`, `LevelTemplate::ground`), and its floor, the ground of every other
//! feature on it (`floor`); a feature neither speaks for stands on its terrain's own default
//! (`TerrainDef::ground`). The one rule of every terrain change, in play and in the generators,
//! is [`keep`].

use crate::content::{Content, Form, Leaving, TerrainId};
use crate::geom::Pos;
use crate::world::LevelState;
use std::collections::BTreeMap;

/// Notes the ground at `p` as its terrain changes from `old` to `new`: a feature, a door, or a
/// fire laid on plain ground is on that ground (the level's `floor` needs no entry). Every other
/// change keeps what the cell knew, so a door opened, shut, broken, or burnt, an altar spent,
/// and a wall dug through all leave the ground as it was; an entry is only read under a
/// feature, and a feature laid later on plain ground writes it anew. The floor is looked up only
/// once it is needed: most changes are a plant's through the year.
pub(crate) fn keep(
    content: &Content,
    (ground, floor): (
        &mut BTreeMap<Pos, TerrainId>,
        impl FnOnce() -> Option<TerrainId>,
    ),
    p: Pos,
    (old, new): (TerrainId, TerrainId),
) {
    if !content.terrain(old).is_ground() || !content.terrain(new).on_ground() {
        return;
    }
    if Some(old) == floor() {
        ground.remove(&p);
    } else {
        ground.insert(p, old);
    }
}

/// The ground under the terrain `terrain` of a cell whose level names `named` there and has
/// the floor `floor`: plain ground is its own, a feature or a door stands on the named ground,
/// else the level's floor; `None` where nothing says (a feature then has its own default). Asked
/// of every cell in sight, so each is looked up only once it is needed.
pub(crate) fn under(
    content: &Content,
    terrain: TerrainId,
    named: impl FnOnce() -> Option<TerrainId>,
    floor: impl FnOnce() -> Option<TerrainId>,
) -> Option<TerrainId> {
    if content.terrain(terrain).is_ground() {
        return Some(terrain);
    }
    named().or_else(floor)
}

/// What a cell showing `terrain` over `ground` (its cell's, as [`under`] or the player's memory
/// has it) stands on, for the snow and the look of its ground: a feature's ground, else its
/// default; any other terrain itself.
pub fn over(content: &Content, terrain: TerrainId, ground: Option<TerrainId>) -> TerrainId {
    let own = content.terrain(terrain).ground;
    own.and(ground.or(own)).unwrap_or(terrain)
}

/// The one answer to "under a roof?" for cell `p` of `level` showing `terrain` over `ground`: all
/// but the open air of a storey another stands over (`ChunkRecord::roofed`); all of a cave in the
/// rock of the land (`LevelState::caves`); the terrain's
/// own `roofed`; or, for what is on ground (a feature, a door, or a fire,
/// `TerrainDef::on_ground`), its ground's (else its default's), so a table on a roofed
/// floor is indoors, and a door in a house's wall under its roof, shut as open.
pub(crate) fn roofed(
    content: &Content,
    (level, p): (&LevelState, Pos),
    terrain: TerrainId,
    ground: impl FnOnce() -> Option<TerrainId>,
) -> bool {
    let def = content.terrain(terrain);
    let under = || ground().or(content.default_ground(terrain));
    let storey = || level.storey > 0 && def.form != Form::Air && level.record_at(p).roofed;
    def.roofed
        || storey()
        || level.caves.iter().any(|cave| cave.contains(p))
        || (def.on_ground() && under().is_some_and(|g| content.terrain(g).roofed))
}

/// Bare ground something may be put on (a rigged trap, a web, a statue, a pit's mouth):
/// `terrain`, the cell `p`'s as the asker knows it, is plain ground, neither water nor ice, and
/// the level holds no stairs, statue, or fire there. Each placer asks its own extras.
pub(crate) fn bare(content: &Content, level: &LevelState, terrain: TerrainId, p: Pos) -> bool {
    let def = content.terrain(terrain);
    // Acid's pits are the floor still, only eaten.
    (def.is_ground() || content.leaving_terrain(terrain) == Some(Leaving::AcidPit))
        && !def.swim
        && def.freeze.is_none()
        && def.ice.is_none()
        && level.stairs_at(p).is_none()
        && !level.statues.contains_key(&p)
        && !level.fires.contains_key(&p)
}

/// Names the ground of each feature of a hand-made level or vault whose legend names none: the
/// plain ground beside it in `terrain`, so a standing stone on a town's grass stands on
/// the grass, not on the planks its houses' furniture stands on. What the level (`floor`) or the
/// terrain itself says wins where it lies beside the feature; else the first ground beside it,
/// west, east, north, south, then the corners. With no plain ground beside it (a tree inside a
/// grove) the nearest ring of cells around it that holds plain ground decides, row by
/// row; with none on the level its floor, else its default, stays its ground.
pub(crate) fn beside(
    content: &Content,
    terrain: &crate::grid::Grid<TerrainId>,
    ground: &mut BTreeMap<Pos, TerrainId>,
    floor: Option<TerrainId>,
) {
    const AROUND: [(i32, i32); 8] = [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ];
    for (p, &t) in terrain.iter() {
        let def = content.terrain(t);
        if def.ground.is_none() || ground.contains_key(&p) {
            continue;
        }
        let plain = |q: Pos| (terrain.get(q).copied()).filter(|&g| content.terrain(g).is_ground());
        let mut around: Vec<TerrainId> = (AROUND.iter())
            .filter_map(|&(dx, dy)| plain(Pos::new(p.x + dx, p.y + dy)))
            .collect();
        let far = terrain.width().max(terrain.height());
        for r in 2..=far {
            if !around.is_empty() {
                break;
            }
            around = (-r..=r)
                .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
                .filter(|&(dx, dy)| dx.abs() == r || dy.abs() == r)
                .filter_map(|(dx, dy)| plain(Pos::new(p.x + dx, p.y + dy)))
                .collect();
        }
        // The level's floor, then the terrain's own ground, then the first: an entry only where
        // that is not what the cell would stand on without one.
        let said = (floor.into_iter().chain(def.ground)).find(|g| around.contains(g));
        if let Some(under) = said.or(around.first().copied())
            && Some(under) != floor.or(def.ground)
        {
            ground.insert(p, under);
        }
    }
}

/// Notes the ground under a vault's cell stamped at `p` of a generated level: a feature or a
/// door there stands on the ground the vault names for it (`named`: its legend's, else the
/// vault's own floor), else on the feature's own default, as it would in a hand-made level;
/// the level's `floor` needs no entry.
pub(crate) fn stamp(
    content: &Content,
    (ground, floor): (&mut BTreeMap<Pos, TerrainId>, Option<TerrainId>),
    p: Pos,
    terrain: TerrainId,
    named: Option<TerrainId>,
) {
    let def = content.terrain(terrain);
    match named.or(def.ground).filter(|_| def.stands_on_ground()) {
        Some(under) if Some(under) != floor => {
            ground.insert(p, under);
        }
        _ => {
            ground.remove(&p);
        }
    }
}

/// The wall a feature set in a wall (`Form::InWall`, a wall torch) at `p` is set in, so it is
/// drawn over that wall's background rather than its ground's: `None` for any other terrain, or
/// where `at`, the terrain known at a cell (`None` unknown or off the level), shows no wall
/// (`Form::Wall`, no door) beside it. The wall line through `p` comes first, west and east before
/// north and south; then the first wall of west, east, north, south.
pub fn wall_beside(
    content: &Content,
    terrain: TerrainId,
    p: Pos,
    at: impl Fn(Pos) -> Option<TerrainId>,
) -> Option<TerrainId> {
    if content.terrain(terrain).form != Form::InWall {
        return None;
    }
    let wall = |dx: i32, dy: i32| {
        let t = at(Pos::new(p.x + dx, p.y + dy))?;
        let def = content.terrain(t);
        (def.form == Form::Wall && !def.is_door()).then_some(t)
    };
    match [wall(-1, 0), wall(1, 0), wall(0, -1), wall(0, 1)] {
        [Some(w), Some(_), _, _] => Some(w),
        [_, _, Some(n), Some(_)] => Some(n),
        [w, e, n, s] => w.or(e).or(n).or(s),
    }
}
