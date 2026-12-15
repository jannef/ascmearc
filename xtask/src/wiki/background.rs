//! Background stories: the tiers' odds, what an effect is worth,
//! and every line of every chapter with its conditions and effects exactly (the game tells the
//! story in words only); the epilogue's chapters the same way (`epilogue-<chapter>.md`).

use super::kits::line_text;
use super::util::word;
use super::util::{Term, link, percent, signed, signed_or_zero, stat_link, table_text};
use ascmearc_core::content::{Chapter, Content, Marks, StoryEffect, StoryLine, StoryTier};
use ascmearc_core::text::or_list;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("background-tiers.md", tiers),
    ("background-points.md", points),
    ("background-parents.md", parents),
    ("background-birth.md", birth),
    ("background-childhood.md", childhood),
    ("background-youth.md", youth),
    ("background-trial.md", trial),
    ("background-fortune.md", fortune),
    ("background-leaving.md", leaving),
    ("background-companion.md", companion),
    ("background-road.md", road),
    ("background-errand.md", errand),
    ("epilogue-crossing.md", crossing),
    ("epilogue-after.md", after),
    ("epilogue-remembered.md", remembered),
];

/// The campaign whose own chapter (the road) the wiki lists: the first campaign's.
const CAMPAIGN: &str = "ascmearc";

/// The chapters every story in the Ascmearc has: those told to everyone (the companion's is
/// told only with a starting beast, and counts for no one's odds).
fn chapters(content: &Content) -> Vec<&Chapter> {
    content.background().map_or(Vec::new(), |b| {
        (b.chapters_for(CAMPAIGN))
            .filter(|c| c.when == ascmearc_core::content::ChapterWhen::default())
            .collect()
    })
}

/// The odds of `tier` per chapter (`Tiers::of`, counted over every roll).
fn odds(content: &Content, tier: StoryTier) -> f64 {
    let b = content.background().expect("stories");
    let hits = (0..1000).filter(|&r| b.tiers.of(r) == tier).count();
    hits as f64 / 1000.0
}

/// The odds that `chapter` tells a line of `tier`: a roll of a kind the chapter holds no line
/// of falls to the next commoner kind it holds, as the draw does (#2773).
fn told_odds(content: &Content, chapter: &Chapter, tier: StoryTier) -> f64 {
    let holds = |t: StoryTier| chapter.lines.iter().any(|l| l.tier == t);
    (StoryTier::ALL.into_iter())
        .filter(|&rolled| {
            let mut t = Some(rolled);
            while let Some(k) = t.filter(|&k| !holds(k)) {
                t = k.below();
            }
            t == Some(tier)
        })
        .map(|rolled| odds(content, rolled))
        .sum()
}

/// The four tiers: the odds of each per chapter as drawn, and for a story of the first
/// campaign's chapters the chance of at least one and the expected count, each chapter's
/// own odds of telling it (a chapter without a line of a kind draws a commoner one).
pub(super) fn tiers(content: &Content) -> String {
    if content.background().is_none() {
        return "No story is told.\n".into();
    }
    let chapters = chapters(content);
    let n = chapters.len();
    let mut out = format!(
        "| Kind | Per chapter | At least one in a story of {n} | \
         Expected in a story of {n} | Worth | May take |\n|---|---:|---:|---:|---|---|\n"
    );
    for tier in StoryTier::ALL {
        let p = odds(content, tier);
        let told: Vec<f64> = (chapters.iter())
            .map(|c| told_odds(content, c, tier))
            .collect();
        let expected = format!("{:.2}", told.iter().sum::<f64>());
        let once = match tier {
            StoryTier::Common => "—".to_string(),
            _ => percent(100.0 * (1.0 - told.iter().map(|t| 1.0 - t).product::<f64>())),
        };
        let (low, high, bane) = tier.band();
        let _ = writeln!(
            out,
            "| {} | {} | {once} | {expected} | {} to {} | {} |",
            capital_tier(tier),
            percent(100.0 * p),
            signed_or_zero(low),
            signed_or_zero(high),
            if bane { "yes" } else { "no" }
        );
    }
    out
}

fn capital_tier(tier: StoryTier) -> &'static str {
    match tier {
        StoryTier::Common => "Common",
        StoryTier::Uncommon => "Uncommon",
        StoryTier::Rare => "Rare",
        StoryTier::Fateful => "Fateful",
    }
}

