//! Alignment: the bands with their scores, what moves the score and by how
//! much, what reads it, and the score and band each race and class starts with. The game shows
//! only the band; the wiki states the numbers exactly (the game is vague, the wiki is accurate).

use super::util::word;
use super::util::{capital, signed, signed_or_zero};
use ascmearc_core::alignment::{Alignment, Band, Score};
use ascmearc_core::content::{AlignmentRules, Content};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("alignment-bands.md", alignment_bands),
    ("alignment-start.md", alignment_start),
    ("alignment-deeds.md", alignment_deeds),
    ("alignment-quests.md", alignment_quests),
    ("alignment-gifts.md", alignment_gifts),
    ("alignment-shops.md", alignment_shops),
];

/// What a deed of worth `amount` does to the score, in words: "very strongly evil", "a little
/// good", "nothing".
fn worth(amount: i32) -> String {
    let way = if amount > 0 { "good" } else { "evil" };
    let how = match amount.abs() {
        0 => return "nothing".into(),
        1..=10 => "a little",
        11..=50 => "somewhat",
        51..=120 => "strongly",
        _ => "very strongly",
    };
    format!("{how} {way}")
}

fn rules(content: &Content) -> Option<&AlignmentRules> {
    content.alignment()
}

/// The seven bands, best first, with what each means.
pub(super) fn alignment_bands(content: &Content) -> String {
    let Some(rules) = rules(content) else {
        return "There is no alignment.\n".into();
    };
    let mut out = String::from("| Band | Scores | What it means |\n|---|:---:|---|\n");
    let mut top = ascmearc_core::alignment::MAX;
    for def in rules.bands() {
        let scores = format!("{} to {}", signed_or_zero(def.from), signed_or_zero(top));
        let _ = writeln!(
            out,
            "| {} | {scores} | {} |",
            word(def.band.name(), "Bare"),
            def.description
        );
        top = def.from - 1;
    }
    out
}

/// What each deed does to the score, in words, before it diminishes.
pub(super) fn alignment_deeds(content: &Content) -> String {
    let Some(rules) = rules(content) else {
        return "There is no alignment.\n".into();
    };
    let s = &rules.shift;
    let rows = [
        (
            "Killing a good creature that is not hostile to you",
            s.kill_peaceful.good,
        ),
        (
            "Killing a neutral creature that talks and is not hostile to you",
            s.kill_peaceful.neutral,
        ),
        (
            "Killing an evil creature that is not hostile to you",
            s.kill_peaceful.evil,
        ),
        (
            "Killing a beast that is not hostile to you (hunting)",
            s.kill_beast,
        ),
        (
            "Killing an evil creature that is hostile to you",
            s.kill_hostile.evil,
        ),
        (
            "Killing a neutral creature that is hostile to you",
            s.kill_hostile.neutral,
        ),
        (
            "Killing a good creature that is hostile to you",
            s.kill_hostile.good,
        ),
        (
            "Attacking a shopkeeper who trades with you",
            s.attack_shopkeeper,
        ),
        (
            "Leaving a shop with goods you have not paid for, or stealing unnoticed",
            s.theft,
        ),
        ("Paying a shopkeeper what you owe", s.pay_debt),
        (
            "Eating one of your own race, or a peaceful creature who talks",
            s.eat_kin,
        ),
        (
            "Eating a keeper's corpse and taking its [profane gifts](profane-gifts.md)",
            s.eat_profane,
        ),
        (
            "Each step of the [ratfolk's craving](food.md#the-ratfolks-craving)",
            s.craving_threshold,
        ),
        (
            "Each profane gift the ratfolk's craving gives",
            s.craving_gift,
        ),
        ("Consecrating a cursed or draining place", s.consecrate),
        (
            "Cursing ground with Defile (the first time on a level)",
            s.desecrate,
        ),
        (
            "Giving a spent or an old altar to a good god (Consecrate)",
            s.dedicated_good,
        ),
        (
            "Giving a spent or an old altar to a dark god (Defile)",
            s.dedicated_evil,
        ),
        (
            "Making peace: talking past a party, taming a beast, or a thinking creature holding back from you by the [Friþwebbe](magic-items.md#unique-items)",
            s.make_peace,
        ),
        (
            "A prayer at a hallowed altar by a follower of a wicked faith (gold glow)",
            s.prayed_good,
        ),
        (
            "A prayer at an unhallowed altar by a follower of a goodly faith (red glow)",
            s.prayed_evil,
        ),
    ];
    let mut out = String::from("| Deed | Moves you | Worth |\n|---|---|:---:|\n");
    for (deed, amount) in rows {
        let _ = writeln!(
            out,
            "| {deed} | {} | {} |",
            worth(amount),
            signed_or_zero(amount)
        );
    }
    out
}

