//! Character creation: stats, genders, races, classes, and the
//! horoscope, with adjustments as written in data.

use super::talents::talent_link;
use super::util::word;
use super::util::{Term, anchored, damage_link, link, signed, table_text};
use super::util::{stat_abbrev, stat_name};
use super::weapon_skills;
use ascmearc_core::character::Gender;
use ascmearc_core::content::Content;
use ascmearc_core::content::TalentEffect;
use ascmearc_core::dice::Dice;
use ascmearc_core::object::format_weight;
use ascmearc_core::stats::{self, AVERAGE, PerStat, SCORES, Stat};
use ascmearc_core::talent::VigourEffect;
use ascmearc_core::{burden, combat};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("stats.md", stats),
    ("stat-modifiers.md", stat_modifiers),
    ("stat-uses.md", stat_uses),
    ("potentials.md", potentials),
    ("race-growth.md", growth),
    ("genders.md", genders),
    ("races.md", races),
    ("race-traits.md", race_traits),
    ("classes.md", classes),
    ("class-limits.md", class_limits),
    ("horoscope.md", horoscope),
];

/// The stats in the order the character screen lists them, with their abbreviations.
pub(super) fn stats(_content: &Content) -> String {
    let mut out = String::from("| Stat | Short |\n|---|:---:|\n");
    for stat in Stat::ALL {
        let name = anchored(Term::Stat, &stat_name(stat), &stat_name(stat));
        let _ = writeln!(out, "| {name} | `{}` |", stat_abbrev(stat));
    }
    let _ = writeln!(out, "\nA score of {AVERAGE} is average.");
    out
}

/// Every score's modifier ([`stats::modifier`], D&D 3.5's), scores of one
/// modifier on one row.
pub(super) fn stat_modifiers(_content: &Content) -> String {
    let mut out = String::from("| Score | Modifier |\n|:---:|:---:|\n");
    let mut rows: Vec<(u8, u8, i32)> = Vec::new();
    for score in SCORES {
        let modifier = stats::modifier(i32::from(score));
        match rows.last_mut() {
            Some((_, last, m)) if *m == modifier => *last = score,
            _ => rows.push((score, score, modifier)),
        }
    }
    for (first, last, modifier) in rows {
        let scores = if first == last {
            first.to_string()
        } else {
            format!("{first}–{last}")
        };
        let _ = writeln!(out, "| {scores} | {} |", signed(modifier));
    }
    out
}

/// What each stat feeds, by its modifier and by its score, with the numbers of
/// the rules that read it: the carrying limit's grams a point, the regeneration pace, the shops'
/// Presence share, and the diseases each stat's checks resist.
pub(super) fn stat_uses(content: &Content) -> String {
    let checks = |stat: Stat| {
        let names: Vec<String> = (content.disease_defs().iter())
            .filter(|d| d.check == stat)
            .map(|d| d.name.clone())
            .collect();
        (!names.is_empty()).then(|| format!("checks against {}", names.join(", ")))
    };
    let carry = format!(
        "the carrying limit: {} × (2 × Strength + Toughness), by size ([Burden](burden.md))",
        format_weight(burden::GRAMS_PER_POINT)
    );
    let regen = format!(
        "a hit point back every max({}, {} − {} × Toughness) seconds",
        combat::REGEN_FASTEST,
        combat::REGEN_SLOWEST,
        combat::REGEN_PER_TOUGHNESS
    );
    let presence = content.shops().map(|s| {
        format!(
            "shop prices: {}% in your favour for each point ([Shops](shops.md))",
            s.presence
        )
    });
    #[allow(clippy::type_complexity)]
    let rows: [(Stat, Vec<Option<String>>, Vec<Option<String>>); 6] = [
        (
            Stat::Strength,
            vec![
                Some("to hit and damage up close; damage of throws".into()),
                checks(Stat::Strength),
            ],
            vec![
                Some(carry.clone()),
                Some("a bow's draw: −1 to hit and damage for each point short".into()),
                Some("kicking a door in: 1d(sturdiness) at or below it ([Doors](doors.md))".into()),
                Some("digging: tool power × (Strength + 10) a turn ([Digging](digging.md))".into()),
            ],
        ),
        (
            Stat::Dexterity,
            vec![
                Some("Defence (capped by armour and burden); to hit with shots and throws".into()),
                checks(Stat::Dexterity),
            ],
            vec![],
        ),
        (
            Stat::Toughness,
            vec![
                Some("the hit points each level adds ([Experience](experience.md))".into()),
                checks(Stat::Toughness),
            ],
            vec![
                Some("hit points: Toughness plus race and class".into()),
                Some(regen),
                Some(carry),
            ],
        ),
        (
            Stat::Intelligence,
            vec![
                Some("searching ([Searching](searching.md))".into()),
                checks(Stat::Intelligence),
            ],
            vec![],
        ),
        (
            Stat::Willpower,
            vec![
                Some("noticing hidden things in passing ([Searching](searching.md))".into()),
                checks(Stat::Willpower),
            ],
            vec![],
        ),
        (
            Stat::Presence,
            vec![presence, checks(Stat::Presence)],
            vec![],
        ),
    ];
    let mut out = String::from("| Stat | Its modifier | Its score |\n|---|---|---|\n");
    for (stat, modifier, score) in rows {
        let join = |parts: Vec<Option<String>>| {
            let parts: Vec<String> = parts.into_iter().flatten().collect();
            if parts.is_empty() {
                "-".to_string()
            } else {
                parts.join("; ")
            }
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} |",
            stat_name(stat),
            join(modifier),
            join(score)
        );
    }
    out
}

