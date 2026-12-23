//! Rooms and corridors (ADOM-like): walled rectangular rooms joined by corridors dug through rock,
//! with doors where corridors enter rooms. The order of steps:
//!
//! 1. Stamp the vaults the branch level names (each for certain, else the attempt fails), then
//!    maybe one other (one in five levels); a vault joins the level like a room whose only doors
//!    are its entrances. Scatter non-overlapping rooms (random attempts, at least two cells of
//!    rock apart).
//! 2. Join the rooms along a minimum spanning tree of their centers, so everything is connected,
//!    and nothing more. A corridor is the cheapest path from a door spot on one room to a door
//!    spot on the other: bends cost extra and existing corridors are cheap to reuse. Its ends
//!    become closed doors, open doors, or plain doorways. A vault entrance the tree left facing
//!    rock is then joined to the nearest corridor the same way, so none opens onto rock.
//! 3. The up staircase goes in one room.
//! 4. Loops, measured from the `<` (`loops.rs`): a short straight passage (up to `loops.reach`
//!    cells of rock) with a door in each room wall it crosses, where it saves a long walk,
//!    counted in those rooms' doors.
//! 5. The down staircase in another room among the farthest third of the walk from the `<`
//!    (`connect::farthest`), on the looped floor.
//! 6. On a floor that asks for seals, gates on the way from the `<` to the `>` and their stones
//!    behind (`seals.rs`, on the room graph of `graph.rs`, loops included: a loop door in a
//!    gate's cut is walled up with the rest of it).
//! 7. Wall torches (sconces) in room corners light most rooms, always the arrival room. A few
//!    creatures walk laps or back and forth in rooms.
//! 8. With the branch's key, up to two rooms with a single door (loops counted) get it locked,
//!    and the key lies in a room that is not locked, at least a third of the floor's longest
//!    walk from each locked door.
//! 9. Now and then a room other than the arrival room is special (`special.rs`): the room with
//!    its walls and doors. Rarely, a room with a single door becomes a shop (`shop.rs`).
//!
//! A room with a seal gate in its door or a seal-stone in it is never locked, special, or a
//! shop.

use super::connect::{band, cheapest_path, cheapest_path_out, farthest, longest_walk, walks};
use super::graph::{Bounds, Plan};
use super::loops::{self, Opening};
use super::seals::{self, Ask};
use super::{CARDINALS, Canvas, Needs, shop, special, vault};
use crate::content::{Loops, ObjectId, RoomsParams, StairsDir, Vault};
use crate::door::{Key, Lock};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::object::Stack;
use crate::rng::Rng;
use std::collections::{BTreeMap, BTreeSet};

// The tunables are [`RoomsParams`] (`content/generator.rs`, `data/generators.toml`).

/// A room of a rooms or a voronoi floor, whose steps after the layout are the same.
#[derive(Clone, Debug)]
pub(super) struct Room {
    /// Bounds including the walls.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Doors (or doorways) in the walls, each with the direction leading out.
    pub doors: Vec<(Pos, Dir)>,
    /// A stamped vault: only its entrances serve as doors, and nothing is placed inside.
    pub vault: bool,
}

impl Room {
    /// Interior corners, inclusive: `(x0, y0, x1, y1)`.
    fn interior(&self) -> (i32, i32, i32, i32) {
        (
            self.x + 1,
            self.y + 1,
            self.x + self.w - 2,
            self.y + self.h - 2,
        )
    }

    fn center(&self) -> Pos {
        Pos::new(self.x + self.w / 2, self.y + self.h / 2)
    }

