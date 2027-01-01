//! What the faith talents do, in the wiki's words (`ascmearc_simulation::talent::FaithEffect`): one
//! arm a variant, beside the area's enum and sum in `ascmearc-simulation/src/talent/faith.rs`.

use super::super::util::stat_name;

use ascmearc_simulation::talent::FaithEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(effect: &FaithEffect) -> String {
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
        FaithEffect::EvilDeedsPercent { value } => {
            format!("every deed that pulls you toward evil pulls {value} % harder")
        }
        FaithEffect::LayOnHands {
            heal_per_mana,
            shield_seconds,
        } => format!(
            "active (the time of a cast): spends all the mana you hold and gives back \
             {heal_per_mana} hit points for each point spent, by magic (bleeding stops); \
             refused, taking no time, with no mana; healing past your maximum becomes a \
             shield of that many temporary hit points for {shield_seconds} seconds"
        ),
        FaithEffect::Smite {
            mana_percent,
            per_mana,
            sides,
            aim,
            unholy,
        } => {
            let aim = aim.map_or_else(String::new, |stat| {
                format!(", your {} modifier added to hit", stat_name(stat))
            });
            let unholy = match unholy {
                0 => String::new(),
                n => format!(
                    ", and {n}d{sides} more against the \
                     [unholy](creature-traits.md#trait-unholy)"
                ),
            };
            format!(
                "active (the time of a melee attack), in a direction: spends {mana_percent} % \
                 of the mana you hold (rounded down; none while you rage, or when that is under \
                 {per_mana}), and the blow does 1d{sides} more damage per {per_mana} mana \
                 spent{unholy}{aim}; with too little mana it still lands"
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
    }
}
