//! The `locations`, `traps`, `ground`, and `fire` layers: what the player knows of the world.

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

/// The `fire` layer: every burning cell the player sees (`PerceptionView::blazes`), in position
/// order, with the terrain it was by id, how long ago it caught, and how long it burns on by that
/// terrain's `burn`: `(12, 5) tall_grass caught 6 s ago, out in 12 s`; then every cell in sight
/// waiting beside it to catch (`PerceptionView::catches`): `(13, 5) grass catches in 34 s`;
/// `no fire in sight`.
pub(super) fn fire_rows(view: &PerceptionView<'_>) -> Vec<String> {
    let content = view.content();
    let now = view.time().seconds();
    let rows: Vec<String> = (view.blazes().into_iter())
        .map(|(p, blaze)| {
            let from = content.terrain(blaze.from);
            let ago = now.saturating_sub(blaze.lit.seconds());
            let burns = from.burn.map_or(0, |b| u64::from(b.burns));
            let left = burns.saturating_sub(ago);
            format!("{p} {} caught {ago} s ago, out in {left} s", from.id)
        })
        .chain(view.catches().into_iter().filter_map(|(p, at)| {
            let crate::perception::CellView::Visible(t) = view.cell(p) else {
                return None;
            };
            let wait = at.seconds().saturating_sub(now);
            Some(format!("{p} {} catches in {wait} s", content.terrain(t).id))
        }))
        .collect();
    if rows.is_empty() {
        vec!["no fire in sight".into()]
    } else {
        rows
    }
}
