//! The prayer (`docs/dev/prayer.md`): the price in piety and the place's share, the strain and
//! the god's patience, the wrath quick prayers bring, the uses in their priority order with both
//! faces' answers, the prayer's growth by the priest's levels with its titles, and the priest's
//! rites beside it (Consecrate, Communion with the dark, Sanctuary). Every number here is hidden
//! in the game. The wrath's own table is `outcomes.rs::divine_wrath`.

use super::util::time_words;
use super::util::{Term, anchored, capital, link, ordinal};
use ascmearc_core::content::{
    Content, OutrageLength, PrayerRules, PrayerUse, TalentDef, TalentEffect,
};
use ascmearc_core::talent::FaithEffect;
use ascmearc_core::time::Duration;
use std::fmt::Write as _;

/// The quick prayers the wrath table follows: one after another, no time between.
const IN_A_ROW: usize = 7;

/// The price of a prayer: what it takes of your god's regard, where, and when it is answered.
pub(super) fn prayer_price(content: &Content) -> String {
    let Some(rules) = content.prayer() else {
        return "There is no prayer.\n".into();
    };
    let price = rules.price;
    let own = rules.place.own;
    let mut out = String::from("| | |\n|---|---|\n");
    let _ = writeln!(
        out,
        "| The price of an answered prayer | {} [piety](piety.md#your-standing), or {} % of your piety as the prayer finds it, whichever is more (rounded down) |",
        price.least, price.percent
    );
    if let Some(normal) = content.piety().map(|p| p.normal) {
        let _ = writeln!(
            out,
            "| Within the usual range (−{normal} to {normal}) | {} at any piety from 0 to {normal} |",
            price.at(normal).max(price.at(0))
        );
    }
    let _ = writeln!(
        out,
        "| At a living [altar](altars-forges-springs.md#praying-at-an-altar) of your side | {own} % of the price, rounded up: {} |",
        (i64::from(price.at(0)) * i64::from(own) + 99) / 100
    );
    out.push_str(
        "| In an unholy place, for a priest who [communes with the dark](class-priest.md#talent-communion) | the same as at an altar of your side |\n\
         | When a prayer is answered | at a piety of 0 or more (Heard or better); the price is taken whole, even below 0 |\n\
         | Below 0 (Unheard, Shunned) | not heard: the prayer takes its time, answers nothing, and takes nothing |\n\
         | Nothing to answer | refused: no time, nothing taken |\n",
    );
    out
}

/// The strain's numbers: what a prayer adds, how fast it passes, and the god's patience.
pub(super) fn prayer_strain(content: &Content) -> String {
    let Some(rules) = content.prayer() else {
        return "There is no prayer.\n".into();
    };
    let mut out = String::from("| | |\n|---|---|\n");
    let _ = writeln!(
        out,
        "| Strain a prayer adds | {}, every answered prayer, for everyone, anywhere |",
        rules.strain
    );
    let _ = writeln!(
        out,
        "| Strain that passes | 1 point every {}: one prayer's is gone after {} |",
        every(rules.decay),
        time_words(rules.decay * u64::from(rules.strain))
    );
    let _ = writeln!(
        out,
        "| The god's patience | {}: a prayer that finds more strain than this asks too much. It is answered at its usual price, adds its strain, and then [divine wrath](#divine-wrath) falls on you |",
        rules.patience
    );
    out.push_str("| An unheard prayer | adds no strain, and brings no wrath |\n");
    out
}

/// What praying again and again with no time between brings: the strain each prayer finds, and
/// the wrath (its tier by the strain after the prayer) once it is above the patience.
pub(super) fn prayer_wrath(content: &Content) -> String {
    let Some(rules) = content.prayer() else {
        return "There is no prayer.\n".into();
    };
    let mut out = String::from(
        "| Prayer | Strain it finds | Strain after | Wrath |\n|---|:---:|:---:|---|\n",
    );
    for n in 1..=IN_A_ROW {
        let found = u16::try_from(n - 1).unwrap_or(u16::MAX) * rules.strain;
        let after = found + rules.strain;
        let wrath = match rules.asks_too_much(found) {
            true => capital(rules.wrath.tier(after).id()),
            false => "none".into(),
        };
        let _ = writeln!(out, "| {} | {found} | {after} | {wrath} |", ordinal(n));
    }
    let _ = writeln!(
        out,
        "\nThe tier: minor up to {} strain after the prayer, moderate from {}, great from {}.",
        rules.wrath.moderate - 1,
        rules.wrath.moderate,
        rules.wrath.great
    );
    out
}

