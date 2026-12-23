// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The special-room probes (`mapgen/special.rs`): how often a generated floor of Dēopgang, a
//! branch on the shared odds (`data/room_effects.toml`: "about one floor in three has one"),
//! has a special room drawn for it (a hidden cave is its own step's, not counted). Its rooms
//! floors (1 to 4) and its caves floors (5 to 11) are each a row; seed N generates one floor of
//! the row, the N-th taken in turn. Core tests the count by construction (at most `per_level`,
//! exactly that at a sure chance: `mapgen/special_tests.rs`); the share is this probe's.

use super::{Probe, Unit};
use ascmearc_simulation::content::Content;
use ascmearc_simulation::mapgen;
use std::ops::RangeInclusive;
use std::sync::Arc;

const BRANCH: &str = "deopgang";

pub(super) fn probes() -> Vec<Probe> {
    [("rooms", 1..=4), ("caves", 5..=11)]
        .into_iter()
        .map(|(kind, floors)| Probe {
            id: format!("special_room_{BRANCH}_{kind}"),
            unit: Unit::Percent,
            sample: Box::new(move |c, seed| special(c, seed, floors.clone())),
        })
        .collect()
}

/// Whether the floor of `floors` that `seed` takes has a special room; `None` if it could not
/// be generated.
fn special(content: &Arc<Content>, seed: u64, floors: RangeInclusive<u64>) -> Option<f64> {
    let count = floors.end() - floors.start() + 1;
    let floor = floors.start() + seed % count;
    let id = format!("{BRANCH}:{floor}");
    let level = mapgen::generate(content, ("ascmearc", seed), &id, None).ok()?;
    let effects = content.room_effects();
    let drawn = (level.rooms.iter()).any(|r| effects.get(r.effect).cave.is_none());
    Some(f64::from(u8::from(drawn)))
}
