//! The leaves on the levels (the model is [`crate::leaves`]): every plant with a year
//! under the open sky (the leafy trees and bushes, the grass and flowers) shows the terrain of
//! its prototype's phase ([`crate::content::Seasons`]), so sight, shadows, the glyph, and the
//! name follow the year as any terrain's do, and a feature standing on such a plant (its
//! `ground`) stands on it in that phase; its colour is its prototype's, which the snapshot
//! carries ([`crate::leaves::Seen`]).
//!
//! **Once a game hour** ([`World::update_leaves`], with the ice): the sums are brought to the
//! hour (`ice_curve.rs`) and the ten prototypes' leaves worked out ([`World::leaves_now`], kept
//! for the hour); when a prototype's phase has changed, or the player is on another level, every
//! plant of the player's level is shown anew, as any terrain changes (sight passes a bare
//! tree, not one in leaf). **A square of the world** made or loaded shows its
//! plants as the year has them then ([`World::leaves_as_the_year_has_them`]); one stored lets
//! them go back to the plant in leaf, as the generator made it ([`World::let_leaves_go`]), so a
//! stored square keeps no change of theirs. A cave, a dungeon, or a roofed hall keeps its plants
//! as they are. Nothing of this is state but the terrain itself: a world loaded shows the same
//! plants again.

use crate::chunk::Chunk;
use crate::content::{Content, TerrainId};
use crate::geom::Pos;
use crate::leaves::{self, PROTOTYPES, Phase, Seen};
use crate::light::LightCache;
use crate::time::HOUR;
use crate::world::{LevelState, World, WorldState};

impl LevelState {
    /// Whether any plant here can follow the year: under no sky the sums are not worked out.
    fn shows_the_year(&self) -> bool {
        self.kind().is_sky_exposed() || self.any_place(None, |r| r.kind.is_sky_exposed())
    }

    /// Shows each plant under the open sky in chunk `c` (every loaded cell for `None`) in its
    /// prototype's phase of `seen`, or as the plant in leaf for `None` (module docs), and the
    /// plant a feature there stands on likewise (its `ground`); whether sight changed.
    pub(in crate::world) fn show_leaves(
        &mut self,
        (content, lights): (&Content, &mut LightCache),
        seen: Option<&Seen>,
        c: Option<Chunk>,
    ) -> bool {
        // One chunk's cells are all one place's, asked once.
        let one = c.map(|c| self.record_at(c.origin()));
        let place = |p: Pos| one.unwrap_or_else(|| self.record_at(p));
        let look = |p: Pos, t: TerrainId| {
            let year = content.terrain(t).leaves.as_ref()?;
            let look = match seen {
                Some(s) => year.look(s.at(p).phase),
                None => year.own,
            };
            (look != t && place(p).kind.is_sky_exposed()).then_some(look)
        };
        let cells: Vec<(Pos, TerrainId)> = match c {
            Some(c) => {
                let cells = self.terrain.chunk(c).unwrap_or_default();
                (cells.iter().enumerate())
                    .map(|(i, &t)| (c.cell(i), t))
                    .collect()
            }
            None => self.terrain.iter().map(|(p, &t)| (p, t)).collect(),
        };
        let changes: Vec<(Pos, TerrainId)> = (cells.iter())
            .filter_map(|&(p, t)| Some((p, look(p, t)?)))
            .collect();
        // The plant a feature stands on: named on its cell, else its place's floor, else its
        // own default (`crate::ground::under`), with what it stands on without an entry. A buried
        // cell goes by what it was: the graveyard moves no hash (`fixtures/graves.rs`).
        let grounds: Vec<(Pos, TerrainId, TerrainId)> = (cells.iter())
            .filter_map(|&(p, t)| {
                let was = self.buried.get(&p).copied().unwrap_or(t);
                let own = content.terrain(was).ground?;
                let base = place(p).floor.unwrap_or(own);
                let g = self.ground.get(&p).copied().unwrap_or(base);
                Some((p, look(p, g)?, base))
            })
            .collect();
        let sight = self.set_terrain((content, lights), changes);
        for (p, g, base) in grounds {
            match g == base {
                // Back to what it stands on without one: no entry of its own.
                true => self.ground.remove(&p),
                false => self.ground.insert(p, g),
            };
        }
        sight
    }
}

