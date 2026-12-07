//! The player's memory of a level's terrain (#3269, a proof of concept): a bit per cell for
//! the cells seen ([`crate::seen::Seen`]) and, apart, the cells seen whose terrain has changed
//! since, each with the terrain remembered there (`LevelState::outdated`). What the player
//! remembers at a cell seen is the terrain there now unless `outdated` says otherwise.
//!
//! **The one rule**: every change of terrain on a level made goes through
//! [`LevelState::put_terrain`] (`record.rs`), which first keeps what was remembered at a cell
//! seen in `outdated` ([`LevelState::outdate`]). A change that went around it would show the
//! player the new terrain where they remember the old.

use super::level::LevelState;
use crate::content::TerrainId;
use crate::geom::Pos;

impl LevelState {
    /// The terrain the player remembers at `p`; `None` where they have never seen it (or its
    /// chunk is not loaded).
    #[inline]
    pub fn remembered(&self, p: Pos) -> Option<TerrainId> {
        if !self.seen.get(p) {
            return None;
        }
        if !self.outdated.is_empty()
            && let Some(&t) = self.outdated.get(&p)
        {
            return Some(t);
        }
        self.terrain.get(p).copied()
    }

    /// The player remembers `terrain` at `p` (seen now, or learnt): kept in `outdated` only
    /// where it is not the terrain there. Nothing where `p` is not loaded.
    pub(crate) fn remember(&mut self, p: Pos, terrain: TerrainId) {
        if !self.seen.set(p, true) {
            return;
        }
        if self.terrain.get(p) == Some(&terrain) {
            if !self.outdated.is_empty() {
                self.outdated.remove(&p);
            }
        } else {
            self.outdated.insert(p, terrain);
        }
    }

    /// The player no longer remembers anything at `p`.
    pub(crate) fn forget(&mut self, p: Pos) {
        self.seen.set(p, false);
        self.outdated.remove(&p);
    }

    /// The terrain at `p` changes from `was` to `now` (the one rule, module docs): a cell seen
    /// keeps what was remembered there, unless that is what it becomes.
    #[inline]
    pub(super) fn outdate(&mut self, p: Pos, was: TerrainId, now: TerrainId) {
        if was == now || !self.seen.get(p) {
            return;
        }
        let kept = *self.outdated.entry(p).or_insert(was);
        if kept == now {
            self.outdated.remove(&p);
        }
    }
}

#[cfg(test)]
impl LevelState {
    /// How many loaded cells the player remembers.
    pub(crate) fn remembered_cells(&self) -> usize {
        (self.terrain.iter()).filter(|(p, _)| self.seen.get(*p)).count()
    }

    /// What the player remembers at each loaded cell, in the terrain's order.
    pub(crate) fn memory_cells(&self) -> Vec<Option<TerrainId>> {
        (self.terrain.iter()).map(|(p, _)| self.remembered(p)).collect()
    }
}