/// Each race's potentials: the races file's base potential plus
/// the race's adjustment, rolled once at the start of a run, multiplied by the race's
/// `potential_percent` (`RaceDef::potential_of`, the game's own rule); a potential is never below
/// its starting score. A lineage's (the half-elf's) adds its template's `stat` hand-outs, which
/// raise the potential as it is given (`Stats::gift`).
pub(super) fn potentials(content: &Content) -> String {
    let (names, align) = stat_columns();
    let races = content.races();
    let mut out = format!("{}| Race |{names}\n|---|{align}\n", super::util::stat_key());
    let base = races.base_potential;
    for r in &races.list {
        let gifts = lineage_gifts(content, r);
        let cells: String = (r.potential.iter())
            .map(|(stat, v)| {
                let (min, max) = (
                    stats::adjusted(r.potential_of(stat, base, v.min()), gifts[stat]),
                    stats::adjusted(r.potential_of(stat, base, v.max()), gifts[stat]),
                );
                if min == max {
                    format!(" {min} |")
                } else {
                    format!(" {min}–{max} |")
                }
            })
            .collect();
        let _ = writeln!(out, "| {} |{cells}", r.name);
    }
    out
}

/// What a lineage's template hands out to each stat as it is given (its `stat` effects): none
/// for a race.
fn lineage_gifts(content: &Content, race: &ascmearc_core::content::RaceDef) -> PerStat<i32> {
    let mut gifts = PerStat::splat(0);
    let template = (race.lineage.as_ref()).and_then(|l| content.talents().id(&l.template));
    for effect in template.map_or(&[][..], |t| &content.talents().get(t).effects[..]) {
        if let TalentEffect::Vigour(VigourEffect::Stat { stat, value }) = effect {
            gifts[*stat] += value;
        }
    }
    gifts
}

/// How each race grows (`RaceDef::potential_percent`, `marks_percent`, `skill_marks_percent`):
/// what its potentials are multiplied by, and how much a stat's and a skill's training mark
/// counts, one row per race.
pub(super) fn growth(content: &Content) -> String {
    let mut out =
        String::from("| Race | Potentials | Stat marks | Skill marks |\n|---|---|---|---|\n");
    for r in &content.races().list {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} |",
            r.name,
            per_stat_factors(&r.potential_percent),
            per_stat_factors(&r.marks_percent),
            factor(r.skill_marks_percent),
        );
    }
    out
}

