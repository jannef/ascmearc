//! Piety (`data/piety.toml`, each faith's `[faith.piety]`): the standings and their scores, what
//! every faith of each side counts, what each faith counts of its own, the kills, and where a
//! score starts. The game shows only the standing; the wiki states every number.

use super::util::{Term, anchored, link, signed};
use ascmearc_core::content::{Content, DeedTable, FaithId, PietyRules, Standing};
use ascmearc_core::piety::Deed;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("piety-bands.md", piety_bands),
    ("piety-deeds-goodly.md", piety_deeds_goodly),
    ("piety-deeds-wicked.md", piety_deeds_wicked),
    ("piety-deeds-faiths.md", piety_deeds_faiths),
    ("piety-gifts.md", piety_gifts),
    ("piety-kills.md", piety_kills),
    ("piety-start.md", piety_start),
    ("piety-worship.md", piety_worship),
];

/// A deed in a player's words.
pub(super) fn deed_words(deed: Deed) -> &'static str {
    match deed {
        Deed::KilledPeaceful => "Killing someone who was not hostile to you",
        Deed::Hunted => "Killing a beast that was not hostile to you (hunting)",
        Deed::KilledHostile => "Killing someone hostile to you",
        Deed::AttackedShopkeeper => "Attacking a shopkeeper",
        Deed::Theft => "Stealing",
        Deed::PaidDebt => "Paying a shopkeeper what you owe",
        Deed::AteKin => "Eating one of your own kind, or a peaceful creature that talks",
        Deed::AteSapient => "Eating the flesh of a thinking creature",
        Deed::EatProfane => "Eating a profane corpse",
        Deed::CravingThreshold => "A step of the ratfolk craving",
        Deed::CravingGift => "A profane gift the craving draws",
        Deed::TookTemplate => "Being given a template",
        Deed::AteMeal => "Finishing a meal that is not a corpse",
        Deed::QuestGood => "Finishing a quest that does good",
        Deed::QuestEvil => "Finishing a quest that does harm",
        Deed::Consecrated => "Using Consecrate: lifting an unholy place, or leaving an altar old",
        Deed::Desecrated => "Using Defile: cursing ground, or leaving an altar old",
        Deed::ConsumedCrystal => "Consuming a magic crystal",
        Deed::MadePeace => "Making peace: talking past a party, taming a beast, or a Parley",
        Deed::PrayedHoly => "A heretic's prayer at a hallowed altar",
        Deed::PrayedDark => "A heretic's prayer at an unhallowed altar",
        Deed::SummonedFiend => "Calling up a fiend",
        Deed::Crafted => "Finishing a recipe",
        Deed::GemCut => "Cutting a gem",
        Deed::GemSet => "Setting a gem",
        Deed::Mined => "Breaking something out of a wall (Mining)",
        Deed::Rigged => "Rigging a trap",
        Deed::OathKill => "An oath kill",
        Deed::TwistPassed => "A dark prayer's twist landing on a creature",
        Deed::DawnSky => "Greeting the dawn under the open sky",
    }
}

fn rules(content: &Content) -> Option<&PietyRules> {
    content.piety()
}

/// A standing's name at the start of a cell.
pub(super) fn standing_name(standing: Standing) -> &'static str {
    match standing {
        Standing::Chosen => "Chosen",
        Standing::Exalted => "Exalted",
        Standing::Blessed => "Blessed",
        Standing::Favoured => "Favoured",
        Standing::Heard => "Heard",
        Standing::Unheard => "Unheard",
        Standing::Shunned => "Shunned",
    }
}

/// A faith's name at the start of a heading or cell: "The Mynster".
fn faith_name(content: &Content, id: FaithId) -> String {
    ascmearc_core::text::capitalized(&content.faith(id).name)
}

/// A tag as the player reads it, plural: "undead", "fiends".
fn tag_words(content: &Content, tag: &str) -> String {
    content.plural(&tag.replace('-', " "))
}

