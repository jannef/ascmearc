//! The plan of a campaign's world (`docs/design/continuous-world.md` §10.2): which place owns each
//! chunk at each depth, and which places a stair or a passage joins. The content alone decides it,
//! so a world whose places collide or cannot be reached is refused as it loads. The seed draws only
//! the cells of the stairs and passages (`mapgen/plan.rs`).
//!
//! - **A branch** lies in the column of its entrance's square (a tower in its clearing's; one with
//!   no entrance on the map counts from its `bottom`'s chunk), each floor centred in the chunks it
//!   covers: `size`, `chunk`, and `z` of `[dungeon.level]` and `[[dungeon.levels]]`
//!   ([`super::DungeonDef::z`]).
//! - **A hand-made level** under a branch's last floor is centred in that floor's chunk. One under
//!   another hand-made level has its `<` under the way down, the map turned where it would leave
//!   the chunk as drawn (one with special rooms or shops never is).
//! - **Two joined places at one depth** lie side by side, and a passage joins them; at two depths
//!   they share a chunk, and a stair does. A stair past other depths needs its chunk there free.
//! - **Outside the world**: an endless branch, whose entrance's column stays rock; a portal's
//!   Pits; and a branch neither the map nor a placed level leads to.

use super::level::LevelTemplate;
use super::vault_turn::Turn;
use super::{Content, DungeonDef, StairsDir, centred};
use crate::chunk::{CHUNK, Chunk, chunks_of};
use crate::geom::Pos;
use ascmearc_floors::Rect;
use std::collections::{BTreeMap, BTreeSet};

/// The most chunks a floor covers (`docs/design/continuous-world.md` §3.4).
const MOST: usize = 4;

/// Where a place lies in the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub z: i32,
    /// Its cells on the world's grid.
    pub cells: Rect,
    /// How its map lies in them: only a hand-made level's is turned.
    pub turn: Turn,
}

/// A staircase, on one cell of the two depths it joins and of every depth between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stair {
    pub cell: Pos,
    /// The upper depth and the lower.
    pub z: (i32, i32),
}

impl Stair {
    pub(crate) fn new(cell: Pos, a: i32, b: i32) -> Self {
        let z = (a.min(b), a.max(b));
        Self { cell, z }
    }
}

/// The places of a world.
#[derive(Clone, Debug, Default)]
pub(crate) struct Places {
    places: BTreeMap<String, Placement>,
    /// Whose each chunk is, by depth.
    owners: BTreeMap<(i32, Chunk), String>,
    /// The stairs between two hand-made levels.
    pub stairs: Vec<Stair>,
    /// Each two places a passage joins.
    pub passages: Vec<(String, String)>,
    /// The columns nothing digs into: under an endless branch's entrance.
    pub closed: BTreeSet<Chunk>,
}

/// The cells of a map of `size` whose top-left chunk is `chunk`: centred in the chunks it covers.
pub(crate) fn lies(chunk: Chunk, size: (i32, i32)) -> Rect {
    let across = |n: i32| (n + CHUNK - 1) / CHUNK * CHUNK;
    let (o, at) = (
        chunk.origin(),
        centred((across(size.0), across(size.1)), size),
    );
    Rect::new(o.x + at.x, o.y + at.y, size.0, size.1)
}

/// The cells a passage between two places at one depth may cross at, one of each place's chunks;
/// none unless they lie side by side.
pub(crate) fn crossings(a: Rect, b: Rect) -> Vec<(Pos, Pos)> {
    // `a` to the west or the north.
    let before = |a: Rect, b: Rect| -> Vec<(Pos, Pos)> {
        let end = Chunk::of(Pos::new(a.x + a.w - 1, a.y + a.h - 1));
        let start = Chunk::of(Pos::new(b.x, b.y));
        let (a, b, line) = (a.grown(-4), b.grown(-4), start.origin());
        let rows = a.y.max(b.y)..(a.y + a.h).min(b.y + b.h);
        let columns = a.x.max(b.x)..(a.x + a.w).min(b.x + b.w);
        if end.x + 1 == start.x {
            rows.map(|y| (Pos::new(line.x - 1, y), Pos::new(line.x, y)))
                .collect()
        } else if end.y + 1 == start.y {
            (columns.map(|x| (Pos::new(x, line.y - 1), Pos::new(x, line.y)))).collect()
        } else {
            Vec::new()
        }
    };
    match before(a, b) {
        none if none.is_empty() => before(b, a).into_iter().map(|(b, a)| (a, b)).collect(),
        cells => cells,
    }
}

