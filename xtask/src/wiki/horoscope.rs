//! The birth signs' gifts: what each animal, element, and lucky day gives,
//! with the exact rules the game says only in words, and how likely a lucky day is by race.

use super::talents::{effects_text, needs_text, talent_link};
use super::util::{Term, anchored, signed, table_text};
use ascmearc_core::character::BirthDate;
use ascmearc_core::content::{Content, Horoscope, Need, TalentDef};
use ascmearc_core::time::{DAYS_PER_MONTH, MONTHS_PER_YEAR};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("horoscope-animals.md", animals),
    ("horoscope-elements.md", elements),
    ("horoscope-flavour.md", flavour),
    ("horoscope-seasons.md", seasons),
    ("horoscope-lucky.md", lucky),
    ("horoscope-talents.md", talents),
];

/// Where a gift of the stars is defined on the horoscope page (#1554): the first of the
/// animals' gifts, the elements', the picks, and the lucky days' that holds it. Its name is
/// anchored there; the others link to it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Home {
    Animal,
    Element,
    Pick,
    Lucky,
}

fn home(content: &Content, id: &str) -> Option<Home> {
    let h = content.horoscope()?;
    let has = |grants: &[String]| grants.iter().any(|g| g == id);
    if h.animals.iter().any(|a| has(&a.grants)) {
        Some(Home::Animal)
    } else if h.elements.iter().any(|e| has(&e.grants)) {
        Some(Home::Element)
    } else if (content.talents().id(id)).is_some_and(|t| !content.talents().get(t).granted) {
        Some(Home::Pick)
    } else if h.lucky.iter().any(|l| has(&l.grants)) {
        Some(Home::Lucky)
    } else {
        None
    }
}

/// A gift's name: anchored where it is defined, in the first row of that table that holds it
/// (two animals may share a gift: the Manticore's and the Barghest's Little loved, #2588), else
/// a link to it. `anchored_ids` keeps the ids the table has anchored so far.
fn gift_name(
    content: &Content,
    def: &TalentDef,
    table: Home,
    anchored_ids: &mut BTreeSet<String>,
) -> String {
    if home(content, &def.id) == Some(table) && anchored_ids.insert(def.id.clone()) {
        anchored(Term::Talent, &def.id, &def.name)
    } else {
        talent_link(content, &def.id, &def.name)
    }
}

/// The gifts of `grants` (talent ids), one a line in a cell: "**Brisk**: speed +5 %", a flaw
/// marked; "—" for none.
fn gifts(
    content: &Content,
    grants: &[String],
    table: Home,
    anchored_ids: &mut BTreeSet<String>,
) -> String {
    let book = content.talents();
    let parts: Vec<String> = (grants.iter())
        .filter_map(|id| book.id(id).map(|t| book.get(t)))
        .map(|def| {
            let flaw = if def.flaw { " (flaw)" } else { "" };
            let name = gift_name(content, def, table, anchored_ids);
            format!("**{name}**{flaw}: {}", effects_text(content, def))
        })
        .collect();
    if parts.is_empty() {
        "—".into()
    } else {
        parts.join("<br>")
    }
}

/// Every animal with its gifts and flaw, the rules exact, and its nudge to the starting
/// alignment score (#272).
pub(super) fn animals(content: &Content) -> String {
    let Some(h) = content.horoscope() else {
        return "There is no horoscope.\n".into();
    };
    let mut out = String::from("| | Animal | Gifts and flaw | Alignment |\n|---:|---|---|---:|\n");
    let mut anchored_ids = BTreeSet::new();
    for (i, a) in h.animals.iter().enumerate() {
        let nudge = if a.alignment == 0 {
            "0".into()
        } else {
            signed(a.alignment)
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {nudge} |",
            i + 1,
            a.name,
            gifts(content, &a.grants, Home::Animal, &mut anchored_ids)
        );
    }
    out
}

/// Every element with its gifts, the rules exact.
pub(super) fn elements(content: &Content) -> String {
    let Some(h) = content.horoscope() else {
        return "There is no horoscope.\n".into();
    };
    let mut out = String::from("| Element | Gifts |\n|---|---|\n");
    let mut anchored_ids = BTreeSet::new();
    for e in &h.elements {
        let _ = writeln!(
            out,
            "| {} | {} |",
            e.name,
            gifts(content, &e.grants, Home::Element, &mut anchored_ids)
        );
    }
    out
}

