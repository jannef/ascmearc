//! A level's terrain and the player's memory of it (#3269), one type whose fields no code outside
//! this file can reach: the cells are read through [`Terrain`]'s `Deref` to its grid (read-only)
//! and changed only through the methods below, so the memory stays right by construction.
//!
//! **The memory** is a bit per cell seen ([`Seen`]) and, apart, the cells seen whose terrain has
//! changed since, each with the terrain remembered there (`outdated`). What the player remembers
//! at a cell seen is the terrain there now, unless `outdated` says otherwise.
//!
//! **The writers**, each named for what it is:
//! - [`Terrain::change`]: a change of terrain on a level made, by any rule (through
//!   `LevelState::put_terrain`). A cell seen keeps what was remembered there in `outdated`,
//!   unless that is what it becomes (the one rule).
//! - [`Terrain::generated`], [`Terrain::world`], and [`Terrain::load_made`]: terrain as it is
//!   made, which nobody has seen yet.
//! - [`Terrain::store`] and [`Terrain::unstore`]: a world's chunk put out of the grid and back,
//!   with its memory (`stored.rs`).
//! - [`Terrain::decorate`]: the graves only (`graves.rs`), decoration the memory follows.
//! - [`Terrain::remember`]: the player sees or learns what is at a cell.
//!
//! **The shade** of the sun and the moons on the current level ([`Shade`], `light/shade.rs`) is
//! derived from the cells, so every writer above that changes them tells it what changed; the
//! world sets it for the sky of the moment ([`Terrain::reshade`]) and drops it as the player
//! leaves the level ([`Terrain::unshade`]). Never saved or compared.

use super::level::by_pos;
use crate::chunk::{CHUNK, CHUNK_CELLS, Chunk};
use crate::content::TerrainId;
use crate::geom::Pos;
use crate::level_grid::LevelGrid;
use crate::light::Area;
use crate::light::shade::Shade;
use crate::seen::{self, Seen};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A level's terrain and what the player remembers of it (module docs).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawTerrain")]
pub struct Terrain {
    /// The terrain of every cell.
    grid: LevelGrid<TerrainId>,
    /// The cells the player has seen.
    seen: Seen,
    /// The cells seen whose terrain changed since, each with the terrain remembered there.
    #[serde(default, with = "by_pos")]
    outdated: BTreeMap<Pos, TerrainId>,
    /// The shade of the sun and the moons on its cells, while it is the current level's.
    #[serde(skip)]
    shade: Shade,
}

/// A [`Terrain`] as a save holds it, checked before it is one.
#[derive(Deserialize)]
struct RawTerrain {
    grid: LevelGrid<TerrainId>,
    seen: Seen,
    #[serde(default, with = "by_pos")]
    outdated: BTreeMap<Pos, TerrainId>,
}

impl TryFrom<RawTerrain> for Terrain {
    type Error = String;

    fn try_from(raw: RawTerrain) -> Result<Self, String> {
        let RawTerrain {
            grid,
            seen,
            outdated,
        } = raw;
        if !seen.same_shape(&grid) {
            return Err("the cells seen are not the terrain's shape".to_owned());
        }
        if let Some(p) = outdated.keys().find(|&&p| !seen.get(p)) {
            return Err(format!("{p:?} is remembered but not seen"));
        }
        Ok(Self {
            grid,
            seen,
            outdated,
            shade: Shade::default(),
        })
    }
}

impl std::ops::Deref for Terrain {
    type Target = LevelGrid<TerrainId>;

    /// The cells, read-only.
    #[inline]
    fn deref(&self) -> &LevelGrid<TerrainId> {
        &self.grid
    }
}

/// A chunk's terrain and memory out of the grid (`stored.rs`).
pub(super) struct ChunkCells {
    /// Its terrain, row-major.
    pub cells: Vec<TerrainId>,
    /// Its cells seen, as run lengths ([`seen::runs`]).
    pub seen: Vec<u32>,
    /// Its cells seen whose terrain changed since, by index, with what is remembered there.
    pub outdated: Vec<(u16, TerrainId)>,
}

impl Terrain {
    /// A level's terrain as it is made, nothing of it seen.
    pub(crate) fn generated(grid: LevelGrid<TerrainId>) -> Self {
        Self {
            seen: Seen::like(&grid),
            grid,
            outdated: BTreeMap::new(),
            shade: Shade::default(),
        }
    }

    /// A world's terrain, `width × height` cells (whole chunks), no chunk made.
    pub(crate) fn world(width: i32, height: i32) -> Self {
        Self::generated(LevelGrid::chunked(width, height))
    }

    /// The terrain the player remembers at `p`; `None` where they have never seen it (or its
    /// chunk is not loaded).
    #[inline]
    pub(crate) fn remembered(&self, p: Pos) -> Option<TerrainId> {
        if !self.seen.get(p) {
            return None;
        }
        if !self.outdated.is_empty()
            && let Some(&t) = self.outdated.get(&p)
        {
            return Some(t);
        }
        self.grid.get(p).copied()
    }

    /// The player remembers `terrain` at `p` (seen now, or learnt): kept in `outdated` only
    /// where it is not the terrain there. Nothing where `p` is not loaded.
    pub(crate) fn remember(&mut self, p: Pos, terrain: TerrainId) {
        if !self.seen.set(p, true) {
            return;
        }
        if self.grid.get(p) == Some(&terrain) {
            if !self.outdated.is_empty() {
                self.outdated.remove(&p);
            }
        } else {
            self.outdated.insert(p, terrain);
        }
    }

