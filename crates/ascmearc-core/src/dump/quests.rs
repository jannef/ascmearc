//! The `quests` layer: the quest log, the errand first, then the active quests.

use super::*;

/// The player's quest log, one quest a line: its name, whether it is active or done, its giver
/// (the errand's: `errand`, nobody's), what it asks, and how far it has got.
pub(super) fn quest_rows(view: &PerceptionView<'_>, code: &str) -> Vec<String> {
    let content = view.content();
    let said = |msg| crate::messages::msg_in(content, code, msg);
    (view.quests().iter())
        .map(|q| {
            let stage = match (q.active, q.failed) {
                (true, _) => "active",
                (false, true) => "failed",
                (false, false) => "done",
            };
            let status = if q.active {
                format!(" {}", said(&q.status))
            } else {
                String::new()
            };
            // A quarrel's wizards and where each stands (`world/people/quarrel.rs`).
            let sides: Vec<String> = (q.sides.iter())
                .map(|(name, side)| format!("{name} {}", side.id()))
                .collect();
            let sides = match sides.is_empty() {
                true => String::new(),
                false => format!(" [{}]", sides.join(", ")),
            };
            // The errand (`world/people/errand.rs`): no quest, nobody's.
            let from = match &q.giver {
                Some(giver) => {
                    format!(
                        "{stage}, from {}",
                        crate::messages::arg_in(content, code, giver, "the")
                    )
                }
                None => q.kind.id().to_string(),
            };
            format!(
                "{} ({from}): {}{status}{sides}",
                crate::messages::arg_in(content, code, &q.name, "bare"),
                said(&q.objective)
            )
        })
        .collect()
}

/// The player's quest log: `[{"id", "name", "kind", "active", "completed", "giver",
/// "objective", "target", "status"}]`, the errand first, then active quests (`target`: what a
/// rolled quest drew, else null; `giver` null for the errand).
pub(super) fn quests_json(view: &PerceptionView<'_>, code: &str) -> Value {
    let content = view.content();
    let said = |msg| crate::messages::msg_in(content, code, msg);
    (view.quests().iter())
        .map(|q| {
            json!({
                "id": q.id,
                "name": crate::messages::arg_in(content, code, &q.name, "bare"),
                "kind": q.kind.id(),
                "active": q.active,
                "failed": q.failed,
                "completed": q.completed,
                "giver": (q.giver.as_ref())
                    .map(|g| crate::messages::arg_in(content, code, g, "the")),
                "objective": said(&q.objective),
                "target": q.target,
                "status": said(&q.status),
            })
        })
        .collect()
}
