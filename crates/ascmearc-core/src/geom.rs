//! Grid geometry: positions and the eight movement directions.
//!
//! Coordinates are screen-like: `x` grows to the right, `y` grows downward, and `(0, 0)` is the
//! top-left cell of a level.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// A cell position on a level grid.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

impl Pos {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// The neighboring position in direction `dir`.
    pub fn step(self, dir: Dir) -> Self {
        let (dx, dy) = dir.delta();
        Self::new(self.x + dx, self.y + dy)
    }

    /// Squared Euclidean distance (exact integer, used for radii).
    pub fn dist2(self, other: Self) -> i32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        dx * dx + dy * dy
    }

    /// Chebyshev (king-move) distance.
    pub fn chebyshev(self, other: Self) -> i32 {
        (self.x - other.x).abs().max((self.y - other.y).abs())
    }

    /// The cells strictly between `self` and `to` on a straight line (Bresenham's, integer only):
    /// one cell per step along the major axis, each a king's move from the last.
    pub fn line_between(self, to: Self) -> impl Iterator<Item = Pos> {
        let (dx, dy) = ((to.x - self.x).abs(), -(to.y - self.y).abs());
        let (sx, sy) = ((to.x - self.x).signum(), (to.y - self.y).signum());
        let (mut p, mut err) = (self, dx + dy);
        std::iter::from_fn(move || {
            if p == to {
                return None;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                p.x += sx;
            }
            if e2 <= dx {
                err += dx;
                p.y += sy;
            }
            (p != to).then_some(p)
        })
    }

    /// The cells from `self` through `through` and on beyond it, endlessly (the caller bounds
    /// it): the same line as [`Pos::line_between`] up to `through`, then on along it. Empty if
    /// the two are the same cell. The line a missile flies.
    pub fn ray(self, through: Self) -> impl Iterator<Item = Pos> {
        let (dx, dy) = ((through.x - self.x).abs(), -(through.y - self.y).abs());
        let (sx, sy) = ((through.x - self.x).signum(), (through.y - self.y).signum());
        let (mut p, mut err) = (self, dx + dy);
        let still = self == through;
        std::iter::from_fn(move || {
            if still {
                return None;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                p.x += sx;
            }
            if e2 <= dx {
                err += dx;
                p.y += sy;
            }
            Some(p)
        })
    }
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

/// A rectangle of cells, corners included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    /// Every cell of a `width × height` level.
    pub fn whole(width: i32, height: i32) -> Self {
        Self {
            min: Pos::new(0, 0),
            max: Pos::new(width - 1, height - 1),
        }
    }

    pub(crate) fn width(self) -> i32 {
        self.max.x - self.min.x + 1
    }

    pub(crate) fn height(self) -> i32 {
        self.max.y - self.min.y + 1
    }

    pub(crate) fn contains(self, p: Pos) -> bool {
        p.x >= self.min.x && p.y >= self.min.y && p.x <= self.max.x && p.y <= self.max.y
    }

    pub(crate) fn len(self) -> usize {
        (self.width() * self.height()) as usize
    }

    pub(crate) fn index(self, p: Pos) -> Option<usize> {
        (self.contains(p))
            .then(|| ((p.y - self.min.y) * self.width() + (p.x - self.min.x)) as usize)
    }

    pub(crate) fn pos(self, i: usize) -> Pos {
        let i = i as i32;
        Pos::new(self.min.x + i % self.width(), self.min.y + i / self.width())
    }
}

/// One of the eight compass directions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Dir {
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
    NW,
}

impl Dir {
    pub const ALL: [Dir; 8] = [
        Dir::N,
        Dir::NE,
        Dir::E,
        Dir::SE,
        Dir::S,
        Dir::SW,
        Dir::W,
        Dir::NW,
    ];

    /// `(dx, dy)` with `y` growing downward.
    pub const fn delta(self) -> (i32, i32) {
        match self {
            Dir::N => (0, -1),
            Dir::NE => (1, -1),
            Dir::E => (1, 0),
            Dir::SE => (1, 1),
            Dir::S => (0, 1),
            Dir::SW => (-1, 1),
            Dir::W => (-1, 0),
            Dir::NW => (-1, -1),
        }
    }

    /// The direction pointing the other way.
    pub const fn opposite(self) -> Self {
        match self {
            Dir::N => Dir::S,
            Dir::NE => Dir::SW,
            Dir::E => Dir::W,
            Dir::SE => Dir::NW,
            Dir::S => Dir::N,
            Dir::SW => Dir::NE,
            Dir::W => Dir::E,
            Dir::NW => Dir::SE,
        }
    }

    pub fn from_delta(dx: i32, dy: i32) -> Option<Self> {
        Dir::ALL.into_iter().find(|d| d.delta() == (dx, dy))
    }

    /// The direction of the eight nearest to the way from `from` to `to` (within 22.5° of an
    /// axis it is that axis, integer math); `None` if they are the same cell.
    pub fn toward(from: Pos, to: Pos) -> Option<Self> {
        let (dx, dy) = (i64::from(to.x - from.x), i64::from(to.y - from.y));
        // tan 22.5° ≈ 5/12.
        let (sx, sy) = if 12 * dy.abs() < 5 * dx.abs() {
            (dx.signum(), 0)
        } else if 12 * dx.abs() < 5 * dy.abs() {
            (0, dy.signum())
        } else {
            (dx.signum(), dy.signum())
        };
        Dir::from_delta(sx as i32, sy as i32)
    }

