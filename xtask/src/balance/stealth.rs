// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The stealth probes: the approach of #2552. A human thief starts
//! 8 cells west of a creature standing still and walks straight at it; the sample is whether
//! the creature had not noticed them when they stood beside it. Rows are its situations, kits
//! the Stealth levels of its columns and the gear levels of its measurements.
//!
//! As its figures are, the thief is without Skulk (their level-1 talent: the fixture's content
//! leaves it out of the class, `rig.rs`), so its targets apply.

use super::rig::{self, DARK, DIM, LIT, START};
use super::{Probe, Unit};
use ascmearc_simulation::content::Content;
use ascmearc_simulation::magic::{Affix, Magic, Rarity};
use ascmearc_simulation::object::Stack;
use ascmearc_simulation::skills::Trained;
use ascmearc_simulation::stats::{PerStat, Stat, Stats};
use ascmearc_simulation::time::GameTime;
use ascmearc_simulation::world::Actor;
use ascmearc_simulation::{Dir, Pos};
use serde_json::json;
use std::sync::Arc;

/// Where the watcher stands: 8 cells east of the thief.
const POST: Pos = Pos::new(START.x + 8, START.y);

/// The busy row's watcher and helper's hit points: far past any blow of the fight between them,
/// so the helper holds the watcher's attention and neither dies of it.
const UNHURT: i32 = 1_000_000;

