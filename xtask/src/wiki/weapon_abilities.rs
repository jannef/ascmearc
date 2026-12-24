//! The weapon abilities tables (the combat
//! progression design §4, §6), from `data/weapon_abilities/`: what each value teaches, the weapon
//! skills' on the Weapon skills page, the styles' on the Fighting styles page, and the caster
//! styles' on the Schools and caster styles page (`schools.rs`), with the value, the kind,
//! the trigger, exactly what it does, and its costs (a triggered ability has none).

use super::util::{Term, anchored, link, table_text};
use super::weapon_skills::is_caster_style;
use ascmearc_simulation::action::AttackKind;
use ascmearc_simulation::content::{
    ActiveAim, Content, ExtraDice, FreeBlowKind, On, PowerDef, PowerDoes, Role, Trigger, Ways,
    WeaponAbility, WeaponDoes, WeaponSkillId, WeaponSkillTable,
};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("caster-style-abilities.md", caster_style_abilities),
    ("weapon-abilities.md", weapon_abilities),
    ("style-abilities.md", style_abilities),
];

/// Whose abilities a table lists.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Taught {
    Weapons,
    Styles,
    CasterStyles,
}

impl Taught {
    fn of(skills: &WeaponSkillTable, id: WeaponSkillId) -> Self {
        match skills.skill(id).role {
            Role::Style if is_caster_style(skills, id) => Taught::CasterStyles,
            Role::Style => Taught::Styles,
            _ => Taught::Weapons,
        }
    }
}

/// The weapon skills' abilities.
pub(super) fn weapon_abilities(content: &Content) -> String {
    table(content, Taught::Weapons)
}

/// The fighting styles' abilities but the caster styles'.
pub(super) fn style_abilities(content: &Content) -> String {
    table(content, Taught::Styles)
}

/// The caster styles' abilities (on the schools page).
pub(super) fn caster_style_abilities(content: &Content) -> String {
    table(content, Taught::CasterStyles)
}

/// The abilities of the weapon skills, the styles, or the caster styles (`taught`),
/// by their first skill in file order, then value, then name.
pub(super) fn table(content: &Content, taught: Taught) -> String {
    let skills = content.weapon_skills();
    let mut rows: Vec<(WeaponSkillId, u16, &WeaponAbility)> = (content.weapon_abilities().iter())
        .filter(|a| (a.skills.first()).is_some_and(|&s| Taught::of(skills, s) == taught))
        .map(|a| (a.skills[0], a.value, a))
        .collect();
    rows.sort_by(|a, b| (a.0, a.1, &a.2.name).cmp(&(b.0, b.1, &b.2.name)));
    let mut out = String::from(
        "| Ability | Taught by | Value | Kind | Fires on | What it does | Stamina | Time |\n\
         |---|---|---:|---|---|---|---:|---|\n",
    );
    let (term, skill_term) = match taught {
        Taught::Weapons => (Term::WeaponAbility, Term::WeaponSkill),
        Taught::Styles => (Term::StyleAbility, Term::Style),
        Taught::CasterStyles => (Term::CasterStyleAbility, Term::CasterStyle),
    };
    for (_, value, a) in rows {
        let taught: Vec<String> = (a.skills.iter())
            .map(|&s| skills.skill(s))
            .map(|s| link(skill_term, &s.id, &s.name))
            .collect();
        let name = anchored(term, &a.id, &a.name);
        if let Some(active) = a.active {
            let aim = match active.aim {
                ActiveAim::Nothing => "used (aimed at nothing)",
                ActiveAim::Direction => "used (aimed in a direction)",
                ActiveAim::Cell => "used (aimed at a cell)",
            };
            let action = match active.action.id() {
                "melee" => "a blow",
                "shoot" => "a shot",
                "wait" => "a wait",
                other => other,
            };
            let _ = writeln!(
                out,
                "| {name} | {} | {value} | active | {aim} | {} | {} | {}% of {action} |",
                taught.join(", "),
                table_text(&does(content, a)),
                active.stamina,
                active.percent,
            );
            continue;
        }
        let fires = match a.effect {
            WeaponDoes::Power(p) => power_fires(&p),
            switch => switch_trigger(switch),
        };
        let _ = writeln!(
            out,
            "| {name} | {} | {value} | triggered | {} | {} | — | none (free and instant) |",
            taught.join(", "),
            table_text(&fires),
            table_text(&does(content, a)),
        );
    }
    out
}

