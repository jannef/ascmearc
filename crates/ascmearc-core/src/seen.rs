//! The cells of a level the player has seen, a bit each (#3269, a proof of concept): the
//! terrain memory's "seen" half. What the player remembers at a cell seen is the terrain there
//! now, unless the level's `outdated` holds what they remember instead (`world/turn/memory.rs`).
//!
//! Shaped as the level's [`LevelGrid`]s are: dense, or cut into [`CHUNK`] × [`CHUNK`] chunks of
//! which only the loaded ones are kept, each its cells' bits row-major. A cell off the grid or
//! in a chunk not loaded reads as not seen. Written as run lengths (seen and not seen, in turn,
//! starting with not seen), so a level mostly unseen or mostly seen is a few numbers.

use crate::chunk::{CHUNK, CHUNK_CELLS, Chunk};
use crate::geom::Pos;
use crate::level_grid::LevelGrid;
use serde::{Deserialize, Serialize};

/// The words of a chunk's bits.
pub const CHUNK_WORDS: usize = CHUNK_CELLS.div_ceil(64);

/// A level's `width × height` cells seen, a bit each (module docs).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "RawSeen")]
pub struct Seen {
    width: i32,
    height: i32,
    /// A dense grid's width; 0 on a chunked one, so every read of a chunked one misses `dense`.
    dense_width: i32,
    /// A dense grid's bits, row-major; empty on a chunked one.
    dense: Vec<u64>,
    /// A chunked grid's chunks: a slot per chunk, row-major, a loaded one's holding its bits.
    chunks: Option<Box<Chunks>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Chunks {
    /// The grid's width in chunks.
    wide: i32,
    slots: Vec<Vec<u64>>,
    /// The loaded chunks, in world-coordinate order.
    loaded: Vec<Chunk>,
}

#[inline]
fn bit(words: &[u64], i: usize) -> bool {
    words.get(i / 64).is_some_and(|w| w >> (i % 64) & 1 == 1)
}

#[inline]
fn put(words: &mut [u64], i: usize, on: bool) {
    let (w, b) = (i / 64, 1u64 << (i % 64));
    match on {
        true => words[w] |= b,
        false => words[w] &= !b,
    }
}

/// The first `n` bits of `words` as run lengths, not seen first.
pub fn runs(words: &[u64], n: usize) -> Vec<u32> {
    let mut runs = Vec::new();
    let (mut on, mut len) = (false, 0u32);
    for i in 0..n {
        if bit(words, i) != on {
            runs.push(len);
            (on, len) = (!on, 0);
        }
        len += 1;
    }
    if len > 0 && on {
        runs.push(len);
    }
    runs
}

/// `n` bits from run lengths, not seen first; `None` if they do not add up to `n`.
pub fn from_runs(runs: &[u32], n: usize) -> Option<Vec<u64>> {
    let mut words = vec![0; n.div_ceil(64)];
    let (mut at, mut on) = (0usize, false);
    for &len in runs {
        let end = at.checked_add(len as usize).filter(|&e| e <= n)?;
        if on {
            (at..end).for_each(|i| put(&mut words, i, true));
        }
        (at, on) = (end, !on);
    }
    Some(words)
}

#[derive(Serialize, Deserialize)]
struct RawSeen {
    width: i32,
    height: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    runs: Option<Vec<u32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    chunks: Option<Vec<(Chunk, Vec<u32>)>>,
}

impl Serialize for Seen {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let cells = (self.width.max(0) as usize) * (self.height.max(0) as usize);
        let raw = match &self.chunks {
            None => RawSeen {
                width: self.width,
                height: self.height,
                runs: Some(runs(&self.dense, cells)),
                chunks: None,
            },
            Some(chunks) => RawSeen {
                width: self.width,
                height: self.height,
                runs: None,
                chunks: Some(
                    (chunks.loaded.iter())
                        .map(|&c| (c, runs(&chunks.slots[chunks.slot(c)], CHUNK_CELLS)))
                        .collect(),
                ),
            },
        };
        raw.serialize(s)
    }
}

impl TryFrom<RawSeen> for Seen {
    type Error = String;

    fn try_from(raw: RawSeen) -> Result<Self, String> {
        let RawSeen {
            width,
            height,
            runs,
            chunks,
        } = raw;
        if width < 0 || height < 0 {
            return Err(format!("a {width}×{height} grid"));
        }
        match (runs, chunks) {
            (Some(runs), None) => {
                let mut seen = Self::dense(width, height);
                let cells = (width as usize) * (height as usize);
                seen.dense = from_runs(&runs, cells).ok_or("runs off a grid")?;
                Ok(seen)
            }
            (None, Some(chunks)) => {
                if width % CHUNK != 0 || height % CHUNK != 0 {
                    return Err(format!("a {width}×{height} grid is not cut into chunks"));
                }
                let mut seen = Self::chunked(width, height);
                for (c, runs) in chunks {
                    if !seen.has_chunk(c) || seen.is_loaded(c) {
                        return Err(format!("chunk {c:?} of a {width}×{height} grid"));
                    }
                    seen.load(c, from_runs(&runs, CHUNK_CELLS).ok_or("runs off a chunk")?);
                }
                Ok(seen)
            }
            _ => Err("a grid has either runs or chunks".to_owned()),
        }
    }
}

impl Chunks {
    #[inline]
    fn slot(&self, c: Chunk) -> usize {
        (c.y * self.wide + c.x) as usize
    }
}

