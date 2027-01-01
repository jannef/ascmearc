//! Hunger: the states, the facts, each race's body and need, the activities, the build words,
//! food, and corpses.

use super::order;
use super::util::stat_name;
use super::util::{capital, factor, signed};
use super::util::{time_words, word};
use ascmearc_simulation::body;
use ascmearc_simulation::content::{Activity, Content, HungerDef, IDLE};
use ascmearc_simulation::hunger::Hunger;
use ascmearc_simulation::object::format_weight;
use ascmearc_simulation::stats::Stat;
use ascmearc_simulation::time::{DAY, Duration};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("hunger-states.md", hunger_states),
    ("hunger-facts.md", hunger_facts),
    ("hunger-races.md", hunger_races),
    ("hunger-activity.md", hunger_activity),
    ("body-build.md", body_build),
    ("food.md", food),
    ("corpses.md", corpses),
    ("corpse-effects.md", corpse_effects),
];

/// How long `points` of nutrition last at the plain rate of burning, in whole minutes: "1
/// day and 12 hours", "1 hour and 15 minutes".
fn lasts(def: &HungerDef, points: i32) -> String {
    let points = u64::try_from(points).unwrap_or(0);
    let seconds = points * u64::from(def.burn_seconds);
    time_words(Duration::seconds(seconds / 60 * 60))
}

/// A shelf life, exactly: "30 days", "1 day and 12 hours", "8 hours" (food does not show its age in
/// the game).
fn shelf(d: Option<Duration>) -> String {
    let Some(d) = d else {
        // An everlasting corpse (a keeper of Dēaþwīc's): it never rots.
        return "never (*everlasting*)".into();
    };
    time_words(d)
}

/// The states of hunger from the most fed down: the nutrition of each, when a human who eats
/// nothing gets there from the start of a run, and what it does.
pub(super) fn hunger_states(content: &Content) -> String {
    let def = content.hunger();
    let mut out = String::from(
        "| State | Nutrition | A human eating nothing gets there after | What it does |\n\
         |---|---:|---:|---|\n",
    );
    let weak: Vec<String> = (Stat::ALL.iter())
        .filter(|s| def.weak[**s] != 0)
        .map(|s| format!("{} {}", stat_name(s), signed(def.weak[*s])))
        .collect();
    let weak = weak.join(", ");
    let (faint, starve) = (def.faint, def.starve);
    for (i, state) in Hunger::ALL.into_iter().enumerate() {
        let range = match (def.least(state), i) {
            (None, _) => format!("below {}", def.states.fainting),
            (Some(n), 0) => format!("{n} and more"),
            (Some(n), _) => {
                let above = def.least(Hunger::ALL[i - 1]).unwrap_or(n);
                format!("{n} to {}", above - 1)
            }
        };
        // A state is reached by falling below the least nutrition of the one above it.
        let after = match i
            .checked_sub(1)
            .and_then(|above| def.least(Hunger::ALL[above]))
        {
            _ if def.state(def.start) == state => "(you start here)".to_string(),
            Some(above) if above <= def.start => lasts(def, def.start - above),
            _ => "-".to_string(),
        };
        let does = match state {
            Hunger::Bloated => format!(
                "everything you do takes ×{} as long",
                factor(i64::from(def.bloated_slow))
            ),
            Hunger::Satiated => "nothing".into(),
            Hunger::NotHungry => "nothing (the status bar shows nothing)".into(),
            Hunger::Hungry => "a warning; becoming hungry stops a rest".into(),
            Hunger::Weak => weak.clone(),
            Hunger::Fainting => format!(
                "as Weak, and a {}% chance each turn to faint, losing {} turns",
                faint.chance, faint.turns
            ),
            Hunger::Starving => format!(
                "as Fainting; no hit points come back, and you lose {} every {}, until you \
                 starve to death",
                starve.damage,
                time_words(Duration::seconds(u64::from(starve.seconds)))
            ),
        };
        let _ = writeln!(
            out,
            "| {} | {range} | {after} | {does} |",
            word(state.name(), "Bare")
        );
    }
    out
}