    fn contains(&self, p: Pos) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.x + self.w && p.y < self.y + self.h
    }

    /// Whether the rooms are closer than `gap` cells of rock.
    fn crowds(&self, o: &Room, gap: i32) -> bool {
        self.x - gap < o.x + o.w
            && o.x - gap < self.x + self.w
            && self.y - gap < o.y + o.h
            && o.y - gap < self.y + self.h
    }

    /// Where a corridor may enter: existing doors, and wall cells that are neither at nor next to
    /// a corner nor next to another door, with floor behind them (not the rock beside a round
    /// room, nor a stair). A vault offers only its entrances.
    pub fn door_spots(&self, canvas: &Canvas) -> Vec<(Pos, Dir)> {
        if self.vault {
            return self.doors.clone();
        }
        let (x1, y1) = (self.x + self.w - 1, self.y + self.h - 1);
        let mut spots = Vec::new();
        for x in self.x + 2..=x1 - 2 {
            spots.push((Pos::new(x, self.y), Dir::N));
            spots.push((Pos::new(x, y1), Dir::S));
        }
        for y in self.y + 2..=y1 - 2 {
            spots.push((Pos::new(self.x, y), Dir::W));
            spots.push((Pos::new(x1, y), Dir::E));
        }
        spots.retain(|(p, out)| {
            let mut doors = self.doors.iter();
            canvas.get(p.step(out.opposite())) == canvas.pal.floor
                && doors.all(|(d, _)| d == p || d.chebyshev(*p) > 1)
        });
        spots
    }

    /// Whether a loop may cut a door at `q` of its wall, crossing it along `dir`: one of its
    /// door spots ([`Room::door_spots`]: not at or beside a corner) on a wall `dir` crosses,
    /// with plain wall either side of it (no door beside it, the loops' doors too).
    fn takes_door(&self, canvas: &Canvas, q: Pos, dir: Dir) -> bool {
        if self.vault {
            return false;
        }
        let (x1, y1) = (self.x + self.w - 1, self.y + self.h - 1);
        let across = match dir {
            Dir::N | Dir::S => (q.y == self.y || q.y == y1) && (self.x + 2..=x1 - 2).contains(&q.x),
            _ => (q.x == self.x || q.x == x1) && (self.y + 2..=y1 - 2).contains(&q.y),
        };
        let (dx, dy) = dir.delta();
        let beside = [Pos::new(q.x + dy, q.y + dx), Pos::new(q.x - dy, q.y - dx)];
        across && beside.iter().all(|b| canvas.get(*b) == canvas.pal.wall)
    }

    /// The cell just inside each door.
    fn door_fronts(&self) -> impl Iterator<Item = Pos> + '_ {
        self.doors.iter().map(|(d, out)| d.step(out.opposite()))
    }
}

fn manhattan(a: Pos, b: Pos) -> i32 {
    (a.x - b.x).abs() + (a.y - b.y).abs()
}

pub(super) fn build(
    canvas: &mut Canvas,
    rng: &mut Rng,
    needs: Needs,
    p: &RoomsParams,
) -> Option<()> {
    let mut rooms = lay_out(canvas, rng, needs, p)?;
    let (up_room, up) = place_up(canvas, rng, &rooms)?;
    cut_loops(canvas, rng, &mut rooms, up, &p.loops);
    if needs.down {
        place_down(canvas, rng, &rooms, (up_room, up))?;
    }
    seal(canvas, rng, &mut rooms, (needs, p.backtrack))?;
    furnish(
        canvas,
        rng,
        (&rooms, up_room),
        needs,
        (p.lit_chance, p.max_locked),
    );
    Some(())
}

/// Steps 7 to 9, on the `rooms` laid out and joined, the `<` in `up_room`.
pub(super) fn furnish(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (rooms, up_room): (&[Room], usize),
    needs: Needs,
    (lit_chance, max_locked): (u32, usize),
) {
    light_rooms(canvas, rng, rooms, up_room, lit_chance);
    patrols(canvas, rng, rooms, up_room, needs);
    let locked =
        (needs.key).and_then(|key| lock_rooms(canvas, rng, rooms, up_room, (key, max_locked)));
    special_rooms(canvas, rng, rooms, up_room);
    shops(canvas, rng, rooms, up_room);
    if let Some(locked) = locked {
        keep_key_far(canvas, locked);
    }
}

/// The room graph of the floor laid out as `rooms` (`graph.rs`).
fn graph(canvas: &Canvas, rooms: &[Room]) -> Plan {
    let boxes: Vec<Bounds> = (rooms.iter())
        .map(|r| Bounds {
            min: Pos::new(r.x, r.y),
            max: Pos::new(r.x + r.w - 1, r.y + r.h - 1),
            doors: &r.doors,
            vault: r.vault,
        })
        .collect();
    Plan::of(canvas, &boxes)
}

