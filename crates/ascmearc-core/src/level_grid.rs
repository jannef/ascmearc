//! A level's per-cell grids, its terrain and its memory: **dense** (every level but a world's) or
//! **chunked**, only the loaded chunks stored (`docs/design/continuous-world.md` §3.3).
//!
//! [`Grid`] itself stays dense: map generation, perception, and light work on dense grids alone,
//! as fast as before chunks. A level's grid holds a dense [`Grid`] and reads it first; a chunked
//! level's dense grid is empty, so every read misses it and goes to the chunks, out of line. Both
//! in one type, an enum or a test before each read, made generation 5 to 15 % slower and an
//! overworld turn up to 15 %.
//!
//! A chunked grid keeps a slot for every chunk on it, row-major, empty while the chunk is not
//! loaded: a cell's chunk is found by its index, never searched for. Sight and light read every
//! cell in view this way, and a search of a map of the loaded chunks per cell was a third of a
//! walking turn on the surface (#3256).

use crate::chunk::{CHUNK, CHUNK_CELLS, Chunk};
use crate::geom::Pos;
use crate::grid::Grid;
use serde::{Deserialize, Serialize};

/// A level's `width × height` grid of `T`: dense, or cut into [`CHUNK`] × [`CHUNK`] chunks of
/// which only the loaded ones are stored, each row-major. A cell of a chunk not loaded reads as
/// `None`, as one off the grid does. Read back (a save), a dense one's cells must fill its
/// dimensions and a chunked one's chunks must be whole and on it, or it is an error, never a grid
/// that panics when indexed (#1585).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "RawLevelGrid<T>")]
pub struct LevelGrid<T> {
    width: i32,
    height: i32,
    /// Every cell of a dense grid; empty (0 × 0) on a chunked one.
    dense: Grid<T>,
    /// A chunked grid's chunks; `None` on a dense one. Boxed, so that a dense level's grid is one
    /// word larger than its `Grid`, not more.
    chunks: Option<Box<Chunks<T>>>,
}

/// A chunked grid's chunks: a slot per chunk on the grid, row-major, a loaded chunk's holding its
/// cells and any other empty, and the loaded ones listed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Chunks<T> {
    /// The grid's width in chunks.
    wide: i32,
    slots: Vec<Vec<T>>,
    /// The loaded chunks, in world-coordinate order (§6.4): read every turn, a few of the
    /// thousands of slots.
    loaded: Vec<Chunk>,
}

impl<T> Chunks<T> {
    /// The slot of chunk `c`, which must be on the grid.
    #[inline]
    fn slot(&self, c: Chunk) -> usize {
        (c.y * self.wide + c.x) as usize
    }

    /// The slot of the chunk holding `p`, which must be on the grid, and `p`'s index in its
    /// cells: as [`Chunk::split`], in unsigned arithmetic, as `p` is never negative.
    #[inline]
    fn place(&self, p: Pos) -> (usize, usize) {
        let (x, y, side) = (p.x as u32, p.y as u32, CHUNK as u32);
        let slot = (y / side) * self.wide as u32 + x / side;
        (slot as usize, ((y % side) * side + x % side) as usize)
    }

    /// The loaded chunks with their cells, in world-coordinate order.
    fn iter(&self) -> impl Iterator<Item = (Chunk, &Vec<T>)> {
        (self.loaded.iter()).map(|&c| (c, &self.slots[self.slot(c)]))
    }
}

/// A level's grid as written, before its size is checked: a dense one with its `cells`, a
/// chunked one with its `chunks`, the other `None` (both always written: a save's format reads
/// its fields by their order, `docs/dev/saves.md`).
#[derive(Deserialize)]
struct RawLevelGrid<T> {
    width: i32,
    height: i32,
    cells: Option<Vec<T>>,
    chunks: Option<Vec<(Chunk, Vec<T>)>>,
}

