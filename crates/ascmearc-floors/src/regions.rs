//! The physics of a floor of rooms or of caves: every room asks for a shape and a size,
//! every cave for a number of cells, and holds a region of the floor, the cells nearest it, and the
//! regions push each other about until each holds what it asks for. A **hand-made room** (a box) is
//! one whose cells the caller has already drawn: it keeps its size, and only its place may change.
//! The steps, once the first regions are drawn:
//!
//! 1. A region that is too small grows, and one with ground to spare shrinks. A point drifts to
//!    the middle of its region. A stair's never moves; a hand-made room slides, pushed by the
//!    small regions beside it, and never into another or a stair.
//! 2. What does not fit asks for less every few steps (a room: narrower, lower, at last 3×3), and
//!    where even the least finds no place it is dropped, unless it holds a stair. The ground round
//!    a stair always holds the least, so this ends.
//! 3. It stops at the first step where everything fits, so the floor stays as uneven as it can.
//!
//! A room keeps one cell inside its region on every side of its walls, so two cells of rock at
//! least lie between any two rooms, and a corridor finds its way round every one of them.
//!
//! All of it is whole numbers: a place is counted in [`SUB`]ths of a cell, and a distance in
//! units of which a cell across is [`ACROSS`]` × SUB` and a cell down [`DOWN`]` × SUB`.

use crate::{Grid, Pos, Rect, RoomShape};
use alloc::vec;
use alloc::vec::Vec;

/// Parts a cell is counted in.
const SUB: i32 = 16;
/// A region is 1.7 times as wide as it is tall, as a floor is wide and low.
const ACROSS: i32 = 10;
const DOWN: i32 = 17;
/// A cell down, as a distance.
pub const CELL: i32 = DOWN * SUB;
/// What a region that is too small gains in reach each step, and one with ground to spare loses.
const GROW: i32 = CELL / 4;
const SHRINK: i32 = CELL * 3 / 20;
/// Steps a room waits before it asks for less.
const PATIENCE: i32 = 8;
/// Rock kept between two hand-made rooms, and between one and the least room of a stair (5×5 with
/// its walls).
pub const BOXES_APART: i32 = 4;
pub const STAIR_APART: i32 = 3;
/// How near (cells) a region that is too small pushes a hand-made room.
const PUSH_WITHIN: i32 = 8;

/// A room as it is asked for: the size is inside its walls.
#[derive(Clone, Copy, Debug)]
pub struct Wish {
    pub shape: RoomShape,
    pub w: i32,
    pub h: i32,
}

/// What asks for `W` with its region: round a stair, which pins it, or a point that drifts.
#[derive(Clone, Debug)]
pub(crate) struct Site<W> {
    pub(crate) stair: Option<Pos>,
    /// In [`SUB`]ths of a cell.
    x: i32,
    y: i32,
    reach: i32,
    pub(crate) wish: W,
    /// Steps it did not fit.
    age: i32,
}

/// What the physics settled on for a floor of rooms.
#[derive(Clone, Debug)]
pub struct Settled {
    /// Where each hand-made room stands, in the order given.
    pub boxes: Vec<Rect>,
    /// The rooms with their walls, the stairs' first, in the order given.
    pub rooms: Vec<(RoomShape, Rect)>,
    /// Whose region each cell is: a box's index, then a room's after the boxes; [`NOBODY`] on the
    /// floor's edge.
    pub owner: Grid<u16>,
}

/// No region's: the floor's edge, and of [`crate::rock::Rock::cave`] the rock.
pub const NOBODY: u16 = u16::MAX;

/// How far apart two cells are.
pub fn distance(a: Pos, b: Pos) -> i32 {
    let across = i64::from((a.x - b.x) * SUB * ACROSS);
    let down = i64::from((a.y - b.y) * SUB * DOWN);
    (across * across + down * down).isqrt() as i32
}

/// The least room of the stair at `p`, its walls counted.
pub fn hall(p: Pos) -> Rect {
    Rect::new(p.x, p.y, 1, 1).grown(2)
}

/// A point anywhere on a floor of `size`, in [`SUB`]ths of a cell; `draw(n)` is uniform in `0..n`.
pub fn anywhere(mut draw: impl FnMut(u32) -> u32, (w, h): (i32, i32)) -> (i32, i32) {
    let mut along = |cells: i32| match u32::try_from((cells - 5) * SUB) {
        Ok(more @ 1..) => 2 * SUB + draw(more + 1) as i32,
        _ => 2 * SUB,
    };
    (along(w), along(h))
}