/// A percent as a multiplier: `×1.5`, `×2.5`, `×1.25`; `×1` for a plain 100.
fn factor(percent: u16) -> String {
    let whole = percent / 100;
    let rest = format!("{:02}", percent % 100);
    let rest = rest.trim_end_matches('0');
    if rest.is_empty() {
        format!("×{whole}")
    } else {
        format!("×{whole}.{rest}")
    }
}

/// Per-stat percents in short: `×1` when all are plain, `×1.5 all` when all are alike, else the
/// stats that differ from plain grouped by factor, `×2.5 St, Dx, To`.
fn per_stat_factors(percents: &PerStat<u16>) -> String {
    let first = percents[Stat::ALL[0]];
    if percents.iter().all(|(_, p)| p == first) {
        return match first {
            100 => "×1".into(),
            p => format!("{} all", factor(p)),
        };
    }
    let mut seen: Vec<u16> = Vec::new();
    for (_, p) in percents.iter().filter(|&(_, p)| p != 100) {
        if !seen.contains(&p) {
            seen.push(p);
        }
    }
    let groups: Vec<String> = seen
        .into_iter()
        .map(|p| {
            let stats: Vec<String> = (percents.iter())
                .filter(|&(_, q)| q == p)
                .map(|(s, _)| stat_abbrev(s))
                .collect();
            format!("{} {}", factor(p), stats.join(", "))
        })
        .collect();
    format!("{}; else ×1", groups.join("; "))
}

/// What each gender raises.
pub(super) fn genders(_content: &Content) -> String {
    let mut out = String::from("| Gender | Starting stats |\n|---|---|\n");
    for gender in Gender::ALL {
        let raises = match gender {
            Gender::Male => format!("{} +1", stat_name(Stat::Strength)),
            Gender::Female => format!("{} +1", stat_name(Stat::Dexterity)),
            Gender::Other => "+1 to one stat, chosen by fate".to_string(),
        };
        let _ = writeln!(out, "| {} | {raises} |", word(gender.name(), "Bare"));
    }
    out
}

/// A stat adjustment in a table, as written in data: `+2`, `0`, `1d3+1`, and with a minus sign
/// (not a hyphen) `−1`, `−1d2`. Rules, not modifiers.
pub(super) fn adjustment(v: Dice) -> String {
    v.to_string().replace('-', "\u{2212}")
}

/// The stat columns' header: `| St | Dx | …` and its alignment row.
fn stat_columns() -> (String, String) {
    let names: Vec<String> = Stat::ALL
        .iter()
        .map(|s| format!(" {} |", stat_abbrev(s)))
        .collect();
    (names.concat(), ":---:|".repeat(Stat::COUNT))
}

/// One adjustment per stat, as table cells.
fn stat_cells(by: &PerStat<Dice>) -> String {
    by.iter()
        .map(|(_, v)| format!(" {} |", adjustment(v)))
        .collect()
}

/// The races in the order New run offers them: their stat adjustments, vision, and starting
/// age, then what they are (their potentials are [`potentials`]).
pub(super) fn races(content: &Content) -> String {
    // Two tables, the stats and the rest, so neither is too wide to read (#1586).
    let (names, align) = stat_columns();
    let mut out = format!("{}| Race |{names}\n|---|{align}\n", super::util::stat_key());
    // A lineage (the half-elf) is its race with a template: a line of its own below.
    let bodies = || (content.races().list.iter()).filter(|r| r.lineage.is_none());
    for r in bodies() {
        let _ = writeln!(
            out,
            "| {} |{}",
            anchored(Term::Race, &r.id, &r.name),
            stat_cells(&r.stats),
        );
    }
    out.push_str(
        "\n| Race | Vision | Starting age | Hit points | Weapon skills |\n\
         |---|---|---|:---:|---|\n",
    );
    for r in bodies() {
        let vision = content
            .vision(&r.vision)
            .map_or(r.vision.as_str(), |v| &v.name);
        let _ = writeln!(
            out,
            "| {} | {vision} | {}–{} | {} | {} |",
            r.name,
            r.age.start(),
            r.age.end(),
            r.hp,
            weapon_skills::ranks_text(content, &r.weapon_skills),
        );
    }
    out.push('\n');
    for r in &content.races().list {
        let Some(lineage) = &r.lineage else {
            let _ = writeln!(out, "- **{}**: {}", r.name, r.description);
            continue;
        };
        // A lineage's row: what it is, and its starting age (its own).
        let race = content
            .race(&lineage.race)
            .map_or(lineage.race.as_str(), |r| &r.name);
        let template = (content.talents().id(&lineage.template))
            .map(|t| content.talents().get(t))
            .map_or(lineage.template.clone(), |t| {
                talent_link(content, &t.id, &t.name)
            });
        let _ = writeln!(
            out,
            "- **{}**: {} A {} given the {template} template, {}–{} years old at the start.",
            anchored(Term::Race, &r.id, &r.name),
            r.description,
            link(Term::Race, &lineage.race, &race.to_lowercase()),
            r.age.start(),
            r.age.end(),
        );
    }
    out
}

