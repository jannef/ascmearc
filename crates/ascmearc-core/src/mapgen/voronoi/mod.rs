//! Rooms that push each other apart until every one fits, joined side to side by corridors: the
//! owner's algorithm (#3962). The floor is given its stairs (`stairs.rs`) and never places one.
//! What comes first keeps its place, and what comes after gives way:
//!
//! 1. **The stairs** are pinned, each with an ordinary room round it.
//! 2. **The hand-made rooms**, those the level names and maybe one more, stand on any spot, turned
//!    any way, that is clear of the stairs and of each other, two of them chosen together, so one
//!    is left out only when no spot is left at all. They prefer ground that is not between the
//!    stairs: they are the reward for looking round.
//! 3. **Ordinary rooms** fall anywhere, as many as fill the asked share of the free ground, and
//!    settle (`regions.rs`): only they are ever made smaller or dropped.
//! 4. **Corridors** join the sides of rooms (`links.rs`), and every other entrance of a hand-made
//!    room is joined to the nearest corridor.
//! 5. Lights, patrols, locks, special rooms, and shops are the rooms generator's (`rooms.rs`).
//!
//! Every step of it finds what it needs by construction, so the generator's own first attempt
//! stands; the attempts of `mapgen/mod.rs` are insurance.

mod links;
mod regions;

use super::rooms::{self, Room};
use super::stairs::Given;
use super::{Canvas, Needs, vault};
use crate::content::{RoomShape, StairsDir, Turn, Vault, VoronoiParams};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::Rng;
use regions::{BOXES_APART, STAIR_APART, Settled, Wish, hall, settle};
use std::borrow::Cow;

/// Spots drawn for a hand-made room, of which it takes the best.
const LOOKS: usize = 8;
/// What a cell of rock costs a corridor, and one in the region of a room it does not join.
const ROCK: u32 = 3;
const FOREIGN: u32 = 4;

/// A box of cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Rect {
    fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    fn grown(&self, by: i32) -> Self {
        Self::new(self.x - by, self.y - by, self.w + 2 * by, self.h + 2 * by)
    }

    /// The cells between two boxes, along the longer of the two ways; negative if they overlap.
    fn gap(&self, o: &Self) -> i32 {
        let across = (o.x - self.x - self.w).max(self.x - o.x - o.w);
        across.max(o.y - self.y - self.h).max(self.y - o.y - o.h)
    }

    /// How far column `x` and row `y` lie outside it.
    fn off_x(&self, x: i32) -> i32 {
        (self.x - x).max(x - self.x - self.w + 1).max(0)
    }

    fn off_y(&self, y: i32) -> i32 {
        (self.y - y).max(y - self.y - self.h + 1).max(0)
    }

    fn contains(&self, p: Pos) -> bool {
        self.off_x(p.x) + self.off_y(p.y) == 0
    }

    fn cells(self) -> impl Iterator<Item = Pos> {
        (self.y..self.y + self.h)
            .flat_map(move |y| (self.x..self.x + self.w).map(move |x| Pos::new(x, y)))
    }
}

/// The cells of a floor of `size` a stair may stand on: its least room and the rock round it stay
/// off the edge.
pub(super) fn stair_cells((w, h): (i32, i32)) -> impl Iterator<Item = Pos> {
    Rect::new(0, 0, w, h).grown(-4).cells()
}

/// Whether hand-made rooms of the sizes `rooms`, as their files draw them, all find a spot
/// together on a floor of `size` with these `stairs`.
pub(super) fn hand_made_fit(size: (i32, i32), rooms: &[(i32, i32)], stairs: &[Pos]) -> bool {
    fn fit(ways: &[Vec<Rect>], placed: &mut Vec<Rect>) -> bool {
        let Some((spots, rest)) = ways.split_first() else {
            return true;
        };
        spots.iter().any(|s| {
            placed.iter().all(|o| s.gap(o) >= BOXES_APART) && {
                placed.push(*s);
                let fits = fit(rest, placed);
                placed.pop();
                fits
            }
        })
    }
    match rooms {
        // The first spot is enough for one.
        [room] => spots(size, *room, stairs).next().is_some(),
        _ => {
            let ways: Vec<Vec<Rect>> = (rooms.iter())
                .map(|r| spots(size, *r, stairs).collect())
                .collect();
            fit(&ways, &mut Vec::new())
        }
    }
}

/// Every spot of a hand-made room of `room`'s size that is clear of the `stairs`, in row order.
fn spots((w, h): (i32, i32), room: (i32, i32), stairs: &[Pos]) -> impl Iterator<Item = Rect> + '_ {
    let corners = Rect::new(2, 2, w - 3 - room.0, h - 3 - room.1);
    (corners.cells())
        .map(move |p| Rect::new(p.x, p.y, room.0, room.1))
        .filter(|r| stairs.iter().all(|s| r.gap(&hall(*s)) >= STAIR_APART))
}

