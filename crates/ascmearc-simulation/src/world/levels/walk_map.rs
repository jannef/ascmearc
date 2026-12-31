//! The map and the walk (`docs/design/continuous-world.md` §9.1, §9.5, §13 O17a, O17b): every
//! run of a campaign with a map walks its surface, `world:0` (`content::SURFACE`), made as the
//! run first comes down onto it ([`World::make_surface`]). There is no edge to leave a square
//! by: a step off one is a step into the next.
//!
//! - **`<` on the surface** is the quick leave (`quick_leave.rs`: refused with enemies about,
//!   priced as stairs) to the campaign's map at the square under the player ([`World::walk_exit`]).
//!   The surface is **held** while the player stays on that cell: its focus frozen
//!   (`World::freeze_focus`, from `World::travel`), every chunk of it still loaded, nothing on
//!   it changing, and the cell they left from kept (`WorldState::walk_left`). The first step on
//!   the map, or any other way off it but straight back down, stores it whole
//!   ([`World::let_walk_go`], `World::store_left`, `evict.rs`), so nothing of it is loaded while
//!   the player travels the map; map steps pass the run's clock only. Its anchor stays where
//!   it was, read by nothing until an arrival moves it.
//! - **On a storey above the land** (a tower's) it is held the same way, wherever they came from
//!   ([`World::hold_land`]): the air there shows it.
//! - **`>` on the map** onto a square the walk makes ([`World::walks`]: land, a crossing, the
//!   pass, a hand-made level's square) is an arrival (§8.3), never an anchor's move
//!   ([`World::descend_onto_walk`]): the surface is anchored at the square, its focus made or
//!   loaded back and thawed at once (moved on by the time away), its ring queued; then the player
//!   comes down in it on the side they came from (`reach::arrival`), or nearest its middle if
//!   they did not walk onto it; in a settlement's always in its centre, and before the mouth of a
//!   branch's entrance, straight back down too ([`World::own_landing`]). Straight back down onto
//!   the surface held, its anchor stays (`World::anchor_arrival`), its focus thaws, and the player
//!   comes down on the cell they went up from. A dungeon's location square still leads into its
//!   level, by its stairs; a hand-made level placed on the surface (`data/world.toml`), and a
//!   castle's gate floor, is its square, so `>` on its map cell comes down there, and its floors'
//!   way up comes out on its stairs there ([`World::placed_in_world`]).
//! - **The map's marker** ([`World::mark_on_map`]): each square the player sets foot in is
//!   marked seen on the map (§9.5), as the map marks a cell the player sees there: the square the
//!   anchor comes to, and the one under the player when it is another (a corner cut within the
//!   margin). Nothing while the map is not made (the `walk` scenario starts on the surface, and
//!   its map is made by its first `<`).

use crate::action::Event;
use crate::chunk::{CHUNK, Chunk, chunks_of};
use crate::content::{
    Content, Placed, Placement, SURFACE, StairsDir, StairsLink, local_area_id, world_depth,
};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::lang::{Arg, Msg};
use crate::mapgen::local::arrival;
use crate::msg;
use crate::world::World;
use crate::world::turn::anchor::focus_of;
use crate::world::turn::record::Residency;
use crate::world::turn::stamp::shifted;

/// The map of `campaign` and its square over cell `at` of `level`, where `level` is the surface.
/// On a hand-made level placed on the surface but a level of its own in the run (a dev scenario
/// that starts on it), the map at its square. `None` on any other level.
pub(crate) fn map_above(
    content: &Content,
    campaign: &str,
    level: &str,
    at: Pos,
) -> Option<(String, Pos)> {
    let map = content.overworld_of(campaign)?;
    let c = match level {
        SURFACE => Chunk::of(at),
        _ => content.world_of(campaign)?.chunk_of(level)?,
    };
    Some((map.id.clone(), Pos::new(c.x, c.y)))
}

impl World {
    /// Where `<` on the surface leads ([`map_above`]).
    pub(super) fn walk_exit(&self) -> Option<(String, Pos)> {
        let (level, at) = (&self.state.current_level, self.player_pos());
        map_above(&self.content, &self.state.campaign, level, at)
    }

    /// Whether `>` on the map's cell `at` comes down onto the walk: the campaign has a map and
    /// the square there is one the walk makes.
    pub(super) fn walks(&self, at: Pos) -> bool {
        (self.content)
            .surface_square(&self.state.campaign, Chunk::new(at.x, at.y))
            .is_some()
    }

    /// Makes the run's surface, empty (nothing of it made), if the run has not come down onto it
    /// before. Whether the run has one (a campaign with no map has none).
    pub(in crate::world) fn make_surface(&mut self) -> bool {
        self.make_depth(0)
    }