/// Step 6: the room graph (`graph.rs`), kept on the
/// canvas for `ascmearc-cli gen`, and on a floor that asks for seals the planner on it
/// (`seals.rs`). The doors it walls up are no doors of their rooms any longer. `None` when the
/// floor cannot take the seals asked.
pub(super) fn seal(
    canvas: &mut Canvas,
    rng: &mut Rng,
    rooms: &mut [Room],
    (needs, backtrack): (Needs, u32),
) -> Option<()> {
    let mut plan = graph(canvas, rooms);
    if needs.seals[1] > 0 {
        let ask = Ask {
            count: needs.seals,
            backtrack,
        };
        let walled = seals::plan(canvas, rng, &mut plan, ask)?;
        for room in rooms.iter_mut() {
            room.doors.retain(|(d, _)| !walled.contains(d));
        }
    }
    canvas.plan = Some(plan);
    Some(())
}

/// Whether a seal gate stands in a door of `room` or a seal-stone in it: no lock, shop, or
/// special room takes it.
fn sealed(canvas: &Canvas, room: &Room) -> bool {
    let seals = &canvas.seals;
    room.doors.iter().any(|(d, _)| seals.gates.contains_key(d))
        || seals.stones.keys().any(|p| room.contains(*p))
}

/// Steps 1 and 2: the vaults, the rooms, and the corridors joining them.
fn lay_out(canvas: &mut Canvas, rng: &mut Rng, needs: Needs, p: &RoomsParams) -> Option<Vec<Room>> {
    let mut rooms = Vec::new();
    for v in vault::named(canvas, needs.vaults) {
        place_named(canvas, rng, &mut rooms, v)?;
    }
    if rng.chance(p.vault_chance) {
        place_vault(canvas, rng, &mut rooms);
    }
    place_rooms(canvas, rng, &mut rooms, p);
    if rooms.iter().filter(|r| !r.vault).count() < 3 {
        return None;
    }
    for room in rooms.iter().filter(|r| !r.vault) {
        let (x0, y0, x1, y1) = room.interior();
        for y in room.y..room.y + room.h {
            for x in room.x..room.x + room.w {
                let inside = (x0..=x1).contains(&x) && (y0..=y1).contains(&y);
                let t = if inside {
                    canvas.pal.floor
                } else {
                    canvas.pal.wall
                };
                canvas.set(Pos::new(x, y), t);
            }
        }
    }
    for (a, b) in connections(&rooms) {
        if !join(
            canvas,
            &mut rooms,
            [(a, None), (b, None)],
            rng,
            (|_, _| 3, 2),
        ) {
            return None;
        }
    }
    join_entrances(canvas, &rooms)?;
    Some(rooms)
}

/// Joins each vault entrance the spanning tree left facing rock to the nearest corridor by the
/// cheapest passage through the rock, so no entrance opens onto rock; `None` if one
/// cannot be.
pub(super) fn join_entrances(canvas: &mut Canvas, rooms: &[Room]) -> Option<()> {
    let (floor, void) = (canvas.pal.floor, canvas.pal.void);
    for room in rooms.iter().filter(|r| r.vault) {
        for &(door, out) in &room.doors {
            let start = door.step(out);
            if canvas.get(start) == floor {
                continue;
            }
            let free = |p: Pos| {
                canvas.is_inner(p) && !canvas.is_stamped(p) && !rooms.iter().any(|r| r.contains(p))
            };
            let cost = |p: Pos| match canvas.get(p) {
                _ if !free(p) => None,
                t if t == floor => Some(1),
                t if t == void => Some(3),
                _ => None,
            };
            let goal = |p: Pos| free(p) && canvas.get(p) == floor;
            let (w, h) = (canvas.width(), canvas.height());
            let path = cheapest_path(w, h, &[(start, 0)], cost, goal, 2)?;
            for p in path {
                canvas.set(p, floor);
            }
        }
    }
    Some(())
}