/// What each kind of effect is worth, in points (each line's worth must fit its kind's band).
pub(super) fn points(content: &Content) -> String {
    let Some(b) = content.background() else {
        return "No story is told.\n".into();
    };
    let p = &b.points;
    let rows = [
        ("a point of a stat, given or taken".to_string(), p.stat),
        (
            "a skill started or raised, whatever the dice".into(),
            p.skill,
        ),
        (
            "marks in a weapon skill, whatever the count".into(),
            p.weapon_marks,
        ),
        (
            format!(
                "gold: for every {} coins of what it gives (or takes) on average, rounded up",
                p.gold_per
            ),
            1,
        ),
        ("a plain item".into(), p.item),
        ("an item that may be magic".into(), p.magic_any),
        ("a magic item (magic or rare)".into(), p.magic),
        ("a rare magic item".into(), p.magic_rare),
        ("a nudge to the alignment".into(), p.alignment),
    ];
    let mut out = String::from("| Effect | Points |\n|---|---:|\n");
    for (what, n) in rows {
        let _ = writeln!(out, "| {} | {n} |", table_text(&what));
    }
    out
}

/// The chapter `id` of a story of the first campaign: every line with its kind, weight,
/// conditions, text, effects, and the words it leaves for later lines.
fn chapter(content: &Content, id: &str) -> String {
    lines_table(
        content,
        content.background().and_then(|b| b.chapter(CAMPAIGN, id)),
        None,
    )
}

/// The epilogue's chapter `id` of the first campaign, as [`chapter`] (its lines have no kind
/// and no effects: every one is common, and gives nothing).
fn epilogue(content: &Content, id: &str) -> String {
    lines_table(
        content,
        content
            .background()
            .and_then(|b| b.epilogue_chapter(CAMPAIGN, id)),
        None,
    )
}

/// Every line of `chapter`, commonest first. With `reason`, the last column is "Reason" and each
/// tag is the player's words for it from `reason` (a tag it has none for in its own words).
fn lines_table(
    content: &Content,
    chapter: Option<&Chapter>,
    reason: Option<fn(&str) -> Option<&'static str>>,
) -> String {
    let Some(chapter) = chapter else {
        return "This chapter has no lines.\n".into();
    };
    let mut lines: Vec<&StoryLine> = chapter.lines.iter().collect();
    // The commonest first, then by weight (heaviest first), then by id.
    lines.sort_by(|a, b| (a.tier, b.weight, &a.id).cmp(&(b.tier, a.weight, &b.id)));
    let last = if reason.is_some() { "Reason" } else { "Tags" };
    let mut out = format!("| Kind | When | Text | Effects | {last} |\n|---|---|---|---|---|\n");
    for line in lines {
        let mut kind = format!("{}, weight {}", capital_tier(line.tier), line.weight);
        if line.only {
            kind.push_str(", always told when it fits");
        }
        let mut tags: Vec<String> = (line.tags.iter())
            .map(|t| match reason {
                Some(words) => words(t).unwrap_or(t).to_string(),
                None => tag_word(t),
            })
            .collect();
        tags.extend(
            line.set
                .iter()
                .map(|(slot, word)| format!("{slot}: “{word}”")),
        );
        let _ = writeln!(
            out,
            "| {kind} | {} | {} | {} | {} |",
            when_text(content, line, chapter.epilogue),
            table_text(&line.text),
            effects_text(content, line),
            dash(tags.join(", "))
        );
    }
    out
}

/// A story tag in plain words, set apart in italics: `fire_marked` is *fire marked*.
fn tag_word(tag: &str) -> String {
    format!("*{}*", tag.replace('_', " "))
}

fn dash(s: String) -> String {
    if s.is_empty() { "—".into() } else { s }
}