/// The races' gifts and flaws on other rules, by name: natural armour, resistances,
/// light-blindness, disease checks, and rotten food; a race with none of them is left out.
pub(super) fn race_traits(content: &Content) -> String {
    let mut out = String::from(
        "| Race | Natural armour | Resists | Strong light | Disease checks | Rotten food |\n\
         |---|---|---|---|:---:|---|\n",
    );
    let mut races: Vec<_> = content.races().list.iter().collect();
    races.sort_by(|a, b| a.name.cmp(&b.name));
    for r in races {
        let natural = r.natural.as_ref().map(|h| match h.defence {
            0 => format!("Protection {} ({})", h.protection, h.name),
            d => format!("Defence +{d}, Protection {} ({})", h.protection, h.name),
        });
        let resists: Vec<String> = (r.resist.iter())
            .map(|&(kind, percent)| format!("{} {percent} %", damage_link(content, kind)))
            .collect();
        let light = r.light_blind.map(|b| {
            format!(
                "dazzled from brightness {}: sees {} cells, to-hit {}",
                b.glare,
                b.sight,
                signed(b.to_hit)
            )
        });
        let disease = (r.disease_check != 0).then(|| signed(r.disease_check));
        let rotten = r.eats_rotten.then(|| "eaten unharmed".to_string());
        if natural.is_none()
            && resists.is_empty()
            && light.is_none()
            && disease.is_none()
            && rotten.is_none()
        {
            continue;
        }
        let dash = || "—".to_string();
        let resists = if resists.is_empty() {
            dash()
        } else {
            resists.join(", ")
        };
        let _ = writeln!(
            out,
            "| {} | {} | {resists} | {} | {} | {} |",
            r.name,
            natural.unwrap_or_else(dash),
            light.unwrap_or_else(dash),
            disease.unwrap_or_else(dash),
            rotten.unwrap_or_else(dash),
        );
    }
    out
}