fn size(level: &LevelTemplate) -> (i32, i32) {
    (level.terrain.width(), level.terrain.height())
}

impl Places {
    pub fn get(&self, id: &str) -> Option<&Placement> {
        self.places.get(id)
    }

    /// The place that owns chunk `c` at depth `z`; `None`: the map's square at 0, rock below it,
    /// air above.
    pub fn at(&self, c: Chunk, z: i32) -> Option<&str> {
        self.owners.get(&(z, c)).map(String::as_str)
    }

    /// The places of `campaign`'s world, its map `size` squares with these hand-made levels on the
    /// surface and the levels its locations lead to.
    pub(super) fn lay(
        content: &Content,
        campaign: &str,
        map: (i32, i32),
        (surface, locations): (&BTreeMap<Chunk, String>, &BTreeMap<Chunk, String>),
    ) -> Result<Self, String> {
        let mut plan = Self::default();
        for (c, id) in surface {
            let level = content.level(id).ok_or("no such level")?;
            let cells = lies(*c, size(level));
            plan.claim(map, id, (0, cells, Turn::NONE))?;
        }
        let branches: Vec<&DungeonDef> = (content.dungeons())
            .filter(|d| d.campaign.as_deref() == Some(campaign))
            .filter(|d| d.endless.is_none() && d.portal.is_none())
            .collect();
        let entrance = |def: &DungeonDef| {
            (locations.iter()).find_map(|(c, to)| (*to == def.level_id(1)).then_some(*c))
        };
        // Each place may be what another counts from.
        loop {
            let placed = plan.places.len();
            for def in &branches {
                let from = match (&def.tower, &def.bottom) {
                    (Some(tower), _) => Some(&tower.clearing),
                    (None, bottom) => bottom.as_ref(),
                };
                let from = || Some(plan.get(from?)?.chunk());
                if plan.get(&def.level_id(1)).is_none()
                    && let Some(base) = entrance(def).or_else(from)
                {
                    plan.lay_branch(content, map, (def, base))?;
                }
            }
            let levels =
                (content.levels()).filter(|l| content.level_campaign(&l.id) == Some(campaign));
            for level in levels {
                if plan.get(&level.id).is_none() {
                    plan.lay_under(content, map, level)?;
                }
            }
            if plan.places.len() == placed {
                break;
            }
        }
        plan.join(content, (&branches, locations), entrance)?;
        Ok(plan)
    }

    fn claim(
        &mut self,
        (width, height): (i32, i32),
        id: &str,
        (z, cells, turn): (i32, Rect, Turn),
    ) -> Result<(), String> {
        for c in chunks_of(cells) {
            let at = format!("`{id}` at chunk ({}, {}), z = {z}", c.x, c.y);
            if !(0..width).contains(&c.x) || !(0..height).contains(&c.y) {
                return Err(format!("{at}: off the map ({width} × {height} squares)"));
            }
            if let Some(other) = self.owners.insert((z, c), id.to_owned()) {
                return Err(format!("{at}: `{other}` lies there"));
            }
        }
        self.places
            .insert(id.to_owned(), Placement { z, cells, turn });
        Ok(())
    }

