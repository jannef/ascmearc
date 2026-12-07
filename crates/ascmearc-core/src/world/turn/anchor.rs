//! The anchor follows the player (`docs/design/continuous-world.md` §5.2, §13 O10a): on a
//! world-sized level, right after the player's action and before any creature acts
//! (`World::run_turn`), the anchor ([`crate::world::LevelState::anchor`]) becomes the player's
//! chunk when the level has none, or when the player stands more than [`MARGIN`] (H) cells
//! outside the anchor's square. Stepping back and forth across a line, or circling a corner
//! where four chunks meet, keeps them within H of the square, so the anchor stays put; moving it
//! back after a move takes 42 steps at the least.
//!
//! A made chunk that comes into focus as the anchor moves has its spawner put off as arrival
//! puts a level's off ([`World::arrive_spawner`]), so it makes no attempts it missed while away.
//! The chunks the move leaves outside the 5 × 5 are stored, and the stored ones it brings back
//! into it loaded, at once (`world/levels/evict.rs`). Then the new anchor's focus is made and
//! its ring queued (`world/levels/surface.rs`,
//! [`World::load_around`]). On every action on a world-sized level, the queue's first square is
//! made then ([`World::commit_queued`]): before any creature acts, so the turn sees it; then the
//! worker is asked for the terrain the next actions commit ([`World::ask_ahead`]).
//!
//! An arrival on a world-sized level (`World::travel`) anchors it at the arrival's chunk
//! whatever its anchor was, makes its focus at once, and queues its ring
//! ([`World::anchor_arrival`]).
//!
//! A dense level has no anchor: one test of the level's kind per action, the rest out of line.

use super::focus::MARGIN;
use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
use crate::world::World;

impl World {
    /// The anchor's rule (module docs), after the player's action.
    pub(in crate::world) fn refocus(&mut self) {
        if self.state.current().terrain.dense().is_none() {
            self.refocus_world();
        }
    }

    #[cold]
    #[inline(never)]
    fn refocus_world(&mut self) {
        let at = self.player_pos();
        let was = self.state.current().anchor;
        let id = self.state.current_level.clone();
        if !was.is_some_and(|a| outside(a, at) <= MARGIN) {
            self.anchor_at(&id, was, Chunk::of(at));
        }
        self.commit_queued(&id);
        self.ask_ahead(&id, Chunk::of(at));
        // Who is in focus, kept for the turn's readers (`focus.rs`).
        self.state.keep_focus(&id);
    }

    /// An arrival on level `id` at cell `at` (stairs, a fall, a portal: `travel.rs`): on a
    /// world-sized level the anchor becomes the arrival's chunk whatever it was (§5.2: only an
    /// arrival re-anchors), every made chunk of its focus puts its spawner off, the level having
    /// been left, its focus is made, and its ring queued. A dense level has no anchor.
    pub(in crate::world) fn anchor_arrival(&mut self, id: &str, at: Pos) {
        let chunked = (self.state.levels.get(id)).is_some_and(|l| l.terrain.dense().is_none());
        if chunked {
            self.anchor_at(id, None, Chunk::of(at));
        }
    }

    /// Moves level `id`'s anchor from `was` to `to`: the chunks it leaves outside the 5 × 5 are
    /// stored and the stored ones inside it loaded ([`World::evict_around`]), the made chunks
    /// that come into focus put their spawners off, then `to`'s focus is made and its ring
    /// queued ([`World::load_around`]).
    fn anchor_at(&mut self, id: &str, was: Option<Chunk>, to: Chunk) {
        let Some(level) = self.state.levels.get_mut(id) else {
            return;
        };
        let coming: Vec<Chunk> = (focus_of(to))
            .filter(|c| !was.is_some_and(|a| focus_of(a).any(|f| f == *c)))
            .filter(|c| level.chunks.contains_key(c))
            .collect();
        level.anchor = Some(to);
        self.evict_around(id);
        for c in coming {
            self.arrive_spawner(id, c.origin());
        }
        // The ring's terrain asked for first: the worker makes it while focus is made.
        self.ask_ahead(id, to);
        self.load_around(id);
    }
}

/// How far `p` stands outside chunk `c`'s square: the Chebyshev distance to it, 0 inside.
fn outside(c: Chunk, p: Pos) -> i32 {
    let o = c.origin();
    let axis = |v: i32, lo: i32| (lo - v).max(v - (lo + CHUNK - 1)).max(0);
    axis(p.x, o.x).max(axis(p.y, o.y))
}

/// The chunks in focus around anchor `a`: it and its eight neighbours, in row order.
fn focus_of(a: Chunk) -> impl Iterator<Item = Chunk> {
    (a.y - 1..=a.y + 1).flat_map(move |y| (a.x - 1..=a.x + 1).map(move |x| Chunk::new(x, y)))
}