    /// [`World::make_surface`] for the world's level at depth `z`.
    fn make_depth(&mut self, z: i32) -> bool {
        if self.state.levels.contains_key(&format!("world:{z}")) {
            return true;
        }
        let (campaign, now) = (&self.state.campaign, self.state.time);
        let level = super::surface::world_level(&self.content, (campaign, z, now));
        level.map(|level| self.state.insert_level(level)).is_some()
    }

    /// The world's level place `to` lies on, and how it lies there, when the run's way to it leads
    /// there: it is not a level of its own in the run (a dev scenario that starts on it keeps it
    /// so, `surface::level_at`). The world's level is made then ([`World::make_depth`]).
    pub(super) fn placed_in_world(&mut self, to: &str) -> Option<(String, Placement)> {
        if self.state.levels.contains_key(to) {
            return None;
        }
        let place = *self.content.world_of(&self.state.campaign)?.place(to)?;
        (self.make_depth(place.z)).then(|| (format!("world:{}", place.z), place))
    }

    /// Where the way from place `from`, left at cell `old`, comes out in place `to`, stamped in
    /// the world level `on` as `lies` says: on the stairs over or under that cell, else on those
    /// that lead to `from`, else at a hand-made level's player start, else (off the map) on its
    /// way back towards it or any other; `None` (the travel's own rule) if none is there.
    pub(super) fn placed_arrival(
        &self,
        to: &str,
        (from, old): (&str, Pos),
        (on, lies): (&str, &Placement),
    ) -> Option<Pos> {
        let world = self.state.levels.get(on)?;
        let made = chunks_of(lies.cells).filter_map(|c| world.chunks.get(&c));
        let stairs: Vec<&StairsLink> = made.flat_map(|r| &r.stairs).collect();
        let left = world_depth(&self.state.current_level);
        let same = (stairs.iter().copied()).find(|s| left.is_some() && s.pos == old);
        let to_from = |s: &&StairsLink| s.to.as_deref() == Some(from);
        // In the place itself: another at this depth may have a way to `from` too (the map).
        let back = same.or_else(|| stairs.iter().copied().find(to_from));
        let start = || Some(lies.cell(self.content.level(to)?.player_start?));
        let home = match lies.z < 0 {
            true => StairsDir::Down,
            false => StairsDir::Up,
        };
        // By the dev `travel:` alone: the Skeul Hir, its one way a portal, open or still hidden.
        let hidden = || world.hidden.keys().find(|p| lies.cells.contains(**p));
        let floor = self.content.branch_level(to).is_some();
        let home = || {
            (stairs.iter().filter(|_| lies.z != 0 || floor))
                .min_by_key(|s| s.dir != home)
                .map(|s| s.pos)
                .or_else(|| hidden().copied())
        };
        (back.map(|s| s.pos)).or_else(start).or_else(home)
    }

    /// Whether the player's stairs to `to` come out on the surface, right above: from under the
    /// map, those to the map do.
    pub(super) fn out_of_the_deep(&mut self, to: &str) -> bool {
        let deep = world_depth(&self.state.current_level).is_some_and(|z| z > 0);
        let map = self.content.overworld_of(&self.state.campaign);
        deep && map.is_some_and(|m| m.id == to) && self.make_surface()
    }

    /// The square of the map's cell `at`'s own place to come down by `>`: a settlement's centre, a
    /// hand-made level's player start, else its generated square's (a steading's yard); a
    /// hand-drawn entrance's player start; before the mouth of any other, as its square, made by
    /// now, keeps it. `None` on any other cell.
    pub(super) fn own_landing(&self, at: Pos) -> Option<Pos> {
        let (content, campaign) = (&self.content, self.state.campaign.as_str());
        let map = content.overworld_of(campaign)?;
        let c = Chunk::new(at.x, at.y);
        let holds = content.placed_at(campaign, c);
        let drawn = match holds {
            Some(Placed::Level(id, level)) if content.terrain(*map.terrain.get(at)?).settlement => {
                Some((id, level))
            }
            Some(Placed::Floor(id)) => content.drawn(id).map(|level| (id, level)),
            _ => None,
        };
        if let Some((id, level)) = drawn {
            let lies = content.world_of(campaign)?.place(id)?;
            return Some(lies.cell(level.player_start?));
        }
        if matches!(holds, Some(Placed::Floor(id)) if content.is_entrance(id)) {
            let caves = &self.state.levels.get(SURFACE)?.caves;
            let landings = caves.iter().map(|cave| cave.landing);
            return landings.into_iter().find(|p| Chunk::of(*p) == c);
        }
        if !content.terrain(*map.terrain.get(at)?).settlement {
            return None;
        }
        let of = (campaign, self.state.seed);
        let square = (self.lay.as_ref()?.terrain(content, of, &local_area_id(at))).ok()?;
        Some(shifted(square.start()?, c.origin()))
    }

