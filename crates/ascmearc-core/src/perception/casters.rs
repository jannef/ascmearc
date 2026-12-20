//! The casters out of sight (spec/04-perception.md "The perception snapshot"): a tree or a stone
//! the player does not see still shades the ground they see from the sun or a moon, so the
//! snapshot holds each cell not seen whose shadow, drawn by its glyph, falls on open ground seen
//! under the sky, with only what that shadow's shape needs; nothing of it is drawn. A box's
//! shadow (a wall's) is the game's light already. A fire not seen likewise sends its smoke into
//! sight round a corner, so the snapshot holds it and the open cells between ([`hidden_air`]).

use super::Viewing;
use super::seeing::Seeing;
use crate::content::{ShadowShape, TerrainId};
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

/// A cell not seen near open ground seen whose air may drift into sight ([`hidden_air`]): the
/// terrain the air comes from, or an open cell it passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HiddenAir {
    pub pos: Pos,
    pub terrain: TerrainId,
    /// Whether air passes it (walkable or see-through).
    pub open: bool,
}

/// The cells not seen within the air's reach (`AirGlow::reach`) of an open cell seen whose
/// terrain gives air, and the open cells not seen within the reach of those, in position order.
/// None on the overworld, which holds no air.
pub(super) fn hidden_air(v: &Viewing, seeing: &Seeing) -> Vec<HiddenAir> {
    let air = v.content.air_glow();
    let r = i32::from(air.reach());
    if v.overworld || r == 0 {
        return Vec::new();
    }
    let around = move |p: Pos| {
        (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| Pos::new(p.x + dx, p.y + dy)))
    };
    let hidden = |p: Pos| {
        let t = *v.level.terrain.get(p).filter(|_| !seeing.is_visible(p))?;
        let def = v.content.terrain(t);
        Some(HiddenAir {
            pos: p,
            terrain: t,
            open: def.walkable || def.transparent,
        })
    };
    let gives = |a: &HiddenAir| air.terrain(a.terrain).is_some();
    let (width, height) = (v.level.width(), v.level.height());
    let Some(Area { min, max }) =
        Area::around(seeing.visible_cells.iter().copied(), r, width, height)
    else {
        return Vec::new();
    };
    // The few cells giving air first, each then asked for open ground seen about it.
    let open_seen = |p: Pos| seeing.is_visible(p) && !v.is_opaque(p);
    let sources = (min.y..=max.y)
        .flat_map(|y| (min.x..=max.x).map(move |x| Pos::new(x, y)))
        .filter(|&p| hidden(p).is_some_and(|a| gives(&a)) && around(p).any(open_seen));
    let mut cells: Vec<HiddenAir> = (sources.flat_map(around))
        .filter_map(hidden)
        .filter(|a| a.open || gives(a))
        .collect();
    cells.sort_unstable();
    cells.dedup();
    cells
}
