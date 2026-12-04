//! Surprise and sneak attacks (`data/surprise.toml`): the
//! rules' numbers, Lurk's ambush odds, the sneak multiplier's sources, Stealth's Hide ladder,
//! and what has no vitals. The noticing check's odds are `skills::noticing`, the creatures' craft
//! `creatures::creature_surprise`.

use super::util::{Term, capital, link, percent};
use ascmearc_core::check::ways;
use ascmearc_core::content::{Content, CreatureDef, CreatureId, TalentEffect};
use ascmearc_core::skills::Effect;
use ascmearc_core::stats::Stat;
use ascmearc_core::talent::StealthEffect;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("surprise-rules.md", surprise_rules),
    ("lurk-ambush.md", lurk_ambush),
    ("sneak-sources.md", sneak_sources),
    ("surprise-ladders.md", surprise_ladders),
    ("surprise-vitals.md", no_vitals),
];

/// A skill's benefit of `effect`, with the skill's id and name, if any skill gives it.
fn benefit(
    content: &Content,
    effect: Effect,
) -> Option<(&str, &str, &ascmearc_core::skills::Benefit)> {
    (content.skills().iter()).find_map(|s| {
        (s.benefits.iter())
            .find(|b| b.effect == effect)
            .map(|b| (s.id.as_str(), s.name.as_str(), b))
    })
}

/// The talents with an effect `pick` reads a number from, by name: `Long reach (+3)`.
fn talents_with(content: &Content, pick: impl Fn(&TalentEffect) -> Option<i32>) -> Vec<String> {
    let mut out: Vec<(&str, String)> = Vec::new();
    for (_, def) in content.talents().iter() {
        for n in def.effects.iter().filter_map(&pick) {
            let text = format!(
                "{} ({n:+})",
                super::talents::talent_link(content, &def.id, &def.name)
            );
            out.push((def.name.as_str(), text));
        }
    }
    out.sort_by(|a, b| a.0.cmp(b.0));
    out.into_iter().map(|(_, text)| text).collect()
}

/// The rules' numbers: how much a sneak attack multiplies, how far a missile still
/// sneak-attacks, and how long the player stays aware of a creature and a creature keeps them
/// noticed.
pub(super) fn surprise_rules(content: &Content) -> String {
    let Some(rules) = content.surprise() else {
        return "Nothing is a sneak attack.\n".into();
    };
    let reach = talents_with(content, |e| match e {
        TalentEffect::Stealth(StealthEffect::SneakReach { value }) => Some(*value),
        _ => None,
    });
    let mut out = String::from("| Rule | Number |\n|---|---|\n");
    let _ = writeln!(
        out,
        "| How many times a sneak attack's damage is rolled | {} times, more with the sources \
         below; a critical multiplies it again |",
        rules.multiplier
    );
    let _ = writeln!(
        out,
        "| Against a creature with no vitals | each multiplier {} less, never below ×1 |",
        rules.no_vitals_less
    );
    let mut far = format!("{} cells", rules.missile_reach);
    if !reach.is_empty() {
        let _ = write!(far, "; more with {}", reach.join(", "));
    }
    let _ = writeln!(
        out,
        "| How far a shot, a throw, or an attack spell is still a sneak attack | {far} |"
    );
    if let Some(notice) = rules.notice {
        let _ = writeln!(
            out,
            "| How long you, or a creature, keep in mind one noticed once out of sight | {} \
             turns |",
            notice.memory_turns
        );
    }
    out
}