/// How fast nutrition burns, where a run starts, the most there can be, exertion, overeating,
/// vomiting, and how corpses rot.
pub(super) fn hunger_facts(content: &Content) -> String {
    let def = content.hunger();
    let day = DAY / u64::from(def.burn_seconds);
    let mut out = String::from("| Fact | Value |\n|---|---|\n");
    let mut row = |fact: &str, value: String| {
        let _ = writeln!(out, "| {fact} | {value} |");
    };
    let every = match def.burn_seconds {
        60 => "a point a minute".to_string(),
        3600 => "a point an hour".to_string(),
        s => format!("a point every {s} seconds"),
    };
    row(
        "An average human at rest burns",
        format!("{every}: {day} a day; what you do burns more (the activities below)"),
    );
    row(
        "A run starts with",
        format!(
            "{} ({})",
            def.start,
            word(def.state(def.start).name(), "bare")
        ),
    );
    row("The most there can be", def.max.to_string());
    let o = def.overeating;
    let choke = if o.choke == 0 {
        "never chokes".to_string()
    } else {
        format!("a {}% chance to choke to death", o.choke)
    };
    row(
        "Overeating (a meal past the most)",
        format!(
            "{choke}; a {}% chance to vomit; else what does not fit is lost",
            o.vomit
        ),
    );
    row(
        "Vomiting leaves you with at most",
        format!(
            "{} ({}); what made you vomit feeds nothing",
            def.vomit_leaves,
            word(def.state(def.vomit_leaves).name(), "bare")
        ),
    );
    let sick = (def.sickness.as_deref())
        .and_then(|s| content.status_id(s))
        .map_or(String::new(), |s| {
            format!(" ({})", content.status(s).name.to_lowercase())
        });
    row(
        "Eating rotten food (corpses too)",
        format!(
            "a {}% chance to vomit; else it makes you sick{sick}, and it feeds you",
            def.rotten.vomit
        ),
    );
    out
}

/// Each race's body: the dice of its height, its shape, its average mass (at the middle of its
/// height and its typical Strength + Toughness), and the pace its average body burns food at
/// rest next to the reference body.
pub(super) fn hunger_races(content: &Content) -> String {
    let mut out = String::from(
        "| Race | Height (cm) | Shape | Average mass | Resting pace |\n|---|---|---:|---:|---:|\n",
    );
    let reference = body::reference(content);
    for r in content.races().offered() {
        let Some(shape) = r.body else {
            continue;
        };
        let mass = body::average(content, r).unwrap_or(0);
        let height = shape.height;
        // A lineage's shape is its race's.
        let shape = content
            .race(
                r.lineage
                    .as_ref()
                    .map_or(r.id.as_str(), |l| l.race.as_str()),
            )
            .and_then(|race| race.body)
            .map_or(shape.shape, |b| b.shape);
        let _ = writeln!(
            out,
            "| {} | {height} ({} to {}) | {} | {} | {}% |",
            r.name,
            height.min(),
            height.max(),
            factor(i64::from(shape) * 10),
            format_weight(mass),
            body::pace(mass, reference)
        );
    }
    out
}

/// What each activity burns: its intensity, and what a 6-second action of it costs the
/// reference body, unburdened.
pub(super) fn hunger_activity(content: &Content) -> String {
    let def = content.hunger();
    let mut out = String::from(
        "| Activity | Intensity | Points an action burns (6 seconds, average human) |\n\
         |---|:---:|---:|\n",
    );
    let point = u64::from(def.burn_seconds) * 100;
    let mut row = |name: &str, intensity: u16| {
        let burned = 6 * u64::from(intensity) * 1000 / point;
        let _ = writeln!(
            out,
            "| {name} | ×{} | {} |",
            factor(i64::from(intensity)),
            factor(i64::try_from(burned / 10).unwrap_or(0))
        );
    };
    row("Waiting, searching, resting, anything else", IDLE);
    for (activity, name) in [
        (
            Activity::Walk,
            "Walking (a step, or a day's travel on the overworld)",
        ),
        (
            Activity::Fight,
            "Fighting (a blow, a kick, a shot, a throw)",
        ),
        (Activity::Dig, "Digging"),
        (Activity::Swim, "Swimming (a stroke in deep water)"),
        (Activity::Climb, "Climbing out of the water onto ice"),
        (Activity::Struggle, "Struggling against a hold or bonds"),
    ] {
        row(name, def.activity.of(activity));
    }
    out
}

