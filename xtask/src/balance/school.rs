// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The school skill probes (the spell difficulty design §9, character A): a level-1 wizard,
//! alone in the lit room, casts Fireball 8 cells away and studies its grimoire, once with Evocation at 17 (a
//! full caster's start) and once without it, Spellcraft at 17 either way. The cast's sample is
//! whether its check was made (no miscast's line, a fizzle's included); the study's, whether they
//! know the spell once it is over (a mishap's "learned anyway" counts). Beside them, the same
//! wizard without Evocation casts Spark (difficulty 9, ten under Fireball's) 3 cells away: a
//! first spell is miscast rarely, where Fireball is miscast often.

use super::rig::{self, LIT, START};
use super::{Probe, Unit};
use ascmearc_core::content::Content;
use ascmearc_core::skills::Skills;
use ascmearc_core::{Action, Pos, World};
use std::sync::Arc;

const SPELL: &str = "fireball";
const SCHOOL: &str = "evocation";
/// §9's character A: a full caster's start, the middle of 2d6+10.
const VALUE: u16 = 17;

pub(super) fn probes() -> Vec<Probe> {
    let mut out = Vec::new();
    for (school, tag) in [(true, SCHOOL), (false, "no_school")] {
        out.push(Probe {
            id: format!("cast_{SPELL}_wizard1_{tag}"),
            unit: Unit::Percent,
            sample: Box::new(move |c, seed| cast(c, seed, school, SPELL, 8).map(f64::from)),
        });
        out.push(Probe {
            id: format!("study_{SPELL}_wizard1_{tag}"),
            unit: Unit::Percent,
            sample: Box::new(move |c, seed| learned(c, seed, school).map(f64::from)),
        });
    }
    out.push(Probe {
        id: "cast_spark_wizard1_no_school".into(),
        unit: Unit::Percent,
        sample: Box::new(|c, seed| cast(c, seed, false, "spark", 3).map(f64::from)),
    });
    out
}

/// A level-1 wizard with Spellcraft at [`VALUE`] and Evocation at it (`school`) or untrained,
/// mana to spare.
fn wizard(content: &Arc<Content>, seed: u64, school: bool) -> World {
    let w = rig::start(content, LIT, seed, "human,male,wizard");
    let player = w.player_id();
    let c = content.clone();
    rig::edit(w, |actors| {
        let me = actors.get_mut(&player).expect("the player");
        let (evocation, spellcraft) = (skill(&c, SCHOOL), skill(&c, "spellcraft"));
        let mut skills: Skills = (me.skills.iter())
            .filter(|&(id, _)| id != evocation && id != spellcraft)
            .collect();
        skills.add(spellcraft, i32::from(VALUE));
        if school {
            skills.add(evocation, i32::from(VALUE));
        }
        let mut edit = me.edit(&c);
        edit.skills = skills;
        edit.mana_base = 200;
        drop(edit);
        me.mana = 200;
    })
}

fn skill(content: &Content, id: &str) -> ascmearc_core::skills::SkillId {
    content.skill_id(id).expect("the skill")
}

/// Whether the wizard's cast of `name` `far` cells away was made, `None` if it was refused.
fn cast(content: &Arc<Content>, seed: u64, school: bool, name: &str, far: i32) -> Option<u8> {
    let spell = content.spell_id(name).expect("the spell");
    let w = wizard(content, seed, school);
    let player = w.player_id();
    let mut w = rig::edit(w, |actors| {
        actors
            .get_mut(&player)
            .expect("the player")
            .spells
            .insert(spell, ascmearc_core::skills::Trained::at(10));
    });
    let before = w.messages().len();
    let turn = w.turn();
    let at = Pos::new(START.x + far, START.y);
    w.apply(&Action::Cast(name.into(), Some(at)));
    if w.turn() == turn {
        return None;
    }
    let said: Vec<String> = w.messages()[before..].iter().map(|m| m.display()).collect();
    let miscast = (content.miscasts().iter()).any(|m| said.contains(&m.message));
    Some(u8::from(!miscast))
}

/// Whether the wizard learned Fireball from its grimoire, `None` if they knew it already or the
/// study never began.
fn learned(content: &Arc<Content>, seed: u64, school: bool) -> Option<u8> {
    let spell = content.spell_id(SPELL).expect("the spell");
    let mut w = wizard(content, seed, school);
    if knows(&w, spell) {
        return None;
    }
    rig::act(&mut w, &format!("wish:grimoire_of_{SPELL}"));
    let book = content
        .object_id(&format!("grimoire_of_{SPELL}"))
        .expect("the grimoire");
    let me = rig::actor(&w, w.player_id())?;
    let item = me.inventory.iter().position(|s| s.object == book)?;
    let turn = w.turn();
    w.apply(&Action::Read { item, target: None });
    (w.turn() > turn).then(|| u8::from(knows(&w, spell)))
}

fn knows(w: &World, spell: ascmearc_core::content::SpellId) -> bool {
    rig::actor(w, w.player_id()).is_some_and(|me| me.knows_spell(w.content(), spell))
}
