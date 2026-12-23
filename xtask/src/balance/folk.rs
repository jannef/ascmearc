// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The tower-folk probe (docs/dev/world.md "A tower's household"): Drȳtorr's two trap
//! floors made for a run; the sample is whether every one of the folk made for the tower (the
//! gargoyle, the loam man, the mannikin, the ward stone) is among their creatures, so that the
//! wizard's own creations are met on the way up and not drowned out by the rest of the roster.

use super::{Probe, Unit};
use ascmearc_simulation::content::Content;
use ascmearc_simulation::mapgen::generate;
use std::collections::BTreeSet;
use std::sync::Arc;

const TOWER: &str = "drytorr_tower";
const FOLK: [&str; 4] = ["gargoyle", "loam_man", "mannikin", "ward_stone"];

pub(super) fn probes() -> Vec<Probe> {
    vec![Probe {
        id: "drytorr_folk_all_met".into(),
        unit: Unit::Percent,
        sample: Box::new(|c, seed| all_met(c, seed).map(|m| if m { 1.0 } else { 0.0 })),
    }]
}

/// Whether the trap floors of seed `seed`'s run hold all four of the folk; `None` if a floor
/// does not generate.
fn all_met(content: &Arc<Content>, seed: u64) -> Option<bool> {
    let def = content.dungeon(TOWER)?;
    let mut met = BTreeSet::new();
    for depth in 1..=def.tower.as_ref()?.depth() {
        let level = generate(content, ("ascmearc", seed), &def.level_id(depth), None).ok()?;
        met.extend((level.creatures.iter()).map(|c| content.creature(c.creature).id.as_str()));
    }
    Some(FOLK.iter().all(|id| met.contains(id)))
}