    /// The compass word as a sentence says it, a message id (`messages/words.toml`):
    /// `north-east` ("You hear a voice to the north-east.").
    pub const fn compass_word(self) -> crate::lang::MessageId {
        match self {
            Dir::N => crate::msg::words::DIR_NORTH,
            Dir::NE => crate::msg::words::DIR_NORTH_EAST,
            Dir::E => crate::msg::words::DIR_EAST,
            Dir::SE => crate::msg::words::DIR_SOUTH_EAST,
            Dir::S => crate::msg::words::DIR_SOUTH,
            Dir::SW => crate::msg::words::DIR_SOUTH_WEST,
            Dir::W => crate::msg::words::DIR_WEST,
            Dir::NW => crate::msg::words::DIR_NORTH_WEST,
        }
    }

    /// Short uppercase name, e.g. `NE`.
    pub const fn name(self) -> &'static str {
        match self {
            Dir::N => "N",
            Dir::NE => "NE",
            Dir::E => "E",
            Dir::SE => "SE",
            Dir::S => "S",
            Dir::SW => "SW",
            Dir::W => "W",
            Dir::NW => "NW",
        }
    }
}

impl fmt::Display for Dir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Dir {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Dir::ALL
            .into_iter()
            .find(|d| d.name().eq_ignore_ascii_case(s))
            .ok_or_else(|| format!("unknown direction `{s}` (expected N, NE, E, SE, S, SW, W, NW)"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_and_delta_roundtrip() {
        let origin = Pos::new(5, 5);
        for dir in Dir::ALL {
            let next = origin.step(dir);
            assert_eq!(Dir::from_delta(next.x - 5, next.y - 5), Some(dir));
            assert_eq!(next.step(dir.opposite()), origin);
        }
    }

    #[test]
    fn parses_directions_case_insensitively() {
        assert_eq!("ne".parse::<Dir>(), Ok(Dir::NE));
        assert_eq!("W".parse::<Dir>(), Ok(Dir::W));
        assert!("up".parse::<Dir>().is_err());
    }

    #[test]
    fn toward_picks_the_nearest_of_eight_directions() {
        let o = Pos::new(0, 0);
        let toward = |x, y| Dir::toward(o, Pos::new(x, y));
        assert_eq!(toward(0, 0), None);
        assert_eq!(toward(5, 0), Some(Dir::E));
        assert_eq!(toward(5, 2), Some(Dir::E), "within 22.5° of east");
        assert_eq!(toward(5, 3), Some(Dir::SE));
        assert_eq!(toward(1, -1), Some(Dir::NE));
        assert_eq!(toward(-2, -5), Some(Dir::N));
        assert_eq!(toward(-3, 5), Some(Dir::SW));
    }

    #[test]
    fn lines_step_a_kings_move_at_a_time() {
        let between = |a: (i32, i32), b: (i32, i32)| -> Vec<(i32, i32)> {
            Pos::new(a.0, a.1)
                .line_between(Pos::new(b.0, b.1))
                .map(|p| (p.x, p.y))
                .collect()
        };
        assert_eq!(between((0, 0), (0, 0)), []);
        assert_eq!(between((0, 0), (1, 1)), []);
        assert_eq!(between((0, 0), (4, 0)), [(1, 0), (2, 0), (3, 0)]);
        assert_eq!(between((0, 0), (-3, -3)), [(-1, -1), (-2, -2)]);
        assert_eq!(between((0, 0), (4, 2)), [(1, 1), (2, 1), (3, 2)]);
        assert_eq!(between((2, 5), (2, 1)), [(2, 4), (2, 3), (2, 2)]);
        for (a, b) in [((0, 0), (7, 3)), ((5, 5), (-2, 9)), ((1, 1), (1, -6))] {
            let cells = between(a, b);
            let mut last = a;
            for &c in cells.iter().chain([&b]) {
                assert_eq!(Pos::new(last.0, last.1).chebyshev(Pos::new(c.0, c.1)), 1);
                last = c;
            }
            let (pa, pb) = (Pos::new(a.0, a.1), Pos::new(b.0, b.1));
            assert_eq!(cells.len() as i32, pa.chebyshev(pb) - 1);
        }
    }

    #[test]
    fn rays_follow_the_line_through_the_target_and_beyond() {
        let o = Pos::new(0, 0);
        assert_eq!(o.ray(o).next(), None);
        for to in [
            Pos::new(7, 3),
            Pos::new(-2, 9),
            Pos::new(1, -6),
            Pos::new(5, 5),
            Pos::new(-4, 0),
        ] {
            let ray: Vec<Pos> = o.ray(to).take(40).collect();
            let line: Vec<Pos> = o.line_between(to).chain([to]).collect();
            assert_eq!(&ray[..line.len()], &line[..], "the same cells up to {to}");
            // Beyond it, a king's move at a time, on the same slope.
            for w in ray.windows(2) {
                assert_eq!(w[0].chebyshev(w[1]), 1);
            }
            let far = ray[2 * line.len() - 1];
            assert_eq!(
                far,
                Pos::new(2 * to.x, 2 * to.y),
                "{to}: twice as far, {far}"
            );
        }
    }

    #[test]
    fn distances() {
        let a = Pos::new(0, 0);
        let b = Pos::new(3, -4);
        assert_eq!(a.dist2(b), 25);
        assert_eq!(a.chebyshev(b), 4);
    }
}
