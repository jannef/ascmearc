// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The combat probes: one fight to the death in the lit room, counted by who is left standing.
//!
//! - A kobold against a giant rat of the arena's pack (the one faction at war with the
//!   kobolds), the player walled off in the pit's closet.
//! - A level-5 warrior against an orc warrior that comes at them from 6 cells: the warrior waits
//!   until it is beside them, then strikes every turn.
//! - A level-1 ranger with their bow against a goblin coming from 8 cells: a shot every turn
//!   until it is beside them, then blows.
//! - A level-1 berserker against an orc warrior from 6 cells, as the warrior fights it, never
//!   choosing to rage: how often a big hit sets their rage loose (the rage design §4) before the
//!   fight ends.
//! - A level-5 warrior with nothing worn or wielded against an orc warrior from 6 cells, at Unarmed 0,
//!   50, and 90 (the bare-hand die, #3011): the turns a win takes.

use super::rig::{self, LIT, PIT, START};
use super::{Probe, Unit};
use ascmearc_core::content::{Content, Role};
use ascmearc_core::weapon_skills::Trained;
use ascmearc_core::{Action, Dir, Pos, World};
use std::sync::Arc;

/// The longest a fight is followed, in turns; one still going then is not counted.
const LONGEST: u32 = 300;

/// How a fight ended: whether the side the probe is about won, and the turns it took.
type Ended = Option<(bool, u32)>;

pub(super) fn probes() -> Vec<Probe> {
    vec![
        Probe {
            id: "fight_kobold_vs_rat_win".into(),
            unit: Unit::Percent,
            sample: Box::new(|c, seed| won(kobold_vs_rat(c, seed))),
        },
        Probe {
            id: "fight_warrior5_vs_orc_win".into(),
            unit: Unit::Percent,
            sample: Box::new(|c, seed| won(warrior_vs_orc(c, seed))),
        },
        Probe {
            id: "fight_warrior5_vs_orc_turns".into(),
            unit: Unit::Turns,
            sample: Box::new(|c, seed| turns_to_win(warrior_vs_orc(c, seed))),
        },
        Probe {
            id: "fight_berserker1_vs_orc_rages".into(),
            unit: Unit::Percent,
            sample: Box::new(|c, seed| berserker_rages(c, seed).map(f64::from)),
        },
        Probe {
            id: "fight_archer_vs_goblin_win".into(),
            unit: Unit::Percent,
            sample: Box::new(|c, seed| won(archer_vs_goblin(c, seed))),
        },
        Probe {
            id: "fight_archer_vs_goblin_turns".into(),
            unit: Unit::Turns,
            sample: Box::new(|c, seed| turns_to_win(archer_vs_goblin(c, seed))),
        },
    ]
    .into_iter()
    .chain(BARE_VALUES.iter().map(|&value| Probe {
        id: format!("fight_bare5_unarmed{value}_vs_orc_turns"),
        unit: Unit::Turns,
        sample: Box::new(move |c, seed| turns_to_win(bare_vs_orc(c, seed, value))),
    }))
    .collect()
}

/// The Unarmed values the bare-handed fight is probed at.
const BARE_VALUES: [u16; 3] = [0, 50, 90];

fn won(ended: Ended) -> Option<f64> {
    ended.map(|(won, _)| if won { 1.0 } else { 0.0 })
}

fn turns_to_win(ended: Ended) -> Option<f64> {
    ended.and_then(|(won, turns)| won.then_some(f64::from(turns)))
}

fn kobold_vs_rat(content: &Arc<Content>, seed: u64) -> Ended {
    let (k, r) = (Pos::new(10, 5), Pos::new(13, 5));
    let mut w = rig::start(content, PIT, seed, "human,male,warrior");
    rig::act(
        &mut w,
        &format!("summon:kobold@{},{} summon:rat@{},{}", k.x, k.y, r.x, r.y),
    );
    let (kobold, rat) = (rig::at(&w, k)?, rig::at(&w, r)?);
    let (c, player) = (content.clone(), w.player_id());
    let mut w = rig::edit(w, |actors| {
        rig::ungrade(&c, actors, player);
        actors
            .get_mut(&rat)
            .expect("the rat")
            .rare_mut()
            .faction_override = c.factions().id("arena_rats");
    });
    for turn in 1..=LONGEST {
        w.apply(&Action::Wait);
        match (
            rig::actor(&w, kobold).is_some(),
            rig::actor(&w, rat).is_some(),
        ) {
            (true, true) => {}
            (kobold, _) => return Some((kobold, turn)),
        }
    }
    None
}

