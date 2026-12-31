//! A rectangle of cells: the part of a level whose light (the sun's and the moons') is found.

use crate::geom::Pos;

/// A rectangle of cells, corners included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Area {
    pub min: Pos,
    pub max: Pos,
}

impl Area {
    /// The smallest area holding every cell of `cells` and `margin` more cells on each side,
    /// clipped to `width × height`; `None` if `cells` is empty.
    pub fn around(
        cells: impl IntoIterator<Item = Pos>,
        margin: i32,
        width: i32,
        height: i32,
    ) -> Option<Self> {
        let mut cells = cells.into_iter();
        let first = cells.next()?;
        let (min, max) = cells.fold((first, first), |(lo, hi), p| {
            (
                Pos::new(lo.x.min(p.x), lo.y.min(p.y)),
                Pos::new(hi.x.max(p.x), hi.y.max(p.y)),
            )
        });
        let min = Pos::new((min.x - margin).max(0), (min.y - margin).max(0));
        let max = Pos::new(
            (max.x + margin).min(width - 1),
            (max.y + margin).min(height - 1),
        );
        (min.x <= max.x && min.y <= max.y).then_some(Self { min, max })
    }

    pub(crate) fn width(self) -> i32 {
        self.max.x - self.min.x + 1
    }

    pub(crate) fn height(self) -> i32 {
        self.max.y - self.min.y + 1
    }

    pub(crate) fn contains(self, p: Pos) -> bool {
        self.index(p).is_some()
    }

    /// Its cells, row by row.
    pub(crate) fn cells(self) -> impl Iterator<Item = Pos> {
        (self.min.y..=self.max.y)
            .flat_map(move |y| (self.min.x..=self.max.x).map(move |x| Pos::new(x, y)))
    }

    pub(crate) fn len(self) -> usize {
        (self.width() * (self.max.y - self.min.y + 1)) as usize
    }

    pub(crate) fn index(self, p: Pos) -> Option<usize> {
        (p.x >= self.min.x && p.y >= self.min.y && p.x <= self.max.x && p.y <= self.max.y)
            .then(|| ((p.y - self.min.y) * self.width() + (p.x - self.min.x)) as usize)
    }

    pub(super) fn pos(self, i: usize) -> Pos {
        let i = i as i32;
        Pos::new(self.min.x + i % self.width(), self.min.y + i / self.width())
    }
}