/// Settles the floor of `size` cells: the given `stairs`, each with the room it asks for, the
/// hand-made `boxes` where they first stand, and `rooms` more. `even` rounds first spread the
/// points out. `draw(n)` is uniform in `0..n`.
pub fn settle(
    size: (i32, i32),
    mut draw: impl FnMut(u32) -> u32,
    (stairs, boxes, rooms): (&[(Pos, Wish)], &[Rect], &[Wish]),
    even: u32,
) -> Settled {
    let points = (rooms.iter()).map(|&wish| (anywhere(&mut draw, size), 0, wish));
    let points = points.collect();
    let mut floor = Floor::new(size, (stairs, boxes, points));
    for _ in 0..even {
        let owner = floor.regions();
        floor.drift(&owner);
        floor.make_way();
    }
    let fit = |floor: &Floor<Wish>, owner: &Grid<u16>| {
        let mut fit = vec![(false, false); floor.sites.len()];
        floor.places(owner, (0, 0), |i, _| fit[i].0 = true);
        floor.places(owner, (2, 1), |i, _| fit[i].1 = true);
        fit
    };
    let owner = floor.settle(fit, |s| {
        let keep = !s.least() || s.stair.is_some();
        s.ask_less();
        keep
    });
    // Every place each room fits, its walls and the rock round them inside its region.
    let mut places: Vec<Vec<Pos>> = vec![Vec::new(); floor.sites.len()];
    floor.places(&owner, (0, 0), |i, at| places[i].push(at));
    let rooms = (floor.sites.iter().zip(&places))
        .map(|(s, places)| s.room(places[draw(places.len() as u32) as usize]))
        .collect();
    Settled {
        boxes: (0..boxes.len()).map(|i| floor.box_at(i)).collect(),
        rooms,
        owner,
    }
}

/// The cell such a point lies in.
pub fn cell((x, y): (i32, i32)) -> Pos {
    Pos::new(x / SUB, y / SUB)
}

/// How far a region of `cells` cells reaches, were it round.
pub(crate) fn reach(cells: i32) -> i32 {
    (cells * ACROSS * DOWN * 100 / 314).isqrt() * SUB
}

impl<W> Site<W> {
    /// The cell its point lies in.
    pub(crate) fn cell(&self) -> Pos {
        cell((self.x, self.y))
    }
}

impl Site<Wish> {
    /// Whether it asks for the least a room may be.
    fn least(&self) -> bool {
        self.wish.w <= 3 && self.wish.h <= 3
    }

    fn ask_less(&mut self) {
        let wish = &mut self.wish;
        wish.w = (wish.w - 1).max(3);
        if self.age % (2 * PATIENCE) == 0 {
            wish.h = (wish.h - 1).max(3);
        }
        if wish.w.min(wish.h) < 5 {
            wish.shape = RoomShape::Rectangle;
        }
    }

    /// The room with its walls at `at`, a corner of the rock round it. A shape that would leave
    /// the stair in its wall gives way to the rectangle.
    fn room(&self, at: Pos) -> (RoomShape, Rect) {
        let Wish { shape, w, h } = self.wish;
        let room = Rect::new(at.x + 1, at.y + 1, w + 2, h + 2);
        let holds = |p: Pos| shape.holds((w, h), (p.x - room.x - 1, p.y - room.y - 1));
        let shape = match self.stair.is_none_or(holds) {
            true => shape,
            false => RoomShape::Rectangle,
        };
        (shape, room)
    }
}

/// The floor between two steps.
#[derive(Clone, Debug)]
pub(crate) struct Floor<W> {
    size: (i32, i32),
    /// The stairs' least rooms.
    halls: Vec<Rect>,
    /// The hand-made rooms: a corner in [`SUB`]ths of a cell, and the size in cells.
    boxes: Vec<(i32, i32, i32, i32)>,
    pub(crate) sites: Vec<Site<W>>,
}

