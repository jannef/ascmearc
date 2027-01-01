// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The growth probes: how a fighter's, a thief's, and a caster's skills, and a caster's spell, grow
//! from level 1 to 25 by the rules of marks and rolls, on a model of play (no run is played: core's
//! own pieces are driven, `skill_roll`, `Trained::grow`, `MarkRules::earned`, the weapon `worth`).
//!
//! The model, per level L, against opponents of level L: `32 × L^1.33` blows (about the melee
//! marks a fighter of the monsters of their level earned before #2840),
//! each a hit 3 times in 5. Each archetype's two skills take their uses from those blows:
//!
//! | archetype | character | skill (uses a level) |
//! |---|---|---|
//! | fighter | human warrior | long blades (every blow), sword and board (every blow) |
//! | thief | human thief | stealth (a sneak a blow), daggers (a blow every other) |
//! | caster | human wizard | spellcraft (a cast every fifth blow), sniper (a ray every tenth) |
//! | mage | human wizard | spellcraft (a cast every fifth blow), magic missile (the same casts) |
//! | tinker | human thief | disable device (3 traps tried a hundred blows), listen (something new heard every fifth) |
//!
//! A regular skill's use earns a mark with its rule's chance (`mark` in `data/skills/`; no
//! talent's in it); a weapon skill's, its earned marks counted at its `worth`; a spell's
//! cast, `cast_marks` (`data/spells.toml`). No grimoire is read: a spell grows by its casts and
//! rolls alone (a deepening's marks and free roll come on top). At each
//! level-up the level's rolls (`roll_count`) are spent: one on the first skill, the rest on the
//! second. Measured: each skill's value at levels 5, 10, and 25, and the mean ladder step (0
//! the lowest, `1d2`, or a plain 1; 8 the top, `4d5`) the first skill's spent rolls threw over levels 1 to 10
//! and 11 to 25. What stands at the cap takes no roll.

use super::{Probe, Unit};
use ascmearc_simulation::World;
use ascmearc_simulation::character::CharacterSpec;
use ascmearc_simulation::content::{Content, SpellId, WeaponSkillId};
use ascmearc_simulation::rng::Rng;
use ascmearc_simulation::skills::{SkillId, Trained, Use};
use ascmearc_simulation::world::{SkillRef, affinity, roll_count, skill_roll};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

/// The levels a value is read at.
const LEVELS: [u8; 3] = [5, 10, 25];
/// The bands of levels a mean step is taken over, by their first and last level.
const BANDS: [(u8, u8); 2] = [(1, 10), (11, 25)];
/// The percent of blows that hit.
const HITS: u32 = 60;

/// What a skill of an archetype is used by: a regular skill's mark rule, or a weapon skill's
/// blow; and how many uses a level it takes, in percent of the level's blows.
#[derive(Clone, Copy)]
struct Trains {
    id: &'static str,
    by: Option<Use>,
    percent: u32,
}

struct Archetype {
    id: &'static str,
    character: &'static str,
    /// The first skill (one roll a level) and the second (the rest).
    skills: [Trains; 2],
}

const ARCHETYPES: [Archetype; 5] = [
    Archetype {
        id: "fighter",
        character: "human,warrior",
        skills: [
            Trains {
                id: "long_blades",
                by: None,
                percent: 100,
            },
            Trains {
                id: "sword_and_board",
                by: None,
                percent: 100,
            },
        ],
    },
    Archetype {
        id: "thief",
        character: "human,thief",
        skills: [
            Trains {
                id: "stealth",
                by: Some(Use::Sneak),
                percent: 100,
            },
            Trains {
                id: "daggers",
                by: None,
                percent: 50,
            },
        ],
    },
    Archetype {
        id: "caster",
        character: "human,wizard",
        skills: [
            Trains {
                id: "spellcraft",
                by: Some(Use::Cast),
                percent: 20,
            },
            Trains {
                id: "sniper",
                by: None,
                percent: 10,
            },
        ],
    },
    Archetype {
        id: "mage",
        character: "human,wizard",
        skills: [
            Trains {
                id: "spellcraft",
                by: Some(Use::Cast),
                percent: 20,
            },
            Trains {
                id: "magic_missile",
                by: None,
                percent: 20,
            },
        ],
    },
    Archetype {
        id: "tinker",
        character: "human,thief",
        skills: [
            Trains {
                id: "disable_device",
                by: Some(Use::Disarm),
                percent: 3,
            },
            Trains {
                id: "listen",
                by: Some(Use::Hear),
                percent: 20,
            },
        ],
    },
];

/// One seed's run of an archetype: each skill's value at [`LEVELS`], and the first skill's mean
/// step in each of [`BANDS`].
struct Run {
    values: [[u16; LEVELS.len()]; 2],
    steps: [f64; BANDS.len()],
}

pub(super) fn probes() -> Vec<Probe> {
    let mut probes = Vec::new();
    for (a, arch) in ARCHETYPES.iter().enumerate() {
        for (s, skill) in arch.skills.iter().enumerate() {
            for (l, level) in LEVELS.iter().enumerate() {
                probes.push(Probe {
                    id: format!("growth_{}_{}_l{level}", arch.id, skill.id),
                    unit: Unit::Value,
                    sample: Box::new(move |c, seed| {
                        run(c, a, seed).map(|r| f64::from(r.values[s][l]))
                    }),
                });
            }
        }
        for (b, (from, to)) in BANDS.iter().enumerate() {
            probes.push(Probe {
                id: format!("growth_{}_{}_step_l{from}_{to}", arch.id, arch.skills[0].id),
                unit: Unit::Value,
                sample: Box::new(move |c, seed| run(c, a, seed).map(|r| r.steps[b])),
            });
        }
    }
    probes
}