/// Locks the door of up to `max_locked` rooms that have only one (not the arrival room, not a
/// room with stairs, not a vault) with the lock `key` opens, and leaves the key on a free spot
/// in a room that is not locked, so the player can always reach it, and at least a third of the
/// floor's longest walk from every locked door (none locked if no spot is that far). A
/// doorway or an open door becomes a closed door to be locked. Whatever lies or walks in a
/// locked room stays there. The key's spot and the locked doors, if any.
fn lock_rooms(
    canvas: &mut Canvas,
    rng: &mut Rng,
    rooms: &[Room],
    up_room: usize,
    (key, max_locked): (ObjectId, usize),
) -> Option<Locked> {
    let lock = match canvas.content.object(key).key {
        Some(Key::Lock(ref id)) => Lock::new(Some(id)),
        _ => Lock::new(None),
    };
    let mut dead_ends: Vec<usize> = (0..rooms.len())
        .filter(|&i| {
            let room = &rooms[i];
            i != up_room
                && !room.vault
                && room.doors.len() == 1
                && !canvas.stairs().any(|p| room.contains(p))
                && !sealed(canvas, room)
        })
        .collect();
    rng.shuffle(&mut dead_ends);
    let count = rng.range(0, max_locked as i32) as usize;
    let locked: Vec<usize> = dead_ends.into_iter().take(count).collect();
    let up = canvas.up.filter(|_| !locked.is_empty())?;
    let (w, h) = (canvas.width(), canvas.height());
    let passable = |p: Pos| canvas.is_passable(p);
    let walks: Vec<Grid<u32>> = (locked.iter())
        .map(|&i| walks(w, h, rooms[i].doors[0].0, passable))
        .collect();
    // The least walk from a locked door to each free spot of an open room.
    let mut apart = Grid::new(w, h, u32::MAX);
    for (i, room) in rooms.iter().enumerate() {
        if room.vault || locked.contains(&i) {
            continue;
        }
        for p in spots(canvas, room) {
            apart[p] = walks.iter().map(|walk| walk[p]).min().unwrap_or(u32::MAX);
        }
    }
    let least = longest_walk(w, h, up, passable).div_ceil(3);
    let &at = rng.pick(&band(&apart, least, u32::MAX))?;
    canvas.objects.insert(at, vec![Stack::one(key)]);
    let doors: Vec<Pos> = locked.iter().map(|&i| rooms[i].doors[0].0).collect();
    for &door in &doors {
        canvas.set(door, canvas.pal.door_closed);
        canvas.locks.insert(door, lock.clone());
    }
    Some(Locked { key, at, doors })
}

/// What [`lock_rooms`] locked: the key, where it lies, and the doors it opens.
struct Locked {
    key: ObjectId,
    at: Pos,
    doors: Vec<Pos>,
}

/// Takes the key and its locks away again (the doors stay closed) when the special rooms and
/// shops, made after [`lock_rooms`], left the key nearer a locked door than a third of the
/// floor's longest walk: their fittings can lengthen that walk (an armoury's made it 79
/// steps against the 78 the key was placed for). The floor then locks nothing, as when no spot
/// was that far. The blocking things the floor's contents stand later keep the rule themselves
/// (`place.rs`).
fn keep_key_far(canvas: &mut Canvas, Locked { key, at, doors }: Locked) {
    let Some(up) = canvas.up else {
        return;
    };
    let size = (canvas.width(), canvas.height());
    if key_far(size, up, (at, &doors), |p| canvas.is_passable(p)) {
        return;
    }
    if let Some(pile) = canvas.objects.get_mut(&at) {
        pile.retain(|s| s.object != key);
        if pile.is_empty() {
            canvas.objects.remove(&at);
        }
    }
    for door in doors {
        canvas.locks.remove(&door);
    }
}

/// The rule a locked room's key keeps: walking over
/// `passable` from the `<` at `up`, the key at `at` lies at least a third of the floor's longest
/// walk from each of `doors`.
pub(super) fn key_far(
    (w, h): (i32, i32),
    up: Pos,
    (at, doors): (Pos, &[Pos]),
    passable: impl Fn(Pos) -> bool,
) -> bool {
    let least = longest_walk(w, h, up, &passable).div_ceil(3);
    (doors.iter()).all(|&door| walks(w, h, door, &passable)[at] >= least)
}

