//! The bounds of the rules that would otherwise flood or scan a whole level
//! (`docs/design/continuous-world.md` §5.2, §6.1, §13 S1b): on a world-sized level each takes its
//! bound from the **anchor**, the chunk focus is around ([`LevelState::anchor`]).
//!
//! - **The margin** ([`LevelState::margin`]): the anchor's square widened by [`MARGIN`] (the
//!   design's H). A move that is not a step (a teleport, a landing, a blink) picks a cell in it,
//!   so it never moves the anchor.
//! - **Focus** ([`LevelState::focus`]): the anchor and its eight neighbours. Ice, the field
//!   forge's flood, and the ring searches of the level's size stay in it.
//! - **The anchor's chunk** ([`LevelState::anchor_area`]): whose middle an encounter's way in
//!   leads to ([`LevelState::middle`]).
//! - **A place** ([`LevelState::place_area`]): a cell's chunk, where its spawner draws a cell
//!   (each chunk in focus spawns in itself, S4b).
//! - **Who is in focus, and who is loaded** ([`WorldState::in_focus`], [`WorldState::loaded`]):
//!   the actors that act, notice, or hear, and those that are seen or light (§6.1). Who is in
//!   focus is kept from the start of each turn ([`WorldState::keep_focus`]), not built per reader.
//!
//! A dense level has no anchor: each bound is the whole level, so every rule there walks what it
//! walked before. A world-sized level's anchor follows the player (`anchor.rs`, the design's
//! O10a).

use super::level::LevelState;
use crate::chunk::CHUNK;
use crate::content::TerrainId;
use crate::geom::Pos;
use crate::grid::Window;
use crate::light::Area;
use crate::world::turn::actors::Near;
use crate::world::{ActorId, WorldState};
use std::borrow::Cow;
use std::collections::BTreeSet;

/// How far outside the anchor's square the player may stand before the anchor moves (§5.2's H).
pub(crate) const MARGIN: i32 = 20;

impl LevelState {
    /// The whole level.
    fn whole(&self) -> Area {
        Area {
            min: Pos::new(0, 0),
            max: Pos::new(self.width() - 1, self.height() - 1),
        }
    }

    /// The anchor's square widened by `cells` on every side, clipped to the level; the whole
    /// level without an anchor.
    fn around_anchor(&self, cells: i32) -> Area {
        let Some(anchor) = self.anchor else {
            return self.whole();
        };
        let o = anchor.origin();
        let far = Pos::new(o.x + CHUNK - 1, o.y + CHUNK - 1);
        Area::around([o, far], cells, self.width(), self.height()).unwrap_or_else(|| self.whole())
    }

    /// The cells a move that is not a step may put anyone on (module docs).
    pub(crate) fn margin(&self) -> Area {
        self.around_anchor(MARGIN)
    }

    /// The cells in focus (module docs).
    pub(crate) fn focus(&self) -> Area {
        self.around_anchor(CHUNK)
    }

    /// The cells in focus on a level with an anchor; `None` on a dense level, all of which is
    /// in focus (the actor index's bound, `actors.rs`).
    pub(crate) fn focus_bound(&self) -> Option<Area> {
        self.anchor.map(|_| self.focus())
    }

    /// Whether cell `p` is in focus: every cell of a dense level is (one test of the anchor),
    /// and on a world-sized one a cell of a chunk out of focus is frozen, so nothing writes
    /// there (`docs/design/continuous-world.md` §5.4, `world/turn/freeze.rs`).
    #[inline]
    pub(crate) fn in_focus(&self, p: Pos) -> bool {
        self.anchor.is_none() || self.focus().contains(p)
    }

    /// The anchor's chunk: the whole level on a dense one.
    pub(crate) fn anchor_area(&self) -> Area {
        self.around_anchor(0)
    }

    /// The cells of the place cell `p` is in: its chunk on a world level, the whole of a dense
    /// one (a spawner's place, `world/creatures/spawn.rs`).
    pub(crate) fn place_area(&self, p: Pos) -> Area {
        if self.chunks.is_empty() {
            return self.whole();
        }
        let o = crate::chunk::Chunk::of(p).origin();
        let far = Pos::new(o.x + CHUNK - 1, o.y + CHUNK - 1);
        Area::around([o, far], 0, self.width(), self.height()).unwrap_or_else(|| self.whole())
    }

    /// How far a ring search from a cell may go: focus's longer side, the level's on a dense
    /// one.
    pub(crate) fn focus_reach(&self) -> i32 {
        let focus = self.focus();
        focus.width().max(focus.height())
    }