/// The uses in the priority order: what ails the priest, how each face answers, in its words,
/// and the level that gives it.
pub(super) fn prayer_uses(content: &Content) -> String {
    let Some(rules) = content.prayer() else {
        return "There is no prayer.\n".into();
    };
    let mut out = String::from(
        "| Order | Use | What ails you | The holy powers | The dark powers | From |\n\
         |:---:|---|---|---|---|---|\n",
    );
    for (i, u) in (1..).zip(&rules.uses) {
        let (ails, holy, dark) = use_text(content, rules, u.id);
        let _ = writeln!(
            out,
            "| {i} | {} | {ails} | {holy}: \"{}\" | {dark}: \"{}\" | {} |",
            anchored(Term::PrayerUse, u.id.id(), &capital(u.id.id())),
            u.words.holy,
            u.words.dark,
            gained_at(content, u.id),
        );
    }
    out
}

/// What a use answers, and how each face answers it, in words. The rules' own text (the fixes
/// are code, `world/faith/pray.rs` and `world/faith/dark_face.rs`), so every use has its arm.
fn use_text(content: &Content, rules: &PrayerRules, id: PrayerUse) -> (String, String, String) {
    let status = |id: &str, name: &str| match content.status_id(id) {
        Some(s) => link(Term::Status, &content.status(s).id, name),
        None => name.to_string(),
    };
    let nearest = "and the nearest [creature](creatures.md) you see catches";
    match id {
        PrayerUse::Disease => (
            "a [disease](diseases.md) that shows (one still brewing is no problem yet)".into(),
            "every disease ends, the brewing ones too".into(),
            format!(
                "every disease ends, the brewing ones too, {nearest} each (it brews in them, with no check to resist)"
            ),
        ),
        PrayerUse::Poison => (
            status("poisoned", "Poisoned"),
            "it ends".into(),
            format!(
                "it ends, {nearest} it at the same degrees (one immune or resistant to poison takes less or none)"
            ),
        ),
        PrayerUse::Wounds => (
            format!(
                "{} or lost [hit points](hit-points.md#hit-points)",
                status("bleeding", "Bleeding")
            ),
            "the bleeding stops, hit points to full".into(),
            "the same".into(),
        ),
        PrayerUse::Release => {
            let list: Vec<String> = (rules.release.iter())
                .map(|&s| {
                    let def = content.status(s);
                    link(Term::Status, &def.id, &def.name)
                })
                .collect();
            (
                format!("any of {}", list.join(", ")),
                "every one ends".into(),
                format!(
                    "every one ends, and each is laid at its degrees on whoever laid it, if you see them on the level; whoever held you is {} instead",
                    status("webbed", "Webbed")
                ),
            )
        }
        PrayerUse::Mana => (
            "less than your full [mana](mana.md)".into(),
            "mana to full".into(),
            "the same".into(),
        ),
        PrayerUse::Hunger => (
            "[Hungry](hunger.md#how-hungry-you-are) or worse".into(),
            "fed to [Satiated](hunger.md#how-hungry-you-are)".into(),
            "fed to the brim, one short of [Bloated](hunger.md#how-hungry-you-are)".into(),
        ),
        PrayerUse::Restoration => (
            "[stat damage](diseases.md#stat-damage) or [drained points](stats.md#drained-stats)"
                .into(),
            "all mended, the drained points given back".into(),
            "the same".into(),
        ),
    }
}

/// Where a use is first given: `level 12 ([Prayer](...))` per class whose table gives it.
fn gained_at(content: &Content, id: PrayerUse) -> String {
    let mut at: Vec<String> = Vec::new();
    let laity = content.prayer().and_then(|r| r.laity.as_ref());
    if let Some(laity) = laity.filter(|l| l.uses.contains(&id)) {
        at.push(format!(
            "everyone with a faith (the laity's {})",
            laity.title.holy
        ));
    }
    for class in content.classes() {
        for (level, def) in class_talents(content, &class.abilities) {
            let gives = def.effects.iter().any(|e| match e {
                TalentEffect::Faith(FaithEffect::Prayer { uses, all, .. }) => {
                    *all || uses.contains(&id)
                }
                _ => false,
            });
            if gives {
                at.push(format!(
                    "level {level} ({}, {})",
                    super::talents::talent_link(content, &def.id, &def.name),
                    class.name.to_lowercase()
                ));
                break;
            }
        }
    }
    if at.is_empty() {
        "-".into()
    } else {
        at.join("; ")
    }
}