fn warrior_vs_orc(content: &Arc<Content>, seed: u64) -> Ended {
    let mut w = rig::start(content, LIT, seed, "human,male,warrior");
    // Experience is refused while a level's choices are due: each step spends them.
    for _ in 0..200 {
        if w.player_level() >= 5 {
            break;
        }
        rig::act(&mut w, "xp:50 levelup:auto");
    }
    assert_eq!(w.player_level(), 5, "the warrior reaches level 5");
    rig::act(&mut w, "levelup:auto");
    duel(w, "orc_warrior", Pos::new(START.x + 6, START.y), |_, _| {
        None
    })
}

/// A level-5 human warrior with nothing worn or wielded, Unarmed at `value`, against an orc warrior.
fn bare_vs_orc(content: &Arc<Content>, seed: u64, value: u16) -> Ended {
    let mut w = rig::start(content, LIT, seed, "human,male,warrior");
    for _ in 0..200 {
        if w.player_level() >= 5 {
            break;
        }
        rig::act(&mut w, "xp:50 levelup:auto");
    }
    rig::act(&mut w, "levelup:auto");
    let (c, player) = (content.clone(), w.player_id());
    let unarmed = (c.weapon_skills().of_role(Role::Unarmed)).expect("a skill of bare hands");
    let w = rig::edit(w, |actors| {
        let me = actors.get_mut(&player).expect("the player");
        let worn: Vec<usize> = me.equipment().items().map(|(_, i)| i).collect();
        for i in worn {
            me.edit(&c).inventory.take_off(i, &c);
        }
        me.weapon_skills.set(
            unarmed,
            Trained {
                value: u8::try_from(value).unwrap_or(u8::MAX),
                marks: 0,
            },
        );
    });
    duel(w, "orc_warrior", Pos::new(START.x + 6, START.y), |_, _| {
        None
    })
}

fn archer_vs_goblin(content: &Arc<Content>, seed: u64) -> Ended {
    let w = rig::start(content, LIT, seed, "human,male,ranger");
    duel(w, "goblin", Pos::new(START.x + 8, START.y), |_, there| {
        Some(Action::Fire(there))
    })
}

/// Whether a level-1 berserker who never chooses to rage is Raging at the end of any turn of a
/// fight with an orc warrior coming from 6 cells: only a big hit can have set it loose. `None`
/// when the fight is still going after [`LONGEST`] turns.
fn berserker_rages(content: &Arc<Content>, seed: u64) -> Option<u8> {
    let mut w = rig::start(content, LIT, seed, "human,male,berserker");
    let raging = content.status_id("raging").expect("raging");
    let at = Pos::new(START.x + 6, START.y);
    rig::act(&mut w, &format!("summon:orc_warrior@{},{}", at.x, at.y));
    let foe = rig::at(&w, at)?;
    let (c, player) = (w.content().clone(), w.player_id());
    let mut w = rig::edit(w, |actors| rig::ungrade(&c, actors, player));
    for _ in 1..=LONGEST {
        let Some(them) = rig::actor(&w, foe) else {
            return Some(0);
        };
        let (here, there) = (w.player_pos(), them.pos);
        let action = match here.chebyshev(there) {
            0..=1 => Action::Move(Dir::toward(here, there)?),
            _ => Action::Wait,
        };
        w.apply(&action);
        if rig::actor(&w, player).is_some_and(|me| me.effects.has(raging)) {
            return Some(1);
        }
        if w.run_over() {
            return Some(0);
        }
    }
    None
}

/// The player against one `creature` summoned at `at`: each turn a blow when it is beside them,
/// else `apart` (what the player does while it comes; `None` waits).
fn duel(
    mut w: World,
    creature: &str,
    at: Pos,
    apart: impl Fn(Pos, Pos) -> Option<Action>,
) -> Ended {
    rig::act(&mut w, &format!("summon:{creature}@{},{}", at.x, at.y));
    let foe = rig::at(&w, at)?;
    let (c, player) = (w.content().clone(), w.player_id());
    let mut w = rig::edit(w, |actors| rig::ungrade(&c, actors, player));
    for turn in 1..=LONGEST {
        let Some(them) = rig::actor(&w, foe) else {
            return Some((true, turn - 1));
        };
        let (here, there) = (w.player_pos(), them.pos);
        let action = if here.chebyshev(there) <= 1 {
            Action::Move(Dir::toward(here, there)?)
        } else {
            apart(here, there).unwrap_or(Action::Wait)
        };
        w.apply(&action);
        if w.run_over() {
            return Some((false, turn));
        }
    }
    None
}
