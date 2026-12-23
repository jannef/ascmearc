//! Experience: the level curve in kills and XP with the races'
//! factors, the zero difference, kill XP scaling, an example, discovery, and the creatures'
//! levels.

use super::creatures::xp_cell;
use super::util::{capital, thousands};
use ascmearc_simulation::content::{Content, CreatureId, Factor, Pace, pace};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("experience-levels.md", experience_levels),
    ("experience-factors.md", experience_factors),
    ("experience-discovery.md", experience_discovery),
    ("experience-zd.md", experience_zero_difference),
    ("experience-scaling.md", experience_scaling),
    ("experience-example.md", experience_example),
    ("experience-creatures.md", experience_creatures),
    ("score.md", score),
];

/// The slowest and the quickest race: the characters whose thresholds are the highest and the
/// lowest, by name, with their factors (a class changes nothing).
fn extremes(content: &Content) -> Option<[(String, Factor); 2]> {
    // A lineage (the half-elf) is its race in play: its template says the rest.
    let races: Vec<_> = (content.races().list.iter())
        .filter(|r| r.lineage.is_none())
        .collect();
    let slow = races.iter().max_by_key(|r| r.experience)?;
    let quick = races.iter().min_by_key(|r| r.experience)?;
    let named =
        |race: &ascmearc_simulation::content::RaceDef| (race.name.clone(), Factor::new(Some(race)));
    Some([named(quick), named(slow)])
}

/// The XP needed for each level, every level to the curve's top: the
/// kills of the player's own level the level costs, its XP, the total for a character of 100 %,
/// the totals for the quickest and the slowest race, and whether it grows hit points
/// and mana.
pub(super) fn experience_levels(content: &Content) -> String {
    let rules = content.experience();
    let examples = extremes(content);
    let mut out = String::from("| Level | Kills of your level | XP for the level | XP needed |");
    let mut align = String::from("|:---:|---:|---:|---:|");
    for (name, factor) in examples.iter().flatten() {
        let _ = write!(out, " {name} ({} %) |", factor.percent());
        align.push_str("---:|");
    }
    let _ = writeln!(
        out,
        " Hit points gained | Mana gained |\n{align}:---:|:---:|"
    );
    let yes = |grows: bool| if grows { "yes" } else { "no" };
    for level in 2..=rules.max_level() {
        let _ = write!(
            out,
            "| {level} | {} | {} | {} |",
            rules.kills_for(level),
            thousands(rules.xp_for(level)),
            thousands(rules.threshold(level))
        );
        for (_, factor) in examples.iter().flatten() {
            let _ = write!(out, " {} |", thousands(rules.threshold_for(level, *factor)));
        }
        let _ = writeln!(
            out,
            " {} | {} |",
            yes(level <= rules.hp_level()),
            yes(level <= rules.mana_level()),
        );
    }
    out
}

/// The races' experience factors, with what the game says of them.
pub(super) fn experience_factors(content: &Content) -> String {
    // The game's English words (`assets/lang/en/ui/chargen_screen.toml`, `pace_slow`, `pace_quick`).
    let words = |percent: u16| match pace(percent) {
        Some(Pace::Slow) => "Levels come slowly.",
        Some(Pace::Quick) => "Levels come quickly.",
        None => "",
    };
    let mut out =
        String::from("| Race | XP a level needs | When you choose it |\n|---|:---:|---|\n");
    for r in (content.races().list.iter()).filter(|r| r.lineage.is_none()) {
        let _ = writeln!(
            out,
            "| {} | {} % | {} |",
            r.name,
            r.experience,
            words(r.experience)
        );
    }
    out
}

/// What a finished run's score counts (`[score]`), and each ending's points.
pub(super) fn score(content: &Content) -> String {
    let rules = content.experience().score();
    let mut out = String::from("| What counts | Points |\n|---|---|\n");
    let rows = [
        (
            "The highest danger of any place you reached".to_string(),
            format!(
                "{} × its danger, counted up to danger {} (at most {})",
                rules.danger,
                rules.danger_cap,
                rules.danger * rules.danger_cap
            ),
        ),
        (
            "Each unique monster whose death counts as yours".into(),
            format!("{} × its level", rules.unique),
        ),
        (
            "Each kind of monster you killed for the first time".into(),
            format!(
                "{} × its level (a family of animated things or mimics once, at its lowest level)",
                rules.first_kill
            ),
        ),
        ("Each quest you finished".into(), format!("{}", rules.quest)),
    ];
    for (what, points) in rows {
        let _ = writeln!(out, "| {what} | {points} |");
    }
    for e in content.endings().iter().filter(|e| e.score > 0) {
        let _ = writeln!(
            out,
            "| Leaving by [{}](ascmearc.md#ending-{}) | {} |",
            e.title,
            e.id.replace('_', "-"),
            thousands(e.score)
        );
    }
    let _ = writeln!(out, "| Dying | nothing |");
    out
}

