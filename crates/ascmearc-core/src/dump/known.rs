//! The `locations`, `traps`, and `ground` layers: what the player knows of the world.

use super::*;

/// The overworld locations the player knows, one a line by position: `(45, 23) The Hall`; `no
/// known locations` when there are none (and on any other level).
pub(super) fn location_rows(view: &PerceptionView<'_>) -> Vec<String> {
    let rows: Vec<String> = (view.known_locations().into_iter())
        .map(|(p, name)| {
            let name = crate::messages::english_arg(view.content(), &name, "bare");
            format!("{p} {name}")
        })
        .collect();
    if rows.is_empty() {
        vec!["no known locations".into()]
    } else {
        rows
    }
}

/// The traps the player knows on the level, one a line by position: `(12, 5) fireball trap`,
/// `(40, 2) alarm trap (remembered)` when out of sight; `no known traps` when there are none.
/// The `ground` layer: every feature the player sees or remembers, in row order, with the
/// ground it stands on as they know it (`PerceptionView::ground`, else the feature's own
/// default), by terrain id.
pub(super) fn ground_rows(view: &PerceptionView<'_>) -> Vec<String> {
    let content = view.content();
    let mut rows = Vec::new();
    for y in 0..view.height() {
        for x in 0..view.width() {
            let p = Pos::new(x, y);
            let (terrain, seen) = match view.cell(p) {
                CellView::Visible(t) => (t, ""),
                CellView::Remembered(t) => (t, " (remembered)"),
                CellView::Unknown => continue,
            };
            let def = content.terrain(terrain);
            let Some(default) = def.ground else {
                continue;
            };
            let ground = &content.terrain(view.ground(p).unwrap_or(default)).id;
            rows.push(format!("{p} {} on {ground}{seen}", def.id));
        }
    }
    if rows.is_empty() {
        vec!["no known features".into()]
    } else {
        rows
    }
}

pub(super) fn trap_rows(view: &PerceptionView<'_>) -> Vec<String> {
    let content = view.content();
    let rows: Vec<String> = (view.known_traps().into_iter())
        .map(|(p, trap)| {
            let seen = if view.sees_objects_at(p) {
                ""
            } else {
                " (remembered)"
            };
            format!("{p} {}{seen}", content.trap(trap).name)
        })
        .collect();
    if rows.is_empty() {
        vec!["no known traps".into()]
    } else {
        rows
    }
}