/// When a switch's free blow (or parry) comes, in words.
fn switch_trigger(effect: WeaponDoes) -> String {
    match effect {
        WeaponDoes::FreeBlow(kind) => match kind {
            FreeBlowKind::Riposte => "a melee attack on you misses by your Parry",
            FreeBlowKind::Cleave => "a blow of your melee attack kills",
            FreeBlowKind::GreatCleave => {
                "a blow of your melee attack kills, and again while they kill"
            }
            FreeBlowKind::Opportunist => "a hostile steps away from beside you",
            FreeBlowKind::Gatekeeper => "a hostile steps up beside you",
            FreeBlowKind::Flurry => "your melee attack with nothing in hand",
        },
        WeaponDoes::ParryMissiles => "always (a shot or a throw at you)",
        _ => "",
    }
    .into()
}

/// When a power of the data works, in what kinds of attack, and how often.
fn power_fires(p: &PowerDef) -> String {
    let when: Vec<&str> = p.when.iter().map(Trigger::describe).collect();
    let mut fires = when.join("; or ");
    if p.how != Ways::ANY {
        let kinds = [
            (AttackKind::Melee, "blows"),
            (AttackKind::Ranged, "shots"),
            (AttackKind::Thrown, "throws"),
            (AttackKind::Spell, "spells"),
        ];
        let how: Vec<&str> = (kinds.into_iter())
            .filter(|&(kind, _)| p.how.meets(Ways::of(kind)))
            .map(|(_, name)| name)
            .collect();
        let _ = write!(fires, " (only for {})", how.join(" and "));
    }
    if p.chance < 100 {
        let _ = write!(fires, ", {}% of the time", p.chance);
    }
    fires
}

/// A power of the data whole: when it works, how often, and what it does.
pub(super) fn written_power(content: &Content, p: &PowerDef) -> String {
    format!("when {}: {}", power_fires(p), power_does(content, p))
}

/// What a power of the data does, exactly.
fn power_does(content: &Content, p: &PowerDef) -> String {
    let defending = p.when.iter().any(Trigger::defending);
    match p.effect {
        PowerDoes::Status {
            status,
            severity,
            turns,
            on,
        } => {
            let name = &content.status(status).name;
            let whom = match on {
                On::Target if defending => "your attacker",
                On::Target => "the one you struck",
                On::Own => "you",
            };
            let degrees = match turns {
                Some(dice) => format!("{dice} degrees (one roll)"),
                None if severity == 1 => "1 degree".into(),
                None => format!("{severity} degrees"),
            };
            format!("{name} on {whom}, {degrees}")
        }
        PowerDoes::ExtraDamage { dice, kind } => {
            let dice = match dice {
                ExtraDice::MainHand => "the main hand's damage dice".to_string(),
                ExtraDice::OffHand => "the off hand's damage dice".to_string(),
                ExtraDice::Fixed(d) => d.to_string(),
            };
            let kind = kind.map_or_else(
                || "of the blow's kind".to_string(),
                |k| format!("of {}", content.damage_type(k).name.to_lowercase()),
            );
            format!(
                "{dice} rolled once more (no bonus) on the target, {kind}: resistances count, \
                 Protection does not"
            )
        }
        PowerDoes::FreeShot {} => {
            "a free shot with your missile weapon and the ammunition you have \
                                 ready, else a free throw of what you have ready to throw; nothing \
                                 without"
                .into()
        }
        PowerDoes::Resource {
            resource,
            amount,
            critical,
        } => {
            let name = content.resource(resource).name.to_lowercase();
            let critical = critical.map_or_else(String::new, |n| format!(", {n} for a critical"));
            format!("{amount} {name}{critical}, up to your most")
        }
        PowerDoes::Spell {
            spell,
            length,
            damage,
        } => {
            let def = content.spell(spell);
            let kind = (def.damage_type).map_or(String::new(), |k| {
                format!(" {}", content.damage_type(k).name.to_lowercase())
            });
            let whom = if defending {
                "your attacker, if they are beside you"
            } else {
                "the one you struck at"
            };
            format!(
                "a free {} at {whom} ({length} cells long, {damage}{kind} damage, whatever your \
                 own magic)",
                def.name
            )
        }
        PowerDoes::Disarm { difficulty } => format!(
            "the weapon in the player's main hand is knocked onto a cell beside them, unless a \
             Dexterity check against {difficulty} holds it"
        ),
        PowerDoes::ReflectSpell { per_turn } => {
            let times = if per_turn == 1 {
                "once".to_string()
            } else {
                format!("{per_turn} times")
            };
            format!(
                "the spell is cast back at its caster from your cell, as they cast it (their \
                 ladders, cap, and to-hit), rolling its own attack against their Defence; \
                 it costs them no more mana and you nothing; at most {times} a turn of yours, and \
                 a spell turned back is never turned back again. Bursts, cones, lines, and hexes \
                 roll no attack and are never turned back, nor a spell that missed you by your \
                 Parry or Dexterity"
            )
        }
    }
}