/// Rooms but the arrival room and vaults with a single door, not locked, and floor in every corner
/// (a shop is a box) may become a shop, rarely and last of all (`shop.rs`).
fn shops(canvas: &mut Canvas, rng: &mut Rng, rooms: &[Room], up_room: usize) {
    let candidates: Vec<shop::Candidate> = (rooms.iter().enumerate())
        .filter(|(i, r)| !r.vault && *i != up_room && r.doors.len() == 1 && !sealed(canvas, r))
        .filter(|(_, r)| !canvas.locks.contains_key(&r.doors[0].0))
        .filter(|(_, r)| {
            let (x0, y0, x1, y1) = r.interior();
            [(x0, y0), (x1, y0), (x0, y1), (x1, y1)]
                .iter()
                .all(|(x, y)| !canvas.is_rock(Pos::new(*x, *y)))
        })
        .map(|(_, r)| {
            let (x0, y0, x1, y1) = r.interior();
            let (door, out) = r.doors[0];
            shop::Candidate {
                min: Pos::new(x0, y0),
                max: Pos::new(x1, y1),
                door,
                out,
            }
        })
        .collect();
    shop::place(canvas, rng, &candidates);
}

/// Rooms but the arrival room and vaults may be special (`special.rs`): the room with its walls
/// and doors.
fn special_rooms(canvas: &mut Canvas, rng: &mut Rng, rooms: &[Room], up_room: usize) {
    let budget = special::budget(canvas, rng);
    let spots: Vec<special::Spot> = (rooms.iter().enumerate())
        .filter(|&(i, room)| !room.vault && i != up_room && !sealed(canvas, room))
        .map(|(_, room)| {
            let (min, max) = (
                Pos::new(room.x, room.y),
                Pos::new(room.x + room.w - 1, room.y + room.h - 1),
            );
            let cells = (min.x..=max.x)
                .flat_map(|x| (min.y..=max.y).map(move |y| Pos::new(x, y)))
                .filter(|p| canvas.is_walkable(*p))
                .count();
            let doors = room.doors.iter().map(|&(p, _)| p).collect();
            special::Spot {
                min,
                max,
                doors,
                cells,
            }
        })
        .collect();
    special::fill_rooms(canvas, rng, budget, &spots);
}

/// Stamps one vault at a random spot that leaves room for corridors to its entrances.
fn place_vault(canvas: &mut Canvas, rng: &mut Rng, rooms: &mut Vec<Room>) {
    for v in vault::shuffled(canvas, rng) {
        let v = vault::turned(v, rng);
        let (max_x, max_y) = (
            canvas.width() - 2 - v.width(),
            canvas.height() - 2 - v.height(),
        );
        if max_x < 2 || max_y < 2 {
            continue;
        }
        let at = Pos::new(rng.range(2, max_x), rng.range(2, max_y));
        if !vault::fits(canvas, &v, at) {
            continue;
        }
        let doors = vault::stamp(canvas, &v, at);
        rooms.push(Room {
            x: at.x,
            y: at.y,
            w: v.width(),
            h: v.height(),
            doors,
            vault: true,
        });
        return;
    }
}

/// Stamps `vault`, which the branch level names, on a random spot among all where it fits;
/// `None` if it fits nowhere.
fn place_named(canvas: &mut Canvas, rng: &mut Rng, rooms: &mut Vec<Room>, v: &Vault) -> Option<()> {
    let at = *rng.pick(&vault::spots(canvas, v))?;
    let doors = vault::stamp(canvas, v, at);
    rooms.push(Room {
        x: at.x,
        y: at.y,
        w: v.width(),
        h: v.height(),
        doors,
        vault: true,
    });
    Some(())
}

/// Scatters rooms by random attempts until the target count (about one per 200 cells).
fn place_rooms(canvas: &Canvas, rng: &mut Rng, rooms: &mut Vec<Room>, p: &RoomsParams) {
    let (w, h) = (canvas.width(), canvas.height());
    let max_iw = (w / 5).clamp(4, 16);
    let max_ih = (h / 3).clamp(3, 8);
    let target = ((w * h) / 200).clamp(4, 40) as usize + rooms.len();
    for _ in 0..target * 40 {
        if rooms.len() >= target {
            break;
        }
        let (rw, rh) = (rng.range(3, max_iw) + 2, rng.range(3, max_ih) + 2);
        if w - 1 - rw < 1 || h - 1 - rh < 1 {
            continue;
        }
        let room = Room {
            x: rng.range(1, w - 1 - rw),
            y: rng.range(1, h - 1 - rh),
            w: rw,
            h: rh,
            doors: Vec::new(),
            vault: false,
        };
        if rooms.iter().all(|r| !r.crowds(&room, p.gap)) {
            rooms.push(room);
        }
    }
}

