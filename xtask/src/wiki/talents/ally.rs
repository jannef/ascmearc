//! What the ally talents do, in the wiki's words (`ascmearc_core::talent::AllyEffect`, #1495): one
//! arm a variant, beside the area's enum and sum in `ascmearc-core/src/talent/ally.rs`.

use crate::wiki::util::signed;
use ascmearc_core::content::Content;
use ascmearc_core::talent::AllyEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &AllyEffect) -> String {
    let status = |id: &str| {
        (content.status_id(id)).map_or_else(|| id.to_string(), |s| content.status(s).name.clone())
    };
    match effect.clone() {
        AllyEffect::AllyMod { to_hit, protection } => {
            let mut gets = Vec::new();
            if to_hit != 0 {
                gets.push(format!("to-hit {} on their attacks", signed(to_hit)));
            }
            if protection != 0 {
                gets.push(format!("Protection {}", signed(protection)));
            }
            if gets.is_empty() {
                String::new()
            } else {
                format!("your allies get {}", gets.join(" and "))
            }
        }
        AllyEffect::AllyShare { percent } => {
            format!("an ally's kill pays you {percent} % of what your own blow would")
        }
        AllyEffect::SummonBias { tag, weight } => match weight {
            0 => format!(
                "a summon spell never calls a creature tagged `{tag}` while another may come"
            ),
            n => format!("a summon spell calls a creature tagged `{tag}` {n} times as often"),
        },
        AllyEffect::Sic {
            status: id,
            blows,
            range,
        } => format!(
            "active (the time of a wait), at a creature you see within {range} cells that is \
             hostile to you: your companion hunts it, and is {} ({blows} degrees): half again as \
             fast, and each hit a critical with no confirmation, a degree each",
            status(&id)
        ),
    }
}
