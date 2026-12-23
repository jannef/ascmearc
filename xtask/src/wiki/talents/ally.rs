//! What the ally talents do, in the wiki's words (`ascmearc_simulation::talent::AllyEffect`): one
//! arm a variant, beside the area's enum and sum in `ascmearc-simulation/src/talent/ally.rs`.

use crate::wiki::util::signed;
use ascmearc_simulation::content::{Content, Ref, StatusDef};
use ascmearc_simulation::talent::AllyEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &AllyEffect) -> String {
    let status = |id: &Ref<StatusDef>| content.status(id.id()).name.clone();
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
