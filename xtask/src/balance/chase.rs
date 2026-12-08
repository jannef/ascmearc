// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The invisible chase (docs/design/stealth.md §2 and §6; #2931 recovered it from core's
//! `swing_tests`, dropped in #2951): a level-1 human of a class with their kit stands in the dark
//! room beside a creature that has seen them and hunts them. They turn invisible and walk away
//! east a cell a turn for 18 turns, then stand still for 6 (§6: the invisible character's best
//! move), past harm. Measured: how often the creature struck at them at least once (a blow, hit
//! or missed, told by its name or as "something"), and how often it ended lost (hunting nothing,
//! 3 or more cells away). A run whose creature is gone does not count.

use super::rig::{self, DARK, START};
use super::{Probe, Unit};
use ascmearc_core::content::Content;
use ascmearc_core::{Action, Dir, Pos};
use std::sync::Arc;

/// Where the creature stands: beside the player, on their west.
const POST: Pos = Pos::new(START.x - 1, START.y);

/// Hit points past any blow of the chase.
const UNHURT: i32 = 1_000_000;

/// The rows: the class, the creature (§2's thief and a goblin; a warrior, louder, and a goblin
/// or the slower kobold).
const ROWS: [(&str, &str); 3] = [
    ("thief", "goblin"),
    ("warrior", "goblin"),
    ("warrior", "kobold"),
];

pub(super) fn probes() -> Vec<Probe> {
    let mut out = Vec::new();
    for (class, creature) in ROWS {
        // The quiet thief is never struck (§2): only whether they are lost is worth a row.
        if class != "thief" {
            out.push(Probe {
                id: format!("chase_invisible_{class}1_{creature}_struck"),
                unit: Unit::Percent,
                sample: Box::new(move |c, seed| chase(c, seed, class, creature).map(|e| e.struck)),
            });
        }
        out.push(Probe {
            id: format!("chase_invisible_{class}1_{creature}_lost"),
            unit: Unit::Percent,
            sample: Box::new(move |c, seed| chase(c, seed, class, creature).map(|e| e.lost)),
        });
    }
    out
}

/// What one chase came to, each 0 or 1.
struct Ended {
    struck: f64,
    lost: f64,
}

fn chase(content: &Arc<Content>, seed: u64, class: &str, creature: &str) -> Option<Ended> {
    let mut w = rig::start(content, DARK, seed, &format!("human,male,{class}"));
    let player = w.player_id();
    rig::act(&mut w, &format!("summon:{creature}@{},{}", POST.x, POST.y));
    let it = rig::at(&w, POST)?;
    let (c, turn) = (content.clone(), w.turn());
    let mut w = rig::edit(w, |actors| {
        rig::ungrade(&c, actors, player);
        let (mine, theirs) = (actors[&player].key, actors[&it].key);
        let them = actors.get_mut(&it).expect("the creature");
        them.noticed.insert(mine, turn);
        them.rare_mut().mind.last_seen = Some(START);
        them.rare_mut().mind.post = Some(POST);
        let me = actors.get_mut(&player).expect("the player");
        me.noticed.insert(theirs, turn);
        me.hp = UNHURT;
    });
    let named = format!("The {}", creature.replace('_', " "));
    let mut struck = false;
    for step in 0..24 {
        // Invisible all along (a potion's two minutes, kept up).
        rig::act(&mut w, "afflict:invisible");
        let before = w.messages().len();
        w.apply(&if step < 18 {
            Action::Move(Dir::E)
        } else {
            Action::Wait
        });
        for m in &w.messages()[before..] {
            let m = m.display();
            let by = m.starts_with(&named) || m.starts_with("Something");
            struck |= by && m.contains(" you") && !m.contains("bumps");
        }
    }
    let them = rig::actor(&w, it)?;
    let hunting = them.rare().mind.last_seen.is_some() || them.rare().mind.noise.is_some();
    let far = them.pos.chebyshev(w.player_pos()) >= 3;
    Some(Ended {
        struck: f64::from(u8::from(struck)),
        lost: f64::from(u8::from(!hunting && far)),
    })
}