/// Pairs of rooms to join: a minimum spanning tree over room centers (Manhattan distance, ties by
/// index). Loops come later, where they cut a detour (`loops.rs`).
fn connections(rooms: &[Room]) -> Vec<(usize, usize)> {
    let n = rooms.len();
    let dist = |i: usize, j: usize| manhattan(rooms[i].center(), rooms[j].center());
    let mut in_tree = vec![false; n];
    in_tree[0] = true;
    let mut links = Vec::new();
    for _ in 1..n {
        let mut best: Option<(i32, usize, usize)> = None;
        for i in (0..n).filter(|i| in_tree[*i]) {
            for j in (0..n).filter(|j| !in_tree[*j]) {
                if best.is_none_or(|(d, _, _)| dist(i, j) < d) {
                    best = Some((dist(i, j), i, j));
                }
            }
        }
        let Some((_, i, j)) = best else { break };
        in_tree[j] = true;
        links.push((i, j));
    }
    links
}

/// Step 4: up to `p.most` loops (`loops.rs`), each a door in a room's wall where it is
/// the room's door spot (not at or beside a corner, not beside another door), and the rock
/// beyond it dug out, up to `p.reach` cells in all; or that much rock between corridors
/// dug out. Each door is added to its room's doors.
/// The openings, in the order cut.
pub(super) fn cut_loops(
    canvas: &mut Canvas,
    rng: &mut Rng,
    rooms: &mut [Room],
    up: Pos,
    p: &Loops,
) -> Vec<Opening> {
    let opened = {
        let rooms = &*rooms;
        let fits = |canvas: &Canvas, o: &Opening| {
            (o.cells.iter()).all(|&q| match rooms.iter().find(|r| r.contains(q)) {
                Some(room) => room.takes_door(canvas, q, o.dir),
                None => true,
            })
        };
        let cut = |canvas: &mut Canvas, o: &Opening| {
            for &q in &o.cells {
                let t = if rooms.iter().any(|r| r.contains(q)) {
                    door(canvas, rng)
                } else {
                    canvas.pal.floor
                };
                canvas.set(q, t);
            }
        };
        loops::open(canvas, up, p, fits, cut)
    };
    for o in &opened {
        for &q in &o.cells {
            for room in rooms.iter_mut().filter(|r| r.contains(q)) {
                let inward = room.contains(q.step(o.dir));
                let out = if inward { o.dir.opposite() } else { o.dir };
                room.doors.push((q, out));
            }
        }
    }
    opened
}

/// What it costs to end in a corridor of the other room's and not at a door: dear enough that most
/// rooms are walked through, and less than a second corridor beside the first.
const MEET: u32 = 8;

