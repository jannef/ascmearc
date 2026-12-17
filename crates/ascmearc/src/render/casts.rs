//! What casts shadows on the map, as the player perceives it (#3519, #3600): the raw facts the
//! console's shader shapes the drop shadows and the sky's shadows from (`console.wgsl`'s
//! `drop_at`, `cast_at`; `docs/dev/rendering.md` "Sun and moon shadows").
//!
//! A cell's glyph casts by its terrain's `shadow` ([`ShadowShape`]): a wall's (`box`) shadow is
//! the game's, whole cells the GPU softens (`compose_light.wgsl`); a tree's, a post's, or a
//! window's (`glyph`, `hull`) is its glyph cast away from the sun by its height. What stands on
//! an open cell seen (an item, a chest, a fixture) casts a drop shadow, and from the sky a
//! fixture's as tall as a creature, an item's or a chest's half that.

use crate::frontend::{CAST_DROP, CAST_HULL};
use ascmearc_core::Pos;
use ascmearc_core::content::ShadowShape;
use ascmearc_core::light::ShadowSteps;
use ascmearc_core::perception::{CellView, PerceptionView};

/// The byte of `frontend::Solid::casts` for the glyph drawn at `p`: its height for the sky's
/// shadows in quarter cells, whether its hull casts, and whether it casts a drop shadow.
pub fn cast(view: &PerceptionView<'_>, p: Pos) -> u8 {
    let (t, seen) = match view.cell(p) {
        CellView::Visible(t) => (t, true),
        CellView::Remembered(t) => (t, false),
        CellView::Unknown => return 0,
    };
    let def = view.content().terrain(t);
    let fixture = def.ground.is_some() && !def.walkable;
    let lying = !view.objects(p).is_empty() || view.chest_at(p).is_some();
    let drop = seen && (fixture || lying);
    let mut quarters = 0;
    if def.shadow != ShadowShape::Box {
        quarters = def
            .height
            .saturating_mul(4)
            .max(if fixture { 4 } else { 0 });
    }
    if seen && lying {
        quarters = quarters.max(2);
    }
    let hull = if def.shadow == ShadowShape::Hull {
        CAST_HULL
    } else {
        0
    };
    quarters.min(CAST_HULL - 1) | hull | if drop { CAST_DROP } else { 0 }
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
    let height = |q: Pos| match view.cell(q) {
        CellView::Visible(t) | CellView::Remembered(t) => Some(content.terrain(t)),
        CellView::Unknown => None,
    };
    let own = height(p).map_or(0, |def| def.height);
    let steps = ShadowSteps::new(shadow, content.tallest_terrain());
    let mut shaped = false;
    for (k, (dx, dy)) in steps.enumerate() {
        let Some(def) = height(Pos::new(p.x - dx, p.y - dy)) else {
            continue;
        };
        if def.height > own && k < ShadowSteps::new(shadow, def.height - own).len() {
            if def.shadow == ShadowShape::Box || !drawn(Pos::new(p.x - dx, p.y - dy)) {
                return true;
            }
            shaped = true;
        }
    }
    !shaped
}