/// A class table's talents, with their levels.
fn class_talents<'c>(
    content: &'c Content,
    abilities: &'c [(u8, String)],
) -> impl Iterator<Item = (u8, &'c TalentDef)> + 'c {
    let book = content.talents();
    (abilities.iter()).filter_map(move |(level, id)| Some((*level, book.get(book.id(id)?))))
}

/// The prayer by the levels of each class that has one: what each talent adds, the prayer's name
/// for each face from there on, and how many things one prayer answers.
pub(super) fn prayer_levels(content: &Content) -> String {
    let mut out = String::new();
    for class in content.classes() {
        let rows: Vec<(u8, &TalentDef)> = class_talents(content, &class.abilities)
            .filter(|(_, d)| {
                (d.effects.iter())
                    .any(|e| matches!(e, TalentEffect::Faith(FaithEffect::Prayer { .. })))
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        let _ = writeln!(
            out,
            "**The {}**\n\n| Level | Talent | Adds | Name (holy) | Name (dark) | Answers a prayer |\n|---:|---|---|---|---|---|",
            class.name.to_lowercase()
        );
        // Below every tier, the laity's names.
        let laity = content.prayer().and_then(|r| r.laity.as_ref());
        let (mut holy, mut dark) = laity.map_or(("-".into(), "-".into()), |l| {
            (l.title.holy.clone(), l.title.dark.clone())
        });
        let (mut answers, mut all) = (1, false);
        for (level, def) in rows {
            let mut adds: Vec<String> = Vec::new();
            for e in &def.effects {
                let TalentEffect::Faith(FaithEffect::Prayer {
                    title,
                    uses,
                    answers: more,
                    all: every,
                    ..
                }) = e
                else {
                    continue;
                };
                if let Some(t) = title {
                    holy.clone_from(&t.holy);
                    dark.clone_from(&t.dark);
                }
                adds.extend(uses.iter().map(|u| link(Term::PrayerUse, u.id(), u.id())));
                if let Some(n) = more {
                    answers = answers.max(*n);
                    adds.push(format!("{n} answers a prayer"));
                }
                if *every {
                    all = true;
                    adds.push(
                        "everything at once, and every [resource](resources.md) pool filled".into(),
                    );
                }
            }
            let answers = if all {
                "all".to_string()
            } else {
                answers.to_string()
            };
            let _ = writeln!(
                out,
                "| {level} | {} | {} | {holy} | {dark} | {answers} |",
                super::talents::talent_link(content, &def.id, &def.name),
                adds.join(", ")
            );
        }
    }
    if out.is_empty() {
        out.push_str("No class prays.\n");
    }
    out
}

/// The rites of the classes that pray, beside the prayer: Consecrate, Communion with the dark,
/// and Sanctuary, by level, with the bands they work for and their exact numbers.
pub(super) fn prayer_rites(content: &Content) -> String {
    let mut out = String::new();
    for class in content.classes() {
        let prays = class_talents(content, &class.abilities).any(|(_, d)| {
            (d.effects.iter()).any(|e| matches!(e, TalentEffect::Faith(FaithEffect::Prayer { .. })))
        });
        if !prays {
            continue;
        }
        for (level, def) in class_talents(content, &class.abilities) {
            for e in &def.effects {
                let (name, what) = match e {
                    TalentEffect::Faith(FaithEffect::Consecrate { mana, time }) => (
                        link(Term::Ability, &def.id, &def.name),
                        format!(
                            "{mana} [mana](mana.md#spending-it) and {} of prayer in an unholy place: its curse lifted for good (see [Special rooms](cursed-and-hallowed.md#cursed-rooms)); else at an altar, which becomes your god's (see [the rite](altars-forges-springs.md#giving-an-altar-to-your-faith))",
                            spoken(time)
                        ),
                    ),
                    TalentEffect::Faith(FaithEffect::Defile { mana, time }) => (
                        link(Term::Ability, &def.id, &def.name),
                        format!(
                            "{mana} [mana](mana.md#spending-it) and {} of a dark rite at an altar, which becomes your god's (see [the rite](altars-forges-springs.md#giving-an-altar-to-your-faith))",
                            spoken(time)
                        ),
                    ),
                    TalentEffect::Faith(FaithEffect::Communion) => (
                        super::talents::talent_link(content, &def.id, &def.name),
                        "a passive: standing in a [cursed](special-rooms.md#room-cursed), [draining](special-rooms.md#room-draining), or [haunted](special-rooms.md#room-haunted) room, or on a level such a curse lies over, your prayers cost half the price, as at an altar of your side, and the place's [Ebbing](status-list.md#status-ebbing) never touches you; only while the dark powers answer you".into(),
                    ),
                    TalentEffect::Faith(FaithEffect::Sanctuary {
                        mana,
                        time,
                        radius,
                        lasts,
                        regen,
                    }) => {
                        let side = u32::from(*radius) * 2 + 1;
                        let pace = if regen % 100 == 0 {
                            format!("{} times as fast", regen / 100)
                        } else {
                            format!("at {regen} % of the pace")
                        };
                        (
                            link(Term::Ability, &def.id, &def.name),
                            format!(
                                "{mana} [mana](mana.md#spending-it) and {} of kneeling: every cell within {radius} of where you knelt (a {side} by {side} square) is [hallowed ground](cursed-and-hallowed.md#hallowed-ground) for {}; hostile creatures do not step onto it, and whoever stands on it [heals](healing.md#how-fast-you-heal) and gets [mana back](mana.md#how-fast-it-comes-back) {pace}",
                                spoken(time),
                                spoken(lasts)
                            ),
                        )
                    }
                    _ => continue,
                };
                // A rite is held by its side's priests and answered while their god hears them.
                let works = match (def.side, def.alignment) {
                    (Some(side), _) => {
                        let least = content.prayer().map(|r| r.rite.standing);
                        let least = least.map_or("heard", |s| s.id());
                        let god = match side {
                            ascmearc_core::alignment::Alignment::Evil => "dark",
                            _ => "good",
                        };
                        format!(
                            "a priest of a {god} god, [{}](piety.md#your-standing) or better",
                            capital(least)
                        )
                    }
                    (None, Some(a)) => a.words(content),
                    (None, None) => "any".to_string(),
                };
                if out.is_empty() {
                    out.push_str(
                        "| Level | Ability | Works for | What it does |\n|---:|---|---|---|\n",
                    );
                }
                let _ = writeln!(out, "| {level} | {name} | {works} | {what} |");
            }
        }
    }
    if out.is_empty() {
        out.push_str("No class prays.\n");
    }
    out
}

/// The rite's priced rows (`[rite]` of `prayer.toml`): the strain each adds before its wrath
/// roll, the attempt's odds, and how long a town it turns stays hostile.
pub(super) fn rite_price(content: &Content) -> String {
    let Some(rules) = content.prayer() else {
        return "There is no prayer.\n".into();
    };
    let rite = rules.rite;
    let town = match rite.town {
        OutrageLength::Forever => "for the rest of the run".to_string(),
        OutrageLength::For(d) => format!("for {}", time_words(d)),
    };
    let mut out =
        String::from("| The altar | Chance | Strain added | Then |\n|---|---:|---:|---|\n");
    out.push_str("| Spent, or of your own side | always | 0 | nothing |\n");
    let _ = writeln!(
        out,
        "| Old, still answering | always | {} | one roll of [divine wrath](prayer.md#divine-wrath) |",
        rite.old
    );
    let _ = writeln!(
        out,
        "| Of the other side | {} % | {} | one roll of divine wrath, won or lost; in a town, the town turns on you {town} |",
        rite.turn, rite.other
    );
    out
}

/// `minute` for a minute, else its words: `10 minutes`.
fn every(d: Duration) -> String {
    let words = time_words(d);
    match words.strip_prefix("1 ") {
        Some(unit) if !unit.contains(' ') => unit.to_string(),
        _ => words,
    }
}

/// A duration of the data in words: `1m` → `1 minute`.
fn spoken(text: &str) -> String {
    text.parse::<Duration>()
        .map_or_else(|_| text.to_string(), time_words)
}
