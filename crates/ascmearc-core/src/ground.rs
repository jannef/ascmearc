//! The ground under a feature (docs/dev/rendering.md "Features and their ground"): a cell
//! knows the plain ground its feature or door stands on, so the map draws the feature over it.
//!
//! A level keeps it sparsely: a ground terrain by cell where one was named or replaced
//! (`LevelState::ground`, `LevelTemplate::ground`), and its floor, the ground of every other
//! feature on it (`floor`); a feature neither speaks for stands on its terrain's own default
//! (`TerrainDef::ground`). The one rule of every terrain change, in play and in the generators,
//! is [`keep`].

use crate::content::{Content, TerrainId};
use crate::geom::Pos;
use std::collections::BTreeMap;

/// Notes the ground at `p` as its terrain changes from `old` to `new`: a feature or a door laid
/// on plain ground stands on that ground (the level's `floor` needs no entry). Every other
/// change keeps what the cell knew, so a door opened, shut, broken, or burnt, an altar spent,
/// and a wall dug through all leave the ground as it was; an entry is only read under a
/// feature, and a feature laid later on plain ground writes it anew.
pub(crate) fn keep(
    content: &Content,
    (ground, floor): (&mut BTreeMap<Pos, TerrainId>, Option<TerrainId>),
    p: Pos,
    (old, new): (TerrainId, TerrainId),
) {
    if !content.terrain(old).is_ground() || !content.terrain(new).stands_on_ground() {
        return;
    }
    if Some(old) == floor {
        ground.remove(&p);
    } else {
        ground.insert(p, old);
    }
}

/// The ground under the terrain `terrain` of a cell whose level names `named` there and has
/// the floor `floor`: plain ground is its own, a feature or a door stands on the named ground,
/// else the level's floor; `None` where nothing says (a feature then has its own default).
pub(crate) fn under(
    content: &Content,
    terrain: TerrainId,
    named: Option<TerrainId>,
    floor: Option<TerrainId>,
) -> Option<TerrainId> {
    if content.terrain(terrain).is_ground() {
        return Some(terrain);
    }
    named.or(floor)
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
