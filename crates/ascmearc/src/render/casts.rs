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
use ascmearc_core::Pos;
use ascmearc_core::content::ShadowShape;
use ascmearc_core::light::ShadowSteps;
use ascmearc_core::object::Stack;
use ascmearc_core::perception::{CellView, HiddenCaster, PerceptionView};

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
#[derive(Clone, Copy)]
pub struct Caster {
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
pub fn caster(view: &PerceptionView<'_>, hidden: &[HiddenCaster], p: Pos) -> Option<Caster> {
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

/// How the casters the player knows (`caster`, by the cell) shade the ground of `p`, a cell seen,
/// from the sky (whose shadow per unit of height is `shadow`) by the game's rule
/// (`Sunlight::compute`), whatever stands on it. `Some(true)`: whole cells, as one of them casts a
/// box, or a glyph off the grid the GPU draws (where `drawn` is false: the GPU finds no caster
/// there). `Some(false)`: only glyphs on the grid, whose shapes the GPU draws. `None`: none does.
pub fn ground_shade(
    view: &PerceptionView<'_>,
    caster: impl Fn(Pos) -> Option<Caster>,
    p: Pos,
    shadow: [i16; 2],
    drawn: impl Fn(Pos) -> bool,
) -> Option<bool> {
    let CellView::Visible(terrain) = view.cell(p) else {
        return None;
    };
    let def = view.content().terrain(terrain);
    let ground = def.ground.filter(|_| def.stands_up());
    let own = ground.map_or(def.height, |g| view.content().terrain(g).height);
    let steps = ShadowSteps::new(shadow, view.content().tallest_terrain());
    let mut shaped = None;
    for (k, (dx, dy)) in steps.enumerate() {
        let q = Pos::new(p.x - dx, p.y - dy);
        let Some(c) = caster(q) else {
            continue;
        };
        if c.height > own && k < ShadowSteps::new(shadow, c.height - own).len() {
            if c.glyph_height == 0 || !bare(view, q) || !drawn(q) {
                return Some(true);
            }
            shaped = Some(false);
        }
    }
    shaped
}