/// Digs a corridor between two rooms, each named with the side it leaves by, and puts doors at both
/// ends; or it ends in a corridor the second room has. With `None` it leaves by any, a bend right
/// before a door costs nothing, and it always ends at a door. `rock` is what each cell of rock
/// costs, against 1 for a corridor's, and `turn` what a bend does. False if no corridor fits.
pub(super) fn join(
    canvas: &mut Canvas,
    rooms: &mut [Room],
    [(a, from), (b, to)]: [(usize, Option<Dir>); 2],
    rng: &mut Rng,
    (rock, turn): (impl Fn(&Canvas, Pos) -> u32, u32),
) -> bool {
    let spots = |room: &Room, side: Option<Dir>| {
        let mut spots = room.door_spots(canvas);
        spots.retain(|(_, out)| side.is_none_or(|s| s == *out));
        spots
    };
    let mut starts = Vec::new();
    let mut start_door: BTreeMap<Pos, (Pos, Dir)> = BTreeMap::new();
    for (door, out) in spots(&rooms[a], from) {
        let existing = rooms[a].doors.iter().any(|(d, _)| *d == door);
        let cost = if existing { 0 } else { rng.range(1, 4) as u32 };
        let outside = door.step(out);
        starts.push((outside, cost));
        start_door.entry(outside).or_insert((door, out));
    }
    let mut goal_door: BTreeMap<Pos, (Pos, Dir)> = BTreeMap::new();
    for (door, out) in spots(&rooms[b], to) {
        let end = if to.is_some() { door } else { door.step(out) };
        goal_door.entry(end).or_insert((door, out));
    }
    let (floor, void) = (canvas.pal.floor, canvas.pal.void);
    // The corridors its far room already has.
    let mut net: BTreeSet<Pos> = BTreeSet::new();
    let mut open: Vec<Pos> = match to {
        Some(_) => rooms[b].doors.iter().map(|(d, out)| d.step(*out)).collect(),
        None => Vec::new(),
    };
    while let Some(p) = open.pop() {
        let corridor = canvas.get(p) == floor && !rooms.iter().any(|r| r.contains(p));
        if corridor && net.insert(p) {
            open.extend(CARDINALS.map(|d| p.step(d)));
        }
    }
    let cost = |p: Pos| {
        if !canvas.is_inner(p) || canvas.is_stamped(p) || rooms.iter().any(|r| r.contains(p)) {
            (to.is_some() && goal_door.contains_key(&p)).then_some(1)
        } else if net.contains(&p) {
            Some(MEET)
        } else if canvas.get(p) == floor {
            Some(1)
        } else if canvas.get(p) == void {
            Some(rock(canvas, p))
        } else {
            None
        }
    };
    let Some(path) = cheapest_path_out(
        canvas.width(),
        canvas.height(),
        (&starts, from),
        cost,
        |p| goal_door.contains_key(&p) || net.contains(&p),
        turn,
    ) else {
        return false;
    };
    let start = path.first().and_then(|p| start_door.get(p));
    let goal = path.last().and_then(|p| goal_door.get(p));
    for p in path.iter().filter(|p| goal.is_none_or(|g| **p != g.0)) {
        canvas.set(*p, floor);
    }
    for (room, end) in [(a, start), (b, goal)] {
        let Some(&(door, out)) = end else {
            continue;
        };
        let room = &mut rooms[room];
        if room.doors.iter().any(|(d, _)| *d == door) {
            continue;
        }
        if !room.vault {
            let terrain = self::door(canvas, rng);
            canvas.set(door, terrain);
        }
        room.doors.push((door, out));
    }
    true
}

/// What a new door is: closed (60 %), open (20 %), or a plain doorway.
fn door(canvas: &Canvas, rng: &mut Rng) -> crate::content::TerrainId {
    match rng.below(100) {
        0..60 => canvas.pal.door_closed,
        60..80 => canvas.pal.door_open,
        _ => canvas.pal.floor,
    }
}

/// A random free interior cell of `room` that is not just inside a door.
fn free_spot(canvas: &Canvas, rng: &mut Rng, room: &Room) -> Option<Pos> {
    let (x0, y0, x1, y1) = room.interior();
    (0..30)
        .map(|_| Pos::new(rng.range(x0, x1), rng.range(y0, y1)))
        .find(|p| canvas.is_free_floor(*p) && room.door_fronts().all(|f| f != *p))
}

/// The free interior cells of `room` not just inside a door, in row order.
fn spots<'c>(canvas: &'c Canvas, room: &'c Room) -> impl Iterator<Item = Pos> + 'c {
    let (x0, y0, x1, y1) = room.interior();
    (y0..=y1)
        .flat_map(move |y| (x0..=x1).map(move |x| Pos::new(x, y)))
        .filter(|p| canvas.is_free_floor(*p) && room.door_fronts().all(|f| f != *p))
}

/// Step 3: up stairs on a free spot of a random room (not a vault); the room's index and the spot.
fn place_up(canvas: &mut Canvas, rng: &mut Rng, rooms: &[Room]) -> Option<(usize, Pos)> {
    let plain: Vec<usize> = (0..rooms.len()).filter(|i| !rooms[*i].vault).collect();
    let up_room = *rng.pick(&plain)?;
    let up = free_spot(canvas, rng, &rooms[up_room])?;
    canvas.place_stairs(up, StairsDir::Up);
    Some((up_room, up))
}