    /// Puts `terrain` at `p`, giving back what was there; `None` (and nothing done) where `p` is
    /// off the level or its chunk is not loaded. Only `LevelState::put_terrain` calls this.
    ///
    /// The one rule: a cell seen keeps what was remembered there (in `outdated`), unless that
    /// is what it becomes. The player sees the change when they see the cell again.
    pub(super) fn change(&mut self, p: Pos, terrain: TerrainId) -> Option<TerrainId> {
        let was = *self.grid.get(p)?;
        if was != terrain && self.seen.get(p) {
            let kept = *self.outdated.entry(p).or_insert(was);
            if kept == terrain {
                self.outdated.remove(&p);
            }
        }
        self.grid.set(p, terrain);
        self.shade.changed(&self.grid, p, was, terrain);
        Some(was)
    }

    /// Puts `terrain` at `p` as decoration the player's memory follows: a cell seen remembers
    /// `terrain`. Only the graves (`graves.rs`): the run's dead laid in a level's burial places
    /// and taken out for the state hash, as if the level had been made with them.
    pub(in crate::world) fn decorate(&mut self, p: Pos, terrain: TerrainId) {
        let Some(&was) = self.grid.get(p) else {
            return;
        };
        self.grid.set(p, terrain);
        if !self.outdated.is_empty() {
            self.outdated.remove(&p);
        }
        self.shade.changed(&self.grid, p, was, terrain);
    }

    /// Loads chunk `c` of a world just made: its terrain (row-major), nothing of it seen.
    pub(super) fn load_made(&mut self, c: Chunk, cells: Vec<TerrainId>) {
        self.grid.load(c, cells);
        self.seen.load(c, vec![0; seen::CHUNK_WORDS]);
        self.shade.loaded(&self.grid, c);
    }

    /// Takes loaded chunk `c` out of the grid with its memory; `None` where it is not loaded.
    pub(super) fn store(&mut self, c: Chunk) -> Option<ChunkCells> {
        let cells = self.grid.unload(c)?;
        self.shade.unloaded(&self.grid, c);
        let words = self.seen.unload(c).unwrap_or_default();
        // Its column of entries at a time: cells are ordered by x, then y.
        let o = c.origin();
        let mut outdated = Vec::new();
        for x in o.x..o.x + CHUNK {
            let column = Pos::new(x, o.y)..Pos::new(x, o.y + CHUNK);
            let taken: Vec<_> = self.outdated.range(column).map(|(&p, &t)| (p, t)).collect();
            for (p, t) in taken {
                self.outdated.remove(&p);
                outdated.push((((p.y - o.y) * CHUNK + p.x - o.x) as u16, t));
            }
        }
        outdated.sort_unstable();
        Some(ChunkCells {
            cells,
            seen: seen::runs(&words, CHUNK_CELLS),
            outdated,
        })
    }

    /// Loads chunk `c` back from what [`Terrain::store`] took out.
    pub(super) fn unstore(&mut self, c: Chunk, chunk: ChunkCells) {
        let words = seen::from_runs(&chunk.seen, CHUNK_CELLS).unwrap_or_default();
        self.grid.load(c, chunk.cells);
        self.shade.loaded(&self.grid, c);
        self.seen.load(c, words);
        let o = c.origin();
        for (i, t) in chunk.outdated {
            let i = i32::from(i);
            let p = Pos::new(o.x + i % CHUNK, o.y + i / CHUNK);
            if i < CHUNK * CHUNK && self.seen.get(p) {
                self.outdated.insert(p, t);
            }
        }
    }

    /// The shade of the sun and the moons on it (`light/shade.rs`): kept only while it is the
    /// current level's.
    pub(crate) fn shade(&self) -> &Shade {
        &self.shade
    }

    /// Keeps its shade for the bodies of the sky casting `shadows` (`light::shade::shadows`)
    /// within `bound` (a world's focus; `None`: all of it), `content` giving the terrain's
    /// heights and roofs.
    pub(crate) fn reshade(
        &mut self,
        content: &crate::content::Content,
        shadows: &[Option<[i16; 2]>],
        bound: Option<Area>,
    ) {
        self.shade.set(&self.grid, content, shadows, bound);
    }

    /// Drops its shade: the level is no longer the player's.
    pub(crate) fn unshade(&mut self) {
        self.shade.clear();
    }

    /// Every terrain the player remembers other than the terrain now (a guard for loaded saves).
    pub(crate) fn outdated(&self) -> impl Iterator<Item = &TerrainId> {
        self.outdated.values()
    }
}

#[cfg(test)]
impl Terrain {
    /// The player no longer remembers anything at `p`.
    pub(crate) fn forget(&mut self, p: Pos) {
        self.seen.set(p, false);
        self.outdated.remove(&p);
    }

    /// Unloads chunk `c` of a world, its memory with it.
    pub(super) fn unload(&mut self, c: Chunk) {
        self.grid.unload(c);
        self.shade.unloaded(&self.grid, c);
        self.seen.unload(c);
    }

    /// How many loaded cells the player remembers.
    pub(crate) fn remembered_cells(&self) -> usize {
        (self.grid.iter())
            .filter(|(p, _)| self.seen.get(*p))
            .count()
    }

    /// What the player remembers at each loaded cell, in the grid's order.
    pub(crate) fn memory_cells(&self) -> Vec<Option<TerrainId>> {
        (self.grid.iter())
            .map(|(p, _)| self.remembered(p))
            .collect()
    }
}