impl<T: Serialize> Serialize for LevelGrid<T> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        /// [`RawLevelGrid`] as written, borrowing the cells.
        #[derive(Serialize)]
        struct Written<'a, T> {
            width: i32,
            height: i32,
            cells: Option<&'a [T]>,
            chunks: Option<Vec<(Chunk, &'a Vec<T>)>>,
        }
        let chunks = self.chunks.as_ref();
        Written {
            width: self.width,
            height: self.height,
            cells: chunks.is_none().then(|| self.dense.cells()),
            chunks: chunks.map(|chunks| chunks.iter().collect()),
        }
        .serialize(s)
    }
}

impl<T> TryFrom<RawLevelGrid<T>> for LevelGrid<T> {
    type Error = String;

    fn try_from(raw: RawLevelGrid<T>) -> Result<Self, String> {
        let RawLevelGrid {
            width,
            height,
            cells,
            chunks,
        } = raw;
        match (cells, chunks) {
            (Some(cells), None) => {
                let fits = width >= 0
                    && height >= 0
                    && Some(cells.len()) == (width as usize).checked_mul(height as usize);
                if !fits {
                    return Err(format!("a {width}×{height} grid has {} cells", cells.len()));
                }
                Ok(Grid::from_vec(width, height, cells).into())
            }
            (None, Some(chunks)) => {
                if !readable(width, height, true) {
                    return Err(format!("a {width}×{height} grid is not a world's chunks"));
                }
                let mut grid = Self::chunked(width, height);
                for (c, cells) in chunks {
                    let whole = grid.has_chunk(c) && cells.len() == CHUNK_CELLS;
                    if !whole || grid.is_loaded(c) {
                        return Err(format!("chunk {c:?} of a {width}×{height} grid"));
                    }
                    grid.load(c, cells);
                }
                Ok(grid)
            }
            _ => Err("a grid has either cells or chunks".to_owned()),
        }
    }
}

/// Whether a `width × height` grid can be cut into whole chunks.
fn chunk_sized(width: i32, height: i32) -> bool {
    width >= 0 && height >= 0 && width % CHUNK == 0 && height % CHUNK == 0
}

/// The most chunks a chunked grid read back may have (#3283): a slot of 24 bytes each, at most
/// 24 MiB, where the Ascmearc's surface has 7,200.
const MAX_CHUNKS: i64 = 1 << 20;

/// The most cells a dense grid read back may have (#3283): a level's every cell takes at least a
/// byte of its save, whose state is at most 64 MiB (`save.rs`, `MAX_BYTES`).
const MAX_CELLS: i64 = 1 << 26;

/// Whether a grid read back (a save) of `width × height`, chunked or dense, is no larger than a
/// level can be, so a damaged or crafted size is refused before room is made for it (#3283).
pub(crate) fn readable(width: i32, height: i32, chunked: bool) -> bool {
    let (w, h) = (i64::from(width), i64::from(height));
    match chunked {
        true => {
            chunk_sized(width, height)
                && (w / i64::from(CHUNK)) * (h / i64::from(CHUNK)) <= MAX_CHUNKS
        }
        false => width >= 0 && height >= 0 && w * h <= MAX_CELLS,
    }
}

impl<T> From<Grid<T>> for LevelGrid<T> {
    fn from(dense: Grid<T>) -> Self {
        Self {
            width: dense.width(),
            height: dense.height(),
            dense,
            chunks: None,
        }
    }
}

impl<T: PartialEq> PartialEq<Grid<T>> for LevelGrid<T> {
    fn eq(&self, other: &Grid<T>) -> bool {
        self.dense() == Some(other)
    }
}

impl<T: Clone> LevelGrid<T> {
    /// A grid the shape of this one filled with `fill`: as large, and, chunked, with the same
    /// chunks loaded.
    pub fn like<U: Clone>(&self, fill: U) -> LevelGrid<U> {
        let chunks = (self.chunks.as_ref()).map(|chunks| {
            let slots = (chunks.slots.iter())
                .map(|cells| match cells.is_empty() {
                    true => Vec::new(),
                    false => vec![fill.clone(); CHUNK_CELLS],
                })
                .collect();
            Box::new(Chunks {
                wide: chunks.wide,
                slots,
                loaded: chunks.loaded.clone(),
            })
        });
        LevelGrid {
            width: self.width,
            height: self.height,
            dense: Grid::new(self.dense.width(), self.dense.height(), fill),
            chunks,
        }
    }

