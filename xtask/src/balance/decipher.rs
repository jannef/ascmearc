// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The scroll-reading probes (making out a scroll, `world/magic/decipher.rs`; #2931 recovered
//! them from core's `decipher_tests`, dropped in #2937): a level-1 human, a warrior or a wizard as
//! rolled, alone in the lit room, reads a scroll of haste (level 11, read on oneself). The sample
//! is whether they made it out (no "The writing swims before your eyes.").

use super::rig::{self, LIT};
use super::{Probe, Unit};
use ascmearc_core::Action;
use ascmearc_core::content::Content;
use std::sync::Arc;

const SCROLL: &str = "scroll_of_haste";

/// A failed read's line, as the run tells it (`assets/lang/en/messages/magic.toml`,
/// `writing_swims`).
const SWIMS: &str = "The writing swims before your eyes.";

pub(super) fn probes() -> Vec<Probe> {
    ["warrior", "wizard"]
        .into_iter()
        .map(|class| Probe {
            id: format!("read_haste_{class}1"),
            unit: Unit::Percent,
            sample: Box::new(move |c, seed| read(c, seed, class)),
        })
        .collect()
}

/// Whether a level-1 human `class` made out the scroll, `None` if the read was refused.
fn read(content: &Arc<Content>, seed: u64, class: &str) -> Option<f64> {
    let mut w = rig::start(content, LIT, seed, &format!("human,male,{class}"));
    rig::act(&mut w, &format!("wish:{SCROLL}"));
    let scroll = content.object_id(SCROLL).expect("the scroll");
    let me = rig::actor(&w, w.player_id())?;
    let item = me.inventory.iter().position(|s| s.object == scroll)?;
    let (before, turn) = (w.messages().len(), w.turn());
    w.apply(&Action::Read { item, target: None });
    if w.turn() == turn {
        return None;
    }
    let failed = w.messages()[before..].iter().any(|m| m.display() == SWIMS);
    Some(f64::from(u8::from(!failed)))
}