    /// The floors of `def`, counted from chunk `base`, and a tower's top.
    fn lay_branch(
        &mut self,
        content: &Content,
        map: (i32, i32),
        (def, base): (&DungeonDef, Chunk),
    ) -> Result<(), String> {
        for depth in 1..=def.depth {
            let Some(floor) = def.plan(depth) else {
                continue;
            };
            let chunk = Chunk::new(base.x + floor.chunk.x, base.y + floor.chunk.y);
            let (cells, id) = (
                lies(chunk, (floor.width, floor.height)),
                def.level_id(depth),
            );
            let covers = chunks_of(cells).count();
            if covers > MOST {
                return Err(format!(
                    "`{id}`, {} × {} cells, covers {covers} chunks of {CHUNK} × {CHUNK}: a floor \
                     covers at most {MOST}",
                    cells.w, cells.h
                ));
            }
            self.claim(map, &id, (def.z(depth), cells, Turn::NONE))?;
        }
        let Some(tower) = &def.tower else {
            return Ok(());
        };
        let top = content.level(&tower.top).ok_or("a tower with no top")?;
        let cells = lies(base, size(top));
        let z = def.z(def.depth) - 2;
        self.claim(map, &tower.top, (z, cells, Turn::NONE))
    }

    /// Hand-made `level`, if a way down of a place laid already leads to it and its `<` back.
    fn lay_under(
        &mut self,
        content: &Content,
        map: (i32, i32),
        level: &LevelTemplate,
    ) -> Result<(), String> {
        for link in level.stairs.iter().filter(|s| s.dir == StairsDir::Up) {
            let Some((id, above)) = (link.to.as_deref()).and_then(|to| Some((to, *self.get(to)?)))
            else {
                continue;
            };
            let z = above.z + 2;
            let (w, h) = size(level);
            if let Some((def, depth)) = content.branch_level(id) {
                if depth == def.depth && def.bottom.as_ref() == Some(&level.id) {
                    let cells = lies(above.chunk(), (w, h));
                    return self.claim(map, &level.id, (z, cells, Turn::NONE));
                }
                continue;
            }
            let down =
                (content.level(id)).and_then(|l| Some((l, l.way(StairsDir::Down, &level.id)?)));
            let Some((over, down)) = down else {
                continue;
            };
            let down = above.turn.pos(down, size(over).0, size(over).1);
            let cell = Pos::new(above.cells.x + down.x, above.cells.y + down.y);
            let chunk = Chunk::of(cell);
            // What a turned map leaves behind (`turned_template`).
            let turns = level.rooms.is_empty() && level.shops.is_empty();
            let mut ways = Turn::ALL.into_iter().filter(|t| turns || *t == Turn::NONE);
            let laid = ways.find_map(|turn| {
                let (up, (w, h)) = (turn.pos(link.pos, w, h), turn.size(w, h));
                let cells = Rect::new(cell.x - up.x, cell.y - up.y, w, h);
                chunks_of(cells)
                    .all(|c| c == chunk)
                    .then_some((cells, turn))
            });
            let (cells, turn) = laid.ok_or_else(|| {
                format!(
                    "level `{}`: turned any way it may be, it leaves chunk ({}, {}) with its `<` \
                     under the way down of `{id}`",
                    level.id, chunk.x, chunk.y
                )
            })?;
            self.stairs.push(Stair::new(cell, above.z, z));
            return self.claim(map, &level.id, (z, cells, turn));
        }
        Ok(())
    }

