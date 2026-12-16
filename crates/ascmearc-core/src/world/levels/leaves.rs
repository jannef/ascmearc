//! The leaves on the levels (the model is [`crate::leaves`]; #3543): every deciduous plant
//! under the open sky shows the terrain of its phase ([`crate::content::Seasons`]), so sight,
//! shadows, the look, and the name follow the year as any terrain's do.
//!
//! **As the clock moves** ([`World::update_leaves`], with the ice): the sums are brought to the
//! hour (`ice_curve.rs`), and when the phase of a step of lateness has changed, or the player is
//! on another level, every plant of the player's level is shown anew, and the light cached there
//! is dropped (sight passes a bare tree, not one in leaf). **A square of the world** made or
//! loaded shows its plants as the year has them then ([`World::leaves_as_the_year_has_them`]);
//! one stored lets them go back to the plant in leaf, as the generator made it
//! ([`World::let_leaves_go`]), so a stored square keeps no change of theirs. A cave, a dungeon,
//! or a roofed hall keeps its plants as they are. Nothing of this is state but the terrain
//! itself: a world loaded shows the same plants again.

use crate::chunk::{CHUNK, Chunk};
use crate::content::{Content, TerrainId};
use crate::geom::Pos;
use crate::leaves::{self, Leafing};
use crate::time::HOUR;
use crate::world::{LevelState, World, WorldState};

impl LevelState {
    /// Shows each deciduous plant under the open sky in chunk `c` (every loaded cell for `None`)
    /// in its phase of `leafing`, or as the plant in leaf for `None` (module docs); whether any
    /// cell changed.
    pub(in crate::world) fn show_leaves(
        &mut self,
        content: &Content,
        leafing: Option<&Leafing>,
        c: Option<Chunk>,
    ) -> bool {
        let shown = |p: Pos, t: TerrainId| {
            let year = content.terrain(t).leaves.as_ref()?;
            let look = match leafing {
                Some(l) => year.look(l[leaves::lateness(p)], p),
                None => year.own,
            };
            (look != t && self.record_at(p).kind.is_sky_exposed()).then_some((p, look))
        };
        let changes: Vec<(Pos, TerrainId)> = match c {
            Some(c) => {
                let o = c.origin();
                let cells = self.terrain.chunk(c).unwrap_or_default();
                (cells.iter().enumerate())
                    .filter_map(|(i, &t)| {
                        let i = i as i32;
                        shown(Pos::new(o.x + i % CHUNK, o.y + i / CHUNK), t)
                    })
                    .collect()
            }
            None => (self.terrain.iter())
                .filter_map(|(p, &t)| shown(p, t))
                .collect(),
        };
        for &(p, t) in &changes {
            self.put_terrain(content, p, t);
        }
        !changes.is_empty()
    }
}

/// The leaves' phase of each step of lateness at the clock of `state`, bringing the sums of
/// `curves` to its hour; `None` without `[leaves]` in the climate.
fn leafing(
    curves: &mut super::ice_curve::IceCurves,
    state: &WorldState,
    content: &Content,
) -> Option<Leafing> {
    let def = state.climate(content).leaves()?;
    let climate = (state.climate(content), content.sky());
    let sums = curves.leaves_to(climate, state.seed, state.time.seconds() / HOUR)?;
    Some(leaves::leafing(sums, def))
}

/// Shows the plants of the player's level as the year has them at the clock (module docs);
/// what was shown (the level and the phases), and whether any cell changed.
pub(in crate::world) fn bring(
    curves: &mut super::ice_curve::IceCurves,
    state: &mut WorldState,
    content: &Content,
) -> Option<((String, Leafing), bool)> {
    let leafing = leafing(curves, state, content)?;
    let changed = state
        .current_mut()
        .show_leaves(content, Some(&leafing), None);
    Some(((state.current_level.clone(), leafing), changed))
}

impl World {
    /// Brings the plants of the player's level to the clock, when the phase of a step of
    /// lateness has changed or the player is on another level (module docs).
    pub(in crate::world) fn update_leaves(&mut self) {
        let Some(now) = leafing(&mut self.ice_curves, &self.state, &self.content) else {
            return;
        };
        let level = &self.state.current_level;
        if (self.leaves_shown.as_ref()).is_some_and(|(id, l)| *l == now && id == level) {
            return;
        }
        let content = self.content.clone();
        if self
            .state
            .current_mut()
            .show_leaves(&content, Some(&now), None)
        {
            self.lights.forget(&self.state.current_level);
            self.reshaped += 1;
        }
        self.leaves_shown = Some((self.state.current_level.clone(), now));
    }

    /// Shows the plants of chunk `c` of level `id`, made or loaded, as the year has them now.
    pub(in crate::world) fn leaves_as_the_year_has_them(&mut self, id: &str, c: Chunk) {
        let Some(now) = leafing(&mut self.ice_curves, &self.state, &self.content) else {
            return;
        };
        let content = self.content.clone();
        if let Some(level) = self.state.levels.get_mut(id) {
            level.show_leaves(&content, Some(&now), Some(c));
        }
    }

    /// Lets the plants of chunk `c` of level `id` go back to the plant in leaf as the chunk is
    /// stored (module docs).
    pub(in crate::world) fn let_leaves_go(&mut self, id: &str, c: Chunk) {
        let content = self.content.clone();
        if let Some(level) = self.state.levels.get_mut(id) {
            level.show_leaves(&content, None, Some(c));
        }
    }
}
