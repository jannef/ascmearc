//! What casts shadows on the map, as the player perceives it (#3519, #3600): the raw facts the
//! GPU shapes the drop shadows and the sky's shadows from (`sky_shadow.wgsl`;
//! `docs/dev/rendering.md` "Sun and moon shadows").
//!
//! A cell's glyph casts by its terrain's `shadow` ([`ShadowShape`]): a wall's (`box`) shadow is
//! the game's, whole cells the GPU softens (`compose_light.wgsl`); a tree's, a post's, or a
//! stone's (`glyph`) is its glyph's ink cast away from the sun by its height, a fixture's at
//! least a cell. What stands on an open cell seen (an item, a chest, a fixture) casts a drop
//! shadow; an item, a chest, and a creature cast none from the sky. A cell not seen casts as the
//! snapshot's hidden casters have it, which hold the truth wherever that shadow falls in sight.

use crate::frontend::CAST_DROP;
use ascmearc_core::Pos;
use ascmearc_core::content::{ShadowShape, TerrainDef, TerrainId};
use ascmearc_core::light::ShadowSteps;
use ascmearc_core::perception::{CellView, PerceptionView};

/// The byte of `frontend::Solid::casts` for the glyph drawn at `p`: its height for the sky's
/// shadows in quarter cells, and whether it casts a drop shadow.
pub fn cast(view: &PerceptionView<'_>, p: Pos) -> u8 {
    let Some((t, seen)) = caster(view, p) else {
        return 0;
    };
    let def = view.content().terrain(t);
    let lying = !view.objects(p).is_empty() || view.chest_at(p).is_some();
    let drop = seen && (def.stands_up() || lying);
    let quarters = if casts_glyph(view, p, def) {
        def.glyph_shadow_height()
            .saturating_mul(4)
            .min(CAST_DROP - 1)
    } else {
        0
    };
    quarters | if drop { CAST_DROP } else { 0 }
}

/// The terrain at `p` that casts, and whether it is seen: the one seen, else a hidden caster
/// (`PerceptionView::hidden_casters`), else the one remembered.
fn caster(view: &PerceptionView<'_>, p: Pos) -> Option<(TerrainId, bool)> {
    let hidden = view.hidden_casters();
    let hidden = (hidden.binary_search_by_key(&p, |&(q, _)| q).ok()).map(|i| (hidden[i].1, false));
    match view.cell(p) {
        CellView::Visible(t) => Some((t, true)),
        CellView::Remembered(t) => hidden.or(Some((t, false))),
        CellView::Unknown => hidden,
    }
}

/// Whether the glyph drawn at `p`, of terrain `def`, casts its shape from the sky: a `glyph`
/// terrain's with no item or chest on it (the glyph drawn over them is theirs, which casts a
/// drop shadow alone).
fn casts_glyph(view: &PerceptionView<'_>, p: Pos, def: &TerrainDef) -> bool {
    def.shadow != ShadowShape::Box && view.objects(p).is_empty() && view.chest_at(p).is_none()
}

/// Whether the game's shadow on `p` from the sky (whose shadow per unit of height is `shadow`)
/// is drawn as it is, whole cells: some cell toward the sun that shades `p` by the game's rule
/// (`Sunlight::compute`) is known to cast a box, or a glyph off the grid the GPU draws (where
/// `drawn` is false: the GPU finds no caster there), or none known casts its glyph (a cause the
/// player has not seen). Where only glyphs on the grid cast it the GPU draws their shapes.
pub fn shaded_whole(
    view: &PerceptionView<'_>,
    p: Pos,
    shadow: [i16; 2],
    drawn: impl Fn(Pos) -> bool,
) -> bool {
    let content = view.content();
    let height = |q: Pos| caster(view, q).map(|(t, _)| content.terrain(t));
    let own = height(p).map_or(0, |def| def.height);
    let steps = ShadowSteps::new(shadow, content.tallest_terrain());
    let mut shaped = false;
    for (k, (dx, dy)) in steps.enumerate() {
        let q = Pos::new(p.x - dx, p.y - dy);
        let Some(def) = height(q) else {
            continue;
        };
        if def.height > own && k < ShadowSteps::new(shadow, def.height - own).len() {
            if !casts_glyph(view, q, def) || !drawn(q) {
                return true;
            }
            shaped = true;
        }
    }
    !shaped
}
