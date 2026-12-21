//! What cells not seen give the drawing of the cells seen (spec/04-perception.md "The
//! perception snapshot"), read from the true level when a frame is drawn, never per turn: a wall
//! not seen shades the floor seen beside it ([`PerceptionView::near_solid`]); a tree or a stone
//! not seen shades the ground seen from the sun or a moon, with only what that shadow's shape
//! needs ([`PerceptionView::hidden_casters`]; a box's shadow, a wall's, is the game's light
//! already); a fire not seen sends its smoke into sight round a corner
//! ([`PerceptionView::hidden_air`]). Nothing of these cells is drawn.

use super::{PerceptionView, SHADE_REACH};
use crate::content::{LevelKind, ShadowShape, TerrainDef, TerrainId};
use crate::geom::Pos;
use crate::light::{Area, ShadowSteps};

/// A thing out of sight whose sky shadow falls on open ground seen
/// ([`PerceptionView::hidden_casters`]): its glyph and heights, never what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HiddenCaster {
    pub pos: Pos,
    /// The glyph the map would draw there (`TerrainDef::glyph_at`), which shapes the shadow.
    pub glyph: char,
    /// Its height in the game, whose shade falls in whole cells (`TerrainDef::height`).
    pub height: u8,
    /// How far its glyph's shadow reaches (`TerrainDef::glyph_shadow_height`).
    pub glyph_height: u8,
    /// How its shadow is drawn, which says what it joins (`TerrainDef::shadow`).
    pub shadow: ShadowShape,
    /// How its drawn shadow's height varies (`TerrainDef::height_noise`).
    pub height_noise: u8,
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

/// A cell not seen near open ground seen whose air may drift into sight
/// ([`PerceptionView::hidden_air`]): the terrain the air comes from, or an open cell it passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HiddenAir {
    pub pos: Pos,
    pub terrain: TerrainId,
    /// Whether air passes it (walkable or see-through).
    pub open: bool,
}