/// The sign-limited picks of the Stars tree (talents a level-up or creation may pick, only
/// for those born under their sign): by sign, the animals in the order of the Great Race and
/// then the elements in theirs, with what each needs besides and its rule exact.
pub(super) fn talents(content: &Content) -> String {
    let Some(h) = content.horoscope() else {
        return "There is no horoscope.\n".into();
    };
    let book = content.talents();
    let Some(stars) = book.tree_id("stars") else {
        return "There is no Stars tree.\n".into();
    };
    // The sign a pick asks for, as a sort key (the animals first) and a name.
    let sign = |def: &TalentDef| -> Option<(usize, String)> {
        def.needs.iter().find_map(|need| match need {
            Need::Animal(id) => {
                (h.animals.iter().position(|a| a.id == id)).map(|i| (i, h.animals[i].name.clone()))
            }
            Need::Element(id) => (h.elements.iter().position(|e| e.id == id))
                .map(|i| (h.animals.len() + i, format!("{}-born", h.elements[i].name))),
            _ => None,
        })
    };
    let mut rows: Vec<((usize, String), &TalentDef)> = (book.of_tree(stars))
        .map(|(_, def)| def)
        .filter(|def| !def.granted)
        .filter_map(|def| sign(def).map(|s| (s, def)))
        .collect();
    rows.sort_by(|a, b| (a.0.0, &a.1.name).cmp(&(b.0.0, &b.1.name)));
    if rows.is_empty() {
        return "No sign has a pick yet.\n".into();
    }
    let mut out = String::from("| Sign | Pick | Needs | Effect |\n|---|---|---|---|\n");
    let mut anchored_ids = BTreeSet::new();
    for ((_, name), def) in rows {
        let _ = writeln!(
            out,
            "| {name} | {} | {} | {} |",
            gift_name(content, def, Home::Pick, &mut anchored_ids),
            needs_text(content, def),
            effects_text(content, def)
        );
    }
    out
}

/// The calendar and moon flavour (`[flavour]`, #273): the birthday's healing, the birth month's
/// cooldowns, and the full moon's reaches, exactly.
pub(super) fn flavour(content: &Content) -> String {
    let Some(f) = content.flavour() else {
        return "Neither the calendar nor the moons touch the gifts.\n".into();
    };
    let light = |name: &str| {
        content
            .light_id(name)
            .map(|id| content.light(id).radius)
            .unwrap_or(0)
    };
    let mut out = String::from("| When | What changes |\n|---|---|\n");
    let _ = writeln!(
        out,
        "| Your birthday (its month and day, midnight to midnight) | hit points come back at {} % \
         of the pace (all your other healing modifiers apply first); at its dawn, or if a run \
         begins on it, you are told \"It is your birthday.\" |",
        f.birthday_healing
    );
    let _ = writeln!(
        out,
        "| Using a birth sign's active in your birth month | its cooldown (Graceless, Spent-eyed, \
         Burnt out, Drained after Fire breath, Hoarse) lasts {} % as long, rounded up to the \
         second; Ashen is no cooldown and is untouched |",
        f.birth_month_cooldown
    );
    let parts = ascmearc_core::content::PHASE_ONE / ascmearc_core::content::FULL_MOON_WITHIN;
    let example = (content.moons().first())
        .map(|m| {
            format!(
                ": {} hours each way for the {}, a cycle of {} days",
                m.period_days * 24 / parts,
                m.name,
                m.period_days
            )
        })
        .unwrap_or_default();
    let moon = format!(
        "| A full moon up (within 1/{parts} of its cycle of full, either side{example}; above the \
         horizon; the sun down; anywhere, underground and under clouds too) | Hound's nose \
         smells, the Transfixing stare reaches, and Eyes of the heights sees at night {} {} \
         farther",
        f.full_moon_reach,
        if f.full_moon_reach == 1 {
            "cell"
        } else {
            "cells"
        }
    );
    let inner = (f.full_moon_light)
        .map(|id| {
            format!(
                "; Inner light shines to radius {} (from {})",
                content.light(id).radius,
                light("ember")
            )
        })
        .unwrap_or_default();
    let _ = writeln!(out, "{moon}{inner} |");
    out
}

/// The elements' seasons (`[flavour] seasons`, #1732): each element's months, and how much
/// stronger its first gift is in them, exactly.
pub(super) fn seasons(content: &Content) -> String {
    let (Some(h), Some(f)) = (content.horoscope(), content.flavour()) else {
        return "The elements have no seasons.\n".into();
    };
    if f.seasons.is_empty() {
        return "The elements have no seasons.\n".into();
    }
    let book = content.talents();
    let calendar = content.calendar();
    let mut out = String::from("| Element | Season | Gift | In its season |\n|---|---|---|---|\n");
    for e in &h.elements {
        let Some(season) = f.seasons.get(&e.id) else {
            continue;
        };
        let months = match (season.from, season.to) {
            (from, to) if from == to => calendar.month(from).to_string(),
            (from, to) => format!("{} to {}", calendar.month(from), calendar.month(to)),
        };
        let Some(def) = (e.grants.first())
            .and_then(|id| book.id(id))
            .map(|t| book.get(t))
        else {
            continue;
        };
        let _ = writeln!(
            out,
            "| {} | {months} | {} | {} |",
            e.name,
            talent_link(content, &def.id, &def.name),
            in_season(content, def, season.more)
        );
    }
    out
}

