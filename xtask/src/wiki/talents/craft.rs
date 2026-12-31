//! What the craft talents do, in the wiki's words (`ascmearc_simulation::talent::CraftEffect`): one
//! arm a variant, beside the area's enum and sum in `ascmearc-simulation/src/talent/craft.rs`.

use ascmearc_simulation::talent::CraftEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(effect: &CraftEffect) -> String {
    match effect.clone() {
        CraftEffect::Fletcher {
            check,
            count_times,
            time_percent,
        } => format!(
            "[fletching](skill-uses.md#fletching) takes {time_percent} % of its time, +{check} on its \
             check, {count_times} times the arrows or bolts after the check, and they are plain \
             at any Woodcraft"
        ),
    }
}