/// A line's conditions in words, each one a clause: "Dwarf or Duergar; aged 14 or more". An
/// epilogue's line reads the alignment as the run ends, an opening line the starting one.
fn when_text(content: &Content, line: &StoryLine, epilogue: bool) -> String {
    let w = &line.when;
    let mut parts = Vec::new();
    let races: Vec<String> = (w.race.iter())
        .map(|id| match content.race(id) {
            Some(r) => link(Term::Race, &r.id, &r.name),
            None => id.clone(),
        })
        .collect();
    if !races.is_empty() {
        parts.push(or_list(&races));
    }
    let classes: Vec<String> = (w.class.iter())
        .map(|id| content.class(id).map_or(id.clone(), |c| c.name.clone()))
        .collect();
    if !classes.is_empty() {
        let an = classes[0].starts_with(['A', 'E', 'I', 'O', 'U']);
        parts.push(format!(
            "{} {}",
            if an { "an" } else { "a" },
            or_list(&classes)
        ));
    }
    let genders: Vec<String> = w.gender.iter().map(|g| word(g.name(), "bare")).collect();
    if !genders.is_empty() {
        parts.push(or_list(&genders));
    }
    if let Some(h) = content.horoscope() {
        let animals: Vec<String> = (w.animal.iter())
            .filter_map(|id| h.animals.iter().find(|a| &a.id == id))
            .map(|a| a.name.clone())
            .collect();
        if !animals.is_empty() {
            parts.push(format!("born under the {}", or_list(&animals)));
        }
        let elements: Vec<String> = (w.element.iter())
            .filter_map(|id| h.elements.iter().find(|e| &e.id == id))
            .map(|e| e.name.clone())
            .collect();
        if !elements.is_empty() {
            parts.push(format!("{}-born", or_list(&elements)));
        }
    }
    match w.lucky {
        Some(true) => parts.push("born on a lucky day".into()),
        Some(false) => parts.push("not born on a lucky day".into()),
        None => {}
    }
    let when = if epilogue { "ending" } else { "starting" };
    if let Some(band) = w.band {
        parts.push(match (band.min, band.max) {
            (Some(min), Some(max)) => format!(
                "{when} {} to {}",
                word(min.name(), "Bare"),
                word(max.name(), "Bare")
            ),
            (Some(min), None) => format!("{when} {} or better", word(min.name(), "Bare")),
            (None, Some(max)) => format!("{when} {} or worse", word(max.name(), "Bare")),
            (None, None) => String::new(),
        });
    }
    let talent = |id: &String| match content.talents().id(id) {
        Some(t) => super::talents::talent_link(content, id, &content.talents().get(t).name),
        None => id.clone(),
    };
    for id in &w.talents {
        parts.push(format!("with {}", talent(id)));
    }
    for id in &w.not_talents {
        parts.push(format!("without {}", talent(id)));
    }
    for &id in &w.skills {
        let skill = content.skill(id);
        parts.push(format!(
            "trained in {}",
            link(Term::Skill, &skill.id, &skill.name)
        ));
    }
    if !w.tags.is_empty() {
        let tags: Vec<String> = w.tags.iter().map(|t| tag_word(t)).collect();
        parts.push(format!("after {}", tags.join(" and ")));
    }
    if !w.not_tags.is_empty() {
        let tags: Vec<String> = w.not_tags.iter().map(|t| tag_word(t)).collect();
        parts.push(format!("never after {}", or_list(&tags)));
    }
    if let Some(age) = w.age {
        parts.push(match (age.min, age.max) {
            (Some(min), Some(max)) => format!("aged {min} to {max}"),
            (Some(min), None) => format!("aged {min} or more"),
            (None, Some(max)) => format!("aged {max} or less"),
            (None, None) => String::new(),
        });
    }
    let campaigns: Vec<String> = (w.campaign.iter())
        .map(|id| content.campaign(id).map_or(id.clone(), |c| c.name.clone()))
        .collect();
    if !campaigns.is_empty() {
        parts.push(format!("in {}", or_list(&campaigns)));
    }
    let beasts: Vec<String> = (w.companion.iter())
        .map(|&c| {
            link(
                Term::Creature,
                &content.creature(c).id,
                &content.creature(c).name,
            )
        })
        .collect();
    if !beasts.is_empty() {
        parts.push(format!("with {} at your side", or_list(&beasts)));
    }
    parts.extend(deeds_text(content, &w.deeds));
    parts.retain(|p| !p.is_empty());
    dash(parts.join("; "))
}

/// What an epilogue's line asks of the end, a clause each: "leaving by The road home; a victory".
fn deeds_text(content: &Content, d: &ascmearc_core::content::DeedsWhen) -> Vec<String> {
    let mut parts = Vec::new();
    let endings: Vec<String> = (d.ending.iter())
        .map(|id| content.ending(id).map_or(id.clone(), |e| e.title.clone()))
        .collect();
    if !endings.is_empty() {
        parts.push(format!("leaving by {}", or_list(&endings)));
    }
    if let Some(outcome) = d.outcome {
        parts.push(format!("a {}", outcome.id()));
    }
    let slain: Vec<String> = (d.slain.iter())
        .map(|id| match content.creature_id(id) {
            Some(c) => link(Term::Creature, id, &content.creature(c).name),
            None => id.clone(),
        })
        .collect();
    if !slain.is_empty() {
        parts.push(format!("{} slain", slain.join(" and ")));
    }
    let faiths: Vec<String> = (d.faith.iter())
        .map(|id| match content.faiths().id(id) {
            Some(f) => link(Term::Faith, id, &content.faith(f).name),
            None => id.clone(),
        })
        .collect();
    if !faiths.is_empty() {
        parts.push(format!("following {}", or_list(&faiths)));
    }
    parts
}