/// The races a raced level-table row is given to (#3113), by name in race order ("Half-elf,
/// Duergar"); empty for a row every race gets.
pub(super) fn race_names(content: &Content, races: Option<&[String]>) -> String {
    let Some(races) = races else {
        return String::new();
    };
    (content.races().list.iter())
        .filter(|r| races.contains(&r.id))
        .map(|r| r.name.clone())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The page of class `id`, its level table and its rules (#1540): `class-berserker.md`.
pub(super) fn class_page(id: &str) -> String {
    format!("class-{}.md", id.replace('_', "-"))
}

/// The classes in the wiki's order (fighters, casters, skulkers, everyday folk: #1536): their
/// stat adjustments, then what they are, each linking to its page.
pub(super) fn classes(content: &Content) -> String {
    // Two tables, the stats and the rest, so neither is too wide to read (#1586).
    let (names, align) = stat_columns();
    let mut out = format!(
        "{}| Class |{names}\n|---|{align}\n",
        super::util::stat_key()
    );
    let classes = super::class_guide::ordered(content);
    for c in &classes {
        let _ = writeln!(out, "| {} |{}", c.name, stat_cells(&c.stats));
    }
    out.push_str("\n| Class | Weapon skills | Fighting styles |\n|---|---|---|\n");
    for c in &classes {
        let _ = writeln!(
            out,
            "| {} | {} | {} |",
            c.name,
            weapon_skills::class_ranks(content, c),
            weapon_skills::class_styles(content, c)
        );
    }
    out.push('\n');
    for c in &classes {
        let _ = writeln!(
            out,
            "- **[{}]({})**: {}",
            c.name,
            class_page(&c.id),
            c.description
        );
    }
    out
}

/// Which classes each race may take (#1279): per race, by name, the
/// classes closed to it (`races_not`) and those open only with some genders (`only`); then the
/// classes New run never offers (`hidden`).
pub(super) fn class_limits(content: &Content) -> String {
    let mut races: Vec<_> = content.races().list.iter().collect();
    races.sort_by(|a, b| a.name.cmp(&b.name));
    let mut out = String::from("| Race | Classes closed to them |\n|---|---|\n");
    for r in races {
        let mut closed: Vec<String> = Vec::new();
        for c in content.classes().iter().filter(|c| !c.hidden) {
            if c.races_not.contains(&r.id) {
                closed.push(c.name.clone());
            } else if let Some(only) = c.only.iter().find(|o| o.race == r.id) {
                let genders: Vec<String> = (only.genders.iter())
                    .map(|g| word(g.name(), "bare"))
                    .collect();
                closed.push(format!("{} (unless {})", c.name, genders.join(" or ")));
            }
        }
        closed.sort();
        let closed = if closed.is_empty() {
            "—".to_string()
        } else {
            closed.join(", ")
        };
        let _ = writeln!(
            out,
            "| <a id=\"limits-{}\"></a>{} | {closed} |",
            r.id, r.name
        );
    }
    let mut hidden: Vec<&str> = (content.classes().iter())
        .filter(|c| c.hidden)
        .map(|c| c.name.as_str())
        .collect();
    hidden.sort();
    if !hidden.is_empty() {
        let _ = writeln!(
            out,
            "\nNot offered at character creation for now: {}.",
            hidden.join(", ")
        );
    }
    out
}

/// The horoscope: the animals in the order of the Great Race and the elements, each with its
/// stat adjustments and what it means; then the great cycle, sign by sign, with its years in the
/// great cycle of the showcase's start and the two before it.
pub(super) fn horoscope(content: &Content) -> String {
    let Some(h) = content.horoscope() else {
        return "There is no horoscope.\n".into();
    };
    let (names, align) = stat_columns();
    let mut out = format!(
        "## Animals\n\n{}| | Animal |{names} Those born under it |\n|---:|---|{align}---|\n",
        super::util::stat_key()
    );
    for (i, a) in h.animals.iter().enumerate() {
        let _ = writeln!(
            out,
            "| {} | {} |{} {} |",
            i + 1,
            a.name,
            stat_cells(&a.stats),
            table_text(&a.description)
        );
    }
    let _ = write!(
        out,
        "\n## Elements\n\n| Element |{names} Those born under it |\n|---|{align}---|\n"
    );
    for e in &h.elements {
        let _ = writeln!(
            out,
            "| {} |{} {} |",
            e.name,
            stat_cells(&e.stats),
            table_text(&e.description)
        );
    }
    let cycle = h.great_cycle() as i64;
    let showcase = content
        .scenario("showcase")
        .map_or(1, |s| s.start.year() as i64);
    // The first year of the great cycle the showcase starts in.
    let current = showcase - (showcase - h.anchor_year).rem_euclid(cycle);
    let starts = [current - 2 * cycle, current - cycle, current];
    let _ = write!(
        out,
        "\n## Every sign\n\nEvery sign of the great cycle in order, with its years in the cycles \
         that began in {}, {}, and {}. Add or take away {cycle} years for any other cycle.\n\n\
         | | Sign | Years |\n|---:|---|---|\n",
        starts[0], starts[1], starts[2]
    );
    for i in 0..cycle {
        let sign = h.sign_of_year(current + i);
        let years: Vec<String> = starts.iter().map(|s| (s + i).to_string()).collect();
        let _ = writeln!(
            out,
            "| {} | {} | {} |",
            i + 1,
            h.name(&sign),
            years.join(", ")
        );
    }
    out
}