/// What `more` adds to first gift `def` in its season, in the gift's own unit.
fn in_season(content: &Content, def: &TalentDef, more: i32) -> String {
    use ascmearc_core::content::TalentEffect;
    use ascmearc_core::dice::Dice;
    use ascmearc_core::talent::SignEffect;
    let hotter = |damage: Dice| {
        let die = Dice::of(more.unsigned_abs(), damage.sides());
        format!("{} instead of {damage}", damage.and(die))
    };
    match def.id.as_str() {
        "supple" => format!("Dodge {} more", signed(more)),
        "stone_hide" => format!("Protection {} more", signed(more)),
        "keen_edge" => format!("threat {} more", signed(more)),
        "always_a_way" => format!(
            "secret doors and hidden traps {more} easier still to find (searching and in \
             passing)"
        ),
        "blaze" => {
            let own = (def.effects.iter()).find_map(|e| match e {
                TalentEffect::Sign(SignEffect::Blaze { damage, .. }) => Some(*damage),
                _ => None,
            });
            let book = content.talents();
            let wildfire = (book.iter()).find_map(|(_, t)| {
                t.effects.iter().find_map(|e| match e {
                    TalentEffect::Sign(SignEffect::Wildfire { damage, .. }) => {
                        Some((t.name.clone(), *damage))
                    }
                    _ => None,
                })
            });
            let mut text = format!(
                "{more} more {} of damage",
                if more == 1 { "die" } else { "dice" }
            );
            if let Some(own) = own {
                let _ = write!(text, ": {}", hotter(own));
            }
            if let Some((name, damage)) = wildfire {
                let _ = write!(text, "; with {name}, {}", hotter(damage));
            }
            text
        }
        _ => "no change".into(),
    }
}

/// The years of the sign `animal`–`element` in the great cycle that holds `year` and the one
/// before it.
fn years_of(h: &Horoscope, animal: &str, element: &str, year: i64) -> Vec<i64> {
    let cycle = h.great_cycle() as i64;
    let current = year - (year - h.anchor_year).rem_euclid(cycle);
    ((current - cycle)..(current + cycle))
        .filter(|&y| {
            let sign = h.sign_of_year(y);
            sign.animal == animal && sign.element == element
        })
        .collect()
}

/// The lucky days: the sign, the day, the title, the extra gift, and their years; then, for the
/// showcase's start date, every race's chance of being born on one.
pub(super) fn lucky(content: &Content) -> String {
    let Some(h) = content.horoscope() else {
        return "There is no horoscope.\n".into();
    };
    let Some(start) = content.scenario("showcase").map(|s| s.start) else {
        return String::new();
    };
    let mut out = String::from(
        "| Sign | Day of the month | Title | Extra gift | Years (this great cycle and the last) \
         |\n|---|---:|---|---|---|\n",
    );
    let mut anchored_ids = BTreeSet::new();
    for l in &h.lucky {
        let sign = ascmearc_core::content::Sign {
            animal: l.animal.clone(),
            element: l.element.clone(),
        };
        let years: Vec<String> = (years_of(h, &l.animal, &l.element, start.year() as i64))
            .iter()
            .map(i64::to_string)
            .collect();
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} |",
            h.name(&sign),
            l.day,
            table_text(&l.title),
            gifts(content, &l.grants, Home::Lucky, &mut anchored_ids),
            years.join(", ")
        );
    }
    let _ = write!(
        out,
        "\nHow likely a lucky day is for each race, for a run that starts on {} {} {} (the \
         showcase's start; another start date moves it). Every age in the race's range and every \
         day of the year are equally likely.\n\n| Race | Ages | Lucky signs in reach | About 1 in \
         |\n|---|---|---|---:|\n",
        start.day(),
        content.calendar().month(start.month()),
        start.year()
    );
    let mut races: Vec<_> = content.races().list.iter().collect();
    races.sort_by(|a, b| a.name.cmp(&b.name));
    for race in races {
        let mut lucky = 0u64;
        let mut total = 0u64;
        let mut titles: BTreeMap<&str, Vec<i64>> = BTreeMap::new();
        for age in race.age.clone() {
            for month in 1..=MONTHS_PER_YEAR as u32 {
                for day in 1..=DAYS_PER_MONTH as u32 {
                    total += 1;
                    let born = BirthDate::counted_back(start, age, month, day);
                    let sign = h.sign_of_year(born.year);
                    if let Some(l) = h.lucky(&sign, day) {
                        lucky += 1;
                        let years = titles.entry(l.title.as_str()).or_default();
                        if !years.contains(&born.year) {
                            years.push(born.year);
                        }
                    }
                }
            }
        }
        let odds = (total + lucky / 2)
            .checked_div(lucky)
            .map_or_else(|| "never".to_string(), |n| n.to_string());
        let reach = if titles.is_empty() {
            "none".to_string()
        } else {
            let parts: Vec<String> = (titles.iter_mut())
                .map(|(title, years)| {
                    years.sort();
                    let years: Vec<String> = years.iter().map(i64::to_string).collect();
                    format!("{title} ({})", years.join(", "))
                })
                .collect();
            parts.join("; ")
        };
        let _ = writeln!(
            out,
            "| {} | {} to {} | {reach} | {odds} |",
            race.name,
            race.age.start(),
            race.age.end()
        );
    }
    out
}
