//! The casters out of sight (spec/04-perception.md "The perception snapshot"): a tree or a stone
//! the player does not see still shades the ground they see from the sun or a moon, so the
//! snapshot holds each cell not seen whose shadow, drawn by its glyph, falls on open ground seen
//! under the sky, with only what that shadow's shape needs; nothing of it is drawn. A box's
//! shadow (a wall's) is the game's light already.

use super::seeing::Seeing;
use super::{Sight, Viewing};
use crate::geom::Pos;
use crate::light::ShadowSteps;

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
}

/// The cells not seen whose sky shadow, drawn by their glyph, falls on an open cell seen under
/// the sky, in position order: walked back from each such cell toward the sun and each moon that
/// shines, as far as the tallest glyph's shadow reaches. None on the overworld, where nothing
/// casts its glyph's shadow.
pub(super) fn hidden(v: &Viewing, seeing: &Seeing) -> Vec<HiddenCaster> {
    let Some(sky) = v.sky.as_ref().filter(|_| !v.overworld) else {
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
    let seen = |p: Pos| seeing.sight.get(p).is_some_and(|s| *s != Sight::Hidden);
    let open = (seeing.visible_cells.iter().copied()).filter(|&p| !v.is_opaque(p) && v.exposed(p));
    let open: Vec<Pos> = open.collect();
    let mut casters = Vec::new();
    for shadow in shadows {
        for p in &open {
            for (k, (dx, dy)) in ShadowSteps::new(shadow, tallest).enumerate() {
                let q = Pos::new(p.x - dx, p.y - dy);
                let Some(def) = v.terrain(q) else {
                    continue;
                };
                let glyph_height = def.glyph_shadow_height();
                if !seen(q) && k < ShadowSteps::new(shadow, glyph_height).len() {
                    casters.push(HiddenCaster {
                        pos: q,
                        glyph: def.glyph_at(q),
                        height: def.height,
                        glyph_height,
                    });
                }
            }
        }
    }
    casters.sort_unstable();
    casters.dedup();
    casters
}