/// Whether the cell `(x, y)` of a room `w` by `h` inside its walls is floor.
fn inside(shape: RoomShape, (w, h): (i32, i32), (x, y): (i32, i32)) -> bool {
    if x < 0 || y < 0 || x >= w || y >= h {
        return false;
    }
    let (left, top) = (x.min(w - 1 - x), y.min(h - 1 - y));
    match shape {
        RoomShape::Rectangle => true,
        RoomShape::Oval | RoomShape::Circle => {
            let (dx, dy) = ((2 * x - w + 1) * h, (2 * y - h + 1) * w);
            dx * dx + dy * dy <= w * w * h * h
        }
        RoomShape::Octagon => left + top >= (w.min(h) / 3).max(1),
        RoomShape::Cross => left >= (w / 4).max(1) || top >= (h / 4).max(1),
    }
}

/// A room as one is asked for, by the branch's shapes and sizes.
fn wish(rng: &mut Rng, p: &VoronoiParams) -> Wish {
    let shapes = p.shapes.weights();
    let shape = (rng.weighted(&shapes, |s| s.1)).map_or(RoomShape::Rectangle, |s| s.0);
    let (w, h) = (rng.weighted(&p.sizes, |s| s.0)).map_or(((3, 3), (3, 3)), |s| (s.1, s.2));
    let (w, h) = (rng.range(w.0, w.1), rng.range(h.0, h.1));
    // The least size each shape shows at.
    let (w, h) = match shape {
        RoomShape::Rectangle => (w, h),
        RoomShape::Circle => (h.max(5), h.max(5)),
        RoomShape::Oval => (w.max(6), h.max(5)),
        RoomShape::Octagon | RoomShape::Cross => (w.max(5), h.max(5)),
    };
    Wish { shape, w, h }
}

pub(super) fn build(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (needs, given): (Needs, &Given),
    p: &VoronoiParams,
) -> Option<()> {
    let (mut rooms, owner) = lay_out(canvas, rng, (needs, given), p)?;
    let boxes = rooms.iter().filter(|r| r.vault).count();
    let fronts: Vec<Vec<(Pos, Dir)>> = (rooms.iter())
        .map(|r| {
            let spots = r.door_spots(canvas).into_iter();
            spots.map(|(door, out)| (door.step(out), out)).collect()
        })
        .collect();
    let graph = links::Rooms {
        fronts: &fronts,
        boxes,
    };
    let loops = rooms.len() * p.loops / 100;
    let uneven = Grid::from_vec(
        canvas.width(),
        canvas.height(),
        canvas.cells().map(|_| rng.below(p.wander + 1)).collect(),
    );
    for ends in links::plan(&graph, &owner, p.bend, (loops, p.detour))? {
        let rock = |q: Pos| {
            let own = ends.iter().any(|e| e.0 == usize::from(owner[q]));
            ROCK + uneven[q] + if own { 0 } else { FOREIGN }
        };
        let ends = ends.map(|(room, side)| (room, Some(side)));
        if !rooms::join(canvas, &mut rooms, ends, rng, (rock, p.bend)) {
            return None;
        }
    }
    rooms::join_entrances(canvas, &rooms)?;
    canvas.plan = Some(rooms::graph(canvas, &rooms));
    // The stairs' rooms come after the hand-made ones, the arrival's first.
    let odds = (p.lit_chance, p.max_locked);
    rooms::furnish(canvas, rng, (&rooms, boxes), needs, odds);
    Some(())
}

/// Steps 1 to 3: the rooms on the canvas, not yet joined (the hand-made ones, the stairs', then
/// the others), and whose region each cell is. `None` for stairs a floor cannot take or a named
/// vault with no spot, which `stairs.rs` never gives.
fn lay_out(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (needs, given): (Needs, &Given),
    p: &VoronoiParams,
) -> Option<(Vec<Room>, Grid<u16>)> {
    let size = (canvas.width(), canvas.height());
    let down: &[Pos] = if needs.down { &given.down } else { &[] };
    let stairs: Vec<Pos> = given.up.iter().chain(down).copied().collect();
    let clear = |(i, a): (usize, &Pos)| {
        (stairs[..i].iter()).all(|b| hall(*a).grown(1).gap(&hall(*b).grown(1)) >= 0)
    };
    if given.up.is_empty()
        || !stairs.iter().all(|s| stair_cells(size).any(|c| c == *s))
        || !stairs.iter().enumerate().all(clear)
    {
        return None;
    }
    let made = hand_made(canvas, rng, (needs, &stairs), p)?;
    let boxes: Vec<Rect> = made.iter().map(|(_, r)| *r).collect();
    let round_stairs: Vec<(Pos, Wish)> = stairs.iter().map(|s| (*s, wish(rng, p))).collect();
    // What a room takes with its walls and the cell of rock its region keeps round them.
    let takes = |w: &Wish| (w.w + 4) * (w.h + 4);
    let mut free = (size.0 - 2) * (size.1 - 2) * p.fill / 100
        - boxes.iter().map(|b| (b.w + 2) * (b.h + 2)).sum::<i32>()
        - round_stairs.iter().map(|(_, w)| takes(w)).sum::<i32>();
    let mut others = Vec::new();
    while free > 0 {
        let wish = wish(rng, p);
        free -= takes(&wish);
        others.push(wish);
    }
    let Settled {
        boxes,
        rooms: settled,
        owner,
    } = settle(size, rng, (&round_stairs, &boxes, &others), p.even);
    let mut rooms = Vec::new();
    for ((v, _), b) in made.iter().zip(boxes) {
        let doors = vault::stamp(canvas, v, Pos::new(b.x, b.y));
        rooms.push(room(b, doors, true));
    }
    for (shape, r) in settled {
        let floor = |p: Pos| inside(shape, (r.w - 2, r.h - 2), (p.x - r.x - 1, p.y - r.y - 1));
        for q in r.cells() {
            if floor(q) {
                canvas.set(q, canvas.pal.floor);
            } else if Dir::ALL.iter().any(|d| floor(q.step(*d))) {
                canvas.set(q, canvas.pal.wall);
            }
        }
        rooms.push(room(r, Vec::new(), false));
    }
    // The first of each way is the canvas's own.
    for (stairs, dir) in [
        (given.up.as_slice(), StairsDir::Up),
        (down, StairsDir::Down),
    ] {
        for s in stairs.iter().rev() {
            canvas.place_stairs(*s, dir);
        }
    }
    Some((rooms, owner))
}