    /// Checks that every two joined places can be (module docs), and gathers the passages.
    fn join(
        &mut self,
        content: &Content,
        (branches, locations): (&[&DungeonDef], &BTreeMap<Chunk, String>),
        entrance: impl Fn(&DungeonDef) -> Option<Chunk>,
    ) -> Result<(), String> {
        let endless = |to: &str| {
            content
                .branch_level(to)
                .is_some_and(|(d, _)| d.endless.is_some())
        };
        self.closed = (locations.iter())
            .filter(|(_, to)| endless(to))
            .map(|(c, _)| *c)
            .collect();
        if let Some(((z, c), id)) =
            (self.owners.iter()).find(|((z, c), _)| *z > 0 && self.closed.contains(c))
        {
            return Err(format!(
                "`{id}` at chunk ({}, {}), z = {z}: nothing lies under the entrance of an \
                 endless branch",
                c.x, c.y
            ));
        }
        let mut shafts = BTreeSet::new();
        for def in branches {
            let first = def.level_id(1);
            let Some(place) = self.get(&first) else {
                continue;
            };
            let mut above = (first.clone(), *place);
            // The entrance, a gate where the first floor is on the surface.
            if let Some(square) = entrance(def).filter(|_| place.z != 0) {
                let square = match chunks_of(place.cells).any(|c| c == square) {
                    true => square,
                    // A way out of another place (Ūtgang), reached from there: its mouth moves
                    // over it as the underground goes live (V6), and this arm goes.
                    false if def.below.is_some() => place.chunk(),
                    false => {
                        return Err(format!(
                            "`{first}` does not lie under its entrance's square ({}, {})",
                            square.x, square.y
                        ));
                    }
                };
                self.pass(&mut shafts, &first, (vec![square], 0, place.z))?;
            }
            let on = match &def.tower {
                Some(tower) => Some(tower.top.clone()),
                None => def.down_to(&above.0, def.depth),
            };
            for id in (2..=def.depth).map(|d| def.level_id(d)).chain(on) {
                let Some(place) = self.get(&id).copied() else {
                    continue;
                };
                let (from, last) = std::mem::replace(&mut above, (id.clone(), place));
                if last.z == place.z {
                    if crossings(last.cells, place.cells).is_empty() {
                        return Err(format!(
                            "`{from}` leads to `{id}` at its own depth, z = {}, but they do not lie \
                             side by side",
                            place.z
                        ));
                    }
                    self.passages.push((from, id));
                    continue;
                }
                let shared: Vec<Chunk> = chunks_of(last.cells)
                    .filter(|c| chunks_of(place.cells).any(|o| o == *c))
                    .collect();
                if shared.is_empty() {
                    return Err(format!(
                        "`{from}` leads to `{id}` at another depth, but they share no chunk"
                    ));
                }
                self.pass(&mut shafts, &id, (shared, last.z, place.z))?;
            }
        }
        Ok(())
    }

    /// Takes the chunks a stair of `id` between depths `a` and `b` may pass on its way.
    fn pass(
        &self,
        shafts: &mut BTreeSet<(i32, Chunk)>,
        id: &str,
        (chunks, a, b): (Vec<Chunk>, i32, i32),
    ) -> Result<(), String> {
        for z in (a.min(b) + 2..a.max(b)).step_by(2) {
            for &c in &chunks {
                let other = self.at(c, z);
                if other.is_some() || !shafts.insert((z, c)) {
                    return Err(format!(
                        "the stair to `{id}` passes chunk ({}, {}) at z = {z}, where {} is",
                        c.x,
                        c.y,
                        other.map_or("another stair".into(), |o| format!("`{o}`"))
                    ));
                }
            }
        }
        Ok(())
    }
}

impl Placement {
    /// A map of `size` that is a level of its own.
    pub(crate) fn alone(size: (i32, i32)) -> Self {
        let cells = Rect::new(0, 0, size.0, size.1);
        let turn = Turn::NONE;
        Self { z: 0, cells, turn }
    }

    /// Where cell `p` of the place's map, as it is drawn, lies.
    pub(crate) fn cell(&self, p: Pos) -> Pos {
        let (w, h) = self.turn.size(self.cells.w, self.cells.h);
        let p = self.turn.pos(p, w, h);
        Pos::new(self.cells.x + p.x, self.cells.y + p.y)
    }

    /// The same, counted from the top-left cell of its top-left chunk.
    pub(crate) fn in_chunk(&self) -> Self {
        let o = self.chunk().origin();
        let Rect { x, y, w, h } = self.cells;
        let cells = Rect::new(x - o.x, y - o.y, w, h);
        Self { cells, ..*self }
    }

    /// Its top-left chunk.
    pub fn chunk(&self) -> Chunk {
        Chunk::of(Pos::new(self.cells.x, self.cells.y))
    }
}