/// Lurk's ambush (the stealth design §9.4): the chance a creature walking straight up to a
/// waiting thief (Dexterity +1) reaches the cell beside them unnoticed, so takes Lurk's free
/// blow; moving, still, and still with Lurk. Its looks on the way decide it: one a cell from 5
/// cells in the dark (darkvision's reach), 6 in light, to 2 (the step beside comes before its
/// look there). The watcher rolls 2d12 + its Willpower modifier + its Notice, its eyes' threshold
/// taken as normal eyes' 40, from the dice exactly (`check::ways`).
pub(super) fn lurk_ambush(content: &Content) -> String {
    let Some(n) = content.surprise().and_then(|r| r.notice) else {
        return "Nobody hides from anyone.\n".into();
    };
    let lurk: i32 = (content
        .talents()
        .id("lurk")
        .map(|id| content.talents().get(id)))
    .into_iter()
    .flat_map(|def| def.effects.iter())
    .filter_map(|e| match e {
        TalentEffect::Stealth(StealthEffect::Lurk { hide }) => Some(*hide),
        _ => None,
    })
    .sum();
    let hide = |value: u16| -> i32 {
        (content.skills().iter())
            .flat_map(|s| s.benefits.iter())
            .filter(|b| b.effect == Effect::Hide)
            .map(|b| b.at(value))
            .sum()
    };
    let watchers: Vec<(String, i32)> = ["goblin", "orc_warrior", "skeleton"]
        .iter()
        .filter_map(|&id| content.creature_id(id))
        .map(|id| {
            let c = content.creature(id);
            let actor = super::creatures::bare(content, id);
            let modifier =
                actor.effective_stats(content).modifier(Stat::Willpower) + actor.notice(content);
            (link(Term::Creature, &c.id, &capital(&c.name)), modifier)
        })
        .collect();
    let mut out = String::from("| Thief, the room |");
    for (name, _) in &watchers {
        let _ = write!(out, " {name}: moving / still / Lurk |");
    }
    out.push_str("\n|---|");
    out.push_str(&":---:|".repeat(watchers.len()));
    out.push('\n');
    // Each row: its name, the thief's Stealth, the light on their cell.
    let rows: [(&str, u16, i32); 6] = [
        ("Level 1 (Stealth 17), dark", 17, 0),
        ("Level 1, dim (50)", 17, 50),
        ("Level 1, lit (100)", 17, 100),
        ("Stealth 100, dark", 100, 0),
        ("Stealth 100, lit", 100, 100),
        ("Stealth 200, lit", 200, 100),
    ];
    for (name, stealth, light) in rows {
        let farthest = if light == 0 { 5 } else { 6 };
        let _ = write!(out, "| {name} |");
        for &(_, watcher) in &watchers {
            let arrives = |more: i32| {
                let missed: f64 = (2..=farthest)
                    .map(|cells| {
                        let needed = n.base
                            + 1
                            + hide(stealth)
                            + n.distance(cells, false)
                            + n.light(light, 40, false)
                            + more;
                        f64::from(144 - ways(watcher, needed)) / 144.0
                    })
                    .product();
                percent(missed * 100.0)
            };
            let _ = write!(
                out,
                " {} / {} / {} |",
                arrives(0),
                arrives(n.still),
                arrives(n.still + lurk)
            );
        }
        out.push('\n');
    }
    out
}

/// What raises the sneak multiplier, from data: everyone's start, each weapon skill's `sneak`
/// from each value it steps at (one row a step), each talent's (and profane gift's)
/// `sneak_step` by name, and each creature's own `sneak` by name.
pub(super) fn sneak_sources(content: &Content) -> String {
    let Some(rules) = content.surprise() else {
        return "Nothing is a sneak attack.\n".into();
    };
    let mut out = String::from("| Source | Multiplier |\n|---|---:|\n");
    let _ = writeln!(out, "| Everyone | ×{} |", rules.multiplier);
    let skills = content.weapon_skills();
    for (id, def) in skills.ids() {
        let mut had = 0;
        // Every value, so a step off the tens (a pair in data) has its row too.
        for value in 1..=ascmearc_core::skills::MAX_VALUE {
            let step = skills.benefit(id, value).sneak;
            // Each row is one step, as the talents' are: daggers +1 at 30 and +1 more at 80.
            if step > had {
                let name = link(Term::WeaponSkill, &def.id, &def.name);
                let _ = writeln!(
                    out,
                    "| {name} from {value} (attacks with the skill) | +{} |",
                    step - had
                );
            }
            had = step;
        }
    }
    let mut rows: Vec<(&str, String)> = Vec::new();
    for (_, def) in content.talents().iter() {
        for effect in &def.effects {
            if let TalentEffect::Stealth(StealthEffect::SneakStep { value }) = effect {
                let name = super::talents::talent_link(content, &def.id, &def.name);
                rows.push((def.name.as_str(), format!("| {name} | +{value} |")));
            }
        }
    }
    rows.sort_by(|a, b| a.0.cmp(b.0));
    for (_, row) in rows {
        let _ = writeln!(out, "{row}");
    }
    // The creatures' own steps, by name.
    for (_, c) in super::order::creatures(content) {
        if c.sneak > 0 {
            let name = link(Term::Creature, &c.id, &capital(&c.name));
            let _ = writeln!(out, "| {name} (a creature) | +{} |", c.sneak);
        }
    }
    out
}