/// Step 5: down stairs on a free spot of a room other than the arrival room `up_room` (not a
/// vault), among the farthest third of the walk from the `<` at `up` that such spots reach
/// (`connect::walks`, `farthest`).
fn place_down(
    canvas: &mut Canvas,
    rng: &mut Rng,
    rooms: &[Room],
    (up_room, up): (usize, Pos),
) -> Option<()> {
    let (w, h) = (canvas.width(), canvas.height());
    let walk = walks(w, h, up, |p| canvas.is_passable(p));
    let mut reach = Grid::new(w, h, u32::MAX);
    let others = (0..rooms.len()).filter(|i| *i != up_room && !rooms[*i].vault);
    for i in others {
        for p in spots(canvas, &rooms[i]) {
            reach[p] = walk[p];
        }
    }
    let down = *rng.pick(&farthest(&reach, (1, 3)))?;
    canvas.place_stairs(down, StairsDir::Down);
    Some(())
}

/// Sconces at the corners of most rooms: one in small rooms, two at opposite corners of large ones.
fn light_rooms(
    canvas: &mut Canvas,
    rng: &mut Rng,
    rooms: &[Room],
    up_room: usize,
    lit_chance: u32,
) {
    for (i, room) in rooms.iter().enumerate() {
        if room.vault || (i != up_room && !rng.chance(lit_chance)) {
            continue;
        }
        let (x0, y0, x1, y1) = room.interior();
        let want = if (x1 - x0 + 1) * (y1 - y0 + 1) < 24 {
            1
        } else {
            2
        };
        // Clockwise; a second torch goes diagonally opposite the first, so the room is lit evenly.
        let corners = [
            Pos::new(x0, y0),
            Pos::new(x1, y0),
            Pos::new(x1, y1),
            Pos::new(x0, y1),
        ];
        let first = rng.index(4);
        for k in (0..4).step_by(2).take(want) {
            let corner = corners[(first + k) % 4];
            // The cell nearest it by the wall, where the room is round or something stands in it;
            // none that cuts a way, as one beside a seal-stone may.
            let wall = |p: &Pos| CARDINALS.iter().any(|d| canvas.is_rock(p.step(*d)));
            let mut by_wall: Vec<Pos> = spots(canvas, room).filter(wall).collect();
            by_wall.sort_by_key(|p| manhattan(*p, corner));
            if let Some(c) = by_wall
                .into_iter()
                .find(|p| !super::place::cuts(canvas, *p))
            {
                canvas.set(c, canvas.pal.sconce);
            }
        }
    }
}

/// One to three creatures in rooms other than the arrival room: laps around a large room, or
/// back and forth across a small one.
fn patrols(canvas: &mut Canvas, rng: &mut Rng, rooms: &[Room], up_room: usize, needs: Needs) {
    if needs.creatures.is_empty() {
        return;
    }
    let mut candidates: Vec<usize> = (0..rooms.len())
        .filter(|i| *i != up_room && !rooms[*i].vault)
        .collect();
    rng.shuffle(&mut candidates);
    let count = rng.range(1, 3) as usize;
    for i in candidates.into_iter().take(count) {
        let Some(&creature) = rng.pick(needs.creatures) else {
            return;
        };
        let (x0, y0, x1, y1) = rooms[i].interior();
        let (iw, ih) = (x1 - x0 + 1, y1 - y0 + 1);
        let repeat = |dir: Dir, n: i32| std::iter::repeat_n(dir, n.max(0) as usize);
        let (start, route): (Pos, Vec<Dir>) = if iw >= 5 && ih >= 5 {
            let (a, b) = (iw - 3, ih - 3);
            let route = repeat(Dir::E, a)
                .chain(repeat(Dir::S, b))
                .chain(repeat(Dir::W, a))
                .chain(repeat(Dir::N, b))
                .collect();
            (Pos::new(x0 + 1, y0 + 1), route)
        } else {
            let k = iw - 1;
            let route = repeat(Dir::E, k).chain(repeat(Dir::W, k)).collect();
            (Pos::new(x0, (y0 + y1) / 2), route)
        };
        canvas.add_patrol(creature, start, route);
    }
}

#[cfg(test)]
#[path = "rooms_tests.rs"]
mod tests;
