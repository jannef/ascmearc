//! What the faith talents do, in the wiki's words (`ascmearc_core::talent::FaithEffect`, #1495): one
//! arm a variant, beside the area's enum and sum in `ascmearc-core/src/talent/faith.rs`.

use super::super::util::stat_name;
use super::resource_name;
use ascmearc_core::content::{Content, SmiteRiderKind};
use ascmearc_core::talent::FaithEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &FaithEffect) -> String {
    let status = |id: &str| {
        (content.status_id(id)).map_or_else(|| id.to_string(), |s| content.status(s).name.clone())
    };
    match effect.clone() {
        FaithEffect::Pilgrim => {
            "temple services cost half (rounded up), and a cure also mends one point of each \
             damaged stat"
                .to_string()
        }
        FaithEffect::LayOnHands { per_level } => {
            format!("active (the time of a cast): {per_level} hit points per level back at once")
        }
        FaithEffect::Avatar { hands_cost_percent } => format!(
            "Lay on hands heals every hit point and cures every status that ticks (bleeding, \
             poison) and every disease, for {hands_cost_percent} % of its cost (at least 1); \
             and Holy wrath's die lands on every creature you hit, not only the unholy"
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
        FaithEffect::SmiteMode {
            mode,
            status: id,
            severity,
            turns,
            difficulty,
        } => {
            let rider = match (mode, turns) {
                (SmiteRiderKind::Banish, ..) => "a creature that was summoned is unmade, dying \
                     there whatever its hit points, your kill as any other; an unholy creature \
                     not summoned takes the Smite's dice twice over (the rest of the blow once); \
                     anyone else, a plain smite"
                    .to_string(),
                (SmiteRiderKind::Fear, Some(turns)) => format!(
                    "the foe checks Willpower (2d12 + its modifier) against {difficulty} plus \
                     your Smite's aim modifier, unless it has no mind or cannot be frightened; \
                     failed, it is {} by you for {turns} turns, fleeing you",
                    status(&id)
                ),
                _ => {
                    let degrees = if severity == 1 { "degree" } else { "degrees" };
                    format!("the foe suffers {severity} {degrees} of {}", status(&id))
                }
            };
            format!(
                "active (the time of a melee attack), in a direction: your Smite's blow (its \
                 dice, aim, and unholy dice), and on a hit that does damage {rider}"
            )
        }
        FaithEffect::HolyWrath { dice } => format!(
            "every melee blow, shot, or throw of yours that hits an unholy creature (the undead \
             and the fiends) rolls {dice} more, of the blow's kind of damage, resisted but never \
             soaked, for no zeal"
        ),
        FaithEffect::Retribution { resource, cost } => format!(
            "a hostile beside you whose melee attack lands a blow on you takes your plain smite \
             back at once (its dice, its aim, and its unholy die), free but for an exertion, spending {cost} {}; with less, or outside the talent's alignment, \
             nothing; an attack it answers is not also riposted",
            resource_name(content, &resource).to_lowercase()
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
