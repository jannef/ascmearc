//! What the faith talents do, in the wiki's words (`ascmearc_core::talent::FaithEffect`, #1495): one
//! arm a variant, beside the area's enum and sum in `ascmearc-core/src/talent/faith.rs`.

use super::super::util::stat_name;
use ascmearc_core::content::Content;
use ascmearc_core::talent::FaithEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &FaithEffect) -> String {
    match effect.clone() {
        FaithEffect::Pilgrim => {
            "temple services cost half (rounded up), and a cure also mends one point of each \
             damaged stat"
                .to_string()
        }
        FaithEffect::PrayerPrice { percent } => {
            format!("an answered prayer costs {percent} % of its price in piety (rounded up)")
        }
        FaithEffect::PietyGain { percent } => format!(
            "every gain in piety is {percent} % more (rounded down: a gain under {} gains no \
             more), from deeds, kills, worship, and offerings, never past worship's cap; a \
             loss stays as it is",
            100_u32.div_ceil(u32::from(percent).max(1))
        ),
        FaithEffect::LayOnHands { heal_per_mana, .. } => format!(
            "active (the time of a cast): spends all the mana you hold and gives back \
             {heal_per_mana} hit points for each point spent, by magic (bleeding stops); \
             refused, taking no time, with no mana; healing past your maximum is lost"
        ),
        FaithEffect::Smite {
            per_levels,
            sides,
            aim,
            unholy,
        } => {
            let aim = aim.map_or_else(String::new, |stat| {
                format!(", your {} modifier added to hit", stat_name(stat))
            });
            let unholy = match (unholy, content.smite()) {
                (0, _) | (_, None) => String::new(),
                (n, Some(rules)) => format!(
                    ", and {n}d{sides} more against the unholy (a creature tagged {})",
                    rules.unholy.join(", ")
                ),
            };
            format!(
                "active (the time of a melee attack), in a direction: a blow with 1d{sides} \
                 more damage per {per_levels} levels (at least 1d{sides}){unholy}{aim}"
            )
        }
        FaithEffect::HolyWrath {
            dice,
            stamina,
            mana,
            ..
        } => format!(
            "active, on and off (turning it on takes a wait; turning it off takes no time): while \
             it is on, every 6 seconds take {stamina} stamina and {mana} mana, and it ends when \
             either runs short; every melee attack strikes every enemy beside you, one blow \
             each, clockwise from the one you attacked; and every melee blow, shot, or throw of \
             yours that hits an unholy creature (the undead and the fiends) rolls {dice} more, \
             of the blow's kind of damage, resisted but never soaked. Refused without a turn's \
             stamina and mana"
        ),
        FaithEffect::Consecrate { mana, time } => format!(
            "active ({time} of prayer, for {mana} mana; interrupted as a rest is, it lifts \
             nothing): standing in a cursed or draining room, it becomes a plain room for good; \
             on a level a curse or a drain covers whole, the whole level's is lifted instead. \
             A good deed (see Alignment). Else, on or beside a spent or an old altar, or another \
             good god's, the altar becomes your god's (see the rite). Anywhere else it is \
             refused, with no time spent. Held by a priest of a good god only, and answered \
             only while your god hears you"
        ),
        FaithEffect::Defile { mana, time } => format!(
            "active ({time} of a dark rite, for {mana} mana; interrupted as a rest is, it takes \
             nothing): on or beside a spent or an old altar, or another dark god's, the altar \
             becomes your god's (see the rite). Anywhere else it is refused, with no time spent. \
             Held by a priest of a dark god only, and answered only while your god hears you"
        ),
    }
}
