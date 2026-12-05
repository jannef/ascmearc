//! Learning spells: Decipher script's curve, the study check's chances by overreach
//! and bonus, how long a study takes by the spell's difficulty, what a deepening to each rank adds to the
//! time and the check, how often a failure crumbles the grimoire, the classes' affinities with
//! the schools, and the mishaps.

use super::util::{stat_name, time_words};
use ascmearc_core::check;
use ascmearc_core::content::{Band, Content, MishapEffect};
use ascmearc_core::skills::Effect;
use ascmearc_core::talent::MagicEffect;
use ascmearc_core::time::Duration;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("learning.md", curve),
    ("study-chances.md", chances),
    ("study-crumble.md", crumble),
    ("study-times.md", times),
    ("deepening.md", deepening),
    ("study-affinities.md", affinities),
    ("mishaps.md", mishaps),
];

/// The bonuses the chance table shows a column for.
const BONUSES: [i32; 7] = [-2, 0, 2, 4, 6, 8, 10];

/// The levels of overreach the chance table samples, one row each (the spell scaling design
/// §5.9): where the spells and their successors sit.
const LEVELS: [u8; 10] = [0, 3, 6, 11, 16, 22, 29, 37, 46, 56];

/// The spell difficulties the time table samples, one row each: the same spells, at 8 + each.
const DIFFICULTIES: [u8; 10] = [8, 11, 14, 19, 24, 30, 37, 45, 54, 64];

/// The skill values the learning table shows.
const SKILL_VALUES: [u16; 15] = [
    0, 17, 22, 27, 35, 50, 60, 75, 90, 100, 110, 125, 140, 150, 200,
];

/// The learning a skill's value gives (the `learn` benefit, at least 1 for those trained in it).
pub(super) fn curve(content: &Content) -> String {
    let Some((skill, benefit)) = (content.skills().iter()).find_map(|s| {
        (s.benefits.iter())
            .find(|b| b.effect == Effect::Learn)
            .map(|b| (s, b))
    }) else {
        return String::new();
    };
    let mut out = format!("| {} | Learning |\n|:---:|:---:|\n", skill.name);
    for value in SKILL_VALUES {
        let _ = writeln!(out, "| {value} | {} |", benefit.at(value).max(1));
    }
    out
}

/// The study check's difficulty by overreach in spell levels, and the chance of learning at each
/// bonus, with nothing known; then what the levels known add, and the mishaps' bands.
pub(super) fn chances(content: &Content) -> String {
    let Some(rules) = content.study_rules() else {
        return String::new();
    };
    let mut out = String::from("| Overreach | Difficulty |");
    for b in BONUSES {
        let _ = write!(out, " Bonus {b:+} |");
    }
    out.push_str("\n|:---:|:---:|");
    out.push_str(&":---:|".repeat(BONUSES.len()));
    out.push('\n');
    let _ = write!(out, "| 0 or less | none |");
    for _ in BONUSES {
        out.push_str(" certain |");
    }
    out.push('\n');
    for overreach in LEVELS.iter().filter(|&&l| l > 0).map(|&l| i32::from(l)) {
        let difficulty = rules.difficulty(overreach, 0);
        let _ = write!(out, "| {overreach} | {difficulty} |");
        for b in BONUSES {
            let ways = check::ways(b, difficulty);
            let percent = f64::from(ways) * 100.0 / 144.0;
            let _ = write!(
                out,
                " {percent:.0} % ({}) |",
                content.english_word(rules.words(ways), "bare")
            );
        }
        out.push('\n');
    }
    let _ = writeln!(
        out,
        "\nEvery {} levels of the spells you know, added up, make it a point harder. A failure's \
         mishap is slight below {} levels of overreach, bad from {}, and terrible from {}.",
        rules.known_per_point, rules.bad_from, rules.bad_from, rules.terrible_from
    );
    out
}

/// How often a failed reading crumbles its grimoire (#1742; one that teaches always does).
pub(super) fn crumble(content: &Content) -> String {
    let Some(rules) = content.study_rules() else {
        return String::new();
    };
    format!(
        "When a reading fails, the grimoire crumbles to dust {} % of the time. If it does not, \
         you keep it and may read it again at once.\n",
        rules.crumble
    )
}

/// How long studying a spell takes by its difficulty, and with Quick study's time.
pub(super) fn times(content: &Content) -> String {
    let Some(rules) = content.study_rules() else {
        return String::new();
    };
    let quick = (content.talents().iter())
        .find(|(_, t)| t.id == "quick_study")
        .and_then(|(_, t)| {
            t.effects.iter().find_map(|e| match e {
                ascmearc_core::content::TalentEffect::Magic(MagicEffect::Study {
                    percent, ..
                }) => Some(*percent),
                _ => None,
            })
        });
    let mut out = String::from(
        "| Spell's difficulty | Turns | Takes | With Quick study |\n|:---:|:---:|:---:|:---:|\n",
    );
    let took = |turns: u32| time_words(Duration::seconds(u64::from(turns) * 6));
    for difficulty in DIFFICULTIES {
        let turns = ascmearc_core::world::study_turns(rules, difficulty, 0);
        let quick = quick.map_or_else(
            || "—".to_string(),
            |p| took(ascmearc_core::world::study_turns(rules, difficulty, p)),
        );
        let _ = writeln!(
            out,
            "| {difficulty} | {turns} | {} | {quick} |",
            took(turns)
        );
    }
    out
}