/// The prototypes' leaves at hour `h` of the run of `state`, bringing the sums of `curves` to
/// it; `None` without `[leaves]` in the run's climate.
fn leaves_at(
    curves: &mut super::ice_curve::IceCurves,
    state: &WorldState,
    content: &Content,
    h: u64,
) -> Option<Seen> {
    let def = state.climate(content).leaves()?;
    let climate = (state.climate(content), content.sky());
    let sums = curves.leaves_to(climate, state.seed, h)?;
    Some(Seen {
        salt: leaves::salt(state.seed),
        leafing: leaves::leafing(sums, def),
    })
}

/// What the World keeps of the leaves (not state): the hour's prototypes, and the level whose
/// plants were last shown with the phases then.
pub(in crate::world) type Kept = (Option<(u64, Seen)>, Option<(String, [Phase; PROTOTYPES])>);

/// Shows the plants of the player's level as the year has them at the clock (module docs),
/// for the first look of a world new or loaded; what to keep.
pub(in crate::world) fn bring(
    curves: &mut super::ice_curve::IceCurves,
    state: &mut WorldState,
    (content, lights): (&Content, &mut LightCache),
) -> Kept {
    if !state.current().shows_the_year() {
        return (None, None);
    }
    let h = state.time.seconds() / HOUR;
    let Some(seen) = leaves_at(curves, state, content, h) else {
        return (None, None);
    };
    state
        .current_mut()
        .show_leaves((content, lights), Some(&seen), None);
    let shown = (state.current_level.clone(), leaves::phases(&seen.leafing));
    (Some((h, seen)), Some(shown))
}

impl World {
    /// The prototypes' leaves this game hour: worked out once an hour and kept.
    pub(in crate::world) fn leaves_now(&mut self) -> Option<Seen> {
        let h = self.state.time.seconds() / HOUR;
        if let Some((kept, seen)) = self.leaf_hour
            && kept == h
        {
            return Some(seen);
        }
        let seen = leaves_at(&mut self.ice_curves, &self.state, &self.content, h)?;
        self.leaf_hour = Some((h, seen));
        Some(seen)
    }

    /// What the snapshot carries of the leaves: the hour's, on a level under the open sky.
    pub(in crate::world) fn seen_leaves(&self) -> Option<Seen> {
        let sky = self.state.current().kind().is_sky_exposed();
        self.leaf_hour.map(|(_, s)| s).filter(|_| sky)
    }

    /// Brings the plants of the player's level to the clock, when a prototype's phase has
    /// changed or the player is on another level (module docs).
    pub(in crate::world) fn update_leaves(&mut self) {
        if !self.state.current().shows_the_year() {
            self.leaves_shown = None;
            return;
        }
        let Some(now) = self.leaves_now() else {
            return;
        };
        let phases = leaves::phases(&now.leafing);
        let level = &self.state.current_level;
        if (self.leaves_shown.as_ref()).is_some_and(|(id, p)| *p == phases && id == level) {
            return;
        }
        let id = self.state.current_level.clone();
        self.show_leaves_on(&id, Some(&now), None);
        self.leaves_shown = Some((id, phases));
    }

    /// Shows the plants of chunk `c` of level `id`, made or loaded, as the year has them now.
    pub(in crate::world) fn leaves_as_the_year_has_them(&mut self, id: &str, c: Chunk) {
        let Some(now) = self.leaves_now() else {
            return;
        };
        self.show_leaves_on(id, Some(&now), Some(c));
    }

    /// Lets the plants of chunk `c` of level `id` go back to the plant in leaf as the chunk is
    /// stored (module docs).
    pub(in crate::world) fn let_leaves_go(&mut self, id: &str, c: Chunk) {
        self.show_leaves_on(id, None, Some(c));
    }

    /// [`LevelState::show_leaves`] on level `id`, keeping the line of sight a rest keeps.
    fn show_leaves_on(&mut self, id: &str, seen: Option<&Seen>, c: Option<Chunk>) {
        let Some(level) = self.state.levels.get_mut(id) else {
            return;
        };
        if level.show_leaves((&self.content, &mut self.lights), seen, c) {
            self.counts.reshaped += 1;
        }
    }
}