    /// `>` on the map's cell `at` onto the walk, saying `what` (module docs); if `own`,
    /// where its square has it ([`World::own_landing`]). Whether it was done.
    pub(in crate::world) fn descend_onto_walk(
        &mut self,
        (at, own): (Pos, bool),
        what: Msg,
        events: &mut Vec<Event>,
    ) -> bool {
        if !self.make_surface() {
            return false;
        }
        let from = self.state.current_level.clone();
        let side = self.state.last_step.map(Dir::opposite);
        let c = Chunk::new(at.x, at.y);
        // Straight back down onto the surface held, the player comes down where they went up;
        // elsewhere, it is stored first.
        let back = self.state.walk_left.filter(|&p| Chunk::of(p) == c);
        if back.is_none() {
            self.let_walk_go();
        }
        // The arrival's focus first, so where the player comes down is sought in the square
        // as it is (`anchor.rs`); the travel's own anchoring then finds it done.
        let thawed = self.anchor_arrival(SURFACE, back.unwrap_or(c.origin()));
        let own = own.then(|| self.own_landing(at)).flatten();
        let landing = (own.or(back)).unwrap_or_else(|| self.walk_landing(c, side));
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
        self.say(what);
        true
    }

    /// Where the player comes down in loaded chunk `c` of the surface: on side `side` as a local
    /// area's arrival is, else (no side, or none walkable there) the walkable cell nearest its
    /// middle, else its middle (as one not loaded); never under the roof of a branch's floor that
    /// stands there.
    pub(super) fn walk_landing(&self, c: Chunk, side: Option<Dir>) -> Pos {
        let o = c.origin();
        let middle = Pos::new(CHUNK / 2, CHUNK / 2);
        let cell = |p: Pos| Pos::new(o.x + p.x, o.y + p.y);
        let level = self.state.levels.get(SURFACE);
        let Some((level, cells)) = level.and_then(|l| Some((l, l.terrain.chunk(c)?))) else {
            return cell(middle);
        };
        let holds = self.content.placed_at(&self.state.campaign, c);
        let floor = matches!(holds, Some(Placed::Floor(_)));
        // Close under a castle's walls its household is about, and `<` refused: its west side,
        // then.
        let side = side.or(floor.then_some(Dir::W));
        let grid = Grid::from_vec(CHUNK, CHUNK, cells.to_vec());
        let walkable = |p: &Pos| {
            self.content.terrain(grid[*p]).walkable
                && !(floor && level.roofed_at(&self.content, cell(*p)))
        };
        let nearest = || {
            (grid.iter().map(|(p, _)| p))
                .filter(walkable)
                .min_by_key(|p| (p.chebyshev(middle), p.y, p.x))
        };
        let p = (side.and_then(|s| arrival(&grid, &self.content, s)))
            .or_else(nearest)
            .unwrap_or(middle);
        cell(p)
    }

    /// Holds the land around cell `at` while the player stands above it, on a storey (module docs):
    /// as they left it by the stairs there, or made or loaded back, its focus frozen.
    pub(in crate::world) fn hold_land(&mut self, at: Pos) {
        let held = self.state.walk_left.map(Chunk::of);
        if held == Some(Chunk::of(at)) {
            return;
        }
        self.let_walk_go();
        if self.make_surface() {
            self.anchor_arrival(SURFACE, at);
            self.freeze_focus(SURFACE);
            self.state.walk_left = Some(at);
        }
    }

    /// Stores the surface held while the player is on the map or on a storey, if it is (module
    /// docs): they go on from where they went up.
    pub(in crate::world) fn let_walk_go(&mut self) {
        if self.state.walk_left.take().is_some() {
            self.store_left(SURFACE);
        }
    }

    /// On the map, asks the worker (`worker.rs`) for the terrain a meeting or `>` would make at
    /// once: the focus of the player's cell's square, then what the next cell the way they are
    /// going adds to it. It replaces what was asked before, as the walk's ask replaces this.
    pub(in crate::world) fn ask_under_map(&mut self) {
        let at = self.player_pos();
        let here = Chunk::new(at.x, at.y);
        let next = self.state.last_step.map(|d| at.step(d));
        let next = next.map(|p| Chunk::new(p.x, p.y));
        let from = (self.state.current_level.as_str(), here, next.as_slice(), 0);
        if !self.worker.moved(from) {
            return;
        }
        let Some(lay) = &self.lay else {
            return;
        };
        let (campaign, seed) = (&self.state.campaign, self.state.seed);
        let surface = self.state.levels.get(SURFACE);
        let beyond = |c: &Chunk| (c.x - here.x).abs() > 1 || (c.y - here.y).abs() > 1;
        let keys = focus_of(here)
            .chain(next.into_iter().flat_map(focus_of).filter(beyond))
            .filter(|&c| surface.is_none_or(|l| l.residency(c) != Residency::Loaded))
            .filter(|&c| !self.chunk_cache.keeps_evicted((SURFACE, c)))
            .filter_map(|c| self.content.surface_square(campaign, c))
            .map(|square| (campaign.clone(), seed, square))
            .collect();
        self.worker.ask((&self.content, lay), keys);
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
