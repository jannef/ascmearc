//! The ratfolk craving (`data/rules/craving.toml`; docs/dev/character.md): its first line, then
//! each row with its count, message, talent, what the talent and the row do (the stance floor
//! and shift, the softeners stripped, the profane gift drawn), and the hunger pace from then on,
//! against a human's; then the draw made again past the last row (`[again]`). With
//! `[surrender]`, each count is followed by a surrendered character's in brackets.

use super::talents::{effects_text, talent_link};
use super::util::{Term, anchored, link};
use ascmearc_simulation::content::{
    CombatStance, Content, CravingRules, CravingThreshold, GiftTier, ProfaneRolls,
};
use ascmearc_simulation::talent::TalentMods;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[("craving.md", craving)];

/// The craving's rows, from the first corpse on.
pub(super) fn craving(content: &Content) -> String {
    let rules = content.craving();
    // The race's average body's pace (`ascmearc_simulation::body`).
    let race = (content.race(&rules.race)).map_or(100, |r| {
        let mass = ascmearc_simulation::body::average(content, r).unwrap_or(0);
        ascmearc_simulation::body::pace(mass, ascmearc_simulation::body::reference(content))
    });
    let marks = match rules.mark {
        1 => "1 training mark".to_string(),
        n => format!("{n} training marks"),
    };
    // A count, and a surrendered character's in brackets (Surrender to hunger's scale).
    let scale = rules.surrender.as_ref().map(|s| s.scale);
    let count = |n: u32| match scale {
        Some(scale) => format!("{n} ({})", CravingRules::at(n, scale)),
        None => n.to_string(),
    };
    let (eaten, first) = match scale {
        Some(_) => ("Eaten (surrendered)", "1 (the pick)"),
        None => ("Eaten", "1"),
    };
    let mut out = format!(
        "| {eaten} | You feel | Talent | What it does | Hunger |\n|:---:|---|---|---|:---:|\n"
    );
    let _ = writeln!(
        out,
        "| {first} | \"{}\" | | {marks} in a random stat, for every one you eat | {race}% |",
        rules.first
    );
    let book = content.talents();
    let mut percent = 0;
    for row in &rules.thresholds {
        let def = book.get(row.talent);
        percent += TalentMods::of(content, def.effects.iter().cloned())
            .hunger
            .hunger_percent;
        let mut does = effects_text(content, def);
        for more in row_text(content, row) {
            let _ = write!(does, "; {more}");
        }
        let _ = writeln!(
            out,
            "| {} | \"{}\" | {} | {does} | {}% |",
            count(row.eaten),
            row.message,
            anchored(Term::Talent, &def.id, &def.name),
            TalentMods::scaled(u64::from(race), percent)
        );
    }
    if let Some(again) = &rules.again {
        let _ = writeln!(
            out,
            "| every {} more | \"{}\" | | {}; \"Nothing more of it will take in you.\" when none \
             is left to give | {}% |",
            count(again.every),
            again.message,
            gift_text(&again.profane, "one more"),
            TalentMods::scaled(u64::from(race), percent)
        );
    }
    out
}

/// A row's profane draws: how many, and each one's odds of each tier.
fn gift_text(rolls: &ProfaneRolls, one: &str) -> String {
    let count = match rolls.rolls {
        1 => format!("{one} [profane gift](profane-gifts.md)"),
        n => format!("{n} [profane gifts](profane-gifts.md)"),
    };
    format!(
        "{count} (lesser {}%, greater {}%, dire {}%)",
        rolls.weight(GiftTier::Lesser),
        rolls.weight(GiftTier::Greater),
        rolls.weight(GiftTier::Dire)
    )
}

/// What a row does besides its talent: the stance floor and shift, the softeners stripped.
fn row_text(content: &Content, row: &CravingThreshold) -> Vec<String> {
    let stance = |s: CombatStance| {
        let def = content.stance_def(s);
        link(Term::Stance, &def.id, &def.name)
    };
    let mut parts = Vec::new();
    match row.stance_floor {
        Some(CombatStance::Aggressive) => parts.push(format!(
            "only the {} stance is left to you",
            stance(CombatStance::Aggressive)
        )),
        Some(floor) => {
            let lost: Vec<String> = (CombatStance::CHOSEN.iter())
                .take_while(|&&s| s != floor)
                .map(|&s| stance(s))
                .collect();
            parts.push(format!(
                "you can no longer take the {} stance",
                lost.join(" or ")
            ));
        }
        None => {}
    }
    if row.stance_shift {
        parts.push("every stance fights as the next more aggressive one".into());
    }
    if let Some(rolls) = &row.profane {
        parts.push(gift_text(rolls, "one"));
    }
    if row.strip_softeners {
        let book = content.talents();
        let softeners: Vec<String> = (book.by_tree())
            .filter(|&(id, _)| content.templates().template(id).is_none())
            .filter(|(_, def)| {
                TalentMods::of(content, def.effects.iter().cloned())
                    .hunger
                    .softens()
            })
            .map(|(_, def)| talent_link(content, &def.id, &def.name))
            .collect();
        parts.push(format!(
            "every talent that slows or softens hunger ({}) is taken from you for good, and \
             magic that sustains you does nothing",
            softeners.join(", ")
        ));
    }
    parts
}