impl Floor<Wish> {
    /// Calls `found` with every site and place where the room it asks for, `more` cells wider and
    /// taller, lies inside its region with its walls and a cell of rock round them; a stair's only
    /// where the stair is inside. The place is the corner of that rock.
    fn places(&self, owner: &Grid<u16>, more: (i32, i32), mut found: impl FnMut(usize, Pos)) {
        let (w, h) = self.size;
        let first = self.boxes.len();
        let need: Vec<(i32, i32)> = (self.sites.iter())
            .map(|s| (s.wish.w + 4 + more.0, s.wish.h + 4 + more.1))
            .collect();
        // For each column, whose cells end a long enough run along the row, and in how many rows
        // one after the other.
        let mut down = vec![(NOBODY, 0); w as usize];
        for y in 1..h - 1 {
            let mut run = (NOBODY, 0);
            for x in 1..w - 1 {
                let o = owner[Pos::new(x, y)];
                run = (o, if run.0 == o { run.1 + 1 } else { 1 });
                let column = &mut down[x as usize];
                let Some(i) = usize::from(o).checked_sub(first) else {
                    *column = (NOBODY, 0);
                    continue;
                };
                let (nw, nh) = need[i];
                if run.1 < nw {
                    *column = (NOBODY, 0);
                    continue;
                }
                *column = (o, if column.0 == o { column.1 + 1 } else { 1 });
                let at = Pos::new(x - nw + 1, y - nh + 1);
                let inner = Rect::new(at.x + 2, at.y + 2, nw - 4, nh - 4);
                if column.1 >= nh && self.sites[i].stair.is_none_or(|s| inner.contains(s)) {
                    found(i, at);
                }
            }
        }
    }
}

/// What a floor starts from: the stairs, each with what is asked for round it, the hand-made rooms
/// where they first stand, and points in [`SUB`]ths of a cell with their first reach.
type Start<'a, W> = (&'a [(Pos, W)], &'a [Rect], Vec<((i32, i32), i32, W)>);

impl<W: Copy> Floor<W> {
    pub(crate) fn new(size: (i32, i32), (stairs, boxes, points): Start<W>) -> Self {
        let site = |stair, (x, y), reach, wish| Site {
            stair,
            x,
            y,
            reach,
            wish,
            age: 0,
        };
        let round = (stairs.iter()).map(|&(p, w)| site(Some(p), (p.x * SUB, p.y * SUB), 0, w));
        let points = points.into_iter().map(|(at, r, w)| site(None, at, r, w));
        Self {
            size,
            halls: stairs.iter().map(|(p, _)| hall(*p)).collect(),
            boxes: (boxes.iter())
                .map(|b| (b.x * SUB, b.y * SUB, b.w, b.h))
                .collect(),
            sites: round.chain(points).collect(),
        }
    }

    /// The steps, until everything fits: `fit` says of each site whether its region holds what it
    /// asks for, and whether it has ground to spare; `less` makes one that waited ask for less, or
    /// drops it (`false`). Whose region each cell is at the end.
    pub(crate) fn settle(
        &mut self,
        fit: impl Fn(&Self, &Grid<u16>) -> Vec<(bool, bool)>,
        less: impl Fn(&mut Site<W>) -> bool,
    ) -> Grid<u16> {
        loop {
            let owner = self.regions();
            let fit = fit(self, &owner);
            let bad: Vec<bool> = fit.iter().map(|(fits, _)| !fits).collect();
            if !bad.contains(&true) {
                return owner;
            }
            self.push_boxes(&bad);
            self.drift(&owner);
            self.make_way();
            let mut fit = fit.into_iter();
            self.sites.retain_mut(|s| match fit.next() {
                Some((false, _)) => {
                    s.reach += GROW;
                    s.age += 1;
                    s.age % PATIENCE != 0 || less(s)
                }
                Some((_, true)) => {
                    s.reach -= SHRINK;
                    true
                }
                _ => true,
            });
        }
    }

    pub(crate) fn box_at(&self, i: usize) -> Rect {
        let (x, y, w, h) = self.boxes[i];
        Rect::new((x + SUB / 2) / SUB, (y + SUB / 2) / SUB, w, h)
    }

    /// Whose region each cell is: the ground round a hand-made room and round a stair is theirs,
    /// and any other cell the nearest one's, less its reach (of equals, the one that has the cell
    /// before).
    fn regions(&self) -> Grid<u16> {
        let (w, h) = self.size;
        let first = self.boxes.len();
        let boxes: Vec<Rect> = (0..first).map(|i| self.box_at(i)).collect();
        let mut owner = Grid::new(w, h, NOBODY);
        for y in 1..h - 1 {
            // Each site's distance down to this row, squared.
            let rows: Vec<(i32, i64, i32)> = (self.sites.iter())
                .map(|s| {
                    let dy = i64::from((y * SUB - s.y) * DOWN);
                    (s.x, dy * dy, s.reach)
                })
                .collect();
            // The cell before is nearly always the same one's: asked first, it leaves few roots.
            let mut last = 0;
            for x in 1..w - 1 {
                let far = |(sx, dy2, _): (i32, i64, i32)| {
                    let dx = i64::from((x * SUB - sx) * ACROSS);
                    dx * dx + dy2
                };
                let off = |i: usize| far(rows[i]).isqrt() - i64::from(rows[i].2);
                let mut best = (off(last), (first + last) as u16);
                for (i, &row) in rows.iter().enumerate() {
                    let need = best.0 + i64::from(row.2);
                    if need > 0 && far(row) < need * need {
                        best = (off(i), (first + i) as u16);
                        last = i;
                    }
                }
                for (i, b) in boxes.iter().enumerate() {
                    let dx = i64::from(b.off_x(x) * SUB * ACROSS);
                    let dy = i64::from(b.off_y(y) * SUB * DOWN);
                    let d2 = dx * dx + dy * dy;
                    if best.0 > 0 && d2 < best.0 * best.0 {
                        best = (d2.isqrt(), i as u16);
                    }
                }
                owner[Pos::new(x, y)] = best.1;
            }
        }
        let halls = self.halls.iter().enumerate().map(|(i, r)| (first + i, r));
        for (i, r) in boxes.iter().enumerate().chain(halls) {
            for p in r.grown(1).cells() {
                owner[p] = i as u16;
            }
        }
        owner
    }