/// A line's effects exactly, then its worth: "Strength +1; 4d6 gold (worth 3)".
fn effects_text(content: &Content, line: &StoryLine) -> String {
    let Some(b) = content.background() else {
        return String::new();
    };
    let parts: Vec<String> = (line.effects.iter())
        .map(|effect| match effect {
            StoryEffect::Stat(stat, by) => format!("{} {}", stat_link(*stat), signed(*by)),
            StoryEffect::Gold(dice) if dice.max() < 0 => {
                format!("{} gold taken (never below none)", -dice.max())
            }
            StoryEffect::Gold(dice) => format!("{dice} gold"),
            StoryEffect::Item(item) => {
                let mut text = line_text(content, item);
                if item.magic.is_some() {
                    text.push_str(", identified");
                }
                if item.prefer_trained {
                    text.push_str(", preferring a weapon of a weapon skill you have");
                }
                text
            }
            StoryEffect::Skill(id, dice) => {
                let skill = content.skill(*id);
                format!("{} {dice}", link(Term::Skill, &skill.id, &skill.name))
            }
            StoryEffect::WeaponMarks(Marks::Skill(id), n) => {
                let skill = content.weapon_skills().skill(*id);
                format!(
                    "{n} marks in {}",
                    link(Term::WeaponSkill, &skill.id, &skill.name)
                )
            }
            StoryEffect::WeaponMarks(Marks::Best, n) => {
                format!("{n} marks in your weapon skill of the highest value (none without one)")
            }
            StoryEffect::Alignment(by) => format!("alignment {}", signed(*by)),
            StoryEffect::Talent(id, choice) => {
                format!("the talent {}", talent_link(content, id, choice.as_deref()))
            }
            StoryEffect::Flaw(id) => format!("the flaw {}", talent_link(content, id, None)),
        })
        .collect();
    if parts.is_empty() {
        return "—".into();
    }
    let (boons, banes) = line.worth(&b.points);
    format!(
        "{} (worth {})",
        table_text(&parts.join("; ")),
        signed_or_zero(boons - banes)
    )
}

/// Talent `id`, by its name for `choice`, linked to its row.
fn talent_link(content: &Content, id: &str, choice: Option<&str>) -> String {
    match content.talents().id(id) {
        Some(t) => {
            let name = content.talents().get(t).name_for(content, choice);
            super::talents::talent_link(content, id, &name)
        }
        None => id.to_string(),
    }
}

pub(super) fn parents(content: &Content) -> String {
    chapter(content, "parents")
}

pub(super) fn birth(content: &Content) -> String {
    chapter(content, "birth")
}

pub(super) fn childhood(content: &Content) -> String {
    chapter(content, "childhood")
}

pub(super) fn youth(content: &Content) -> String {
    chapter(content, "youth")
}

pub(super) fn trial(content: &Content) -> String {
    chapter(content, "trial")
}

pub(super) fn fortune(content: &Content) -> String {
    chapter(content, "fortune")
}

pub(super) fn leaving(content: &Content) -> String {
    chapter(content, "leaving")
}

pub(super) fn road(content: &Content) -> String {
    chapter(content, "road")
}

pub(super) fn errand(content: &Content) -> String {
    lines_table(
        content,
        content
            .background()
            .and_then(|b| b.chapter(CAMPAIGN, "errand")),
        Some(reason),
    )
}

/// Why you came, in a player's words: the reason (motive) a line of the chapter sets, which the
/// quest log and the question at Beorggeat are worded by, and the pretender's agent the epilogue
/// remembers.
fn reason(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "hired" => "paid for it",
        "debt" => "to pay a debt",
        "charged" => "sent for it",
        "claimant" => "yours by right",
        "prize" => "the prize itself",
        "study" => "to study it",
        "trial" => "to test yourself",
        "mending" => "to heal the march",
        "pretender" => "a pretender's agent",
        _ => return None,
    })
}

pub(super) fn companion(content: &Content) -> String {
    chapter(content, "companion")
}

pub(super) fn crossing(content: &Content) -> String {
    epilogue(content, "crossing")
}

pub(super) fn after(content: &Content) -> String {
    epilogue(content, "after")
}

pub(super) fn remembered(content: &Content) -> String {
    epilogue(content, "remembered")
}