    /// Resets every stored cell to `value`.
    pub fn fill(&mut self, value: T) {
        for chunk in self
            .chunks
            .iter_mut()
            .flat_map(|chunks| chunks.slots.iter_mut())
        {
            chunk.fill(value.clone());
        }
        self.dense.fill(value);
    }
}

impl<T> LevelGrid<T> {
    /// A chunked `width × height` grid with no chunk loaded.
    ///
    /// # Panics
    /// If the dimensions are not whole chunks.
    pub fn chunked(width: i32, height: i32) -> Self {
        assert!(chunk_sized(width, height), "a chunked grid is whole chunks");
        Self {
            width,
            height,
            dense: Grid::from_vec(0, 0, Vec::new()),
            chunks: Some(Box::new(Chunks {
                wide: width / CHUNK,
                slots: (0..(width / CHUNK) * (height / CHUNK))
                    .map(|_| Vec::new())
                    .collect(),
                loaded: Vec::new(),
            })),
        }
    }

    /// The dense grid, if this one is.
    pub fn dense(&self) -> Option<&Grid<T>> {
        self.chunks.is_none().then_some(&self.dense)
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    /// Whether `p` is on the grid, its chunk loaded or not.
    pub fn in_bounds(&self, p: Pos) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.width && p.y < self.height
    }

    /// Whether chunk `c` is on the grid, counted in chunks (a chunk's `origin` far off it
    /// overflows).
    fn has_chunk(&self, c: Chunk) -> bool {
        (0..self.width / CHUNK).contains(&c.x) && (0..self.height / CHUNK).contains(&c.y)
    }

    /// Loads chunk `c` of a chunked grid with its row-major `cells`, replacing what it held.
    ///
    /// # Panics
    /// If the grid is dense, `c` is off it, or `cells` is not a chunk's worth.
    pub fn load(&mut self, c: Chunk, cells: Vec<T>) {
        assert!(self.has_chunk(c), "chunk {c:?} is off the grid");
        assert_eq!(cells.len(), CHUNK_CELLS, "a chunk's worth of cells");
        let chunks = self.chunks.as_mut().expect("a dense grid has no chunks");
        let slot = chunks.slot(c);
        chunks.slots[slot] = cells;
        if let Err(at) = chunks.loaded.binary_search(&c) {
            chunks.loaded.insert(at, c);
        }
    }

    /// Unloads chunk `c`, giving back its cells if it was loaded.
    pub fn unload(&mut self, c: Chunk) -> Option<Vec<T>> {
        if !self.has_chunk(c) {
            return None;
        }
        let chunks = self.chunks.as_mut()?;
        let slot = chunks.slot(c);
        let cells = std::mem::take(&mut chunks.slots[slot]);
        chunks.loaded.retain(|&l| l != c);
        (!cells.is_empty()).then_some(cells)
    }

    /// Whether chunk `c` is loaded; a dense grid is not cut into chunks.
    pub fn is_loaded(&self, c: Chunk) -> bool {
        self.chunk(c).is_some()
    }

