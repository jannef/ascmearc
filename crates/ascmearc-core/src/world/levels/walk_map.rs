//! The map and the walk (`docs/design/continuous-world.md` §9.1, §9.5, §13 O17a), on a run whose
//! surface is the walk: one that holds `world:0` (`content::SURFACE`; today only the `walk` dev
//! scenario's). Every other run's `<`, `>`, and local areas are as they were.
//!
//! - **`<` on the surface** is the quick leave (`quick_leave.rs`: refused with enemies about,
//!   priced as stairs) to the campaign's map at the square under the player ([`World::walk_exit`]).
//!   The level left is stored whole (`World::store_left`, `evict.rs`, from `World::travel`):
//!   every loaded chunk frozen, then stored, so nothing of it is loaded and nothing on it changes
//!   while the player is on the map; map steps pass the run's clock only. Its anchor stays where
//!   it was, read by nothing until an arrival moves it.
//! - **`>` on the map** onto a square the walk makes ([`World::walks`]) is an arrival (§8.3),
//!   never an anchor's move ([`World::descend_onto_walk`]): the surface is anchored at the square, its
//!   focus made or loaded back and thawed at once (moved on by the time away), its ring queued;
//!   then the player comes down in it on the side they came from (`reach::arrival`, as a local
//!   area's arrival), or nearest its middle if they did not walk onto it. A location's square
//!   still leads into its level, by its stairs.
//! - **The map's marker** ([`World::mark_on_map`]): each square the surface's anchor comes to
//!   (the player stood more than the margin into it, or arrived in it) is marked seen on the map,
//!   as the map marks a cell the player sees there: on the anchor's move, never an ordinary
//!   step. Nothing while the map is not made (the `walk` scenario starts on the surface, and its
//!   map is made by its first `<`).

use crate::action::Event;
use crate::chunk::{CHUNK, Chunk};
use crate::content::{EdgeExit, SURFACE};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::lang::{Arg, Msg, Phrase};
use crate::mapgen::local::arrival;
use crate::msg;
use crate::world::World;

impl World {
    /// Where `<` on the surface leads: the campaign's map at the square under the player. `None`
    /// on any other level.
    pub(super) fn walk_exit(&self) -> Option<EdgeExit> {
        if self.state.current_level != SURFACE {
            return None;
        }
        let map = self.content.overworld_of(&self.state.campaign)?;
        let c = Chunk::of(self.player_pos());
        Some(EdgeExit {
            to: map.id.clone(),
            pos: Pos::new(c.x, c.y),
        })
    }

    /// Whether `>` on the map's cell `at` comes down onto the walk: the run's surface is the walk
    /// and the square there is one it makes.
    pub(super) fn walks(&self, at: Pos) -> bool {
        self.state.levels.contains_key(SURFACE)
            && (self.content)
                .surface_square(&self.state.campaign, Chunk::new(at.x, at.y))
                .is_some()
    }

    /// `>` on the map's cell `at` onto the walk, `what` the land there (module docs). Whether it
    /// was done.
    pub(super) fn descend_onto_walk(
        &mut self,
        at: Pos,
        what: Phrase,
        events: &mut Vec<Event>,
    ) -> bool {
        let from = self.state.current_level.clone();
        let side = self.state.overworld_step.map(Dir::opposite);
        let c = Chunk::new(at.x, at.y);
        // The arrival's focus first, so where the player comes down is sought in the square
        // as it is (`anchor.rs`); the travel's own anchoring then finds it done.
        let thawed = self.anchor_arrival(SURFACE, c.origin());
        let landing = self.walk_landing(c, side);
        if let Err(err) = self.travel(SURFACE, Some(landing)) {
            self.say(Msg::new(msg::levels::CANNOT_GO).role("error", Arg::text(err.to_string())) /* lang: error */);
            return false;
        }
        // Fire across the lines of the chunks that thawed, now the level is the player's.
        self.fire_across(&thawed);
        events.push(Event::LevelChanged {
            from,
            to: SURFACE.to_owned(),
        });
        self.say(Msg::new(msg::levels::EXPLORE).role("what", what));
        true
    }

    /// Where the player comes down in loaded chunk `c` of the surface: on side `side` as a local
    /// area's arrival is, else (no side, or none walkable there) the walkable cell nearest its
    /// middle, else its middle (as one not loaded).
    fn walk_landing(&self, c: Chunk, side: Option<Dir>) -> Pos {
        let o = c.origin();
        let middle = Pos::new(CHUNK / 2, CHUNK / 2);
        let cells = (self.state.levels.get(SURFACE)).and_then(|l| l.terrain.chunk(c));
        let Some(cells) = cells else {
            return Pos::new(o.x + middle.x, o.y + middle.y);
        };
        let grid = Grid::from_vec(CHUNK, CHUNK, cells.to_vec());
        let walkable = |p: &Pos| self.content.terrain(grid[*p]).walkable;
        let nearest = || {
            (grid.iter().map(|(p, _)| p))
                .filter(walkable)
                .min_by_key(|p| (p.chebyshev(middle), p.y, p.x))
        };
        let p = (side.and_then(|s| arrival(&grid, &self.content, s)))
            .or_else(nearest)
            .unwrap_or(middle);
        Pos::new(o.x + p.x, o.y + p.y)
    }

    /// Marks square `c` of the surface seen on the campaign's map, as the map marks a cell the
    /// player sees there (module docs); nothing while the map is not made.
    pub(in crate::world) fn mark_on_map(&mut self, c: Chunk) {
        let Some(map) = self.content.overworld_of(&self.state.campaign) else {
            return;
        };
        let Some(level) = self.state.levels.get_mut(&map.id) else {
            return;
        };
        let p = Pos::new(c.x, c.y);
        if let Some(&t) = level.terrain.get(p) {
            level.terrain.remember(p, t);
        }
    }
}
