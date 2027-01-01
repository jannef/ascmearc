//! What the offence talents do, in the wiki's words (`ascmearc_simulation::talent::OffenceEffect`):
//! one arm a variant, beside the area's enum and sum in
//! `ascmearc-simulation/src/talent/offence.rs`.

use crate::wiki::util::signed;
use ascmearc_simulation::content::{Content, Ref, Role, StatusDef};
use ascmearc_simulation::talent::{OffenceEffect, WayAttacks};

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &OffenceEffect) -> String {
    let percent = |v: i32| format!("{} %", signed(v));
    let status = |id: &Ref<StatusDef>| content.status(id.id()).name.clone();
    match effect.clone() {
        OffenceEffect::MeleeDamage { value } => format!("melee damage {}", signed(value)),
        OffenceEffect::SkillBlows { skills, blows } => {
            let names: Vec<_> = (skills.iter())
                .map(|s| content.weapon_skills().skill(s.id()).name.to_lowercase())
                .collect();
            format!(
                "melee blows with {} do {} {} damage besides",
                names.join(", "),
                blows.dice,
                content.damage_type(blows.kind).name.to_lowercase()
            )
        }
        OffenceEffect::Blows(r) => format!(
            "melee blows do {} {} damage besides, armed or not",
            r.dice,
            content.damage_type(r.kind).name.to_lowercase()
        ),
        OffenceEffect::HarmDealtPercent { value } => format!(
            "all the damage you deal {} %: blows, shots, spells, and what the bleeding and poison \
             you cause do",
            signed(value)
        ),
        OffenceEffect::WedWeapon { kills } => format!(
            "the weapon in your main hand never leaves it: you cannot take it off, swap, throw, \
             drop, sell, or work it, nothing knocks it away, steals, or damages it, and no \
             uncursing frees you; it has +1 to hit and to damage after {} of your own kills, +2 \
             after {}, +3 after {}, and so on",
            kills,
            kills * 3,
            kills * 6
        ),
        OffenceEffect::Ferocity { value } => format!(
            "damage {} with every attack while below a third of your hit points",
            signed(value)
        ),
        OffenceEffect::Threat { value } => {
            format!("threat range {} with every attack", signed(value))
        }
        OffenceEffect::RerollFumble => {
            "a natural 2 on the attack roll is rolled again, once".into()
        }
        OffenceEffect::FreeBlow {
            trigger: ascmearc_simulation::content::FreeBlowTrigger::Gatekeeper,
            one_in: Some(n),
        } => format!(
            "free blow: a hostile that steps up beside you takes one, one time in {n} in the \
             neutral stance, more often the bolder your stance (the stances table)"
        ),
        OffenceEffect::FreeBlow { trigger, .. } => {
            use ascmearc_simulation::content::FreeBlowTrigger as T;
            match trigger {
                T::Cleave => {
                    "free blow: a melee blow that kills gives one at another hostile beside you \
                     (Cleave and Cleaving strike together: on and on, as Great cleave)"
                }
                T::GreatCleave => {
                    "free blow: cleaving goes on while the blows kill (once at each hostile beside \
                     you a turn)"
                }
                T::Riposte => "free blow: a blow that misses you by your Parry gives one back",
                T::Opportunist => "free blow: a hostile that steps away from beside you takes one",
                T::Gatekeeper => "free blow: a hostile that steps up beside you takes one",
                T::Flurry => {
                    "free blow: a melee attack with nothing in hand strikes twice, the second blow \
                     at \u{2212}2 to hit"
                }
            }
            .to_string()
        }
        OffenceEffect::Weapon {
            role,
            skill,
            to_hit,
            damage,
            threat,
            value,
            speed,
            reload,
            ease,
            bash,
            shield,
            crit,
            at_value,
        } => {
            let any_style = skill.is_none() && role == Some(Role::Style);
            let with = match (role, skill) {
                (_, Some(id)) => (content.weapon_skills().id(&id)).map_or(id.clone(), |w| {
                    content.weapon_skills().skill(w).name.clone()
                }),
                (None, None) => "the chosen skill".to_string(),
                (Some(Role::Melee), _) => "every melee weapon skill".to_string(),
                (Some(Role::Launcher), _) => "every missile weapon skill".to_string(),
                (Some(Role::Thrown), _) => "throws".to_string(),
                (Some(Role::Unarmed), _) => "unarmed fighting".to_string(),
                (Some(Role::ShieldBash), _) => "shield bashing".to_string(),
                (Some(Role::Style), _) => "every fighting style".to_string(),
                (Some(Role::Armour), _) => "every armour skill".to_string(),
            };
            let mut gains = Vec::new();
            for (by, what) in [(to_hit, "to hit"), (damage, "damage"), (shield, "Shield")] {
                if by != 0 {
                    gains.push(format!("{what} {}", signed(by)));
                }
            }
            // A style's Shield counts only in the shield styles' grips.
            if shield != 0 && any_style {
                let last = gains.last_mut().expect("the Shield gain");
                last.push_str(" (a shield held with a weapon, or two shields)");
            }
            if threat > 0 {
                gains.push(format!("threat range +{threat}"));
            }
            if crit > 0 {
                gains.push(format!("critical multiplier +{crit} (at most \u{d7}5)"));
            }
            if value > 0 {
                gains.push(format!(
                    "benefits as at {value} more (a skill you hold; past 100 nothing more)"
                ));
            }
            if speed > 0 {
                gains.push(format!("attacks {speed} % cheaper"));
            }
            if reload > 0 {
                gains.push(format!("reloading {reload} % cheaper"));
            }
            if ease > 0 {
                gains.push(format!("both two-weapon penalties eased by {ease}"));
            }
            if bash > 0 {
                gains.push(format!(
                    "a free shield bash's chance +{bash} % where there is one"
                ));
            }
            let at = if at_value > 0 {
                format!(" at {at_value} or more")
            } else {
                String::new()
            };
            format!("{} with {with}{at}", gains.join(", "))
        }
        OffenceEffect::UnarmedDie { sides } => {
            format!(
                "blows with nothing in hand and kicks roll at least 1d{sides} (the \
                 [bare-hand die](weapon-skills.md#what-a-value-gives) if it is bigger)"
            )
        }
        OffenceEffect::UnarmedOnHit {
            status: id,
            chance,
            severity,
        } => format!(
            "a blow with nothing in hand that hits (not a kick) has a {chance} % chance to cause \
             {severity} {} of {}",
            if severity == 1 { "degree" } else { "degrees" },
            status(&id)
        ),
        OffenceEffect::BlowOnHit {
            status: id,
            chance,
            severity,
        } => format!(
            "a melee blow that hits has a {chance} % chance to cause {severity} {} of {}",
            if severity == 1 { "degree" } else { "degrees" },
            status(&id)
        ),
        OffenceEffect::LauncherRange { value, skill: None } => {
            format!("missile weapon range {} cells", signed(value))
        }
        OffenceEffect::LauncherRange {
            value,
            skill: Some(skill),
        } => {
            let table = content.weapon_skills();
            let name = (table.id(&skill)).map_or(skill.clone(), |s| table.skill(s).name.clone());
            format!("range {} cells with launchers of {name}", signed(value))
        }
        OffenceEffect::ThrowRange { value } => format!("throwing range {} cells", signed(value)),
        OffenceEffect::Streak { max, damage_every } => {
            let damage = if damage_every > 0 {
                format!(", and +1 damage for every {damage_every} blows before it")
            } else {
                String::new()
            };
            format!(
                "each melee blow at the creature your last blow was at (this turn or the one \
                 before) +1 to hit per blow before it, to +{max}{damage}; anything else starts \
                 it over"
            )
        }
        OffenceEffect::OffHandDamage { value } => {
            format!("off-hand blows {} damage", signed(value))
        }
        OffenceEffect::BestSkillThreat { value } => format!(
            "attacks with your best weapon skill (the highest value you hold of the melee, \
             unarmed, launcher, and thrown skills; ties all count) threaten a critical {value} \
             lower"
        ),
        OffenceEffect::KickDie { sides, bonus: 0 } => format!(
            "kicks at creatures roll the bigger of 1d{sides} and your \
             [bare-hand die](weapon-skills.md#what-a-value-gives)"
        ),
        OffenceEffect::KickDie { sides, bonus } => format!(
            "kicks at creatures roll the bigger of 1d{sides} and your \
             [bare-hand die](weapon-skills.md#what-a-value-gives), {} damage when your bare-hand \
             die is at least 1d{sides}",
            signed(bonus)
        ),
        OffenceEffect::KickBack => "a kick that hits drives the foe one cell straight back, \
                                   when that cell is walkable, untrapped, unfrozen, and empty"
            .into(),
        OffenceEffect::TwoHandedPrice { value } => {
            format!("blows with a two-handed weapon cost {}", percent(value))
        }
        OffenceEffect::AttackPricePercent { value } => {
            format!("melee attacks cost {}", percent(value))
        }
        OffenceEffect::CriticalStatus { status: id } => format!(
            "a critical you confirm in melee leaves the target {} (one degree)",
            status(&id)
        ),
        OffenceEffect::Grip { status: id } => format!(
            "a creature you hit in melee is {} (it cannot step; beside you, it attacks you \
             instead) until you miss it, strike another, or move; no roll",
            status(&id)
        ),
        OffenceEffect::CriticalConfirm { value } => {
            format!("the roll confirming your criticals {}", signed(value))
        }
        OffenceEffect::AbilityValue { value } => format!(
            "weapon abilities come {value} sooner (their thresholds read your values {} higher)",
            signed(value)
        ),
        OffenceEffect::WeaponEnergyPercent { value } => format!(
            "weapon actives take {}% time (never below half the action's price)",
            signed(value)
        ),
        OffenceEffect::WeaponStamina { value, abilities } => {
            let names: Vec<&str> = (abilities.iter())
                .map(|a| content.weapon_ability(a.id()).name.as_str())
                .collect();
            format!(
                "{} cost {value} stamina less (at least 1)",
                names.join(" and ")
            )
        }
        OffenceEffect::Brace { to_hit, status: id } => format!(
            "Brace's blow {} to hit, and a foe it hits is {} (one degree)",
            signed(to_hit),
            status(&id)
        ),
        OffenceEffect::CriticalPenetration { value } => {
            format!("your confirmed criticals: penetration {}", signed(value))
        }
        OffenceEffect::Penetration { damage, value } => {
            let name = content.damage_type(damage.id()).name.to_lowercase();
            format!(
                "blows that can do {name} damage: penetration {}",
                signed(value)
            )
        }
        OffenceEffect::StatusDamage { status: id, value } => {
            format!(
                "{} damage on hits and spells against a creature {}",
                signed(value),
                status(&id)
            )
        }
        OffenceEffect::SwornFoe { to_hit, damage } => format!(
            "against creatures of the kind chosen (the creature tag; the tags and who carries \
             them: [Sorts of creatures](quests.md#sorts-of-creatures)), to hit {} and damage {}",
            signed(to_hit),
            signed(damage)
        ),
        OffenceEffect::SwornFoes { to_hit, damage } => format!(
            "against every kind of creature you are sworn against (by [Sworn \
             foe](talents-fighting.md#talent-sworn-foe) or Slayer's Oath; once, however many \
             oaths a creature answers), to hit {} and damage {}",
            signed(to_hit),
            signed(damage)
        ),
        OffenceEffect::Way {
            attacks,
            skills,
            objects,
            to_hit,
            damage,
            else_to_hit,
            else_damage,
        } => {
            let table = content.weapon_skills();
            let skill = |id: &String| match table.id(id).map(|s| table.skill(s)) {
                Some(s) if s.role == Role::Style => format!("in the {} style", s.name),
                Some(s) => format!("with {}", s.name),
                None => format!("with {id}"),
            };
            let object = |id: &String| {
                let name = (content.object_id(id))
                    .map_or_else(|| id.clone(), |o| content.object(o).name.clone());
                format!("with a {name}")
            };
            let mut ways: Vec<String> = objects.iter().map(object).collect();
            ways.extend(skills.iter().map(skill));
            // A way of launchers alone is a way of shots.
            let shots = skills.is_empty()
                && objects.iter().all(|id| {
                    (content.object_id(id)).is_some_and(|o| content.object(o).launches.is_some())
                });
            let (these, others) = match attacks {
                WayAttacks::Melee => (
                    "blows",
                    "every other blow (bare hands and shield bashes too; not kicks)",
                ),
                WayAttacks::Missile if shots => ("shots", "every other shot and every throw"),
                WayAttacks::Missile => ("shots and throws", "every other shot and throw"),
                WayAttacks::Spell => (
                    "spells that roll to hit",
                    "every other spell that rolls to hit",
                ),
            };
            let gains = |to_hit: i32, damage: i32| {
                format!("to hit {}, damage {}", signed(to_hit), signed(damage))
            };
            format!(
                "{these} {}: {}; {others}: {}",
                ways.join(" or "),
                gains(to_hit, damage),
                gains(else_to_hit, else_damage)
            )
        }
    }
}