/// The seven standings with their scores within the play range and what each means.
pub(super) fn piety_bands(content: &Content) -> String {
    let Some(rules) = rules(content) else {
        return "No god keeps an opinion.\n".into();
    };
    let mut out = String::from("| Standing | Scores | What your god does |\n|---|:---:|---|\n");
    let mut top = rules.most;
    for band in rules.bands() {
        let _ = writeln!(
            out,
            "| {} | {} to {} | {} |",
            standing_name(band.standing),
            signed(band.from.max(rules.least)).replace('+', ""),
            signed(top).replace('+', ""),
            band.description
        );
        top = band.from - 1;
    }
    out
}

/// One table of deeds, best first, then the worst.
fn deed_table(deeds: impl Iterator<Item = (Deed, i32)>) -> String {
    let mut rows: Vec<(Deed, i32)> = deeds.collect();
    rows.sort_by_key(|&(d, w)| (std::cmp::Reverse(w), Deed::ALL.iter().position(|&x| x == d)));
    let mut out = String::from("| Deed | Worth |\n|---|:---:|\n");
    for (deed, worth) in rows {
        let _ = writeln!(out, "| {} | {} |", deed_words(deed), signed(worth));
    }
    out
}

fn base_table(content: &Content, pick: fn(&PietyRules) -> &DeedTable) -> String {
    let Some(rules) = rules(content) else {
        return "No god keeps an opinion.\n".into();
    };
    deed_table(pick(rules).deeds.iter().map(|(&d, &w)| (d, w)))
}

/// What every faith of the Light counts.
pub(super) fn piety_deeds_goodly(content: &Content) -> String {
    base_table(content, |r| &r.good)
}

/// What every dark faith counts.
pub(super) fn piety_deeds_wicked(content: &Content) -> String {
    base_table(content, |r| &r.evil)
}

/// Each faith's own deeds, a heading and a small table each: a worth that replaces its side's
/// says so.
pub(super) fn piety_deeds_faiths(content: &Content) -> String {
    let Some(rules) = rules(content) else {
        return "No god keeps an opinion.\n".into();
    };
    let mut out = String::new();
    for (id, def) in content.faiths().list() {
        let base = rules.base(def.side);
        let Some(own) = def.piety.as_ref().filter(|p| !p.deeds.is_empty()) else {
            continue;
        };
        let _ = writeln!(
            out,
            "### {}\n\n{}\n",
            faith_name(content, id),
            def.description
        );
        let mut rows: Vec<(Deed, i32)> = own.deeds.iter().map(|(&d, &w)| (d, w)).collect();
        rows.sort_by_key(|&(d, w)| (std::cmp::Reverse(w), Deed::ALL.iter().position(|&x| x == d)));
        out.push_str("| Deed | Worth | In place of |\n|---|:---:|:---:|\n");
        for (deed, worth) in rows {
            let instead =
                (base.and_then(|b| b.deeds.get(&deed))).map_or("—".to_string(), |&w| signed(w));
            let _ = writeln!(
                out,
                "| {} | {} | {instead} |",
                deed_words(deed),
                signed(worth)
            );
        }
        out.push('\n');
    }
    out
}

/// What a kill adds by the victim's kind of creature, or the state you made it in, by side and
/// by faith.
pub(super) fn piety_kills(content: &Content) -> String {
    let Some(rules) = rules(content) else {
        return "No god keeps an opinion.\n".into();
    };
    let mut out = String::from("| Who counts it | The kill | Worth |\n|---|---|:---:|\n");
    let mut rows = |who: &str, table: &DeedTable| {
        for (tag, &worth) in &table.kills.tags {
            let _ = writeln!(
                out,
                "| {who} | One of the {} | {} |",
                tag_words(content, tag),
                signed(worth)
            );
        }
        for (status, &worth) in &table.kills.while_status {
            let name = (content.status_id(status)).map_or(status.clone(), |s| {
                link(Term::Status, status, &content.status(s).name)
            });
            let _ = writeln!(
                out,
                "| {who} | A hostile kill while {name} | {} |",
                signed(worth)
            );
        }
    };
    rows("Every faith of the Light", &rules.good);
    rows("Every dark faith", &rules.evil);
    for (id, def) in content.faiths().list() {
        if let Some(own) = &def.piety {
            let table = DeedTable {
                deeds: Default::default(),
                kills: own.kills.clone(),
                offerings: Vec::new(),
                offences: Vec::new(),
            };
            rows(&faith_name(content, id), &table);
        }
    }
    out
}