/// What reading a grimoire again for each rank asks: the time, as a
/// multiple of the learning time, and what the rank adds to the check's difficulty.
pub(super) fn deepening(content: &Content) -> String {
    let Some(rules) = content.study_rules() else {
        return String::new();
    };
    let mut out =
        String::from("| Rank sought | Time | Added to the difficulty |\n|:---:|:---:|:---:|\n");
    for rank in 2..=ascmearc_core::content::MAX_SPELL_RANK {
        let _ = writeln!(
            out,
            "| {rank} | {rank} × the learning time | +{} |",
            rules.rank_difficulty(rank)
        );
    }
    out
}

/// Each class's affinity with the schools: points off the study check's difficulty.
pub(super) fn affinities(content: &Content) -> String {
    let mut classes: Vec<_> = (content.classes().iter())
        .filter(|c| !c.affinity.is_empty())
        .collect();
    classes.sort_by(|a, b| a.name.cmp(&b.name));
    let mut out = String::from("| Class | Affinity |\n|---|---|\n");
    for class in classes {
        let schools: Vec<String> = (class.affinity.iter())
            .map(|(school, n)| format!("{} {n:+}", school.id()))
            .collect();
        let _ = writeln!(out, "| {} | {} |", class.name, schools.join(", "));
    }
    out.push_str("\nEvery other class, and every school not named, is 0.\n");
    out
}

/// The mishaps by band, each with its chance in its band's draw (lucky ones counted in every
/// band) and what it does.
pub(super) fn mishaps(content: &Content) -> String {
    let all = content.mishaps();
    let mut out = String::from("| Band | Mishap | Chance | What it does |\n|---|---|:---:|---|\n");
    for band in [Band::Slight, Band::Bad, Band::Terrible, Band::Lucky] {
        let mut rows: Vec<_> = all.iter().filter(|m| m.band == band).collect();
        rows.sort_by(|a, b| b.weight.cmp(&a.weight).then(a.id.cmp(&b.id)));
        for m in rows {
            let chance = if band == Band::Lucky {
                [Band::Slight, Band::Bad, Band::Terrible]
                    .iter()
                    .map(|&b| percent_in(content, b, m.weight))
                    .collect::<Vec<_>>()
                    .join(" / ")
            } else {
                percent_in(content, band, m.weight)
            };
            let _ = writeln!(
                out,
                "| {} | {} | {chance} | {} |",
                band.id(),
                m.message,
                effect_text(content, m.effect)
            );
        }
    }
    out.push_str(
        "\nA lucky mishap's chance is given in a slight, a bad, and a terrible failure's draw.\n",
    );
    out
}

/// `weight`'s share of `band`'s draw (its mishaps and the lucky ones), in percent.
fn percent_in(content: &Content, band: Band, weight: u16) -> String {
    let total: u32 = ascmearc_core::content::drawn_among(content.mishaps(), band)
        .map(|m| u32::from(m.weight))
        .sum();
    if total == 0 {
        return "—".into();
    }
    super::util::percent_of(u32::from(weight), total)
}

/// What a mishap's effect does, in words.
fn effect_text(content: &Content, effect: MishapEffect) -> String {
    match effect {
        MishapEffect::Nothing => "nothing more".into(),
        MishapEffect::Status {
            status,
            severity,
            difficulty,
        } => {
            let check = difficulty.map_or_else(String::new, |d| {
                format!(", unless you pass a Willpower check against {d}")
            });
            format!("{} ×{severity}{check}", content.status(status).name)
        }
        MishapEffect::Backfire { .. } => {
            "the scroll's own spell goes off on you (its burst around you, its bolt through you), \
             never past the cap of the spell it teaches"
                .into()
        }
        MishapEffect::Mana { percent } => format!("{percent} % of your mana is lost"),
        MishapEffect::Teleport => "you are moved to a random free place on the level".into(),
        MishapEffect::LoseMark => "a stat training mark is lost".into(),
        MishapEffect::Drain {
            stat,
            points,
            difficulty,
            times,
        } => drain_words(stat, points, difficulty, times),
        MishapEffect::Summon { creature } => {
            format!(
                "a hostile {} comes next to you",
                content.creature(creature).name
            )
        }
        MishapEffect::Learn => "you learn the spell anyway".into(),
        MishapEffect::Mark { stat } => format!("a training mark of {}", stat_name(stat)),
        // The miscast table's only (`miscast.rs` says them).
        MishapEffect::Harm { .. }
        | MishapEffect::StatDamage { .. }
        | MishapEffect::RankLoss { .. }
        | MishapEffect::Forget { .. }
        | MishapEffect::Refund
        | MishapEffect::Twice
        | MishapEffect::Swap
        | MishapEffect::Boon { .. }
        | MishapEffect::Noise { .. }
        | MishapEffect::Zone { .. }
        | MishapEffect::Portal { .. } => effect.kind().into(),
    }
}

/// A drain in words: `points` off a stat for good unless a Willpower check against `difficulty`
/// is made, `times` over (a mishap's and a miscast's).
pub(super) fn drain_words(
    stat: Option<ascmearc_core::stats::Stat>,
    points: u8,
    difficulty: i32,
    times: u8,
) -> String {
    let check = format!("unless you make a Willpower check against {difficulty}");
    match (stat, times) {
        (Some(stat), _) => format!(
            "{} loses {points} [for good](stats.md#drained-stats) {check}",
            stat_name(stat)
        ),
        (None, 1) => {
            format!("a random stat loses {points} [for good](stats.md#drained-stats) {check}")
        }
        (None, n) => {
            let times = match n {
                2 => "twice".to_string(),
                n => format!("{n} times"),
            };
            format!(
                "{times} over, a random stat (perhaps the same each time) loses {points} \
                 [for good](stats.md#drained-stats) {check}, each its own check"
            )
        }
    }
}
