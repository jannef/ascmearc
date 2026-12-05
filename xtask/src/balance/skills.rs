// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The skill probes (#2931 moved them here from core's `world/skills` tests):
//!
//! - `forage_forest_ranger1`: the Thornwood's ranger (the `forest` scenario) forages once where
//!   they start; the sample is whether it found food (a forage cut short does not count).

use super::{Probe, Unit};
use ascmearc_core::content::Content;
use ascmearc_core::{Action, World};
use std::sync::Arc;

pub(super) fn probes() -> Vec<Probe> {
    vec![Probe {
        id: "forage_forest_ranger1".into(),
        unit: Unit::Percent,
        sample: Box::new(|c, seed| foraged(c, seed).map(|f| if f { 1.0 } else { 0.0 })),
    }]
}

/// How much food the player of `w` carries.
fn food(w: &World) -> u32 {
    let Some(me) = super::rig::actor(w, w.player_id()) else {
        return 0;
    };
    (me.inventory.iter())
        .filter(|s| w.content().object(s.object).food.is_some())
        .map(|s| s.count)
        .sum()
}

/// Whether one forage found food; `None` when it was cut short or refused.
fn foraged(content: &Arc<Content>, seed: u64) -> Option<bool> {
    let seconds = u64::from(content.forage()?.seconds);
    let mut w = World::new(content.clone(), "forest", Some(seed)).ok()?;
    let (before, start) = (food(&w), w.time().seconds());
    w.apply(&Action::Forage);
    (w.time().seconds() == start + seconds).then(|| food(&w) > before)
}