impl PerceptionView<'_> {
    /// The terrain at `p` if the player does not see it.
    fn unseen(&self, p: Pos) -> Option<(TerrainId, &TerrainDef)> {
        let t = *self.level.terrain.get(p).filter(|_| !self.is_visible(p))?;
        Some((t, self.content.terrain(t)))
    }

    /// Whether `p` is a cell seen that is not opaque.
    fn open_seen(&self, p: Pos) -> bool {
        self.is_visible(p) && !self.level.is_opaque(self.content, p)
    }

    /// The box about the cells seen, `margin` more each way, on the level.
    fn seen_area(&self, margin: i32) -> Option<Area> {
        let cells = self.snapshot.visible_cells.iter().copied();
        Area::around(cells, margin, self.level.width(), self.level.height())
    }

    /// The solid cells (neither walkable nor see-through) the player does not see within
    /// [`SHADE_REACH`] of an open cell they see, from the true level, in position order: they
    /// shade the cells seen beside them. An object standing in the open (a tree, a stone: what
    /// stands up on its ground, set in no wall) is none, as it is none in sight. Each cell of the
    /// open cells' box is looked at once: the reach is marked down each column, then read across
    /// the columns, in position order (by x, then y).
    pub fn near_solid(&self) -> Vec<Pos> {
        let terrain = |p: Pos| self.level.terrain.get(p).copied();
        let solid = |p: Pos| {
            self.unseen(p).is_some_and(|(t, def)| {
                let object = def.stands_up()
                    && crate::ground::wall_beside(self.content, t, p, terrain).is_none();
                !def.walkable && !def.transparent && !object
            })
        };
        let open: Vec<Pos> = (self.snapshot.visible_cells.iter().copied())
            .filter(|&p| !self.level.is_opaque(self.content, p))
            .collect();
        let Some(&first) = open.first() else {
            return Vec::new();
        };
        let r = SHADE_REACH;
        let (lo, hi) = open.iter().fold((first, first), |(lo, hi), p| {
            let lo = Pos::new(lo.x.min(p.x), lo.y.min(p.y));
            (lo, Pos::new(hi.x.max(p.x), hi.y.max(p.y)))
        });
        let (x0, y0, x1) = (lo.x - r, lo.y - r, hi.x + r);
        let h = hi.y + r - y0 + 1;
        let at = |x: i32, y: i32| ((x - x0) * h + (y - y0)) as usize;
        // Within the reach down its column of an open cell seen (the box pads every column).
        let mut column = vec![false; at(x1 + 1, y0)];
        for p in &open {
            let i = at(p.x, p.y);
            column[i - r as usize..=i + r as usize].fill(true);
        }
        let mut cells = Vec::new();
        for x in x0..=x1 {
            let across = (x - r).max(x0)..=(x + r).min(x1);
            for y in y0..y0 + h {
                let p = Pos::new(x, y);
                if across.clone().any(|c| column[at(c, y)]) && solid(p) {
                    cells.push(p);
                }
            }
        }
        cells
    }

    /// The cells the player does not see whose sky shadow, drawn by their glyph, falls on an open
    /// cell they see under the sky, in position order: from the sun and each moon that shines,
    /// each cell not seen within the tallest glyph's shadow of the cells seen walks its own
    /// shadow. None on the overworld, where nothing casts its glyph's shadow.
    pub fn hidden_casters(&self) -> Vec<HiddenCaster> {
        let sky = self.snapshot.sky.as_ref();
        let (Some(sky), Some(Area { min, max })) = (
            sky.filter(|_| self.level.record.kind != LevelKind::Overworld),
            self.seen_area(0),
        ) else {
            return Vec::new();
        };
        let tallest = (self.content.terrain_defs().iter())
            .map(|t| t.glyph_shadow_height())
            .max()
            .unwrap_or(0);
        let sun = sky.sun.is_up().then_some(sky.sun.shadow);
        let shadows = sun
            .into_iter()
            .chain(sky.moons.iter().filter(|m| m.shines()).map(|m| m.shadow));
        let lit = |p: Pos| self.open_seen(p) && !self.level.roofed_at(self.content, p);
        let mut casters = Vec::new();
        for shadow in shadows {
            // Where a cell whose shadow reaches a cell seen can stand.
            let (dx, dy) = ShadowSteps::new(shadow, tallest).last().unwrap_or((0, 0));
            for y in min.y - dy.max(0)..=max.y - dy.min(0) {
                for x in min.x - dx.max(0)..=max.x - dx.min(0) {
                    let q = Pos::new(x, y);
                    let Some((_, def)) = self.unseen(q) else {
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
                            shadow: def.shadow,
                            height_noise: def.height_noise,
                        });
                    }
                }
            }
        }
        casters.sort_unstable();
        casters.dedup();
        casters
    }

    /// The cells the player does not see within the air's reach (`AirGlow::reach`) of an open
    /// cell they see whose terrain gives air, and the open cells not seen within the reach of
    /// those, in position order. None on the overworld, which holds no air.
    pub fn hidden_air(&self) -> Vec<HiddenAir> {
        let air = self.content.air_glow();
        let r = i32::from(air.reach());
        let area = self.seen_area(r);
        let Some(Area { min, max }) =
            area.filter(|_| self.level.record.kind != LevelKind::Overworld && r > 0)
        else {
            return Vec::new();
        };
        let around = move |p: Pos| {
            (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| Pos::new(p.x + dx, p.y + dy)))
        };
        let hidden = |p: Pos| {
            let (terrain, def) = self.unseen(p)?;
            Some(HiddenAir {
                pos: p,
                terrain,
                open: def.walkable || def.transparent,
            })
        };
        let gives = |a: &HiddenAir| air.terrain(a.terrain).is_some();
        // The few cells giving air first, each then asked for open ground seen about it.
        let sources = (min.y..=max.y)
            .flat_map(|y| (min.x..=max.x).map(move |x| Pos::new(x, y)))
            .filter(|&p| {
                hidden(p).is_some_and(|a| gives(&a)) && around(p).any(|q| self.open_seen(q))
            });
        let mut cells: Vec<HiddenAir> = (sources.flat_map(around))
            .filter_map(hidden)
            .filter(|a| a.open || gives(a))
            .collect();
        cells.sort_unstable();
        cells.dedup();
        cells
    }
}
