//! Rooms that push each other apart until every one fits, joined side to side by corridors: the
//! owner's algorithm (#3962). The floor is given its stairs (`stairs.rs`) and never places one.
//! What comes first keeps its place, and what comes after gives way:
//!
//! 1. **The stairs** are pinned, each with an ordinary room round it.
//! 2. **The hand-made rooms**, those the level names and maybe one more, stand on any spot, turned
//!    any way, that is clear of the stairs and of each other. They prefer ground that is not
//!    between the stairs: they are the reward for looking round. Those the level names always have
//!    a way to stand, since the stairs are drawn to leave one ([`Stands`]).
//! 3. **Ordinary rooms** fall anywhere, as many as fill the asked share of the free ground, and
//!    settle (`regions.rs`): only they are ever made smaller or dropped.
//! 4. **Corridors** join the sides of rooms (`links.rs`), every other entrance of a hand-made room
//!    is joined to the nearest corridor, and loops are cut where they save a walk (`loops.rs`).
//! 5. Seals, lights, patrols, locks, special rooms, and shops (`rooms.rs`).
//!
//! Every step of it finds what it needs by construction, so the generator's own first attempt
//! stands; the attempts of `mapgen/mod.rs` are insurance.
//!
//! Caves grow from the same regions (`caves.rs`, `rock.rs`).

pub(super) mod caves;
mod links;
mod regions;
mod rock;
pub(super) mod wear;

use super::rooms::{self, Room};
use super::stairs::Given;
use super::{CARDINALS, Canvas, Needs, vault};
use crate::content::{RoomShape, StairsDir, Turn, Vault, VoronoiParams};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::Rng;
use regions::{BOXES_APART, STAIR_APART, Settled, Wish, hall, settle};
use std::borrow::Cow;

/// Spots drawn for a hand-made room, of which it takes the best.
const LOOKS: usize = 8;
/// Tries at finding the hand-made rooms such spots together.
const TRIES: usize = 10;
/// The ways to stand that [`Stands`] keeps, and the draws that look for them.
const STANDS: usize = 100;
const STAND_DRAWS: usize = 2000;
/// What a cell of rock costs a corridor, and what more in the region of a room it does not join,
/// and beside another corridor: two run together or apart, never side by side.
const ROCK: u32 = 3;
const FOREIGN: u32 = 4;
const BESIDE: u32 = 4;
/// The ground a room before a hand-made room's door needs, with its walls and the rock round them.
const AHEAD: i32 = 9;

/// A box of cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Rect {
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

    fn middle(&self) -> Pos {
        Pos::new(self.x + self.w / 2, self.y + self.h / 2)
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

/// Ways the hand-made rooms a level names may stand together on its floor: a sample, always the
/// same, so the stairs are drawn (`stairs.rs`) and the rooms placed by one answer, and the search
/// for it ends however many rooms are named.
pub(super) struct Stands(Vec<Vec<Rect>>);

impl Stands {
    /// Those of rooms of the sizes `rooms`, as their files draw them, on a floor `w` by `h`.
    pub fn new((w, h): (i32, i32), rooms: &[(i32, i32)]) -> Self {
        let mut rng = Rng::stream(0, "stands");
        let draw = |_| {
            let mut placed: Vec<Rect> = Vec::new();
            for &(rw, rh) in rooms {
                if w - 4 < rw || h - 4 < rh {
                    return None;
                }
                let at = Rect::new(rng.range(2, w - 2 - rw), rng.range(2, h - 2 - rh), rw, rh);
                if !clear_of(&at, &placed) {
                    return None;
                }
                placed.push(at);
            }
            Some(placed)
        };
        let stands = (0..STAND_DRAWS).filter_map(draw);
        Self(stands.take(STANDS).collect())
    }

    /// The first that is clear of `stairs`.
    pub fn beside(&self, stairs: &[Pos]) -> Option<&Vec<Rect>> {
        let clear = |rooms: &&Vec<Rect>| rooms.iter().all(|r| clear_of_stairs(r, stairs));
        self.0.iter().find(clear)
    }
}

fn clear_of(room: &Rect, others: &[Rect]) -> bool {
    others.iter().all(|o| room.gap(o) >= BOXES_APART)
}

fn clear_of_stairs(room: &Rect, stairs: &[Pos]) -> bool {
    (stairs.iter()).all(|s| room.gap(&hall(*s)) >= STAIR_APART)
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
    let (mut rooms, boxes) = joined(canvas, rng, (needs, given), p)?;
    rooms::cut_loops(canvas, rng, &mut rooms, given.up[0], &p.loops);
    rooms::seal(canvas, rng, &mut rooms, (needs, p.backtrack))?;
    // The stairs' rooms come after the hand-made ones, the arrival's first.
    let odds = (p.lit_chance, p.max_locked);
    rooms::furnish(canvas, rng, (&rooms, boxes), needs, odds);
    Some(())
}

/// The rooms joined by corridors, without a loop, and how many hand-made ones stand first among
/// them.
pub(super) fn joined(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (needs, given): (Needs, &Given),
    p: &VoronoiParams,
) -> Option<(Vec<Room>, usize)> {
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
        // The `>`'s room is the one after those of the ways up.
        last: (needs.seals[1] > 0 && needs.down).then_some(boxes + given.up.len()),
    };
    let uneven = Grid::from_vec(
        canvas.width(),
        canvas.height(),
        canvas.cells().map(|_| rng.below(p.wander + 1)).collect(),
    );
    for mut ends in links::plan(&graph, &owner, p.bend)? {
        // From a hand-made room, else the one with fewer doors: it may end in the other's corridor.
        ends.sort_by_key(|(room, _)| (*room >= boxes, rooms[*room].doors.len()));
        let rock = |canvas: &Canvas, q: Pos| {
            let own = ends.iter().any(|e| e.0 == usize::from(owner[q]));
            let beside = (CARDINALS.iter()).any(|d| canvas.get(q.step(*d)) == canvas.pal.floor);
            ROCK + uneven[q] + if own { 0 } else { FOREIGN } + if beside { BESIDE } else { 0 }
        };
        if !rooms::join(canvas, &mut rooms, ends, rng, (rock, p.bend)) {
            return None;
        }
    }
    rooms::join_entrances(canvas, &rooms)?;
    Some((rooms, boxes))
}

