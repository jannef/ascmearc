//! What casts shadows on the map, as the player perceives it: the raw facts the
//! GPU shapes the drop shadows and the sky's shadows from (`sky_shadow.wgsl`;
//! `docs/dev/rendering.md` "Light").
//!
//! A cell's glyph casts by its terrain's `shadow` (`ShadowShape`): a wall's (`box`) shadow is
//! the game's, whole cells the GPU softens (`compose_light.wgsl`); a tree's, a post's, or a
//! stone's (`glyph`) is its glyph's ink cast away from the sun by its height, the game's own;
//! a plant's (`canopy`) joins the plants' beside it, so a forest casts one skyline, and a
//! fence's (`run`) the run's beside it, while things and creatures side by side keep their own
//! shapes.
//! What stands on an open cell seen (an item, a chest, a fixture) casts a drop shadow; an item,
//! a chest, and a creature cast none from the sky. A cell not seen casts as the hidden casters
//! (`PerceptionView::hidden_casters`, read when the frame is drawn) have it, which hold the truth
//! wherever that shadow falls in sight.

use crate::frontend::{CAST_DROP, CAST_JOIN};
use ascmearc_simulation::Pos;
use ascmearc_simulation::content::ShadowShape;
use ascmearc_simulation::object::Stack;
use ascmearc_simulation::perception::{CellView, HiddenCaster, PerceptionView};

/// The byte of `frontend::Solid::casts` for the glyph drawn at `p`: its height for the sky's
/// shadows in quarter cells (the game's own unit), what that shadow joins (a plant's or a run's,
/// drawn as itself: no creature's glyph over it), and whether it casts a drop shadow; and its
/// byte of `Solid::height_noise`. `top` is the pile's top as drawn (`ui::held::Held::top`).
pub fn cast(
    view: &PerceptionView<'_>,
    hidden: &[HiddenCaster],
    p: Pos,
    top: Option<&Stack>,
) -> (u8, u8) {
    let Some(c) = caster(view, hidden, p) else {
        return (0, 0);
    };
    let lying = top.is_some() || view.chest_at(p).is_some();
    let drop = c.seen && (c.stands_up || lying);
    let quarters = if lying {
        0
    } else {
        c.glyph_height.min(CAST_JOIN - 1)
    };
    let group = match c.shadow {
        _ if lying || view.actor_at(p).is_some() => 0,
        ShadowShape::Canopy => 1,
        ShadowShape::Run => 2,
        ShadowShape::Box | ShadowShape::Glyph => 0,
    };
    let casts = quarters | (group * CAST_JOIN) | if drop { CAST_DROP } else { 0 };
    (casts, c.height_noise)
}

/// What casts at a cell as the player knows it.
struct Caster {
    /// The game's height, which shades whole cells.
    height: u8,
    /// How far its glyph's shadow reaches (`TerrainDef::glyph_shadow_height`): 0 for a box.
    glyph_height: u8,
    /// Whether it stands up, which casts a drop shadow where seen.
    stands_up: bool,
    /// How its shadow is drawn, which says what it joins.
    shadow: ShadowShape,
    height_noise: u8,
    seen: bool,
}

/// The caster at `p`: the terrain seen, else one of the `hidden` casters
/// (`PerceptionView::hidden_casters`), else the terrain remembered.
fn caster(view: &PerceptionView<'_>, hidden: &[HiddenCaster], p: Pos) -> Option<Caster> {
    let of = |t, seen| {
        let def = view.content().terrain(t);
        Some(Caster {
            height: def.height,
            glyph_height: def.glyph_shadow_height(),
            stands_up: def.stands_up(),
            shadow: def.shadow,
            height_noise: def.height_noise,
            seen,
        })
    };
    let unseen = || {
        let i = hidden.binary_search_by_key(&p, |c| c.pos).ok()?;
        Some(Caster {
            height: hidden[i].height,
            glyph_height: hidden[i].glyph_height,
            stands_up: false,
            shadow: hidden[i].shadow,
            height_noise: hidden[i].height_noise,
            seen: false,
        })
    };
    match view.cell(p) {
        CellView::Visible(t) => of(t, true),
        CellView::Remembered(t) => unseen().or_else(|| of(t, false)),
        CellView::Unknown => unseen(),
    }
}

/// Whether no item or chest lies at `p`: the glyph drawn over them is theirs, which casts a drop
/// shadow alone, never its terrain's from the sky.
fn bare(view: &PerceptionView<'_>, p: Pos) -> bool {
    view.objects(p).is_empty() && view.chest_at(p).is_none()
}

/// Whether the player knows a thing at `p` whose glyph's ink casts its shadow, and it is drawn.
pub fn shaped(view: &PerceptionView<'_>, p: Pos) -> bool {
    caster(view, &[], p).is_some_and(|c| c.glyph_height > 0) && bare(view, p)
}

/// How tall what casts at `p` stands, in quarter cells, as `frontend::Casters` has it: below 0 for a glyph whose shadow's shape the GPU draws (where `shaped`),
/// above for what shades whole cells, a box or any other glyph.
pub fn shade_height(
    view: &PerceptionView<'_>,
    hidden: &[HiddenCaster],
    p: Pos,
    shaped: bool,
) -> i32 {
    caster(view, hidden, p).map_or(0, |c| {
        let shaped = shaped && c.glyph_height > 0 && bare(view, p);
        i32::from(c.height) * if shaped { -1 } else { 1 }
    })
}