fn room(r: Rect, doors: Vec<(Pos, Dir)>, vault: bool) -> Room {
    Room {
        x: r.x,
        y: r.y,
        w: r.w,
        h: r.h,
        doors,
        vault,
    }
}

/// Step 2: the vaults the level names, and by the kind's chance the first other one that fits
/// beside them, each with its spot. `None` if the named ones do not fit.
fn hand_made<'c>(
    canvas: &Canvas<'c>,
    rng: &mut Rng,
    (needs, stairs): (Needs, &[Pos]),
    p: &VoronoiParams,
) -> Option<Vec<(Cow<'c, Vault>, Rect)>> {
    let named = vault::named(canvas, needs.vaults);
    let more = match rng.chance(p.vault_chance) {
        true => vault::shuffled(canvas, rng),
        false => Vec::new(),
    };
    let sets = (more.into_iter().map(Some).chain([None]))
        .map(|other| -> Vec<&Vault> { named.iter().copied().chain(other).collect() });
    let size = (canvas.width(), canvas.height());
    for vaults in sets {
        let ways: Vec<Vec<Rect>> = (vaults.iter())
            .map(|v| {
                let mut sizes = vec![(v.width(), v.height())];
                if v.may_turn() && v.width() != v.height() {
                    sizes.push((v.height(), v.width()));
                }
                (sizes.into_iter())
                    .flat_map(|s| spots(size, s, stairs))
                    .collect()
            })
            .collect();
        let mut placed = Vec::new();
        if place(rng, &ways, stairs, &mut placed) {
            let lie = |(v, r): (&'c Vault, Rect)| (lying(rng, v, r), r);
            return Some(vaults.into_iter().zip(placed).map(lie).collect());
        }
    }
    None
}

/// Puts the rooms that may stand at `ways` each at one of its spots, clear of each other: the best
/// of a few drawn, and any other only where that one leaves none for the rest. Whether they all
/// found one.
fn place(rng: &mut Rng, ways: &[Vec<Rect>], stairs: &[Pos], placed: &mut Vec<Rect>) -> bool {
    let Some((spots, rest)) = ways.split_first() else {
        return true;
    };
    let mut free: Vec<Rect> = (spots.iter().copied())
        .filter(|s| placed.iter().all(|o| s.gap(o) >= BOXES_APART))
        .collect();
    if free.is_empty() {
        return false;
    }
    rng.shuffle(&mut free);
    // Off the way between the stairs, and away from the others already placed.
    let liking = |s: &Rect| {
        let middle = Pos::new(s.x + s.w / 2, s.y + s.h / 2);
        let far: i32 = (stairs.iter()).map(|p| regions::distance(middle, *p)).sum();
        let apart = placed.iter().map(|o| s.gap(o)).min().unwrap_or(10).min(10);
        far + 2 * regions::CELL * apart
    };
    let looks = free.len().min(LOOKS);
    let best = (0..looks).max_by_key(|i| liking(&free[*i])).unwrap_or(0);
    free.swap(0, best);
    free.into_iter().any(|spot| {
        placed.push(spot);
        let fits = place(rng, rest, stairs, placed);
        if !fits {
            placed.pop();
        }
        fits
    })
}

/// `vault` turned one of the ways that fill `spot`.
fn lying<'v>(rng: &mut Rng, vault: &'v Vault, spot: Rect) -> Cow<'v, Vault> {
    if !vault.may_turn() {
        return Cow::Borrowed(vault);
    }
    let fill = |t: &Turn| t.size(vault.width(), vault.height()) == (spot.w, spot.h);
    let turns: Vec<Turn> = Turn::ALL.into_iter().filter(fill).collect();
    let turn = rng.pick(&turns).copied().unwrap_or(Turn::NONE);
    Cow::Owned(vault.turned(turn))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