    /// Each point goes two fifths of the way to the middle of its region.
    fn drift(&mut self, owner: &Grid<u16>) {
        let first = self.boxes.len();
        let mut sums = vec![(0, 0, 0); first + self.sites.len()];
        for (p, &o) in owner.iter().filter(|(_, o)| **o != NOBODY) {
            let sum = &mut sums[usize::from(o)];
            *sum = (sum.0 + p.x, sum.1 + p.y, sum.2 + 1);
        }
        for (s, &(x, y, n)) in self.sites.iter_mut().zip(&sums[first..]) {
            if s.stair.is_none() && n > 0 {
                s.x += (x * SUB / n - s.x) * 2 / 5;
                s.y += (y * SUB / n - s.y) * 2 / 5;
            }
        }
    }

    /// Points on or beside a hand-made room leave it by the shortest way that ends on the floor.
    fn make_way(&mut self) {
        let (w, h) = self.size;
        let boxes: Vec<Rect> = (0..self.boxes.len()).map(|i| self.box_at(i)).collect();
        for s in self.sites.iter_mut().filter(|s| s.stair.is_none()) {
            for b in &boxes {
                let (l, t) = ((b.x - 2) * SUB, (b.y - 2) * SUB);
                let (r, d) = ((b.x + b.w + 1) * SUB, (b.y + b.h + 1) * SUB);
                if l < s.x && s.x < r && t < s.y && s.y < d {
                    let ways = [
                        (b.x > 5, s.x - l, (-1, 0)),
                        (b.x + b.w + 5 < w, r - s.x, (1, 0)),
                        (b.y > 5, s.y - t, (0, -1)),
                        (b.y + b.h + 5 < h, d - s.y, (0, 1)),
                    ];
                    let open = ways.into_iter().filter(|(open, ..)| *open);
                    if let Some((_, _, (dx, dy))) = open.min_by_key(|(_, far, _)| *far) {
                        s.x += 2 * SUB * dx;
                        s.y += 2 * SUB * dy;
                    }
                }
            }
            s.x = s.x.clamp(2 * SUB, (w - 3) * SUB);
            s.y = s.y.clamp(2 * SUB, (h - 3) * SUB);
        }
    }

    /// Each region that is too small pushes the hand-made rooms near it half a cell away, unless
    /// that brings one too near another or a stair.
    fn push_boxes(&mut self, bad: &[bool]) {
        let (w, h) = self.size;
        for i in 0..self.boxes.len() {
            for (s, _) in self.sites.iter().zip(bad).filter(|(_, bad)| **bad) {
                let b = self.box_at(i);
                let at = Rect::new(s.x / SUB, s.y / SUB, 1, 1);
                if b.gap(&at) >= PUSH_WITHIN {
                    continue;
                }
                let (x, y, bw, bh) = self.boxes[i];
                let (dx, dy) = (x + bw * SUB / 2 - s.x, y + bh * SUB / 2 - s.y);
                let far = (dx * dx + dy * dy).isqrt().max(1);
                let half = SUB / 2;
                self.boxes[i].0 = (x + dx * half / far).clamp(2 * SUB, (w - 2 - bw) * SUB);
                self.boxes[i].1 = (y + dy * half / far).clamp(2 * SUB, (h - 2 - bh) * SUB);
                let b = self.box_at(i);
                let others = (0..self.boxes.len()).filter(|j| *j != i);
                if self.halls.iter().any(|o| b.gap(o) < STAIR_APART)
                    || (others.map(|j| self.box_at(j))).any(|o| b.gap(&o) < BOXES_APART)
                {
                    self.boxes[i] = (x, y, bw, bh);
                }
            }
        }
    }
}
