// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The shopkeeper's duels: a well-equipped character attacks the keeper of a general
//! store, in the open shop, and fights to the death; the samples are whether they won and how
//! many turns it lasted. A warrior (blade and shield), a wizard (the strongest bolt of their
//! level, from as far as it reaches, then wherever they stand), and the warrior with a party of
//! called beasts and elementals, each at levels 10, 25, 40, and 60. Each drinks a potion of greater
//! healing (five carried) below two fifths of their hit points.

use super::rig;
use super::{Probe, Unit};
use ascmearc_simulation::action::Meal;
use ascmearc_simulation::content::{Content, ContentFiles};
use ascmearc_simulation::weapon_skills::Trained;
use ascmearc_simulation::{Action, Dir, Pos, World};
use std::sync::Arc;

const SHOP: &str = "balance_shop";
const POST: Pos = Pos::new(16, 5);

const POTION: &str = "potion_of_greater_healing";

/// The slots a warrior's `arms` go in, in their order.
const SLOTS: [&str; 6] = ["main_hand", "off_hand", "body", "head", "hands", "feet"];

/// The longest a duel is followed, in turns; one still going then is not counted.
const LONGEST: u32 = 400;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Side {
    Warrior,
    Wizard,
    Party,
}

/// What a character of a level brings: the values of a warrior's blade and style or a wizard's
/// spell and spellcraft (the growth probes'), points over their starting stats (a stat one lives
/// by ends sixty levels at about 30), arms, the spell, and the party.
#[derive(Clone, Copy)]
pub(super) struct Kit {
    level: u8,
    skill: u8,
    stats: i32,
    arms: [&'static str; 6],
    spell: &'static str,
    party: &'static str,
}

const KITS: [Kit; 4] = [
    Kit {
        level: 10,
        skill: 80,
        stats: 2,
        arms: [
            "long_sword",
            "large_shield",
            "scale_mail",
            "iron_helm",
            "gauntlets",
            "leather_boots",
        ],
        spell: "scorching_ray",
        party: "ally:bear:2 ally:wolf:2",
    },
    Kit {
        level: 25,
        skill: 130,
        stats: 6,
        arms: [
            "long_sword:mithril",
            "large_shield:mithril",
            "plate_armour:mithril",
            "great_helm:mithril",
            "gauntlets:mithril",
            "leather_boots",
        ],
        spell: "chain_lightning",
        party: "ally:bear:2 ally:wolf:2 ally:greater_earth_elemental ally:greater_water_elemental",
    },
    Kit {
        level: 40,
        skill: 160,
        stats: 10,
        arms: [
            "long_sword:adamantium",
            "large_shield:adamantium",
            "full_plate:adamantium",
            "great_helm:adamantium",
            "gauntlets:adamantium",
            "leather_boots",
        ],
        spell: "sunfire",
        party: "ally:bear:2 ally:wolf:2 ally:greater_earth_elemental ally:greater_water_elemental \
                ally:greater_air_elemental ally:greater_fire_elemental",
    },
    Kit {
        level: 60,
        skill: 200,
        stats: 14,
        arms: [
            "long_sword:adamantium",
            "large_shield:adamantium",
            "full_plate:adamantium",
            "great_helm:adamantium",
            "gauntlets:adamantium",
            "leather_boots",
        ],
        spell: "sunfire",
        party: "ally:bear:2 ally:wolf:2 ally:greater_earth_elemental ally:greater_water_elemental \
                ally:greater_air_elemental ally:greater_fire_elemental",
    },
];

/// What a character of `level` brings: the best kit of no higher a level, or the first, its skill
/// three points a level away from it.
pub(super) fn kit(level: u8) -> Kit {
    let kit = KITS.iter().rfind(|k| k.level <= level).unwrap_or(&KITS[0]);
    let skill = i32::from(kit.skill) + 3 * (i32::from(level) - i32::from(kit.level));
    let skill = skill.clamp(0, 200) as u8;
    Kit {
        level,
        skill,
        ..*kit
    }
}

/// The shop: a stone hall that is all shop floor, the keeper by its east end.
pub(super) fn insert(files: &mut ContentFiles) {
    let wall = "#".repeat(20);
    let floor = format!("#{}#", ".".repeat(18));
    let start = format!("#..@{}#", ".".repeat(15));
    let mut rows = vec![wall.as_str()];
    rows.extend([floor.as_str(); 4]);
    rows.push(&start);
    rows.extend([floor.as_str(); 4]);
    rows.push(&wall);
    let map = rows.join("\n");
    files.insert(
        &format!("levels/{SHOP}.toml"),
        &format!(
            "name = \"{SHOP}\"\nambient = [120, 120, 120, 0]\nmap = '''\n{map}\n'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             [[shop]]\nkind = \"general_store\"\nkeeper = \"Hilda\"\narea = [1, 1, 18, 9]\n\
             post = [{}, {}]\n",
            POST.x, POST.y
        ),
    );
    files.insert(
        &format!("scenarios/{SHOP}.toml"),
        &format!("name = \"{SHOP}\"\nstart_level = \"{SHOP}\"\nseed = 1\n"),
    );
}

pub(super) fn probes() -> Vec<Probe> {
    let mut probes = Vec::new();
    for (side, name) in [
        (Side::Warrior, "warrior"),
        (Side::Wizard, "wizard"),
        (Side::Party, "party"),
    ] {
        for kit in &KITS {
            probes.push(Probe {
                id: format!("keeper_{name}{}_win", kit.level),
                unit: Unit::Percent,
                sample: Box::new(move |c, seed| {
                    duel(c, seed, side, kit).map(|(won, _)| f64::from(u8::from(won)))
                }),
            });
            probes.push(Probe {
                id: format!("keeper_{name}{}_turns", kit.level),
                unit: Unit::Turns,
                sample: Box::new(move |c, seed| {
                    duel(c, seed, side, kit).map(|(_, turns)| f64::from(turns))
                }),
            });
        }
    }
    probes
}

/// Whether the player won, and the turns it took.
fn duel(content: &Arc<Content>, seed: u64, side: Side, kit: &Kit) -> Option<(bool, u32)> {
    let mut w = armed(content, (SHOP, seed), side, kit);
    match side {
        Side::Warrior => {}
        Side::Wizard => rig::act(&mut w, "goto:8,5"),
        Side::Party => rig::act(&mut w, &format!("goto:15,5 {}", kit.party)),
    }
    let keeper = rig::at(&w, POST).expect("the keeper at their post");
    let mut struck = false;
    for turn in 1..=LONGEST {
        let Some(them) = rig::actor(&w, keeper) else {
            return Some((true, turn - 1));
        };
        let there = them.pos;
        let me = rig::actor(&w, w.player_id())?;
        let potion = (me.inventory.iter())
            .position(|s| content.object(s.object).id == POTION)
            .filter(|_| me.hp * 5 < me.max_hp() * 2);
        let dir = Dir::toward(me.pos, there)?;
        let action = match (potion, side) {
            (Some(at), _) => Action::Eat(Meal::Pack(at)),
            (None, Side::Wizard) => Action::Cast(kit.spell.into(), Some(there)),
            // A peaceful one is kicked first: moving into it would be no blow.
            _ if me.pos.chebyshev(there) == 1 && !struck => {
                struck = true;
                Action::Kick(dir)
            }
            _ => Action::Move(dir),
        };
        // Out of mana, or out of reach, a wizard strikes or steps closer; one hemmed in waits.
        if !w.apply(&action).took_turn && !w.apply(&Action::Move(dir)).took_turn {
            w.apply(&Action::Wait);
        }
        if w.run_over() {
            return Some((false, turn));
        }
    }
    None
}

/// A run in a scenario (the shop's), the character at `kit`'s level (or the last there is) with its
/// arms (a wizard in a robe with a staff), skills, and potions, at full hit points and mana.
pub(super) fn armed(
    content: &Arc<Content>,
    (scenario, seed): (&str, u64),
    side: Side,
    kit: &Kit,
) -> World {
    let wizard = side == Side::Wizard;
    let class = if wizard { "wizard" } else { "warrior" };
    let mut w = rig::start(content, scenario, seed, &format!("human,{class}"));
    // Their stats grow with their levels, whose hit points are of the Toughness they come with: half
    // the points before, half after.
    let (c, player) = (content.clone(), w.player_id());
    let grow = |w: World, points: i32| {
        rig::edit(w, |actors| {
            let mut me = actors.get_mut(&player).expect("the player").edit(&c);
            me.stats = me.stats.raised(|_| points);
        })
    };
    let early = kit.stats / 2;
    w = grow(w, early);
    // Experience is refused while a level's choices are due: each step spends them.
    let level = kit.level.min(content.experience().max_level());
    while w.player_level() < level {
        let xp = u32::from(w.player_level()) * 20;
        rig::act(&mut w, &format!("xp:{xp} levelup:auto"));
    }
    w = grow(w, kit.stats - early);
    let arms: Vec<&str> = match wizard {
        true => vec!["quarterstaff", "robe", "leather_boots"],
        false => kit.arms.to_vec(),
    };
    let mut w = rig::edit(w, |actors| {
        let me = actors.get_mut(&player).expect("the player");
        let mut stacks = Vec::new();
        for item in &arms {
            stacks.extend(c.placed_stacks(item, 1).expect("an item"));
        }
        for (item, count) in [(POTION, 5), ("gem:diamond:flawless", 20)] {
            stacks.extend(
                c.placed_stacks(item, count)
                    .expect("potions, and gems to cast with"),
            );
        }
        let trained = Trained {
            value: kit.skill,
            marks: 0,
        };
        for id in ["long_blades", "sword_and_board"] {
            let skill = c.weapon_skills().id(id).expect("a weapon skill");
            me.weapon_skills.set(skill, trained);
        }
        if wizard {
            let craft = c.skill_id("spellcraft").expect("spellcraft");
            let spell = c.spell_id(kit.spell).expect("the spell");
            me.edit(&c).skills.add(craft, i32::from(kit.skill));
            me.spells.insert(spell, trained);
        }
        let mut edit = me.edit(&c);
        edit.inventory.replace(stacks, Default::default(), &c);
    });
    for (item, slot) in (0..arms.len()).zip(match wizard {
        true => &["main_hand", "body", "feet"][..],
        false => &SLOTS[..],
    }) {
        rig::act(
            &mut w,
            &format!("equip:{slot}:{}", char::from(b'a' + item as u8)),
        );
    }
    rig::edit(w, |actors| {
        let me = actors.get_mut(&player).expect("the player");
        me.hp = me.max_hp();
        me.mana = me.max_mana();
    })
}
