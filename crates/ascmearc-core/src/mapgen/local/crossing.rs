//! A crossing's square on the world: a bridge or a ford (docs/design/continuous-world.md §9.2,
//! the design's O15), made by this generator as a road's square is (the land of most of its
//! neighbours, its roads coming in from the ports both squares of each edge compute alike), with
//! the river running through it as it runs through a river's square: its band along the course
//! (`course.rs`, `water::Bands`, #3433). The road crosses the band laid as the map terrain's
//! `crossing`: a bridge, or a ford's shallows (`road.rs`'s bridge, [`super::Kit::bridge`]), and
//! runs on the dry banks either side.

use crate::content::{Content, Fill, LocalArea, TerrainId};

/// What makes a square a crossing (`Setting::crossing`).
#[derive(Clone, Debug)]
pub(in crate::mapgen) struct Crossing {
    /// What the road is laid as over the water.
    pub surface: TerrainId,
}

/// The crossing `area` is, if its map terrain is one ([`Fill::Crossing`]).
pub(super) fn of(content: &Content, area: &LocalArea<'_>) -> Option<Crossing> {
    match content.fill_at(area.overworld, area.pos) {
        Some(Fill::Crossing(surface)) => Some(Crossing { surface }),
        _ => None,
    }
}