/// The quests that move the score or ask for an alignment, by name.
pub(super) fn alignment_quests(content: &Content) -> String {
    let mut quests: Vec<_> = (content.quests().iter())
        .filter(|q| q.alignment != 0 || q.requires_alignment.is_some())
        .collect();
    quests.sort_by(|a, b| a.name.cmp(&b.name));
    if quests.is_empty() {
        return "No quest moves your alignment.\n".into();
    }
    let mut out = String::from(
        "| Quest | Given by | Completing it is | Worth | Offered to |\n|---|---|---|:---:|---|\n",
    );
    for q in quests {
        let offered = q
            .requires_alignment
            .map_or("anyone".into(), |r| r.words(content));
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {offered} |",
            q.name,
            capital(&content.speaker_name(q.giver)),
            worth(q.alignment),
            signed_or_zero(q.alignment),
        );
    }
    out
}

/// The powers held for a side (a talent's `side`), by name: held only while your score leans
/// that way, 1 or more for the good, -1 or less for the evil; exactly 0 holds neither.
pub(super) fn alignment_gifts(content: &Content) -> String {
    let mut sided: Vec<_> = (content.talents().iter())
        .filter_map(|(_, def)| {
            let side = match def.side? {
                Alignment::Good => "good: 1 or more",
                Alignment::Evil => "evil: −1 or less",
                Alignment::Neutral => "exactly 0",
            };
            Some((def.name.as_str(), side))
        })
        .collect();
    sided.sort();
    if sided.is_empty() {
        return "Every ability works whatever your alignment.\n".into();
    }
    let mut out = String::from("| Ability or talent | Held while your score is |\n|---|---|\n");
    for (name, side) in sided {
        let _ = writeln!(out, "| {name} | {side} |");
    }
    out
}

/// How a good shopkeeper's prices follow the band, in words, for the bands that change them.
pub(super) fn alignment_shops(content: &Content) -> String {
    let Some(rules) = rules(content) else {
        return "There is no alignment.\n".into();
    };
    let mut out =
        String::from("| Band | A good shopkeeper's prices | In your favour |\n|---|---|:---:|\n");
    for band in Band::ALL {
        let favour = rules.favour(band);
        let how = if favour.abs() <= 10 {
            "a little"
        } else {
            "much"
        };
        let way = if favour > 0 { "lower" } else { "higher" };
        if favour != 0 {
            let _ = writeln!(
                out,
                "| {} | {how} {way} | {} % |",
                word(band.name(), "Bare"),
                signed(favour)
            );
        }
    }
    out.push_str("| Any other | as for anyone | 0 % |\n");
    out
}

/// The score and band a new character starts with, by class (rows) and race (columns), both by
/// name: the race's `alignment` plus the class's.
pub(super) fn alignment_start(content: &Content) -> String {
    let Some(rules) = rules(content) else {
        return "There is no alignment.\n".into();
    };
    let mut races: Vec<_> = content.races().list.iter().collect();
    races.sort_by(|a, b| a.name.cmp(&b.name));
    let mut classes: Vec<_> = content.classes().iter().collect();
    classes.sort_by(|a, b| a.name.cmp(&b.name));
    let mut out = String::from("| Class |");
    for r in &races {
        let _ = write!(out, " {} |", r.name);
    }
    out.push_str("\n|---|");
    out.push_str(&":---:|".repeat(races.len()));
    out.push('\n');
    for c in classes {
        let _ = write!(out, "| {} |", c.name);
        for r in &races {
            let score = Score::new(r.alignment + c.alignment);
            let band = rules.band(score);
            let _ = write!(
                out,
                " {} ({}) |",
                word(band.name(), "Bare"),
                signed_or_zero(score.value())
            );
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deeds_are_told_in_words_and_numbers() {
        assert_eq!(worth(0), "nothing");
        assert_eq!(worth(5), "a little good");
        assert_eq!(worth(-100), "strongly evil");
        assert_eq!(worth(-200), "very strongly evil");
        let content = ascmearc_assets::content().expect("content");
        let start = alignment_start(&content);
        // Drow and duergar first (by name): a paladin of either starts Neutral, a dwarf Good.
        assert!(
            start.contains("| Paladin | Neutral (+100) | Neutral (+100) | Good (+550) |"),
            "{start}"
        );
        let bands = alignment_bands(&content);
        assert!(bands.contains("| Saintly | +750 to +1000 |"), "{bands}");
        assert!(
            bands.contains("| Neutral | \u{2212}149 to +149 |"),
            "{bands}"
        );
        assert!(
            bands.contains("| Wicked | \u{2212}1000 to \u{2212}750 |"),
            "{bands}"
        );
        let deeds = alignment_deeds(&content);
        assert!(
            deeds.contains("| very strongly evil | \u{2212}150 |"),
            "{deeds}"
        );
    }
}
