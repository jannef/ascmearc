// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The woods' probes: the share of the trees a land's squares grow that are conifers
//! (pines and spruces, against the leafy trees), over the first squares of each land of the Ascmearc's
//! overworld in row order, each generated whole on its own (`local::generate_sized`).

use super::{Probe, Unit};
use ascmearc_simulation::content::{Content, Landscape, local_area_id};
use ascmearc_simulation::geom::Pos;
use ascmearc_simulation::mapgen::local::generate_sized;
use std::sync::Arc;

/// The lands whose share is reported.
const LANDS: [Landscape; 6] = [
    Landscape::Plains,
    Landscape::Grassland,
    Landscape::Forest,
    Landscape::DenseForest,
    Landscape::Hills,
    Landscape::Swamp,
];

/// How many squares of each land a seed grows.
const SQUARES: usize = 2;

pub(super) fn probes() -> Vec<Probe> {
    (LANDS.into_iter())
        .map(|land| Probe {
            id: format!("woods_conifer_share_{}", land.id()),
            unit: Unit::Percent,
            sample: Box::new(move |c, seed| share(c, seed, land)),
        })
        .collect()
}

/// The conifers' share of the trees on the first [`SQUARES`] squares of `land` in the run with
/// `seed`, 0 to 1; none where they grow no tree.
fn share(content: &Arc<Content>, seed: u64, land: Landscape) -> Option<f64> {
    let overworld = content.overworld_of("ascmearc")?;
    let tree = content.terrain_id("tree")?;
    let conifers = [content.terrain_id("pine")?, content.terrain_id("spruce")?];
    let squares = (overworld.terrain.iter())
        .filter(|(_, t)| content.terrain(**t).landscape == Some(land))
        .take(SQUARES)
        .map(|(p, _)| local_area_id(Pos::new(p.x, p.y)))
        .collect::<Vec<_>>();
    let (mut pines, mut all) = (0usize, 0usize);
    for id in squares {
        let size = (120, 120);
        let made = generate_sized(content, ("ascmearc", seed), &id, size, Default::default());
        let Ok(made) = made.0 else { continue };
        for (_, t) in made.terrain.iter() {
            pines += usize::from(conifers.contains(t));
            all += usize::from(conifers.contains(t) || *t == tree);
        }
    }
    (all > 0).then(|| pines as f64 / all as f64)
}