/// What discovery is worth: the first kill of each creature type and the first arrival on a
/// level.
pub(super) fn experience_discovery(content: &Content) -> String {
    let rules = content.experience();
    let found = rules.discovery();
    let mut out = String::from("| Discovery | Experience |\n|---|---|\n");
    let kill = match found.first_kill {
        0 => "nothing".to_string(),
        100 => "its XP once more, whatever your levels".to_string(),
        p => format!("{p} % of its XP once more, whatever your levels"),
    };
    let _ = writeln!(out, "| Your first kill of each kind of creature | {kill} |");
    let arrival = |danger: u32| rules.arrival_xp(danger);
    let dangerous = if found.arrival == 0 {
        "nothing".to_string()
    } else {
        format!(
            "{} × its danger: {} at danger 1, {} at \
             danger 5, {} at danger 10, {} at danger 20",
            found.arrival,
            arrival(1),
            arrival(5),
            arrival(10),
            arrival(20)
        )
    };
    let _ = writeln!(
        out,
        "| Your first arrival on a level with a danger | {dangerous} |"
    );
    let _ = writeln!(
        out,
        "| Your first arrival on a level without one (a town, a crypt) | nothing |"
    );
    let _ = writeln!(
        out,
        "| The level you start on, the overworld, the land around it | nothing |"
    );
    out
}

/// The "zero difference" by the player's level.
pub(super) fn experience_zero_difference(content: &Content) -> String {
    let rules = content.experience();
    let mut out =
        String::from("| Your level | Grey at this many levels below you |\n|---|:---:|\n");
    let bands = rules.bands();
    for (i, &(from, zd)) in bands.iter().enumerate() {
        let to = bands
            .get(i + 1)
            .map_or(rules.max_level(), |next| next.0 - 1);
        let levels = if from >= to {
            from.to_string()
        } else {
            format!("{from} to {to}")
        };
        let _ = writeln!(out, "| {levels} | {zd} |");
    }
    out
}

/// What a kill is worth by the monster's level against yours, as a share of its XP, for a player
/// of level 7 (a zero difference of 5).
pub(super) fn experience_scaling(content: &Content) -> String {
    let rules = content.experience();
    let player = 7u8;
    let mut out = String::from(
        "| Monster's level | Compared with you | Share of its XP |\n|:---:|---|:---:|\n",
    );
    let (bonus_levels, _) = rules.bonus();
    for diff in (-6i32..=i32::from(bonus_levels) + 1).rev() {
        let monster = (i32::from(player) + diff) as u8;
        let share = rules.kill_xp(100, monster, player);
        let against = match diff {
            0 => "the same level".to_string(),
            d if d > 0 => format!("{d} above"),
            d => format!("{} below", -d),
        };
        let note = if share == 0 {
            "nothing (grey)".to_string()
        } else {
            format!("{share}%")
        };
        let _ = writeln!(out, "| {monster} | {against} | {note} |");
    }
    out
}

/// One creature's XP at several player levels: the kobold shaman, if there is one.
pub(super) fn experience_example(content: &Content) -> String {
    let rules = content.experience();
    let Some(id) = content.creature_id("kobold_shaman") else {
        return String::new();
    };
    let shaman = content.creature(id);
    let mut out = format!(
        "| Your level | XP for a {} (level {}, worth {}) |\n|:---:|---:|\n",
        shaman.name,
        shaman.level,
        shaman.kill_xp()
    );
    for level in 1..=10 {
        let xp = rules.kill_xp(shaman.kill_xp(), shaman.level, level);
        let _ = writeln!(out, "| {level} | {xp} |");
    }
    out
}

/// The creatures' levels and XP, beside the guideline's XP for their level.
pub(super) fn experience_creatures(content: &Content) -> String {
    let guideline = content.experience().guideline();
    let mut out = String::from(
        "| Creature | Level | XP | The guideline for its level |\n|---|:---:|---:|---:|\n",
    );
    // A family (animated blades) once, its first member's.
    let mut list: Vec<_> = (content.creature_defs().iter().enumerate())
        .filter(|&(i, c)| c.id != "player" && content.family(CreatureId(i as u16)).0 == i as u16)
        .map(|(_, c)| c)
        .collect();
    list.sort_by_key(|c| (c.level, c.xp, c.name.to_lowercase()));
    for c in list {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} |",
            capital(&c.name),
            c.level,
            xp_cell(c),
            guideline.xp(c.level)
        );
    }
    out
}