/// What ability `a`'s effect does, exactly.
fn does(content: &Content, a: &WeaponAbility) -> String {
    match a.effect {
        WeaponDoes::FreeBlow(kind) => {
            let flurry = format!(
                "a second blow of your bare hands at the same foe, at {:+} to hit, as the \
                 Flurry talent's (it costs no stamina of its own)",
                content.tuning().flurry.to_hit
            );
            let what = match kind {
                FreeBlowKind::Riposte => "a free blow back at the attacker once its attack is over",
                FreeBlowKind::Cleave => "a free blow at the next hostile beside you, clockwise",
                FreeBlowKind::GreatCleave => {
                    "a free blow at the next hostile beside you, clockwise, as long as they kill"
                }
                FreeBlowKind::Opportunist => "a free blow at it as it turns to go",
                FreeBlowKind::Gatekeeper => {
                    "a free blow at it as it comes (Brace of steel makes it surer, and a hit \
                     staggers: see Talents)"
                }
                FreeBlowKind::Flurry => &flurry,
            };
            format!("{what}; a free blow brings none of its own")
        }
        WeaponDoes::Power(p) => power_does(content, &p),
        WeaponDoes::ParryMissiles => {
            "your Parry counts against shots and throws too (without it, Parry counts against \
             blows only)"
                .into()
        }
        WeaponDoes::ReachBlow { reach } => format!(
            "a blow at the first foe within {reach} cells along the direction, every cell before \
             it empty and passable (a closed door blocks; no trap is sprung); a foe beyond the \
             first cell brings no free blows"
        ),
        WeaponDoes::SureCritical => {
            "a blow that is a critical if it hits, with no confirmation roll".into()
        }
        WeaponDoes::IgnoreDefence { categories } => {
            let names: Vec<&str> = categories.iter().map(|c| c.name()).collect();
            format!(
                "a blow rolled against the foe's Defence without its {} bonuses",
                names.join(" and ")
            )
        }
        WeaponDoes::IgnoreProtection => {
            "Protection soaks none of it (the profile's penetration is above any Protection)".into()
        }
        WeaponDoes::Sweep { to_hit } => format!(
            "a blow at every hostile beside you, clockwise from the north (or the direction \
             given), each at {to_hit:+} to hit and with the free blows the end of an attack \
             brings; with a weapon in each hand the main and off hand take turns"
        ),
        WeaponDoes::PierceShot => {
            "a shot that, when it hits, flies on along its line to the next one there, which it \
             attacks as a missed shot would (once)"
                .into()
        }
        WeaponDoes::Volley { shots } => format!(
            "{shots} shots at the cell, one after another, for the time and stamina of one use; \
             it stops early when you run out of ammunition"
        ),
        WeaponDoes::Knockback {
            cells,
            bash,
            status,
            slam,
            kind,
        } => {
            let blow = if bash { "a shield bash" } else { "a blow" };
            let cells = if cells == 1 {
                "1 cell".to_string()
            } else {
                format!("up to {cells} cells, one at a time,")
            };
            let slam = slam.map_or_else(String::new, |dice| {
                let kind = kind.map_or_else(
                    || "of the blow's kind".to_string(),
                    |k| format!("of {}", content.damage_type(k).name.to_lowercase()),
                );
                format!(
                    "; stopped short by something solid or another (a wall, a closed door, \
                     furniture; deep water, lava, or open air only stop it, unhurt), it takes \
                     {dice} for every cell it did not travel (doubled on a critical), {kind}: \
                     resistances count, Protection does not"
                )
            });
            let then = status.map_or_else(String::new, |s| {
                format!(
                    "; moved or slammed, it is then {} (1 degree)",
                    content.status(s).name
                )
            });
            format!(
                "{blow}; a foe it hits is driven back {cells} while the next cell is free \
                 (walkable, no trap, no ice, nobody there); one planted or rooted is not moved\
                 {slam}{then}; the blow lands all the same"
            )
        }
        WeaponDoes::Buff { status, severity } => {
            let def = content.status(status);
            format!("{} on you, {severity} degrees", def.name)
        }
        WeaponDoes::DoubleDice { to_hit } => format!(
            "a blow at {to_hit:+} to hit whose damage dice are rolled twice (its bonus and riders \
             once; it is no critical)"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_simulation::content::{StatusId, Triggers};

    #[test]
    fn a_power_says_its_kinds_of_attack_and_its_chance() {
        let power = PowerDef {
            id: ascmearc_simulation::ident::Ident::new("x"),
            when: Triggers(1 << Trigger::Struck as u32),
            how: Ways::MISSILE,
            chance: 30,
            effect: PowerDoes::Status {
                status: StatusId(0),
                severity: 1,
                turns: None,
                on: On::Own,
            },
        };
        assert_eq!(
            power_fires(&power),
            "you are hit (only for shots and throws), 30% of the time"
        );
    }
}
