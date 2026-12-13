//! A crossing's square on the world: a bridge or a ford (docs/design/continuous-world.md §9.2,
//! the design's O15), made by this generator as a road's square is (the land of most of its
//! neighbours, its roads coming in from the ports both squares of each edge compute alike), with
//! the river running through it.
//!
//! **The river through it** is a world function as the bands are (`water::Bands`): every cell
//! of the square is the river's water but the **banks**, the cells within a band's reach of a
//! land square beside it (a side or a corner that is neither water nor a crossing), the bank
//! wandering as a band's does. A band of a river or a lake beside it covers its bank as it
//! covers the land's. So a rim facing land is what the land's own rim is there (land but where
//! the land's band lays water), a rim facing a river is the fill's deep water, and a rim facing
//! another crossing (a river two squares wide) is the river on both sides. The road crosses the
//! water laid as the map terrain's `crossing`: a bridge, or a ford's shallows (`road.rs`'s
//! bridge, [`super::Kit::bridge`]).

use crate::content::{Content, Fill, LocalArea, TerrainId};
use crate::geom::Dir;

/// What makes a square a crossing (`Setting::crossing`).
#[derive(Clone, Debug)]
pub(in crate::mapgen) struct Crossing {
    /// What the road is laid as over the water.
    pub surface: TerrainId,
    /// The land squares beside it (sides and corners): each lays a bank in it.
    pub banks: Vec<Dir>,
}

/// The crossing `area` is, if its map terrain is one ([`Fill::Crossing`]).
pub(super) fn of(content: &Content, area: &LocalArea<'_>) -> Option<Crossing> {
    let map = area.overworld;
    let Some(Fill::Crossing(surface)) = content.fill_at(map, area.pos) else {
        return None;
    };
    let banks = (Dir::ALL.into_iter())
        .filter(|d| {
            let at = area.pos.step(*d);
            map.terrain.get(at).is_some()
                && !matches!(
                    content.fill_at(map, at),
                    Some(Fill::Water | Fill::Crossing(_))
                )
        })
        .collect();
    Some(Crossing { surface, banks })
}