/// The runs made, by archetype and seed (`None`: the run could not start).
type Runs = BTreeMap<(usize, u64), Option<Rc<Run>>>;

thread_local! {
    /// The runs made: every probe of one archetype and seed reads the same run.
    static RUNS: RefCell<Runs> = RefCell::default();
}

fn run(content: &Arc<Content>, archetype: usize, seed: u64) -> Option<Rc<Run>> {
    let made = RUNS.with(|runs| runs.borrow().get(&(archetype, seed)).cloned());
    if let Some(made) = made {
        return made;
    }
    let made = grow(content, &ARCHETYPES[archetype], seed).map(Rc::new);
    RUNS.with(|runs| runs.borrow_mut().insert((archetype, seed), made.clone()));
    made
}

/// A skill of the model: which, as trained now.
#[derive(Clone, Copy)]
enum Held {
    Skill(SkillId),
    Weapon(WeaponSkillId),
    Spell(SpellId),
}

impl Held {
    fn of(&self) -> SkillRef {
        match *self {
            Held::Skill(id) => SkillRef::Skill(id),
            Held::Weapon(id) => SkillRef::Weapon(id),
            Held::Spell(id) => SkillRef::Spell(id),
        }
    }
}

/// The marks a `percent` chance gives, as `World::chance_marks` counts them.
fn chance_marks(rng: &mut Rng, percent: u32) -> u32 {
    percent / 100 + u32::from(rng.chance(percent % 100))
}

fn grow(content: &Arc<Content>, arch: &Archetype, seed: u64) -> Option<Run> {
    let spec: CharacterSpec = arch.character.parse().ok()?;
    let world =
        World::with_character(content.clone(), super::rig::LIT, Some(seed), Some(&spec)).ok()?;
    let character = world.character()?;
    let mods = Default::default();
    let player = super::rig::actor(&world, world.player_id())?;
    let table = content.weapon_skills();
    let marks = table.marks()?;
    let cast_marks = content.spell_rules().cast_marks;
    let held = arch.skills.map(|s| match content.skill_id(s.id) {
        Some(id) => Some(Held::Skill(id)),
        None => (table.id(s.id).map(Held::Weapon)).or(content.spell_id(s.id).map(Held::Spell)),
    });
    let held = [held[0]?, held[1]?];
    let mut trained = held.map(|h| match h {
        Held::Skill(id) => player.skills.get(id).unwrap_or_default(),
        Held::Weapon(id) => player.weapon_skills.get(id),
        Held::Spell(id) => (player.spells.get(&id).copied()).unwrap_or(Trained::at(10)),
    });
    let rolls = roll_count(content, player).total();
    let mut rng = Rng::stream(seed, "balance/growth");
    let mut run = Run {
        values: [[0; LEVELS.len()]; 2],
        steps: [0.0; BANDS.len()],
    };
    let mut steps: [Vec<usize>; BANDS.len()] = Default::default();
    for level in 1..=*LEVELS.last()? {
        let blows = (32.0 * f64::from(level).powf(1.33)).round() as u32;
        for (s, skill) in arch.skills.iter().enumerate() {
            for _ in 0..blows * skill.percent / 100 {
                let t = &mut trained[s];
                match (held[s], skill.by) {
                    (Held::Skill(id), Some(by)) => {
                        let chance = (content.skill(id).marks.iter())
                            .find(|m| m.on == by)
                            .map_or(0, |m| u32::from(m.chance));
                        t.add_marks(chance_marks(&mut rng, chance));
                    }
                    (Held::Weapon(id), _) => {
                        let hit = rng.chance(HITS);
                        // A miss teaches only a caster style.
                        let casts = (table.skill(id).style.as_ref()).is_some_and(|s| s.casts());
                        let earned = if hit || casts {
                            marks.earned(hit, u32::from(level), u16::from(t.value))
                        } else {
                            0
                        };
                        t.add_marks(chance_marks(&mut rng, earned * table.worth(id)));
                    }
                    (Held::Spell(_), _) => t.add_marks(u32::from(cast_marks)),
                    (Held::Skill(_), None) => return None,
                }
            }
        }
        for r in 0..rolls {
            let s = usize::from(r != 0);
            let t = &mut trained[s];
            if t.value >= content.skill_rolls().most {
                continue;
            }
            let learns = affinity(content, (player, Some(character)), &mods, held[s].of());
            let roll = skill_roll(content, learns, *t);
            if s == 0
                && let Some(b) = BANDS.iter().position(|&(a, z)| (a..=z).contains(&level))
            {
                steps[b].push(content.ladder().step(roll.counted));
            }
            let rolled = roll.dice.roll(&mut rng);
            t.grow(rolled, content.skill_rolls());
        }
        if let Some(l) = LEVELS.iter().position(|&at| at == level) {
            for s in 0..2 {
                run.values[s][l] = u16::from(trained[s].value);
            }
        }
    }
    for (b, taken) in steps.iter().enumerate() {
        run.steps[b] = taken.iter().sum::<usize>() as f64 / taken.len().max(1) as f64;
    }
    Some(run)
}
