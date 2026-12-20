//! The casters out of sight (spec/04-perception.md "The perception snapshot"): a tree or a stone
//! the player does not see still shades the ground they see from the sun or a moon, so the
//! snapshot holds each cell not seen whose shadow, drawn by its glyph, falls on open ground seen
//! under the sky, with only what that shadow's shape needs; nothing of it is drawn. A box's
//! shadow (a wall's) is the game's light already.

use super::Viewing;
use super::seeing::Seeing;
use crate::content::ShadowShape;
use crate::geom::Pos;
use crate::light::{Area, ShadowSteps};

/// A thing out of sight whose sky shadow falls on open ground seen: its glyph and heights, never
/// what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HiddenCaster {
    pub pos: Pos,
    /// The glyph the map would draw there (`TerrainDef::glyph_at`), which shapes the shadow.
    pub glyph: char,
    /// Its height in the game, whose shade falls in whole cells (`TerrainDef::height`).
    pub height: u8,
    /// How far its glyph's shadow reaches (`TerrainDef::glyph_shadow_height`).
    pub glyph_height: u8,
    /// Whether its shadow joins the plants' beside it (`ShadowShape::Canopy`).
    pub joins: bool,
}

/// A creature the player does not see whose shadow may fall on a cell they see, from a light or
/// at its feet ([`UNSEEN_CAST_REACH`]): where it stands and the glyph that shapes the shadow,
/// never what it is. The invisible cast none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnseenCaster {
    pub pos: Pos,
    pub glyph: char,
}

/// The farthest a creature's shadow falls from it, in cells (the client's
/// `light_sources::REACH`, rounded down: the cells within it by Chebyshev distance).
pub(super) const UNSEEN_CAST_REACH: i32 = 3;

/// The cells not seen whose sky shadow, drawn by their glyph, falls on an open cell seen under
/// the sky, in position order: from the sun and each moon that shines, each cell not seen within
/// the tallest glyph's shadow of the cells seen walks its own shadow. None on the overworld,
/// where nothing casts its glyph's shadow.
pub(super) fn hidden(v: &Viewing, seeing: &Seeing) -> Vec<HiddenCaster> {
    let Some(sky) = v.sky.as_ref().filter(|_| !v.overworld) else {
        return Vec::new();
    };
    let (width, height) = (v.level.width(), v.level.height());
    let Some(Area { min, max }) =
        Area::around(seeing.visible_cells.iter().copied(), 0, width, height)
    else {
        return Vec::new();
    };
    let tallest = (v.content.terrain_defs().iter())
        .map(|t| t.glyph_shadow_height())
        .max()
        .unwrap_or(0);
    let sun = sky.sun.is_up().then_some(sky.sun.shadow);
    let shadows = sun
        .into_iter()
        .chain(sky.moons.iter().filter(|m| m.shines()).map(|m| m.shadow));
    let lit = |p: Pos| seeing.is_visible(p) && !v.is_opaque(p) && v.exposed(p);
    let mut casters = Vec::new();
    for shadow in shadows {
        // Where a cell whose shadow reaches a cell seen can stand.
        let (dx, dy) = ShadowSteps::new(shadow, tallest).last().unwrap_or((0, 0));
        for y in min.y - dy.max(0)..=max.y - dy.min(0) {
            for x in min.x - dx.max(0)..=max.x - dx.min(0) {
                let q = Pos::new(x, y);
                let Some(def) = v.terrain(q).filter(|_| !seeing.is_visible(q)) else {
                    continue;
                };
                let glyph_height = def.glyph_shadow_height();
                if ShadowSteps::new(shadow, glyph_height)
                    .any(|(dx, dy)| lit(Pos::new(x + dx, y + dy)))
                {
                    casters.push(HiddenCaster {
                        pos: q,
                        glyph: def.glyph_at(q),
                        height: def.height,
                        glyph_height,
                        joins: def.shadow == ShadowShape::Canopy,
                    });
                }
            }
        }
    }
    casters.sort_unstable();
    casters.dedup();
    casters
}
