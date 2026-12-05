// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The special-room probes (`mapgen/special.rs`; #2931 recovered them from core's mapgen test
//! `special_rooms_come_about_three_levels_in_five`, dropped in #2942): how often a generated floor
//! of Dēopgang, a branch on the shared odds (`data/room_effects.toml`: "about three levels in
//! five have one"), has a special room. Its rooms floors (1 to 4) and its caves floors (5 to 11)
//! are each a row; seed N generates one floor of the row, the N-th taken in turn.

use super::{Probe, Unit};
use ascmearc_core::content::Content;
use ascmearc_core::mapgen;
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
    Some(f64::from(u8::from(!level.rooms.is_empty())))
}
