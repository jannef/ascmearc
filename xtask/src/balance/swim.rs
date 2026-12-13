// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The swimming probes (`world/levels/swim.rs`; #2931 recovered them from core's
//! `swim_deep_tests`, dropped in #2949): a level-1 human warrior in deep water, a lit pool of its
//! own, takes one stroke east. The sample is whether it was made (they moved). Untrained, with
//! Swim at 50, and with Swim at 50 carrying rocks enough to be Burdened.

use super::rig;
use super::{Probe, Unit};
use ascmearc_core::burden::Burden;
use ascmearc_core::content::{Content, ContentFiles};
use ascmearc_core::skills::Trained;
use ascmearc_core::{Action, Dir, Pos};
use std::sync::Arc;

const POOL: &str = "balance_pool";

/// A cell of deep water with more of it to the east.
const IN_WATER: Pos = Pos::new(3, 1);

/// The pool: deep water east of the player's floor cell.
pub(super) fn insert(files: &mut ContentFiles) {
    files.insert(
        &format!("levels/{POOL}.toml"),
        &format!(
            "name = \"{POOL}\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
             ###########\n#@~~~~~~~.#\n###########\n'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"~\" = {{ terrain = \"deep_water\" }}\n"
        ),
    );
    files.insert(
        &format!("scenarios/{POOL}.toml"),
        &format!("name = \"{POOL}\"\nstart_level = \"{POOL}\"\nseed = 1\n"),
    );
}

pub(super) fn probes() -> Vec<Probe> {
    [
        ("swim_stroke_warrior1_untrained", None, false),
        ("swim_stroke_warrior1_swim50", Some(50), false),
        ("swim_stroke_warrior1_swim50_burdened", Some(50), true),
    ]
    .into_iter()
    .map(|(id, swim, burdened)| Probe {
        id: id.into(),
        unit: Unit::Percent,
        sample: Box::new(move |c, seed| stroke(c, seed, swim, burdened)),
    })
    .collect()
}

/// Whether the warrior's first stroke, Swim at `swim` (`None`: untrained), was made; `None` if
/// they could not be made Burdened.
fn stroke(content: &Arc<Content>, seed: u64, swim: Option<u16>, burdened: bool) -> Option<f64> {
    let mut w = rig::start(content, POOL, seed, "human,male,warrior");
    let player = w.player_id();
    if burdened {
        for _ in 0..100 {
            if w.actor_load(player)?.burden() >= Burden::Burdened {
                break;
            }
            rig::act(&mut w, "wish:rock:5");
        }
        if w.actor_load(player)?.burden() != Burden::Burdened {
            return None;
        }
    }
    let skill = content.skill_id("swim").expect("the Swim skill");
    let mut w = rig::edit(w, |actors| {
        let me = actors.get_mut(&player).expect("the player");
        let mut all: Vec<_> = me.skills.iter().filter(|(s, _)| *s != skill).collect();
        if let Some(value) = swim {
            all.push((
                skill,
                Trained {
                    value: u8::try_from(value).unwrap_or(u8::MAX),
                    marks: 0,
                },
            ));
        }
        me.edit(content).skills = all.into_iter().collect();
        me.pos = IN_WATER;
    });
    w.apply(&Action::Move(Dir::E));
    Some(f64::from(u8::from(w.player_pos() != IN_WATER)))
}
