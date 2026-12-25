//! The anchor follows the player (`docs/design/continuous-world.md` §5.2, §13 O10a): on a
//! world-sized level, right after the player's action and before any creature acts
//! (`World::run_turn`), the anchor ([`crate::world::LevelState::anchor`]) becomes the player's
//! chunk when the level has none, or when the player stands more than [`MARGIN`] (H) cells
//! outside the anchor's square. Stepping back and forth across a line, or circling a corner
//! where four chunks meet, keeps them within H of the square, so the anchor stays put; moving it
//! back after a move takes 42 steps at the least.
//!
//! The chunks the move leaves out of focus freeze, and the frozen ones it brings into focus thaw,
//! their moments shifted by the time they were away (`freeze.rs`, §5.3): a spawner among them
//! makes no attempt it missed. The chunks it leaves outside the 5 × 5 are stored, and the stored
//! ones of its focus loaded, at once (`world/levels/evict.rs`), before those coming
//! into focus thaw. Then the new anchor's focus is made and its ring queued
//! (`world/levels/surface.rs`,
//! [`World::load_around`]). On every action on a world-sized level, the queue's first square is
//! made or loaded back then ([`World::commit_queued`]): before any creature acts, so the turn sees it; then the
//! worker is asked for the terrain the next actions commit ([`World::ask_ahead`]).
//!
//! An arrival on a world-sized level (`World::travel`) anchors it at the arrival's chunk
//! whatever its anchor was, thaws its focus, makes the rest of it at once, and queues its ring
//! ([`World::anchor_arrival`]); leaving one freezes its focus ([`World::freeze_focus`]) and
//! stores every chunk of it still loaded (`World::store_left`, `world/levels/evict.rs`), so an
//! arrival back loads them again. The surface left for the map is held loaded until the player
//! goes on from there (`world/levels/walk_map.rs`): an arrival back on it within the margin of
//! its anchor keeps the anchor. Each square of the surface the player sets foot in is marked on
//! the map (`world/levels/walk_map.rs`): the one the anchor comes to, and the player's own within
//! the margin.
//!
//! A dense level has no anchor: one test of the level's kind per action, the rest out of line.
//! On the map, the worker is asked for the squares under it ([`World::ask_under_map`]).

use super::focus::MARGIN;
use crate::chunk::{CHUNK, Chunk};
use crate::content::LevelKind;
use crate::geom::Pos;
use crate::world::World;

impl World {
    /// The anchor's rule (module docs), after the player's action.
    pub(in crate::world) fn refocus(&mut self) {
        let level = self.state.current();
        if level.terrain.dense().is_none() {
            self.refocus_world();
        } else if level.kind() == LevelKind::Overworld {
            self.ask_under_map();
        }
    }

    #[cold]
    #[inline(never)]
    fn refocus_world(&mut self) {
        let at = self.player_pos();
        let was = self.state.current().anchor;
        let id = self.state.current_level.clone();
        if !was.is_some_and(|a| outside(a, at) <= MARGIN) {
            let thawed = self.anchor_at(&id, Chunk::of(at), at);
            self.fire_across(&thawed);
            // The gates come into focus whose stones were struck while they were out of it.
            self.open_struck_gates();
        } else if id == crate::content::SURFACE && was != Some(Chunk::of(at)) {
            // A square set foot in within the margin of the anchor's is marked on the map too
            // (§9.5: a corner cut), as the anchor's own is as it comes there.
            self.mark_on_map(Chunk::of(at));
        }
        self.commit_queued(&id);
        self.ask_ahead(&id, at);
        // Who is in focus, kept for the turn's readers (`focus.rs`).
        self.state.keep_focus(&id);
    }

    /// An arrival on level `id` at cell `at` (stairs, a fall, a portal: `travel.rs`): on a
    /// world-sized level the anchor becomes the arrival's chunk whatever it was (§5.2: only an
    /// arrival re-anchors), the made chunks of its focus thaw, the rest of it is made, and its
    /// ring queued. A level held loaded while the player is away (the surface while they are on
    /// the map, `walk_map.rs`) keeps its anchor for an arrival within its margin, as a step there
    /// would. Returns the chunks that thawed, for the fire across their lines once the level is
    /// the current one ([`World::fire_across`]). A dense level has no anchor.
    pub(in crate::world) fn anchor_arrival(&mut self, id: &str, at: Pos) -> Vec<Chunk> {
        let Some(level) = (self.state.levels.get(id)).filter(|l| l.terrain.dense().is_none())
        else {
            return Vec::new();
        };
        let held = (level.anchor).filter(|&a| {
            id != self.state.current_level && level.terrain.is_loaded(a) && outside(a, at) <= MARGIN
        });
        self.anchor_at(id, held.unwrap_or(Chunk::of(at)), at)
    }

    /// Moves level `id`'s anchor to chunk `to`, the player at cell `at`: the chunks
    /// of its focus before that `to`'s focus does not hold freeze ([`World::freeze_chunk`]);
    /// those outside the 5 × 5 are stored and the stored ones of its focus loaded
    /// ([`World::evict_around`]); the frozen chunks of `to`'s focus thaw
    /// ([`World::thaw_chunk`]); then the rest of `to`'s focus is made and its ring queued
    /// ([`World::load_around`]) and its shops restocked ([`World::restock_shops`]); a square of
    /// the surface is marked on the map ([`World::mark_on_map`]). Returns the chunks
    /// that thawed, in row order.
    fn anchor_at(&mut self, id: &str, to: Chunk, at: Pos) -> Vec<Chunk> {
        let Some(level) = self.state.levels.get_mut(id) else {
            return Vec::new();
        };
        let inside = |c: Chunk| (c.x - to.x).abs() <= 1 && (c.y - to.y).abs() <= 1;
        let leaving: Vec<Chunk> = (level.anchor.into_iter())
            .flat_map(focus_of)
            .filter(|&c| !inside(c))
            .collect();
        level.anchor = Some(to);
        for c in leaving {
            self.freeze_chunk(id, c);
        }
        self.evict_around(id);
        let thawed: Vec<Chunk> = focus_of(to).filter(|&c| self.thaw_chunk(id, c)).collect();
        // The ring's terrain asked for first: the worker makes it while focus is made.
        self.ask_ahead(id, at);
        self.load_around(id);
        // The shops come into focus catch up (`restock.rs`).
        self.restock_shops();
        // The surface's square the anchor comes to is marked on the map (`walk_map.rs`).
        if id == crate::content::SURFACE {
            self.mark_on_map(to);
        }
        thawed
    }
}

/// How far `p` stands outside chunk `c`'s square: the Chebyshev distance to it, 0 inside.
fn outside(c: Chunk, p: Pos) -> i32 {
    let o = c.origin();
    let axis = |v: i32, lo: i32| (lo - v).max(v - (lo + CHUNK - 1)).max(0);
    axis(p.x, o.x).max(axis(p.y, o.y))
}

/// The chunks in focus around anchor `a`: it and its eight neighbours, in row order.
pub(in crate::world) fn focus_of(a: Chunk) -> impl Iterator<Item = Chunk> {
    (a.y - 1..=a.y + 1).flat_map(move |y| (a.x - 1..=a.x + 1).map(move |x| Chunk::new(x, y)))
}