    /// The loaded chunks of a chunked grid, in world-coordinate order; none on a dense one.
    pub fn loaded(&self) -> impl Iterator<Item = Chunk> + '_ {
        self.chunks
            .iter()
            .flat_map(|chunks| chunks.iter().map(|(c, _)| c))
    }

    /// Chunk `c`'s cells, row-major, if it is loaded; `None` on a dense grid.
    pub fn chunk(&self, c: Chunk) -> Option<&[T]> {
        let chunks = self.chunks.as_ref().filter(|_| self.has_chunk(c))?;
        let cells = &chunks.slots[chunks.slot(c)];
        (!cells.is_empty()).then_some(cells.as_slice())
    }

    /// Whether `other` has this grid's shape: as large, and, chunked, the same chunks loaded.
    pub fn same_shape<U>(&self, other: &LevelGrid<U>) -> bool {
        let chunks = match (&self.chunks, &other.chunks) {
            (None, None) => true,
            (Some(a), Some(b)) => a.loaded == b.loaded,
            _ => false,
        };
        chunks && (self.width, self.height) == (other.width, other.height)
    }

    /// The cell at `p`; `None` off the grid or in a chunk not loaded.
    #[inline]
    pub fn get(&self, p: Pos) -> Option<&T> {
        match self.dense.get(p) {
            Some(cell) => Some(cell),
            None => self.chunk_cell(p),
        }
    }

    #[inline]
    pub fn get_mut(&mut self, p: Pos) -> Option<&mut T> {
        if self.dense.in_bounds(p) {
            return self.dense.get_mut(p);
        }
        self.chunk_cell_mut(p)
    }

    /// The cell at `p` of a chunked grid, if it is on the grid and its chunk is loaded: out of
    /// line and cold, so that a read inlines no more than a dense grid's (every level of a run
    /// is dense until the world is chunked).
    #[cold]
    #[inline(never)]
    fn chunk_cell(&self, p: Pos) -> Option<&T> {
        let chunks = self.chunks.as_ref().filter(|_| self.in_bounds(p))?;
        let (slot, i) = chunks.place(p);
        chunks.slots[slot].get(i)
    }

    #[cold]
    #[inline(never)]
    fn chunk_cell_mut(&mut self, p: Pos) -> Option<&mut T> {
        if !self.in_bounds(p) {
            return None;
        }
        let chunks = self.chunks.as_mut()?;
        let (slot, i) = chunks.place(p);
        chunks.slots[slot].get_mut(i)
    }

    /// Sets the cell at `p`; returns `false` (and does nothing) if `p` is off the grid or its
    /// chunk is not loaded.
    pub fn set(&mut self, p: Pos, value: T) -> bool {
        match self.get_mut(p) {
            Some(cell) => {
                *cell = value;
                true
            }
            None => false,
        }
    }

    /// The stored cells with their positions: a dense grid's row-major, a chunked grid's chunk
    /// by chunk in world-coordinate order, each chunk's row-major.
    pub fn iter(&self) -> impl Iterator<Item = (Pos, &T)> {
        let chunks = self.chunks.iter().flat_map(|chunks| chunks.iter());
        let chunked = chunks.flat_map(|(chunk, cells)| {
            let o = chunk.origin();
            (cells.iter().enumerate()).map(move |(i, c)| {
                let i = i as i32;
                (Pos::new(o.x + i % CHUNK, o.y + i / CHUNK), c)
            })
        });
        self.dense.iter().chain(chunked)
    }
}

impl<T> std::ops::Index<Pos> for LevelGrid<T> {
    type Output = T;

    /// # Panics
    /// If `p` is off the grid or its chunk is not loaded.
    #[inline]
    fn index(&self, p: Pos) -> &T {
        match self.dense.get(p) {
            Some(cell) => cell,
            None => unloaded(self.chunk_cell(p)),
        }
    }
}

impl<T> std::ops::IndexMut<Pos> for LevelGrid<T> {
    /// # Panics
    /// If `p` is off the grid or its chunk is not loaded.
    #[inline]
    fn index_mut(&mut self, p: Pos) -> &mut T {
        if self.dense.in_bounds(p) {
            return &mut self.dense[p];
        }
        unloaded(self.chunk_cell_mut(p))
    }
}