/// The skill values the ladders show.
const LADDER_VALUES: [u16; 13] = [1, 10, 25, 50, 75, 100, 125, 150, 175, 200, 250, 300, 400];

/// What Stealth and Listen give by value: Hide on the noticing check, Quiet and Listen on the
/// hearing check.
pub(super) fn surprise_ladders(content: &Content) -> String {
    let columns: Vec<_> = [
        (Effect::Hide, "Hide"),
        (Effect::Quiet, "Quiet"),
        (Effect::Listen, "Listen"),
    ]
    .into_iter()
    .filter_map(|(e, what)| benefit(content, e).map(|b| (what, b)))
    .collect();
    if columns.is_empty() {
        return "No skill helps you stay unnoticed or unheard.\n".into();
    }
    let mut out = String::from("| Value |");
    for (what, (id, name, _)) in &columns {
        let _ = write!(out, " {}: {what} |", link(Term::Skill, id, name));
    }
    out.push_str("\n|---:|");
    out.push_str(&":---:|".repeat(columns.len()));
    out.push('\n');
    for value in LADDER_VALUES {
        let _ = write!(out, "| {value} |");
        for (_, (_, _, b)) in &columns {
            let cell = match b.at(value) {
                0 => "—".to_string(),
                n => format!("+{n}"),
            };
            let _ = write!(out, " {cell} |");
        }
        out.push('\n');
    }
    out
}

/// Every creature with no vitals to find, by name, and why (incorporeal, `vitals = false`, a
/// `no_vitals` tag); then the animated objects, all of them.
pub(super) fn no_vitals(content: &Content) -> String {
    let Some(rules) = content.surprise() else {
        return "Everything has vitals.\n".into();
    };
    let mut out = String::from("| Creature | Why |\n|---|---|\n");
    let listed: Vec<(CreatureId, &CreatureDef)> = (super::order::creatures(content).into_iter())
        .filter(|(_, c)| c.id != "player" && c.animated.is_none())
        .collect();
    for (id, c) in listed {
        if content.has_vitals(id) {
            continue;
        }
        let why = if c.incorporeal.is_some() {
            "incorporeal".to_string()
        } else if !c.vitals {
            "none of its own".to_string()
        } else {
            let tags: Vec<String> = (rules.no_vitals.iter())
                .filter(|t| content.has_tag(id, t))
                .map(|t| format!("`{t}`"))
                .collect();
            tags.join(", ")
        };
        let _ = writeln!(
            out,
            "| {} | {why} |",
            link(Term::Creature, &c.id, &super::util::capital(&c.name))
        );
    }
    out.push_str("| every [animated object](animated.md) | made, not born |\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ladders_and_rules_read_the_data() {
        let content = ascmearc_assets::content().expect("content");
        let ladders = surprise_ladders(&content);
        assert!(ladders.contains("| 100 | +16 |"), "{ladders}");
        let sources = sneak_sources(&content);
        assert!(sources.contains("| Everyone | ×2 |"), "{sources}");
        assert!(
            sources.contains("Ambusher](") && sources.contains(" | +1 |"),
            "{sources}"
        );
        let vitals = no_vitals(&content);
        assert!(vitals.contains("incorporeal"), "{vitals}");
        assert!(vitals.contains("`skeleton`"), "{vitals}");
        let rules = surprise_rules(&content);
        assert!(rules.contains("| 20 turns |"), "{rules}");
    }

    #[test]
    fn lurks_ambush_table_is_the_designs_from_the_dice() {
        // The stealth design §9.4: a goblin walking up to a waiting level-1 thief in the dark
        // arrives unnoticed 69 % / 85 % / 99 % of the time (moving, still, Lurk).
        let content = ascmearc_assets::content().expect("content");
        let table = lurk_ambush(&content);
        let row = (table.lines())
            .find(|l| l.starts_with("| Level 1 (Stealth 17), dark |"))
            .expect("the row");
        let goblin = row.split(" |").nth(1).expect("the goblin's cell");
        let rounded: Vec<i64> = (goblin.split(" / "))
            .map(|p| {
                p.trim()
                    .trim_end_matches('%')
                    .parse::<f64>()
                    .expect("a percent")
            })
            .map(|p| p.round() as i64)
            .collect();
        assert_eq!(rounded, [69, 85, 99], "{table}");
    }
}