/// Where a score starts (0 for every god and class, #2810), and the play range every deed
/// stops at.
pub(super) fn piety_start(content: &Content) -> String {
    let Some(rules) = rules(content) else {
        return "No god keeps an opinion.\n".into();
    };
    let (most, least) = (rules.most, rules.least.unsigned_abs());
    format!(
        "Every god's opinion of you starts at 0, whatever your class, your own god's too when you \
         take up its faith. No deed takes a score above {most} or below \u{2212}{least}.\n"
    )
}

/// Each faith's gifts, a row a gift: the faith, the standing that gives it, the talent (its
/// row's anchor: a gift's home, `talents.rs`), and what it does.
pub(super) fn piety_gifts(content: &Content) -> String {
    let mut out = String::from("| Faith | Standing | Gift | What it does |\n|---|---|---|---|\n");
    let mut any = false;
    for (id, def) in content.faiths().list() {
        for gift in &def.gifts {
            let Some(talent) = content.talents().id(&gift.talent) else {
                continue;
            };
            let talent = content.talents().get(talent);
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} |",
                link(Term::Faith, &def.id, &faith_name(content, id)),
                standing_name(gift.standing),
                anchored(Term::Talent, &talent.id, &talent.name),
                super::talents::effects_text(content, talent),
            );
            any = true;
        }
    }
    if !any {
        return "No god gives gifts.\n".into();
    }
    out
}

/// Worship's numbers: what one adds, the score it stops at, how many count a day.
pub(super) fn piety_worship(content: &Content) -> String {
    let Some(worship) = rules(content).and_then(|r| r.worship) else {
        return "Worship gives nothing.\n".into();
    };
    let mut out = String::from("| Worship | Amount |\n|---|:---:|\n");
    let _ = writeln!(out, "| Piety one worship adds | {} |", worship.piety);
    let _ = writeln!(
        out,
        "| Worship adds nothing once your piety is | {} or more |",
        worship.cap
    );
    let _ = writeln!(
        out,
        "| Worships that count, from one dawn to the next | {} |",
        worship.daily
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_is_made_from_the_data() {
        let content = ascmearc_assets::content().expect("content");
        let worship = piety_worship(&content);
        assert!(
            worship.contains("| Piety one worship adds | 10 |"),
            "{worship}"
        );
        assert!(worship.contains("| 100 or more |"), "{worship}");
        let bands = piety_bands(&content);
        assert!(bands.contains("| Chosen | 3250 to 5000 |"), "{bands}");
        assert!(bands.contains("| Favoured | 250 to 749 |"), "{bands}");
        assert!(bands.contains("| Heard | 0 to 249 |"), "{bands}");
        assert!(
            bands.contains("| Unheard | \u{2212}50 to \u{2212}1 |"),
            "{bands}"
        );
        assert!(
            bands.contains("| Shunned | \u{2212}200 to \u{2212}51 |"),
            "{bands}"
        );
        let good = piety_deeds_goodly(&content);
        assert!(
            good.contains(
                "| Using Consecrate: lifting an unholy place, or leaving an altar old | +8 |"
            ),
            "{good}"
        );
        let faiths = piety_deeds_faiths(&content);
        assert!(faiths.contains("### The Mynster"), "{faiths}");
        assert!(
            faiths.contains(
                "| Using Consecrate: lifting an unholy place, or leaving an altar old | +10 | +8 |"
            ),
            "{faiths}"
        );
        let kills = piety_kills(&content);
        assert!(
            kills.contains("| Every faith of the Light | One of the undead | +1 |"),
            "{kills}"
        );
        let start = piety_start(&content);
        assert!(
            start.contains("starts at 0, whatever your class"),
            "{start}"
        );
        assert!(start.contains("above 5000 or below \u{2212}200"), "{start}");
    }
}