/// One of the situations.
#[derive(Clone, Copy)]
struct Row {
    id: &'static str,
    room: &'static str,
    watcher: &'static str,
    lamp: Lamp,
    /// The watcher fights a goblin on the player's side beside it.
    busy: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Lamp {
    None,
    Hooded,
    Open,
}

const ROWS: [Row; 8] = [
    Row {
        id: "dark_goblin",
        room: DARK,
        watcher: "goblin",
        lamp: Lamp::None,
        busy: false,
    },
    Row {
        id: "dark_busy_goblin",
        room: DARK,
        watcher: "goblin",
        lamp: Lamp::None,
        busy: true,
    },
    Row {
        id: "dim_goblin",
        room: DIM,
        watcher: "goblin",
        lamp: Lamp::None,
        busy: false,
    },
    Row {
        id: "lit_goblin",
        room: LIT,
        watcher: "goblin",
        lamp: Lamp::None,
        busy: false,
    },
    Row {
        id: "dark_hooded_goblin",
        room: DARK,
        watcher: "goblin",
        lamp: Lamp::Hooded,
        busy: false,
    },
    Row {
        id: "dark_open_goblin",
        room: DARK,
        watcher: "goblin",
        lamp: Lamp::Open,
        busy: false,
    },
    Row {
        id: "dark_kobold_torch",
        room: DARK,
        watcher: "kobold",
        lamp: Lamp::None,
        busy: false,
    },
    Row {
        id: "dark_skeleton",
        room: DARK,
        watcher: "skeleton",
        lamp: Lamp::None,
        busy: false,
    },
];

/// The thief's Stealth and gear.
#[derive(Clone, Copy)]
enum Kit {
    /// Level 1 as rolled (Stealth 2d6+10), no gear: the "level-1 thief".
    L1,
    /// Stealth 100 or 200 with level-1 stats, no gear: the columns.
    Bare(u16),
    /// Stealth 100 (about level 10–12): Dexterity 5 past its start, a cloak of the Lynx +2
    /// (item level 10).
    Mid,
    /// Stealth 200 (about level 40, item level ~32): Dexterity 4 past its potential, of the
    /// Lynx +4 on cloak and gloves, boots of Stealth 30.
    Late,
    /// Stealth 200 at the ceiling: item level 40, of the Lynx +7 on six items, of Stealth 40 on
    /// cloak and boots.
    Max,
}

impl Kit {
    fn id(self) -> String {
        match self {
            Kit::L1 => "l1".into(),
            Kit::Bare(s) => format!("st{s}"),
            Kit::Mid => "mid_kit".into(),
            Kit::Late => "late_kit".into(),
            Kit::Max => "max_kit".into(),
        }
    }
}

/// The rows at the three columns, and the lit room with the gear kits.
pub(super) fn probes() -> Vec<Probe> {
    let mut all = Vec::new();
    for row in ROWS {
        for kit in [Kit::L1, Kit::Bare(100), Kit::Bare(200)] {
            all.push(probe(row, kit));
        }
    }
    let lit = ROWS[3];
    for kit in [Kit::Mid, Kit::Late, Kit::Max] {
        all.push(probe(lit, kit));
    }
    all
}

fn probe(row: Row, kit: Kit) -> Probe {
    Probe {
        id: format!("stealth_{}_{}", row.id, kit.id()),
        unit: Unit::Percent,
        sample: Box::new(move |content, seed| approach(content, row, kit, seed)),
    }
}

/// One approach: `Some(1.0)` if the thief stood beside the watcher unnoticed, `Some(0.0)` if
/// noticed, `None` if they never got there (the watcher died or left).
fn approach(content: &Arc<Content>, row: Row, kit: Kit, seed: u64) -> Option<f64> {
    let mut w = rig::start(content, row.room, seed, "human,thief");
    let player = w.player_id();
    rig::act(
        &mut w,
        &format!("summon:{}@{},{}", row.watcher, POST.x, POST.y),
    );
    if row.busy {
        rig::act(&mut w, &format!("summon:goblin@{},{}", POST.x + 1, POST.y));
    }
    let watcher = rig::at(&w, POST)?;
    let side = row
        .busy
        .then(|| rig::at(&w, Pos::new(POST.x + 1, POST.y)))
        .flatten();
    let c = content.clone();
    let mut w = rig::edit(w, |actors| {
        rig::ungrade(&c, actors, player);
        // It stands at its post, as the situations' watcher, rather than wandering off.
        actors.get_mut(&watcher).expect("the watcher").mind.post = Some(POST);
        if let Some(side) = side.and_then(|id| actors.get_mut(&id)) {
            side.rare_mut().faction_override = c.factions().id("player");
            side.hp = UNHURT;
        }
        if side.is_some() {
            // The two keep each other busy and neither dies of it, as the busy situation's watcher.
            actors.get_mut(&watcher).expect("the watcher").hp = UNHURT;
        }
        let me = actors.get_mut(&player).expect("the player");
        equip_kit(&c, me, kit);
        light(&c, me, row.lamp);
    });
    for _ in 0..30 {
        let them = rig::actor(&w, watcher)?;
        let (here, there) = (w.player_pos(), them.pos);
        if here.chebyshev(there) <= 1 {
            let key = &rig::actor(&w, player)?.key;
            return Some(if them.noticed.contains_key(key) {
                0.0
            } else {
                1.0
            });
        }
        w.apply(&ascmearc_simulation::Action::Move(Dir::toward(
            here, there,
        )?));
    }
    None
}

fn train(content: &Content, me: &mut Actor, skill: &str, value: u16) {
    let skill = content.skill_id(skill).expect("a skill");
    let mut all: Vec<_> = me.skills.iter().filter(|(s, _)| *s != skill).collect();
    all.push((
        skill,
        Trained {
            value: u8::try_from(value).unwrap_or(u8::MAX),
            marks: 0,
        },
    ));
    me.edit(content).skills = all.into_iter().collect();
}

/// Dexterity `more` past its score, or with `None` `past` its potential (at most 40).
fn dexterity(content: &Content, me: &mut Actor, more: Option<u8>, past: u8) {
    let mut scores = me.stats.scores();
    let mut potentials = PerStat::splat(0);
    for s in Stat::ALL {
        potentials[s] = me.stats.potential(s);
    }
    scores[Stat::Dexterity] = match more {
        Some(more) => scores[Stat::Dexterity] + more,
        None => potentials[Stat::Dexterity] + past,
    }
    .min(40);
    me.edit(content).stats = Stats::new(scores, potentials);
}

fn equip_kit(content: &Content, me: &mut Actor, kit: Kit) {
    let stealth = match kit {
        Kit::L1 => return,
        Kit::Bare(s) => s,
        Kit::Mid => 100,
        Kit::Late | Kit::Max => 200,
    };
    train(content, me, "stealth", stealth);
    match kit {
        Kit::L1 | Kit::Bare(_) => {}
        Kit::Mid => {
            dexterity(content, me, Some(5), 0);
            wear(
                content,
                me,
                "cloak",
                magic(content, "wool_cloak", 10, &[("of_the_lynx", 2)]),
            );
        }
        Kit::Late => {
            dexterity(content, me, None, 4);
            let lynx = [("of_the_lynx", 4)];
            wear(
                content,
                me,
                "cloak",
                magic(content, "wool_cloak", 32, &lynx),
            );
            wear(
                content,
                me,
                "hands",
                magic(content, "leather_gloves", 32, &lynx),
            );
            let quiet = [("of_stealth", 30)];
            wear(
                content,
                me,
                "feet",
                magic(content, "leather_boots", 32, &quiet),
            );
        }
        Kit::Max => {
            dexterity(content, me, None, 4);
            let lynx = ("of_the_lynx", 7);
            let both = [lynx, ("of_stealth", 40)];
            wear(
                content,
                me,
                "cloak",
                magic(content, "wool_cloak", 40, &both),
            );
            wear(
                content,
                me,
                "hands",
                magic(content, "leather_gloves", 40, &[lynx]),
            );
            wear(
                content,
                me,
                "neck",
                magic(content, "gold_amulet", 40, &[lynx]),
            );
            wear(
                content,
                me,
                "feet",
                magic(content, "leather_boots", 40, &both),
            );
            wear(
                content,
                me,
                "left_ring",
                magic(content, "iron_ring", 40, &[lynx]),
            );
            wear(
                content,
                me,
                "right_ring",
                magic(content, "iron_ring", 40, &[lynx]),
            );
        }
    }
}

/// One of `object` with `affixes`, identified: magic with one, rare with more; each affix at
/// the highest tier that holds its value at item level `level` (the game's own check decides).
fn magic(content: &Content, object: &str, level: u8, affixes: &[(&str, i32)]) -> Stack {
    let rare = affixes.len() > 1;
    let mut magic = Magic {
        rarity: if rare { Rarity::Rare } else { Rarity::Magic },
        level,
        affixes: (affixes.iter())
            .map(|&(id, value)| Affix {
                id: id.into(),
                tier: 1,
                value,
            })
            .collect(),
        name: rare.then(|| "Grim Shade".into()),
        identified: true,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let def = content.object(content.object_id(object).expect("an object"));
    for i in 0..magic.affixes.len() {
        let fits = (1..=12).rev().find(|&tier| {
            let mut one = magic.clone();
            one.affixes = vec![Affix {
                tier,
                ..magic.affixes[i].clone()
            }];
            one.rarity = Rarity::Magic;
            one.name = None;
            one.check(def, content).is_ok()
        });
        magic.affixes[i].tier = fits.unwrap_or_else(|| panic!("no tier of {:?}", magic.affixes[i]));
    }
    magic
        .check(def, content)
        .unwrap_or_else(|e| panic!("{object}: {e}"));
    with_rare(content, object, "magic", json!(magic))
}

/// One `object` with its rare field `key` set to `value`, through its save form: a corpse's
/// block, its death cleared, holds every rare field.
fn with_rare(content: &Content, object: &str, key: &str, value: serde_json::Value) -> Stack {
    let corpse = Stack::corpse(
        content.object_id(object).expect("an object"),
        GameTime::EPOCH,
    );
    let mut stack = serde_json::to_value(corpse).expect("a stack");
    stack["rare"]["died"] = serde_json::Value::Null;
    stack["rare"][key] = value;
    serde_json::from_value(stack).expect("a stack")
}

/// `me` wears `stack` in `slot` (and the slots it takes with it), in place of what was there.
fn wear(content: &Content, me: &mut Actor, slot: &str, stack: Stack) {
    let slot = content.slot_id(slot).expect("a slot");
    let slots = ascmearc_simulation::equipment::slots_taken(content, stack.object, slot);
    let mut me = me.edit(content);
    let item = me.inventory.push(stack, content);
    me.inventory.put_on(&slots, item, content);
}

/// A lantern ready in the Tool slot, hooded or open, for a row with one.
fn light(content: &Content, me: &mut Actor, lamp: Lamp) {
    let mode = match lamp {
        Lamp::None => return,
        Lamp::Hooded => "hooded",
        Lamp::Open => "lit",
    };
    let lantern = with_rare(content, "lantern", "light", json!(mode));
    wear(content, me, "tool", lantern);
}