/// The build words: what the character screen calls each band of Strength + Toughness, and
/// what that band does to the mass.
pub(super) fn body_build(content: &Content) -> String {
    let races = content.races();
    let (b, bands) = (races.bulk, races.looks.build.map(i32::from));
    let mut out = String::from("| Strength + Toughness | Build | Mass |\n|---|---|---|\n");
    let bulk = |st: i32| {
        let per_mille = body::bulk(&b, st);
        let text = format!("{}.{:03}", per_mille / 1000, per_mille % 1000);
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    let words = [
        "slight",
        "slim",
        "(not said)",
        "sturdy",
        "heavy-set",
        "massive",
    ];
    for (i, word) in words.iter().enumerate() {
        let low = if i == 0 { None } else { Some(bands[i - 1] + 1) };
        let high = bands.get(i).copied();
        let span = match (low, high) {
            (None, Some(h)) => format!("{h} or less"),
            (Some(l), Some(h)) => format!("{l} to {h}"),
            (Some(l), None) => format!("{l} or more"),
            (None, None) => String::new(),
        };
        let mass = match (low, high) {
            (None, Some(h)) => format!("×{} or less", bulk(h)),
            (Some(l), Some(h)) => format!("×{} to ×{}", bulk(l), bulk(h)),
            (Some(l), _) => format!("×{} or more", bulk(l)),
            _ => String::new(),
        };
        let _ = writeln!(out, "| {span} | {word} | {mass} |");
    }
    out
}

/// The food objects: what each gives, how long that feeds a human, how many turns it takes to
/// eat, what it weighs, what it cures, and how long it keeps and lasts.
pub(super) fn food(content: &Content) -> String {
    let def = content.hunger();
    let mut out = String::from(
        "| Food | Nutrition | Feeds a human for | Turns to eat | Weight | Cures | Keeps for | \
         Rots away after |\n|---|---:|---:|:---:|---:|---|---|---|\n",
    );
    for (_, o) in order::objects(content) {
        let (Some(food), None) = (o.food, o.corpse) else {
            continue;
        };
        let nutrition = i32::try_from(food.nutrition).unwrap_or(i32::MAX);
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            capital(&o.name),
            food.nutrition,
            lasts(def, nutrition),
            food.turns,
            format_weight(u64::from(o.weight)),
            cures(content, &o.cures),
            shelf(food.keeps),
            shelf(food.lasts)
        );
    }
    out
}

/// What a remedy's `cures` end, in words: "every disease" when every disease lists one of
/// them, else the diseases and statuses that do, by name; "-" for none.
fn cures(content: &Content, means: &[String]) -> String {
    let cured = |by: &[String]| by.iter().any(|c| means.contains(c));
    let diseases = content.disease_defs();
    let mut names: Vec<String> = Vec::new();
    if !diseases.is_empty() && diseases.iter().all(|d| cured(&d.cured_by)) {
        names.push("every disease".into());
    } else {
        names.extend(
            (diseases.iter())
                .filter(|d| cured(&d.cured_by))
                .map(|d| d.name.clone()),
        );
    }
    let statuses = content.status_defs().iter();
    names.extend(
        statuses
            .filter(|s| cured(&s.cured_by))
            .map(|s| s.name.to_lowercase()),
    );
    if names.is_empty() {
        "-".into()
    } else {
        names.join(", ")
    }
}

