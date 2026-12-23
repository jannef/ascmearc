//! A dense 2D grid.

use crate::geom::Pos;
use alloc::vec;
use alloc::vec::Vec;

/// A dense, row-major grid of `T` with fixed dimensions. Read back (the `serde` feature), its
/// cells must fill its dimensions, or it is an error, never a grid that panics when indexed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "RawGrid<T>")
)]
pub struct Grid<T> {
    width: i32,
    height: i32,
    cells: Vec<T>,
}

/// A grid as written, before its size is checked.
#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
struct RawGrid<T> {
    width: i32,
    height: i32,
    cells: Vec<T>,
}

#[cfg(feature = "serde")]
impl<T> TryFrom<RawGrid<T>> for Grid<T> {
    type Error = alloc::string::String;

    fn try_from(raw: RawGrid<T>) -> Result<Self, Self::Error> {
        let RawGrid {
            width,
            height,
            cells,
        } = raw;
        let fits = width >= 0
            && height >= 0
            && Some(cells.len()) == (width as usize).checked_mul(height as usize);
        if !fits {
            return Err(alloc::format!(
                "a {width}×{height} grid has {} cells",
                cells.len()
            ));
        }
        Ok(Self {
            width,
            height,
            cells,
        })
    }
}

impl<T: Clone> Grid<T> {
    /// A `width × height` grid filled with `fill`.
    ///
    /// # Panics
    /// If either dimension is negative.
    pub fn new(width: i32, height: i32, fill: T) -> Self {
        assert!(
            width >= 0 && height >= 0,
            "grid dimensions must be non-negative"
        );
        Self {
            width,
            height,
            cells: vec![fill; (width as usize) * (height as usize)],
        }
    }

    /// Resets every cell to `value`.
    pub fn fill(&mut self, value: T) {
        self.cells.fill(value);
    }
}

impl<T> Grid<T> {
    /// Builds a grid from row-major cells.
    ///
    /// # Panics
    /// If `cells.len() != width * height`.
    pub fn from_vec(width: i32, height: i32, cells: Vec<T>) -> Self {
        assert_eq!(
            cells.len(),
            (width.max(0) as usize) * (height.max(0) as usize),
            "cell count does not match dimensions"
        );
        Self {
            width,
            height,
            cells,
        }
    }

    #[inline]
    pub fn width(&self) -> i32 {
        self.width
    }

    #[inline]
    pub fn height(&self) -> i32 {
        self.height
    }

    #[inline]
    pub fn in_bounds(&self, p: Pos) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.width && p.y < self.height
    }

    #[inline]
    fn index(&self, p: Pos) -> Option<usize> {
        self.in_bounds(p)
            .then(|| (p.y as usize) * (self.width as usize) + (p.x as usize))
    }

    #[inline]
    pub fn get(&self, p: Pos) -> Option<&T> {
        self.index(p).map(|i| &self.cells[i])
    }

    #[inline]
    pub fn get_mut(&mut self, p: Pos) -> Option<&mut T> {
        self.index(p).map(|i| &mut self.cells[i])
    }

    /// Sets the cell at `p`; returns `false` (and does nothing) if `p` is out of bounds.
    #[inline]
    pub fn set(&mut self, p: Pos, value: T) -> bool {
        match self.index(p) {
            Some(i) => {
                self.cells[i] = value;
                true
            }
            None => false,
        }
    }

    /// All cells in row-major order with their positions.
    pub fn iter(&self) -> impl Iterator<Item = (Pos, &T)> {
        let rows = self.cells.chunks(self.width.max(1) as usize).zip(0..);
        rows.flat_map(|(row, y)| row.iter().zip(0..).map(move |(c, x)| (Pos::new(x, y), c)))
    }

    /// Raw row-major cells.
    #[inline]
    pub fn cells(&self) -> &[T] {
        &self.cells
    }
}

impl<T> core::ops::Index<Pos> for Grid<T> {
    type Output = T;

    /// # Panics
    /// If `p` is out of bounds.
    #[inline]
    fn index(&self, p: Pos) -> &T {
        let i = Grid::index(self, p).expect("grid position out of bounds");
        &self.cells[i]
    }
}

impl<T> core::ops::IndexMut<Pos> for Grid<T> {
    /// # Panics
    /// If `p` is out of bounds.
    #[inline]
    fn index_mut(&mut self, p: Pos) -> &mut T {
        let i = Grid::index(self, p).expect("grid position out of bounds");
        &mut self.cells[i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_set_bounds() {
        let mut g = Grid::new(3, 2, 0u8);
        assert!(g.set(Pos::new(2, 1), 7));
        assert!(!g.set(Pos::new(3, 0), 1));
        assert_eq!(g.get(Pos::new(2, 1)), Some(&7));
        assert_eq!(g.get(Pos::new(-1, 0)), None);
        assert_eq!(g[Pos::new(2, 1)], 7);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn a_grid_read_back_must_fill_its_size() {
        let g = Grid::from_vec(2, 2, vec![1u8, 2, 3, 4]);
        let json = serde_json::to_string(&g).expect("writes");
        assert_eq!(serde_json::from_str::<Grid<u8>>(&json).expect("reads"), g);
        let short = r#"{"width":2,"height":2,"cells":[1,2,3]}"#;
        assert!(serde_json::from_str::<Grid<u8>>(short).is_err());
        let negative = r#"{"width":-1,"height":2,"cells":[]}"#;
        assert!(serde_json::from_str::<Grid<u8>>(negative).is_err());
    }

    #[test]
    fn iter_is_row_major() {
        let g = Grid::from_vec(2, 2, vec![1, 2, 3, 4]);
        let order: Vec<_> = g.iter().map(|(p, v)| (p.x, p.y, *v)).collect();
        assert_eq!(order, vec![(0, 0, 1), (1, 0, 2), (0, 1, 3), (1, 1, 4)]);
    }
}
