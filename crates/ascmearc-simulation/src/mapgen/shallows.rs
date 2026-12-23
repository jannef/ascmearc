//! Shallow water in three depths. The generators lay `shallow_water`; last, [`grade`]
//! makes each cell of it as deep as what lies around it says: beside deep water the deepest
//! shallows (`thigh_deep_water`), else beside anything but water the lightest (`shallow_water`),
//! and between the two `knee_deep_water`. The three differ only in colour and name: every rule
//! treats them alike (the same move cost, noise, freezing, and talents' `terrain_as` lists).
//!
//! It reads only the level's own terrain, so it is a pure function of the level. The rim (the
//! outermost row and column) is never graded: a square's rim is made by the world fields alone
//! (`local/land.rs`, the rim rule), and its neighbour across the edge is out of sight, so a rim
//! cell stays as it was laid, the same whatever the square holds inside.

use crate::content::{Content, TerrainId};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
#[cfg(test)]
use std::sync::LazyLock;

/// The shallows from the shore out: the terrain the generators lay first.
pub(crate) const DEPTHS: [&str; 3] = ["shallow_water", "knee_deep_water", "thigh_deep_water"];

/// Grades every cell of `shallow_water` off the rim of `terrain` by its eight neighbours (above). Content
/// without all three depths is left as it is.
pub(crate) fn grade(terrain: &mut Grid<TerrainId>, content: &Content) {
    let Some([light, mid, dark]) = depths(content) else {
        return;
    };
    let deep = |t: TerrainId| content.terrain(t).swim;
    let wet = |t: TerrainId| deep(t) || content.terrain(t).freeze.is_some();
    let (w, h) = (terrain.width(), terrain.height());
    let inside = |p: Pos| p.x > 0 && p.y > 0 && p.x < w - 1 && p.y < h - 1;
    let shallows: Vec<_> = (terrain.iter())
        .filter(|(p, t)| **t == light && inside(*p))
        .map(|(p, _)| p)
        .collect();
    for p in shallows {
        // Only shallow cells change, and every depth stays wet and shallow, so the order of the
        // cells never matters.
        let around: Vec<TerrainId> = (Dir::ALL.iter())
            .filter_map(|d| terrain.get(p.step(*d)).copied())
            .collect();
        let depth = if around.iter().any(|t| deep(*t)) {
            dark
        } else if around.iter().any(|t| !wet(*t)) {
            light
        } else {
            mid
        };
        terrain.set(p, depth);
    }
}

/// For tests written against what the generators lay: `t`, any depth of shallows read as
/// `shallow_water`.
#[cfg(test)]
pub(crate) fn laid(t: TerrainId) -> TerrainId {
    static DEPTHS: LazyLock<Option<[TerrainId; 3]>> =
        LazyLock::new(|| depths(&crate::test_support::CONTENT));
    match *DEPTHS {
        Some([light, mid, dark]) if t == mid || t == dark => light,
        _ => t,
    }
}

fn depths(content: &Content) -> Option<[TerrainId; 3]> {
    let [a, b, c] = DEPTHS.map(|id| content.terrain_id(id));
    Some([a?, b?, c?])
}

#[cfg(test)]
#[path = "shallows_tests.rs"]
mod tests;