impl Seen {
    /// A dense `width × height` grid, nothing seen.
    pub fn dense(width: i32, height: i32) -> Self {
        let cells = (width.max(0) as usize) * (height.max(0) as usize);
        Self {
            width,
            height,
            dense_width: width,
            dense: vec![0; cells.div_ceil(64)],
            chunks: None,
        }
    }

    /// A chunked `width × height` grid (whole chunks) with no chunk loaded.
    pub fn chunked(width: i32, height: i32) -> Self {
        let wide = width / CHUNK;
        Self {
            width,
            height,
            dense_width: 0,
            dense: Vec::new(),
            chunks: Some(Box::new(Chunks {
                wide,
                slots: (0..wide * (height / CHUNK)).map(|_| Vec::new()).collect(),
                loaded: Vec::new(),
            })),
        }
    }

    /// A grid the shape of `grid`, with the same chunks loaded, nothing seen.
    pub fn like<T>(grid: &LevelGrid<T>) -> Self {
        if grid.dense().is_some() {
            return Self::dense(grid.width(), grid.height());
        }
        let mut seen = Self::chunked(grid.width(), grid.height());
        for c in grid.loaded() {
            seen.load(c, vec![0; CHUNK_WORDS]);
        }
        seen
    }

    fn has_chunk(&self, c: Chunk) -> bool {
        (0..self.width / CHUNK).contains(&c.x) && (0..self.height / CHUNK).contains(&c.y)
    }

    /// Whether `grid` has this one's shape: as large, and, chunked, the same chunks loaded.
    pub fn same_shape<T>(&self, grid: &LevelGrid<T>) -> bool {
        let shape = match &self.chunks {
            None => grid.dense().is_some(),
            Some(chunks) => {
                grid.dense().is_none() && grid.loaded().eq(chunks.loaded.iter().copied())
            }
        };
        shape && (self.width, self.height) == (grid.width(), grid.height())
    }

    /// Loads chunk `c` with its bits ([`CHUNK_WORDS`] words).
    ///
    /// # Panics
    /// If the grid is dense or `c` is off it.
    pub fn load(&mut self, c: Chunk, mut words: Vec<u64>) {
        assert!(self.has_chunk(c), "chunk {c:?} is off the grid");
        words.resize(CHUNK_WORDS, 0);
        let chunks = self.chunks.as_mut().expect("a dense grid has no chunks");
        let slot = chunks.slot(c);
        chunks.slots[slot] = words;
        if let Err(at) = chunks.loaded.binary_search(&c) {
            chunks.loaded.insert(at, c);
        }
    }

    /// Unloads chunk `c`, giving back its bits if it was loaded.
    pub fn unload(&mut self, c: Chunk) -> Option<Vec<u64>> {
        if !self.has_chunk(c) {
            return None;
        }
        let chunks = self.chunks.as_mut()?;
        let slot = chunks.slot(c);
        let words = std::mem::take(&mut chunks.slots[slot]);
        chunks.loaded.retain(|&l| l != c);
        (!words.is_empty()).then_some(words)
    }

    pub fn is_loaded(&self, c: Chunk) -> bool {
        let Some(chunks) = self.chunks.as_ref().filter(|_| self.has_chunk(c)) else {
            return false;
        };
        !chunks.slots[chunks.slot(c)].is_empty()
    }

    /// Whether the cell at `p` was seen; `false` off the grid or in a chunk not loaded.
    #[inline]
    pub fn get(&self, p: Pos) -> bool {
        if p.x >= 0 && p.y >= 0 && p.x < self.dense_width && p.y < self.height {
            return bit(&self.dense, (p.y * self.dense_width + p.x) as usize);
        }
        self.chunk_get(p)
    }

    #[cold]
    #[inline(never)]
    fn chunk_get(&self, p: Pos) -> bool {
        match self.place(p) {
            Some((slot, i)) => bit(&self.chunks.as_ref().expect("chunked").slots[slot], i),
            None => false,
        }
    }

    /// The slot of the loaded chunk holding `p` and `p`'s bit in it.
    fn place(&self, p: Pos) -> Option<(usize, usize)> {
        let chunks = self.chunks.as_ref()?;
        if p.x < 0 || p.y < 0 || p.x >= self.width || p.y >= self.height {
            return None;
        }
        let (x, y, side) = (p.x as u32, p.y as u32, CHUNK as u32);
        let slot = ((y / side) * chunks.wide as u32 + x / side) as usize;
        let i = ((y % side) * side + x % side) as usize;
        (!chunks.slots[slot].is_empty()).then_some((slot, i))
    }

    /// Marks the cell at `p` seen or not; `false` (and nothing done) off the grid or in a chunk
    /// not loaded.
    pub fn set(&mut self, p: Pos, on: bool) -> bool {
        if p.x >= 0 && p.y >= 0 && p.x < self.dense_width && p.y < self.height {
            put(&mut self.dense, (p.y * self.dense_width + p.x) as usize, on);
            return true;
        }
        match self.place(p) {
            Some((slot, i)) => {
                put(
                    &mut self.chunks.as_mut().expect("chunked").slots[slot],
                    i,
                    on,
                );
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_lengths_give_back_the_bits() {
        let mut words = vec![0u64; 3];
        for i in [0, 1, 2, 64, 65, 100, 150, 191] {
            put(&mut words, i, true);
        }
        let r = runs(&words, 192);
        assert_eq!(from_runs(&r, 192), Some(words));
        assert_eq!(runs(&[0], 64), Vec::<u32>::new());
        assert_eq!(from_runs(&[65], 64), None);
    }
}
