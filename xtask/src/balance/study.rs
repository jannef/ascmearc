// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The learning probe: a level-1 wizard, alone in the lit room, studies the grimoire of Sleep (a
//! level-6 spell, beyond what a new wizard learns for certain); the sample is whether they know
//! the spell once the study is over (a mishap's "learned anyway" counts).

use super::rig::{self, LIT};
use super::{Probe, Unit};
use ascmearc_simulation::content::Content;
use ascmearc_simulation::{Action, World};
use std::sync::Arc;

const SPELL: &str = "sleep";

pub(super) fn probes() -> Vec<Probe> {
    vec![Probe {
        id: format!("study_{SPELL}_wizard1"),
        unit: Unit::Percent,
        sample: Box::new(|c, seed| learned(c, seed).map(|l| if l { 1.0 } else { 0.0 })),
    }]
}

/// Whether the wizard learned the spell, `None` if they knew it already or the study never
/// began.
fn learned(content: &Arc<Content>, seed: u64) -> Option<bool> {
    read_grimoire(
        content,
        rig::start(content, LIT, seed, "human,wizard"),
        SPELL,
    )
}

/// Whether the player of `w` learned `spell` from its grimoire, wished for and read, `None` if
/// they knew it already or the study never began.
pub(super) fn read_grimoire(content: &Arc<Content>, mut w: World, spell: &str) -> Option<bool> {
    let id = content.spell_id(spell).expect("the spell");
    if knows(&w, id) {
        return None;
    }
    rig::act(&mut w, &format!("wish:grimoire_of_{spell}"));
    let book = content
        .object_id(&format!("grimoire_of_{spell}"))
        .expect("the grimoire");
    let me = rig::actor(&w, w.player_id())?;
    let item = me.inventory.iter().position(|s| s.object == book)?;
    let turn = w.turn();
    w.apply(&Action::Read { item, target: None });
    (w.turn() > turn).then(|| knows(&w, id))
}

fn knows(w: &World, spell: ascmearc_simulation::content::SpellId) -> bool {
    rig::actor(w, w.player_id()).is_some_and(|me| me.knows_spell(w.content(), spell))
}