/// A cell read by index, which must be on the grid and loaded.
#[track_caller]
fn unloaded<C>(cell: Option<C>) -> C {
    cell.expect("grid position out of bounds or unloaded")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A chunked grid larger than any world (a damaged or crafted size) is refused as it is read,
    /// before a slot is made for each of its chunks (#3283): here 50,000 × 50,000 chunks.
    #[test]
    fn refuses_a_grid_beyond_any_worlds() {
        let none = None::<Vec<u8>>;
        let side = 50_000 * CHUNK;
        let chunks: Option<Vec<(Chunk, Vec<u8>)>> = Some(Vec::new());
        let bytes = postcard::to_allocvec(&(side, side, &none, &chunks)).expect("bytes");
        assert!(postcard::from_bytes::<LevelGrid<u8>>(&bytes).is_err());
    }

    /// A grid of two loaded chunks, (1, 0) of 1s and (0, 1) of 2s, of a 3 × 2-chunk grid.
    fn two_chunks() -> LevelGrid<u8> {
        let mut g = LevelGrid::chunked(3 * CHUNK, 2 * CHUNK);
        g.load(Chunk::new(1, 0), vec![1; CHUNK_CELLS]);
        g.load(Chunk::new(0, 1), vec![2; CHUNK_CELLS]);
        g
    }

    /// A dense grid reads back as written, and one whose cells do not fill it does not read.
    #[test]
    fn a_dense_level_grid_reads_back_whole_only() {
        let grid = Grid::from_vec(2, 2, vec![1u8, 2, 3, 4]);
        let json = serde_json::to_string(&LevelGrid::from(grid.clone())).expect("writes");
        let back: LevelGrid<u8> = serde_json::from_str(&json).expect("reads");
        assert_eq!(back, grid);
        let short = r#"{"width":2,"height":2,"cells":[1,2,3],"chunks":null}"#;
        assert!(serde_json::from_str::<LevelGrid<u8>>(short).is_err());
    }

    #[test]
    fn a_chunked_grid_iterates_chunk_by_chunk_in_world_order() {
        let order: Vec<_> = two_chunks().iter().map(|(p, v)| (p, *v)).collect();
        assert_eq!(order.len(), 2 * CHUNK_CELLS);
        let (first, second) = order.split_at(CHUNK_CELLS);
        assert_eq!(first[..2], [(Pos::new(120, 0), 1), (Pos::new(121, 0), 1)]);
        assert_eq!(first[CHUNK as usize].0, Pos::new(120, 1));
        assert_eq!(second[0], (Pos::new(0, 120), 2));
        assert_eq!(second[CHUNK_CELLS - 1], (Pos::new(119, 239), 2));
    }

    #[test]
    fn a_chunk_unloaded_reads_as_off_the_grid_and_loads_again() {
        let mut g = two_chunks();
        assert_eq!(g.unload(Chunk::new(1, 0)), Some(vec![1; CHUNK_CELLS]));
        assert_eq!(g.unload(Chunk::new(1, 0)), None);
        assert_eq!(g.unload(Chunk::new(9, 0)), None);
        assert_eq!(g.get(Pos::new(130, 7)), None);
        assert!(!g.is_loaded(Chunk::new(1, 0)) && !g.is_loaded(Chunk::new(-1, 0)));
        assert_eq!(g.loaded().collect::<Vec<_>>(), [Chunk::new(0, 1)]);
        g.load(Chunk::new(2, 0), vec![3; CHUNK_CELLS]);
        assert_eq!(g.get(Pos::new(359, 119)), Some(&3));
        assert_eq!(
            g.loaded().collect::<Vec<_>>(),
            [Chunk::new(2, 0), Chunk::new(0, 1)]
        );
    }

    #[test]
    fn a_chunked_grid_reads_back_as_written() {
        let mut g = two_chunks();
        g[Pos::new(5, 130)] = 9;
        let json = serde_json::to_string(&g).expect("writes");
        assert_eq!(
            serde_json::from_str::<LevelGrid<u8>>(&json).expect("reads"),
            g
        );
    }

    #[test]
    fn a_chunked_grid_read_back_must_hold_whole_chunks_on_it() {
        let short = r#"{"width":240,"height":120,"chunks":[[{"y":0,"x":1},[1,2]]]}"#;
        assert!(serde_json::from_str::<LevelGrid<u8>>(short).is_err());
        let off = format!(
            r#"{{"width":240,"height":120,"chunks":[[{{"y":1,"x":0}},{:?}]]}}"#,
            vec![0u8; CHUNK_CELLS]
        );
        assert!(serde_json::from_str::<LevelGrid<u8>>(&off).is_err());
        // Far off: its origin would overflow onto the grid.
        let far = off.replace(r#""y":1,"x":0"#, r#""y":0,"x":536870912"#);
        assert!(serde_json::from_str::<LevelGrid<u8>>(&far).is_err());
    }

    #[test]
    fn a_grid_like_another_has_its_chunks() {
        let g = two_chunks().like(None::<u8>);
        assert!(g.same_shape(&two_chunks()));
        assert_eq!(g.get(Pos::new(130, 7)), Some(&None));
        assert_eq!(g.get(Pos::new(7, 7)), None);
    }
}