/// The stairs the floor of `size` gets, the ways up first; `None` for some no floor can take.
fn given_stairs(size: (i32, i32), needs: Needs, given: &Given) -> Option<Vec<Pos>> {
    let down: &[Pos] = if needs.down { &given.down } else { &[] };
    let stairs: Vec<Pos> = given.up.iter().chain(down).copied().collect();
    let clear = |(i, a): (usize, &Pos)| {
        (stairs[..i].iter()).all(|b| hall(*a).grown(1).gap(&hall(*b).grown(1)) >= 0)
    };
    let sound = !given.up.is_empty()
        && stairs.iter().all(|s| stair_cells(size).any(|c| c == *s))
        && stairs.iter().enumerate().all(clear);
    sound.then_some(stairs)
}

/// The given stairs on the canvas; the first of each way is its own.
fn place_stairs(canvas: &mut Canvas, needs: Needs, given: &Given) {
    let down: &[Pos] = if needs.down { &given.down } else { &[] };
    for (stairs, dir) in [
        (given.up.as_slice(), StairsDir::Up),
        (down, StairsDir::Down),
    ] {
        for s in stairs.iter().rev() {
            canvas.place_stairs(*s, dir);
        }
    }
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
    let stairs = given_stairs(size, needs, given)?;
    let others = usize::from(rng.chance(p.vault_chance));
    let made = hand_made(canvas, rng, (needs, &stairs), (others, &[]))?;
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
    place_stairs(canvas, needs, given);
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

/// Step 2: the vaults the level names, and the first `others` more that fit beside them, each with
/// its spot; with `points`, on the spot nearest one of them. `None` if the named ones do not fit.
fn hand_made<'c>(
    canvas: &Canvas<'c>,
    rng: &mut Rng,
    (needs, stairs): (Needs, &[Pos]),
    (others, points): (usize, &[Pos]),
) -> Option<Vec<(Cow<'c, Vault>, Rect)>> {
    let named = vault::named(canvas, needs.vaults);
    let more = match others {
        0 => Vec::new(),
        _ => vault::shuffled(canvas, rng),
    };
    let sets = (more.chunks(others.max(1)).chain([[].as_slice()]))
        .map(|others| -> Vec<&Vault> { named.iter().chain(others).copied().collect() });
    let (w, h) = (canvas.width(), canvas.height());
    // Every spot clear of the stairs, turned either way.
    let spots = |v: &&Vault| -> Vec<Rect> {
        let mut sizes = vec![(v.width(), v.height())];
        if v.may_turn() && v.width() != v.height() {
            sizes.push((v.height(), v.width()));
        }
        let at = |(rw, rh): (i32, i32)| {
            let corners = Rect::new(2, 2, w - 3 - rw, h - 3 - rh).cells();
            corners.map(move |p| Rect::new(p.x, p.y, rw, rh))
        };
        let all = sizes.into_iter().flat_map(at);
        all.filter(|r| clear_of_stairs(r, stairs)).collect()
    };
    let near = |ways: &Vec<Rect>| -> Vec<Rect> {
        let off = |p: &Pos, r: &Rect| regions::distance(r.middle(), *p);
        (points.iter())
            .filter_map(|p| ways.iter().min_by_key(|r| off(p, r)).copied())
            .collect()
    };
    for vaults in sets {
        let ways: Vec<Vec<Rect>> = vaults.iter().map(spots).collect();
        // Any other spot only where those beside the points leave none.
        let near: Vec<Vec<Rect>> = ways.iter().map(near).collect();
        let placed = [near, ways].iter().find_map(|ways| {
            (0..TRIES).find_map(|_| place(rng, (&vaults, ways), ((w, h), stairs)))
        });
        // The way the stairs left them.
        let placed = placed.or_else(|| {
            let sizes: Vec<_> = named.iter().map(|v| (v.width(), v.height())).collect();
            let stand = || Stands::new((w, h), &sizes).beside(stairs).cloned();
            (vaults.len() == named.len()).then(stand).flatten()
        });
        if let Some(placed) = placed {
            let lie = |(v, r): (&'c Vault, Rect)| (lying(rng, v, r, (w, h)), r);
            return Some(vaults.into_iter().zip(placed).map(lie).collect());
        }
    }
    None
}

/// For each room one of the spots it may stand on, clear of those before it: the best of a few
/// drawn. `None` when they leave one of them none.
fn place(
    rng: &mut Rng,
    (vaults, ways): (&[&Vault], &[Vec<Rect>]),
    (size, stairs): ((i32, i32), &[Pos]),
) -> Option<Vec<Rect>> {
    let mut placed: Vec<Rect> = Vec::new();
    for (vault, spots) in vaults.iter().zip(ways) {
        let free: Vec<Rect> = (spots.iter().copied())
            .filter(|s| clear_of(s, &placed))
            .collect();
        // With its doors facing the floor, then off the way between the stairs and away from the
        // others already placed.
        let liking = |s: &&Rect| {
            let far: i32 = (stairs.iter())
                .map(|p| regions::distance(s.middle(), *p))
                .sum();
            let apart = placed.iter().map(|o| s.gap(o)).min().unwrap_or(10).min(10);
            let open = turns(vault, **s).map(|t| facing(vault, t, **s, size)).max();
            (open, far + 2 * regions::CELL * apart)
        };
        let best = (0..LOOKS)
            .filter_map(|_| rng.pick(&free))
            .max_by_key(liking);
        placed.push(*best?);
    }
    Some(placed)
}

/// `vault` turned one of the ways that fill `spot`, with as many doors facing the floor as can.
fn lying<'v>(rng: &mut Rng, vault: &'v Vault, spot: Rect, size: (i32, i32)) -> Cow<'v, Vault> {
    let mut turns: Vec<Turn> = turns(vault, spot).collect();
    let most = turns.iter().map(|t| facing(vault, *t, spot, size)).max();
    turns.retain(|t| Some(facing(vault, *t, spot, size)) == most);
    match rng.pick(&turns) {
        Some(t) if *t != Turn::NONE => Cow::Owned(vault.turned(*t)),
        _ => Cow::Borrowed(vault),
    }
}

/// The ways `vault` may lie that fill `spot`.
fn turns(vault: &Vault, spot: Rect) -> impl Iterator<Item = Turn> {
    let fills = move |t: &Turn| t.size(vault.width(), vault.height()) == (spot.w, spot.h);
    let may = |t: &Turn| *t == Turn::NONE || vault.may_turn();
    Turn::ALL.into_iter().filter(may).filter(fills)
}

/// How many doors of `vault`, turned to fill `spot`, have ground for a room before them.
fn facing(vault: &Vault, turn: Turn, spot: Rect, (w, h): (i32, i32)) -> usize {
    let faces = |(p, out): &&(Pos, Dir)| {
        let p = turn.pos(*p, vault.width(), vault.height());
        let (dx, dy) = turn.dir(*out).delta();
        let (x, y) = (spot.x + p.x + AHEAD * dx, spot.y + p.y + AHEAD * dy);
        (1..w - 1).contains(&x) && (1..h - 1).contains(&y)
    };
    vault.entrances.iter().filter(faces).count()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