    /// Each cell in focus with its terrain: row by row in focus, a dense level's every cell as
    /// its grid walks them.
    pub(crate) fn terrain_in_focus(&self) -> impl Iterator<Item = (Pos, &TerrainId)> {
        let focus = self.focus_bound();
        let dense = focus.is_none().then(|| self.terrain.iter());
        let chunked = (focus.into_iter().flat_map(Area::cells))
            .filter_map(|p| self.terrain.get(p).map(|t| (p, t)));
        dense.into_iter().flatten().chain(chunked)
    }

    /// Marks for a flood over `area` of the level, all unmarked, allocated for `area` alone
    /// (a mark outside it would grow them: a flood keeps to `area`).
    pub(crate) fn marks(&self, area: Area) -> Window<bool> {
        Window::new(self.width(), self.height(), area.min, area.max, false)
    }

    /// The middle of the anchor's chunk: of the level on a dense one.
    pub(crate) fn middle(&self) -> Pos {
        let area = self.anchor_area();
        Pos::new(
            area.min.x + area.width() / 2,
            area.min.y + area.height() / 2,
        )
    }
}

impl WorldState {
    /// Puts `level` in the run under its id: the one way a level enters the state. A
    /// world-sized level's actors are keyed by chunk from now on ([`Actors::chunk_level`]), as a
    /// loaded world's are when it is assembled.
    ///
    /// [`Actors::chunk_level`]: crate::world::turn::actors::Actors::chunk_level
    pub(crate) fn insert_level(&mut self, level: LevelState) {
        let id = level.record.id.to_string();
        let chunked = level.terrain.dense().is_none();
        self.levels.insert(id.clone(), level);
        if chunked {
            self.actors.chunk_level(&id);
        }
    }

    /// The ids on level `level` whose chunk is in its focus ([`LevelState::focus_bound`]), in id
    /// order: every one of the level's on a dense level, borrowed (`actors.rs`'s
    /// `Actors::in_focus`). What acts, is struck, or is near someone reads this (§6.1); read the
    /// actors with `Actors::of`.
    pub(crate) fn in_focus(&self, level: &str) -> Cow<'_, BTreeSet<ActorId>> {
        let focus = self.levels.get(level).and_then(LevelState::focus_bound);
        self.actors.in_focus(level, focus)
    }

    /// Keeps the ids in level `level`'s focus for [`WorldState::in_focus`] (and, read for fewer
    /// chunks, [`WorldState::in_focus_near`]) to hand to every reader while focus stays where it
    /// is (`actors.rs`'s `Actors::keep_focus`, #3267), and those loaded for
    /// [`WorldState::loaded`] while the same chunks are loaded (`Actors::keep_loaded`, #3382): as
    /// each turn begins, after the anchor's rule (`anchor.rs`). A focus moved, or a chunk loaded
    /// or stored, since is read afresh.
    pub(crate) fn keep_focus(&mut self, level: &str) {
        let here = self.levels.get(level);
        self.actors
            .keep_focus(level, here.and_then(LevelState::focus_bound));
        let loaded = here.into_iter().flat_map(|l| l.terrain.loaded());
        self.actors.keep_loaded(level, loaded);
    }

    /// [`WorldState::in_focus`] for a reader that wants only those within `p` ± `reach`
    /// (Chebyshev): the ids of the focus's chunks that reach there, so every one in focus within
    /// it, in id order, and perhaps more (all of a dense level's, borrowed). On a level of many
    /// chunks a creature's look round reads a few chunks, not every one (#3203), from the kept
    /// focus set when there is one (#3382). Read the actors with `Actors::of_near`.
    pub(crate) fn in_focus_near(&self, level: &str, p: Pos, reach: i32) -> Near<'_> {
        let focus = self.levels.get(level).and_then(LevelState::focus_bound);
        // A chunk's place is monotonic in a cell's, so the chunks of the overlap of the two
        // areas are the overlap of their chunks.
        // Read through `Actors::of_near`: the kept focus set, filtered to those chunks (#3382).
        let near = focus.map(|f| Area {
            min: Pos::new(f.min.x.max(p.x - reach), f.min.y.max(p.y - reach)),
            max: Pos::new(f.max.x.min(p.x + reach), f.max.y.min(p.y + reach)),
        });
        self.actors.in_focus_near(level, focus, near)
    }

    /// The ids of the actors on level `level` whose chunk is loaded
    /// ([`crate::world::turn::actors::Actors::loaded`]): who is seen or lights (§6.1). Every
    /// actor of a dense level; none of a level the run does not hold.
    pub(crate) fn loaded(&self, level: &str) -> Cow<'_, BTreeSet<ActorId>> {
        match self.levels.get(level) {
            Some(l) => self.actors.loaded(l),
            None => Cow::Owned(BTreeSet::new()),
        }
    }
}