/// What eating each fresh corpse does beyond feeding, in the order the rules apply it (its
/// creature's `on_eat`): the chance it comes back up (and feeds nothing), the nutrition it adds
/// or takes, per stat the stat training marks it gives (its tags' and its own, resolved at load)
/// and the chance its potential rises by 1, the hit points it heals, and the degrees of sickness
/// it gives. A rotten corpse does none of it.
pub(super) fn corpse_effects(content: &Content) -> String {
    let def = content.hunger();
    let sickness = (def.sickness.as_deref())
        .and_then(|s| content.status_id(s))
        .map_or_else(
            || "sickness".to_string(),
            |s| content.status(s).name.to_lowercase(),
        );
    let mut out = String::from("| Corpse | Eaten fresh | It says |\n|---|---|---|\n");
    // Kinds of one name and body (a mimic's every disguise) leave one corpse: one row.
    let mut written = std::collections::BTreeSet::new();
    for (_, o) in order::objects(content) {
        let (Some(_), Some(creature)) = (o.food, o.corpse) else {
            continue;
        };
        let Some(eat) = &content.creature(creature).on_eat else {
            let row = format!("| {} | nothing more | - |\n", capital(&o.name));
            if written.insert(row.clone()) {
                out.push_str(&row);
            }
            continue;
        };
        let mut does: Vec<String> = Vec::new();
        if eat.vomit > 0 {
            does.push(format!("{}% it comes back up", eat.vomit));
        }
        if eat.satiation != 0 {
            does.push(format!("{} nutrition", signed(eat.satiation)));
        }
        for stat in Stat::ALL {
            if let Some(marks) = eat.train.get(&stat) {
                does.push(format!("{marks} {} marks", stat_name(stat)));
            }
            if let Some(chance) = eat.widen.get(&stat) {
                does.push(format!("{chance}% {} potential +1", stat_name(stat)));
            }
        }
        for (skill, gift) in &eat.skills {
            let name = (content.skill_id(skill))
                .map_or(skill.as_str(), |id| content.skill(id).name.as_str());
            does.push(format!(
                "{name} {} (learned at it), up to {}",
                signed(i32::from(gift.gives)),
                gift.up_to
            ));
        }
        for (skill, by) in &eat.weapon_skills {
            let table = content.weapon_skills();
            let name = (table.id(skill)).map_or(skill.as_str(), |id| table.skill(id).name.as_str());
            does.push(format!("{name} {}", signed(i32::from(*by))));
        }
        if let Some(k) = eat.knowledge {
            does.push(format!(
                "{} random skills the eater lacks, each at {}, then {} times {} to a random skill \
                 they have (weapon skills and fighting styles count), never above 100",
                k.new, k.at, k.rises, k.by
            ));
        }
        if let Some(heal) = eat.heal {
            does.push(format!("heals {heal} hit points"));
        }
        if let Some(harm) = eat.harm {
            does.push(format!("{harm} degrees {sickness}"));
        }
        if eat.gives.is_some() {
            does.push("[profane gifts](profane-gifts.md) and a pull toward evil".into());
        }
        let does = if does.is_empty() {
            "nothing more".to_string()
        } else {
            does.join("; ")
        };
        let says = eat
            .message
            .as_deref()
            .map_or_else(|| "-".to_string(), |m| format!("\"{m}\""));
        let row = format!("| {} | {does} | {says} |\n", capital(&o.name));
        if written.insert(row.clone()) {
            out.push_str(&row);
        }
    }
    out
}

/// Every creature's corpse: what it weighs (the creature's weight), what it gives, and how long
/// it keeps and lasts (by size). What eating it does beyond that is [`corpse_effects`].
pub(super) fn corpses(content: &Content) -> String {
    let def = content.hunger();
    let mut out = String::from(
        "| Corpse | Size | Weight | Nutrition | Feeds a human for | Turns to eat | Keeps for | \
         Rots away after |\n|---|---|---:|---:|---:|:---:|---|---|\n",
    );
    // Kinds of one name and body (a mimic's every disguise) leave one corpse: one row.
    let mut written = std::collections::BTreeSet::new();
    for (_, o) in order::objects(content) {
        let (Some(food), Some(creature)) = (o.food, o.corpse) else {
            continue;
        };
        let size = content.size(content.size_of(content.creature(creature)));
        let nutrition = i32::try_from(food.nutrition).unwrap_or(i32::MAX);
        let row = format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
            capital(&o.name),
            size.name,
            format_weight(u64::from(o.weight)),
            food.nutrition,
            lasts(def, nutrition),
            food.turns,
            shelf(food.keeps),
            shelf(food.lasts)
        );
        if written.insert(row.clone()) {
            out.push_str(&row);
        }
    }
    out
}
