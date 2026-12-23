//! A box of cells, and the shapes of floor in one.

use crate::Pos;

/// A box of cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    #[inline]
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    /// It with `by` cells more on every side.
    #[inline]
    pub fn grown(&self, by: i32) -> Self {
        Self::new(self.x - by, self.y - by, self.w + 2 * by, self.h + 2 * by)
    }

    #[inline]
    pub fn middle(&self) -> Pos {
        Pos::new(self.x + self.w / 2, self.y + self.h / 2)
    }

    /// The cells between two boxes, along the longer of the two ways; negative if they overlap.
    #[inline]
    pub fn gap(&self, o: &Self) -> i32 {
        let across = (o.x - self.x - self.w).max(self.x - o.x - o.w);
        across.max(o.y - self.y - self.h).max(self.y - o.y - o.h)
    }

    /// How far column `x` and row `y` lie outside it.
    #[inline]
    pub(crate) fn off_x(&self, x: i32) -> i32 {
        (self.x - x).max(x - self.x - self.w + 1).max(0)
    }

    #[inline]
    pub(crate) fn off_y(&self, y: i32) -> i32 {
        (self.y - y).max(y - self.y - self.h + 1).max(0)
    }

    #[inline]
    pub fn contains(&self, p: Pos) -> bool {
        self.off_x(p.x) + self.off_y(p.y) == 0
    }

    /// The cells in both boxes; none where they lie apart.
    pub fn common(&self, o: &Self) -> Self {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        let w = (self.x + self.w).min(o.x + o.w) - x;
        Self::new(x, y, w, (self.y + self.h).min(o.y + o.h) - y)
    }

    /// Its cells, row by row.
    #[inline]
    pub fn cells(self) -> impl Iterator<Item = Pos> {
        (self.y..self.y + self.h)
            .flat_map(move |y| (self.x..self.x + self.w).map(move |x| Pos::new(x, y)))
    }
}

/// The shape of a room, inside its walls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomShape {
    Rectangle,
    Oval,
    Circle,
    Octagon,
    Cross,
}

impl RoomShape {
    /// Whether the cell `(x, y)` of a room `w` by `h` of this shape is floor.
    #[inline]
    pub fn holds(self, (w, h): (i32, i32), (x, y): (i32, i32)) -> bool {
        if x < 0 || y < 0 || x >= w || y >= h {
            return false;
        }
        let (left, top) = (x.min(w - 1 - x), y.min(h - 1 - y));
        match self {
            RoomShape::Rectangle => true,
            RoomShape::Oval | RoomShape::Circle => {
                let (dx, dy) = ((2 * x - w + 1) * h, (2 * y - h + 1) * w);
                dx * dx + dy * dy <= w * w * h * h
            }
            RoomShape::Octagon => left + top >= (w.min(h) / 3).max(1),
            RoomShape::Cross => left >= (w / 4).max(1) || top >= (h / 4).max(1),
        }
    }
}
